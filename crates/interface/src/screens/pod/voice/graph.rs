// <wtl> project: orca | file: crates/interface/src/screens/pod/voice/graph.rs | author: watchthelight </wtl>
//! Follower changes are steps. Discord readings are individual samples.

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
    pings: VecDeque<(Instant, u16)>,
    latest: Option<Option<u16>>,
}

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
        while self.pings.front().is_some_and(|&(at, _)| now.duration_since(at) > WINDOW) {
            self.pings.pop_front();
        }
    }

    pub fn ping(&mut self, now: Instant, ms: Option<u16>) {
        self.latest = Some(ms);
        if let Some(ms) = ms {
            self.pings.push_back((now, ms));
            if self.pings.len() > 64 {
                self.pings.pop_front();
            }
        }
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
    let ping_ink = tint(ui, "duet");
    let current = data.changes.back().and_then(|&(_, v)| v);
    let delay = match current {
        Some(0) => "0 ms".into(),
        Some(ms) => format!("+{ms} ms"),
        None => "Off".into(),
    };
    let ping = match data.latest {
        Some(Some(ms)) => format!("{ms} ms"),
        Some(None) => "N/A".into(),
        None => "...".into(),
    };
    let summary = format!("Music delay {delay}, Discord ping {ping}, last 60 seconds");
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
            line(ui, &ping, text::INSTRUMENT, ping_ink),
        ]),
    ]);
    let steps = data.steps(now);
    let pings: Vec<_> = data.pings.iter().map(|&(at, ms)| (position(now, at), ms)).collect();
    let peak = steps.iter().map(|s| s.2).chain(pings.iter().map(|p| p.1)).max().unwrap_or(0);
    let top = peak.max(200).div_ceil(200) * 200;
    let shape = |s: &str| ui.fonts.shape(s, &text::INSTRUMENT);
    let values = [top, top / 2, 0].map(|ms| shape(&ms.to_string()));
    let times = ["-60s", "-30s", "Now"].map(shape);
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
        let y = |ms: u16| bottom - f32::from(ms) / f32::from(top) * (bottom - rect.top - space::S2);
        let mut rule = sk::Paint::new(t.rule, None);
        rule.set_stroke_width(1.0);
        for (i, value) in values.iter().enumerate() {
            let fraction = i as f32 * 0.5;
            let height = y(top - i as u16 * (top / 2));
            value.draw(canvas, left - space::S3 - value.width, height + space::S1, t.fg_soft);
            canvas.draw_line((left, height), (right, height), &rule);
            let time = &times[i];
            time.draw(
                canvas,
                x(fraction) - time.width * fraction,
                rect.bottom - space::S1,
                t.fg_soft,
            );
        }
        let mut stroke = sk::Paint::new(delay_ink, None);
        stroke.set_anti_alias(true).set_stroke_width(2.0);
        let mut last = None;
        for &(start, end, ms) in &steps {
            if let Some((until, prev)) = last
                && until == start
            {
                canvas.draw_line((x(start), y(prev)), (x(start), y(ms)), &stroke);
            }
            canvas.draw_line((x(start), y(ms)), (x(end), y(ms)), &stroke);
            last = Some((end, ms));
        }
        if let Some(ms) = current {
            canvas.draw_circle((right, y(ms)), 3.5, &stroke);
        }
        let mut dot = sk::Paint::new(ping_ink, None);
        dot.set_anti_alias(true);
        for &(at, ms) in &pings {
            canvas.draw_circle((x(at), y(ms)), 2.0, &dot);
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
        data.ping(start, Some(37));
        data.delay(at(15), &view);
        assert_eq!(data.steps(at(15)), [(0.75, 1.0, 0)]);
        view.voice_delay_ms = 120;
        data.delay(at(30), &view);
        data.ping(at(30), None);
        data.delay(at(75), &view);
        assert_eq!(data.steps(at(75)), [(0.0, 0.25, 0), (0.25, 1.0, 120)]);
        assert!(data.pings.is_empty());
        assert_eq!(data.latest, Some(None));
        data.delay(at(90), &view);
        assert_eq!(data.steps(at(90)), [(0.0, 1.0, 120)]);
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
