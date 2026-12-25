// <wtl> project: orca | file: crates/interface/src/pod.rs | author: watchthelight </wtl>
//! The Pod as the interface reads it: the same JSON the WebView interface reads (lib/pod.ts),
//! which the engine writes. The engine's own types are left as they are; this side reads what
//! they send. Words that name a state stay words, as on the page, and anything missing takes
//! its default, so an older or newer engine still reads.

use std::collections::HashMap;

use orca_ui::sk;
use serde::Deserialize;

/// A seat: 0 is the host's, 1 to 7 the guests'.
pub type Seat = u8;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Avatar {
    pub hue: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Participant {
    pub id: Seat,
    pub name: String,
    pub avatar: Avatar,
    pub provider: String,
    pub caps: Vec<String>,
    /// "here", "reconnecting" or "gone".
    pub presence: String,
    pub orca_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProviderRef {
    pub provider: String,
    pub id: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Track {
    pub isrc: Option<String>,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub version: Option<String>,
    pub duration_ms: u64,
    pub explicit: Option<bool>,
    pub year: Option<u32>,
    pub refs: Vec<ProviderRef>,
    pub artwork: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Availability {
    /// "pending", "matched", "alternative", "unavailable" or "other".
    pub state: String,
    pub confidence: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct OtherRecording {
    pub title: String,
    pub artists: Vec<String>,
    pub version: Option<String>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mine {
    /// "looking", "ready", "offered" or "unavailable".
    pub lookup: String,
    pub by_hand: bool,
    pub other: Option<OtherRecording>,
    pub artwork: Option<String>,
    pub id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reacted {
    pub who: Seat,
    pub reaction: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub added_by: Seat,
    pub track: Track,
    pub availability: Vec<Availability>,
    pub mine: Mine,
    pub note: Option<String>,
    pub reactions: Vec<Reacted>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChatLine {
    pub n: u64,
    pub who: Seat,
    pub text: String,
    pub at: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Queue {
    pub rev: u64,
    /// "off", "track" or "queue".
    pub repeat: String,
    pub history: Vec<Item>,
    pub current: Option<Item>,
    pub upcoming: Vec<Item>,
    pub upcoming_ms: u64,
    pub unanswered: u32,
    /// Who caused the reorder that made this revision, when this side heard it.
    pub reordered_by: Option<Seat>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Timeline {
    pub generation: u64,
    pub item: Option<String>,
    /// "idle", "preparing", "playing" or "paused".
    pub state: String,
    pub position_ms: u64,
    pub at: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Playback {
    pub timeline: Timeline,
    pub duration_ms: u64,
    pub readiness: Vec<String>,
    pub failure: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Showing {
    pub title: String,
    pub artists: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlayerView {
    pub provider: String,
    pub state: String,
    pub caps: Vec<String>,
    pub follow: String,
    pub preview: bool,
    pub parked: bool,
    pub volume: Option<f64>,
    pub muted: bool,
    pub showing: Option<Showing>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Invitation {
    pub link: Option<String>,
    pub code: Option<String>,
    pub code_until_ms: Option<u64>,
    pub notice: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Asking {
    pub name: String,
    pub avatar: Avatar,
    pub provider: String,
    pub match_number: u16,
    pub until_ms: u64,
}

/// How the Pod ended: `kind` and, for some kinds, `reason`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Over {
    pub kind: String,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Permissions {
    pub queue: bool,
    pub playback: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PictureView {
    pub id: Seat,
}

/// How the last offer of the Pod came out, for as long as this side is in the Pod.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct OfferPast {
    /// Counts the offers this side saw end, so a new one is told from the last.
    pub n: u64,
    /// The name of the guest the Pod was offered to.
    pub name: String,
    /// Whether that guest is this side.
    pub yours: bool,
    /// "declined", "no_answer", "withdrawn", "left", "failed" or "moved".
    pub outcome: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Voices {
    pub active: usize,
    pub seats: Vec<VoiceSeat>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct VoiceSeat {
    pub who: Seat,
    pub ping_ms: Option<u16>,
    pub mode: String,
}

/// The Pod as the engine last described it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PodView {
    pub now_ms: u64,
    pub position_ms: u64,
    /// "host" or "guest".
    pub role: String,
    /// "connecting", "waiting", "open", "away" or "over".
    pub stage: String,
    pub over: Option<Over>,
    pub pod: Option<String>,
    pub host: Option<Participant>,
    pub guests: Vec<Participant>,
    pub you: Seat,
    pub reactions: bool,
    pub chat_on: bool,
    pub chat: Vec<ChatLine>,
    pub adverts: Vec<Seat>,
    /// Host: play starts the track now, without the side whose advertisement it waits for.
    pub can_start_without: bool,
    pub can_ask: bool,
    /// Whether the host's Orca knows the balance request (protocol minor 9).
    pub can_balance: bool,
    pub voices: Option<Voices>,
    pub voice_delay_ms: u16,
    pub voice_synced: Option<bool>,
    pub voice_complete: bool,
    pub voice_error_ms: Option<i32>,
    /// What this side's own open question about tracks came to so far (`who_has`).
    pub who_has: Option<WhoHas>,
    /// The pictures of the people who chose one, as WebP files in base64.
    pub pictures: Vec<PersonPicture>,
    /// The same pictures decoded, by seat: set by the program that draws, never read from the
    /// engine's JSON (the interface has no WebP decoder of its own).
    #[serde(skip)]
    pub faces: Faces,
    pub can_offer: Option<String>,
    pub can_host: bool,
    pub offer: Option<Seat>,
    pub offer_past: Option<OfferPast>,
    pub invitation: Option<Invitation>,
    pub asking: Option<Asking>,
    pub match_number: Option<u16>,
    pub away_until_ms: Option<u64>,
    pub permissions: Permissions,
    pub confirm_everyone: bool,
    pub queue: Queue,
    pub playback: Playback,
    pub player: PlayerView,
}

/// The pictures of the people in a Pod, as images, by seat.
#[derive(Clone, Debug, Default)]
pub struct Faces(pub HashMap<Seat, sk::Image>);

impl Faces {
    /// The picture of the person in `seat`, when they have one.
    pub fn of(&self, seat: Seat) -> Option<&sk::Image> {
        self.0.get(&seat)
    }
}

impl PartialEq for Faces {
    /// The same pictures: the same seats holding the very same images.
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(seat, image)| {
                other.0.get(seat).is_some_and(|o| o.unique_id() == image.unique_id())
            })
    }
}

/// One person's picture (`pictures`): whose, and the WebP file in standard base64.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PersonPicture {
    pub of: Seat,
    pub webp_base64: String,
}

impl PersonPicture {
    /// The file's bytes, or none when the text is not base64.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        data_encoding::BASE64.decode(self.webp_base64.as_bytes()).ok()
    }
}

/// The answers to this side's question of who in the Pod can play some tracks.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct WhoHas {
    /// The tracks of the question, each by the first id it carries.
    pub tracks: Vec<Option<ProviderRef>>,
    pub answers: Vec<HasView>,
}

/// One person's answer: a state for each track of the question, in its order.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct HasView {
    pub who: Seat,
    /// "pending", "matched", "alternative" or "unavailable".
    pub found: Vec<String>,
}

/// The most guests a Pod takes.
pub const MAX_GUESTS: usize = 7;

impl PodView {
    /// Reads a view from the JSON the engine writes.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn is_host(&self) -> bool {
        self.role == "host"
    }

    /// Every seat is taken (lib/pod.ts, podIsFull).
    pub fn full(&self) -> bool {
        self.guests.len() >= MAX_GUESTS
    }
}

/// The first letter of a name, as large (lib/pod.ts, initial).
pub fn initial(name: &str) -> String {
    name.trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

/// The four digits both sides compare, with their leading zeros.
pub fn match_digits(number: u16) -> String {
    format!("{number:04}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every fixture the laboratory shows reads, and the waiting host's reads as written.
    #[test]
    fn the_fixtures_read() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/desktop/fixtures/pod");
        let mut read = 0;
        for entry in std::fs::read_dir(dir).expect("the fixtures are there") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            if !name.ends_with(".json") || name == "presets.json" || name.starts_with("telemetry") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("readable");
            let view = PodView::from_json(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(view.role == "host" || view.role == "guest", "{name}");
            read += 1;
        }
        assert!(read >= 10);
        let waiting = include_str!("../../../apps/desktop/fixtures/pod/host-waiting.json");
        let view = PodView::from_json(waiting).expect("reads");
        assert_eq!(view.host.as_ref().map(|h| h.name.as_str()), Some("Bash"));
        assert_eq!(view.invitation.and_then(|i| i.code).as_deref(), Some("NHEVBF"));
    }

    #[test]
    fn initials_and_digits() {
        assert_eq!(initial("  bash"), "B");
        assert_eq!(initial(""), "");
        assert_eq!(match_digits(1), "0001");
    }
}
