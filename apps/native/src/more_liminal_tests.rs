// <wtl> project: orca | file: apps/native/src/more_liminal_tests.rs | author: watchthelight </wtl>
//! The rules of more_liminal.rs, driven without a window or a network.

use orca_app::liminal::{Fronter, Member, Sign, Snapshot};
use orca_interface::field::Field;
use orca_interface::screens::settings::liminal::{Link, SignView, keys};

use crate::more::tests::shell;
use crate::shell::Shell;
use crate::store;

fn member(name: &str) -> Member {
    Member {
        id: format!("id-{name}"),
        name: name.to_owned(),
        nicknames: vec!["Nick".to_owned()],
        picture: None,
        color: None,
    }
}

fn system(fronting: Option<&str>, shares: bool) -> Snapshot {
    Snapshot {
        username: "geministarlights".to_owned(),
        system_name: "A Stellar Constellation".to_owned(),
        display_name: "Gemini".to_owned(),
        members: vec![member("Sage"), member("Alex")],
        fronting: fronting
            .map(|name| Fronter { member: member(name), since: None })
            .into_iter()
            .collect(),
        shares_front: shares,
        from_window: false,
    }
}

fn typed(shell: &mut Shell, text: &str) {
    shell.more.beyond.liminal_url = Field::new(text);
    shell.sync_liminal();
}

#[tokio::test]
async fn an_address_is_connected_by_its_button_and_only_when_it_is_one() {
    let mut shell = shell();
    typed(&mut shell, "https://example.org/public/x");
    assert!(!shell.more.beyond.liminal.typed_ok);
    assert!(shell.liminal_key(keys::CONNECT));
    assert_eq!(shell.store.liminal_user(), None);
    assert_eq!(shell.core.liminal_state().username, None);

    typed(&mut shell, "https://liminaldid.com/public/GeminiStarlights/");
    assert!(shell.more.beyond.liminal.typed_ok);
    assert!(shell.liminal_key(keys::CONNECT));
    assert_eq!(shell.store.liminal_user().as_deref(), Some("geministarlights"));
    assert_eq!(shell.core.liminal_state().username.as_deref(), Some("geministarlights"));
    assert_eq!(shell.more.beyond.liminal.connected.as_deref(), Some("geministarlights"));
    // Nothing has been read yet, and nothing is said of it.
    assert_eq!(shell.more.beyond.liminal.link, Link::Reading);
    assert_eq!(shell.more.beyond.liminal_url.text, "geministarlights");
}

#[tokio::test]
async fn a_picture_of_the_system_shows_and_the_front_is_not_used_until_asked() {
    let mut shell = shell();
    shell.name = "Bash".to_owned();
    shell.core.liminal_hold(system(Some("Sage"), true));
    shell.liminal_changed();
    let view = &shell.more.beyond.liminal;
    assert_eq!(view.link, Link::Held);
    assert_eq!(view.system, "A Stellar Constellation");
    assert_eq!(view.members, 2);
    assert_eq!(view.fronting, ["Sage"]);
    assert!(!view.follow);
    // Not connected through the button: no user name is kept, so nothing stands in.
    assert_eq!(shell.pod_name(), "Bash");
}

#[tokio::test]
async fn the_fronting_member_stands_for_the_listener_while_asked_and_not_after() {
    let mut shell = shell();
    shell.name = "Bash".to_owned();
    typed(&mut shell, "geministarlights");
    assert!(shell.liminal_key(keys::CONNECT));
    shell.core.liminal_hold(system(Some("Sage"), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Bash", "off until the switch is pressed");

    assert!(shell.liminal_key(keys::FOLLOW));
    assert!(shell.store.flag(store::LIMINAL_FOLLOW, false));
    assert_eq!(shell.pod_name(), "Sage");
    // The front changes: the name follows.
    shell.core.liminal_hold(system(Some("Alex"), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Alex");
    // Nobody is fronting: the listener's own name.
    shell.core.liminal_hold(system(None, true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Bash");
    assert!(shell.more.beyond.liminal.fronting.is_empty());

    shell.core.liminal_hold(system(Some("Sage"), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Sage");
    assert!(shell.liminal_key(keys::FOLLOW));
    assert_eq!(shell.pod_name(), "Bash");
    // The own name was never overwritten.
    assert_eq!(shell.name, "Bash");
}

#[tokio::test]
async fn a_member_name_that_cannot_be_a_pod_name_is_not_used() {
    let mut shell = shell();
    shell.name = "Bash".to_owned();
    typed(&mut shell, "geministarlights");
    shell.liminal_key(keys::CONNECT);
    shell.liminal_key(keys::FOLLOW);
    let long = "N".repeat(60);
    shell.core.liminal_hold(system(Some(&long), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name().chars().count(), store::MAX_NAME);
    shell.core.liminal_hold(system(Some("   "), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Bash");
}

#[tokio::test]
async fn disconnecting_forgets_the_profile_and_puts_the_own_name_back() {
    let mut shell = shell();
    shell.name = "Bash".to_owned();
    typed(&mut shell, "geministarlights");
    shell.liminal_key(keys::CONNECT);
    shell.liminal_key(keys::FOLLOW);
    shell.core.liminal_hold(system(Some("Sage"), true));
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Sage");

    assert!(shell.liminal_key(keys::DISCONNECT));
    assert_eq!(shell.store.liminal_user(), None);
    assert!(!shell.store.flag(store::LIMINAL_FOLLOW, true));
    assert_eq!(shell.pod_name(), "Bash");
    assert_eq!(shell.core.liminal_state().username, None);
    assert_eq!(shell.more.beyond.liminal.link, Link::Off);
    assert_eq!(shell.more.beyond.liminal_url.text, "");
}

#[tokio::test]
async fn signing_in_asks_for_the_window_and_signing_out_lets_it_go() {
    let mut shell = shell();
    assert!(shell.liminal_key(keys::SIGN_IN));
    // The window is asked for, and a listener who is not a Liminal user is not made one.
    assert_eq!(shell.store.liminal_user(), None);
    assert!(shell.store.flag(store::LIMINAL_SIGN, false));
    assert_eq!(shell.core.liminal_state().sign, Sign::Closed);
    assert_eq!(shell.more.beyond.liminal.sign, SignView::Closed);

    assert!(shell.liminal_key(keys::SIGN_OUT));
    assert!(!shell.store.flag(store::LIMINAL_SIGN, true));
    assert_eq!(shell.core.liminal_state().sign, Sign::Off);
    assert_eq!(shell.more.beyond.liminal.sign, SignView::Off);
}

#[tokio::test]
async fn a_press_of_no_key_of_the_section_is_not_taken() {
    let mut shell = shell();
    assert!(!shell.liminal_key(orca_ui::anim::key("settings.something-else")));
}

#[tokio::test]
async fn a_stored_profile_that_is_not_a_name_is_ignored() {
    let mut shell = shell();
    shell.store.set(store::LIMINAL_USER, "../../x");
    assert_eq!(shell.store.liminal_user(), None);
    shell.store.set(store::LIMINAL_USER, " Fine_Name ");
    assert_eq!(shell.store.liminal_user().as_deref(), Some("Fine_Name"));
}

#[tokio::test]
async fn settings_opens_with_the_connected_profile_in_the_field() {
    let mut shell = shell();
    shell.store.set(store::LIMINAL_USER, "sameoldshell");
    shell.more.reset(&shell.store);
    assert_eq!(shell.more.beyond.liminal_url.text, "sameoldshell");
}

#[test]
fn only_the_latest_front_or_restore_can_write_and_reply() {
    let mut jobs = super::PictureJob::default();
    let first = jobs.next();
    let restore = jobs.next();
    let again = jobs.next();
    let mut saved = Vec::new();
    again.write(|| saved.push("current"));
    restore.write(|| saved.push("restored"));
    first.write(|| saved.push("old"));
    assert_eq!(saved, ["current"]);
    assert!(!first.current());
    assert!(!restore.current());
    assert!(again.current());
}

#[tokio::test]
async fn profile_includes_an_active_co_conscious_member_from_the_window() {
    let mut shell = shell();
    let members = serde_json::json!([
        {"id": "a", "name": "A", "currently_fronting": true, "presence_type": "co-conscious"},
        {"id": "b", "name": "B", "currently_fronting": true, "presence_type": "fronting"},
        {"id": "c", "name": "C", "currently_fronting": false, "presence_type": "co-conscious"}
    ]);
    let snapshot =
        orca_app::liminal::snapshot_from_window(&members, &serde_json::json!([]), "test")
            .expect("window snapshot");
    shell.core.liminal_hold(snapshot);
    shell.liminal_changed();
    assert_eq!(shell.more.beyond.liminal.fronting, ["B", "A"]);
}

#[tokio::test]
async fn signed_in_follow_needs_no_public_name_and_ends_on_account_change() {
    let mut shell = shell();
    shell.name = "Own".into();
    let mut signed = system(Some("Sage"), true);
    signed.username.clear();
    signed.from_window = true;
    shell.core.liminal_hold(signed.clone());
    shell.liminal_changed();
    assert!(!shell.liminal_follows());
    assert!(shell.liminal_key(keys::FOLLOW));
    assert_eq!(shell.pod_name(), "Sage");
    assert!(!shell.store.flag(store::LIMINAL_FOLLOW, false));
    signed.fronting[0].member = member("Alex");
    shell.core.liminal_hold(signed.clone());
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Alex");
    signed.members = vec![member("Other")];
    signed.fronting[0].member = member("Other");
    shell.core.liminal_hold(signed);
    // The worker has switched systems but the window has not drained its inbox.
    assert_eq!(shell.pod_name(), "Own");
    shell.liminal_changed();
    assert_eq!(shell.pod_name(), "Own");
    assert!(!shell.liminal_follows());
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Other");
    shell.liminal_key(keys::SIGN_OUT);
    assert_eq!(shell.pod_name(), "Own");
    assert!(!shell.liminal_follows());
}

#[tokio::test]
async fn returning_to_a_public_profile_needs_a_new_choice() {
    let mut shell = shell();
    shell.name = "Listener".into();
    shell.liminal_key(keys::SIGN_IN);
    let mut signed = system(Some("Sage"), true);
    signed.from_window = true;
    signed.username.clear();
    shell.core.liminal_hold(signed);
    shell.liminal_changed();
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Sage");
    typed(&mut shell, "geministarlights");
    shell.liminal_key(keys::CONNECT);
    assert_eq!(shell.core.liminal_state().sign, Sign::Off);
    assert!(!shell.store.flag(store::LIMINAL_SIGN, true));
    shell.core.liminal_hold(system(Some("Alex"), true));
    shell.liminal_changed();
    assert!(!shell.liminal_follows());
    assert_eq!(shell.pod_name(), "Listener");
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Alex");
}

#[tokio::test]
async fn a_public_follow_does_not_authorize_private_sharing() {
    let mut shell = shell();
    shell.name = "Own".into();
    typed(&mut shell, "geministarlights");
    shell.liminal_key(keys::CONNECT);
    shell.core.liminal_hold(system(Some("Alex"), true));
    shell.liminal_changed();
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Alex");
    let mut signed = system(Some("Sage"), true);
    signed.from_window = true;
    shell.core.liminal_hold(signed);
    shell.liminal_changed();
    assert!(!shell.liminal_follows());
    assert_eq!(shell.pod_name(), "Own");
}

#[tokio::test]
async fn chrome_needs_a_press_and_leaves_the_separate_window_available() {
    let mut shell = shell();
    shell.name = "Own".into();
    assert!(!shell.liminal_key(keys::CHROME));
    shell.more.beyond.liminal.chrome_available = true;
    assert_eq!(shell.core.liminal_state().sign, Sign::Off);
    typed(&mut shell, "geministarlights");
    shell.liminal_key(keys::CONNECT);
    shell.core.liminal_hold(system(Some("Public"), true));
    shell.liminal_changed();
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Public");
    assert!(shell.liminal_key(keys::CHROME));
    assert!(shell.more.beyond.liminal.chrome);
    assert_eq!(shell.more.beyond.liminal.sign, SignView::Waiting);
    assert!(!shell.store.flag(store::LIMINAL_SIGN, true));
    assert!(!shell.liminal_follows());
    assert_eq!(shell.pod_name(), "Own");
    let mut signed = system(Some("Private"), true);
    signed.username.clear();
    signed.from_window = true;
    shell.core.liminal_hold(signed);
    shell.liminal_changed();
    assert!(!shell.liminal_follows());
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Private");
    shell.liminal_key(keys::SIGN_OUT);
    assert_eq!(shell.pod_name(), "Own");
    assert!(!shell.liminal_follows());
    assert!(!shell.more.beyond.liminal.chrome);
    shell.liminal_key(keys::SIGN_IN);
    assert!(shell.store.flag(store::LIMINAL_SIGN, false));
    assert!(!shell.core.liminal_state().chrome);
}
