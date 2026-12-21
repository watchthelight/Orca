// <wtl> project: orca | file: crates/protocol/tests/names.rs | author: watchthelight </wtl>
//! Pins the wire name of every enumeration value.
//!
//! A name never changes meaning within a major version, so a rename has to fail a test. Each
//! table below is matched exhaustively: adding a variant without adding its name here does not
//! compile.

use orca_protocol::{
    AvailabilityState, Capability, EndReason, FollowMode, LoadFailure, LockState, Outcome,
    ParticipantChange, ParticipantId, PlayState, PlayerState, Presence, ProviderKind, Readiness,
    ReadyOutcome, RefuseReason, RejectReason, RepeatMode, TimelineCause, TransitionReason,
    VoiceMode,
};
use serde_json::{Value, json};

/// Checks a closed enumeration: every listed value has its name both ways, and an unknown name
/// is an error.
macro_rules! closed {
    ($ty:ident { $($variant:ident => $name:literal,)+ }) => {{
        let name_of = |value: $ty| match value { $($ty::$variant => $name,)+ };
        for value in [$($ty::$variant,)+] {
            let name = name_of(value);
            assert_eq!(serde_json::to_value(value).expect("serialize"), json!(name));
            assert_eq!(serde_json::from_value::<$ty>(json!(name)).expect("parse"), value);
        }
        assert!(serde_json::from_value::<$ty>(json!("something_else")).is_err());
        assert!(serde_json::from_value::<$ty>(json!(0)).is_err());
    }};
}

/// Checks an open enumeration: as above, except that an unknown name becomes the last variant.
macro_rules! open {
    ($ty:ident { $($variant:ident => $name:literal,)+ } else $other:ident) => {{
        let name_of = |value: $ty| match value {
            $($ty::$variant => Some($name),)+
            $ty::$other => None,
        };
        for value in [$($ty::$variant,)+] {
            let name = name_of(value).expect("named");
            assert_eq!(serde_json::to_value(value).expect("serialize"), json!(name));
            assert_eq!(serde_json::from_value::<$ty>(json!(name)).expect("parse"), value);
        }
        assert_eq!(name_of($ty::$other), None);
        let unknown = serde_json::from_value::<$ty>(json!("something_else")).expect("parse");
        assert_eq!(unknown, $ty::$other);
        assert!(serde_json::from_value::<$ty>(Value::Null).is_err());
    }};
}

#[test]
fn closed_enumerations() {
    closed!(VoiceMode {
        Off => "off",
        Sing => "sing",
        Listen => "listen",
        Duet => "duet",
    });
    closed!(PlayState {
        Idle => "idle",
        Preparing => "preparing",
        Playing => "playing",
        Paused => "paused",
    });
    closed!(RepeatMode {
        Off => "off",
        Track => "track",
        Queue => "queue",
    });
    closed!(Presence {
        Here => "here",
        Reconnecting => "reconnecting",
        Gone => "gone",
    });
    closed!(Readiness {
        Waiting => "waiting",
        Ready => "ready",
        Failed => "failed",
    });
    closed!(ReadyOutcome {
        Ready => "ready",
        Failed => "failed",
    });
    closed!(Outcome {
        Applied => "applied",
        Noop => "noop",
        Rejected => "rejected",
    });
}

#[test]
fn open_enumerations() {
    open!(ProviderKind {
        Spotify => "spotify",
        Tidal => "tidal",
        YoutubeMusic => "youtube_music",
        Qobuz => "qobuz",
        AppleMusic => "apple_music",
        SoundCloud => "soundcloud",
        Simulated => "simulated",
        None => "none",
    } else Other);
    open!(AvailabilityState {
        Pending => "pending",
        Matched => "matched",
        Alternative => "alternative",
        Unavailable => "unavailable",
    } else Other);
    open!(Capability {
        ObserveTrack => "observe_track",
        Artwork => "artwork",
        Position => "position",
        Play => "play",
        Pause => "pause",
        Seek => "seek",
        Next => "next",
        Previous => "previous",
        LoadTrack => "load_track",
        Search => "search",
        ObserveQueue => "observe_queue",
        ModifyQueue => "modify_queue",
        Events => "events",
    } else Other);
    open!(RefuseReason {
        Full => "full",
        Busy => "busy",
        Invitation => "invitation",
        Declined => "declined",
        NoAnswer => "no_answer",
        Version => "version",
        Closed => "closed",
        Expired => "expired",
    } else Other);
    open!(EndReason {
        HostEnded => "host_ended",
        HostQuit => "host_quit",
        Removed => "removed",
    } else Other);
    open!(TransitionReason {
        Start => "start",
        Ended => "ended",
        Skip => "skip",
        Jump => "jump",
        Previous => "previous",
        Repeat => "repeat",
        Unplayable => "unplayable",
    } else Other);
    open!(TimelineCause {
        Play => "play",
        Pause => "pause",
        Seek => "seek",
        Start => "start",
        Resync => "resync",
    } else Other);
    open!(LoadFailure {
        Unavailable => "unavailable",
        Player => "player",
        Timeout => "timeout",
        Mismatch => "mismatch",
        Independent => "independent",
    } else Other);
    open!(RejectReason {
        NotAllowed => "not_allowed",
        Gone => "gone",
        AnchorGone => "anchor_gone",
        Full => "full",
        Stale => "stale",
        Invalid => "invalid",
        TooFast => "too_fast",
    } else Other);
    open!(ParticipantChange {
        Joined => "joined",
        Dropped => "dropped",
        Returned => "returned",
        Left => "left",
        Updated => "updated",
    } else Other);
    open!(FollowMode {
        Following => "following",
        Independent => "independent",
    } else Other);
    open!(PlayerState {
        Absent => "absent",
        Idle => "idle",
        Loading => "loading",
        Playing => "playing",
        Paused => "paused",
        Error => "error",
    } else Other);
    open!(LockState {
        Idle => "idle",
        Acquiring => "acquiring",
        Locked => "locked",
        Correcting => "correcting",
        Cooldown => "cooldown",
        Stabilizing => "stabilizing",
        Holding => "holding",
    } else Other);
}

#[test]
fn seats_are_zero_to_seven() {
    // The host is 0 and the guests 1 to 7 (docs/decisions/0019-eight-person-pods.md).
    for (at, id) in ParticipantId::ALL.into_iter().enumerate() {
        assert_eq!(serde_json::to_value(id).expect("serialize"), json!(at));
        assert_eq!(serde_json::from_value::<ParticipantId>(json!(at)).expect("parse"), id);
    }
    assert_eq!(ParticipantId::ALL.len(), 8);
    assert_eq!(ParticipantId::GUESTS.len(), 7);
    assert_eq!(serde_json::to_value(ParticipantId::SECOND_GUEST).expect("serialize"), json!(2));
    for bad in [json!(8), json!(255), json!(-1), json!("host"), json!(0.5), Value::Null] {
        assert!(serde_json::from_value::<ParticipantId>(bad.clone()).is_err(), "{bad}");
    }
    assert!(!ParticipantId::HOST.is_guest());
    assert!(ParticipantId::GUESTS.iter().all(|seat| seat.is_guest()));
}

#[test]
fn per_seat_values_are_an_array_of_eight() {
    let readiness = serde_json::to_value(orca_protocol::PerPeer::both(0u8)).expect("serialize");
    assert_eq!(readiness, json!([0, 0, 0, 0, 0, 0, 0, 0]));
    // A minor 2 array of three is not read as a Pod of eight.
    assert!(serde_json::from_value::<orca_protocol::PerPeer<u8>>(json!([0, 0, 0])).is_err());
}
