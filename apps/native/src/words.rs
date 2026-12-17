// <wtl> project: orca | file: apps/native/src/words.rs | author: watchthelight </wtl>
//! The words this program says that the interface crate does not hold yet: what failed and the
//! three questions of a Pod. They are the page's own (strings/pod.ts, strings/friends.ts,
//! strings/players.ts), kept word for word.

use orca_app::pod::StartFailure;
use serde_json::Value;

/// A Pod could not be made or joined (`startFailure`). `player` is the player's name.
pub fn start_failure(failure: &StartFailure, player: &str) -> String {
    match failure {
        StartFailure::Busy => "This window is already in a Pod.".into(),
        StartFailure::Invitation => "Invalid code".into(),
        StartFailure::LinkGone => {
            "This link was used already or is more than a day old. Ask the host for a new one."
                .into()
        }
        StartFailure::Name => "The name must have 1 to 40 characters.".into(),
        StartFailure::Player { detail } => {
            format!("Orca can't see {player}. Open {player} and try again ({detail}).")
        }
        StartFailure::Network { detail } => format!("Couldn't open a connection ({detail})."),
    }
}

/// When the window could not become the compact player (`noCompact`).
pub fn no_compact(why: &str) -> String {
    format!("Couldn't open the compact player ({why}).")
}

/// When it could not become the full window again (`noFullWindow`).
pub fn no_full_window(why: &str) -> String {
    format!("Couldn't restore the full window ({why}).")
}

/// When the layer of the compact player could not be changed (`noOnTop`).
pub fn no_on_top(why: &str) -> String {
    format!("Couldn't change Always on top ({why}).")
}

/// What the Pod refused, in words (`refusal`). Takes the refusal as the engine serializes it.
pub fn refusal(refusal: &Value) -> String {
    let what = || refusal.get("what").and_then(Value::as_str).unwrap_or("").to_owned();
    match refusal.get("kind").and_then(Value::as_str).unwrap_or("") {
        "rejected" => match refusal.get("reason").and_then(Value::as_str).unwrap_or("") {
            "not_allowed" => "The host didn't allow that.",
            "gone" => "That track is no longer in the queue.",
            "anchor_gone" => "The queue changed before the move arrived.",
            "full" => "The queue is full.",
            "stale" => "The queue changed before this arrived.",
            "too_fast" => "Too many changes at once. Try again in a moment.",
            _ => "The host didn't accept the change.",
        }
        .into(),
        "host_only" => "Only the host can do this.".into(),
        "guest_only" => "Only the guest can do this.".into(),
        "over" => "The Pod has ended.".into(),
        "invalid" => format!("The request wasn't valid ({}).", what()),
        "no_item" => "That track is no longer in the queue.".into(),
        "wrong_service" => "That link is from another music service.".into(),
        "no_alternative" => "No other recording was found.".into(),
        "nobody_asking" => "Nobody is waiting to join.".into(),
        "invitation" => format!("Couldn't make an invitation ({}).", what()),
        "nothing_current" => "Nothing is playing.".into(),
        "no_such_track" => "The service has no track for that link.".into(),
        "busy" => "The last request is still running.".into(),
        "player" => format!("The player didn't respond ({}).", what()),
        "no_offer" => "The offer is over.".into(),
        "hosting" => format!("Couldn't start hosting ({}).", what()),
        _ => "The host didn't accept the change.".into(),
    }
}

/// Why a friends call failed (`failed` in strings/friends.ts).
pub fn friends_failed(reason: &str) -> String {
    match reason {
        "off" => "Friends are off. Turn them on in Settings.".into(),
        "network" => {
            "Couldn't reach the report service. Check your connection and try again.".into()
        }
        "not_found" => "Nobody has that code, or it's more than a day old.".into(),
        "own_code" => "That's your own code.".into(),
        "full" => "That Pod is full.".into(),
        "busy" => "Too many requests. Try again in a minute.".into(),
        "store" => "Couldn't save your Orca id on this computer.".into(),
        other => format!("That didn't work ({other})."),
    }
}

pub fn players_unreadable(reason: &str) -> String {
    format!("Couldn't check the players ({reason}).")
}

pub fn not_opened(name: &str, reason: &str) -> String {
    format!("Couldn't open {name} ({reason}).")
}

pub fn not_restarted(name: &str, reason: &str) -> String {
    format!("Couldn't restart {name} ({reason}).")
}

/// The other people as one phrase (`together`).
pub fn together(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A question the window asks and waits for an answer to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub line: String,
    pub confirm: String,
    pub cancel: &'static str,
}

pub const CANCEL: &str = "Cancel";

fn role_word(host: bool, host_word: &str, guest_word: &str) -> String {
    if host { host_word } else { guest_word }.to_owned()
}

/// Quit was chosen on the tray icon while in a Pod.
pub fn quit_question(host: bool, other: Option<&str>) -> Words {
    Words {
        title: role_word(host, "End Pod and quit?", "Leave Pod and quit?"),
        line: if host {
            match other {
                None => "Quitting ends the Pod.".into(),
                Some(name) => format!("Quitting ends the Pod for {name} too."),
            }
        } else {
            "Quitting leaves the Pod.".into()
        },
        confirm: role_word(host, "End Pod and quit", "Leave Pod and quit"),
        cancel: CANCEL,
    }
}

/// An invitation link was opened outside Orca while this side is in a Pod.
pub fn link_question(host: bool, other: Option<&str>) -> Words {
    Words {
        title: role_word(host, "End Pod?", "Leave Pod?"),
        line: if host {
            match other {
                None => {
                    "An invitation link was opened. To join that Pod, end this one first.".into()
                }
                Some(name) => format!(
                    "An invitation link was opened. To join that Pod, end this one first. That ends it for {name} too."
                ),
            }
        } else {
            "An invitation link was opened. To join that Pod, leave this one first.".into()
        },
        confirm: role_word(host, "End Pod", "Leave Pod"),
        cancel: CANCEL,
    }
}

/// Leave Pod or End Pod was chosen on the tray icon with somebody else in the Pod.
pub fn leave_question(host: bool, other: Option<&str>) -> Words {
    Words {
        title: role_word(host, "End Pod?", "Leave Pod?"),
        line: match other {
            None => "This ends the Pod.".into(),
            Some(name) => format!("This ends the Pod for {name} too."),
        },
        confirm: role_word(host, "End Pod", "Leave Pod"),
        cancel: CANCEL,
    }
}

/// The window was closed in a Pod for the first time: said once.
pub fn close_question() -> Words {
    Words {
        title: "Close the window?".into(),
        line: "The Pod goes on. Orca stays in the tray, and its icon opens the window again."
            .into(),
        confirm: "Close window".into(),
        cancel: CANCEL,
    }
}

/// Updating while in a Pod (strings/settings.ts, `updateEndsPod` and `updateLeavesPod`).
pub fn update_question(host: bool) -> Words {
    Words {
        title: "Update now?".into(),
        line: if host {
            "Updating ends the Pod for everyone.".into()
        } else {
            "Updating takes you out of the Pod. It goes on without you.".into()
        },
        confirm: if host { "End Pod and update".into() } else { "Leave Pod and update".into() },
        cancel: "Not now",
    }
}

/// Why a sign-in did not happen, in the page's words (`signInBusy`, `noSignInWhy`,
/// `signInFailed`). A sign-in the listener gave up on says nothing.
pub fn sign_in_failed(
    service: &str,
    failure: &orca_app::accounts::SignInFailure,
) -> Option<String> {
    use orca_app::accounts::SignInFailure;
    match failure {
        SignInFailure::Busy => {
            Some("Another sign-in is waiting for the browser. Finish it or cancel it first.".into())
        }
        SignInFailure::Unavailable => Some(format!(
            "This build has no sign-in for {service}. It was built without the service's client id."
        )),
        SignInFailure::Failed { detail } => {
            Some(format!("Sign-in to {service} failed ({detail}). Try again."))
        }
        SignInFailure::Cancelled => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_refusal_reads_as_the_page_reads_it() {
        assert_eq!(refusal(&json!({"kind": "host_only"})), "Only the host can do this.");
        assert_eq!(
            refusal(&json!({"kind": "rejected", "reason": "too_fast"})),
            "Too many changes at once. Try again in a moment."
        );
        assert_eq!(
            refusal(&json!({"kind": "invalid", "what": "name"})),
            "The request wasn't valid (name)."
        );
        assert_eq!(
            refusal(&json!({"kind": "from_the_future"})),
            "The host didn't accept the change."
        );
    }

    #[test]
    fn start_failures_name_the_player() {
        let failure = StartFailure::Player { detail: "no media session".into() };
        assert_eq!(
            start_failure(&failure, "Spotify"),
            "Orca can't see Spotify. Open Spotify and try again (no media session)."
        );
        assert_eq!(start_failure(&StartFailure::Invitation, "x"), "Invalid code");
    }

    #[test]
    fn names_join_as_a_phrase() {
        assert_eq!(together(&[]), "");
        assert_eq!(together(&["Kai".into()]), "Kai");
        assert_eq!(together(&["Kai".into(), "Noor".into()]), "Kai and Noor");
        assert_eq!(together(&["A".into(), "B".into(), "C".into()]), "A, B and C");
    }

    #[test]
    fn the_questions_depend_on_the_role_and_on_who_else_is_there() {
        assert_eq!(quit_question(true, None).line, "Quitting ends the Pod.");
        assert_eq!(quit_question(true, Some("Kai")).line, "Quitting ends the Pod for Kai too.");
        assert_eq!(quit_question(false, Some("Kai")).confirm, "Leave Pod and quit");
        assert_eq!(leave_question(true, Some("Kai")).title, "End Pod?");
        assert!(link_question(true, Some("Kai")).line.ends_with("That ends it for Kai too."));
    }
}
