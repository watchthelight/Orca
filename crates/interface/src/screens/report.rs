// <wtl> project: orca | file: crates/interface/src/screens/report.rs | author: watchthelight </wtl>
//! The two reports the program asks for: what to do after a run that ended badly
//! (ui/CrashReport.svelte) and "Send logs" (ui/SendLogs.svelte). Both are an HTML `<dialog>`
//! in the top layer: a backdrop of `rgb(30 22 18 / 0.3)` over the whole window, title bar
//! included, and the `.surface` panel in the middle.

use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, Shadow, rgba, solid};

use crate::controls::Ui;
use crate::field::Field;
use crate::longtext::LongText;
use crate::textarea::TextArea;
use crate::theme::{radius, space, text};
use crate::widgets::{Button, Kind, button, checkbox};

pub mod keys {
    use super::{Key, key};
    pub const NOTE: Key = key("report.note");
    pub const REPLY: Key = key("report.reply");
    pub const LOG: Key = key("report.log");
    pub const DETAILS: Key = key("report.details");
    pub const SECONDARY: Key = key("report.secondary");
    pub const PRIMARY: Key = key("report.primary");
}

/// The words of strings/help.ts the two dialogs use.
pub mod words {
    pub const CRASH_TITLE: &str = "Orca closed unexpectedly";
    pub const CRASH_NOTE: &str = "What were you doing? (optional)";
    pub const CRASH_WITH_LOG: &str = "Include the end of Orca's log";
    pub const CRASH_DETAILS: &str = "The report";
    pub const DONT_SEND: &str = "Don't send";
    pub const SEND_REPORT: &str = "Send report";
    pub const SENDING: &str = "Sending";
    pub const CLOSE: &str = "Close";
    pub const SUPPORT_EMAIL: &str = "orca@watchthelight.org";

    /// `sent(reference)`.
    pub fn sent(reference: &str) -> String {
        if reference.is_empty() {
            "Sent. Thank you.".into()
        } else {
            format!("Sent. Thank you. If you write to us about it, mention {reference}.")
        }
    }

    /// `sendFailed(reason)`.
    pub fn send_failed(reason: &str) -> String {
        format!("Not sent: {reason}. Try again, or write to {SUPPORT_EMAIL}.")
    }
    pub const LOGS_TITLE: &str = "Send logs";
    pub const LOGS_WHAT: &str = "What happened?";
    pub const LOGS_WHAT_HINT: &str = "What you did, what you expected, and what Orca did instead.";
    pub const REPLY_TO: &str = "Your email, if you want an answer (optional)";
    pub const LOGS_INCLUDED: &str = "What will be sent";
    pub const SEND: &str = "Send";
    pub const CANCEL: &str = "Cancel";

    /// `crashLine(when)`.
    pub fn crash_line(when: &str) -> String {
        format!(
            "The last time Orca ran, it stopped on its own ({when}). A report helps us find out why."
        )
    }
}

/// What the crash report shows. `when` is the time the note was written, as the page writes it
/// with `toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })`.
#[derive(Clone, Debug)]
pub struct Crash {
    pub when: String,
    pub with_log: bool,
    pub sending: bool,
    /// Why the last try did not go, in words, under the report.
    pub failure: Option<String>,
    /// The report went: the reference the service gave (empty if none), in place of the form.
    pub sent: Option<String>,
}

/// What the logs dialog shows.
#[derive(Clone, Debug, Default)]
pub struct Logs {
    pub note: String,
    pub sending: bool,
    /// The program's side of the dialog, which `logs_with` draws: what was sent, what will be.
    pub more: LogsMore,
}

/// What the logs dialog shows beyond the note: the log as it will be sent, and how a send went.
#[derive(Clone, Debug, Default)]
pub struct LogsMore {
    /// "What will be sent" is open.
    pub open: bool,
    /// Orca's version and the Windows build, then the end of the log, once they are read.
    pub preview: Option<(String, String, String)>,
    /// Why the last send did not go.
    pub failure: Option<String>,
    /// The log went: the service's reference for it (empty when it gave none).
    pub sent: Option<String>,
}

/// The backdrop of a modal dialog and the dialog in the middle of it, in the top layer.
fn modal(dialog: Node) -> Node {
    Node::new(Style {
        position: Position::Absolute,
        inset: Rect::length(0.0),
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("backdrop")
    .top()
    .look(Look { ground: Some(solid(rgba(30, 22, 18, 0.3))), ..Look::default() })
    .child(dialog)
}

/// `.report`: the panel, 520 wide, its rows 8 apart.
fn panel(ui: &Ui, name: &'static str, rows: Vec<Node>) -> Node {
    let theme = ui.theme;
    Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![fr(1.0)],
        gap: Size { width: zero(), height: length(space::S2) },
        size: Size { width: length(520.0), height: auto() },
        padding: Rect::length(space::S6),
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name(name)
    .access(accesskit::Role::Dialog, "")
    .look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        ..Look::default()
    })
    .children(rows)
}

fn title(ui: &Ui, words: &str, below: f32) -> Node {
    let mut node =
        Node::text(ui.fonts.shape(words, &text::HEADING), text::HEADING.line, ui.theme.fg);
    node.style.margin.bottom = length(below);
    node
}

/// `.report__label`.
fn label(ui: &Ui, words: &str) -> Node {
    let style = text::META.weight(600.0);
    let mut node = Node::text(ui.fonts.shape(words, &style), style.line, ui.theme.fg_soft);
    node.style.margin.top = length(space::S2);
    node
}

/// The pixels of the corner grip Chromium draws on a textarea that can be resized, from the
/// 2.5.6 picture of the crash report: offset from the box's right and bottom edge, colour.
const GRIP: &[(i8, i8, u32)] = &[
    (-4, -11, 0xd3d6d9),
    (-5, -10, 0xd3d6d9),
    (-4, -10, 0x7b7c7d),
    (-6, -9, 0xd3d6d9),
    (-5, -9, 0x7b7c7d),
    (-4, -9, 0xeeeff0),
    (-7, -8, 0xd3d6d9),
    (-6, -8, 0x7b7c7d),
    (-5, -8, 0xeeeff0),
    (-4, -8, 0xf9fcff),
    (-8, -7, 0xd3d6d9),
    (-7, -7, 0x7b7c7d),
    (-6, -7, 0xeeeff0),
    (-5, -7, 0xf9fcff),
    (-4, -7, 0xd3d6d9),
    (-9, -6, 0xd3d6d9),
    (-8, -6, 0x7b7c7d),
    (-7, -6, 0xeeeff0),
    (-6, -6, 0xf9fcff),
    (-5, -6, 0xd3d6d9),
    (-4, -6, 0x7b7c7d),
    (-3, -6, 0x6f7c8c),
    (-10, -5, 0xd3d6d9),
    (-9, -5, 0x7b7c7d),
    (-8, -5, 0xeeeff0),
    (-7, -5, 0xf9fcff),
    (-6, -5, 0xd3d6d9),
    (-5, -5, 0x7b7c7d),
    (-4, -5, 0xadb3b9),
    (-10, -4, 0x636566),
    (-9, -4, 0xeeeff0),
    (-8, -4, 0xf9fcff),
    (-6, -4, 0x636566),
    (-5, -4, 0xadb3b9),
    (-4, -4, 0x455264),
    (-10, -3, 0xd3d6d9),
    (-9, -3, 0xf9fcff),
    (-6, -3, 0x505b6a),
    (-11, -2, 0xaeb7c2),
    (-10, -2, 0xaeb7c2),
    (-9, -2, 0xaeb7c2),
    (-8, -2, 0x3a495e),
    (-4, -2, 0x495769),
    (-3, -2, 0xbcc3cd),
];

/// The corner grip of a text area, drawn over it.
fn grip(node: Node) -> Node {
    node.with(Box::new(|canvas, rect| {
        let right = rect.right.round();
        let bottom = rect.bottom.round();
        for &(dx, dy, colour) in GRIP {
            let paint = sk::Paint::new(orca_ui::tree::hex(colour), None);
            let (x, y) = (right + f32::from(dx), bottom + f32::from(dy));
            canvas.draw_rect(sk::Rect::new(x, y, x + 1.0, y + 1.0), &paint);
        }
    }))
}

/// A `textarea.field` of `rows` lines, focused (the dialog's first control takes the focus
/// when it opens, and a text area shows the focus mark for the keyboard and the pointer).
fn textarea(ui: &Ui, key: Key, rows: u32, label: &str, placeholder: &str, value: &str) -> Node {
    let theme = ui.theme;
    let mut node = Node::new(Style {
        display: Display::Block,
        size: Size { width: percent(1.0), height: length(rows as f32 * 20.0 + 16.0 + 2.0) },
        padding: Rect {
            left: length(space::S3),
            right: length(space::S3),
            top: length(space::S2),
            bottom: length(space::S2),
        },
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("note")
    .key(key)
    .editable(value)
    .access(accesskit::Role::MultilineTextInput, label)
    .look(Look {
        ground: Some(solid(theme.lift)),
        border: Some((1.0, theme.rule)),
        corners: Corners::orca(radius::CONTROL),
        // No ring: the reference is taken with the focus taken off the box (`blur()`), so the
        // dialog is drawn at rest.
        ..Look::default()
    })
    .with(Box::new(|canvas, rect| {
        // The grip is drawn over the corner, one pixel at a time.
        let right = rect.right.round();
        let bottom = rect.bottom.round();
        for &(dx, dy, colour) in GRIP {
            let paint = sk::Paint::new(orca_ui::tree::hex(colour), None);
            let (x, y) = (right + f32::from(dx), bottom + f32::from(dy));
            canvas.draw_rect(sk::Rect::new(x, y, x + 1.0, y + 1.0), &paint);
        }
    }));
    if value.is_empty() && !placeholder.is_empty() {
        node = node.child(Node::paragraph(placeholder, text::BODY, theme.fg_soft, Align::Start));
    } else if !value.is_empty() {
        node = node.child(Node::paragraph(value, text::BODY, theme.fg, Align::Start));
    }
    node
}

/// `<details>`: the disclosure triangle and the summary; the triangle points down when open.
fn details(ui: &Ui, summary: &str, open: bool) -> Node {
    let style = text::META;
    let soft = ui.theme.fg_soft;
    let marker = Node::drawing(
        12.703125,
        style.line,
        Box::new(move |canvas, rect| {
            let mut paint = sk::Paint::new(soft, None);
            paint.set_anti_alias(true);
            let mut path = sk::PathBuilder::new();
            if open {
                path.move_to((rect.left, rect.top + 5.4));
                path.line_to((rect.left + 7.6, rect.top + 5.4));
                path.line_to((rect.left + 3.8, rect.top + 12.0));
            } else {
                path.move_to((rect.left, rect.top + 4.2));
                path.line_to((rect.left, rect.top + 11.8));
                path.line_to((rect.left + 6.6, rect.top + 8.0));
            }
            path.close();
            canvas.draw_path(&path.detach(), &paint);
        }),
    );
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        size: Size { width: auto(), height: length(style.line) },
        ..Style::default()
    })
    .name("details")
    .key(keys::DETAILS)
    .access(accesskit::Role::DisclosureTriangle, summary)
    .child(marker)
    .child(Node::text(ui.fonts.shape(summary, &style), style.line, soft))
}

/// `.report__actions`: the two buttons at the right, 16 below the rest.
fn actions(ui: &mut Ui, secondary: Button, primary: Button) -> Node {
    let (a, b) = (button(ui, secondary), button(ui, primary));
    Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::FLEX_END,
        gap: Size { width: length(space::S2), height: zero() },
        margin: Rect { top: length(space::S4), ..Rect::zero() },
        ..Style::default()
    })
    .name("actions")
    .children([a, b])
}

/// `.report__actions` with one button.
fn actions_one(ui: &mut Ui, only: Button) -> Node {
    let one = button(ui, only);
    Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::FLEX_END,
        margin: Rect { top: length(space::S4), ..Rect::zero() },
        ..Style::default()
    })
    .name("actions")
    .child(one)
}

fn email(ui: &mut Ui) -> Node {
    let mut field = Field::new("");
    field.node(ui, keys::REPLY, "reply", words::REPLY_TO, "")
}

/// The dialog of ui/CrashReport.svelte, asking, over a screen. Returns the top layer's box.
pub fn crash(ui: &mut Ui, crash: &Crash) -> Node {
    let (mut note, mut reply) = (Field::area(""), Field::new(""));
    // Nothing is typed, so the first control has the focus as it opens, as it does there.
    ui.frame.focused = Some(keys::NOTE);
    crash_with(ui, crash, &mut note, &mut reply)
}

/// The inner width of the report's text area: the panel less its padding, then the field's
/// border and padding.
const AREA_ROOM: f32 = 520.0 - 2.0 * space::S6 - 2.0 - 2.0 * space::S3;

/// The same with the two fields the person writes in: what happened, and where to answer.
pub fn crash_with(ui: &mut Ui, crash: &Crash, note: &mut Field, reply: &mut Field) -> Node {
    let theme = ui.theme;
    let heading = title(ui, words::CRASH_TITLE, 0.0);
    if let Some(reference) = &crash.sent {
        let sent = words::sent(reference);
        let said = Node::paragraph(sent.clone(), text::BODY, theme.fg_soft, Align::Start)
            .access(accesskit::Role::Status, sent)
            .live(orca_ui::tree::Live::Polite);
        let close = actions_one(ui, Button::new(keys::PRIMARY, "close", Kind::Solid, words::CLOSE));
        return modal(panel(ui, "report", vec![heading, said, close]));
    }
    let line =
        Node::paragraph(words::crash_line(&crash.when), text::BODY, theme.fg_soft, Align::Start);
    let area = grip(note.node_area(ui, keys::NOTE, words::CRASH_NOTE, "", 3, AREA_ROOM));
    let reply = reply.node(ui, keys::REPLY, "reply", words::REPLY_TO, "");
    let note = area;
    let check = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        margin: Rect { top: length(space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("with-log")
    .key(keys::LOG)
    .access(accesskit::Role::CheckBox, words::CRASH_WITH_LOG)
    .toggled(crash.with_log)
    .child(checkbox(crash.with_log, false))
    .child(Node::text(
        ui.fonts.shape(words::CRASH_WITH_LOG, &text::BODY),
        text::BODY.line,
        theme.fg,
    ));
    let mut rows = vec![
        heading,
        line,
        label(ui, words::CRASH_NOTE),
        note,
        label(ui, words::REPLY_TO),
        reply,
        check,
        details(ui, words::CRASH_DETAILS, false),
    ];
    if let Some(failure) = &crash.failure {
        rows.push(
            Node::paragraph(failure.clone(), text::META, theme.fg_soft, Align::Start)
                .access(accesskit::Role::Status, failure.clone())
                .live(orca_ui::tree::Live::Polite),
        );
    }
    let go = if crash.sending { words::SENDING } else { words::SEND_REPORT };
    rows.push(actions(
        ui,
        Button::new(keys::SECONDARY, "dont-send", Kind::Line, words::DONT_SEND)
            .disabled(crash.sending),
        Button::new(keys::PRIMARY, "send", Kind::Solid, go).disabled(crash.sending),
    ));
    modal(panel(ui, "report", rows))
}

/// The dialog of ui/SendLogs.svelte, over a screen.
pub fn logs(ui: &mut Ui, logs: &Logs) -> Node {
    let heading = title(ui, words::LOGS_TITLE, space::S2);
    let note = textarea(ui, keys::NOTE, 4, words::LOGS_WHAT, words::LOGS_WHAT_HINT, &logs.note);
    let reply = email(ui);
    let mut summary = details(ui, words::LOGS_INCLUDED, false);
    summary.style.margin.top = length(space::S2);
    let rows = vec![
        heading,
        label(ui, words::LOGS_WHAT),
        note,
        label(ui, words::REPLY_TO),
        reply,
        summary,
        actions(
            ui,
            Button::new(keys::SECONDARY, "cancel", Kind::Line, words::CANCEL)
                .disabled(logs.sending),
            Button::new(keys::PRIMARY, "send", Kind::Solid, words::SEND)
                .disabled(logs.sending || logs.note.trim().is_empty()),
        ),
    ];
    modal(panel(ui, "report", rows))
}

/// More of the words of strings/help.ts the logs dialog has once it works.
pub mod logs_words {
    pub const SENDING: &str = "Sending";
    pub const CLOSE: &str = "Close";
    pub const EMPTY: &str = "The log is empty.";
    pub const SUPPORT: &str = "orca@watchthelight.org";

    pub fn sent(reference: &str) -> String {
        if reference.is_empty() {
            "Sent. Thank you.".to_string()
        } else {
            format!("Sent. Thank you. If you write to us about it, mention {reference}.")
        }
    }

    pub fn send_failed(reason: &str) -> String {
        format!("Not sent: {reason}. Try again, or write to {SUPPORT}.")
    }

    pub fn facts(version: &str, build: &str) -> String {
        let build = if build.is_empty() { "unknown" } else { build };
        format!(
            "Orca {version}, Windows build {build}, and the end of the log below. Links, codes, email addresses, network addresses and account names were taken out when it was written."
        )
    }
}

/// The room the log has in the panel: its width less the 15 of the bar it scrolls with.
const LOG_WIDTH: f32 = 520.0 - 2.0 * space::S6 - 2.0 - 15.0;

/// The box for the note (`textarea.field`, 4 rows): the same look and grip as the static one,
/// with a text area's own lines in it.
fn note_box(
    ui: &mut Ui,
    note: &mut TextArea,
    label_text: &str,
    placeholder: &str,
    rows: usize,
) -> Node {
    let theme = ui.theme;
    let focused = ui.frame.focused == Some(keys::NOTE);
    // 520 less the panel's padding and border, less the box's own border and padding.
    let width = 520.0 - 2.0 * space::S6 - 2.0 - 2.0 - 2.0 * space::S3;
    let content = note.content(ui, keys::NOTE, rows, width, placeholder);
    Node::new(Style {
        display: Display::Block,
        size: Size { width: percent(1.0), height: length(rows as f32 * 20.0 + 16.0 + 2.0) },
        padding: Rect {
            left: length(space::S3),
            right: length(space::S3),
            top: length(space::S2),
            bottom: length(space::S2),
        },
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("note")
    .key(keys::NOTE)
    .editable(note.text.clone())
    .access(accesskit::Role::MultilineTextInput, label_text)
    .look(Look {
        ground: Some(solid(theme.lift)),
        border: Some((1.0, theme.rule)),
        corners: Corners::orca(radius::CONTROL),
        outline: focused.then_some((2.0, -1.0, theme.fg)),
        ..Look::default()
    })
    .with(Box::new(|canvas, rect| {
        let right = rect.right.round();
        let bottom = rect.bottom.round();
        for &(dx, dy, colour) in GRIP {
            let paint = sk::Paint::new(orca_ui::tree::hex(colour), None);
            let (x, y) = (right + f32::from(dx), bottom + f32::from(dy));
            canvas.draw_rect(sk::Rect::new(x, y, x + 1.0, y + 1.0), &paint);
        }
    }))
    .child(content)
}

/// The dialog of ui/SendLogs.svelte as it works: the note and the address typed into their
/// fields, the log as it will be sent open to read, and the word that it went.
pub fn logs_with(
    ui: &mut Ui,
    logs: &Logs,
    note: &mut TextArea,
    reply: &mut Field,
    log: &mut LongText,
) -> Node {
    let theme = ui.theme;
    if let Some(reference) = &logs.more.sent {
        let heading = title(ui, words::LOGS_TITLE, space::S2);
        let line =
            Node::paragraph(logs_words::sent(reference), text::BODY, theme.fg_soft, Align::Start);
        let close = button(ui, Button::new(keys::PRIMARY, "close", Kind::Solid, logs_words::CLOSE));
        let actions = Node::new(Style {
            display: Display::Flex,
            justify_content: JustifyContent::FLEX_END,
            gap: Size { width: length(space::S2), height: zero() },
            margin: Rect { top: length(space::S4), ..Rect::zero() },
            ..Style::default()
        })
        .name("actions")
        .child(close);
        return modal(panel(ui, "report", vec![heading, line, actions]));
    }
    let heading = title(ui, words::LOGS_TITLE, space::S2);
    let box_ = note_box(ui, note, words::LOGS_WHAT, words::LOGS_WHAT_HINT, 4);
    let address = reply.node(ui, keys::REPLY, "reply", words::REPLY_TO, "");
    let mut inside = Vec::new();
    if logs.more.open
        && let Some((version, build, text_log)) = &logs.more.preview
    {
        let _ = text_log;
        inside.push(Node::paragraph(
            logs_words::facts(version, build),
            text::META,
            theme.fg_soft,
            Align::Start,
        ));
        let long = log.node(LOG_WIDTH, theme.fg_soft);
        let mut scroller = Node::new(Style {
            display: Display::Block,
            max_size: Size { width: auto(), height: length(180.0) },
            margin: Rect { top: length(space::S2), bottom: length(12.0), ..Rect::zero() },
            ..Style::default()
        })
        .name("report-log")
        .scrolls(0.0)
        .classic_scrollbar()
        .child(long);
        scroller.style.size.width = percent(1.0);
        inside.push(scroller);
    }
    let mut summary = details(ui, words::LOGS_INCLUDED, logs.more.open);
    summary.style.margin.top = length(space::S2);
    let mut block = vec![summary];
    block.extend(inside);
    let block = Node::new(Style { display: Display::Block, ..Style::default() })
        .name("details-box")
        .children(block);
    let mut rows = vec![
        heading,
        label(ui, words::LOGS_WHAT),
        box_,
        label(ui, words::REPLY_TO),
        address,
        block,
    ];
    if let Some(said) = &logs.more.failure {
        rows.push(Node::paragraph(said.clone(), text::META, theme.fg_soft, Align::Start));
    }
    rows.push(actions(
        ui,
        Button::new(keys::SECONDARY, "cancel", Kind::Line, words::CANCEL).disabled(logs.sending),
        Button::new(
            keys::PRIMARY,
            "send",
            Kind::Solid,
            if logs.sending { logs_words::SENDING } else { words::SEND },
        )
        .disabled(logs.sending || note.text.trim().is_empty()),
    ));
    modal(panel(ui, "report", rows))
}
