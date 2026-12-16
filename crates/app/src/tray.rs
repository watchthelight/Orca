// <wtl> project: orca | file: crates/app/src/tray.rs | author: watchthelight </wtl>
//! What the tray menu says while this window is in a Pod, and which Pod it is about.
//!
//! The icon and the menu are the front end's. This module holds what does not depend on them:
//! every line about the Pod, which comes from the engine's view and from what the follower
//! measured. "In sync" stands there only while the follower of this side holds the Pod's
//! position, which is what the page's own line of measurements says. An entry that cannot work
//! is greyed out. Where the line above it does not say why, its own words do.
//!
//! The words in [`words`] are the only text the shell itself puts on screen. A word the page
//! has too is spelled as the page spells it, and a test compares the two.
//!
//! A front end hears of a change as [`Event::Tray`](crate::Event::Tray), and asks what a chosen
//! entry means with [`App::tray_toggle`](crate::App::tray_toggle).

use orca_engine::{PodState, Role, Stage};
use orca_protocol::{LockState, PlayState, Presence};

/// Everything the tray icon says.
pub mod words {
    pub const OPEN: &str = "Open Orca";
    pub const QUIT: &str = "Quit";
    pub const NO_POD: &str = "Not in a Pod";
    pub const HOST: &str = "Host";
    pub const GUEST: &str = "Guest";
    pub const CONNECTING: &str = "Connecting\u{2026}";
    pub const WAITING_FOR_HOST: &str = "Waiting for host";
    pub const RECONNECTING: &str = "Reconnecting\u{2026}";
    pub const DISCONNECTED: &str = "Disconnected";
    pub const WAITING_FOR_FRIEND: &str = "Waiting for someone to join";
    pub const IN_SYNC: &str = "In sync";
    pub const SYNCING: &str = "Syncing\u{2026}";
    pub const CONNECTED: &str = "Connected";
    pub const PLAY: &str = "Play";
    pub const PAUSE: &str = "Pause";
    pub const NOTHING_PLAYING: &str = "Nothing is playing";
    pub const PLAYBACK_LOCKED: &str = "The host has locked playback.";
    pub const RESYNC: &str = "Resync";
    pub const END_POD: &str = "End Pod";
    pub const LEAVE_POD: &str = "Leave Pod";
    /// What follows the name of somebody who asks to join.
    pub const WANTS_TO_JOIN: &str = " wants to join";
}

/// What the lines of the Pod menu depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    role: Role,
    stage: Stage,
    /// The Pod is over for this side.
    over: bool,
    /// The name of somebody who asks the host to join.
    asking: Option<String>,
    /// How the others stand: for a host the guest who stands worst (gone, then reconnecting,
    /// then here) of up to seven, for a guest the host. `None` while nobody else is in.
    friend: Option<Presence>,
    /// Whether this side may start and stop playback.
    may_play: bool,
    /// Whether the queue has an item at its mark.
    current: bool,
    /// What the Pod does with that item.
    play: PlayState,
    /// What the follower of this side last said about holding the Pod's position.
    lock: LockState,
}

impl Facts {
    /// Reads them from the engine's view and the follower's state.
    pub fn of(state: &PodState, lock: LockState) -> Self {
        let rank = |presence: &Presence| match presence {
            Presence::Gone => 2,
            Presence::Reconnecting => 1,
            Presence::Here => 0,
        };
        let friend = match state.role {
            // The host's tray speaks of the guest who stands worst, so one dropped guest of
            // seven is not hidden behind six who are here; a guest's tray of the host.
            Role::Host => state.guests.iter().map(|guest| guest.presence).max_by_key(rank),
            Role::Guest => state.host.as_ref().map(|host| host.presence),
        };
        Self {
            role: state.role,
            stage: state.stage,
            over: state.over.is_some(),
            asking: state.asking.as_ref().map(|asking| asking.name.clone()),
            friend,
            may_play: state.role == Role::Host || state.permissions.playback,
            current: state.queue.current.is_some(),
            play: state.playback.timeline.state,
            lock,
        }
    }
}

#[cfg(test)]
impl Facts {
    /// A host in a Pod that plays and is held, for the tests of the front end's side.
    pub(crate) fn playing_for_test() -> Self {
        Self {
            role: Role::Host,
            stage: Stage::Open,
            over: false,
            asking: None,
            friend: Some(Presence::Here),
            may_play: true,
            current: true,
            play: PlayState::Playing,
            lock: LockState::Locked,
        }
    }
}

/// The play or pause entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    /// Starts playback.
    Play,
    /// Stops it.
    Pause,
    /// Greyed out, with the words it shows.
    Off(&'static str),
}

/// The entries of the Pod menu that change with the Pod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lines {
    pub role: &'static str,
    pub status: String,
    pub toggle: Toggle,
    /// Whether resync can be asked for.
    pub resync: bool,
    pub leave: &'static str,
}

/// How the Pod stands, in the fewest words. The first case that fits is the one shown.
fn status(facts: &Facts) -> String {
    let hosting = facts.role == Role::Host;
    match facts.stage {
        Stage::Connecting => return words::CONNECTING.to_owned(),
        Stage::Waiting => return words::WAITING_FOR_HOST.to_owned(),
        Stage::Away => return words::RECONNECTING.to_owned(),
        Stage::Open | Stage::Over => {}
    }
    if hosting && let Some(name) = &facts.asking {
        return format!("{name}{}", words::WANTS_TO_JOIN);
    }
    let fixed = match facts.friend {
        Some(Presence::Reconnecting) => words::RECONNECTING,
        Some(Presence::Gone) => words::DISCONNECTED,
        None if hosting => words::WAITING_FOR_FRIEND,
        Some(Presence::Here) | None => match facts.lock {
            LockState::Locked | LockState::Cooldown => words::IN_SYNC,
            LockState::Acquiring
            | LockState::Correcting
            | LockState::Stabilizing
            | LockState::Holding => words::SYNCING,
            LockState::Idle | LockState::Other => words::CONNECTED,
        },
    };
    fixed.to_owned()
}

/// The lines of the Pod menu, or `None` when this side is in no Pod that still runs.
pub fn lines(facts: &Facts) -> Option<Lines> {
    if facts.over || facts.stage == Stage::Over {
        return None;
    }
    let hosting = facts.role == Role::Host;
    let going = matches!(facts.play, PlayState::Playing | PlayState::Preparing);
    let toggle = if !facts.current {
        Toggle::Off(words::NOTHING_PLAYING)
    } else if facts.stage != Stage::Open {
        // The status line says why: the connection is not there.
        Toggle::Off(if going { words::PAUSE } else { words::PLAY })
    } else if !facts.may_play {
        Toggle::Off(words::PLAYBACK_LOCKED)
    } else if going {
        Toggle::Pause
    } else {
        Toggle::Play
    };
    Some(Lines {
        role: if hosting { words::HOST } else { words::GUEST },
        status: status(facts),
        toggle,
        resync: matches!(facts.stage, Stage::Open | Stage::Away),
        leave: if hosting { words::END_POD } else { words::LEAVE_POD },
    })
}

/// A menu takes the character after an `&` for a keyboard shortcut and does not show the `&`.
/// A name comes from the other person, so every `&` in it is doubled, which shows one.
pub fn as_written(text: &str) -> String {
    text.replace('&', "&&")
}

/// What the Pod menu shows now, and which Pod it is about.
#[derive(Debug, Default)]
pub(crate) struct Now {
    /// How many Pods this run has started.
    pub(crate) count: u64,
    /// The number of the Pod whose lines count, or zero between two Pods. A report about any
    /// other Pod comes from one that is gone and is dropped.
    pub(crate) pod: u64,
    pub(crate) lines: Option<Lines>,
}

#[cfg(test)]
mod tests {
    use super::{Facts, Lines, Toggle, as_written, lines, words};
    use orca_engine::{Role, Stage};
    use orca_protocol::{LockState, PlayState, Presence};

    /// A host and a guest in a Pod that plays and is held.
    fn playing(role: Role) -> Facts {
        Facts {
            role,
            stage: Stage::Open,
            over: false,
            asking: None,
            friend: Some(Presence::Here),
            may_play: true,
            current: true,
            play: PlayState::Playing,
            lock: LockState::Locked,
        }
    }

    fn shown(facts: &Facts) -> Lines {
        lines(facts).expect("a Pod that runs has lines")
    }

    #[test]
    fn a_pod_that_plays_offers_pause_and_says_what_the_follower_measured() {
        let host = shown(&playing(Role::Host));
        assert_eq!(
            host,
            Lines {
                role: words::HOST,
                status: words::IN_SYNC.to_owned(),
                toggle: Toggle::Pause,
                resync: true,
                leave: words::END_POD,
            }
        );
        let guest = shown(&playing(Role::Guest));
        assert_eq!((guest.role, guest.leave), (words::GUEST, words::LEAVE_POD));

        let correcting = Facts { lock: LockState::Correcting, ..playing(Role::Guest) };
        assert_eq!(shown(&correcting).status, words::SYNCING);
        let paused =
            Facts { play: PlayState::Paused, lock: LockState::Idle, ..playing(Role::Guest) };
        assert_eq!(shown(&paused).status, words::CONNECTED);
        assert_eq!(shown(&paused).toggle, Toggle::Play);
    }

    #[test]
    fn the_host_reads_who_is_at_the_door_and_who_is_missing() {
        let alone = Facts { friend: None, ..playing(Role::Host) };
        assert_eq!(shown(&alone).status, words::WAITING_FOR_FRIEND);
        assert_eq!(shown(&alone).toggle, Toggle::Pause);

        let asked = Facts { asking: Some("R&B fan".to_owned()), ..alone };
        assert_eq!(shown(&asked).status, "R&B fan wants to join");
        assert_eq!(as_written(&shown(&asked).status), "R&&B fan wants to join");

        let dropped = Facts { friend: Some(Presence::Reconnecting), ..playing(Role::Host) };
        assert_eq!(shown(&dropped).status, words::RECONNECTING);
    }

    #[test]
    fn a_guest_on_the_way_in_or_cut_off_can_leave_and_not_play() {
        let connecting = Facts {
            stage: Stage::Connecting,
            friend: None,
            current: false,
            play: PlayState::Idle,
            lock: LockState::Idle,
            ..playing(Role::Guest)
        };
        let lines = shown(&connecting);
        assert_eq!(lines.status, words::CONNECTING);
        assert_eq!(lines.toggle, Toggle::Off(words::NOTHING_PLAYING));
        assert!(!lines.resync);
        assert_eq!(lines.leave, words::LEAVE_POD);

        let waiting = Facts { stage: Stage::Waiting, ..connecting };
        assert_eq!(shown(&waiting).status, words::WAITING_FOR_HOST);

        let away = Facts { stage: Stage::Away, ..playing(Role::Guest) };
        assert_eq!(shown(&away).status, words::RECONNECTING);
        assert_eq!(shown(&away).toggle, Toggle::Off(words::PAUSE));
        assert!(shown(&away).resync);
    }

    #[test]
    fn a_guest_the_host_has_locked_out_reads_why() {
        let locked = Facts { may_play: false, ..playing(Role::Guest) };
        assert_eq!(shown(&locked).toggle, Toggle::Off(words::PLAYBACK_LOCKED));
        let empty = Facts { current: false, play: PlayState::Idle, ..locked };
        assert_eq!(shown(&empty).toggle, Toggle::Off(words::NOTHING_PLAYING));
    }

    #[test]
    fn a_pod_that_is_over_has_no_lines() {
        assert_eq!(lines(&Facts { over: true, ..playing(Role::Host) }), None);
        assert_eq!(lines(&Facts { stage: Stage::Over, ..playing(Role::Guest) }), None);
    }

    /// The page's catalog writes a character outside ASCII as an escape of four hex digits.
    fn as_the_page_writes(word: &str) -> String {
        word.chars()
            .map(
                |c| if c.is_ascii() { c.to_string() } else { format!("{}u{:04x}", '\\', c as u32) },
            )
            .collect()
    }

    #[test]
    fn words_the_page_has_too_are_spelled_as_the_page_spells_them() {
        let pod = include_str!("../../../apps/desktop/src/strings/pod.ts");
        for word in [
            words::HOST,
            words::CONNECTING,
            words::WAITING_FOR_HOST,
            words::RECONNECTING,
            words::DISCONNECTED,
            words::WAITING_FOR_FRIEND,
            words::IN_SYNC,
            words::SYNCING,
            words::PLAY,
            words::PAUSE,
            words::NOTHING_PLAYING,
            words::PLAYBACK_LOCKED,
            words::RESYNC,
            words::END_POD,
            words::LEAVE_POD,
        ] {
            let quoted = format!("\"{}\"", as_the_page_writes(word));
            assert!(pod.contains(&quoted), "{quoted} is not in strings/pod.ts");
        }
        let asking = format!("${{name}}{}`", words::WANTS_TO_JOIN);
        assert!(pod.contains(&asking), "{asking} is not in strings/pod.ts");
        let players = include_str!("../../../apps/desktop/src/strings/players.ts");
        assert!(players.contains(&format!("\"{}\"", words::CONNECTED)));
    }
}
