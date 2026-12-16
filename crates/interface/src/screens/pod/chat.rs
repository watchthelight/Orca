// <wtl> project: orca | file: crates/interface/src/screens/pod/chat.rs | author: watchthelight </wtl>
//! The Pod's chat panel (pod/Chat.svelte): the lines said so far, grouped by who said them
//! under a picture and a name, and the field to write in.
//!
//! Not drawn yet: the failure line after a refused send, a list that has been scrolled, and
//! a person's own picture in place of their letter.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Node};

use super::panel::{head, scrolling, shape};
use super::parts::{Tool, tool};
use super::seat;
use crate::controls::Ui;
use crate::field::{Field, Shape};
use crate::pod::PodView;
use crate::theme::{space, text};
use crate::widgets::avatar;

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("chat.back");
    pub const FIELD: Key = key("chat.field");
    pub const SEND: Key = key("chat.send");
}

const TITLE: &str = "Pod chat";
const CLOSE: &str = "Back to the queue";
const FIELD: &str = "Message everyone in the Pod";
const SEND: &str = "Send";
const YOU: &str = "You";
const SOMEONE: &str = "Someone who left";
const EMPTY: &str = "Say something to everyone here. Nobody keeps the chat after the Pod ends.";
const OFF: &str = "Chat needs Orca 2.1.2 or later on the host's computer.";

/// Lines one after another from one person, standing together.
fn groups(view: &PodView) -> Vec<(u8, Vec<&str>)> {
    let mut out: Vec<(u8, Vec<&str>)> = Vec::new();
    for line in &view.chat {
        match out.last_mut() {
            Some((who, lines)) if *who == line.who => lines.push(&line.text),
            _ => out.push((line.who, vec![&line.text])),
        }
    }
    out
}

/// The chat panel. `typed` is what is written and not sent; `room` is the width of the
/// column (`panel::room`).
pub fn chat(ui: &mut Ui, view: &PodView, typed: &mut Field, room: f32) -> Node {
    let theme = ui.theme;
    let on = view.chat_on;
    let head = head(ui, keys::BACK, CLOSE, TITLE, Vec::new());

    let middle = if view.chat.is_empty() {
        let said = if on { EMPTY } else { OFF };
        Node::new(Style {
            display: Display::Grid,
            align_content: AlignContent::CENTER,
            justify_items: AlignItems::CENTER,
            padding: Rect { left: length(space::S6), right: length(space::S6), ..Rect::zero() },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("chat-empty")
        .child(Node::paragraph(said, text::BODY, theme.fg_soft, Align::Center))
    } else {
        let mut list = Vec::new();
        for (who, lines) in groups(view) {
            let person = seat(view, who);
            let name = if who == view.you {
                YOU.to_string()
            } else {
                person.map_or(SOMEONE.to_string(), |p| p.name.clone())
            };
            let picture = avatar(
                ui,
                person.map(|p| p.name.as_str()),
                person.map_or(0.0, |p| p.avatar.hue),
                32.0,
                person.is_none(),
            );
            let mut said =
                vec![Node::text(ui.fonts.shape(&name, &text::STRONG), text::STRONG.line, theme.fg)];
            for line in lines {
                said.push(Node::paragraph(line, text::BODY, theme.fg, Align::Start));
            }
            let said = Node::new(Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .name("chat-said")
            .children(said);
            list.push(
                Node::new(Style {
                    display: Display::Grid,
                    grid_template_columns: vec![length(32.0), minmax(zero(), fr(1.0))],
                    gap: Size { width: length(space::S3), height: zero() },
                    align_items: AlignItems::START,
                    ..Style::default()
                })
                .name("chat-group")
                .children([picture, said]),
            );
        }
        scrolling(
            ui,
            Node::new(Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                gap: Size { width: zero(), height: length(space::S4) },
                padding: Rect { top: length(space::S3), bottom: length(space::S2), ..Rect::zero() },
                min_size: Size { width: zero(), height: zero() },
                ..Style::default()
            })
            .name("chat-lines")
            .children(list),
        )
    };

    let field = typed.node_shaped(
        ui,
        keys::FIELD,
        "chat-field",
        FIELD,
        if on { FIELD } else { OFF },
        Shape { room: Some(room - 32.0 - space::S1 - 2.0 - 2.0 * space::S3), ..Shape::default() },
    );
    let send = tool(ui, Tool::new(keys::SEND, "chat-send", Icon::Send, SEND).off(true));
    let foot = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        padding: Rect { top: length(space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("chat-foot")
    .children([field, send]);

    shape("chat", vec![auto(), minmax(zero(), fr(1.0)), auto()], vec![head, middle, foot])
}
