// <wtl> project: orca | file: crates/interface/src/strings.rs | author: watchthelight </wtl>
//! The words of the screens, as apps/desktop/src/strings has them.

/// The product's name (strings/brand.ts).
pub const BRAND: &str = "Orca";

/// The home screen (strings/home.ts).
pub mod home {
    pub const CREATE: &str = "Create a Pod";
    pub const JOIN: &str = "Join a Pod";
    pub const SETTINGS: &str = "Settings";

    /// Said once on the first start after the installer replaced an older Orca. The version
    /// is the older one's; an install that did not say its version is "An older Orca".
    pub fn replaced(version: &str) -> String {
        let version = version.trim();
        if version.is_empty() {
            "An older Orca was replaced. Your settings are kept.".into()
        } else {
            format!("Orca {version} was replaced. Your settings are kept.")
        }
    }
}

/// The way to the friends' page (strings/friends.ts, `open`).
pub const FRIENDS: &str = "Friends";

/// The music players (strings/players.ts).
pub mod players {
    pub const LABEL: &str = "Music player";
    pub const SPOTIFY: &str = "Spotify";
    pub const TIDAL: &str = "TIDAL";
    pub const YOUTUBE_MUSIC: &str = "YouTube Music";
    pub const QOBUZ: &str = "Qobuz";
    pub const APPLE_MUSIC: &str = "Apple Music";
    pub const CONNECTED: &str = "Connected";
    pub const RUNNING: &str = "Not visible to Orca";
    pub const NOT_RUNNING: &str = "Not running";
    pub const OPEN_SHORT: &str = "Open";
    pub const RESTART_SHORT: &str = "Restart";

    /// The tooltip of "Not visible to Orca" (`noSession`, strings/players.ts).
    pub fn no_session(name: &str) -> String {
        format!(
            "{name} is running, but Windows doesn't show it as a music player yet. Play something in {name} once, then try again."
        )
    }

    /// The tooltip of Restart, under the restart button (`restartWhy`).
    pub fn restart_why(name: &str) -> String {
        format!(
            "{name} wasn't started by Orca, so tracks load through a link. Restart {name} to load them directly. This stops what it's playing."
        )
    }
}

/// The window's own controls (strings/chrome.ts) and the sun dial's button (strings/sky.ts).
pub mod chrome {
    pub const MINIMIZE: &str = "Minimize";
    pub const MAXIMIZE: &str = "Maximize";
    pub const RESTORE: &str = "Restore";
    pub const CLOSE: &str = "Close";
    pub const DIAL: &str = "Sky";
}

/// The words of the small screens before a Pod (strings/pod.ts and strings/friends.ts).
pub mod pod {
    pub const BACK: &str = "Back";
    pub const NAME_TITLE: &str = "Your name";
    pub const NAME_HINT: &str = "The people in your Pod see this name.";
    pub const NAME_CONTINUE: &str = "Continue";
    pub const NAME_TOO_LONG: &str = "The name can be up to 40 characters.";
    pub const JOIN_TITLE: &str = "Join a Pod";
    pub const JOIN_FIELD: &str = "Pod code or link";
    pub const JOIN: &str = "Join";
    pub const CONNECTING: &str = "Connecting\u{2026}";
    pub const CANCEL: &str = "Cancel";
    pub const HOSTED_TITLE: &str = "Hosted Pods";
    pub const REFRESH: &str = "Refresh";
    pub const HOSTED_OFF: &str = "Turn on friends in Settings to see listed Pods.";
    pub const HOSTED_NONE: &str = "No Pods are listed right now.";
    pub const HOSTED_LINE: &str = "The host is asked before you come in.";
}

/// The words of the invitation screen (strings/pod.ts).
pub mod invite {
    pub const POD_CODE: &str = "Pod code";
    pub const COPY_LINK: &str = "Copy link";
    pub const COPY_CODE: &str = "Copy code";
    pub const NEW_LINK: &str = "New link";
    pub const NEW_CODE: &str = "New code";
    pub const EMPTY_SEAT: &str = "Your friend";
    pub const WAITING: &str = "Waiting for someone to join";
    pub const FULL: &str = "Pod is full";
    pub const SAME_NUMBER: &str = "Your friend sees the same number.";
    pub const ADMIT: &str = "Let in";
    pub const DECLINE: &str = "Decline";
    pub const ASK_FIRST: &str = "Ask before letting anyone in";
    pub const ASK_FIRST_TIP: &str = "On: you decide before a friend with the link comes in. Joining with the code always asks you.";
    pub const END_POD: &str = "End Pod";
    pub const QUEUE: &str = "Queue";
}

/// The words of the guest's screens before and after a Pod (strings/pod.ts).
pub mod standby {
    pub const CONNECTING: &str = "Connecting\u{2026}";
    pub const WAITING: &str = "Waiting for host";
    pub const SAME_NUMBER: &str = "The host sees the same number.";
    pub const CANCEL: &str = "Cancel";
    pub const HOME: &str = "Home";
    pub const LEFT: &str = "You left the Pod.";
    pub const ENDED_BY_YOU: &str = "You ended the Pod.";
}
