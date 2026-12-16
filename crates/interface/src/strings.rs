// <wtl> project: orca | file: crates/interface/src/strings.rs | author: watchthelight </wtl>
//! The words of the screens, as apps/desktop/src/strings has them.

/// The product's name (strings/brand.ts).
pub const BRAND: &str = "Orca";

/// The home screen (strings/home.ts).
pub mod home {
    pub const CREATE: &str = "Create a Pod";
    pub const JOIN: &str = "Join a Pod";
    pub const SETTINGS: &str = "Settings";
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
}

/// The window's own controls (strings/chrome.ts) and the sun dial's button (strings/sky.ts).
pub mod chrome {
    pub const MINIMIZE: &str = "Minimize";
    pub const MAXIMIZE: &str = "Maximize";
    pub const RESTORE: &str = "Restore";
    pub const CLOSE: &str = "Close";
    pub const DIAL: &str = "Sky";
}
