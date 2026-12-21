// <wtl> project: orca | file: crates/protocol/src/voice.rs | author: watchthelight </wtl>
//! Discord Sync choices and the host's ordered turn list (minor 10).
use crate::{Invalid, ParticipantId, SEATS, Validate, validate::ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMode {
    Off,
    Sing,
    Listen,
    /// Legacy only. Current hosts treat this choice as Listen.
    Duet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSeat {
    pub who: ParticipantId,
    pub mode: VoiceMode,
    /// Rounded round trip to Discord. No channel, server or Discord identity.
    pub ping_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voices {
    /// The first seat has the turn if active is one. Older hosts may send two.
    pub active: u8,
    pub seats: Vec<VoiceSeat>,
}

/// A guest reports its own alignment. The host returns the group result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceTiming {
    /// Additional playback allowance for the singer or the pair, in ms.
    pub output_ms: u16,
    /// Player timestamps agree with their respective targets.
    pub synced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<VoiceCheck>,
}

/// Minor 14. Each participant reports its local timing settings to the host.
/// The host returns only the singer's offset and combined readiness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceCheck {
    pub singer: ParticipantId,
    pub manual_ms: i16,
    pub applied_ms: u16,
    /// Playout plus the difference between the listener's two render routes.
    pub receiver_ms: i16,
    /// Fresh call readings and applicable routes, without device identifiers.
    pub complete: bool,
}

impl Validate for Voices {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(self.seats.len() <= SEATS, "voices", "too many seats")?;
        for (i, seat) in self.seats.iter().enumerate() {
            ensure(
                seat.mode != VoiceMode::Off && seat.ping_ms.unwrap_or(0) <= 1000,
                "voices",
                "invalid seat",
            )?;
            ensure(!self.seats[..i].iter().any(|s| s.who == seat.who), "voices", "duplicate")?;
        }
        let ok = match self.seats.get(..usize::from(self.active)) {
            Some([]) => true,
            Some([one]) => one.mode == VoiceMode::Sing,
            Some([a, b]) => a.mode == VoiceMode::Duet && b.mode == VoiceMode::Duet,
            _ => false,
        };
        ensure(ok, "voices.active", "invalid turn")
    }
}
