// <wtl> project: orca | file: crates/interface/src/screens/pod/standing.rs | author: watchthelight </wtl>
//! How a Pod stands, in what the screen needs of it (lib/standing.ts, lib/pod.ts): why
//! playback or the queue cannot be changed from here, and the line of measurements under the
//! controls. The telemetry is the JSON the engine writes (fixtures/pod/telemetry-*.json); only
//! the parts the screen reads are read here.

use serde::Deserialize;

use super::words;
use crate::pod::{Participant, PodView};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Path {
    pub kind: String,
    pub rtt_us: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Clock {
    pub offset_us: f64,
    pub uncertainty_us: f64,
    pub rtt_us: f64,
    pub stale: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Follow {
    pub lock: String,
    pub error_ms: Option<f64>,
    pub play_latency_ms: f64,
    pub corrections: u64,
    pub last_correction_ago_ms: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Peer {
    pub lock: String,
    pub error_ms: Option<f64>,
    pub offset_us: Option<f64>,
    pub uncertainty_us: Option<f64>,
    pub rtt_us: Option<f64>,
}

/// What the ping exchange measured, as far as the sync panel reads it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pings {
    pub jitter_us: Option<f64>,
}

/// The values that steer how the players are held together (lib/pod.ts, Tuning).
#[derive(Clone, Copy, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default)]
pub struct Tuning {
    pub clock_interval_ms: f64,
    pub clock_window: f64,
    pub observe_interval_ms: f64,
    pub deadband_ms: f64,
    pub threshold_ms: f64,
    pub cooldown_ms: f64,
    pub start_lead_ms: f64,
    pub corrections_per_minute: f64,
    pub offset_ms: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Seat {
    pub who: u8,
    pub status: Peer,
}

/// What the engine measures (lib/pod.ts, Telemetry), as far as the screen reads it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Telemetry {
    pub path: Option<Path>,
    pub clock: Option<Clock>,
    pub mine: Follow,
    pub theirs: Option<Peer>,
    pub others: Vec<Seat>,
    pub pings: Option<Pings>,
    pub tuning: Option<Tuning>,
    pub relay_ignored: bool,
}

impl Telemetry {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// A link that is down measures nothing, so what was measured before is old (the
    /// laboratory's own rule for a Pod that is away).
    pub fn gone_stale(mut self) -> Self {
        self.path = Some(Path { kind: "unavailable".into(), rtt_us: None });
        if let Some(clock) = &mut self.clock {
            clock.stale = true;
        }
        self
    }
}

/// The other people in the Pod, in the order of their seats (lib/pod.ts, others).
pub fn others(view: &PodView) -> Vec<&Participant> {
    view.host.iter().chain(view.guests.iter()).filter(|person| person.id != view.you).collect()
}

fn may_play(view: &PodView) -> bool {
    view.is_host() || view.permissions.playback
}

fn may_queue(view: &PodView) -> bool {
    view.is_host() || view.permissions.queue
}

/// Why playback cannot be steered from here right now, or none when it can.
pub fn steer_off(view: &PodView) -> Option<&'static str> {
    if view.queue.current.is_none() {
        return Some(words::NOTHING_PLAYING);
    }
    if view.stage == "away" {
        return Some(words::RECONNECTING);
    }
    if !may_play(view) {
        return Some(words::PLAYBACK_LOCKED);
    }
    None
}

/// Why a row cannot be played now from here, or none when it can (lib/standing.ts, `jumpOff`).
pub fn jump_off(view: &PodView) -> Option<&'static str> {
    if view.stage == "away" {
        return Some(words::RECONNECTING);
    }
    if view.stage != "open" {
        return Some(words::CONNECTING);
    }
    if !may_play(view) {
        return Some(words::PLAYBACK_LOCKED);
    }
    None
}

/// The words for a refusal that was "not allowed": a lock is named only when the view confirms
/// it, as the refusal alone says the host did not allow something, not what is locked
/// (lib/standing.ts, `refusalWords`). None when the view names no lock: the plain words stand.
pub fn lock_words(view: &PodView) -> Option<&'static str> {
    if view.stage != "open" {
        return None;
    }
    match (!may_queue(view), !may_play(view)) {
        (true, true) => Some(words::BOTH_LOCKED),
        (true, false) => Some(words::QUEUE_LOCKED),
        (false, true) => Some(words::PLAYBACK_LOCKED),
        (false, false) => None,
    }
}

/// Why the queue cannot be changed from here right now, or none when it can.
pub fn queue_off(view: &PodView) -> Option<&'static str> {
    if view.stage == "away" {
        return Some(words::RECONNECTING);
    }
    if view.stage != "open" {
        return Some(words::CONNECTING);
    }
    if !may_queue(view) {
        return Some(words::QUEUE_LOCKED);
    }
    None
}

/// The upcoming rows and who added each, as the balance reads them.
pub fn turns_of(view: &PodView) -> Vec<(&str, u8)> {
    view.queue.upcoming.iter().map(|item| (item.id.as_str(), item.added_by)).collect()
}

/// The upcoming rows in the order that gives each person equal turns
/// (docs/decisions/0028-queue-balance.md). The host works out the same order from its own list.
pub fn balanced_order(view: &PodView) -> Vec<String> {
    orca_balance::order(&turns_of(view)).into_iter().map(str::to_owned).collect()
}

/// Why the queue cannot be balanced from here right now, or none when it can. Locked and
/// connecting come first, as for every queue control; then a host that does not know the
/// request; then a queue with nothing to do. The control stays and says why.
pub fn balance_off(view: &PodView) -> Option<&'static str> {
    if let Some(why) = queue_off(view) {
        return Some(why);
    }
    if !view.can_balance {
        return Some(words::BALANCE_OLD_HOST);
    }
    let rows = turns_of(view);
    if rows.len() < 2 {
        return Some(words::BALANCE_NOTHING);
    }
    if orca_balance::people(&rows) < 2 {
        return Some(words::BALANCE_ONE_PERSON);
    }
    if orca_balance::is_balanced(&rows) {
        return Some(words::BALANCE_DONE);
    }
    None
}

const HELD: [&str; 2] = ["locked", "cooldown"];
const SETTLING: [&str; 4] = ["acquiring", "correcting", "stabilizing", "holding"];

/// Whether the players of everyone in the Pod are held together: "held" when this side is
/// locked and every other side is too (as far as each has said), "settling" while any is being
/// brought in, and none when there is nothing to say.
pub fn held_together(view: &PodView, telemetry: Option<&Telemetry>) -> Option<&'static str> {
    let telemetry = telemetry?;
    if view.stage != "open" {
        return None;
    }
    let rest = others(view);
    if rest.is_empty() || rest.iter().any(|person| person.presence != "here") {
        return None;
    }
    if telemetry.clock.as_ref().is_some_and(|clock| clock.stale) {
        return None;
    }
    let mine = telemetry.mine.lock.as_str();
    let theirs: Vec<Option<&str>> = rest
        .iter()
        .map(|person| report_of(view, telemetry, person.id).map(|peer| peer.lock.as_str()))
        .collect();
    if HELD.contains(&mine) && theirs.iter().all(|lock| lock.is_none_or(|l| HELD.contains(&l))) {
        return Some("held");
    }
    if SETTLING.contains(&mine)
        || theirs.iter().any(|lock| lock.is_some_and(|l| SETTLING.contains(&l)))
    {
        return Some("settling");
    }
    None
}

/// What one other person reported (lib/pod.ts, reportOf).
fn report_of<'t>(view: &PodView, telemetry: &'t Telemetry, id: u8) -> Option<&'t Peer> {
    if view.role == "guest" {
        return if id == 0 { telemetry.theirs.as_ref() } else { None };
    }
    telemetry.others.iter().find(|seat| seat.who == id).map(|seat| &seat.status).or(if id == 1 {
        telemetry.theirs.as_ref()
    } else {
        None
    })
}

/// The line of measurements under the controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub text: String,
    pub settled: bool,
    pub stale: bool,
}

/// A whole number of milliseconds with its sign, as the instrument strip shows it.
fn signed(ms: f64) -> String {
    let whole = ms.round();
    format!("{}{}ms", if whole < 0.0 { "\u{2212}" } else { "+" }, whole.abs())
}

/// The strip: a part is shown when the engine has a number (lib/standing.ts, stripOf).
pub fn strip_of(view: &PodView, telemetry: Option<&Telemetry>) -> Option<Strip> {
    let telemetry = telemetry?;
    let mut parts = Vec::new();
    if let Some(path) = &telemetry.path {
        parts.push(
            match path.kind.as_str() {
                "direct" => "P2P",
                "local" => "LAN",
                "relayed" => "Relay",
                _ => "No path",
            }
            .to_string(),
        );
    }
    let rtt = telemetry
        .path
        .as_ref()
        .and_then(|path| path.rtt_us)
        .or(telemetry.clock.as_ref().map(|clock| clock.rtt_us));
    if let Some(rtt) = rtt {
        parts.push(format!("RTT {}ms", (rtt / 1000.0).round()));
    }
    if let Some(clock) = &telemetry.clock {
        parts.push(format!("Offset {}", signed(clock.offset_us / 1000.0)));
    }
    if let Some(error) = telemetry.mine.error_ms {
        parts.push(format!("Drift {}", signed(error)));
    }
    if parts.is_empty() {
        return None;
    }
    Some(Strip {
        text: parts.join(" \u{b7} "),
        settled: held_together(view, Some(telemetry)) == Some("held"),
        stale: telemetry.clock.as_ref().is_some_and(|clock| clock.stale),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PodView, Telemetry) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/desktop/fixtures/pod");
        let read =
            |file: &str| std::fs::read_to_string(format!("{dir}/{file}.json")).expect("fixture");
        let (view, telemetry) = match name {
            "playing" => ("playing", "telemetry-host"),
            "guest" => ("playing-guest", "telemetry-guest"),
            _ => ("away", "telemetry-host"),
        };
        (
            PodView::from_json(&read(view)).expect("view"),
            Telemetry::from_json(&read(telemetry)).expect("telemetry"),
        )
    }

    /// The strips 2.5.6 draws for the laboratory's Pods (the reference pictures).
    #[test]
    fn the_strip_says_what_the_page_says() {
        let (view, telemetry) = fixture("playing");
        let strip = strip_of(&view, Some(&telemetry)).expect("a strip");
        assert_eq!(strip.text, "P2P \u{b7} RTT 38ms \u{b7} Drift \u{2212}15ms");
        assert!(strip.settled);
        let (view, telemetry) = fixture("guest");
        let strip = strip_of(&view, Some(&telemetry)).expect("a strip");
        assert_eq!(
            strip.text,
            "P2P \u{b7} RTT 38ms \u{b7} Offset \u{2212}1ms \u{b7} Drift \u{2212}6ms"
        );
        let (view, telemetry) = fixture("away");
        let strip = strip_of(&view, Some(&telemetry.gone_stale())).expect("a strip");
        assert_eq!(strip.text, "No path \u{b7} Drift \u{2212}15ms");
        assert!(!strip.settled);
    }

    #[test]
    fn minutes_and_clock() {
        assert_eq!(words::clock(102_000), "1:42");
        assert_eq!(words::clock(3_723_000), "1:02:03");
        assert_eq!(words::minutes(987_000), 16);
        assert_eq!(words::summary(1, 1), "Up next: 1 track, 1 min");
    }
}
