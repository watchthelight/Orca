// <wtl> project: orca | file: crates/interface/tests/lyrics.rs | author: watchthelight </wtl>
//! The lyrics panel: which line is lit, where the list stands, how it moves, what a screen
//! reader and the pointer get, and where the lit line lands in a laid-out tree.

use orca_interface::lab;
use orca_interface::motion::{duration, ease};
use orca_interface::screens::pod::lyrics::{
    FOOT, GAP, HEAD, LINE, LIST, Lyrics, PAD, PAUSE, Plan, Show, fixture, progress, viewport, width,
};
use orca_interface::strings;
use orca_interface::theme::Theme;
use orca_lyrics::Lines;
use orca_ui::anim::Tweens;
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::{Live, Tree};
use orca_ui::window::Frame;

const SIZE: (f32, f32) = (1100.0, 740.0);

fn fonts() -> Fonts {
    Fonts::new().expect("the shipped fonts are read")
}

/// Runs `check` with a screen's tools at the laboratory's size.
fn with_ui<R>(check: impl FnOnce(&mut orca_interface::controls::Ui) -> R) -> R {
    let fonts = fonts();
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, SIZE, 1.0, &mut commands);
    let theme = Theme::of(&orca_interface::sky::sky_at(30.0));
    let mut ui = orca_interface::controls::Ui { fonts: &fonts, theme, frame: &mut frame };
    check(&mut ui)
}

fn tree_of(state: &str) -> Tree {
    let fonts = fonts();
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, SIZE, 1.0, &mut commands);
    let root = lab::build(&mut frame, &fonts, state, 30.0).expect("a laboratory state");
    let mut tree = Tree::new(root).expect("the tree is built");
    tree.layout(&fonts, SIZE.0, SIZE.1).expect("the tree is laid out");
    tree
}

fn panel<'a>(show: Show<'a>, position_ms: u32) -> Lyrics<'a> {
    Lyrics { show, position_ms, previous: None, since_ms: 10_000, reduced_motion: false }
}

#[test]
fn the_plan_has_the_line_the_lines_have_at_every_position() {
    with_ui(|ui| {
        let lines = fixture::lines();
        let plan = Plan::new(ui, &lines, width(ui));
        assert_eq!(plan.len(), lines.len());
        for position in (0..60_000).step_by(250) {
            assert_eq!(plan.current(position), lines.current(position), "{position}");
        }
    });
}

#[test]
fn a_long_line_is_broken_into_rows_and_a_long_word_is_cut() {
    with_ui(|ui| {
        let long = "[00:01.00] one two three four five six seven eight nine ten eleven twelve\n\
                    [00:05.00] Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_x\n\
                    [00:09.00] short\n";
        let lines = Lines::parse(long).expect("lines");
        let (narrow, wide) = (Plan::new(ui, &lines, 160.0), Plan::new(ui, &lines, 900.0));
        // Whatever the width, every letter is there, in order. A cut word shows as two rows.
        let letters = |plan: &Plan, line: usize| plan.words(line).replace(' ', "");
        for line in 0..3 {
            assert_eq!(letters(&narrow, line), letters(&wide, line));
        }
        assert_eq!(wide.words(2), "short");
        assert!(ui.fonts.shape(&wide.words(0), &LINE).width > 160.0);
        // The narrow plan is taller: the first line needs several rows there.
        assert!(narrow.height() > wide.height());
        assert!(narrow.target(Some(2), 0.0) > wide.target(Some(2), 0.0));
    });
}

#[test]
fn the_list_holds_the_current_line_in_the_middle_and_never_scrolls_past_either_end() {
    with_ui(|ui| {
        let plan = Plan::new(ui, &fixture::lines(), width(ui));
        let viewport = viewport(ui);
        assert_eq!(plan.target(None, viewport), 0.0);
        assert_eq!(plan.target(Some(0), viewport), 0.0);
        // In the song: the line's middle is the viewport's middle. Lines are 24 high, and the
        // pause between verses is shorter, so the places after it are shifted.
        let line = 20;
        let pauses = 4.0; // the pauses before line 20: after lines 4, 9, 14 and 19
        let want = PAD + line as f32 * (LINE.line + GAP) - pauses * (LINE.line - PAUSE)
            + LINE.line / 2.0
            - viewport / 2.0;
        let at = plan.target(Some(line), viewport);
        assert!((at - want).abs() < 0.01, "{at} against {want}");
        let last = plan.len() - 1;
        assert_eq!(plan.target(Some(last), viewport), plan.height() - viewport);
        assert_eq!(plan.target(Some(last), 10_000.0), 0.0);
    });
}

#[test]
fn the_list_moves_with_the_moves_token_and_lands_at_once_for_reduced_motion() {
    with_ui(|ui| {
        let plan = Plan::new(ui, &fixture::lines(), width(ui));
        let view = viewport(ui);
        let mut lyrics = panel(Show::Found(&plan), 33_000);
        let (from, to) = (plan.target(Some(5), view), plan.target(plan.current(33_000), view));
        assert!(to > from);
        lyrics.previous = Some(5);
        lyrics.since_ms = 0;
        assert_eq!(lyrics.scroll(view), from);
        lyrics.since_ms = duration::MOVE / 2;
        let half = ease::STANDARD.at(0.5) as f32;
        assert!((lyrics.scroll(view) - (from + (to - from) * half)).abs() < 0.001);
        lyrics.since_ms = duration::MOVE;
        assert_eq!(lyrics.scroll(view), to);
        lyrics.since_ms = 0;
        lyrics.reduced_motion = true;
        assert_eq!(lyrics.scroll(view), to);
        assert_eq!(progress(0, duration::STATE, ease::STANDARD, true), 1.0);
        assert_eq!(progress(0, duration::STATE, ease::STANDARD, false), 0.0);
    });
}

#[test]
fn the_lit_line_lands_in_the_middle_of_the_list_in_the_laid_out_tree() {
    let tree = tree_of("lyrics-on");
    let list = tree.find(LIST).expect("the list");
    let lit = tree.find("lyrics-lit").expect("the lit line");
    let middle = lit.top + lit.height() / 2.0;
    let list_middle = list.top + list.height() / 2.0;
    assert!((middle - list_middle).abs() <= 1.0, "{middle} against {list_middle}");
    // The head and the foot stay where they are: the list is the panel less both.
    let head = tree.find("panel-head").expect("the head");
    assert_eq!(head.height(), HEAD);
    let switch = tree.find("lyrics-switch").expect("the switch");
    assert_eq!(switch.height(), 32.0);
    assert_eq!(switch.top - list.bottom, FOOT - 32.0);
    assert!(list.top >= head.bottom);
}

#[test]
fn before_the_first_line_none_is_lit_and_nothing_is_announced() {
    with_ui(|ui| {
        let plan = Plan::new(ui, &fixture::lines(), width(ui));
        let lyrics = panel(Show::Found(&plan), 1_000);
        assert_eq!(lyrics.current(), None);
        assert_eq!(lyrics.announcement(), None);
    });
}

#[test]
fn a_screen_reader_is_told_each_new_line_politely_and_nothing_else_is_live() {
    let tree = tree_of("lyrics-on");
    let notes = tree.notes();
    let live: Vec<_> = notes
        .iter()
        .filter(|n| n.name.starts_with("lyrics"))
        .filter(|n| n.speech.live == Some(Live::Polite))
        .collect();
    assert_eq!(live.len(), 1, "one polite region");
    assert_eq!(
        live[0].access.as_ref().map(|(_, name)| name.as_str()),
        Some("When he nothing shines upon,")
    );
    with_ui(|ui| {
        let plan = Plan::new(ui, &fixture::lines(), width(ui));
        let at = |ms| panel(Show::Found(&plan), ms).announcement();
        assert_eq!(at(34_500).as_deref(), Some("Then you show your little light,"));
        // A pause between verses has no words and says nothing.
        assert_eq!(at(24_500), None);
    });
}

#[test]
fn every_state_says_what_it_is_and_the_controls_have_names() {
    for (state, said) in
        [("lyrics-loading", strings::lyrics::LOADING), ("lyrics-off", strings::lyrics::OFF)]
    {
        let tree = tree_of(state);
        let names: Vec<String> = tree
            .controls()
            .into_iter()
            .chain(tree.notes())
            .filter_map(|c| c.access.map(|(_, name)| name))
            .collect();
        for name in [strings::lyrics::SWITCH, strings::lyrics::CLOSE, said] {
            assert!(names.iter().any(|n| n == name), "{state}: no {name:?} in {names:?}");
        }
    }
    let on = tree_of("lyrics-on");
    let switch = on.controls().into_iter().find(|c| c.name == "lyrics-switch").expect("switch");
    assert_eq!(switch.speech.toggled, Some(true));
    let off = tree_of("lyrics-off");
    let switch = off.controls().into_iter().find(|c| c.name == "lyrics-switch").expect("switch");
    assert_eq!(switch.speech.toggled, Some(false));
}

#[test]
fn the_switch_and_the_button_have_tooltips() {
    let tree = tree_of("lyrics-on");
    let switch = tree.find("lyrics-switch").expect("switch");
    let point = sk::Point::new(switch.left + 4.0, switch.top + switch.height() / 2.0);
    assert_eq!(tree.title_at(point).as_deref(), Some(strings::lyrics::SWITCH_TIP));
    // The button of the controls row has its name for a tooltip.
    let button = tree.find("lyrics").expect("the lyrics button");
    let point = sk::Point::new(button.left + 16.0, button.top + 16.0);
    assert_eq!(tree.title_at(point).as_deref(), Some("Lyrics"));
}

#[test]
fn the_controls_have_the_lyrics_button_only_where_the_shell_has_lyrics() {
    let button = |state: &str| {
        tree_of(state)
            .controls()
            .into_iter()
            .find(|c| c.name == "lyrics")
            .map(|c| (c.speech.toggled, c.access.map(|(_, name)| name)))
    };
    assert_eq!(button("playing"), None);
    let (pressed, name) = button("lyrics-on").expect("the button");
    assert_eq!(pressed, Some(true));
    assert_eq!(name.as_deref(), Some("Lyrics"));
}

#[test]
fn the_words_say_pod_and_name_what_is_sent() {
    let words = strings::lyrics::OFF;
    for sent in ["title", "artist", "album", "length", "lrclib.net"] {
        assert!(words.contains(sent), "{sent}");
    }
    for text in [
        strings::lyrics::TITLE,
        strings::lyrics::CLOSE,
        strings::lyrics::SWITCH,
        strings::lyrics::SWITCH_TIP,
        words,
        strings::lyrics::IDLE,
        strings::lyrics::LOADING,
        strings::lyrics::NONE,
        strings::lyrics::LIST,
    ] {
        assert!(text.is_ascii(), "{text}");
        for banned in ["jam", "party", "room", "lobby"] {
            assert!(!text.to_lowercase().contains(banned), "{text}");
        }
    }
}

#[test]
fn a_track_with_no_lyrics_shows_no_panel_and_a_button_that_says_why() {
    let tree = tree_of("lyrics-none");
    // No panel and no words of lyrics anywhere on the screen.
    assert!(tree.find("lyrics-panel").is_none());
    assert!(tree.find("lyrics-message").is_none());
    let button = tree.find("lyrics").expect("the button");
    let point = sk::Point::new(button.left + 16.0, button.top + 16.0);
    assert_eq!(tree.title_at(point).as_deref(), Some(strings::lyrics::NONE));
    let control = tree.controls().into_iter().find(|c| c.name == "lyrics").expect("button");
    assert_eq!(control.speech.toggled, Some(false));
    // And a panel that is built for it says nothing at all.
    with_ui(|ui| {
        let lyrics = panel(Show::NotFound, 0);
        assert_eq!(lyrics.announcement(), None);
        let node = orca_interface::screens::pod::lyrics::lyrics(ui, &lyrics);
        assert!(!format!("{node:?}").contains(strings::lyrics::NONE));
    });
}

#[test]
fn settings_privacy_has_the_lyrics_switch_that_names_what_is_sent() {
    for (state, on) in [("settings-privacy-lyrics", true), ("settings-privacy-lyrics-off", false)] {
        let tree = tree_of(state);
        let row = tree
            .controls()
            .into_iter()
            .find(|c| c.access.as_ref().is_some_and(|(_, name)| name == "Show synced lyrics"))
            .unwrap_or_else(|| panic!("{state}: no switch"));
        assert_eq!(row.speech.toggled, Some(on), "{state}");
    }
    let said = orca_interface::screens::settings_panes::words::LYRICS_LINE;
    for sent in ["title", "artist", "album", "length", "lrclib.net", "off"] {
        assert!(said.contains(sent), "{sent}");
    }
    // The privacy pane of any other state has no such row.
    let tree = tree_of("settings-usage-open");
    assert!(
        tree.controls()
            .into_iter()
            .all(|c| { c.access.as_ref().is_none_or(|(_, name)| name != "Show synced lyrics") })
    );
}
