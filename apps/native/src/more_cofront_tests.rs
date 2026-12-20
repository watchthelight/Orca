// <wtl> project: orca | file: apps/native/src/more_cofront_tests.rs | author: watchthelight </wtl>
//! The rules of more_cofront.rs, driven without a window or a network. The members and their
//! pictures are made up.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use orca_app::avatar::Source;
use orca_app::liminal::{Fronter, Member, Snapshot};
use orca_app::{App, Config, Host};
use orca_engine::{Command, GuestSetup, HostSetup, MemoryNet, Pod};
use orca_interface::field::Field;
use orca_interface::screens::settings::liminal::keys;
use tokio::runtime::Handle;

use super::*;
use crate::dev::Dev;
use crate::inbox::Inbox;
use crate::marks::Marks;
use crate::pictures::decode;
use crate::store::Store;

#[derive(Debug)]
struct Here(PathBuf);

impl Host for Here {
    fn data_dir(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn resource_dir(&self) -> Option<PathBuf> {
        None
    }

    fn exit(&self, _code: i32) {}
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("orca-cofront-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn shell_in(folder: &std::path::Path) -> Shell {
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Here(folder.to_owned())), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    Shell::new(core, Arc::new(Inbox::default()), Store::memory(), Dev::default(), marks)
}

fn member(name: &str, color: Option<&str>) -> Member {
    Member {
        id: format!("id-{name}"),
        name: name.to_owned(),
        nicknames: Vec::new(),
        picture: None,
        color: color.map(str::to_owned),
    }
}

fn system(names: &[&str]) -> Snapshot {
    Snapshot {
        username: "geministarlights".to_owned(),
        system_name: "A Stellar Constellation".to_owned(),
        display_name: "Gemini".to_owned(),
        members: names.iter().map(|name| member(name, None)).collect(),
        fronting: names
            .iter()
            .map(|name| Fronter { member: member(name, None), since: None })
            .collect(),
        shares_front: true,
        from_window: false,
    }
}

#[test]
fn cofront_names_keep_whole_names_and_respect_both_protocol_limits() {
    let long = "x".repeat(38);
    let wide = "\u{1f3b5}".repeat(32);
    assert_eq!(system(&[]).front_name(), None);
    assert_eq!(system(&["  ", " A ", "B"]).front_name().as_deref(), Some("A + B"));
    assert_eq!(system(&["A + B", "C", &long]).front_name().as_deref(), Some("A + B + C +1"));
    assert_eq!(system(&[&long, "B"]).front_name(), Some(format!("{} +1", "x".repeat(37))));
    assert_eq!(
        system(&[&wide, "B", "C"]).front_name(),
        Some(format!("{} +2", "\u{1f3b5}".repeat(29)))
    );
    assert_eq!(system(&["A", "B\nC"]).front_name().as_deref(), Some("A +1"));
    assert_eq!(system(&["A", "B", "C"]).front_name().as_deref(), Some("A + B + C"));
}

/// A plain 96 by 96 picture of one color, as the WebP the program keeps.
fn own_webp() -> Vec<u8> {
    let rgba: Vec<u8> = (0..96 * 96).flat_map(|_| [200, 120, 60, 255]).collect();
    picture::keep_pixels(&rgba).expect("a WebP")
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{what}");
}

fn pixel(rgba: &[u8], width: i32, x: i32, y: i32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

#[test]
fn a_front_has_one_key_and_any_change_of_it_has_another() {
    let (a, b, c) = (member("Sage", None), member("Alex", Some("#aa3355")), member("Kit", None));
    let key = key_of(&[&a, &b]);
    assert_eq!(key, key_of(&[&a, &b]));
    assert_ne!(key, key_of(&[&b, &a]), "the order is part of it");
    assert_ne!(key, key_of(&[&a, &b, &c]), "who is in it");
    assert_ne!(key, key_of(&[&a]));
    let mut renamed = b.clone();
    renamed.name = "Alexis".into();
    assert_ne!(key, key_of(&[&a, &renamed]));
    let mut recolored = b.clone();
    recolored.color = Some("#33aa55".into());
    assert_ne!(key, key_of(&[&a, &recolored]));
    let mut new_face = b.clone();
    new_face.picture = Some("https://liminaldid.com/x.png".into());
    assert_ne!(key, key_of(&[&a, &new_face]), "a picture that changed");
    // What the picture does not depend on is not in the key.
    let mut talked = b.clone();
    talked.nicknames = vec!["Lex".into()];
    assert_eq!(key, key_of(&[&a, &talked]));
}

#[test]
fn a_member_color_gives_the_hue_of_the_avatar_and_a_gray_gives_one_of_the_name() {
    let red = hue_of(&member("A", Some("#ff0000")));
    assert!((red - 29.2).abs() < 1.0, "oklch red is at 29 degrees: {red}");
    let green = hue_of(&member("A", Some("#00ff00")));
    assert!((green - 142.5).abs() < 1.0, "{green}");
    let gray = member("Sage", Some("#808080"));
    assert_eq!(hue_of(&gray), hue_of(&member("Sage", None)));
    assert_ne!(hue_of(&member("Sage", None)), hue_of(&member("Alex", None)));
    assert!((0.0..360.0).contains(&hue_of(&member("Sage", Some("nonsense")))));
}

#[test]
fn slices_follow_the_order_and_take_the_pictures_that_were_fetched() {
    let mut a = member("Sage", None);
    a.picture = Some("https://liminaldid.com/a.png".into());
    let b = member("Alex", None);
    let mut have = HashMap::new();
    let one = Picture { width: 1, height: 1, rgba: vec![1, 2, 3, 255] };
    have.insert("https://liminaldid.com/a.png".to_owned(), one.clone());
    let list = slices_of(&[a.clone(), b.clone()], &have);
    assert_eq!(list[0].name, "Sage");
    assert_eq!(list[0].picture, Some(one));
    assert_eq!(list[1].name, "Alex");
    assert_eq!(list[1].picture, None, "no picture: the initial on the color");
    let flipped = slices_of(&[b, a], &have);
    assert_eq!(flipped[0].name, "Alex");
    assert_eq!(flipped[1].name, "Sage");
    // A picture that could not be fetched is no picture, not a failure.
    assert_eq!(slices_of(&[member("Kit", None)], &HashMap::new())[0].picture, None);
}

#[tokio::test]
async fn the_merged_picture_is_kept_as_the_listeners_picture_and_is_a_circle_under_the_limit() {
    let folder = scratch("kept");
    let shell = shell_in(&folder);
    let list: Vec<Slice> = ["Sage", "Alex", "Kit"]
        .iter()
        .enumerate()
        .map(|(at, name)| Slice { name: (*name).into(), hue: 120.0 * at as f64, picture: None })
        .collect();
    let kept = compose_kept(&shell.core, &shell.more.followed.job, &list)
        .expect("it is composed and kept");
    let saved = shell.core.avatar_get().expect("a picture is kept");
    assert_eq!(saved.source, Some(Source::Liminal));
    assert_eq!(saved.bytes, kept.bytes, "what is kept is what is told");
    assert!(saved.bytes.len() <= orca_app::avatar::MAX_AVATAR_BYTES);
    orca_app::avatar::check(&saved.bytes).expect("the check of the avatar path passes");
    let (width, height, rgba) = decode(&saved.bytes).expect("it reads back");
    assert_eq!((width, height), (96, 96));
    // Round: the corners are clear. Cut in three: the slices differ.
    assert_eq!(pixel(&rgba, width, 1, 1)[3], 0);
    assert_eq!(pixel(&rgba, width, 94, 94)[3], 0);
    let top = pixel(&rgba, width, 48, 14);
    let lower_right = pixel(&rgba, width, 78, 66);
    let lower_left = pixel(&rgba, width, 18, 66);
    assert!(top[3] > 200 && lower_right[3] > 200 && lower_left[3] > 200);
    assert_ne!(top[..3], lower_right[..3]);
    assert_ne!(lower_right[..3], lower_left[..3]);
    assert_eq!(kept.from.as_deref(), Some("Liminal"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn six_fronting_still_fit_the_limit_with_the_badge() {
    let folder = scratch("six");
    let shell = shell_in(&folder);
    let list: Vec<Slice> = (0..6)
        .map(|at| Slice { name: format!("M{at}"), hue: 60.0 * at as f64, picture: None })
        .collect();
    let kept = compose_kept(&shell.core, &shell.more.followed.job, &list).expect("composed");
    assert!(kept.bytes.len() <= orca_app::avatar::MAX_AVATAR_BYTES);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn the_sent_picture_is_the_merged_one_while_the_switch_is_on_and_the_own_one_when_off() {
    let folder = scratch("switch");
    let mut shell = shell_in(&folder);
    shell.name = "Bash".to_owned();
    let own = own_webp();
    shell.core.avatar_save("spotify", &own).expect("the listener's own picture");
    shell.more.beyond.liminal_url = Field::new("geministarlights");
    shell.sync_liminal();
    assert!(shell.liminal_key(keys::CONNECT));
    // The switch is off: two are fronting and nothing changes.
    shell.core.liminal_hold(system(&["Sage", "Alex"]));
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 0);
    assert_eq!(shell.core.avatar_get().expect("kept").bytes, own);
    assert_eq!(shell.pod_name(), "Bash");

    assert_eq!(shell.more.beyond.liminal.fronting, ["Sage", "Alex"]);
    // On: the name and merged picture follow the same order.
    assert!(shell.liminal_key(keys::FOLLOW));
    assert_eq!(shell.more.followed.composed, 1);
    assert_eq!(shell.pod_name(), "Sage + Alex");
    until("the merged picture is kept", || {
        shell.core.avatar_get().is_some_and(|saved| saved.source == Some(Source::Liminal))
    })
    .await;
    let merged = shell.core.avatar_get().expect("kept");
    assert_ne!(merged.bytes, own);
    let (w, _, rgba) = decode(&merged.bytes).expect("it reads back");
    // The first is the upper right and the second the lower left, in colors of their own.
    assert_ne!(pixel(&rgba, w, 70, 26)[..3], pixel(&rgba, w, 26, 70)[..3]);

    // Off again: the listener's own picture is what is kept and sent.
    assert!(shell.liminal_key(keys::FOLLOW));
    until("the own picture is back", || {
        shell.core.avatar_get().is_some_and(|saved| saved.source == Some(Source::Spotify))
    })
    .await;
    assert_eq!(shell.core.avatar_get().expect("kept").bytes, own);
    assert_eq!(shell.pod_name(), "Bash");
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn signed_in_picture_is_temporary_and_disconnect_restores_the_listener() {
    let folder = scratch("signed");
    let mut shell = shell_in(&folder);
    shell.name = "Listener".into();
    let own = own_webp();
    shell.core.avatar_save("spotify", &own).expect("own");
    shell.more.beyond.liminal_url = Field::new("geministarlights");
    shell.liminal_key(keys::CONNECT);
    shell.core.liminal_hold(system(&["Public"]));
    shell.liminal_changed();
    shell.liminal_key(keys::FOLLOW);
    assert_eq!(shell.pod_name(), "Public");

    let mut private = system(&["First", "Second"]);
    private.username.clear();
    private.from_window = true;
    shell.core.liminal_hold(private);
    shell.liminal_changed();
    assert!(!shell.liminal_follows());
    assert_eq!(shell.pod_name(), "Listener");
    shell.liminal_key(keys::FOLLOW);
    // Settings can read the saved picture while the new one is being composed.
    let reading = shell.more.followed.job.clone();
    until("signed-in picture", || {
        shell.drain();
        shell.more.beyond.picture.from.as_deref() == Some("Liminal")
    })
    .await;
    assert_eq!(shell.pod_name(), "First + Second");
    let shared = orca_app::avatar::saved_avatar(&shell.core).expect("shared");
    assert_ne!(shared, own);
    assert!(std::fs::read(folder.join("avatar.webp")).expect("on disk") == own);
    assert!(!folder.join("avatar-own.webp").exists());

    let (width, height, rgba) = decode(&own).expect("own picture");
    let before = Kept { from: Some("Spotify".into()), bytes: own.clone(), width, height, rgba };
    shell.picture_reply(Pic::Loaded(reading, Some(before)));
    assert_eq!(shell.more.beyond.picture.from.as_deref(), Some("Liminal"));

    // A Settings read started before disconnect must not put the private picture back.
    let old = shell.more.followed.job.clone();
    let (width, height, rgba) = decode(&shared).expect("shared picture");
    let stale = Kept { from: Some("Liminal".into()), bytes: shared, width, height, rgba };
    shell.liminal_key(keys::DISCONNECT);
    assert_eq!(shell.pod_name(), "Listener");
    assert!(!shell.liminal_follows());
    assert_eq!(shell.core.liminal_state().sign, orca_app::liminal::Sign::Off);
    assert!(shell.core.liminal_state().snapshot.is_none());
    assert!(shell.store.liminal_user().is_none());
    assert_eq!(orca_app::avatar::saved_avatar(&shell.core), Some(own));
    until("own picture in Settings", || {
        shell.drain();
        shell.more.beyond.picture.from.as_deref() == Some("Spotify")
    })
    .await;
    shell.picture_reply(Pic::Loaded(old, Some(stale)));
    assert_eq!(shell.more.beyond.picture.from.as_deref(), Some("Spotify"));
    until("fresh read", || {
        shell.drain();
        shell.more.beyond.picture.ready
    })
    .await;
    assert_eq!(shell.more.beyond.picture.from.as_deref(), Some("Spotify"));
    let _ = std::fs::remove_dir_all(folder);
}

async fn wait_for_picture(shell: &mut Shell, source: &str, own: &[u8]) {
    until("picture in Settings", || {
        shell.drain();
        shell.more.beyond.picture.from.as_deref() == Some(source)
    })
    .await;
    let shared = orca_app::avatar::saved_avatar(&shell.core).expect("picture for peers");
    assert_eq!(shared == own, source == "Spotify");
}

/// Requires explicit Chrome permission. Exercise the Settings handlers in a
/// scratch profile. Never show member data in output or connect to peers.
#[tokio::test]
#[ignore = "requires Chrome approval and a signed-in Liminal system with a fronting picture"]
async fn live_liminal_chrome_switch_and_disconnect() {
    use orca_app::liminal::Sign;
    assert!(std::env::var_os("ORCA_DEV_DATA_DIR").is_none(), "use isolated test data");
    let folder = scratch("chrome");
    let mut shell = shell_in(&folder);
    let inbox = Arc::clone(&shell.inbox);
    shell.core.on_event(move |event| inbox.post(Msg::Event(event.clone())));
    shell.name = "Listener".into();
    let own = own_webp();
    shell.core.avatar_save("spotify", &own).expect("own picture");
    shell.core.start_liminal();
    shell.start_liminal();
    assert!(shell.more.beyond.liminal.chrome_available, "Chrome 144 or later required");
    shell.more.beyond.liminal_url = Field::new("geministarlights");
    shell.sync_liminal();
    shell.liminal_key(keys::CONNECT);
    until("public profile", || {
        shell.drain();
        !shell.more.beyond.liminal.fronting.is_empty()
    })
    .await;
    shell.liminal_key(keys::FOLLOW);
    wait_for_picture(&mut shell, "Liminal", &own).await;
    assert!(
        Some(shell.pod_name()) == shell.core.liminal_state().snapshot.expect("front").front_name()
    );
    println!("Public profile applied. Approve the connection in Chrome.");
    assert!(shell.liminal_key(keys::CHROME));
    wait_for_picture(&mut shell, "Spotify", &own).await;
    tokio::time::timeout(Duration::from_secs(105), async {
        loop {
            shell.drain();
            match shell.core.liminal_state().sign {
                Sign::On => break,
                Sign::Waiting => tokio::time::sleep(Duration::from_millis(100)).await,
                _ => panic!("Chrome did not return a signed-in system"),
            }
        }
    })
    .await
    .expect("Chrome approval and a signed-in system");
    shell.drain();
    assert!(!shell.liminal_follows() && shell.pod_name() == shell.name);
    assert!(!shell.more.beyond.liminal.fronting.is_empty(), "no fronting member");
    shell.liminal_key(keys::FOLLOW);
    wait_for_picture(&mut shell, "Liminal", &own).await;
    assert!(
        Some(shell.pod_name()) == shell.core.liminal_state().snapshot.expect("front").front_name()
    );
    assert!(std::fs::read(folder.join("avatar.webp")).expect("saved picture") == own);
    shell.liminal_key(keys::DISCONNECT);
    wait_for_picture(&mut shell, "Spotify", &own).await;
    assert!(!shell.liminal_follows() && shell.pod_name() == shell.name);
    let state = shell.core.liminal_state();
    assert!(state.sign == Sign::Off && !state.chrome && state.snapshot.is_none());
    assert!(!folder.join("liminal/snapshot.json").exists());
    std::fs::remove_dir_all(folder).expect("remove test data");
}

/// Run with Orca's Liminal window open and signed out. Both the public profile and
/// the signed-out response are live. Only the intervening private identity is made up.
/// No Pod or Friends service is started. Keep private data out of assertion messages.
#[tokio::test]
#[ignore = "requires network and a signed-out Liminal window"]
async fn live_liminal_public_recovery_after_a_simulated_private_front() {
    check_public_recovery(orca_app::liminal::Sign::Waiting).await;
}

#[tokio::test]
#[ignore = "requires network and a closed Liminal window"]
async fn live_liminal_closed_window_recovery() {
    check_public_recovery(orca_app::liminal::Sign::Closed).await;
}

async fn check_public_recovery(expected: orca_app::liminal::Sign) {
    use orca_app::liminal::{Sign, Status};
    use orca_interface::screens::settings::liminal::SignView;

    assert!(std::env::var_os("ORCA_DEV_DATA_DIR").is_none(), "use isolated test data");
    let folder = scratch("public-recovery");
    let mut shell = shell_in(&folder);
    let inbox = Arc::clone(&shell.inbox);
    shell.core.on_event(move |event| inbox.post(Msg::Event(event.clone())));
    shell.name = "Listener".into();
    let own = own_webp();
    shell.core.avatar_save("spotify", &own).expect("saved picture");
    shell.core.start_liminal();
    shell.more.beyond.liminal_url = Field::new("geministarlights");
    shell.sync_liminal();
    shell.liminal_key(keys::CONNECT);
    until("public profile", || {
        shell.drain();
        !shell.more.beyond.liminal.fronting.is_empty()
    })
    .await;
    shell.liminal_key(keys::FOLLOW);
    wait_for_picture(&mut shell, "Liminal", &own).await;
    assert!(
        Some(shell.pod_name()) == shell.core.liminal_state().snapshot.expect("front").front_name()
    );
    println!("Public name and picture applied");

    let mut private = system(&["First", "Second"]);
    private.username.clear();
    private.from_window = true;
    shell.core.liminal_hold(private);
    shell.drain();
    assert!(!shell.liminal_follows() && shell.pod_name() == shell.name);
    wait_for_picture(&mut shell, "Spotify", &own).await;
    shell.liminal_key(keys::FOLLOW);
    wait_for_picture(&mut shell, "Liminal", &own).await;
    assert!(shell.pod_name() == "First + Second");
    assert!(std::fs::read(folder.join("avatar.webp")).expect("on disk") == own);
    println!("Simulated private front required separate consent");

    // Wake the real worker now. The quiet test shell never opens a browser.
    shell.liminal_key(keys::SIGN_IN);
    let expected_view = if expected == Sign::Closed { SignView::Closed } else { SignView::Waiting };
    tokio::time::timeout(Duration::from_secs(75), async {
        loop {
            shell.drain();
            let state = shell.core.liminal_state();
            if state.sign == expected
                && state.status == Status::Synced
                && state.snapshot.is_some_and(|s| !s.from_window)
                && shell.more.beyond.liminal.sign == expected_view
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("expected window state and refreshed public profile");
    assert!(!shell.liminal_follows() && shell.pod_name() == shell.name);
    wait_for_picture(&mut shell, "Spotify", &own).await;
    println!("Listener restored without resuming public sharing");

    shell.liminal_key(keys::FOLLOW);
    wait_for_picture(&mut shell, "Liminal", &own).await;
    shell.liminal_key(keys::DISCONNECT);
    wait_for_picture(&mut shell, "Spotify", &own).await;
    assert!(!shell.liminal_follows() && shell.pod_name() == shell.name);
    let state = shell.core.liminal_state();
    assert_eq!(state.sign, Sign::Off);
    assert!(state.snapshot.is_none() && state.username.is_none());
    assert!(!folder.join("liminal/snapshot.json").exists());
    std::fs::remove_dir_all(folder).expect("remove test data");
}

#[tokio::test]
async fn it_is_made_again_only_when_the_front_changes() {
    let folder = scratch("again");
    let mut shell = shell_in(&folder);
    shell.more.beyond.liminal_url = Field::new("geministarlights");
    shell.sync_liminal();
    shell.liminal_key(keys::CONNECT);
    shell.liminal_key(keys::FOLLOW);

    shell.core.liminal_hold(system(&["Sage", "Alex"]));
    shell.liminal_changed();
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 1, "the same front is not made twice");
    // Who else is a member, or who is near the front, does not change the picture.
    let mut other = system(&["Sage", "Alex"]);
    other.members.push(member("Kit", None));
    shell.core.liminal_hold(other);
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 1);

    shell.core.liminal_hold(system(&["Alex", "Sage"]));
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 2, "the order is part of the picture");
    shell.core.liminal_hold(system(&["Alex", "Sage", "Kit"]));
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 3, "somebody switched in");
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 3);
    shell.core.liminal_hold(system(&["Alex", "Kit"]));
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 4, "somebody switched out");
    // One is fronting: that member's own picture, not a merged one.
    shell.core.liminal_hold(system(&["Alex"]));
    shell.liminal_changed();
    assert_eq!(shell.more.followed.composed, 4);
    assert_eq!(shell.pod_name(), "Alex");
    tokio::time::sleep(Duration::from_millis(400)).await;
    let _ = std::fs::remove_dir_all(&folder);
}

/// Standard base64, for a picture in the Pod's view.
fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n =
            chunk.iter().enumerate().fold(0u32, |n, (at, b)| n | (u32::from(*b) << (16 - 8 * at)));
        for at in 0..4 {
            if at <= chunk.len() {
                out.push(SET[((n >> (18 - 6 * at)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[tokio::test]
async fn the_pictures_of_the_pod_reach_the_seats_chat_and_invitation_as_images() {
    let folder = scratch("faces");
    let mut shell = shell_in(&folder);
    let mut view = orca_interface::pod::PodView::default();
    view.pictures
        .push(orca_interface::pod::PersonPicture { of: 0, webp_base64: base64(&own_webp()) });
    shell.take_pictures(&mut view);
    let first = view.faces.of(0).expect("the merged or own picture is an image").unique_id();
    assert!(view.faces.of(1).is_none(), "nobody else keeps one");
    // The same picture again is the same image, so no fade is begun for it.
    let mut again = view.clone();
    shell.take_pictures(&mut again);
    assert_eq!(again.faces.of(0).map(orca_ui::sk::Image::unique_id), Some(first));
    // A picture that is gone from the Pod is gone from the faces.
    let mut none = orca_interface::pod::PodView::default();
    shell.take_pictures(&mut none);
    assert!(none.faces.of(0).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

/// Exercise both Pod engines, including the guest's actual view and chat seat.
/// No browser, real player or external connection is used.
async fn joined_pair() -> (Pod, Pod) {
    use orca_catalog::{Resolver, SimCatalog};
    use orca_players::SimPlayer;
    use orca_protocol::{Avatar, ProviderKind, invite::Invitation};

    let net = MemoryNet::new(Default::default());
    let catalog = SimCatalog::builder(ProviderKind::Simulated).build();
    let resolver = Arc::new(Resolver::new(Arc::new(catalog)));
    let host = Pod::host(HostSetup {
        name: "Listener".into(),
        avatar: Avatar { hue: 10 },
        app: "Orca test".into(),
        player: Arc::new(SimPlayer::new(Default::default())),
        resolver: resolver.clone(),
        entrance: Arc::new(net.entrance()),
        tuning: Default::default(),
        start_delay_guess_ms: None,
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        seed: 1,
        code_lifetime: orca_engine::CODE_LIFETIME,
        confirm_everyone: false,
        permissions: Default::default(),
        orca_id: None,
        next_dialer: None,
        next_entrance: None,
    })
    .expect("host");
    let mut invite = None;
    until("invitation", || {
        invite = host
            .view()
            .borrow()
            .state
            .invitation
            .as_ref()
            .and_then(|i| i.link.as_deref())
            .and_then(|link| Invitation::parse(link).ok());
        invite.is_some()
    })
    .await;
    let guest = Pod::join(
        GuestSetup {
            name: "Peer".into(),
            avatar: Avatar { hue: 100 },
            app: "Orca test".into(),
            player: Arc::new(SimPlayer::new(Default::default())),
            resolver,
            dialer: Arc::new(net.dialer([7; 32])),
            tuning: Default::default(),
            start_delay_guess_ms: None,
            first_start_delay_guess_ms: None,
            seek_lead_guess_ms: None,
            picture: None,
            seed: 2,
            code_lifetime: orca_engine::CODE_LIFETIME,
            orca_id: None,
            next_dialer: None,
            next_entrance: None,
        },
        invite.expect("invitation"),
    )
    .expect("guest");
    until("guest joined", || guest.view().borrow().state.stage == orca_engine::Stage::Open).await;
    host.command(Command::Chat { text: "Hello".into() }).await.expect("chat");
    (host, guest)
}

async fn received_front(
    host: &Pod,
    guest: &Pod,
    name: &str,
    bytes: Option<&[u8]>,
) -> orca_interface::pod::PodView {
    host.command(Command::Rename { name: name.into() }).await.expect("rename");
    host.command(Command::SetPicture { image: bytes.map(Vec::from) }).await.expect("picture");
    let received = || crate::shell::read_view(&guest.view().borrow()).expect("guest view");
    until("guest received the front", || {
        let view = received();
        view.host.as_ref().is_some_and(|host| host.name == name)
            && view.chat.first().is_some_and(|line| line.who == 0)
            && view.pictures.iter().find(|p| p.of == 0).and_then(|p| p.bytes()).as_deref() == bytes
    })
    .await;
    received()
}

#[tokio::test]
async fn a_peer_loses_the_merged_picture_when_one_member_without_a_picture_remains() {
    let (host, guest) = joined_pair().await;
    let folder = scratch("changing-front");
    let mut sender = shell_in(&folder);
    let mut peer = shell_in(&folder.join("peer"));
    sender.more.beyond.liminal_url = Field::new("geministarlights");
    sender.liminal_key(keys::CONNECT);
    sender.liminal_key(keys::FOLLOW);
    let mut previous = None;
    for names in [
        &["A"][..],
        &["A", "B"],
        &["B", "A"],
        &["B", "A", "C"],
        &["B", "A", "C", "D", "E", "F"],
        &["B"],
    ] {
        sender.core.liminal_hold(system(names));
        sender.liminal_changed();
        assert_eq!(sender.pod_name(), names.join(" + "));
        assert_eq!(sender.more.beyond.liminal.fronting, names);
        let merged = names.len() > 1;
        until("front applied", || {
            sender.drain();
            let current = sender.core.avatar_get().map(|saved| saved.bytes);
            current.is_some() == merged && (!merged || current != previous)
        })
        .await;
        previous = orca_app::avatar::saved_avatar(&sender.core);
        let mut view = received_front(&host, &guest, &sender.pod_name(), previous.as_deref()).await;
        let asked = Instant::now();
        if merged {
            // Stand in for a pending Friends request without contacting the service.
            peer.gaps.pictures_asked.insert("friend".into(), asked);
        }
        let read = peer.friends_begin_load();
        peer.handle(Msg::Friends(
            read,
            Ok(serde_json::json!({
                "friends": [{"id": "friend", "name": sender.pod_name(), "has_picture": merged}]
            })),
        ));
        if let Some(bytes) = &previous {
            peer.handle(Msg::Picture { id: "friend".into(), asked, pixels: decode(bytes) });
        }
        peer.take_pictures(&mut view);
        assert_eq!(view.faces.of(view.host.as_ref().expect("host").id).is_some(), merged, "seat");
        assert_eq!(view.faces.of(view.chat[0].who).is_some(), merged, "Pod Chat");
        assert_eq!(peer.friends.friends[0].person.name, names.join(" + "));
        assert_eq!(peer.friends.friends[0].person.picture.is_some(), merged, "Friends");
    }
    assert!(!peer.gaps.picture_pixels.contains_key("friend"));
    assert!(!peer.gaps.pictures_asked.contains_key("friend"));
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn a_late_picture_cannot_restore_a_previous_front() {
    let folder = scratch("late-front");
    let mut peer = shell_in(&folder);
    let old = Instant::now() - Duration::from_secs(1);
    let reply =
        |asked| Msg::Picture { id: "friend".into(), asked, pixels: Some((2, 2, vec![120; 16])) };
    peer.gaps.pictures_asked.insert("friend".into(), old);
    peer.take_listed(Ok(serde_json::json!([{"host": {"id": "friend", "has_picture": true}}])));
    peer.handle(reply(old));
    let read = peer.friends_begin_load();
    peer.handle(Msg::Friends(
        read,
        Ok(serde_json::json!({
            "friends": [{"id": "friend", "has_picture": false}]
        })),
    ));
    assert!(peer.friends.friends[0].person.picture.is_none());
    assert!(peer.gaps.listed.as_ref().expect("listed")[0].picture.is_some());
    peer.take_listed(Ok(serde_json::json!([])));
    peer.handle(reply(old));
    assert!(!peer.gaps.pictures.contains_key("friend"));
    let new = Instant::now();
    peer.gaps.pictures_asked.insert("friend".into(), new);
    let read = peer.friends_begin_load();
    peer.handle(Msg::Friends(
        read,
        Ok(serde_json::json!({
            "friends": [{"id": "friend", "has_picture": true}]
        })),
    ));
    peer.handle(reply(old));
    assert!(peer.friends.friends[0].person.picture.is_none());
    peer.handle(reply(new));
    assert!(peer.friends.friends[0].person.picture.is_some());
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn a_friends_picture_that_came_again_is_replaced_only_when_it_changed() {
    let folder = scratch("again-friend");
    let mut shell = shell_in(&folder);
    let pixels = |shade: u8| Some((2, 2, vec![shade; 16]));
    let id_of = |shell: &Shell| {
        shell.gaps.pictures.get("friend").cloned().flatten().map(|image| image.unique_id())
    };
    shell.picture_came("friend".into(), pixels(10));
    let first = id_of(&shell).expect("an image");
    shell.picture_came("friend".into(), pixels(10));
    assert_eq!(id_of(&shell), Some(first), "the same pixels: the same image, no fade");
    shell.picture_came("friend".into(), pixels(200));
    let second = id_of(&shell).expect("an image");
    assert_ne!(second, first, "the front changed: a new image");
    shell.picture_came("friend".into(), None);
    assert_eq!(id_of(&shell), Some(second), "a failed read does not take the picture away");
    let _ = std::fs::remove_dir_all(&folder);
}

/// Set ORCA_DEV_COFRONT_DIR to a snapshot from liminal-watch or a folder
/// from liminal-live. Only liminal-watch records the actual front in order.
/// Keep the pictures local and the guest on the in-memory transport.
#[tokio::test]
#[ignore = "needs real pictures saved by hand, outside the repository"]
async fn real_liminal_pictures_read_compose_and_fit() {
    let dir =
        PathBuf::from(std::env::var_os("ORCA_DEV_COFRONT_DIR").expect("ORCA_DEV_COFRONT_DIR"));
    let names = std::fs::read_to_string(dir.join("names.txt")).expect("names.txt");
    let mut slices = Vec::new();
    for (at, row) in names.lines().enumerate() {
        // The watch adds color, picture address and start time after the name.
        let mut fields = row.split('\t');
        let name = fields.next().expect("member name");
        let color = fields.next().filter(|value| *value != "-");
        let picture = std::fs::read(dir.join(format!("{at}.webp")))
            .ok()
            .map(|bytes| pixels_of(&bytes).expect("the program reads the real picture"));
        slices.push(orca_interface::cofront::Slice {
            name: name.into(),
            hue: hue_of(&member(name, color)),
            picture,
        });
    }
    assert!(slices.len() >= 2, "at least two members required");
    let fonts = orca_ui::text::Fonts::new().expect("fonts");
    let (host, guest) = joined_pair().await;
    for count in 2..=slices.len() {
        let names: Vec<_> = slices[..count].iter().map(|s| s.name.as_str()).collect();
        let name = system(&names).front_name().expect("co-front name");
        let composed = orca_interface::cofront::compose(
            &slices[..count],
            picture::SIZE,
            orca_interface::cofront::seam_width(orca_interface::cofront::SENT_SCALE),
            &fonts,
        )
        .expect("composed");
        let kept = picture::keep_pixels(&composed.rgba).expect("kept");
        assert!(kept.len() <= orca_app::avatar::MAX_AVATAR_BYTES, "{count}: {} bytes", kept.len());
        let view = received_front(&host, &guest, &name, Some(&kept)).await;
        let received = view.pictures[0].bytes().expect("guest picture");
        assert!(decode(&received).is_some(), "guest can decode the merged picture");
        println!("{count} slices: {} bytes", kept.len());
    }
}

/// By hand, against the real site, with network and no window: the shell's own path for a
/// followed profile. `ORCA_DEV_COFRONT_PROFILE=<name> ORCA_DEV_COFRONT_OUT=<folder>
/// ORCA_DEV_COFRONT_MINUTES=<n> cargo test -p orca-native real_liminal_front -- --ignored
/// --nocapture`. The worker of orca-app reads the profile on its own schedule (the front every
/// five minutes); each time its answer changes the shell is told, as the program is, and the
/// merged picture is made when the key of the front changed. The shell is told again every few
/// seconds with nothing new, which must not make a picture. The kept pictures are written to the
/// folder (outside the repository: they are real members'). Ends at the time, or when a file
/// named `stop` appears in the folder.
#[tokio::test]
#[ignore = "needs the network and a profile with a real co-front, run by hand"]
async fn real_liminal_front_is_followed_by_the_worker_and_recomposed_once() {
    let profile = std::env::var("ORCA_DEV_COFRONT_PROFILE").expect("ORCA_DEV_COFRONT_PROFILE");
    let out =
        PathBuf::from(std::env::var_os("ORCA_DEV_COFRONT_OUT").expect("ORCA_DEV_COFRONT_OUT"));
    let minutes: u64 =
        std::env::var("ORCA_DEV_COFRONT_MINUTES").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    std::fs::create_dir_all(&out).expect("out");
    let folder = scratch("live");
    let mut shell = shell_in(&folder);
    shell.name = "Bash".to_owned();
    shell.core.start_liminal();
    shell.more.beyond.liminal_url = Field::new(&profile);
    shell.sync_liminal();
    assert!(shell.liminal_key(keys::CONNECT));
    assert!(shell.liminal_key(keys::FOLLOW));
    let log = |line: String| {
        use std::io::Write;
        println!("{line}");
        if let Ok(mut file) =
            std::fs::OpenOptions::new().create(true).append(true).open(out.join("sync.log"))
        {
            let _ = writeln!(file, "{line}");
        }
    };
    let stamp = || {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        format!("{:02}:{:02}:{:02}Z", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
    };
    let end = Instant::now() + Duration::from_secs(minutes * 60);
    let mut version = u64::MAX;
    let mut last_front: Vec<String> = Vec::new();
    let mut kept_before: Option<Vec<u8>> = None;
    let mut kept_count = 0;
    while Instant::now() < end && !out.join("stop").exists() {
        let state = shell.core.liminal_state();
        let changed = state.version != version;
        let composed_before = shell.more.followed.composed;
        // The program calls this when the sync says it changed; here it is also called on every
        // tick, which has to be harmless.
        shell.liminal_changed();
        let composed_now = shell.more.followed.composed;
        let members: Vec<Member> = state
            .snapshot
            .as_ref()
            .map(|s| s.fronting.iter().map(|f| f.member.clone()).collect())
            .unwrap_or_default();
        let front: Vec<String> = members.iter().map(|m| m.name.clone()).collect();
        if changed {
            version = state.version;
            log(format!(
                "{} sync-changed version={} status={:?} fronting={:?} composed={}",
                stamp(),
                state.version,
                state.status,
                front,
                composed_now
            ));
        }
        if front != last_front {
            log(format!("{} FRONT CHANGED {:?} -> {:?}", stamp(), last_front, front));
            last_front = front.clone();
        }
        if composed_now != composed_before {
            let refs: Vec<&Member> = members.iter().collect();
            log(format!("{} COMPOSED #{composed_now} for {:?}", stamp(), front));
            let key = key_of(&refs);
            assert_eq!(shell.more.followed.asked.as_deref(), Some(key.as_str()));
            // Wait for the kept picture to change, then keep a copy to look at.
            for _ in 0..600 {
                if let Some(kept) = shell.core.avatar_get()
                    && kept.source == Some(Source::Liminal)
                    && Some(&kept.bytes) != kept_before.as_ref()
                {
                    kept_count += 1;
                    std::fs::write(out.join(format!("kept-{kept_count}.webp")), &kept.bytes)
                        .expect("write");
                    log(format!("{} kept-{kept_count}.webp {} bytes", stamp(), kept.bytes.len()));
                    kept_before = Some(kept.bytes);
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    log(format!("{} ended, composed {} times", stamp(), shell.more.followed.composed));
    let _ = std::fs::remove_dir_all(&folder);
}
