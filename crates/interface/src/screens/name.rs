// <wtl> project: orca | file: crates/interface/src/screens/name.rs | author: watchthelight </wtl>
//! The name the other person sees (screens/Name.svelte), asked for once before the first Pod.
//! Joining (screens/Join.svelte) is the same column: one field for the Pod code or the link
//! the host sent, and under it the Pods their hosts listed.

use orca_ui::anim::{Key, key, sub};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use crate::controls::Ui;
use crate::field::Field;
use crate::screens::friends::words as friend_words;
use crate::strings::pod as words;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, avatar_picture, button, column, head, middle, note};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("small.back");
    pub const FIELD: Key = key("small.field");
    pub const GO: Key = key("small.go");
    pub const CANCEL: Key = key("small.cancel");
    pub const REFRESH: Key = key("small.refresh");
    /// The Ask to join of a listed Pod: `sub(ASK, index)`.
    pub const ASK: Key = key("small.ask");
}

/// The longest name, in characters (lib/profile.ts, MAX_NAME).
pub const MAX_NAME: usize = 40;

/// A name of 1 to 40 characters once its spaces at either end are gone.
pub fn name_fits(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.trim().chars().count())
}

/// The name screen.
pub fn name(ui: &mut Ui, field: &mut Field) -> Node {
    let too_long = field.text.trim().chars().count() > MAX_NAME;
    let fits = name_fits(&field.text);
    let head = head(ui, keys::BACK, words::BACK, words::NAME_TITLE, Vec::new());
    let input = field.node(ui, keys::FIELD, "field", words::NAME_TITLE, "");
    let hint = note(ui, if too_long { words::NAME_TOO_LONG } else { words::NAME_HINT });
    let go = button(
        ui,
        Button::new(keys::GO, "go", Kind::Solid, words::NAME_CONTINUE).action().disabled(!fits),
    );
    middle(column(vec![head, input, hint, go]))
}

/// What the join screen knows besides its field.
#[derive(Clone, Debug, Default)]
pub struct Join {
    /// Why the last try did not work, in words.
    pub notice: Option<String>,
    /// The last Pod is still being closed.
    pub busy: bool,
    /// The connection has taken long enough that the screen says it is waiting.
    pub waiting: bool,
    /// Friends are on; `None` until the first reading is in.
    pub friends_on: Option<bool>,
    /// The connection was asked for and has not answered: the list cannot be asked from.
    pub connecting: bool,
    /// The Pods hosts listed.
    pub hosted: Hosted,
}

/// The Pods hosts listed (`listedPods`), as Join reads them once friends are known to be on.
#[derive(Clone, Debug, Default)]
pub struct Hosted {
    /// Why the list could not be read, in words.
    pub notice: Option<String>,
    /// The list as read; `None` until it has been.
    pub pods: Option<Vec<ListedPod>>,
}

/// A Pod on the list: who hosts it, on what service and how full it is.
#[derive(Clone, Debug)]
pub struct ListedPod {
    pub name: String,
    pub hue: f64,
    pub provider: String,
    pub people: u32,
    pub seats: u32,
    /// The host is a friend.
    pub friend: bool,
    /// The host's id at the report service, and their picture when it has come.
    pub id: String,
    pub has_picture: bool,
    pub picture: Option<orca_ui::sk::Image>,
}

/// `.hosted__pod`: the host's face, what is said of the Pod, and the button that asks.
fn hosted_pod(ui: &mut Ui, at: u64, pod: &ListedPod, off: bool) -> Node {
    let theme = ui.theme;
    let strong = text::META.weight(600.0);
    let service = friend_words::provider(&pod.provider);
    let tag = if pod.friend { ", Friend" } else { "" };
    let sub_line = format!("{service}, {} of {}{tag}", pod.people, pod.seats);
    let name = Node::text(ui.fonts.shape(&pod.name, &strong), strong.line, theme.fg);
    let said = Node::text(ui.fonts.shape(&sub_line, &text::META), text::META.line, theme.fg_soft);
    let texts = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_shrink: 1.0,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("hosted-text")
    .children([name, said]);
    let ask = button(
        ui,
        Button::new(sub(keys::ASK, at), "ask", Kind::Line, friend_words::JOIN)
            .disabled(off || pod.people >= pod.seats),
    );
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("hosted-pod")
    .children([
        avatar_picture(ui, &pod.id, &pod.name, pod.hue, 32.0, pod.picture.as_ref()),
        texts,
        ask,
    ])
}

/// The join screen.
pub fn join(ui: &mut Ui, field: &mut Field, join: &Join) -> Node {
    join_with(ui, field, join, None)
}

/// The same with the large button's words crossing when they change (`Swap.svelte`).
pub fn join_with(
    ui: &mut Ui,
    field: &mut Field,
    join: &Join,
    label_crossing: Option<&mut crate::transition::Crossing<String>>,
) -> Node {
    let theme = ui.theme;
    // Cancel has its place in the head all the time and shows only while waiting.
    let shown = ui.frame.tweens.to(
        keys::CANCEL,
        f32::from(u8::from(join.waiting)),
        crate::motion::duration::STATE as f32,
        crate::motion::curve::standard,
    );
    let mut cancel = button(ui, Button::new(keys::CANCEL, "cancel", Kind::Quiet, words::CANCEL));
    cancel.style.margin.left = auto();
    cancel.item.look.opacity *= shown;
    if !join.waiting {
        cancel = cancel.inert();
    }
    let head = head(ui, keys::BACK, words::BACK, words::JOIN_TITLE, vec![cancel]);
    let input = field.node(ui, keys::FIELD, "field", words::JOIN_FIELD, words::JOIN_FIELD);
    let mut rows = vec![head, input];
    if let Some(notice) = &join.notice {
        rows.push(
            Node::paragraph(notice.clone(), text::META, theme.fg, orca_ui::tree::Align::Start)
                .access(accesskit::Role::Status, notice.clone())
                .live(orca_ui::tree::Live::Polite),
        );
    }
    let label = if join.waiting { words::CONNECTING } else { words::JOIN };
    let mut go = button(
        ui,
        Button::new(keys::GO, "go", Kind::Solid, label)
            .action()
            .disabled(field.text.trim().is_empty() || join.busy),
    );
    if let Some(crossing) = label_crossing {
        let fonts = ui.fonts;
        let ink = ui.theme.on_solid;
        let made = |words: &str| {
            Node::text(fonts.shape(words, &crate::theme::text::ACTION), text::ACTION.line, ink)
        };
        let crossed =
            crate::transition::swap(ui.frame.tweens, crossing, keys::GO, label, made, true);
        go.children.pop();
        go.children.push(crossed);
    }
    rows.push(go);
    rows.push(crate::widgets::connecting_line(join.waiting, words::CONNECTING));
    let form = column(rows);
    // Hosted Pods: a label, then one line that takes its room whatever it says.
    let label_style = text::META.weight(600.0);
    let mut hosted_head = vec![Node::text(
        ui.fonts.shape(words::HOSTED_TITLE, &label_style),
        label_style.line,
        theme.fg_soft,
    )];
    if join.friends_on == Some(true) {
        hosted_head
            .push(button(ui, Button::new(keys::REFRESH, "refresh", Kind::Quiet, words::REFRESH)));
    }
    let hosted_head = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: auto(), height: length(32.0) },
        ..Style::default()
    })
    .name("hosted-head")
    .children(hosted_head);
    let off = join.busy || join.connecting;
    let said = match join.friends_on {
        None => None,
        Some(false) => Some(note(ui, words::HOSTED_OFF)),
        Some(true) => match (&join.hosted.notice, &join.hosted.pods) {
            (Some(why), _) => Some(
                note(ui, why)
                    .access(accesskit::Role::Status, why.clone())
                    .live(orca_ui::tree::Live::Polite),
            ),
            (None, Some(pods)) if pods.is_empty() => Some(
                note(ui, words::HOSTED_NONE)
                    .access(accesskit::Role::Status, words::HOSTED_NONE)
                    .live(orca_ui::tree::Live::Polite),
            ),
            (None, Some(pods)) => {
                // `.hosted__said`: the line, then the rows, which hang under the one line the
                // body keeps for what is said.
                let rows: Vec<Node> = pods
                    .iter()
                    .enumerate()
                    .map(|(at, pod)| hosted_pod(ui, at as u64, pod, off))
                    .collect();
                let list = Node::new(Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    gap: Size { width: zero(), height: length(space::S3) },
                    ..Style::default()
                })
                .name("hosted-list")
                .children(rows);
                let mut both = Node::new(Style {
                    display: Display::Grid,
                    gap: Size { width: zero(), height: length(space::S4) },
                    size: Size { width: percent(1.0), height: auto() },
                    ..Style::default()
                })
                .name("hosted-said");
                both = both.children([note(ui, words::HOSTED_LINE), list]);
                Some(both)
            }
            (None, None) => None,
        },
    };
    let body = Node::new(Style {
        size: Size { width: auto(), height: length(text::META.line) },
        ..Style::default()
    })
    .name("hosted-body")
    .children(said);
    let mut rest = column(vec![hosted_head, body]).name("hosted");
    rest.item.look.opacity = 1.0 - 0.55 * shown;
    rest.item.inert = join.connecting;
    let all = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S8) },
        ..Style::default()
    })
    .name("join")
    .children([form, rest]);
    middle(all)
}
