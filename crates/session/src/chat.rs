// <wtl> project: orca | file: crates/session/src/chat.rs | author: watchthelight </wtl>
//! The Pod's chat (protocol minor 4, Orca 2.1): the lines said in this Pod, in memory only.
//! Nothing here is written anywhere; the lines go with the session when the Pod ends or this
//! side leaves.

use orca_protocol::ParticipantId;
use serde::Serialize;

/// How many lines a side keeps. Older ones drop off the top.
pub const CHAT_KEEP: usize = 300;

/// One line of chat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChatLine {
    /// Counts up from 1 within this side's copy of the Pod, so the page can tell new lines.
    pub n: u64,
    /// Who said it.
    pub who: ParticipantId,
    /// What, one line.
    pub text: String,
    /// When the host passed it on, in microseconds on the host's clock.
    pub at: u64,
}

/// The lines of one Pod.
#[derive(Clone, Debug, Default)]
pub struct Chat {
    lines: Vec<ChatLine>,
    next: u64,
}

impl Chat {
    pub fn push(&mut self, who: ParticipantId, text: String, at: u64) {
        self.next += 1;
        self.lines.push(ChatLine { n: self.next, who, text, at });
        if self.lines.len() > CHAT_KEEP {
            let extra = self.lines.len() - CHAT_KEEP;
            self.lines.drain(..extra);
        }
    }

    pub fn lines(&self) -> &[ChatLine] {
        &self.lines
    }

    /// Two seats swapped, as when the Pod is handed to a guest (minor 8): what the host said
    /// stays that person's, in the seat that person sits in now.
    pub(crate) fn swap_seats(&mut self, a: ParticipantId, b: ParticipantId) {
        for line in &mut self.lines {
            line.who = crate::handover::swapped(line.who, a, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_count_up_and_the_oldest_drop_off() {
        let mut chat = Chat::default();
        for i in 0..(CHAT_KEEP + 5) {
            chat.push(ParticipantId::HOST, format!("line {i}"), i as u64);
        }
        assert_eq!(chat.lines().len(), CHAT_KEEP);
        assert_eq!(chat.lines()[0].n, 6);
        assert_eq!(chat.lines().last().map(|l| l.n), Some(CHAT_KEEP as u64 + 5));
    }
}
