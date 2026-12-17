// <wtl> project: orca | file: apps/native/src/shell_tests.rs | author: watchthelight </wtl>
//! The rules of `Shell`, driven without a window: states in, states and window requests out.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use orca_app::players::{Player, PlayerStatus, Presence};
use orca_app::{App, Config, Host};
use orca_interface::lab::fixture;
use orca_ui::window::Command;
use tokio::runtime::Handle;

use super::{Ask, Face, Overlay, Screen, Shell};
use crate::dev::Dev;
use crate::inbox::{Inbox, Msg};
use crate::marks::Marks;
use crate::store::Store;

/// A host with no folders and no window.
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

fn shell() -> Shell {
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Bare), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    Shell::new(core, Arc::new(Inbox::default()), Store::memory(), Dev::default(), marks)
}

#[tokio::test]
async fn a_new_pod_opens_on_the_player_and_somebody_asking_brings_the_invitation_back() {
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("host-waiting"));
    assert_eq!(shell.face, Face::Player, "a Pod new to the window opens on the player");
    shell.take_view(fixture("host-asking"));
    assert_eq!(shell.face, Face::Invite, "somebody asking shows the question");
    let mut with_guest = fixture("playing");
    assert_eq!(with_guest.role, "host");
    with_guest.guests.truncate(1);
    shell.take_view(with_guest);
    assert_eq!(shell.face, Face::Player, "the friend is in, and the player is");
}

#[tokio::test]
async fn a_view_that_arrives_after_the_pod_was_let_go_is_not_taken() {
    let mut shell = shell();
    shell.take_view(fixture("playing"));
    assert!(shell.view.is_none());
}

#[tokio::test]
async fn a_join_the_host_turned_down_goes_back_to_the_code_field_with_the_reason() {
    let mut shell = shell();
    shell.open = true;
    let mut view = fixture("over-ended");
    view.role = "guest".into();
    view.over =
        Some(orca_interface::pod::Over { kind: "refused".into(), reason: Some("declined".into()) });
    shell.take_view(view);
    assert_eq!(shell.screen, Screen::Join);
    assert_eq!(shell.join_notice.as_deref(), Some("The host declined."));
    assert!(shell.view.is_none() && !shell.open, "it never was a Pod on this side");
    assert!(shell.closing, "the shell is still closing what it made");
}

#[tokio::test]
async fn leaving_after_tracks_played_shows_the_card_before_home() {
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("playing"));
    assert!(shell.view.is_some());
    shell.leave(Screen::Home, false);
    let ended = shell.ended.as_ref().expect("the Pod's last screen");
    assert_eq!(ended.stage, "over");
    assert_eq!(ended.over.as_ref().map(|over| over.kind.as_str()), Some("left"));
    assert!(shell.view.is_none());
    // Whatever else comes up takes the card's place.
    shell.screen = Screen::Friends;
    shell.drain();
    assert!(shell.ended.is_none());
}

#[tokio::test]
async fn an_empty_pod_has_no_card() {
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("host-waiting"));
    shell.leave(Screen::Home, false);
    assert!(shell.ended.is_none());
}

#[tokio::test]
async fn closing_the_window_outside_a_pod_ends_the_program() {
    let mut shell = shell();
    shell.close_requested();
    assert_eq!(shell.out, [Command::Exit]);
    shell.out.clear();
    shell.hide();
    assert_eq!(shell.out, [Command::Hide]);
    assert!(!shell.seen);
}

#[tokio::test]
async fn questions_come_in_the_order_the_page_asks_them() {
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("playing"));
    shell.close_asked = true;
    assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Close)));
    shell.told = true;
    assert_eq!(shell.overlay(), None, "somebody who has read it is not asked again");
    shell.leave_asked = true;
    assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Leave)));
    shell.opened = Some("orca://join/K7VX4P".into());
    assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Link)));
    shell.quit_asked = true;
    assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Quit)));
    assert_eq!(shell.words_of(Ask::Quit).title, "End Pod and quit?");
}

#[tokio::test]
async fn a_name_is_asked_for_before_the_first_pod_and_a_join_follows_it() {
    let mut shell = shell();
    shell.want_join();
    assert_eq!(shell.screen, Screen::Name);
    assert_eq!(shell.out, [Command::Focus(orca_interface::screens::name::keys::FIELD)]);
    shell.named("  Bash ");
    assert_eq!(shell.name, "Bash");
    assert_eq!(shell.screen, Screen::Join);
    assert_eq!(shell.store.name(), "Bash");
}

#[tokio::test]
async fn a_link_opened_outside_goes_into_the_code_field_and_nowhere_else() {
    let mut shell = shell();
    shell.name = "Bash".into();
    shell.inbox.post(Msg::Link(Some("orca://join/K7VX4P".into())));
    shell.drain();
    assert_eq!(shell.screen, Screen::Join);
    assert_eq!(shell.join_field.text, "orca://join/K7VX4P");
    assert!(shell.starting.is_none(), "nobody is contacted before Join is pressed");
    assert!(shell.opened.is_none());
}

#[tokio::test]
async fn the_player_in_use_is_the_one_chosen_else_the_first_that_is_there() {
    let mut shell = shell();
    assert_eq!(shell.selected(), Player::Spotify);
    shell.statuses = Some(vec![
        PlayerStatus { player: Player::Spotify, presence: Presence::NotRunning, direct: false },
        PlayerStatus { player: Player::Tidal, presence: Presence::Running, direct: false },
        PlayerStatus { player: Player::Qobuz, presence: Presence::Connected, direct: true },
    ]);
    assert_eq!(shell.selected(), Player::Qobuz);
    shell.picked = Some(Player::Tidal);
    assert_eq!(shell.selected(), Player::Tidal);
}

#[tokio::test]
async fn the_compact_player_goes_back_to_the_full_window_when_the_pod_is_gone() {
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("playing"));
    shell.compact(true);
    assert!(matches!(shell.out.last(), Some(Command::Compact { on: true, .. })));
    shell.session_close();
    shell.drain();
    assert!(!shell.compact_on);
    assert!(matches!(shell.out.last(), Some(Command::Compact { on: false, .. })));
}

#[tokio::test]
async fn the_position_knob_is_held_where_it_is_dragged_until_the_pod_follows() {
    use orca_interface::screens::pod::controls::keys;
    let mut shell = shell();
    shell.open = true;
    let mut view = fixture("playing");
    view.playback.duration_ms = 200_000;
    shell.take_view(view);
    shell.slide_to(keys::POSITION, 0.25, false);
    assert_eq!(shell.scrub.map(|held| held.ms), Some(50_000));
    shell.slide_to(keys::POSITION, 0.5, true);
    assert_eq!(shell.scrub.map(|held| held.ms), Some(100_000));
}

#[tokio::test]
async fn the_volume_knob_keeps_to_its_step_and_sends_at_most_every_80_ms() {
    use orca_interface::screens::pod::controls::keys;
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("playing"));
    shell.slide_to(keys::VOLUME, 0.4349, false);
    assert_eq!(shell.level.map(|held| held.level), Some(0.43));
    let sent = shell.volume_sent;
    shell.slide_to(keys::VOLUME, 0.5, false);
    assert_eq!(shell.volume_sent, sent, "a move 80 ms inside the last request waits");
    shell.slide_to(keys::VOLUME, 0.5, true);
    assert!(shell.volume_sent > sent, "the release is always sent");
}

#[tokio::test]
async fn a_sync_slider_keeps_to_its_step_from_its_least() {
    use orca_interface::screens::pod::sync::{Limit, Limits, Presets, keys};
    let mut shell = shell();
    shell.open = true;
    shell.take_view(fixture("playing"));
    let limit = Limit { least: 10.0, most: 110.0, step: 25.0 };
    shell.presets = Some(Presets {
        limits: Limits { threshold_ms: limit, ..Limits::default() },
        ..Presets::default()
    });
    shell.slide_to(keys::THRESHOLD, 0.4, false);
    let held = shell.draft.map(|(tuning, _)| tuning.threshold_ms);
    assert_eq!(held, Some(60.0), "40 of 100 from 10 is 50, the nearest step from 10 is 60");
}

#[tokio::test]
async fn a_screen_change_keeps_the_old_screen_under_the_new_one_while_it_goes() {
    use orca_ui::anim::Tweens;
    use orca_ui::text::Fonts;
    use orca_ui::window::{App, Frame};
    let mut shell = shell();
    shell.intro_owed = crate::store::Owed::None;
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut first = {
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        shell.view(&mut frame)
    };
    let before = crate::router::find_mut(&mut first, "screen").map(|c| c.children.len());
    assert_eq!(before, Some(1), "the first screen is alone: nothing arrives on the first frame");
    shell.screen = Screen::Friends;
    tweens.frame(Instant::now());
    let mut second = {
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        shell.view(&mut frame)
    };
    let after = crate::router::find_mut(&mut second, "screen").map(|c| c.children.len());
    assert_eq!(after, Some(2), "Home is still there while Friends comes in");
    assert!(tweens.moving(), "frames are asked for while the screens cross");
}

#[tokio::test]
async fn a_look_that_finds_what_the_window_holds_leaves_the_window_as_it_is() {
    let mut shell = shell();
    let status =
        PlayerStatus { player: Player::Spotify, presence: Presence::Running, direct: false };
    shell.inbox.post(Msg::Statuses(Ok(vec![status])));
    shell.drain();
    assert!(shell.take_moved(), "the first reading is news");
    assert!(!shell.take_moved(), "asking again says no");
    shell.inbox.post(Msg::Statuses(Ok(vec![status])));
    shell.drain();
    assert!(!shell.take_moved(), "the same reading again changes nothing on show");
    shell.inbox.post(Msg::Statuses(Ok(Vec::new())));
    shell.drain();
    assert!(shell.take_moved(), "another reading does");
}

/// The Pod as a host sees it with one guest, taken by a shell that has it open.
fn hosting() -> Shell {
    let mut shell = shell_with_runtime();
    shell.open = true;
    shell.take_view(fixture("playing"));
    shell
}

fn shell_with_runtime() -> Shell {
    shell()
}

#[tokio::test]
async fn a_guests_menu_opens_from_their_name_and_closes_on_the_next_press_elsewhere() {
    use orca_interface::screens::pod::people::keys;
    use orca_ui::anim::sub;
    let mut shell = hosting();
    let view = shell.view.clone().expect("a view");
    let guest = sub(keys::GUEST, u64::from(view.guests[0].id));
    assert!(shell.people_keys(guest, &view));
    assert!(shell.row.open && shell.row.seat == Some(view.guests[0].id));
    assert!(shell.out.contains(&Command::Focus(keys::ALLOW_QUEUE)), "it opens on its first item");
    // A permission is set and the menu stays.
    assert!(shell.people_keys(keys::ALLOW_QUEUE, &view));
    assert!(shell.row.open);
    // The same name again closes it.
    assert!(shell.people_keys(guest, &view));
    assert!(!shell.row.open);
}

#[tokio::test]
async fn taking_a_guest_out_is_asked_about_once_and_the_menu_forgets_it_on_closing() {
    use orca_interface::screens::pod::people::keys;
    use orca_ui::anim::sub;
    let mut shell = hosting();
    let view = shell.view.clone().expect("a view");
    shell.people_keys(sub(keys::GUEST, u64::from(view.guests[0].id)), &view);
    shell.people_keys(keys::REMOVE, &view);
    assert!(shell.row.removing && shell.row.open, "the item asks to be chosen again");
    shell.row.close();
    assert!(!shell.row.removing, "closing the menu forgets the first choice");
    shell.people_keys(sub(keys::GUEST, u64::from(view.guests[0].id)), &view);
    shell.people_keys(keys::REMOVE, &view);
    shell.people_keys(keys::REMOVE, &view);
    assert!(!shell.row.open, "the second choice removes and closes");
}

#[tokio::test]
async fn offering_the_pod_waits_for_a_build_that_can_hand_it_over() {
    use orca_interface::screens::pod::people::keys;
    use orca_ui::anim::sub;
    let mut shell = hosting();
    let mut view = shell.view.clone().expect("a view");
    view.can_offer = Some("needs_update".into());
    shell.people_keys(sub(keys::GUEST, u64::from(view.guests[0].id)), &view);
    shell.people_keys(keys::OFFER, &view);
    assert!(shell.row.open, "an item that is off leaves the menu open");
    view.can_offer = Some("yes".into());
    shell.people_keys(keys::OFFER, &view);
    assert!(!shell.row.open, "an offer that goes closes the menu");
}

#[tokio::test]
async fn ending_a_pod_somebody_is_in_is_asked_about_once() {
    use orca_interface::screens::pod::people::keys;
    let mut shell = hosting();
    let view = shell.view.clone().expect("a view");
    assert!(shell.people_keys(keys::LEAVE, &view));
    assert!(shell.row.ending && shell.view.is_some(), "the first press asks");
    assert!(shell.people_keys(keys::END_NO, &view));
    assert!(!shell.row.ending && shell.view.is_some());
    shell.people_keys(keys::LEAVE, &view);
    shell.people_keys(keys::END_YES, &view);
    assert!(shell.view.is_none() && shell.screen == Screen::Home, "the second one ends it");
}

#[tokio::test]
async fn an_offer_that_came_out_is_said_once_and_the_first_view_is_not_told() {
    let mut shell = hosting();
    let mut view = shell.view.clone().expect("a view");
    view.offer_past = Some(orca_interface::pod::OfferPast {
        n: 1,
        name: "Friend".into(),
        yours: false,
        outcome: "declined".into(),
    });
    shell.take_view(view.clone());
    assert_eq!(shell.said_now(), Some("Friend declined. You're still the host."));
    shell.said = None;
    shell.take_view(view);
    assert_eq!(shell.said_now(), None, "the same offer is not told again");
}

#[tokio::test]
async fn a_pod_this_side_let_go_stays_as_it_last_stood_for_its_screen_to_fade_from() {
    let mut shell = hosting();
    assert!(shell.row.gone.is_some());
    shell.leave(Screen::Home, false);
    assert!(shell.view.is_none());
    assert!(shell.row.gone.is_some(), "the screen that is leaving is drawn from it");
    assert!(shell.row.last_open.is_none(), "the next Pod has no card of this one");
}

#[tokio::test]
async fn the_window_is_between_its_sizes_until_it_says_it_has_arrived() {
    let mut shell = hosting();
    shell.compact(true);
    assert!(shell.compact_on && shell.switching.is_some());
    assert!(shell.out.iter().any(|c| matches!(c, Command::Compact { on: true, .. })));
}

#[tokio::test]
async fn a_menu_opened_by_the_pointer_has_its_focus_undrawn_and_one_opened_by_a_key_draws_it() {
    use orca_interface::screens::pod::people::keys;
    use orca_ui::anim::sub;
    let mut shell = hosting();
    let view = shell.view.clone().expect("a view");
    let guest = sub(keys::GUEST, u64::from(view.guests[0].id));
    shell.row.pointer = true;
    shell.people_keys(guest, &view);
    assert!(shell.out.contains(&Command::FocusQuiet(keys::ALLOW_QUEUE)));
    shell.row.close();
    shell.out.clear();
    shell.row.pointer = false;
    shell.people_keys(guest, &view);
    assert!(shell.out.contains(&Command::Focus(keys::ALLOW_QUEUE)));
}

#[tokio::test]
async fn what_came_of_asking_to_be_friends_is_said_for_six_seconds_and_the_icon_goes() {
    let mut shell = hosting();
    shell.befriended("orca-1".into(), "Friend", Ok(false));
    assert_eq!(shell.friend_ctx().notice.as_deref(), Some("Friend request sent to Friend"));
    assert!(shell.friend_ctx().known.iter().any(|id| id == "orca-1"));
    shell.befriended("orca-2".into(), "Kai", Ok(true));
    assert_eq!(shell.friend_ctx().notice.as_deref(), Some("You and Kai are friends"));
    shell.befriended("orca-3".into(), "Ren", Err("not_found".into()));
    assert_eq!(
        shell.friend_ctx().notice.as_deref(),
        Some("Nobody has that code, or it's more than a day old.")
    );
    assert!(!shell.friend_ctx().known.iter().any(|id| id == "orca-3"), "a refusal keeps the icon");
    let until = shell.friend_notice_until().expect("a time");
    let left = until.saturating_duration_since(Instant::now());
    assert!(
        left > std::time::Duration::from_millis(5900) && left <= std::time::Duration::from_secs(6)
    );
}

#[tokio::test]
async fn the_players_menu_closes_on_any_other_press() {
    use orca_interface::screens::home::keys;
    let mut shell = shell();
    shell.menu_open = true;
    shell.home_keys(keys::SETTINGS);
    assert!(!shell.menu_open);
    shell.home_keys(keys::PLAYER);
    assert!(shell.menu_open, "the button itself opens it");
    shell.home_keys(keys::PLAYER);
    assert!(!shell.menu_open, "and closes it");
}
