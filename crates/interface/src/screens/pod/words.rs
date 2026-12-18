// <wtl> project: orca | file: crates/interface/src/screens/pod/words.rs | author: watchthelight </wtl>
//! The words of the Pod screen, as strings/pod.ts has them: only those the screen can show,
//! and the small arithmetic of lib/pod.ts that turns numbers into words.

use crate::pod::PodView;

pub const QUEUE: &str = "Queue";
pub const INVITE: &str = "Invite";
pub const INVITE_SOMEONE: &str = "Invite someone";
pub const END_POD: &str = "End Pod";
pub const LEAVE_POD: &str = "Leave Pod";
pub const RECONNECTING: &str = "Reconnecting\u{2026}";
pub const DISCONNECTED: &str = "Disconnected";
pub const IN_AD: &str = "Playing an ad";
pub const NOTHING_PLAYING: &str = "Nothing is playing";
pub const ADD_TRACKS: &str = "Add tracks";
pub const QUEUE_EMPTY: &str = "Queue is empty";
pub const CLEAR_QUEUE: &str = "Clear queue";
pub const SHUFFLE: &str = "Shuffle";
pub const BALANCE: &str = "Balance";
/// The tooltip of the button while it can be pressed.
pub const BALANCE_HINT: &str = "Balance: give everyone equal turns";
/// Why the button is off.
pub const BALANCE_NOTHING: &str = "Nothing to balance yet.";
pub const BALANCE_ONE_PERSON: &str = "Only one person has added tracks.";
pub const BALANCE_DONE: &str = "Everyone already has equal turns.";
pub const BALANCE_OLD_HOST: &str = "The host's Orca is too old to balance the queue.";
pub const CONNECTING: &str = "Connecting\u{2026}";
pub const QUEUE_LOCKED: &str = "The host has locked the queue.";
pub const PLAYBACK_LOCKED: &str = "The host has locked playback.";
pub const BOTH_LOCKED: &str = "The host has locked the queue and playback.";
/// The tooltip of the measurements, and of them when they are old (`strip.open`, `strip.stale`).
pub const STRIP_OPEN: &str = "Open the sync panel";
pub const STRIP_STALE: &str = "Last measured too long ago to trust.";
pub const NO_VOLUME: &str = "Can't read the player's volume.";
pub const POSITION: &str = "Position";
pub const VOLUME: &str = "Volume";
pub const PLAY: &str = "Play";
pub const PAUSE: &str = "Pause";
pub const NEXT: &str = "Next";
pub const PREVIOUS: &str = "Previous";
pub const MUTE: &str = "Mute";
pub const CHAT_OPEN: &str = "Pod chat";
/// The lyrics button: its name and its tooltip.
pub const LYRICS_OPEN: &str = "Lyrics";
pub const WEB_CONTROL: &str = "Control from a phone";
pub const COMPACT_PLAYER: &str = "Compact player";
pub const HIDE_QUEUE: &str = "Hide queue";
pub const SHOW_QUEUE: &str = "Show queue";
pub const ADD_TRACKS_LABEL: &str = "Add tracks";
pub const WAITING_FOR_HOST: &str = "Waiting for host";
pub const CLEAR_QUESTION: &str = "Clear queue?";

/// A dedication from whoever added a track, as the row says it (`words.note.inQueue`).
pub fn note_in_queue(note: &str) -> String {
    format!("Note: {note}")
}

/// A row's adder, for the tooltip of the small picture (`words.addedBy`).
pub fn added_by(name: &str) -> String {
    format!("Added by {name}")
}

pub const MUTE_HINT: &str = "Mute on this computer only. The Pod keeps playing for everyone.";
pub const UNMUTE_HINT: &str = "Unmute. You hear the Pod where it is now.";
pub const MOVE_TO_TOP: &str = "Move to top";
pub const REMOVE: &str = "Remove";
pub const USE_IT: &str = "Use it";
pub const PASTE_LINK: &str = "Paste link";
pub const USE_LINK: &str = "Use link";
pub const CANCEL: &str = "Cancel";

/// What the button that moves a row to the top is called to a screen reader
/// (`words.moveToTopOf`).
pub fn move_to_top_of(title: &str) -> String {
    format!("Move {title} to top")
}

/// What the button that removes a row is called to a screen reader (`words.removeOf`).
/// What a row's keys do, said after its name (`rowKeys`, `aria-describedby="queue-keys"`).
pub const ROW_KEYS: &str =
    "Enter plays the track now. Alt with the arrow keys moves it. Delete removes it.";
/// Said when Escape lets go of a carried row (`moveCancelled`).
pub const MOVE_CANCELLED: &str = "Move cancelled";
/// Said of the order after a change nobody can name (`reordered`).
pub const REORDERED: &str = "The queue order changed";
/// This side cleared the queue and the host's queue is empty (`cleared`).
pub const CLEARED: &str = "Queue cleared";
/// The queue was balanced: said to this side that asked, and to the others who see it.
pub const BALANCED: &str = "Queue balanced";
pub const BALANCED_BY_OTHER: &str = "The queue was balanced";

/// The queue was balanced by this person, said to the others.
pub fn balanced_by(name: &str) -> String {
    format!("{name} balanced the queue")
}

pub fn moved(title: &str, place: usize) -> String {
    format!("{title} moved to position {place}")
}

/// Two neighbours changed places. Which was carried is not known, so neither is named.
pub fn swapped(first: &str, second: &str) -> String {
    format!("{first} and {second} changed places")
}

pub fn added_by_other(name: &str, title: &str) -> String {
    format!("{name} added {title}")
}

pub fn added_many_by_other(name: &str, count: usize) -> String {
    format!("{name} added {count} tracks")
}

pub fn removed_from_queue(title: &str) -> String {
    format!("{title} was removed")
}

pub fn removed_many(count: usize) -> String {
    format!("{count} tracks were removed")
}

pub fn remove_of(title: &str) -> String {
    format!("Remove {title}")
}

/// The field a link is pasted in (`words.linkField`).
pub fn link_field(service: &str) -> String {
    format!("{service} track link")
}

pub const REACTIONS_OFF: &str = "Reactions need Orca 2.1 on the host's computer.";

/// The name of a player as the Pod says it (strings/pod.ts, services).
pub fn service(provider: &str) -> &'static str {
    crate::screens::invite::service(provider)
}

/// The heart on the track that plays (strings/like.ts).
pub mod like {
    pub fn like(title: &str) -> String {
        format!("Like {title}")
    }
    pub fn unlike(title: &str) -> String {
        format!("Remove {title} from your liked songs")
    }
    pub fn not_signed_in(service: &str) -> String {
        format!("Sign in to {service} in Settings to like tracks.")
    }
    pub fn player_closed(service: &str) -> String {
        format!("Open {service} from Orca to like tracks.")
    }
    pub fn sign_in_again(service: &str) -> String {
        format!("Sign in to {service} again in Settings to like tracks.")
    }
    pub fn refused(service: &str) -> String {
        format!("{service} refused the change.")
    }
    pub fn missing(service: &str) -> String {
        format!("{service} doesn't know this track.")
    }
    pub fn failed(detail: &str) -> String {
        format!("The change didn't go through ({detail}).")
    }
    pub const LIKED: &str = "Liked";
    pub const UNLIKED: &str = "Removed from liked songs";
}

/// The line under a name: the service, and the word Host for the host.
pub fn role_line(service: &str, host: bool) -> String {
    if host { format!("{service} \u{b7} Host") } else { service.to_string() }
}

/// `Up next: 4 tracks, 16 min`.
pub fn summary(tracks: usize, minutes: u64) -> String {
    format!("Up next: {tracks} {}, {minutes} min", if tracks == 1 { "track" } else { "tracks" })
}

pub fn unavailable_on(service: &str) -> String {
    format!("Track unavailable on {service}")
}

pub fn unavailable_for(names: &str) -> String {
    format!("Track unavailable for {names}")
}

/// Names as a sentence says them.
pub fn together(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The reaction's name for a pointer and a screen reader (strings/pod.ts, reactions.names).
pub fn reaction_name(reaction: &str) -> &'static str {
    match reaction {
        "love" => "Love",
        "fire" => "Fire",
        "laugh" => "Funny",
        _ => "Wow",
    }
}

/// Whole minutes, rounded, at least one for anything that plays at all (lib/pod.ts).
pub fn minutes(ms: u64) -> u64 {
    if ms == 0 { 0 } else { ((ms as f64 / 60000.0).round() as u64).max(1) }
}

/// 102000 as "1:42", and an hour or more as "1:02:03" (lib/pod.ts, clock).
pub fn clock(ms: u64) -> String {
    let whole = ms / 1000;
    let (seconds, minutes, hours) = (whole % 60, (whole / 60) % 60, whole / 3600);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The chat's count: up to nine, then "9+" (lib/chat.ts, unreadLabel).
pub fn unread_label(count: usize) -> String {
    match count {
        0 => String::new(),
        1..=9 => count.to_string(),
        _ => "9+".into(),
    }
}

/// What the volume slider's value is in words (`volumeValue`).
pub fn volume_value(percent: f64) -> String {
    format!("{} percent", percent.round())
}

/// Where the Pod is in its current item `elapsed_ms` after the view arrived (lib/pod.ts,
/// positionAfter).
pub fn position_after(view: &PodView, elapsed_ms: u64) -> u64 {
    let length = view.playback.duration_ms;
    if view.queue.current.is_none() {
        return 0;
    }
    let running = view.playback.timeline.state == "playing";
    let at = view.position_ms + if running { elapsed_ms } else { 0 };
    if length > 0 { at.min(length) } else { at }
}
