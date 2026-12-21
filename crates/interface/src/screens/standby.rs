// <wtl> project: orca | file: crates/interface/src/screens/standby.rs | author: watchthelight </wtl>
//! What a guest sees while the Pod is not open (screens/Standby.svelte): the connection being
//! made, the host's answer awaited with four digits to compare, or why the Pod is over and the
//! way home.

use orca_ui::anim::{Key, key};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use crate::controls::Ui;
use crate::pod::{PodView, match_digits};
use crate::screens::invite::CODE;
use crate::strings::standby as words;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button, middle};

pub mod keys {
    use super::{Key, key};
    pub const CANCEL: Key = key("standby.cancel");
    pub const HOME: Key = key("standby.home");
    pub const JOIN: Key = key("standby.join");
}

/// Why the Pod is over, in words (lib/standing.ts, overReason).
pub fn over_reason(view: &PodView) -> Option<&'static str> {
    let over = view.over.as_ref()?;
    let host = view.is_host();
    let reason = over.reason.as_deref().unwrap_or("other");
    Some(match over.kind.as_str() {
        "left" if host => words::ENDED_BY_YOU,
        "left" => words::LEFT,
        "ended" if host => words::ENDED_BY_YOU,
        "ended" => match reason {
            "host_ended" => "The host ended the Pod.",
            "host_quit" => "The host closed Orca, so the Pod has ended.",
            "removed" => "The host removed you from the Pod.",
            _ => "The Pod has ended.",
        },
        "refused" => match reason {
            "full" => "Pod is full",
            "busy" => "The host is answering someone else. Try again in a moment.",
            "invitation" => "Invalid code. Ask the host for a new code or link.",
            "declined" => "The host declined.",
            "no_answer" => "The host didn't answer.",
            "version" => "These versions of Orca can't connect. Update Orca on both computers.",
            "closed" => "The Pod isn't taking guests right now.",
            "expired" => "The code has expired. Ask the host for a new one.",
            _ => "The host refused the connection.",
        },
        "unreachable" => match reason {
            "unreachable" => {
                "Couldn't reach the host. Make sure the Pod is still open and try again."
            }
            "no_shared_relay" => {
                "Couldn't reach the Pod's relay. Try hosting the Pod or switching networks."
            }
            "timeout" => "The host didn't answer in time.",
            "code_rejected" => "Invalid code. No Pod has this code.",
            "refused" => "The host refused the connection.",
            _ => "This computer couldn't open a connection.",
        },
        "host_lost" => "The connection to the host was lost and didn't come back.",
        "unanswered" => "The host didn't answer.",
        "violation" => "The connection was closed because of a protocol error.",
        _ => return None,
    })
}

fn line(ui: &Ui, words: &str, style: orca_ui::text::Style) -> Node {
    Node::paragraph(words, style, ui.theme.fg, orca_ui::tree::Align::Center)
}

/// The standby screen. `can_cancel` is whether there is a way home from it (the lab's guest
/// has one); `recap` stands between the reason and the buttons when there is one.
pub fn standby(ui: &mut Ui, view: Option<&PodView>, can_cancel: bool, recap: Option<Node>) -> Node {
    let theme = ui.theme;
    let mut rows = Vec::new();
    let cancel = |ui: &mut Ui| {
        let mut b = button(ui, Button::new(keys::CANCEL, "cancel", Kind::Line, words::CANCEL));
        b.style.margin = Rect { top: length(space::S2), ..Rect::zero() };
        b
    };
    match view {
        None => {
            rows.push(line(ui, words::CONNECTING, text::HEADING));
            if can_cancel {
                rows.push(cancel(ui));
            }
        }
        Some(view) if view.stage == "connecting" => {
            rows.push(line(ui, words::CONNECTING, text::HEADING));
            if can_cancel {
                rows.push(cancel(ui));
            }
        }
        Some(view) if view.stage == "waiting" => {
            rows.push(line(ui, words::WAITING, text::HEADING));
            if let Some(number) = view.match_number {
                rows.push(
                    Node::new(Style {
                        padding: Rect { left: length(CODE.size * 0.3), ..Rect::zero() },
                        display: Display::Flex,
                        justify_content: JustifyContent::CENTER,
                        ..Style::default()
                    })
                    .name("code")
                    .child(Node::text(
                        ui.fonts.shape(&match_digits(number), &CODE.tabular()),
                        CODE.line,
                        theme.fg,
                    )),
                );
                rows.push(Node::paragraph(
                    words::SAME_NUMBER,
                    text::META,
                    theme.fg_soft,
                    orca_ui::tree::Align::Center,
                ));
            }
            if can_cancel {
                rows.push(cancel(ui));
            }
        }
        Some(view) => {
            if let Some(reason) = over_reason(view) {
                rows.push(line(ui, reason, text::ACTION));
            }
            rows.extend(recap);
            let failed_join = view.over.as_ref().is_some_and(|o| {
                matches!(o.kind.as_str(), "refused" | "unreachable" | "unanswered")
            });
            let mut actions = Vec::new();
            if failed_join {
                actions.push(button(
                    ui,
                    Button::new(keys::JOIN, "join", Kind::Solid, crate::strings::home::JOIN)
                        .action(),
                ));
                actions.push(button(
                    ui,
                    Button::new(keys::HOME, "home", Kind::Line, words::HOME).action(),
                ));
            } else {
                actions.push(button(
                    ui,
                    Button::new(keys::HOME, "home", Kind::Solid, words::HOME).action(),
                ));
            }
            rows.push(
                Node::new(Style {
                    size: Size { width: percent(1.0), height: auto() },
                    display: Display::Grid,
                    gap: Size { width: zero(), height: length(space::S3) },
                    margin: Rect { top: length(space::S2), ..Rect::zero() },
                    ..Style::default()
                })
                .name("actions")
                .children(actions),
            );
        }
    }
    let column = Node::new(Style {
        size: Size { width: length(320.0), height: auto() },
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        gap: Size { width: zero(), height: length(space::S4) },
        ..Style::default()
    })
    .name("standby")
    .access(accesskit::Role::Status, "")
    .live(orca_ui::tree::Live::Polite)
    .children(rows);
    middle(column)
}
