// <wtl> project: orca | file: apps/native/src/discord_call.rs | author: watchthelight </wtl>
//! Read Discord's displayed connection statistics. No input, audio, chat or account access.

mod tone;
use orca_players::{Output, Outputs, Transport};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::*;
use windows::core::Interface;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub ping: u16,
    pub loss: Option<f32>,
    pub jitter: Option<f32>,
    pub buffer: Option<f32>,
    pub preferred: Option<f32>,
    pub late: Option<u32>,
}

fn number(label: &str, suffix: &str, max: f32) -> Option<f32> {
    let value = label.trim().strip_suffix(suffix)?.trim();
    let v = value.replace(',', ".").parse::<f32>().ok()?;
    (0.0..=max).contains(&v).then_some(v)
}

fn ping(value: &str) -> Option<u16> {
    number(value, "ms", 1000.0).filter(|n| *n > 0.0).map(|n| n.round() as u16)
}

fn unique_ping(labels: &[String]) -> Option<u16> {
    let mut values = labels.iter().filter_map(|s| ping(s));
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

fn debug_page(labels: &[String]) -> Option<Reading> {
    let pairs = || labels.windows(2);
    let value = |name: &str, unit: &str, max| {
        pairs().filter(|p| p[0] == name).find_map(|p| number(&p[1], unit, max))
    };
    let ping = pairs().filter(|p| p[0] == "Ping").find_map(|p| ping(&p[1]))?;
    // Prefer the largest audio buffer in a group call. Discord's participant
    // identities are deliberately never matched against Pod names.
    let largest = |name: &str| {
        pairs()
            .filter(|p| p[0] == name)
            .filter_map(|p| number(&p[1], "ms", 2000.0))
            .reduce(f32::max)
    };
    Some(Reading {
        ping,
        loss: value("Loss", "%", 100.0),
        jitter: largest("Jitter"),
        buffer: largest("Jitter Buffer"),
        preferred: largest("Jitter Buffer (Preferred)"),
        late: pairs().filter(|p| p[0] == "Packets Late").filter_map(|p| p[1].parse().ok()).max(),
    })
}

impl Reading {
    pub fn playout(self) -> Option<u16> {
        // The target is useful only when Discord omits the measured buffer.
        self.buffer.or(self.preferred).map(|ms| ms.round().clamp(0.0, 200.0) as u16)
    }
}

// All COM objects stay on this worker thread and drop before CoUninitialize.
#[allow(unsafe_code)]
fn read() -> Option<Reading> {
    // SAFETY: no reserved argument, one matching release for each successful initialization.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().ok()?;
    let result = sample();
    // SAFETY: the matching initialization succeeded on this thread.
    unsafe { CoUninitialize() };
    result
}

#[allow(unsafe_code)]
fn sample() -> Option<Reading> {
    let windows = orca_players::discord_windows();
    if windows.is_empty() {
        return None;
    }
    // SAFETY: COM was initialized by read. Each interface here comes from
    // UI Automation on this thread. Failed calls and disappearing windows
    // yield a missing sample. Only Discord's own windows are queried by name.
    unsafe {
        let ui: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        if let Ok(limits) = ui.cast::<IUIAutomation2>() {
            let _ = limits.SetConnectionTimeout(700);
            let _ = limits.SetTransactionTimeout(800);
        }
        let by_id =
            |id: &str| ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id.into()).ok();
        let panel_id = by_id("user-panels")?;
        let status_id = by_id("rtc-status")?;
        let mut live = None;
        let mut debug = None;
        for (handle, id) in windows {
            // Bind directly to the provider. A desktop tree walk can omit the call
            // window or stall on unrelated applications (including Orca itself).
            let Ok(window) = ui.ElementFromHandle(HWND(handle as *mut _)) else { continue };
            if window.CurrentProcessId().ok() != Some(id as i32) {
                continue;
            }
            if window.CurrentName().is_ok_and(|title| {
                let title = title.to_string();
                ["Call Debug", "RTC Debug", "Voice Debug"].iter().any(|s| title.starts_with(s))
            }) {
                // Some builds nest the measurements below a document node.
                // Limit the deeper read to Discord's dedicated debug window.
                let direct = texts(&ui, &window, TreeScope_Children).and_then(|t| debug_page(&t));
                let result = if direct.is_some_and(|r| r.buffer.is_some()) {
                    direct
                } else {
                    texts(&ui, &window, TreeScope_Descendants)
                        .and_then(|t| debug_page(&t))
                        .or(direct)
                };
                if let Some(result) = result {
                    debug = Some((id, result));
                }
                continue;
            }
            let Ok(panel) = window.FindFirst(TreeScope_Descendants, &panel_id) else { continue };
            let Ok(status) = panel.FindFirst(TreeScope_Descendants, &status_id) else { continue };
            if !texts(&ui, &status, TreeScope_Descendants)
                .is_some_and(|t| t.iter().any(|s| s == "Voice Connected"))
            {
                continue;
            }
            let direct = texts(&ui, &panel, TreeScope_Children).unwrap_or_default();
            let labels = if direct.iter().any(|s| ping(s).is_some()) {
                direct
            } else {
                texts(&ui, &panel, TreeScope_Descendants).unwrap_or_default()
            };
            if let Some(ms) = unique_ping(&labels) {
                if live.is_some() {
                    return None;
                }
                live = Some((id, Reading { ping: ms, ..Reading::default() }));
            }
        }
        match (live, debug) {
            (Some((a, _)), Some((b, d))) if a == b => Some(d),
            (Some((_, main)), _) => Some(main),
            (None, Some((_, d))) => Some(d),
            _ => None,
        }
    }
}

/// Fetch only direct text children in one request, without crawling through
/// the channel list or requesting the contents of chat messages.
#[allow(unsafe_code)]
fn texts(
    ui: &IUIAutomation,
    parent: &IUIAutomationElement,
    scope: TreeScope,
) -> Option<Vec<String>> {
    // SAFETY: the caller owns both interfaces on this thread. Read cached
    // properties only for indices inside the returned array.
    unsafe {
        let condition = ui
            .CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_TextControlTypeId.0.into())
            .ok()?;
        let cache = ui.CreateCacheRequest().ok()?;
        cache.AddProperty(UIA_NamePropertyId).ok()?;
        cache.SetAutomationElementMode(AutomationElementMode_None).ok()?;
        let list = parent.FindAllBuildCache(scope, &condition, &cache).ok()?;
        let mut labels = Vec::new();
        for i in 0..list.Length().ok()?.min(1800) {
            let name = list.GetElement(i).ok()?.CachedName().ok()?;
            labels.push(if name.len() < 48 { name.to_string() } else { String::new() });
        }
        Some(labels)
    }
}

use crate::{inbox::Msg, shell::Shell};
use orca_interface::screens::pod::{Panel, voice};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Monitor {
    task: Option<mpsc::Sender<()>>,
    unavailable: bool,
    turn: u64,
    serial: u64,
    opted: bool,
    outputs: Outputs,
    candidate: Option<Outputs>,
    pub audible: bool,
    played: bool,
    failed: bool,
    current: Option<Reading>,
    pub timeline: voice::Timeline,
    history: std::collections::VecDeque<Reading>,
    last: Option<(Option<u16>, Option<u16>, Instant)>,
}

// The reader needs its own COM apartment. A shared blocking worker can
// already be in another apartment. Dropping the sender wakes this thread
// without waiting on the window thread for a slow provider.
fn monitor_calls(
    provider: Option<orca_protocol::ProviderKind>,
    post: impl Fn(Option<Reading>, Outputs) + Send + 'static,
) -> std::io::Result<mpsc::Sender<()>> {
    let (stop, done) = mpsc::channel();
    std::thread::Builder::new().name("orca-call".into()).spawn(move || {
        loop {
            let sample = read();
            let outputs = provider.map(orca_players::render_outputs).unwrap_or_default();
            post(sample, outputs);
            if !matches!(
                done.recv_timeout(Duration::from_secs(3)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
    })?;
    Ok(stop)
}

impl Monitor {
    fn timing(&self) -> (Option<u16>, Option<u16>) {
        // With two observations keep the first until a third resolves a spike.
        fn median(mut newest: impl Iterator<Item = u16>) -> Option<u16> {
            let a = newest.next()?;
            let Some(b) = newest.next() else { return Some(a) };
            let Some(c) = newest.next() else { return Some(b) };
            let mut samples = [a, b, c];
            samples.sort_unstable();
            Some(samples[1])
        }
        let ping = median(self.history.iter().rev().map(|r| r.ping))
            .map(|v| ((v + 5) / 10 * 10).clamp(10, 1000));
        let buffer = median(self.history.iter().rev().map_while(|r| r.playout()));
        (ping, buffer)
    }

    pub fn cue_failed(&mut self, serial: u64) {
        if self.serial == serial {
            self.audible = false;
            self.failed = true;
        }
    }

    pub fn toggle_cue(&mut self) {
        self.audible = !self.audible;
        self.failed = false;
    }

    fn start_cue(&mut self, pending: bool) -> bool {
        if !self.opted || !self.audible || !pending || self.played {
            return false;
        }
        self.played = true;
        true
    }

    fn observe_outputs(&mut self, outputs: Outputs) {
        // Require a second matching scan before adopting a new profile.
        // A missing or ambiguous route clears its correction immediately.
        if self.candidate == Some(outputs) {
            self.outputs = outputs;
        } else {
            if outputs.music != self.outputs.music {
                self.outputs.music = None;
            }
            if outputs.discord != self.outputs.discord {
                self.outputs.discord = None;
            }
            self.outputs.shared =
                outputs.shared && self.outputs.music.is_some() && self.outputs.discord.is_some();
        }
        self.candidate = Some(outputs);
    }

    pub fn details(&self, offset_ms: i32, utc_checked: bool, host: bool) -> String {
        let mut details = Vec::new();
        if self.opted {
            details.push(
                match (utc_checked, host) {
                    (true, true) => "UTC(NIST) reference",
                    (true, false) => "UTC(NIST) checked",
                    _ => "Pod clock",
                }
                .to_owned(),
            );
        }
        if offset_ms != 0 {
            details.push(format!("Manual offset {offset_ms:+} ms"));
        }
        if self.unavailable {
            details.push("Timing unavailable".to_owned());
        }
        if self.failed {
            details.push("Cue unavailable".to_owned());
        }
        if self.candidate.is_some() {
            if self.outputs.shared {
                details.push(format!("Shared {}", route(self.outputs.music)));
            } else {
                details.push(format!("Music {}", route(self.outputs.music)));
                details.push(format!("Discord {}", route(self.outputs.discord)));
            }
        }
        let Some(r) = self.current else { return details.join("  /  ") };
        if let Some(v) = r.loss {
            details.push(format!("Loss {v}%"));
        }
        if let Some(v) = r.jitter {
            details.push(format!("Jitter {v:.1} ms"));
        }
        if let Some(v) = r.preferred {
            details.push(format!("Target {v} ms"));
        }
        if let Some(v) = r.late {
            details.push(format!("Late {v}"));
        }
        details.join("  /  ")
    }
}

fn route(out: Option<Output>) -> String {
    let Some(out) = out else { return "N/A".into() };
    let mut label = match out.transport {
        Transport::Stereo => "Bluetooth A2DP",
        Transport::HandsFree => "Bluetooth HFP",
        Transport::Bluetooth => "Bluetooth",
        Transport::Usb => "USB",
        Transport::HdAudio => "HD Audio",
        Transport::Unknown => "N/A",
    }
    .to_owned();
    if let Some(ms) = out.bluetooth_ms().filter(|ms| *ms > 0) {
        label.push_str(&format!(" ~{ms} ms"));
    }
    if let Some(us) = out.period_us {
        label.push_str(&format!("  /  Engine {:.1} ms", f64::from(us) / 1000.0));
    }
    label
}

impl Shell {
    pub fn watch_call(&mut self) {
        let available = self.view.as_ref().is_some_and(|v| v.stage == "open" && v.voices.is_some());
        if !available && self.call.task.is_none() && !self.call.opted {
            return;
        }
        if self.call.turn != self.turn || !available {
            let serial = self.call.serial.wrapping_add(1);
            self.call = Monitor::default();
            self.call.turn = self.turn;
            self.call.serial = serial;
            if !available {
                return;
            }
        }
        let needed = self.panel == Some(Panel::Voice)
            || (self.call.opted && self.view.as_ref().and_then(voice::mine).is_some());
        if needed && let Some(view) = &self.view {
            self.call.timeline.delay(Instant::now(), view);
            if self.call.start_cue(
                view.voice_synced == Some(false)
                    && view.player.follow == "following"
                    && view.player.state == "playing",
            ) {
                let inbox = self.inbox.clone();
                let serial = self.call.serial;
                self.core.spawn(async move {
                    if !tokio::task::spawn_blocking(tone::play).await.unwrap_or(false) {
                        inbox.post(Msg::CueFailed(serial));
                    }
                });
            }
        }
        if needed == (self.call.task.is_some() || self.call.unavailable) {
            return;
        }
        self.call.serial = self.call.serial.wrapping_add(1);
        let serial = self.call.serial;
        if !needed {
            self.call.task = None;
            self.call.unavailable = false;
            self.call.outputs = Outputs::default();
            self.call.candidate = None;
            self.call.current = None;
            self.call.history.clear();
            self.call.timeline = voice::Timeline::default();
            return;
        }
        let inbox = self.inbox.clone();
        let provider = self.view.as_ref().and_then(|v| {
            serde_json::from_value::<orca_protocol::ProviderKind>(serde_json::Value::String(
                v.player.provider.clone(),
            ))
            .ok()
        });
        self.call.task = monitor_calls(provider, move |sample, outputs| {
            inbox.post(Msg::Call(serial, sample, outputs));
        })
        .ok();
        self.call.unavailable = self.call.task.is_none();
    }

    pub fn choose_voice(&mut self, mode: &str) {
        self.call.opted = mode != "off";
        self.call.played = false;
        self.send_output();
        self.send_voice(Some(mode));
    }

    fn send_output(&self) {
        let outputs = if self.call.opted { self.call.outputs } else { Outputs::default() };
        let singer = outputs.music.and_then(Output::bluetooth_ms).unwrap_or(0);
        self.send(serde_json::json!({"do":"voice_output","singer_ms":singer,"listener_ms":outputs.listener_ms()}));
    }

    fn send_voice(&mut self, mode: Option<&str>) {
        let (ping, buffer) = if mode == Some("off") { (None, None) } else { self.call.timing() };
        self.call.last = Some((ping, buffer, Instant::now()));
        self.send(serde_json::json!({"do":"voice","mode":mode,"ping_ms":ping,"buffer_ms":buffer}));
    }

    pub fn call_reading(&mut self, serial: u64, sample: Option<Reading>, outputs: Outputs) {
        if self.call.serial != serial || self.call.turn != self.turn || self.call.task.is_none() {
            return;
        }
        self.call.observe_outputs(outputs);
        self.call.current = sample;
        self.call.timeline.network(
            Instant::now(),
            sample.map(|r| r.ping),
            sample.and_then(|r| r.buffer).map(|ms| ms.round() as u16),
        );
        if let Some(v) = sample {
            self.call.history.push_back(v);
            if self.call.history.len() > 3 {
                self.call.history.pop_front();
            }
        } else {
            self.call.history.clear();
        }
        if !self.call.opted || self.view.as_ref().and_then(voice::mine).is_none() {
            return;
        }
        self.send_output();
        let (ping, buffer) = self.call.timing();
        if let Some((old, previous, at)) = self.call.last {
            let same = ping == old && buffer.unwrap_or(40).abs_diff(previous.unwrap_or(40)) < 15;
            if same || (old.is_some() && at.elapsed() < Duration::from_secs(12)) {
                return;
            }
        }
        self.send_voice(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stable_route_counts_and_the_cue_never_repeats_on_drift() {
        let mut monitor = Monitor::default();
        let headset = Output { transport: Transport::Stereo, period_us: Some(10000) };
        let active = Outputs { music: Some(headset), discord: Some(headset), shared: true };
        monitor.observe_outputs(active);
        assert!(monitor.outputs.music.is_none());
        monitor.observe_outputs(active);
        assert!(monitor.details(0, false, false).contains("Shared Bluetooth A2DP ~125 ms"));
        assert!(!monitor.details(0, false, false).contains("Manual offset"));
        assert!(monitor.details(50, false, false).contains("Manual offset +50 ms"));
        monitor.observe_outputs(Outputs::default());
        assert_eq!(monitor.outputs, Outputs::default());
        monitor.opted = true;
        assert!(!monitor.start_cue(true));
        monitor.toggle_cue();
        assert!(!monitor.start_cue(false));
        assert!(monitor.start_cue(true));
        assert!(!monitor.start_cue(false));
        assert!(!monitor.start_cue(true));
    }

    #[test]
    fn a_ping_spike_does_not_move_the_music() {
        let mut monitor = Monitor::default();
        for (ping, ms) in [(31, 45.0), (500, 350.0), (32, 42.0)] {
            monitor.history.push_back(Reading { ping, buffer: Some(ms), ..Reading::default() });
            assert_eq!(monitor.timing(), (Some(30), Some(45)));
        }
        let target = Reading { preferred: Some(310.0), ..Reading::default() };
        assert_eq!(target.playout(), Some(200));
    }

    #[test]
    fn user_panel_rejects_conflicting_pings() {
        assert_eq!(unique_ping(&["29 ms", "29 ms"].map(String::from)), Some(29));
        assert_eq!(unique_ping(&["29 ms", "30 ms"].map(String::from)), None);
        assert_eq!(unique_ping(&["0 ms", "12%", "12 ms ago"].map(String::from)), None);
    }

    #[test]
    fn parses_only_labeled_valid_diagnostics() {
        let fields = [
            "Ping",
            "Throughput",
            "Ping",
            "34 ms",
            "Loss",
            "0%",
            "Packets Late",
            "2",
            "Jitter",
            "1.3 ms",
            "Jitter Buffer",
            "2.0 ms",
            "Jitter Buffer (Preferred)",
            "40 ms",
            "Jitter Buffer",
            "NaN ms",
        ]
        .map(String::from);
        let got = debug_page(&fields).expect("valid page");
        assert_eq!(
            (got.ping, got.loss, got.late, got.jitter, got.playout()),
            (34, Some(0.0), Some(2), Some(1.3), Some(2))
        );
        let localized = ["Ping", "32 ms", "Jitter Buffer", "12,5 ms"].map(String::from);
        assert_eq!(debug_page(&localized).and_then(Reading::playout), Some(13));
        assert!(debug_page(&["Ping".into(), "1234 ms".into()]).is_none());
        assert!(debug_page(&["Last RTCP RR Age".into(), "80 ms".into()]).is_none());
    }

    #[test]
    #[ignore = "read-only sampling of a connected Discord call"]
    fn repeated_call_statistics() {
        let (tx, rx) = mpsc::channel();
        let worker =
            monitor_calls(Some(orca_protocol::ProviderKind::Spotify), move |sample, outputs| {
                let _ = tx.send((sample, outputs));
            })
            .expect("call worker");
        let mut valid = 0;
        for _ in 0..5 {
            let (sample, outputs) =
                rx.recv_timeout(Duration::from_secs(8)).expect("scheduled sample");
            println!(
                "ping {:?}, buffer {:?}, shared output {}",
                sample.map(|v| v.ping),
                sample.and_then(|v| v.buffer),
                outputs.shared
            );
            valid += usize::from(sample.is_some());
        }
        drop(worker);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert!(valid >= 4, "only {valid} valid samples");
    }

    #[test]
    #[ignore = "requires Discord in a call"]
    fn visible_call_statistics() {
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let stats = read();
            println!("{stats:?} in {:?}", start.elapsed());
            if stats.is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        panic!("No live Discord call timing exposed");
    }
}
