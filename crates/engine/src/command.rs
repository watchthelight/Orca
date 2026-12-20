// <wtl> project: orca | file: crates/engine/src/command.rs | author: watchthelight </wtl>
//! What the interface can ask of a Pod, and why a request did nothing.

use orca_protocol::{
    ItemId, ParticipantId, Permissions, Place, ProviderRef, Reaction, RejectReason, RepeatMode,
    Track,
};
use orca_sync::Tuning;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A request from the interface. The same set on both sides: one that the role cannot carry out
/// is answered with [`Refusal::HostOnly`] or [`Refusal::GuestOnly`].
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Command {
    /// Local Windows output estimates. No device information crosses the link.
    VoiceOutput {
        singer_ms: u16,
        listener_ms: i16,
        ping_ms: Option<u16>,
        buffer_ms: Option<u16>,
        #[serde(default)]
        singer_ready: bool,
        #[serde(default)]
        listener_ready: bool,
    },
    /// A missing mode updates timing only. Playout buffer stays on this device.
    Voice { mode: Option<orca_protocol::VoiceMode>, ping_ms: Option<u16>, buffer_ms: Option<u16> },
    /// Put tracks into the queue. At most `orca_protocol::validate::MAX_ADD_ITEMS` at once.
    Add {
        /// The tracks, in the order they are to play.
        tracks: Vec<Track>,
        /// Where they go.
        place: Place,
        /// A dedication on the first of them, shown to everyone when it starts (minor 4).
        #[serde(default)]
        note: Option<String>,
    },
    /// Ask everyone in the Pod whether their service has these tracks, before any of them is
    /// queued (minor 7): at most `orca_protocol::ASK_MOST`. This side's older question is
    /// replaced; no tracks takes it back. The answers come in the Pod's state (`who_has`).
    Ask {
        /// The tracks, as the search gave them.
        tracks: Vec<Track>,
    },
    /// Say something in the Pod's chat (minor 4): one line, at most 500 characters.
    Chat {
        /// What.
        text: String,
    },
    /// Give or take back one of this side's reactions to an item (minor 4).
    React {
        /// The item.
        item: ItemId,
        /// Which reaction.
        reaction: Reaction,
        /// Given, or taken back.
        on: bool,
    },
    /// Move an item.
    Move {
        /// The item.
        item: ItemId,
        /// Where to.
        place: Place,
    },
    /// Take an item out of the queue.
    Remove {
        /// The item.
        item: ItemId,
    },
    /// Empty the upcoming part of the queue.
    Clear,
    /// Shuffle the upcoming part of the queue.
    Shuffle,
    /// Put the upcoming part of the queue in turns by who added each track. The host works
    /// the order out. A host before minor 9 does not know it and the request is refused here.
    Balance,
    /// Set the repeat mode.
    Repeat {
        /// The mode.
        mode: RepeatMode,
    },
    /// Play.
    Play,
    /// Pause.
    Pause,
    /// Move within the current track.
    Seek {
        /// Where to, in milliseconds.
        position_ms: u32,
    },
    /// End the current track early.
    Next,
    /// Restart the current track, or go back to the one before it.
    Previous,
    /// Play this item now.
    Jump {
        /// The item.
        item: ItemId,
    },
    /// Line this side's player up with the Pod now, and try again what failed.
    Resync,
    /// Guest: forget what was learned about the host's clock and measure again.
    ResetClock,
    /// Change how this side keeps its player on the timeline.
    Tuning {
        /// The new values. They are clamped to the allowed ranges.
        tuning: Tuning,
    },
    /// Follow the Pod, or leave the player alone and listen independently.
    Follow {
        /// `true` to follow.
        on: bool,
    },
    /// Change this side's own picture: an encoded WebP file of at most 32 KiB, or `None` for
    /// no picture. The other side is told, and the view's `pictures` follows.
    SetPicture {
        /// The WebP bytes. One that breaks the rules is refused with [`Refusal::Invalid`].
        image: Option<Vec<u8>>,
    },
    /// Host: let the person who is waiting in, or not.
    Answer {
        /// `true` to let them in.
        admit: bool,
    },
    /// Host: change what the guest may do.
    Permissions {
        /// The new permissions.
        permissions: Permissions,
    },
    /// Host: whether new guests need approval for both links and codes.
    ConfirmEveryone {
        /// `true` to ask every time.
        on: bool,
    },
    /// Host: take a guest out of the Pod.
    RemoveGuest {
        /// Whose seat.
        who: ParticipantId,
    },
    /// Host: make a new invitation link. The old one stops working.
    NewLink,
    /// Host: draw a new Pod code. The old one stops working.
    NewCode,
    /// Host: every open invitation stops working.
    CancelInvitations,
    /// Host: offer the Pod to a guest, who becomes its host on saying yes, or take the offer
    /// back with nobody (minor 8). Nothing starts on the guest's computer before that yes.
    OfferHost {
        /// The guest, or nobody to take the offer back.
        #[serde(default)]
        to: Option<ParticipantId>,
    },
    /// Guest: say yes or no to the host's offer of the Pod (minor 8). On a yes this side
    /// starts to listen for the others, and the host hands the Pod over.
    AnswerOffer {
        /// Yes or no.
        accept: bool,
    },
    /// Guest: leave the Pod. Host: end it.
    Leave,
    /// Set the player's volume: its own slider, or its level in the Windows mixer without its page.
    Volume {
        /// 0.0 to 1.0.
        level: f32,
    },
    /// Change the name this side is shown by, in the Pod that runs now. It goes as the
    /// `profile` intent every version of the protocol has, so the other sides show it at once
    /// and nothing about playback changes. A name that breaks the profile rules is refused with
    /// [`Refusal::Invalid`].
    Rename {
        /// The new name, as the person typed it; it is trimmed.
        name: String,
    },
    /// Mute or unmute the player on this computer only. Nothing goes to the Pod: the player goes
    /// on playing on the timeline, so it is in time when the mute comes off.
    Mute {
        /// Whether it is muted.
        muted: bool,
    },
    /// Play the other recording the catalog found for this item.
    AcceptAlternative {
        /// The item.
        item: ItemId,
    },
    /// Use this track of the listener's own service for an item.
    Attach {
        /// The item.
        item: ItemId,
        /// The track: the service and its id, as `orca_catalog::parse_track_link` reads a link.
        link: ProviderRef,
    },
}

/// Why a request did nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Refusal {
    /// The Pod's rules said no.
    #[error("the Pod said no: {reason:?}")]
    Rejected {
        /// The rule.
        reason: RejectReason,
    },
    /// Only the host can do this.
    #[error("only the host can do this")]
    HostOnly,
    /// Only a guest can do this.
    #[error("only a guest can do this")]
    GuestOnly,
    /// The Pod is over.
    #[error("the Pod is over")]
    Over,
    /// The request breaks a rule of the protocol.
    #[error("the request breaks a rule: {what}")]
    Invalid {
        /// The rule, as the protocol names it.
        what: String,
    },
    /// The item is not in the queue.
    #[error("that item is not in the queue")]
    NoItem,
    /// The track belongs to another service than this side's player.
    #[error("that is not a track of this player's service")]
    WrongService,
    /// The catalog found no other recording for this item.
    #[error("no other recording was found for this item")]
    NoAlternative,
    /// Nobody is waiting to be let in.
    #[error("nobody is waiting to be let in")]
    NobodyAsking,
    /// The invitation could not be made.
    #[error("the invitation could not be made: {what}")]
    Invitation {
        /// What the transport said.
        what: String,
    },
    /// Nothing is playing.
    #[error("nothing is playing")]
    NothingCurrent,
    /// The service has no track with this id.
    #[error("the service has no track with this id")]
    NoSuchTrack,
    /// An earlier request about this item is still under way.
    #[error("an earlier request about this item is still under way")]
    Busy,
    /// The player did not take the command.
    #[error("the player did not take the command: {what}")]
    Player {
        /// What the player's adapter said.
        what: String,
    },
    /// The Pod is not offered to this side, or no longer.
    #[error("the Pod is not offered to this side")]
    NoOffer,
    /// This side could not start to host the Pod.
    #[error("this side could not start hosting: {what}")]
    Hosting {
        /// What the transport said.
        what: String,
    },
}

impl Refusal {
    pub(crate) const fn rejected(reason: RejectReason) -> Self {
        Self::Rejected { reason }
    }
}
