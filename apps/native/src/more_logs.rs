// <wtl> project: orca | file: apps/native/src/more_logs.rs | author: watchthelight </wtl>
//! "Send logs" (ui/SendLogs.svelte): a box for what went wrong, an optional address for an
//! answer, and the log as it will be sent, open to read. Nothing goes until Send is pressed.
//! The log is read and sent off the window's thread, and comes back as a `Reply`.

use orca_interface::controls::Ui;
use orca_interface::field::Field;
use orca_interface::longtext::LongText;
use orca_interface::screens::report::{self, Logs, LogsMore, logs_words};
use orca_interface::textarea::TextArea;
use orca_ui::tree::Node;
use orca_ui::window::{Command, Event, Frame};

use crate::inbox::Msg;
use crate::more_pages::Reply;
use crate::shell::Shell;

/// The most a note may hold (`maxlength` of the box).
const MOST: usize = 4000;

/// What the dialog keeps between frames.
#[derive(Debug, Default)]
pub struct LogsState {
    pub open: bool,
    pub sending: bool,
    pub shown: LogsMore,
    pub note: TextArea,
    pub reply: Field,
    pub log: LongText,
}

impl Shell {
    /// "Send logs" was pressed in Help: the dialog opens empty, and the log is read.
    pub fn open_logs(&mut self) {
        let state = &mut self.more.logs;
        *state = LogsState { open: true, ..LogsState::default() };
        self.out.push(Command::Focus(report::keys::NOTE));
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            let preview = core.logs_preview();
            let found = (preview.version.to_owned(), preview.windows_build, preview.log);
            inbox.post(Msg::More(Reply::LogsPreview(found)));
        });
    }

    /// The dialog, as the state is now.
    pub fn logs_node(&mut self, ui: &mut Ui) -> Node {
        let state = &mut self.more.logs;
        let logs = Logs {
            note: state.note.text.clone(),
            sending: state.sending,
            more: state.shown.clone(),
        };
        report::logs_with(ui, &logs, &mut state.note, &mut state.reply, &mut state.log)
    }

    /// Typing for the note and the address. Whether the event was theirs.
    pub fn type_logs(&mut self, event: &Event, frame: &mut Frame) -> bool {
        let state = &mut self.more.logs;
        if state.sending || state.shown.sent.is_some() {
            return false;
        }
        let note = state.note.event(report::keys::NOTE, event, frame, MOST);
        let reply = state.reply.event(report::keys::REPLY, event, frame, false);
        note.taken || reply.taken
    }

    /// Escape: the dialog closes, unless a send is under way.
    pub fn logs_escape(&mut self) {
        if !self.more.logs.sending {
            self.more.logs.open = false;
        }
    }

    /// The second button (Cancel) or the first (Send, or Close once it went) was pressed.
    pub fn logs_answered(&mut self, yes: bool) {
        let state = &mut self.more.logs;
        if state.shown.sent.is_some() || !yes {
            if !state.sending {
                state.open = false;
            }
            return;
        }
        if state.sending || state.note.text.trim().is_empty() {
            return;
        }
        state.sending = true;
        state.shown.failure = None;
        let (note, reply) = (state.note.text.clone(), state.reply.text.clone());
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            inbox.post(Msg::More(Reply::LogsSent(core.logs_send(note, reply).await)));
        });
    }

    /// What the log read or the send came back with.
    pub fn logs_reply(&mut self, reply: Reply) {
        let state = &mut self.more.logs;
        match reply {
            Reply::LogsPreview((version, build, log)) => {
                let shown = if log.is_empty() { logs_words::EMPTY.to_owned() } else { log.clone() };
                state.log = LongText::new(shown);
                state.shown.preview = Some((version, build, log));
            }
            Reply::LogsSent(Ok(reference)) => {
                state.sending = false;
                state.shown.sent = Some(reference);
            }
            Reply::LogsSent(Err(reason)) => {
                state.sending = false;
                state.shown.failure = Some(logs_words::send_failed(&reason));
            }
            _ => {}
        }
    }
}
