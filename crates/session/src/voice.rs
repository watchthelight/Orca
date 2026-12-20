// <wtl> project: orca | file: crates/session/src/voice.rs | author: watchthelight </wtl>
//! The host orders simultaneous choices and assigns one singer at a time.
use orca_protocol::{ParticipantId, VoiceMode, VoiceSeat, VoiceTiming, Voices};

pub(crate) fn choose(
    turns: &mut Voices,
    who: ParticipantId,
    mode: Option<VoiceMode>,
    ping_ms: Option<u16>,
) -> bool {
    // Older clients may still ask for a pair. Never put them on stage uninvited.
    let mode = mode.map(|m| if m == VoiceMode::Duet { VoiceMode::Listen } else { m });
    if let Some(at) = turns.seats.iter().position(|seat| seat.who == who) {
        let seat = &mut turns.seats[at];
        if mode.is_none_or(|m| seat.mode == m) {
            return std::mem::replace(&mut seat.ping_ms, ping_ms) != ping_ms;
        }
        turns.seats.remove(at);
        if at < usize::from(turns.active) {
            turns.active = 0;
        }
    } else if matches!(mode, None | Some(VoiceMode::Off)) {
        return false;
    }
    if let Some(mode) = mode.filter(|m| *m != VoiceMode::Off) {
        turns.seats.push(VoiceSeat { who, mode, ping_ms });
    }
    select(turns);
    true
}

fn select(turns: &mut Voices) {
    if turns.active != 0 {
        return;
    }
    let seats = &mut turns.seats;
    if let Some(i) = seats.iter().position(|s| s.mode == VoiceMode::Sing) {
        seats[..=i].rotate_right(1);
        turns.active = 1;
    }
}

/// Keep singing until Listen or Off. Give the next track to a waiting singer.
pub(crate) fn advance(turns: &mut Voices) -> bool {
    if turns.active == 0 {
        return false;
    }
    let old = turns.clone();
    turns.seats.rotate_left(usize::from(turns.active));
    turns.active = 0;
    select(turns);
    *turns != old
}

/// A local estimate. Two one-way trips, receiver playout buffer, and a
/// 40 ms allowance for framing and output. A missing ping uses a 40 ms RTT.
pub(crate) fn delay(turns: &Voices, me: ParticipantId, buffer: u16) -> u16 {
    let Some(local) = turns.seats.iter().find(|s| s.who == me) else { return 0 };
    let Some(singer) = turns.seats.first().filter(|_| turns.active == 1) else { return 0 };
    if singer.who == me {
        return 0;
    }
    let rtt = |s: &VoiceSeat| s.ping_ms.unwrap_or(40).min(1000);
    (40 + buffer.min(200) + (rtt(singer) + rtt(local)) / 2).min(400)
}

/// One sample per measured player report, never one per UI or engine tick.
/// The host filters singer reports. Listeners use its filtered result directly.
#[derive(Clone, Debug, Default)]
pub(crate) struct Alignment {
    turn: Option<(orca_protocol::Timeline, ParticipantId)>,
    source: Lead,
    from_host: Option<(u64, i16)>,
    group: Option<(u64, VoiceTiming)>,
    members: Vec<ParticipantId>,
    reports: std::collections::HashMap<ParticipantId, Confirmation>,
}

#[derive(Clone, Copy, Debug)]
struct Confirmation {
    at: u64,
    since: Option<u64>,
    error: i32,
    output: u16,
}

const CONFIRM_US: u64 = 3_000_000;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Output {
    at: u64,
    singer: u16,
    listener: i16,
}

impl Output {
    pub(crate) fn new(at: u64, singer: u16, listener: i16) -> Self {
        Self { at, singer: singer.min(200), listener: listener.clamp(-200, 200) }
    }

    pub(crate) fn fresh(self, now: u64) -> Self {
        if now.saturating_sub(self.at) > 9_000_000 { Self::default() } else { self }
    }
}

const FRESH_US: u64 = 5_000_000;

#[derive(Clone, Debug, Default)]
struct Lead {
    samples: std::collections::VecDeque<(u64, i16)>,
}

impl Lead {
    fn add(&mut self, now: u64, ms: i16) {
        if self.samples.back().is_some_and(|&(at, _)| now.saturating_sub(at) < 750_000) {
            return;
        }
        if self.samples.len() == 3 {
            self.samples.pop_front();
        }
        self.samples.push_back((now, ms));
    }

    fn stable(&self, now: u64) -> Option<i16> {
        if self.samples.len() < 3 || now.saturating_sub(self.samples[0].0) > FRESH_US {
            return None;
        }
        let mut values = [self.samples[0].1, self.samples[1].1, self.samples[2].1];
        values.sort_unstable();
        // Require two reports within a seek's useful resolution.
        (values[1].abs_diff(values[0]).min(values[2].abs_diff(values[1])) <= 20)
            .then_some(values[1])
    }
}

fn usable(t: orca_protocol::Timeline, s: &orca_protocol::PeerStatus) -> bool {
    s.generation == t.generation
        && s.follow == orca_protocol::FollowMode::Following
        && s.player == orca_protocol::PlayerState::Playing
        && s.lock == orca_protocol::LockState::Locked
        && s.position_at.is_some_and(|at| at >= t.at)
        && s.uncertainty_us.is_none_or(|us| us <= 40_000)
        && s.error_ms.is_some_and(|ms| ms.unsigned_abs() <= 120)
}

impl Alignment {
    pub(crate) fn track(&mut self, timeline: Option<orca_protocol::Timeline>, turns: &Voices) {
        let turn = timeline
            .filter(|t| t.state == orca_protocol::PlayState::Playing && turns.active == 1)
            .and_then(|t| turns.seats.first().map(|s| (t, s.who)));
        if self.turn != turn {
            *self = Self { turn, ..Self::default() };
        }
        if turn.is_some() && !self.members.iter().copied().eq(turns.seats.iter().map(|s| s.who)) {
            self.members = turns.seats.iter().map(|s| s.who).collect();
            self.group = None;
            self.reports.clear();
        }
    }

    pub(crate) fn local(
        &self,
        who: ParticipantId,
        status: &orca_protocol::PeerStatus,
        output: Output,
        delay: u16,
        target: u16,
    ) -> Option<VoiceTiming> {
        let (timeline, singer) = self.turn?;
        if !self.members.contains(&who) {
            return None;
        }
        let singing = singer == who;
        let synced = singing == (delay == 0)
            && delay.abs_diff(target) < 25
            && usable(timeline, status)
            && (singing
                || status.error_ms.is_some_and(|e| {
                    (e + i32::from(target) - i32::from(delay)).unsigned_abs() <= 40
                }));
        Some(VoiceTiming { output_ms: if singing { output.singer } else { 0 }, synced })
    }

    pub(crate) fn aggregate(&self, now: u64) -> Option<VoiceTiming> {
        let (_, singer) = self.turn?;
        let fresh = |id| self.reports.get(&id).filter(|r| now.saturating_sub(r.at) <= CONFIRM_US);
        let output_ms = fresh(singer).map_or(0, |r| r.output);
        // A stable singer lead has already been subtracted from listener targets.
        // Compare the remaining error across the group, including the ideal zero.
        let lead = i32::from(self.lead(now).unwrap_or_default());
        let (mut low, mut high) = (0, 0);
        let synced = self.members.len() >= 2
            && self.members.iter().all(|id| {
                fresh(*id).is_some_and(|r| {
                    let gap = r.error - if singer == *id { lead } else { 0 };
                    low = low.min(gap);
                    high = high.max(gap);
                    high - low <= 40
                        && r.since.is_some_and(|start| r.at.saturating_sub(start) >= 750_000)
                })
            });
        Some(VoiceTiming { output_ms, synced })
    }

    pub(crate) fn received(&self, now: u64) -> Option<VoiceTiming> {
        self.group.filter(|(at, _)| now.saturating_sub(*at) <= CONFIRM_US).map(|(_, t)| t)
    }

    pub(crate) fn observe(
        &mut self,
        now: u64,
        who: ParticipantId,
        status: &orca_protocol::PeerStatus,
    ) {
        let Some((timeline, singer)) = self.turn else { return };
        if self.members.contains(&who) {
            if let Some(info) = status
                .voice_timing
                .filter(|t| t.output_ms <= 200 && status.generation == timeline.generation)
            {
                let since = (info.synced && usable(timeline, status)).then(|| {
                    self.reports
                        .get(&who)
                        .filter(|r| {
                            now.saturating_sub(r.at) <= CONFIRM_US && r.output == info.output_ms
                        })
                        .and_then(|r| r.since)
                        .unwrap_or(now)
                });
                self.reports.insert(
                    who,
                    Confirmation {
                        at: now,
                        since,
                        error: status.error_ms.unwrap_or_default().clamp(-120, 120),
                        output: info.output_ms,
                    },
                );
            } else {
                self.reports.remove(&who);
            }
        }
        if singer != who {
            return;
        }
        if status.generation != timeline.generation
            || status.follow != orca_protocol::FollowMode::Following
            || status.player != orca_protocol::PlayerState::Playing
            || status.lock != orca_protocol::LockState::Locked
            // A wide round trip alone does not imply a bad clock. Reject
            // uncertainty beyond the full correction range.
            || status.uncertainty_us.is_some_and(|us| us > 120_000)
            || status.position_at.is_none_or(|at| at < timeline.at)
        {
            return;
        }
        if let Some(ms) = status.error_ms.filter(|ms| ms.unsigned_abs() <= 120) {
            self.source.add(now, ms as i16);
        }
    }

    pub(crate) fn receive(&mut self, now: u64, status: &orca_protocol::PeerStatus) {
        if !self.turn.is_some_and(|(t, _)| t.generation == status.generation) {
            return;
        }
        self.group = status.voice_timing.filter(|t| t.output_ms <= 200).map(|info| (now, info));
        if let Some(ms) = status.singer_lead_ms.filter(|ms| ms.unsigned_abs() <= 120) {
            self.from_host = Some((now, ms));
        }
    }

    pub(crate) fn lead(&self, now: u64) -> Option<i16> {
        self.turn?;
        if let Some((at, ms)) = self.from_host
            && now.saturating_sub(at) <= FRESH_US
        {
            return Some(ms);
        }
        self.source.stable(now)
    }

    pub(crate) fn adjust(&self, now: u64, delay: u16, output: Output) -> u16 {
        if delay == 0 {
            return 0;
        }
        // A singer already ahead needs less delay. Keep zero reserved for
        // releasing the follower when the local listener starts singing.
        let singer = self.received(now).or_else(|| self.aggregate(now)).map_or(0, |t| t.output_ms);
        let delta = singer as i16 + output.listener - self.lead(now).unwrap_or_default();
        delay.saturating_add_signed(delta).clamp(25, 400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orca_protocol::{Validate, VoiceMode::*};

    fn playing() -> orca_protocol::Timeline {
        orca_protocol::Timeline {
            generation: 2,
            item: Some(orca_protocol::ItemId::from_u128(3)),
            state: orca_protocol::PlayState::Playing,
            position_ms: 0,
            at: 1_000_000,
        }
    }

    fn report(error_ms: i32) -> orca_protocol::PeerStatus {
        orca_protocol::PeerStatus {
            seq: 1,
            generation: 2,
            follow: orca_protocol::FollowMode::Following,
            player: orca_protocol::PlayerState::Playing,
            position_ms: Some(1000),
            position_at: Some(2_000_000),
            error_ms: Some(error_ms),
            lock: orca_protocol::LockState::Locked,
            corrections: 0,
            offset_us: None,
            uncertainty_us: None,
            rtt_us: None,
            drift_ppb: None,
            singer_lead_ms: None,
            voice_timing: None,
            utc_anchor: None,
        }
    }

    #[test]
    fn only_the_active_singer_contributes_and_a_new_turn_clears_history() {
        let [a, b, ..] = ParticipantId::ALL;
        let mut v = Voices::default();
        choose(&mut v, a, Some(Sing), None);
        choose(&mut v, b, Some(Sing), None);
        let mut timing = Alignment::default();
        timing.track(Some(playing()), &v);
        for (i, lead) in [60, -110, 62].into_iter().enumerate() {
            timing.observe((2 + i as u64) * 1_000_000, a, &report(lead));
        }
        assert_eq!(timing.lead(4_000_000), Some(60));
        for i in 2..=4 {
            timing.observe(i * 1_000_000, b, &report(-10));
        }
        assert_eq!(timing.adjust(4_000_000, 150, Output::default()), 90);
        assert_eq!(timing.adjust(4_000_000, 0, Output::default()), 0);
        assert_eq!(timing.lead(8_000_000), None);
        advance(&mut v);
        timing.track(Some(playing()), &v);
        assert_eq!(timing.lead(4_000_000), None);
    }

    #[test]
    fn reject_unstable_or_unrelated_reports_and_bound_host_timing() {
        let mut v = Voices::default();
        let mut timing = Alignment::default();
        let a = ParticipantId::HOST;
        choose(&mut v, a, Some(Sing), None);
        timing.track(Some(playing()), &v);
        let mut bad = [report(55); 6];
        bad[0].generation = 1;
        bad[1].lock = orca_protocol::LockState::Stabilizing;
        bad[2].player = orca_protocol::PlayerState::Paused;
        bad[3].position_at = Some(999_999);
        bad[4].uncertainty_us = Some(121_000);
        bad[5].follow = orca_protocol::FollowMode::Independent;
        for (i, s) in bad.iter().enumerate() {
            timing.observe((i as u64 + 2) * 1_000_000, a, s);
        }
        assert!(timing.source.samples.is_empty());
        for i in 0..10 {
            timing.observe(8_000_000 + i, a, &report(75));
        }
        assert_eq!(timing.lead(8_000_010), None);
        let mut status = report(0);
        status.singer_lead_ms = Some(i16::MIN);
        assert!(status.validate().is_err());
        timing.receive(9_000_000, &status);
        assert_eq!(timing.lead(9_000_000), None);
        status.singer_lead_ms = Some(-90);
        timing.receive(10_000_000, &status);
        assert_eq!(timing.adjust(11_000_000, 350, Output::default()), 400);
        assert_eq!(timing.adjust(16_000_000, 350, Output::default()), 350);
        timing.track(Some(orca_protocol::Timeline { at: 12_000_000, ..playing() }), &v);
        assert_eq!(timing.lead(12_000_000), None);
    }

    #[test]
    fn confirmations_require_fresh_matching_reports_and_reset_with_the_turn() {
        let [a, b, ..] = ParticipantId::ALL;
        let mut v = Voices::default();
        choose(&mut v, a, Some(Sing), None);
        choose(&mut v, b, Some(Listen), None);
        let mut timing = Alignment::default();
        timing.track(Some(playing()), &v);
        let mut s = report(0);
        s.voice_timing = Some(VoiceTiming { output_ms: 201, synced: true });
        assert!(s.validate().is_err());
        for i in 2..=3 {
            for (id, delay) in [(a, 0), (b, 160)] {
                s.voice_timing = timing.local(id, &s, Output::new(0, 125, 0), delay, delay);
                timing.observe(i * 1_000_000, id, &s);
            }
            assert_eq!(timing.aggregate(i * 1_000_000).expect("timing").synced, i == 3);
        }
        assert_eq!(timing.adjust(3_000_000, 160, Output::new(0, 0, -125)), 160);
        assert_eq!(timing.adjust(3_000_000, 160, Output::new(0, 0, 125)), 400);
        assert_eq!(timing.adjust(3_000_000, 0, Output::new(0, 0, 125)), 0);
        assert_eq!(timing.aggregate(7_000_000), Some(VoiceTiming::default()));
        s.error_ms = Some(-41);
        timing.observe(4_000_000, b, &s);
        assert!(!timing.aggregate(4_000_000).expect("timing").synced);
        choose(&mut v, a, Some(Listen), None);
        choose(&mut v, b, Some(Sing), None);
        timing.track(Some(playing()), &v);
        assert_eq!(timing.aggregate(4_000_000), Some(VoiceTiming::default()));
    }

    #[test]
    fn legacy_requests_listen_without_stealing_or_blocking_a_turn() {
        let [a, b, c, d, ..] = ParticipantId::ALL;
        let mut v = Voices::default();
        let active =
            |v: &Voices| v.seats.iter().take(v.active.into()).map(|s| s.who).collect::<Vec<_>>();
        choose(&mut v, a, Some(Duet), Some(30));
        assert_eq!(v.active, 0);
        choose(&mut v, b, Some(Sing), Some(60));
        choose(&mut v, c, Some(Duet), Some(20));
        choose(&mut v, d, Some(Sing), None);
        assert_eq!(active(&v), [b]);
        assert_eq!(delay(&v, b, 40), 0);
        assert_eq!(delay(&v, a, 40), 125);
        assert!(!choose(&mut v, b, Some(Sing), Some(60)));
        assert!(advance(&mut v));
        assert_eq!(active(&v), [d]);
        assert_eq!(delay(&v, b, 40), 130);
        assert_eq!(delay(&v, c, 40), 110);
        choose(&mut v, c, Some(Off), None);
        assert_eq!(active(&v), [d]);
        assert!(!choose(&mut v, c, None, Some(80)));
        assert_eq!(delay(&v, c, 40), 0);
        advance(&mut v);
        assert_eq!(active(&v), [b]);
        choose(&mut v, b, Some(Listen), Some(30));
        assert_eq!(active(&v), [d]);
        assert!(v.validate().is_ok());
        v.seats.push(v.seats[0]);
        assert!(v.validate().is_err());
    }
}
