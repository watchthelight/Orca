// <wtl> project: orca | file: crates/interface/src/screens/pod/recap.rs | author: watchthelight </wtl>
//! The card at the end of a Pod (lib/recap.ts and pod/Recap.svelte): how many songs played, the
//! top three, the one with most reactions and who added what. It is built from this side's own
//! copy of the queue as it last stood; nothing is sent anywhere for it.

use std::collections::HashMap;

use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, Shadow, solid};

use super::lines;
use crate::controls::Ui;
use crate::pod::{Item, PodView};
use crate::theme::{radius, space, text};

/// The reactions in the order the interface shows them, with the icon each wears on the card
/// (lib/pod.ts, REACTIONS; pod/Recap.svelte, ICONS).
const KINDS: [(&str, Icon); 4] =
    [("love", Icon::HeartOn), ("fire", Icon::Fire), ("laugh", Icon::Laugh), ("wow", Icon::Wow)];

/// A track of the card, with the reactions it got.
#[derive(Clone, Debug, PartialEq)]
pub struct RecapTrack {
    pub title: String,
    pub artists: String,
    pub reactions: usize,
    /// The reactions by kind, in the order of [`KINDS`].
    pub kinds: [usize; 4],
}

/// A person of the card and the titles they added that played.
#[derive(Clone, Debug, PartialEq)]
pub struct RecapPerson {
    pub name: String,
    pub titles: Vec<String>,
}

/// What the card shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Recap {
    pub played: usize,
    pub top: Vec<RecapTrack>,
    pub people: Vec<RecapPerson>,
    pub most: Option<RecapTrack>,
}

fn track_of(item: &Item) -> RecapTrack {
    let mut kinds = [0; 4];
    for reacted in &item.reactions {
        if let Some(at) = KINDS.iter().position(|(name, _)| *name == reacted.reaction) {
            kinds[at] += 1;
        }
    }
    RecapTrack {
        title: item.track.title.clone(),
        artists: item.track.artists.join(", "),
        reactions: item.reactions.len(),
        kinds,
    }
}

/// The recap of a Pod from its last view, or none when no track played (lib/recap.ts, recapOf).
pub fn recap_of(view: &PodView) -> Option<Recap> {
    let played: Vec<&Item> = view.queue.history.iter().chain(view.queue.current.iter()).collect();
    if played.is_empty() {
        return None;
    }
    let names: HashMap<u8, &str> = view
        .host
        .iter()
        .chain(view.guests.iter())
        .map(|person| (person.id, person.name.as_str()))
        .collect();
    let tracks: Vec<RecapTrack> = played.iter().map(|item| track_of(item)).collect();
    // The top three: most reactions first, and among equals the one that played first.
    let mut ranked: Vec<(usize, &RecapTrack)> = tracks.iter().enumerate().collect();
    ranked.sort_by(|x, y| y.1.reactions.cmp(&x.1.reactions).then(x.0.cmp(&y.0)));
    let top: Vec<RecapTrack> = ranked.into_iter().take(3).map(|(_, track)| track.clone()).collect();
    let most = top.first().filter(|track| track.reactions > 0).cloned();
    // Who added what, in the order each name first appears; the sort that follows is stable, so
    // equal counts keep that order as the page's does.
    let mut people: Vec<RecapPerson> = Vec::new();
    for item in &played {
        let name = names.get(&item.added_by).copied().unwrap_or("");
        match people.iter_mut().find(|person| person.name == name) {
            Some(person) => person.titles.push(item.track.title.clone()),
            None => people.push(RecapPerson {
                name: name.to_owned(),
                titles: vec![item.track.title.clone()],
            }),
        }
    }
    people.sort_by_key(|x| std::cmp::Reverse(x.titles.len()));
    Some(Recap { played: played.len(), top, people, most })
}

/// A run of text that wraps word by word beside another: each word is its own box, the first
/// line of the run's baseline level with the line's (an inline run in a list item).
fn words(
    ui: &Ui,
    run: &str,
    style: &orca_ui::text::Style,
    colour: orca_ui::sk::Color4f,
    last_gap: f32,
) -> Vec<Node> {
    let space_width = ui.fonts.shape(" ", style).width;
    let base = ui.fonts.shape("x", &text::BODY).baseline(0.0, text::BODY.line);
    let mut out = Vec::new();
    let list: Vec<&str> = run.split_whitespace().collect();
    for (at, word) in list.iter().enumerate() {
        let shaped = ui.fonts.shape(word, style);
        let own = shaped.baseline(0.0, style.line);
        let gap = if at + 1 == list.len() { last_gap } else { space_width };
        let mut node = Node::text(shaped, style.line, colour);
        node.style.margin = Rect {
            left: zero(),
            right: length(gap),
            top: length((base - own).max(0.0)),
            bottom: zero(),
        };
        node.style.size.height = length(style.line);
        out.push(node);
    }
    out
}

fn column() -> Style {
    Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        gap: Size { width: zero(), height: length(2.0) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    }
}

/// A track's title and its artists on one wrapping line (`.recap__track`, `.recap__by`).
fn track_line(ui: &Ui, title: &str, artists: &str) -> Node {
    let theme = ui.theme;
    let strong = text::BODY.weight(500.0);
    let space = ui.fonts.shape(" ", &text::BODY).width;
    let mut parts = words(ui, title, &strong, theme.fg, space);
    parts.extend(words(ui, artists, &text::META, theme.fg_soft, 0.0));
    Node::new(Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::FLEX_START,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("recap-line")
    .children(parts)
}

fn note(ui: &Ui, words: &str) -> Node {
    Node::text(ui.fonts.shape(words, &text::META), text::META.line, ui.theme.fg_soft)
}

/// The card (`.recap`): 420 wide at most, 16 inside, its parts 12 apart.
pub fn recap(ui: &mut Ui, recap: &Recap) -> Node {
    let theme = ui.theme;
    let mut parts = Vec::new();

    // The head: the title and the count on one baseline, the count at the far end.
    let title = ui.fonts.shape(lines::RECAP_TITLE, &text::STRONG);
    let played = ui.fonts.shape(&lines::recap_played(recap.played), &text::META);
    let (bt, bn) = (title.baseline(0.0, text::STRONG.line), played.baseline(0.0, text::META.line));
    let level = bt.max(bn);
    let mut title = Node::text(title, text::STRONG.line, theme.fg);
    title.style.margin.top = length(level - bt);
    let mut played = Node::text(played, text::META.line, theme.fg_soft);
    played.style.margin.top = length(level - bn);
    parts.push(
        Node::new(Style {
            display: Display::Flex,
            justify_content: JustifyContent::SPACE_BETWEEN,
            gap: Size { width: length(space::S2), height: zero() },
            ..Style::default()
        })
        .name("recap-head")
        .child(title)
        .child(played),
    );

    if let Some(most) = &recap.most {
        let mut kinds = Vec::new();
        for (at, (_, icon)) in KINDS.iter().enumerate() {
            let count = most.kinds[at];
            if count == 0 {
                continue;
            }
            kinds.push(
                Node::new(Style {
                    display: Display::Flex,
                    align_items: AlignItems::CENTER,
                    gap: Size { width: length(2.0), height: zero() },
                    ..Style::default()
                })
                .child(Node::icon(*icon, 14.0, theme.fg_soft))
                .child(Node::text(
                    ui.fonts.shape(&count.to_string(), &text::META),
                    text::META.line,
                    theme.fg_soft,
                )),
            );
        }
        let strong = text::BODY.weight(500.0);
        parts.push(
            Node::new(column())
                .name("recap-most")
                .child(note(ui, lines::RECAP_MOST))
                .child(Node::text(ui.fonts.shape(&most.title, &strong), text::BODY.line, theme.fg))
                .child(Node::text(
                    ui.fonts.shape(&most.artists, &text::META),
                    text::META.line,
                    theme.fg_soft,
                ))
                .child(
                    Node::new(Style {
                        display: Display::Flex,
                        gap: Size { width: length(space::S2), height: zero() },
                        ..Style::default()
                    })
                    .children(kinds),
                ),
        );
    }

    let list = |rows: Vec<Node>| {
        Node::new(Style { padding: Rect { left: length(space::S4), ..Rect::zero() }, ..column() })
            .children(rows)
    };
    let top: Vec<Node> =
        recap.top.iter().map(|track| track_line(ui, &track.title, &track.artists)).collect();
    parts.push(
        Node::new(column()).name("recap-top").child(note(ui, lines::RECAP_TOP)).child(list(top)),
    );

    let people: Vec<Node> = recap
        .people
        .iter()
        .map(|person| {
            let who = if person.name.is_empty() { lines::RECAP_SOMEONE } else { &person.name };
            track_line(ui, who, &lines::recap_count(person.titles.len()))
                .title(person.titles.join(", "))
        })
        .collect();
    parts.push(
        Node::new(column())
            .name("recap-added")
            .child(note(ui, lines::RECAP_ADDED))
            .child(list(people)),
    );

    Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        gap: Size { width: zero(), height: length(space::S3) },
        size: Size { width: percent(1.0), height: auto() },
        max_size: Size { width: length(420.0), height: auto() },
        padding: Rect::length(space::S4),
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("recap")
    .access(accesskit::Role::Region, lines::RECAP_TITLE)
    .look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        backdrop: theme.panel_blur(),
        ..Look::default()
    })
    .children(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pod::{Participant, Reacted, Track};

    fn item(title: &str, by: u8, reactions: &[&str]) -> Item {
        Item {
            added_by: by,
            track: Track {
                title: title.into(),
                artists: vec!["A".into(), "B".into()],
                ..Track::default()
            },
            reactions: reactions
                .iter()
                .map(|reaction| Reacted { who: 0, reaction: (*reaction).into() })
                .collect(),
            ..Item::default()
        }
    }

    fn person(id: u8, name: &str) -> Participant {
        Participant { id, name: name.into(), ..Participant::default() }
    }

    fn view() -> PodView {
        let mut view = PodView {
            host: Some(person(0, "Bash")),
            guests: vec![person(1, "Ana")],
            ..PodView::default()
        };
        view.queue.history = vec![item("One", 1, &["love"]), item("Two", 0, &[])];
        view.queue.current = Some(item("Three", 1, &["fire", "love", "love"]));
        view
    }

    #[test]
    fn nothing_played_leaves_no_card() {
        assert_eq!(recap_of(&PodView::default()), None);
    }

    #[test]
    fn the_top_three_go_by_reactions_then_by_order() {
        let recap = recap_of(&view()).expect("tracks played");
        assert_eq!(recap.played, 3);
        let titles: Vec<&str> = recap.top.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Three", "One", "Two"]);
        let most = recap.most.expect("one has reactions");
        assert_eq!(most.title, "Three");
        assert_eq!(most.artists, "A, B");
        assert_eq!(most.kinds, [2, 1, 0, 0]);
    }

    #[test]
    fn no_reactions_means_no_most() {
        let mut quiet = view();
        for item in quiet.queue.history.iter_mut().chain(quiet.queue.current.iter_mut()) {
            item.reactions.clear();
        }
        let recap = recap_of(&quiet).expect("tracks played");
        assert_eq!(recap.most, None);
        let titles: Vec<&str> = recap.top.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["One", "Two", "Three"]);
    }

    #[test]
    fn who_added_what_counts_each_name_and_sorts_by_the_most() {
        let recap = recap_of(&view()).expect("tracks played");
        let who: Vec<(&str, usize)> =
            recap.people.iter().map(|p| (p.name.as_str(), p.titles.len())).collect();
        assert_eq!(who, [("Ana", 2), ("Bash", 1)]);
        let mut left = view();
        left.guests.clear();
        let recap = recap_of(&left).expect("tracks played");
        // A guest who left has no name any more: the card says "Someone".
        assert_eq!(recap.people[0].name, "");
    }
}
