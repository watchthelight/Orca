// <wtl> project: orca | file: crates/session/src/lib.rs | author: watchthelight </wtl>
//! Host and guest sides of a Pod as state machines that do no input or output themselves.
//!
//! - [`HostSession`]: the one copy of the Pod that counts. It decides who joins, what an intent
//!   does and when a track starts.
//! - [`GuestSession`]: the guest's copy, kept current from the host's events.
//! - [`Follower`]: keeps one side's player on the timeline, and notices what the listener does
//!   in the player.
//! - [`HostSide`] and [`GuestSide`]: a session and a follower joined up. This is what the engine
//!   drives.
//!
//! None of them reads a clock, opens a connection or touches a player. The engine tells them
//! what happened and what time it is, and does what they answer. That keeps every rule about a
//! Pod in one place and lets the tests run a whole Pod in memory.

mod asks;
mod chat;
mod follow;
mod guest;
mod handover;
mod host;
mod ops;
mod side;
mod voice;

pub use asks::{Ask, Asks};
pub use chat::{CHAT_KEEP, Chat, ChatLine};
pub use follow::{
    Command, Done, FollowOutput, FollowStatus, Follower, Playable, Seen, Shows, Target,
};
pub use guest::{
    Finish, GuestConfig, GuestOutput, GuestSession, HELLO_MS, MAX_PENDING, PENDING_SLACK_MS, Seat,
    Stage,
};
pub use handover::OFFER_MS;
pub use host::{
    ADVERT_MS, ANSWER_MS, END_GUARD_MS, GRACE_MS, HostConfig, HostOutput, HostSession, Key, Knock,
    PREPARE_MS, PREVIOUS_RESTART_MS, Proven, To, Verdict,
};
pub use ops::{INTENT_BURST, INTENTS_PER_SECOND, REMEMBERED_OPS};
pub use side::{
    ADVERT_LIMIT_US, Answer, COMMAND_LIMIT_US, Door, GuestEffect, GuestSide, HostEffect, HostSide,
    LOAD_LIMIT_US, Observed, Order, STATUS_EVERY_US, TrackMark,
};
