// <wtl> project: orca | file: apps/native/src/discord_call.rs | author: watchthelight </wtl>
//! Read Discord's displayed connection statistics. No input, audio, chat or account access.

use windows::System::Diagnostics::ProcessDiagnosticInfo;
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
    let v = label.trim().strip_suffix(suffix)?.trim().parse::<f32>().ok()?;
    (0.0..=max).contains(&v).then_some(v)
}

fn ping(value: &str) -> Option<u16> {
    number(value, "ms", 1000.0).filter(|n| *n > 0.0).map(|n| n.round() as u16)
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
    let mut ids = Vec::new();
    for process in ProcessDiagnosticInfo::GetForProcesses().ok()? {
        let Ok(name) = process.ExecutableFileName() else { continue };
        if matches!(
            name.to_string_lossy().to_ascii_lowercase().as_str(),
            "discord.exe" | "discordptb.exe" | "discordcanary.exe"
        ) && let Ok(id) = process.ProcessId()
        {
            ids.push(id as i32);
        }
    }
    if ids.is_empty() {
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
        let all = ui.CreateTrueCondition().ok()?;
        let windows = ui.GetRootElement().ok()?.FindAll(TreeScope_Children, &all).ok()?;
        let by_id =
            |id: &str| ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id.into()).ok();
        let panel_id = by_id("user-panels")?;
        let status_id = by_id("rtc-status")?;
        let mut live = None;
        let mut debug = None;
        for i in 0..windows.Length().ok()? {
            let Ok(window) = windows.GetElement(i) else { continue };
            let Ok(id) = window.CurrentProcessId() else { continue };
            if !ids.contains(&id) {
                continue;
            }
            let Ok(title) = window.CurrentName() else { continue };
            let title = title.to_string();
            if ["Call Debug", "RTC Debug", "Voice Debug"].iter().any(|s| title.starts_with(s)) {
                if let Some(result) =
                    texts(&ui, &window, TreeScope_Children).and_then(|t| debug_page(&t))
                {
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
            let Some(labels) = texts(&ui, &panel, TreeScope_Children) else { continue };
            let mut values = labels.iter().filter_map(|s| ping(s));
            if let Some(ms) = values.next()
                && values.next().is_none()
            {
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
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Monitor {
    task: Option<tokio::task::JoinHandle<()>>,
    turn: u64,
    serial: u64,
    opted: bool,
    current: Option<Reading>,
    pub timeline: voice::Timeline,
    history: std::collections::VecDeque<Reading>,
    last: Option<(Option<u16>, Option<u16>, Instant)>,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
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

    pub fn details(&self) -> String {
        let Some(r) = self.current else { return String::new() };
        let mut details = Vec::new();
        if let Some(v) = r.loss {
            details.push(format!("Loss {v}%"));
        }
        if let Some(v) = r.jitter {
            details.push(format!("Jitter {v:.1} ms"));
        }
        if let Some(v) = r.buffer {
            details.push(format!("Buffer {v:.1} ms"));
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
        }
        if needed == self.call.task.is_some() {
            return;
        }
        self.call.serial = self.call.serial.wrapping_add(1);
        let serial = self.call.serial;
        if !needed {
            if let Some(task) = self.call.task.take() {
                task.abort();
            }
            self.call.current = None;
            self.call.history.clear();
            self.call.timeline = voice::Timeline::default();
            return;
        }
        let inbox = self.inbox.clone();
        self.call.task = Some(self.core.spawn(async move {
            loop {
                let sample = tokio::task::spawn_blocking(read).await.unwrap_or_default();
                inbox.post(Msg::Call(serial, sample));
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }));
    }

    pub fn choose_voice(&mut self, mode: &str) {
        self.call.opted = mode != "off";
        self.send_voice(Some(mode));
    }

    fn send_voice(&mut self, mode: Option<&str>) {
        let (ping, buffer) = if mode == Some("off") { (None, None) } else { self.call.timing() };
        self.call.last = Some((ping, buffer, Instant::now()));
        self.send(serde_json::json!({"do":"voice","mode":mode,"ping_ms":ping,"buffer_ms":buffer}));
    }

    pub fn call_reading(&mut self, serial: u64, sample: Option<Reading>) {
        if self.call.serial != serial || self.call.turn != self.turn || self.call.task.is_none() {
            return;
        }
        self.call.current = sample;
        self.call.timeline.ping(Instant::now(), sample.map(|r| r.ping));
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
        assert!(debug_page(&["Ping".into(), "1234 ms".into()]).is_none());
        assert!(debug_page(&["Last RTCP RR Age".into(), "80 ms".into()]).is_none());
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
