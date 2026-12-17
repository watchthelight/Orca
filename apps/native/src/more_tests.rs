// <wtl> project: orca | file: apps/native/src/more_tests.rs | author: watchthelight </wtl>
//! The rules of more.rs, driven without a window.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use orca_app::{App, Config, Host};
use orca_interface::field::Field;
use tokio::runtime::Handle;

use crate::dev::Dev;
use crate::inbox::Inbox;
use crate::marks::Marks;
use crate::shell::Shell;
use crate::store::{self, Store};

#[derive(Debug)]
struct Bare;

impl Host for Bare {
    fn data_dir(&self) -> Option<PathBuf> {
        None
    }

    fn resource_dir(&self) -> Option<PathBuf> {
        None
    }

    fn exit(&self, _code: i32) {}
}

pub(crate) fn shell() -> Shell {
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Bare), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    Shell::new(core, Arc::new(Inbox::default()), Store::memory(), Dev::default(), marks)
}

fn typed(shell: &mut Shell, lat: &str, lon: &str) {
    shell.more.beyond.sky.lat = Field::new(lat);
    shell.more.beyond.sky.lon = Field::new(lon);
}

#[tokio::test]
async fn following_the_sun_with_no_place_kept_asks_nothing_and_keeps_the_switch() {
    let mut shell = shell();
    shell.set_sun(true);
    assert!(shell.store.flag(store::SKY_LIVE, false));
    assert!(!shell.more.locating, "the page does not ask Windows when the switch moves");
    assert!(shell.inbox.take().is_empty());
    assert_eq!(shell.store.sky_place(), None);
}

#[tokio::test]
async fn the_switch_lets_go_of_a_time_held_on_the_dial() {
    let mut shell = shell();
    shell.store.set(store::SKY_HELD, "600");
    shell.set_sun(true);
    assert_eq!(shell.store.sky_held(), None);
}

#[tokio::test]
async fn a_typed_place_is_kept_and_said() {
    let mut shell = shell();
    typed(&mut shell, " 40.7 ", "-74");
    shell.save_place();
    assert_eq!(shell.store.sky_place(), Some((40.7, -74.0)));
    assert_eq!(shell.more.said.as_deref(), Some("Saved: 40.7, -74."));
    assert_eq!(shell.more.problem, None);
}

#[tokio::test]
async fn a_refused_place_keeps_the_last_good_one_and_says_why() {
    let mut shell = shell();
    typed(&mut shell, "40.7", "-74");
    shell.save_place();
    typed(&mut shell, "40.7", "");
    shell.save_place();
    assert_eq!(
        shell.more.problem.as_deref(),
        Some("Enter both latitude and longitude, or clear both.")
    );
    typed(&mut shell, "95", "0");
    shell.save_place();
    assert!(shell.more.problem.as_deref().is_some_and(|text| text.starts_with("Latitude is -90")));
    assert_eq!(shell.store.sky_place(), Some((40.7, -74.0)));
}

#[tokio::test]
async fn two_empty_fields_clear_the_place() {
    let mut shell = shell();
    typed(&mut shell, "40.7", "-74");
    shell.save_place();
    typed(&mut shell, "", "");
    shell.save_place();
    assert_eq!(shell.store.sky_place(), None);
    assert_eq!(
        shell.more.said.as_deref(),
        Some("Place cleared. The sky shows Sunrise until a place is set.")
    );
}

#[tokio::test]
async fn a_found_location_fills_the_fields_to_four_places_and_keeps_all_of_it() {
    let mut shell = shell();
    shell.more.locating = true;
    shell.located(Ok([52.520_008, 13.404_954]));
    assert!(!shell.more.locating);
    assert_eq!(shell.more.beyond.sky.lat.text, "52.5200");
    assert_eq!(shell.more.beyond.sky.lon.text, "13.4050");
    assert_eq!(shell.store.sky_place(), Some((52.520_008, 13.404_954)));
    assert_eq!(shell.more.said.as_deref(), Some("Location set."));
}

#[tokio::test]
async fn a_refused_location_says_so_and_leaves_the_switch_where_it_is() {
    let mut shell = shell();
    shell.set_sun(true);
    shell.more.locating = true;
    shell.located(Err("off".into()));
    assert!(shell.store.flag(store::SKY_LIVE, false), "the page does not switch it off again");
    assert!(
        shell.more.said.as_deref().is_some_and(|text| text.starts_with("Windows location is off"))
    );
}

#[tokio::test]
async fn leaving_a_changed_field_keeps_the_place_once() {
    let mut shell = shell();
    let lat = orca_interface::screens::settings_panes::keys::SKY_LAT;
    shell.place_focus(Some(lat));
    typed(&mut shell, "10", "20");
    shell.place_focus(None);
    assert_eq!(shell.store.sky_place(), Some((10.0, 20.0)));
    shell.more.said = None;
    shell.place_focus(Some(lat));
    shell.place_focus(None);
    assert_eq!(shell.more.said, None, "an unchanged field says nothing when it is left");
}
