// <wtl> project: orca | file: crates/interface/src/screens/pod/lines.rs | author: watchthelight </wtl>
//! The words of the people row's menu and offers, of the stage's trouble line and of the card at
//! the end of a Pod, as strings/pod.ts has them.

pub const GUEST_MENU: &str = "Guest options";
/// The tooltip of the simulated player's name (`words.simulated`).
pub const SIMULATED_TIP: &str = "Simulated player. No sound is played.";
pub const ALL_GUESTS: &str = "All guests";
pub const MAY_QUEUE: &str = "Guests can change the queue";
pub const MAY_PLAY: &str = "Guests can control playback";
pub const TRANSFER_TAKE_BACK: &str = "Take back the offer";
pub const TRANSFER_NEEDS_UPDATE: &str = "Everyone in the Pod needs Orca 2.5.5 or later.";
pub const TRANSFER_UNSUPPORTED: &str = "This build can't hand a Pod over.";
pub const OFFER_ACCEPT: &str = "Accept";
pub const OFFER_DECLINE: &str = "Decline";
pub const OFFER_ACCEPT_HINT: &str =
    "Your Orca hosts the Pod from then on. Nothing starts before you accept.";
pub const OFFER_STARTING: &str = "Starting to host\u{2026}";
pub const OFFER_CANT_HOST: &str = "This build can't host a Pod.";
pub const OFFER_TAKE_BACK: &str = "Take back";
pub const CANCEL: &str = "Cancel";
pub const ADD_FRIEND: &str = "Add friend";
pub const END_QUESTION_ALL: &str = "End the Pod for everyone?";
/// The longest name the end question names in the row (People.svelte, ASK_NAME_CHARS).
pub const ASK_NAME_CHARS: usize = 16;

/// The icon beside a name that asks to be friends, for a screen reader (`friendWords.addFriend`).
pub fn add_friend_of(name: &str) -> String {
    format!("{ADD_FRIEND}: {name}")
}

/// What is said once the service has answered (strings/friends.ts, `friendsWith`, `friendAsked`).
pub fn friends_with(name: &str) -> String {
    format!("You and {name} are friends")
}

pub fn friend_asked(name: &str) -> String {
    format!("Friend request sent to {name}")
}

/// The name of the button that opens one guest's menu, for a screen reader.
pub fn guest_menu_of(name: &str) -> String {
    format!("{name}, guest options")
}

pub fn remove_named(name: &str) -> String {
    format!("Remove {name} from Pod")
}

pub fn remove_guest_sure(name: &str) -> String {
    format!("Yes, remove {name}")
}

pub fn transfer_host_to(name: &str) -> String {
    format!("Transfer host to {name}")
}

pub fn offer_to_you(host: &str) -> String {
    format!("{host} offered to transfer host to you")
}

pub fn offer_waiting(name: &str) -> String {
    format!("Asked {name} to host")
}

pub fn offer_to_other(host: &str, name: &str) -> String {
    format!("{host} offered to transfer host to {name}.")
}

pub fn end_question(name: &str) -> String {
    format!("End the Pod for {name} too?")
}

/// Beside End Pod while somebody's advertisement holds the Pod (strings/pod.ts, adWait).
pub fn ad_wait(names: &[String], yours: bool) -> String {
    if yours && names.is_empty() {
        "Waiting for your ad to finish.".into()
    } else if !yours && names.len() == 1 {
        format!("Waiting for an ad to finish for {}.", names[0])
    } else {
        "Waiting for ads to finish.".into()
    }
}

/// Beside that line, for the host: the track starts for those who have it.
pub const START_WITHOUT: &str = "Start anyway";
pub const START_WITHOUT_TIP: &str =
    "Starts for everyone who is ready. The others join after their ad.";

/// How an offer of the Pod came out, said once (strings/pod.ts, offerPast). `yours` is whether
/// the Pod was offered to this side, `hosting` whether this side hosts.
pub fn offer_past(outcome: &str, name: &str, yours: bool, hosting: bool) -> Option<String> {
    let still = if hosting { " You're still the host." } else { "" };
    match outcome {
        "moved" => Some(if yours {
            "You're the host now.".into()
        } else {
            format!("{name} is the host now.")
        }),
        "declined" => (!yours).then(|| format!("{name} declined.{still}")),
        "no_answer" => Some(if yours {
            "The offer ran out.".into()
        } else {
            format!("{name} didn't answer.{still}")
        }),
        "left" => (!yours).then(|| format!("{name} left.{still}")),
        "failed" => Some(if yours {
            "Couldn't start hosting.".into()
        } else {
            format!("{name} couldn't start hosting.{still}")
        }),
        "withdrawn" => yours.then(|| "The offer was taken back.".into()),
        _ => None,
    }
}

pub const FOLLOW: &str = "Follow the Pod";
pub const RESYNC: &str = "Resync";

pub fn player_absent(service: &str) -> String {
    format!("{service} isn't running.")
}

pub fn open_player(service: &str) -> String {
    format!("Open {service}")
}

pub fn preview(service: &str) -> String {
    format!(
        "Only a preview of this track plays in {service}. Sign in to {service} for the whole track."
    )
}

/// Why a track did not load (strings/pod.ts, loadFailures).
pub fn load_failure(failure: &str) -> &'static str {
    match failure {
        "unavailable" => "Track unavailable",
        "player" => "The player didn't load the track.",
        "timeout" => {
            "The player didn't answer in time. If Resync doesn't help, restart the player."
        }
        "mismatch" => "The player loaded a different track.",
        "independent" => "Playing independently",
        _ => "The player doesn't have this track.",
    }
}

pub const RECAP_TITLE: &str = "This Pod";
pub const RECAP_TOP: &str = "Top tracks";
pub const RECAP_MOST: &str = "Most reactions";
pub const RECAP_ADDED: &str = "Who added what";
pub const RECAP_SOMEONE: &str = "Someone";

pub fn recap_played(count: usize) -> String {
    if count == 1 { "1 song played".into() } else { format!("{count} songs played") }
}

pub fn recap_count(count: usize) -> String {
    if count == 1 { "1 song".into() } else { format!("{count} songs") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_is_told_as_the_page_tells_it() {
        assert_eq!(
            offer_past("moved", "Ana", true, false).as_deref(),
            Some("You're the host now.")
        );
        assert_eq!(
            offer_past("moved", "Ana", false, true).as_deref(),
            Some("Ana is the host now.")
        );
        assert_eq!(offer_past("declined", "Ana", true, false), None);
        assert_eq!(
            offer_past("declined", "Ana", false, true).as_deref(),
            Some("Ana declined. You're still the host.")
        );
        assert_eq!(
            offer_past("no_answer", "Ana", true, false).as_deref(),
            Some("The offer ran out.")
        );
        assert_eq!(offer_past("left", "Ana", false, false).as_deref(), Some("Ana left."));
        assert_eq!(offer_past("withdrawn", "Ana", false, true), None);
        assert_eq!(
            offer_past("withdrawn", "Ana", true, false).as_deref(),
            Some("The offer was taken back.")
        );
    }

    #[test]
    fn ads_are_waited_for_by_name_when_there_is_one() {
        assert_eq!(ad_wait(&[], true), "Waiting for your ad to finish.");
        assert_eq!(ad_wait(&["Ana".into()], false), "Waiting for an ad to finish for Ana.");
        assert_eq!(ad_wait(&["Ana".into(), "Bo".into()], false), "Waiting for ads to finish.");
        assert_eq!(ad_wait(&["Ana".into()], true), "Waiting for ads to finish.");
    }
}
