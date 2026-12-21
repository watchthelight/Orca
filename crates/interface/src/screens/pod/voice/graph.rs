// <wtl> project: orca | file: crates/interface/src/screens/pod/voice/graph.rs | author: watchthelight </wtl>
//! Scroll real follower steps and Discord observations on one time axis.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{PodView, Ui, column, line, row, tint};
use crate::theme::{space, text};
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Node};

const WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub struct Timeline {
    changes: VecDeque<(Instant, Option<u16>)>,
    network: VecDeque<Sample>,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    at: Instant,
    ping: Option<u16>,
    buffer: Option<u16>,
}

// Allow one 3 s scan plus scheduling overhead. Never span a missing scan.
const GAP: Duration = Duration::from_secs(5);

impl Timeline {
    pub fn delay(&mut self, now: Instant, view: &PodView) {
        let ms =
            (view.stage == "open" && view.voices.is_some() && view.player.follow != "independent")
                .then_some(view.voice_delay_ms);
        if self.changes.back().is_none_or(|&(_, last)| last != ms) {
            self.changes.push_back((now, ms));
        }
        // Keep the setting in effect at the left edge, even if it began earlier.
        while self.changes.len() > 256
            || self.changes.get(1).is_some_and(|&(at, _)| now.duration_since(at) >= WINDOW)
        {
            self.changes.pop_front();
        }
        self.trim(now);
    }

    fn trim(&mut self, now: Instant) {
        while self.network.len() > 64
            || self.network.front().is_some_and(|p| now.duration_since(p.at) > WINDOW)
        {
            self.network.pop_front();
        }
    }

    pub fn network(&mut self, now: Instant, ping: Option<u16>, buffer: Option<u16>) {
        self.network.push_back(Sample { at: now, ping, buffer });
        self.trim(now);
    }

    fn latest(&self, now: Instant) -> Option<Sample> {
        self.network.back().copied().filter(|p| now.duration_since(p.at) <= GAP)
    }

    pub(super) fn has_timing(&self, now: Instant, listening: bool) -> bool {
        self.latest(now).is_some_and(|p| p.ping.is_some() && (!listening || p.buffer.is_some()))
    }

    fn series(&self, now: Instant, read: fn(Sample) -> Option<u16>) -> Vec<(f32, u16, bool)> {
        let mut previous = None;
        self.network
            .iter()
            .copied()
            .filter_map(|p| {
                let last = previous.take();
                let value = read(p)?;
                if now.duration_since(p.at) > WINDOW {
                    return None;
                }
                previous = Some(p.at);
                Some((
                    position(now, p.at),
                    value,
                    last.is_some_and(|at| p.at.duration_since(at) <= GAP),
                ))
            })
            .collect()
    }

    fn steps(&self, now: Instant) -> Vec<(f32, f32, u16)> {
        self.changes
            .iter()
            .enumerate()
            .filter_map(|(i, &(at, ms))| {
                let end = self.changes.get(i + 1).map_or(1.0, |&(next, _)| position(now, next));
                Some((position(now, at), end, ms?))
            })
            .collect()
    }
}

fn position(now: Instant, at: Instant) -> f32 {
    (1.0 - now.duration_since(at).as_secs_f32() / WINDOW.as_secs_f32()).max(0.0)
}

fn marker(ink: sk::Color4f, dot: bool) -> Node {
    Node::drawing(
        14.0,
        12.0,
        Box::new(move |canvas, rect| {
            let mut paint = sk::Paint::new(ink, None);
            paint.set_anti_alias(true).set_stroke_width(2.0);
            if dot {
                canvas.draw_circle(rect.center(), 2.5, &paint);
            } else {
                canvas.draw_line(
                    (rect.left, rect.center().y),
                    (rect.right, rect.center().y),
                    &paint,
                );
            }
        }),
    )
}

pub(super) fn timing(ui: &Ui, data: &Timeline, now: Instant, details: &str) -> Node {
    let t = ui.theme;
    let delay_ink = tint(ui, "listen");
    let ping_ink = tint(ui, "ping");
    let buffer_ink = tint(ui, "sing");
    let current = data.changes.back().and_then(|&(_, v)| v);
    let delay = match current {
        Some(0) => "0 ms".into(),
        Some(ms) => format!("+{ms} ms"),
        None => "Off".into(),
    };
    let reading = |ms: Option<u16>| ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms} ms"));
    let sample = data.latest(now);
    let ping = reading(sample.and_then(|s| s.ping));
    let buffer = reading(sample.and_then(|s| s.buffer));
    let summary = format!(
        "Music delay {delay}, Discord ping {ping}, jitter buffer {buffer}, last 60 seconds"
    );
    let legend = Node::new(Style {
        justify_content: JustifyContent::SPACE_BETWEEN,
        flex_wrap: FlexWrap::Wrap,
        ..row(space::S2)
    })
    .name("voice-legend")
    .children([
        Node::new(row(space::S2)).children([
            marker(delay_ink, false),
            line(ui, "Music delay", text::STRONG, t.fg),
            line(ui, &delay, text::INSTRUMENT, delay_ink),
        ]),
        Node::new(row(space::S1)).children([
            marker(ping_ink, true),
            line(ui, "Ping", text::META.weight(600.0), t.fg),
            line(ui, &ping, text::INSTRUMENT, ping_ink).title(
                if sample.and_then(|s| s.ping).is_some() {
                    "Discord round trip"
                } else {
                    "Show the connected call or open Call Debug in Discord to expose ping."
                },
            ),
        ]),
        Node::new(row(space::S1)).children([
            marker(buffer_ink, false),
            line(ui, "Buffer", text::META.weight(600.0), t.fg),
            line(ui, &buffer, text::INSTRUMENT, buffer_ink).title(
                if sample.and_then(|s| s.buffer).is_some() {
                    "Discord jitter buffer"
                } else {
                    "Open Call Debug in Discord to expose the audio jitter buffer."
                },
            ),
        ]),
    ]);
    let steps = data.steps(now);
    let pings = data.series(now, |s| s.ping);
    let buffers = data.series(now, |s| s.buffer);
    let peak = steps
        .iter()
        .map(|s| s.2)
        .chain(pings.iter().chain(&buffers).map(|p| p.1))
        .max()
        .unwrap_or(0);
    // Leave headroom for the signed adjustment above the highest step.
    let top = (u32::from(peak) * 6).div_ceil(500).max(2) * 100;
    let shape = |s: &str| ui.fonts.shape(s, &text::INSTRUMENT);
    let values = [top, top * 3 / 4, top / 2, top / 4, 0].map(|ms| shape(&ms.to_string()));
    let times = ["-60s", "-45s", "-30s", "-15s", "Now"].map(shape);
    let changes: Vec<_> = steps
        .windows(2)
        .filter_map(|pair| {
            let [(_, end, old), (start, _, new)] = *pair else { return None };
            (end == start && start > 0.0 && old != new).then(|| {
                let change = i32::from(new) - i32::from(old);
                (start, old, new, shape(&format!("{change:+}")))
            })
        })
        .collect();
    let graph = Node::new(Style {
        size: Size { width: auto(), height: length(144.0) },
        ..Style::default()
    })
    .name("voice-graph")
    .access(accesskit::Role::Image, summary)
    .with(Box::new(move |canvas, rect| {
        let left = rect.left + values[0].width + space::S3;
        let right = rect.right - space::S1;
        let bottom = rect.bottom - space::S6;
        let x = |fraction: f32| left + fraction * (right - left);
        let ceiling = rect.top + space::S2;
        let y = |ms: u16| bottom - f32::from(ms) / top as f32 * (bottom - ceiling);
        let ink = |color: sk::Color4f, alpha: f32, width: f32| {
            let mut p = sk::Paint::new(color, None);
            p.set_anti_alias(true).set_alpha_f(color.a * alpha).set_stroke_width(width);
            p
        };
        let major = ink(t.rule, 1.0, 1.0);
        let minor = ink(t.rule, 0.45, 1.0);
        for tick in 0..=12 {
            let at = x(tick as f32 / 12.0);
            canvas.draw_line(
                (at, ceiling),
                (at, bottom),
                if tick % 3 == 0 { &major } else { &minor },
            );
        }
        for (i, value) in values.iter().enumerate() {
            let fraction = i as f32 * 0.25;
            let height = ceiling + fraction * (bottom - ceiling);
            value.draw(canvas, left - space::S3 - value.width, height + space::S1, t.fg_soft);
            canvas.draw_line((left, height), (right, height), &major);
            let time = &times[i];
            time.draw(
                canvas,
                x(fraction) - time.width * fraction,
                rect.bottom - space::S1,
                t.fg_soft,
            );
        }

        let stroke = ink(delay_ink, 1.0, 2.0);
        let wash = ink(delay_ink, 0.075, 1.0);
        for &(start, end, ms) in &steps {
            if ms > 0 {
                canvas.draw_rect(sk::Rect::new(x(start), y(ms), x(end), bottom), &wash);
            }
            canvas.draw_line((x(start), y(ms)), (x(end), y(ms)), &stroke);
        }
        let mut free = right;
        for (at, old, new, label) in changes.iter().rev() {
            let at = x(*at);
            canvas.draw_line((at, y(*old)), (at, y(*new)), &stroke);
            canvas.draw_circle((at, y(*new)), 2.8, &stroke);
            // Prefer the newest correction. Reserve its width before older ones.
            let width = label.width + space::S2;
            let start = (at - width * 0.5).min(right - width).max(left);
            let baseline = y((*old).max(*new)) - space::S2;
            if start + width <= free && baseline >= ceiling + space::S2 {
                label.draw(canvas, start + space::S1, baseline, delay_ink);
                free = start;
            }
        }

        for (samples, color) in [(&buffers, buffer_ink), (&pings, ping_ink)] {
            let trace = ink(color, 0.95, 1.5);
            let mut last = None;
            for &(at, ms, linked) in samples {
                let point = (x(at), y(ms));
                if linked && let Some(prev) = last {
                    canvas.draw_line(prev, point, &trace);
                }
                canvas.draw_circle(point, 2.0, &trace);
                last = Some(point);
            }
        }
        if let Some(ms) = current {
            canvas.draw_circle((right, y(ms)), 6.0, &ink(delay_ink, 0.18, 1.0));
            canvas.draw_circle((right, y(ms)), 3.0, &stroke);
        }
    }));
    let mut parts = vec![legend, graph];
    if !details.is_empty() {
        parts.push(Node::paragraph(details, text::INSTRUMENT, t.fg_soft, Align::Start));
    }
    Node::new(column(space::S3)).name("voice-timing").children(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_starts_at_observation_and_keeps_the_left_edge() {
        let mut data = Timeline::default();
        let mut view = PodView {
            stage: "open".into(),
            voices: Some(Default::default()),
            ..Default::default()
        };
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        data.delay(start, &view);
        data.network(start, Some(37), None);
        data.delay(at(15), &view);
        assert_eq!(data.steps(at(15)), [(0.75, 1.0, 0)]);
        view.voice_delay_ms = 120;
        data.delay(at(30), &view);
        data.network(at(30), None, None);
        data.delay(at(75), &view);
        assert_eq!(data.steps(at(75)), [(0.0, 0.25, 0), (0.25, 1.0, 120)]);
        assert!(data.series(at(75), |s| s.ping).is_empty());
        assert!(data.latest(at(75)).is_none());
        data.delay(at(90), &view);
        assert_eq!(data.steps(at(90)), [(0.0, 1.0, 120)]);
    }

    #[test]
    fn missing_ping_or_playout_marks_listener_estimates() {
        let mut data = Timeline::default();
        let now = Instant::now();
        assert!(!data.has_timing(now, false));
        data.network(now, Some(30), None);
        assert!(data.has_timing(now, false));
        assert!(!data.has_timing(now, true));
        data.network(now, Some(30), Some(21));
        assert!(data.has_timing(now, true));
        assert!(!data.has_timing(now + Duration::from_secs(6), true));
        data.network(now, None, Some(25));
        assert!(!data.has_timing(now, true));
    }

    #[test]
    fn network_lines_break_at_missing_values_and_late_scans() {
        let mut data = Timeline::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        for (second, ping, buffer) in [
            (0, Some(30), Some(40)),
            (3, Some(42), None),
            (6, Some(34), Some(30)),
            (9, None, Some(32)),
            (12, Some(51), Some(40)),
            (20, Some(39), Some(47)),
        ] {
            data.network(at(second), ping, buffer);
        }
        let links = |read| data.series(at(20), read).iter().map(|v| v.2).collect::<Vec<_>>();
        assert_eq!(links(|s| s.ping), [false, true, true, false, false]);
        assert_eq!(links(|s| s.buffer), [false, false, true, true, false]);
        assert_eq!(data.latest(at(20)).and_then(|p| p.ping), Some(39));
        assert!(data.latest(at(26)).is_none());
        assert!(data.series(at(81), |s| s.ping).is_empty());
    }

    #[test]
    fn independent_playback_leaves_a_gap() {
        let mut data = Timeline::default();
        let mut view = PodView {
            stage: "open".into(),
            voices: Some(Default::default()),
            voice_delay_ms: 130,
            ..Default::default()
        };
        let start = Instant::now();
        data.delay(start, &view);
        view.player.follow = "independent".into();
        data.delay(start + Duration::from_secs(15), &view);
        view.player.follow = "following".into();
        data.delay(start + Duration::from_secs(45), &view);
        assert_eq!(data.steps(start + WINDOW), [(0.0, 0.25, 130), (0.75, 1.0, 130)]);
    }
}
