// <wtl> project: orca | file: crates/interface/src/screens/name.rs | author: watchthelight </wtl>
//! The name the other person sees (screens/Name.svelte), asked for once before the first Pod.
//! Joining (screens/Join.svelte) is the same column: one field for the Pod code or the link
//! the host sent, and under it the Pods their hosts listed.

use orca_ui::anim::{Key, key};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use crate::controls::Ui;
use crate::field::Field;
use crate::strings::pod as words;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button, column, head, middle, note};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("small.back");
    pub const FIELD: Key = key("small.field");
    pub const GO: Key = key("small.go");
    pub const CANCEL: Key = key("small.cancel");
    pub const REFRESH: Key = key("small.refresh");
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
}

/// The join screen.
pub fn join(ui: &mut Ui, field: &mut Field, join: &Join) -> Node {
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
        rows.push(Node::paragraph(
            notice.clone(),
            text::META,
            theme.fg,
            orca_ui::tree::Align::Start,
        ));
    }
    let label = if join.waiting { words::CONNECTING } else { words::JOIN };
    rows.push(button(
        ui,
        Button::new(keys::GO, "go", Kind::Solid, label)
            .action()
            .disabled(field.text.trim().is_empty() || join.busy),
    ));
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
    let said = match join.friends_on {
        None => None,
        Some(false) => Some(note(ui, words::HOSTED_OFF)),
        Some(true) => Some(note(ui, words::HOSTED_NONE)),
    };
    let body = Node::new(Style {
        size: Size { width: auto(), height: length(text::META.line) },
        ..Style::default()
    })
    .name("hosted-body")
    .children(said);
    let mut rest = column(vec![hosted_head, body]).name("hosted");
    rest.item.look.opacity = 1.0 - 0.55 * shown;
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
