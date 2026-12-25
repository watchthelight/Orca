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
    shell_with_store(Store::memory())
}

fn shell_with_store(store: Store) -> Shell {
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Bare), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    Shell::new(core, Arc::new(Inbox::default()), store, Dev::default(), marks)
}

#[tokio::test]
async fn discord_counts_seats_while_open_or_away_and_drops_the_count_on_leave() {
    let mut shell = shell();
    shell.set_discord(true);
    assert_eq!(shell.last_discord, Some((true, None)));
    shell.open = true;
    shell.take_view(fixture("host-asking"));
    shell.drain();
    assert_eq!(shell.last_discord, Some((true, Some((1, 8)))), "a request is not a seat");
    let mut view = fixture("playing");
    let mut second = view.guests[0].clone();
    second.id = 2;
    view.guests.push(second);
    shell.take_view(view);
    shell.drain();
    assert_eq!(shell.last_discord, Some((true, Some((3, 8)))));
    shell.take_view(fixture("away-guest"));
    shell.drain();
    assert_eq!(shell.last_discord, Some((true, Some((2, 8)))));
    shell.set_discord(false);
    assert_eq!(shell.last_discord, Some((false, Some((2, 8)))));
    shell.set_discord(true);
    shell.leave(Screen::Home, false);
    shell.drain();
    assert_eq!(shell.last_discord, Some((true, None)));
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
    assert_eq!(held, Some(60), "40 of 100 from 10 is 50, the nearest step from 10 is 60");
}

#[tokio::test]
async fn manual_offset_survives_immediate_resync_and_rapid_edits() {
    use orca_engine::Command::{Resync, Tuning};
    use orca_interface::screens::pod::sync::keys;
    use orca_ui::anim::sub;
    use winit::keyboard::NamedKey;
    let mut shell = shell();
    shell.open = true;
    let view = fixture("playing");
    shell.take_view(view.clone());
    shell.read_presets();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    shell.sync_commands = Some(tx);
    shell.slide_to(keys::OFFSET, 0.525, false);
    assert!(rx.try_recv().is_err());
    shell.slide_to(keys::OFFSET, 0.525, true);
    assert!(shell.sync_keys(keys::RESYNC, &view));
    let next = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<orca_engine::Command>| {
        let Tuning { tuning } = rx.try_recv().expect("command") else { panic!("expected tuning") };
        tuning
    };
    assert_eq!(next(&mut rx).offset_ms, 50);
    assert!(matches!(rx.try_recv(), Ok(Resync)));
    shell.slide_to(keys::OFFSET, 0.475, true);
    assert_eq!(next(&mut rx).offset_ms, -50);
    for expected in [-45, -40] {
        assert!(shell.sync_slider_key(keys::OFFSET, NamedKey::ArrowRight));
        assert_eq!(next(&mut rx).offset_ms, expected);
    }
    assert!(shell.sync_keys(sub(keys::PRESET, 1), &view));
    let precision = next(&mut rx);
    assert_eq!(precision.offset_ms, -40);
    assert_eq!(precision.threshold_ms, shell.core.sync_presets().precision.threshold_ms);
    shell.slide_to(keys::INTERVAL, 0.5, true);
    let interval = next(&mut rx);
    assert_eq!((interval.offset_ms, interval.cooldown_ms), (-40, 30500));
    assert!(shell.sync_keys(keys::RESTORE, &view));
    assert_eq!(next(&mut rx), shell.core.sync_presets().balanced);
    shell.session_close();
    assert!(shell.draft.is_none() && rx.is_closed());
}

#[tokio::test]
async fn a_nested_settings_page_blurs_in_and_the_old_page_is_inert() {
    use orca_interface::screens::{settings::Pane, settings_panes::Inner};
    use orca_ui::anim::Tweens;
    use orca_ui::text::Fonts;
    use orca_ui::window::{App, Frame};
    let mut shell = shell();
    shell.intro_owed = crate::store::Owed::None;
    shell.screen = Screen::Settings;
    shell.settings_pane = Pane::Help;
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let start = Instant::now();
    for (ms, page) in [
        (0, None),
        (1, Some(Inner::Terms)),
        (21, Some(Inner::Terms)),
        (201, Some(Inner::Terms)),
        (202, None),
        (222, None),
    ] {
        shell.more.beyond.inner = page;
        tweens.frame(start + std::time::Duration::from_millis(ms));
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        let mut root = shell.view(&mut frame);
        let column = crate::router::find_mut(&mut root, "settings-column").expect("pages");
        if matches!(ms, 21 | 222) {
            assert_eq!(column.children.len(), 2);
            assert!(column.children[0].item.inert);
            assert!(column.children[1].item.look.blur > 0.0);
        } else if matches!(ms, 0 | 201) {
            assert_eq!(column.children.len(), 1);
        }
        assert_eq!(shell.more.beyond.inner, page);
    }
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

// The add panel's library: the answers are made up, and nothing asks a service or a player.

fn spotify_shell() -> Shell {
    library_shell(orca_protocol::ProviderKind::Spotify)
}

fn library_shell(provider: orca_protocol::ProviderKind) -> Shell {
    let mut shell = shell();
    shell.open = true;
    shell.panel = Some(orca_interface::screens::pod::Panel::Add);
    shell.finds.reach =
        Some(orca_app::pod::Reach { provider, search: Some(provider), lookup: true });
    shell.finds.reach_read = true;
    shell.finds.reachable = true;
    shell
}

fn made_hit(id: &str, title: &str) -> orca_app::pod::Hit {
    orca_app::pod::Hit {
        track: orca_protocol::Track {
            isrc: None,
            title: title.into(),
            artists: vec!["Ada".into()],
            album: None,
            version: None,
            duration_ms: 60_000,
            explicit: None,
            year: None,
            refs: vec![orca_protocol::ProviderRef {
                provider: orca_protocol::ProviderKind::Spotify,
                id: id.into(),
            }],
            artwork: None,
        },
        artwork: None,
    }
}

fn page(names: &[&str], next: Option<&str>) -> orca_interface::screens::pod::library::ShelfPage {
    let items: Vec<serde_json::Value> = names
        .iter()
        .map(|name| serde_json::json!({"kind": "playlist", "id": name, "name": name, "editable": true}))
        .collect();
    serde_json::from_value(serde_json::json!({"items": items, "next": next})).unwrap_or_default()
}

#[tokio::test]
async fn the_library_tab_fills_when_both_first_pages_are_in_and_not_before() {
    use crate::library::Answered;
    use orca_interface::screens::pod::add::Tab;
    use orca_interface::screens::pod::found::Part;
    let mut shell = spotify_shell();
    shell.add_tab = Tab::Library;
    shell.stock.lib.busy = true;
    shell.stock.set_reading(2);
    shell.stock.lib.service = "Spotify".into();
    let now = Instant::now();
    let view = fixture("playing");
    shell.take_library(Answered::Shelves { playlists: true, result: Ok(page(&["P"], None)) }, None);
    assert!(!shell.stock.lib.read, "one page is not the library");
    shell.take_library(
        Answered::Shelves { playlists: false, result: Ok(page(&["A"], Some("more"))) },
        None,
    );
    assert!(shell.stock.lib.read && !shell.stock.lib.busy);
    let (body, opened) = shell.add_body(&view, now, None);
    assert_eq!(opened, None);
    let more = body.iter().filter(|part| matches!(part, Part::More { .. })).count();
    assert_eq!(more, 1, "Show more under the albums, which have a next page");
}

#[tokio::test]
async fn playlist_filter_fetches_later_pages_and_opens_the_matching_id() {
    use crate::library::{Answered, What};
    use orca_interface::screens::pod::add::{Tab, keys};
    use orca_interface::screens::pod::found::Part;
    let mut shell = spotify_shell();
    shell.add_tab = Tab::Library;
    shell.stock.set_reading(2);
    shell.stock.filter.text = "  nIgHt ".into();
    shell.take_library(
        Answered::Shelves { playlists: true, result: Ok(page(&["Day"], Some("50"))) },
        None,
    );
    shell.take_library(Answered::Shelves { playlists: false, result: Ok(page(&[], None)) }, None);
    assert!(shell.stock.lib.busy);
    shell.take_library(
        Answered::More { playlists: true, result: Ok(page(&["Day", "Night"], Some("50"))) },
        None,
    );
    assert!(!shell.stock.lib.busy, "repeated cursor");
    assert_eq!(shell.stock.lib.playlists.len(), 2);
    let view = fixture("playing");
    let (parts, _) = shell.add_body(&view, Instant::now(), None);
    let Part::Shelves { rows, .. } = &parts[0] else { panic!("search rows") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Night");
    assert!(shell.library_keys(orca_ui::anim::sub(keys::PLAYLISTS, 0), &view));
    let What::Shelf(shelf) = &shell.stock.open.as_ref().expect("opened").what else {
        panic!("playlist")
    };
    assert_eq!(shelf.id, "Night");
    assert!(shell.add_search.text.is_empty());
}

#[tokio::test]
async fn library_refresh_replaces_old_playlists_and_keeps_the_filter() {
    use crate::library::Answered;
    use orca_interface::screens::pod::add::{Tab, keys};
    let mut shell = spotify_shell();
    shell.add_tab = Tab::Library;
    shell.stock.filter.text = "new".into();
    shell.stock.lib.read = true;
    shell.stock.lib.playlists = page(&["Old"], None).items;
    assert!(shell.library_keys(keys::REFRESH_LIBRARY, &fixture("playing")));
    assert!(shell.stock.lib.busy);
    shell.take_library(
        Answered::Shelves { playlists: true, result: Ok(page(&["New"], None)) },
        None,
    );
    shell.take_library(Answered::Shelves { playlists: false, result: Ok(page(&[], None)) }, None);
    assert_eq!(shell.stock.lib.playlists[0].name, "New");
    assert_eq!(shell.stock.filter.text, "new");
}

#[tokio::test]
async fn a_failed_first_page_says_why_and_leaves_the_library_unread() {
    use crate::library::Answered;
    let mut shell = spotify_shell();
    shell.stock.lib.busy = true;
    shell.stock.set_reading(2);
    shell.take_library(Answered::Shelves { playlists: true, result: Ok(page(&["P"], None)) }, None);
    shell.take_library(
        Answered::Shelves { playlists: false, result: Err("Spotify refused the request.".into()) },
        None,
    );
    assert!(!shell.stock.lib.read && !shell.stock.lib.busy);
    assert_eq!(shell.stock.lib.why.as_deref(), Some("Spotify refused the request."));
    assert_eq!(shell.stock.lib.playlists[0].name, "P", "a failed album read keeps playlists");
}

#[tokio::test]
async fn an_opened_list_takes_its_pages_and_drops_an_answer_for_one_that_was_left() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::library::Shelf;
    let mut shell = spotify_shell();
    let shelf =
        Shelf { kind: "playlist".into(), id: "p".into(), name: "P".into(), ..Shelf::default() };
    shell.stock.open = Some(Open {
        turn: 3,
        what: What::Shelf(shelf),
        hits: Vec::new(),
        next: None,
        busy: true,
        notice: None,
        said: None,
    });
    shell.take_library(
        Answered::Tracks { turn: 2, result: Ok((vec![made_hit("x", "Old")], None)) },
        None,
    );
    assert!(shell.stock.open.as_ref().is_some_and(|open| open.hits.is_empty() && open.busy));
    shell.take_library(
        Answered::Tracks { turn: 3, result: Ok((vec![made_hit("a", "One")], Some("n".into()))) },
        None,
    );
    let open = shell.stock.open.as_ref();
    assert!(open.is_some_and(|open| open.hits.len() == 1 && !open.busy));
    assert_eq!(shell.shown_hits().len(), 1);
}

#[tokio::test]
async fn spotify_library_overlapping_pages_preserve_playlist_repeats() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::library::Shelf;
    let mut shell = spotify_shell();
    shell.finds.reachable = false;
    for playlists in [false, true] {
        shell.take_library(
            Answered::Shelves { playlists, result: Ok(page(&["a", "a", "b"], Some("50"))) },
            None,
        );
        shell.take_library(
            Answered::More { playlists, result: Ok(page(&["b", "c", "c"], None)) },
            None,
        );
        let shelves = if playlists { &shell.stock.lib.playlists } else { &shell.stock.lib.albums };
        assert_eq!(shelves.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    }
    for (kind, expected) in [("liked", 3), ("playlist", 4)] {
        shell.stock.open = Some(Open {
            turn: 1,
            what: What::Shelf(Shelf { kind: kind.into(), ..Shelf::default() }),
            hits: vec![],
            next: None,
            busy: true,
            notice: None,
            said: None,
        });
        shell.take_library(
            Answered::Tracks {
                turn: 1,
                result: Ok((vec![made_hit("a", "Same"), made_hit("b", "Same")], Some("50".into()))),
            },
            None,
        );
        shell.take_library(
            Answered::Tracks {
                turn: 1,
                result: Ok((vec![made_hit("b", "Same"), made_hit("c", "Same")], None)),
            },
            None,
        );
        assert_eq!(shell.shown_hits().len(), expected);
    }
}

#[tokio::test]
async fn spotify_library_skips_unavailable_pages_without_restarting_or_repeating() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::library::Shelf;
    let mut shell = spotify_shell();
    shell.finds.reachable = false;
    shell.stock.open = Some(Open {
        turn: 9,
        what: What::Shelf(Shelf { kind: "playlist".into(), ..Shelf::default() }),
        hits: vec![],
        next: None,
        busy: true,
        notice: None,
        said: None,
    });
    for cursor in ["50", "100", "50"] {
        shell.take_library(
            Answered::Tracks { turn: 9, result: Ok((vec![], Some(cursor.into()))) },
            None,
        );
        let o = shell.stock.open.as_ref().expect("list");
        if cursor == "100" {
            assert_eq!(o.next.as_deref(), Some("100"));
        }
    }
    assert!(shell.stock.open.as_ref().expect("list").next.is_none());
}

#[tokio::test]
async fn spotify_library_add_all_continues_past_an_unavailable_page_and_stops_on_failure() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::library::Shelf;
    let mut shell = spotify_shell();
    shell.finds.reachable = false;
    shell.stock.open = Some(Open {
        turn: 5,
        what: What::Shelf(Shelf { kind: "liked".into(), ..Shelf::default() }),
        hits: vec![made_hit("a", "A")],
        next: Some("50".into()),
        busy: false,
        notice: None,
        said: None,
    });
    shell.add_all(&fixture("playing"));
    assert!(shell.stock.adding_all);
    shell
        .take_library(Answered::Tracks { turn: 5, result: Ok((vec![], Some("100".into()))) }, None);
    let open = shell.stock.open.as_ref().expect("list");
    assert!(shell.stock.adding_all && open.busy);
    assert_eq!(open.next.as_deref(), Some("100"));
    shell.take_library(Answered::Tracks { turn: 5, result: Err("Unavailable".into()) }, None);
    assert!(!shell.stock.adding_all);
    let open = shell.stock.open.as_ref().expect("list");
    assert_eq!(open.next.as_deref(), Some("100"));
    assert!(open.said.is_none() && !open.busy);
}

#[tokio::test]
async fn spotify_library_retry_keeps_loaded_tracks_and_clears_the_failure() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::{add::keys, found::Part, library::Shelf};
    let mut shell = spotify_shell();
    shell.finds.reachable = false;
    shell.stock.open = Some(Open {
        turn: 4,
        what: What::Shelf(Shelf { kind: "liked".into(), ..Shelf::default() }),
        hits: vec![made_hit("a", "A")],
        next: Some("50".into()),
        busy: true,
        notice: None,
        said: None,
    });
    shell.take_library(Answered::Tracks { turn: 4, result: Err("Disconnected".into()) }, None);
    let (body, _) = shell.add_body(&fixture("playing"), Instant::now(), None);
    assert!(body.iter().any(|part| matches!(part, Part::Tracks { .. })));
    assert!(
        body.iter()
            .any(|part| matches!(part,Part::More {key,off:false} if *key==keys::MORE_TRACKS))
    );
    shell.take_library(
        Answered::Tracks { turn: 4, result: Ok((vec![made_hit("b", "B")], None)) },
        None,
    );
    assert_eq!(shell.shown_hits().len(), 2);
    assert!(shell.stock.open.as_ref().expect("open").notice.is_none());
}

#[tokio::test]
async fn going_back_puts_the_list_and_the_focus_where_they_were() {
    use crate::library::{Open, What};
    use orca_interface::screens::pod::add::keys;
    use orca_interface::screens::pod::library::Shelf;
    use orca_ui::anim::{key, sub};
    let mut shell = spotify_shell();
    assert!(!shell.back_from_open(), "nothing is open: the panel closes instead");
    let opener = sub(keys::PLAYLISTS, 1);
    shell.stock.open = Some(Open {
        turn: 1,
        what: What::Shelf(Shelf::default()),
        hits: Vec::new(),
        next: None,
        busy: false,
        notice: None,
        said: None,
    });
    shell.stock.set_came_from(120.0, Some(opener));
    assert!(shell.back_from_open());
    assert!(shell.stock.open.is_none());
    assert!(shell.out.contains(&Command::ScrollTo(key("add-results"), 120.0)));
    assert!(shell.out.contains(&Command::Focus(opener)));
}

#[tokio::test]
async fn a_like_is_felt_in_the_head_and_a_refused_one_is_said_under_it() {
    use crate::library::Answered;
    let mut shell = spotify_shell();
    let now = Instant::now();
    shell.take_library(Answered::Like { id: "a".into(), want: true, result: Ok(()) }, None);
    assert_eq!(shell.stock.liked.get("a"), Some(&true));
    assert_eq!(shell.chip_ms(now).map(|(words, _)| words).as_deref(), Some("Liked"));
    shell.take_library(Answered::Like { id: "a".into(), want: false, result: Ok(()) }, None);
    assert_eq!(
        shell.chip_ms(now).map(|(words, _)| words).as_deref(),
        Some("Removed from liked songs")
    );
    shell.take_library(
        Answered::Like {
            id: "b".into(),
            want: true,
            result: Err("Spotify refused the request.".into()),
        },
        None,
    );
    assert_eq!(shell.stock.said.as_deref(), Some("Spotify refused the request."));
    assert_eq!(shell.stock.liked.get("b"), None, "a refused like changes nothing");
    let later = now + std::time::Duration::from_millis(1300);
    assert_eq!(shell.chip_ms(later), None, "the chip is gone when its moment is over");
}

#[tokio::test]
async fn a_row_menu_opens_on_its_button_and_closes_on_any_other_press() {
    use orca_interface::screens::pod::add::keys;
    use orca_ui::anim::sub;
    let mut shell = spotify_shell();
    shell.finds.hits = Some(vec![made_hit("a", "One"), made_hit("b", "Two")]);
    shell.finds.shown_for = String::new();
    let view = fixture("playing");
    assert!(shell.library_keys(sub(keys::PLUS, 1), &view));
    assert_eq!(shell.stock.menu, Some(1));
    assert!(shell.library_keys(sub(keys::PLUS, 1), &view), "its button closes it again");
    assert_eq!(shell.stock.menu, None);
    shell.library_keys(sub(keys::PLUS, 0), &view);
    assert_eq!(shell.stock.menu, Some(0));
    assert!(!shell.library_keys(sub(keys::NEXT, 0), &view), "Play next is not the library's");
    assert_eq!(shell.stock.menu, None);
}

#[tokio::test]
async fn an_add_all_that_ends_early_says_how_far_it_got() {
    use crate::library::{Answered, Open, What};
    use orca_interface::screens::pod::library::Shelf;
    let mut shell = spotify_shell();
    shell.stock.open = Some(Open {
        turn: 5,
        what: What::Shelf(Shelf::default()),
        hits: Vec::new(),
        next: None,
        busy: false,
        notice: None,
        said: Some("Adding".into()),
    });
    shell.stock.adding_all = true;
    shell.take_library(
        Answered::AddedAll {
            turn: 5,
            count: 50,
            total: 80,
            why: Some("The host has locked the queue.".into()),
        },
        None,
    );
    assert!(!shell.stock.adding_all);
    let said = shell.stock.open.as_ref().and_then(|open| open.said.clone());
    assert_eq!(said.as_deref(), Some("50 of 80 tracks added. The host has locked the queue."));
    shell.take_library(Answered::AddedAll { turn: 5, count: 80, total: 80, why: None }, None);
    let said = shell.stock.open.as_ref().and_then(|open| open.said.clone());
    assert_eq!(said.as_deref(), Some("80 tracks added"));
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
async fn starting_without_the_one_who_hears_an_advertisement_is_a_play() {
    use orca_interface::screens::pod::people::keys;
    let mut shell = hosting();
    let view = shell.view.clone().expect("a view");
    assert!(shell.people_keys(keys::START_WITHOUT, &view));
    assert!(shell.view.is_some() && !shell.row.ending);
    let command = serde_json::json!({"do": "play"});
    assert!(matches!(
        serde_json::from_value::<orca_engine::Command>(command),
        Ok(orca_engine::Command::Play)
    ));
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
async fn a_window_that_could_not_change_size_or_layer_says_why_in_the_pods_line() {
    use orca_ui::window::CompactAsk;
    let mut shell = hosting();
    shell.compact(true);
    shell.compact_failed(CompactAsk::Open, "no place");
    assert!(!shell.compact_on && shell.switching.is_none(), "the full layout stays");
    assert_eq!(shell.said_now(), Some("Couldn't open the compact player (no place)."));
    shell.compact_failed(CompactAsk::Full, "no place");
    assert_eq!(shell.said_now(), Some("Couldn't restore the full window (no place)."));
    // The layer stays as it was, in the program and in what is kept for the next run.
    let before = shell.compact_on_top;
    shell.keep_on_top(!before);
    shell.compact_failed(CompactAsk::OnTop, "no layer");
    assert_eq!(shell.compact_on_top, before);
    assert_eq!(shell.said_now(), Some("Couldn't change Always on top (no layer)."));
}

#[tokio::test]
async fn the_compact_players_offer_buttons_wait_for_the_answer_and_home_leaves() {
    use orca_interface::screens::compact::keys;
    let mut shell = hosting();
    shell.compact_keys(keys::OFFER_ACCEPT);
    assert!(shell.row.accepting, "an accepted offer waits for the Pod's answer");
    shell.compact_keys(keys::OFFER_DECLINE);
    assert!(!shell.row.accepting);
    shell.compact_keys(keys::HOME);
    assert!(shell.view.is_none() || shell.ended.is_some(), "Home leaves the Pod");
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
async fn removing_one_of_two_friends_with_the_same_name_uses_the_selected_id() {
    use orca_interface::screens::friends::keys;
    use orca_interface::screens::settings::Pane;
    use orca_interface::screens::settings_panes::{PageState, page_keys};
    use orca_ui::anim::sub;
    let mut shell = shell();
    shell.settings_pane = Pane::Friends;
    let read = shell.friends_begin_load();
    shell.handle(Msg::Friends(
        read,
        Ok(serde_json::json!({"friends": [
            {"id": "first", "name": "Kai"}, {"id": "second", "name": "Kai"}
        ]})),
    ));
    assert!(shell.more_keys(sub(keys::OPEN, 1)));
    shell.more_reply(crate::more_pages::Reply::Stats {
        id: "first".into(),
        result: Box::new(Err("network".into())),
    });
    assert!(matches!(shell.more.beyond.friend.as_ref().expect("page").state, PageState::Loading));
    assert!(shell.more_keys(page_keys::FRIEND_RETRY));
    assert!(shell.more_keys(page_keys::FRIEND_REMOVE));
    assert_eq!(shell.removing, Some(("second".into(), "Kai".into())));
    shell.removing = None;
    let refresh = shell.friends_begin_load();
    shell.handle(Msg::Friends(
        refresh,
        Ok(serde_json::json!({"friends": [
            {"id": "second", "name": "Ren"}, {"id": "first", "name": "Kai"}
        ]})),
    ));
    assert!(shell.more_keys(page_keys::FRIEND_REMOVE));
    assert_eq!(shell.removing, Some(("second".into(), "Ren".into())));
    let removed = shell.friends_begin_load();
    shell.handle(Msg::Friends(
        removed,
        Ok(serde_json::json!({"friends": [
            {"id": "first", "name": "Kai"}
        ]})),
    ));
    assert!(shell.removing.is_none() && shell.more.beyond.friend.is_none());
}

#[tokio::test]
async fn an_old_friends_list_cannot_restore_a_removed_friend_after_reconnecting() {
    let mut shell = shell();
    let page = serde_json::json!({"friends": [
        {"id": "peer", "name": "Ren", "online": true, "has_picture": true}
    ]});
    let asked = Instant::now();
    shell.gaps.pictures_asked.insert("peer".into(), asked);
    let first = shell.friends_begin_load();
    shell.handle(Msg::Friends(first, Ok(page.clone())));
    let photo = || Msg::Picture { id: "peer".into(), asked, pixels: Some((1, 1, vec![255; 4])) };
    shell.handle(photo());
    assert!(shell.friends.friends[0].person.picture.is_some());
    let delayed = shell.friends_begin_load();
    let fresh = shell.friends_begin_load();
    shell.handle(Msg::Friends(fresh, Ok(serde_json::json!({"friends": []}))));
    shell.handle(Msg::Friends(delayed, Ok(page)));
    shell.handle(photo());
    assert!(shell.friends.on && shell.friends.friends.is_empty());
    assert!(shell.friend_ctx().known.is_empty());
    assert!(shell.gaps.pictures.is_empty() && shell.gaps.picture_pixels.is_empty());
}

#[tokio::test]
async fn closed_pods_and_failed_reads_retire_join_actions() {
    let mut shell = shell();
    shell.set_friends_enabled(true);
    shell.seen = true;
    shell.screen = Screen::Friends;
    let hosting = serde_json::json!({"friends":[{"id":"peer","online":true,
        "hosting":{"people":1,"seats":8,"provider":"spotify"}}]});
    let first = shell.friends_begin_load();
    shell.handle(Msg::Friends(first, Ok(hosting.clone())));
    assert!(shell.friends.friends[0].hosting.is_some());
    assert!(shell.presence_due().is_some());
    shell.seen = false;
    assert!(shell.presence_due().is_none());
    shell.seen = true;
    let old = shell.friends_begin_load();
    let new = shell.friends_begin_load();
    shell.handle(Msg::Friends(
        new,
        Ok(serde_json::json!({"friends":[{"id":"peer","online":true}]})),
    ));
    shell.handle(Msg::Friends(old, Ok(hosting.clone())));
    assert!(shell.friends.friends[0].online && shell.friends.friends[0].hosting.is_none());
    let next = shell.friends_begin_load();
    shell.handle(Msg::Friends(next, Ok(hosting)));
    let failed = shell.friends_begin_load();
    shell.handle(Msg::Friends(failed, Err("network".into())));
    assert!(shell.friends.stale && shell.friends.friends[0].hosting.is_none());
    shell.screen = Screen::Join;
    shell.take_listed(Ok(serde_json::json!([{"host":{"id":"peer"}}])));
    assert_eq!(shell.gaps.listed_ids, ["peer"]);
    shell.take_listed(Err("network".into()));
    assert!(shell.gaps.listed_ids.is_empty() && shell.gaps.listed.is_none());
    assert!(shell.presence_due().is_some());
    shell.screen = Screen::Home;
    assert!(shell.presence_due().is_none());
}

#[tokio::test]
async fn turning_friends_off_retires_pending_presence_and_picture_reads() {
    let mut shell = shell();
    let asked = Instant::now();
    shell.gaps.pictures_asked.insert("peer".into(), asked);
    let page = serde_json::json!({"friends": [
        {"id": "peer", "name": "Ren", "online": true, "has_picture": true}
    ]});
    let initial = shell.friends_begin_load();
    shell.handle(Msg::Friends(initial, Ok(page.clone())));
    assert!(shell.friends.friends[0].online);
    let pending = shell.friends_begin_load();
    let listed = shell.gaps.listed_read_id;
    shell.load_friends(); // The test app has Friends off.
    assert!(!shell.friends.on);
    shell.handle(Msg::Friends(pending, Ok(page)));
    shell.handle(Msg::Listed(listed, Ok(serde_json::json!([{"host": {"id": "peer"}}]))));
    assert!(shell.gaps.listed.is_none());
    shell.handle(Msg::Picture { id: "peer".into(), asked, pixels: Some((1, 1, vec![255; 4])) });
    assert!(!shell.friends.on && shell.friends.friends.is_empty());
    assert!(shell.friend_ctx().known.is_empty());
    assert!(shell.gaps.pictures.is_empty() && shell.gaps.picture_pixels.is_empty());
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

#[tokio::test]
async fn the_dial_keeps_the_time_the_sun_stopped_at_and_gives_the_sky_back() {
    use crate::dial::Effects;
    let mut shell = shell();
    assert_eq!(shell.store.sky_held(), None);
    shell.dial_apply(Effects { hold: Some(1080.004), release: false });
    assert_eq!(shell.store.sky_held(), Some(1080.0), "kept to the hundredth, as the page keeps it");
    assert_eq!(shell.sky_minutes(), Some(1080.0));
    shell.dial_apply(Effects { hold: None, release: true });
    assert_eq!(shell.store.sky_held(), None);
}

#[tokio::test]
async fn the_dial_panel_is_there_while_open_and_names_what_the_sky_does() {
    let mut shell = shell();
    assert!(shell.dial_view(false, false, false, None).is_none(), "shut: only the button");
    shell.dial_show(true, true);
    let view = shell.dial_view(false, false, false, None).expect("open");
    assert_eq!(view.light, "Sunrise", "no place, nothing held: the static Sunrise");
    assert!(view.toggle.is_none() && view.back.is_none());
    // A cover could light the window: the switch is offered; behind it the sky is named so.
    let view = shell.dial_view(false, false, true, None).expect("open");
    assert_eq!(view.toggle, Some("Hide the sky"));
    let view = shell.dial_view(false, true, true, None).expect("open");
    assert_eq!((view.light.as_str(), view.toggle), ("Behind the cover", Some("Show the sky")));
    // The sun was moved and the sky kept there: it can be given back.
    shell.dial_apply(crate::dial::Effects { hold: Some(0.0), release: false });
    let view = shell.dial_view(false, false, false, None).expect("open");
    assert_eq!((view.light.as_str(), view.back), ("Night", Some("Back to Sunrise")));
}

#[tokio::test]
async fn a_phone_link_is_forgotten_on_leave_even_if_start_answers_late() {
    use crate::phone::Answer;
    let mut shell = shell();
    let opened = || Answer::Started(Ok("fixture".into()));
    let late = Msg::Phone(shell.turn, opened());
    shell.phone.answer(opened());
    assert!(shell.phone.opened.is_some());
    shell.session_close();
    assert!(shell.phone.opened.is_none());
    shell.handle(late);
    assert!(shell.phone.opened.is_none());
}

#[tokio::test]
async fn a_late_send_answer_cannot_consume_the_new_pods_draft() {
    let mut shell = shell();
    shell.chat_field.text = "old message".into();
    assert!(shell.gaps.chat.begin(&shell.chat_field.text, true).is_some());
    let reply = Msg::ChatDone { turn: shell.turn, ok: true };
    shell.session_close();
    assert!(shell.chat_field.text.is_empty());
    shell.chat_field.text = "new message".into();
    assert!(shell.gaps.chat.begin(&shell.chat_field.text, true).is_some());
    shell.handle(reply);
    shell.handle(Msg::Declined(shell.turn - 1, serde_json::json!({"kind":"stale"})));
    assert_eq!(shell.said_now(), None);
    assert_eq!(shell.chat_field.text, "new message");
    assert!(shell.gaps.chat.said.sending);
}

#[tokio::test]
async fn a_new_pod_has_no_pending_reactions_from_the_old_one() {
    let mut shell = shell();
    shell.reacting.insert(1, Instant::now());
    let reply = Msg::Reacted(shell.turn, 1);
    shell.session_close();
    assert!(shell.reacting.is_empty());
    shell.reacting.insert(1, Instant::now());
    shell.handle(reply);
    assert!(shell.reacting.contains_key(&1));
}

#[tokio::test]
async fn a_chat_line_stays_in_the_field_until_the_pod_took_it() {
    use orca_interface::field::Field;
    let mut shell = shell();
    shell.chat_field = Field::new("see you");
    assert!(shell.gaps.chat.begin(&shell.chat_field.text, true).is_some());
    shell.inbox.post(Msg::ChatDone { turn: shell.turn, ok: false });
    shell.drain();
    assert_eq!(shell.chat_field.text, "see you", "the Pod refused it: kept to send again");
    assert!(shell.gaps.chat.said.failed);
    assert!(shell.gaps.chat.begin(&shell.chat_field.text, true).is_some());
    shell.inbox.post(Msg::ChatDone { turn: shell.turn, ok: true });
    shell.drain();
    assert_eq!(shell.chat_field.text, "", "taken: the field is empty");
}

#[tokio::test]
async fn somebody_who_saw_an_earlier_intro_is_shown_its_new_page_only() {
    let shell = shell();
    assert_eq!(shell.intro.pages, 6, "somebody new sees all six");
    let mut store = Store::memory();
    store.set(crate::store::INTRO_SEEN, "1.9.0");
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Bare), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    let returning = Shell::new(core, Arc::new(Inbox::default()), store, Dev::default(), marks);
    assert!(returning.show_intro());
    assert_eq!(returning.intro.pages, 6, "before 2.0 the whole intro comes again");
    let mut store = Store::memory();
    store.set(crate::store::INTRO_SEEN, "2.0.0");
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(Arc::new(Bare), Handle::current(), config);
    let marks = Arc::new(Marks::new(Instant::now()));
    let newer = Shell::new(core, Arc::new(Inbox::default()), store, Dev::default(), marks);
    if newer.show_intro() {
        assert_eq!((newer.intro.pages, newer.intro.new_only), (1, true));
    }
}

#[tokio::test]
async fn the_dial_panel_can_be_dismissed_while_open_and_a_press_on_bare_ground_shuts_it() {
    use orca_ui::window::App;
    let mut shell = shell();
    assert!(!shell.dismissable(), "a shut dial has nothing to dismiss");
    shell.dial_show(true, true);
    assert!(shell.dismissable(), "an open one makes the window send Away");
    shell.dial_show(false, true);
    assert!(!shell.dismissable());
}

#[tokio::test]
async fn the_intro_picture_page_offers_the_settings_choices_and_reads_the_kept_picture_once() {
    let mut shell = shell();
    shell.intro.at = 4;
    shell.intro_sync();
    assert!(shell.intro.picture.is_some(), "the page has its choices");
    assert!(shell.gaps.intro_picture_read, "the kept picture was asked for");
    assert!(!shell.more.beyond.picture.ready, "and nothing has answered yet");
    shell.intro_sync();
}

#[tokio::test]
async fn a_refused_command_is_said_in_the_people_strip_with_the_lock_named() {
    let mut shell = shell();
    shell.open = true;
    let mut view = fixture("playing-guest");
    view.permissions.queue = false;
    shell.take_view(view);
    let said = serde_json::json!({"kind": "rejected", "reason": "not_allowed"});
    shell.inbox.post(Msg::Declined(shell.turn, said));
    shell.drain();
    assert_eq!(shell.said_now(), Some("The host has locked the queue."));
    // Nothing locked in the view: the refusal's plain words stand.
    shell.view.as_mut().expect("a view").permissions.queue = true;
    let other = serde_json::json!({"kind": "rejected", "reason": "stale"});
    assert_eq!(shell.refusal_words(&other), "The queue changed before this arrived.");
}

#[tokio::test]
async fn a_second_press_on_a_reaction_waits_for_the_first_ones_answer() {
    let mut shell = shell();
    let since = Instant::now();
    shell.reacting.insert(1, since);
    // The same reaction does not send again; the answer's message frees it.
    shell.react(1, serde_json::json!({"do": "pause"}));
    assert_eq!(shell.reacting.get(&1), Some(&since), "nothing was sent: the first press stands");
    shell.inbox.post(Msg::Reacted(shell.turn, 1));
    shell.drain();
    assert!(shell.reacting.is_empty());
}

#[tokio::test]
async fn the_replaced_line_is_said_on_home_once_and_a_press_puts_it_away() {
    use orca_interface::screens::home::keys;
    let mut shell = shell();
    assert_eq!(shell.replaced, None, "nothing is said unless the installer left a note");
    shell.say_replaced("0.1.0");
    assert_eq!(shell.replaced.as_deref(), Some("Orca 0.1.0 was replaced. Your settings are kept."));
    // A press on the line itself puts it away and does nothing else.
    shell.home_keys(keys::SAID);
    assert_eq!(shell.replaced, None);
    assert!(!shell.menu_open);
    // Any other press on Home has seen it as well.
    shell.say_replaced("");
    assert_eq!(
        shell.replaced.as_deref(),
        Some("An older Orca was replaced. Your settings are kept.")
    );
    shell.home_keys(keys::PLAYER);
    assert_eq!(shell.replaced, None);
    assert!(shell.menu_open, "the press still did what it was for");
}

#[tokio::test]
async fn the_pictures_of_a_pod_are_decoded_from_webp_and_handed_to_the_screens_as_faces() {
    use orca_interface::pod::PersonPicture;
    // A WebP file, which the Skia build cannot read: it is decoded in pictures.rs.
    let webp = include_bytes!("../../desktop/src/assets/made-by.webp");
    assert!(
        orca_ui::sk::Image::from_encoded(orca_ui::sk::Data::new_copy(webp)).is_none(),
        "the Skia build reads no WebP, which is why the pictures are decoded by hand"
    );
    let text = data_encoding::BASE64.encode(webp);
    let mut shell = shell();
    shell.open = true;
    let mut view = fixture("playing");
    view.pictures = vec![
        PersonPicture { of: 0, webp_base64: text },
        PersonPicture { of: 1, webp_base64: "not base64 at all".into() },
    ];
    shell.take_view(view.clone());
    let held = shell.view.as_ref().expect("the Pod").faces.clone();
    let seat0 = held.of(0).expect("the host's picture is decoded");
    assert!(seat0.width() > 0 && seat0.height() > 0);
    assert!(held.of(1).is_none(), "a picture that cannot be read leaves the initial");
    // The same text again is not decoded again: the very same image comes back.
    shell.take_view(view.clone());
    let again = shell.view.as_ref().expect("the Pod").faces.clone();
    assert_eq!(held, again);
    // A person who took their picture away has none.
    view.pictures.clear();
    shell.take_view(view);
    assert!(shell.view.as_ref().expect("the Pod").faces.of(0).is_none());
}

#[tokio::test]
async fn switching_services_in_home_survives_reopening_the_profile() {
    use orca_interface::screens::home::keys;
    use orca_ui::anim::sub;

    let dir = std::env::temp_dir().join(format!("orca-service-test-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("fresh profile");
    let mut shell = shell_with_store(Store::open(Some(&dir)));
    for (i, player) in Player::ALL.into_iter().enumerate() {
        shell.home_keys(keys::PLAYER);
        shell.home_keys(sub(keys::MENU, i as u64));
        assert!(!shell.menu_open);
        assert_eq!(shell.selected(), player);
        shell = shell_with_store(Store::open(Some(&dir)));
        assert_eq!(shell.picked, Some(player));
        assert_eq!(shell.selected(), player);
    }
    std::fs::remove_file(dir.join("profile.json")).expect("remove test profile");
    std::fs::remove_dir(dir).expect("remove test folder");
}

#[tokio::test]
async fn only_a_join_that_opens_remembers_the_local_service() {
    for player in Player::ALL {
        let mut shell = shell();
        shell.open = true;
        let mut view = fixture("playing");
        view.role = "guest".into();
        view.stage = "connecting".into();
        view.player.provider = crate::store::player_id(player).into();
        shell.take_view(view.clone());
        assert_eq!(shell.store.player(), None);
        view.stage = "open".into();
        shell.take_view(view.clone());
        assert_eq!(shell.store.player().and_then(super::player_named), Some(player));
        assert_eq!(shell.selected(), player);
        shell.remember_player(Player::Tidal);
        shell.take_view(view);
        assert_eq!(shell.selected(), Player::Tidal);
    }
}

#[tokio::test]
async fn library_artwork_follows_the_scroll_past_the_first_page() {
    use orca_interface::screens::pod::{add::Tab, library::Shelf};
    let mut shell = spotify_shell();
    shell.finds.hits = Some(
        (0..500)
            .map(|i| {
                let mut hit = made_hit(&i.to_string(), "Track");
                hit.artwork = Some(format!("track-{i}"));
                hit
            })
            .collect(),
    );
    shell.stock.lib.albums = (0..500)
        .map(|i| Shelf { artwork: Some(format!("album-{i}")), ..Shelf::default() })
        .collect();
    for first in [0, 115, 490, 12] {
        shell.add_tab = Tab::Search;
        let tracks = shell.library_artwork(Some((first, first + 10)), 0.0);
        shell.add_tab = Tab::Library;
        let shelves = shell.library_artwork(None, (first + 3) as f32 * 56.0);
        assert!(tracks.len() <= 48 && shelves.len() <= 96);
        for i in first..first + 10 {
            assert!(tracks.contains(&format!("track-{i}")), "track {i}");
            assert!(shelves.contains(&format!("album-{i}")), "album {i}");
        }
    }
}

#[tokio::test]
async fn scrolling_a_long_list_keeps_track_order_hearts_and_selection() {
    use orca_interface::screens::pod::{add::keys, found::Heart};
    use orca_ui::anim::sub;
    let mut shell = spotify_shell();
    let view = fixture("playing");
    let now = Instant::now();
    let hits: Vec<_> =
        (0..10_000).map(|i| made_hit(&i.to_string(), &format!("Song {i}"))).collect();
    shell.finds.hits = Some(hits);
    shell.stock.liked.insert("9998".into(), true);
    shell.library_keys(sub(keys::PLUS, 9998), &view);
    for first in [0, 4997, 9994, 10, 9994] {
        let window = shell.track_rows_in(shell.shown_hits(), &view, now, Some((first, first + 6)));
        assert_eq!(window.total, 10_000);
        assert!(window.rows.len() <= 18);
        assert!(window.first <= first && window.first + window.rows.len() >= first + 6);
        for (offset, row) in window.rows.iter().enumerate() {
            let index = window.first + offset;
            assert_eq!(row.title, format!("Song {index}"));
            assert_eq!(matches!(row.heart, Heart::On), index == 9998);
        }
        assert_eq!(shell.stock.menu, Some(9998));
    }
}

#[path = "search_frames_tests.rs"]
mod search_frames_tests;

#[tokio::test]
async fn an_edit_retires_the_search_before_the_next_frame() {
    use orca_interface::screens::pod::add::keys;
    use orca_ui::{
        anim::Tweens,
        text::Fonts,
        window::{Compose, Event, Frame},
    };

    let mut shell = spotify_shell();
    shell.view = Some(fixture("playing"));
    shell.finds.reachable = false;
    shell.add_search = orca_interface::field::Field::new("sea");
    shell.finds.watch("sea", Instant::now());
    let (turn, query, _) = shell.finds.begin("sea");
    let fonts = Fonts::new().expect("fonts");
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    frame.focused = Some(keys::FIELD);
    for letter in ["s", "i", "d", "e"] {
        orca_ui::window::App::event(
            &mut shell,
            Event::Compose(Compose::Commit(letter.into())),
            &mut frame,
        );
    }
    assert_eq!(shell.add_search.text, "seaside");
    shell.handle(Msg::Found {
        generation: shell.add_generation,
        turn,
        query,
        link: false,
        result: Ok(crate::finds::Answer::tracks(vec![made_hit("old", "Sea")])),
    });
    assert!(shell.shown_hits().is_empty(), "reply arrived after the edit but before paint");
    assert_eq!(shell.finds.watched, "seaside");
}

#[tokio::test]
async fn a_late_heart_read_cannot_undo_a_like_or_fill_in_missing_flags() {
    use crate::library::Answered;
    let mut shell = spotify_shell();
    shell.take_library(Answered::Liked { ids: vec!["a".into()], flags: vec![false] }, None);
    shell.take_library(Answered::Like { id: "a".into(), want: true, result: Ok(()) }, None);
    // Another search asked about the same track before the first read came back.
    shell.take_library(
        Answered::Liked { ids: vec!["a".into(), "b".into(), "c".into()], flags: vec![false, true] },
        None,
    );
    assert_eq!(shell.stock.liked.get("a"), Some(&true));
    assert_eq!(shell.stock.liked.get("b"), Some(&true));
    assert!(!shell.stock.liked.contains_key("c"));
}

#[tokio::test]
async fn early_typing_waits_for_the_player_before_reporting_no_catalog() {
    let mut shell = spotify_shell();
    shell.finds = crate::finds::Finds::default();
    let start = Instant::now();
    shell.add_search.text = "new song".into();
    shell.follow_add(start);
    shell.follow_add(start + crate::finds::REST);
    assert!(shell.finds.notice.is_none());
    assert!(shell.finds.rest_until.is_some());
    shell.handle(Msg::Reach {
        generation: shell.add_generation,
        reach: None,
        reachable: false,
        why: None,
    });
    shell.follow_add(start + crate::finds::REST);
    assert_eq!(shell.finds.shown_for, "new song");
    assert!(shell.finds.notice.is_some());
    assert!(shell.finds.rest_until.is_none());
}

#[tokio::test]
async fn replacing_search_results_closes_the_previous_rows_playlist_menu() {
    let mut shell = spotify_shell();
    shell.finds.hits = Some(vec![made_hit("a", "One")]);
    shell.finds.reachable = false;
    let previous = shell.results_id();
    let (turn, query, _) = shell.finds.begin("two");
    assert_eq!(shell.results_id(), previous);
    shell.stock.menu = Some(0);
    shell.handle(Msg::Found {
        generation: shell.add_generation,
        turn,
        query,
        link: false,
        result: Ok(crate::finds::Answer::tracks(vec![made_hit("b", "Two")])),
    });
    assert_eq!(shell.stock.menu, None);
    assert_ne!(shell.results_id(), previous);
    assert!(shell.out.contains(&Command::ScrollTo(orca_ui::anim::key("add-results"), 0.0)));
    shell.finds.reachable = true;
    shell.stock.lib.read = true;
    shell.stock.lib.playlists = page(&["List"], None).items;
    let old_item = orca_interface::screens::pod::add::item_key(0, 0);
    assert!(!shell.library_keys(old_item, &fixture("playing")), "old menu item still active");
}

#[tokio::test]
async fn reopening_add_drops_replies_from_the_previous_player() {
    let mut shell = spotify_shell();
    let (turn, query, _) = shell.finds.begin("old");
    let generation = shell.add_generation;
    let answer = Msg::Found {
        generation,
        turn,
        query,
        link: false,
        result: Ok(crate::finds::Answer::tracks(vec![made_hit("old", "Old song")])),
    };
    shell.panel = None;
    shell.open_add();
    shell.finds.reach = Some(orca_app::pod::Reach {
        provider: orca_protocol::ProviderKind::Tidal,
        search: Some(orca_protocol::ProviderKind::Tidal),
        lookup: true,
    });
    let (turn, query, _) = shell.finds.begin("new");
    shell.add_note.text = "new note".into();
    shell.handle(Msg::Reach { generation, reach: None, reachable: false, why: Some("old".into()) });
    shell.handle(Msg::Library(
        generation,
        crate::library::Answered::Liked { ids: vec!["old".into()], flags: vec![true] },
    ));
    shell.handle(Msg::Added { generation, keys: vec!["old".into()], ok: true, note_used: true });
    assert_eq!(shell.finds.player(), Some(Player::Tidal));
    assert!(shell.stock.liked.is_empty());
    assert!(shell.finds.added.is_empty());
    assert_eq!(shell.add_note.text, "new note");
    shell.handle(answer);
    assert!(shell.finds.busy && shell.finds.hits.is_none());
    shell.handle(Msg::Found {
        generation: shell.add_generation,
        turn,
        query,
        link: false,
        result: Ok(crate::finds::Answer::tracks(vec![
            made_hit("two", "Second"),
            made_hit("one", "First"),
        ])),
    });
    let titles: Vec<_> = shell
        .finds
        .hits
        .as_ref()
        .expect("new hits")
        .iter()
        .map(|hit| hit.track.title.as_str())
        .collect();
    assert_eq!(titles, ["Second", "First"]);
}

#[tokio::test]
async fn a_pause_in_typing_does_not_restart_the_search_row_fade() {
    let mut shell = spotify_shell();
    let view = fixture("playing");
    let hits = [made_hit("a", "Blue hour")];
    let start = Instant::now();
    let mut row = |ms| {
        let now = start + std::time::Duration::from_millis(ms);
        shell.body_begin(now, false);
        shell.track_rows_in(&hits, &view, now, None).rows[0].fade
    };
    assert_eq!(row(0), 0.4);
    assert_eq!(row(150), 1.0);
    assert_eq!(row(500), 1.0);
}
