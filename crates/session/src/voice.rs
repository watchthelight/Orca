// <wtl> project: orca | file: crates/session/src/voice.rs | author: watchthelight </wtl>
//! The host orders simultaneous choices and assigns one singer at a time.
use orca_protocol::{ParticipantId, VoiceCheck, VoiceMode, VoiceSeat, VoiceTiming, Voices};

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
    40 + buffer.min(2000) + (rtt(singer) + rtt(local)).div_ceil(2)
}

/// One sample per measured player report, never one per UI or engine tick.
/// The host filters singer reports. Listeners use its filtered result directly.
#[derive(Clone, Debug, Default)]
pub(crate) struct Alignment {
    turn: Option<(orca_protocol::Timeline, ParticipantId)>,
    source: Lead,
    from_host: Option<(u64, i16)>,
    group: Option<(u64, VoiceTiming)>,
    turns: Voices,
    reports: std::collections::HashMap<ParticipantId, Confirmation>,
}

#[derive(Clone, Copy, Debug)]
struct Confirmation {
    at: u64,
    since: Option<(u64, u32)>,
    position_ms: u32,
    position_at: u64,
    check: Option<VoiceCheck>,
    error: i32,
    output: u16,
}

const CONFIRM_US: u64 = 3_000_000;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Output {
    at: u64,
    singer: u16,
    listener: i16,
    pub(crate) sampled: bool,
    pub(crate) ping: Option<u16>,
    pub(crate) singer_ready: bool,
    pub(crate) listener_ready: bool,
}

impl Output {
    pub(crate) fn new(at: u64, singer: u16, listener: i16) -> Self {
        Self { at, singer: singer.min(200), listener: listener.clamp(-200, 200), ..Self::default() }
    }

    pub(crate) fn buffer(self, now: u64, ms: u16) -> u16 {
        if self.sampled && now.saturating_sub(self.at) > 9_000_000 { 40 } else { ms }
    }

    pub(crate) fn fresh(self, now: u64) -> Self {
        match now.saturating_sub(self.at) {
            0..=FRESH_US => self,
            5_000_001..=9_000_000 => Self { ping: None, ..self },
            _ => Self::default(),
        }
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
        && s.position_ms.is_some()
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
        if turn.is_some() && self.turns != *turns {
            if !self.turns.seats.iter().map(|s| s.who).eq(turns.seats.iter().map(|s| s.who)) {
                self.reports.clear();
                self.group = None;
            } else {
                // Updating a ping must not drop the singer's route or manual
                // offset for one status interval and trigger two opposite seeks.
                if let Some((_, t)) = &mut self.group {
                    t.synced = false;
                }
                for r in self.reports.values_mut() {
                    if let Some(c) = &mut r.check {
                        c.complete = false;
                    }
                }
            }
            self.turns.clone_from(turns);
        }
    }

    pub(crate) fn local(
        &self,
        who: ParticipantId,
        status: &orca_protocol::PeerStatus,
        output: Output,
        follower: &crate::follow::Follower,
        target: u16,
        buffer: u16,
    ) -> Option<VoiceTiming> {
        let (timeline, singer) = self.turn?;
        let seat = self.turns.seats.iter().find(|s| s.who == who)?;
        let singing = singer == who;
        let delay = follower.voice_delay_ms();
        let synced = singing == (delay == 0)
            && delay.abs_diff(target) < 25
            && usable(timeline, status)
            && (singing
                || status.error_ms.is_some_and(|e| {
                    (e + i32::from(target) - i32::from(delay)).unsigned_abs() <= 40
                }));
        let check = VoiceCheck {
            singer,
            manual_ms: follower.tuning().offset_ms as i16,
            applied_ms: delay,
            receiver_ms: if singing { 0 } else { buffer as i16 + output.listener },
            complete: output.ping.is_some()
                && output.ping == seat.ping_ms
                && if singing { output.singer_ready } else { output.listener_ready },
        };
        Some(VoiceTiming {
            output_ms: if singing { output.singer } else { 0 },
            synced,
            check: Some(check),
        })
    }

    pub(crate) fn aggregate(&self, now: u64) -> Option<VoiceTiming> {
        let (_, singer) = self.turn?;
        let fresh = |id| self.reports.get(&id).filter(|r| now.saturating_sub(r.at) <= CONFIRM_US);
        let output_ms = fresh(singer).map_or(0, |r| r.output);
        let manual_ms = fresh(singer).and_then(|r| r.check).map_or(0, |c| c.manual_ms);
        let lead = i32::from(self.lead(now).unwrap_or_default());
        let (mut low, mut high) = (0, 0);
        let mut complete = self.lead(now).is_some();
        let synced = self.turns.seats.len() >= 2
            && self.turns.seats.iter().all(|seat| {
                let id = seat.who;
                let Some(r) = fresh(id) else { return false };
                let Some(c) = r.check else { return false };
                complete &= c.complete && seat.ping_ms.is_some();
                // Rebuild the listener's requested offset here, using the latest
                // singer reading. Never confirm an adjustment still in cooldown.
                let gap = if id == singer {
                    r.error - lead
                } else {
                    let path = delay(&self.turns, id, 0);
                    let requested = i32::from(path)
                        + i32::from(c.receiver_ms)
                        + i32::from(output_ms)
                        + i32::from(manual_ms)
                        - lead;
                    let pending = requested - i32::from(c.applied_ms);
                    if pending.unsigned_abs() >= 25 {
                        return false;
                    }
                    r.error + pending
                };
                low = low.min(gap);
                high = high.max(gap);
                high - low <= 40
                    && now.saturating_sub(r.position_at) <= FRESH_US
                    && r.since.is_some_and(|(start, first)| {
                        r.at.saturating_sub(start) >= 750_000 && r.position_ms > first
                    })
            });
        let check = VoiceCheck {
            singer,
            manual_ms,
            applied_ms: 0,
            receiver_ms: 0,
            complete: synced && complete,
        };
        Some(VoiceTiming { output_ms, synced, check: Some(check) })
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
        if self.turns.seats.iter().any(|seat| seat.who == who) {
            if let Some(info) = status.voice_timing.filter(|t| {
                t.output_ms <= 200
                    && status.generation == timeline.generation
                    && t.check.is_none_or(|c| c.singer == singer)
            }) {
                let position_at = status.position_at.unwrap_or_default();
                let position_ms = status.position_ms.unwrap_or_default();
                let since = info
                    .check
                    .filter(|c| {
                        if !info.synced
                            || !usable(timeline, status)
                            || (who == singer) != (c.applied_ms == 0)
                            || position_at > now.saturating_add(40_000)
                            || now.saturating_sub(position_at) > FRESH_US
                        {
                            return false;
                        }
                        // Position and timeline are in the host clock. Two integer
                        // projections can differ by one millisecond of truncation.
                        let elapsed = (position_at - timeline.at) / 1000;
                        let drift = i128::from(position_ms)
                            - i128::from(timeline.position_ms)
                            - i128::from(elapsed)
                            + i128::from(c.manual_ms)
                            + i128::from(c.applied_ms);
                        (drift - i128::from(status.error_ms.unwrap_or_default())).abs() <= 1
                    })
                    .map(|c| {
                        self.reports
                            .get(&who)
                            .filter(|r| {
                                now.saturating_sub(r.at) <= CONFIRM_US
                                    && r.position_ms <= position_ms
                                    && r.output == info.output_ms
                                    && r.check.is_some_and(|old| {
                                        old.manual_ms == c.manual_ms
                                            && old.applied_ms == c.applied_ms
                                    })
                            })
                            .and_then(|r| r.since)
                            .unwrap_or((now, position_ms))
                    });
                self.reports.insert(
                    who,
                    Confirmation {
                        at: now,
                        since,
                        position_ms,
                        position_at,
                        check: info.check,
                        error: status.error_ms.unwrap_or_default().clamp(-120, 120),
                        output: info.output_ms,
                    },
                );
            } else {
                self.reports.remove(&who);
            }
        }
        self.observe_lead(now, now, who, status);
    }

    pub(crate) fn observe_lead(
        &mut self,
        now: u64,
        host_now: u64,
        who: ParticipantId,
        status: &orca_protocol::PeerStatus,
    ) {
        let Some((timeline, singer)) = self.turn else { return };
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
            || status.position_at.is_none_or(|at| at < timeline.at
                || host_now.saturating_sub(at) > FRESH_US || at > host_now.saturating_add(120_000))
            || status.position_ms.is_none()
            || status.voice_timing.and_then(|t| t.check).is_some_and(|c| c.singer != singer || c.applied_ms != 0)
        {
            return;
        }
        if let Some(ms) = status.error_ms.filter(|ms| ms.unsigned_abs() <= 120) {
            self.source.add(now, ms as i16);
        }
    }

    pub(crate) fn receive(&mut self, now: u64, status: &orca_protocol::PeerStatus) {
        let Some((_, singer)) = self.turn.filter(|(t, _)| t.generation == status.generation) else {
            return;
        };
        self.group = status
            .voice_timing
            .filter(|t| {
                t.output_ms <= 200
                    && t.check.is_none_or(|c| {
                        c.singer == singer && c.applied_ms == 0 && c.receiver_ms == 0
                    })
            })
            .map(|info| (now, info));
        // A missing update must not trigger a seek to zero lead followed
        // by the reverse seek a second later. Never renew the sample's age.
        if let Some(ms) = status.singer_lead_ms.filter(|ms| ms.unsigned_abs() <= 120)
            && (status.voice_timing.is_none() || self.group.is_some())
        {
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
        let singer = self.received(now).or_else(|| self.aggregate(now)).unwrap_or_default();
        let manual = singer.check.map_or(0, |c| c.manual_ms);
        let requested = i32::from(delay)
            + i32::from(singer.output_ms)
            + i32::from(manual)
            + i32::from(output.listener)
            - i32::from(self.lead(now).unwrap_or_default());
        requested.clamp(25, 2000) as u16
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
        assert_eq!(timing.adjust(11_000_000, 350, Output::default()), 440);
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
        s.voice_timing = Some(VoiceTiming { output_ms: 201, synced: true, check: None });
        assert!(s.validate().is_err());
        for i in 2..=3 {
            for (id, delay) in [(a, 0), (b, 245)] {
                let mut follower = crate::follow::Follower::new(Default::default());
                follower.set_voice_delay(0, delay);
                s.position_at = Some(i * 1_000_000);
                s.position_ms = Some(((i - 1) * 1000) as u32 - u32::from(delay));
                s.voice_timing = timing.local(id, &s, Output::new(0, 125, 0), &follower, delay, 40);
                timing.observe(i * 1_000_000, id, &s);
            }
            assert_eq!(timing.aggregate(i * 1_000_000).expect("timing").synced, i == 3);
        }
        assert_eq!(timing.adjust(3_000_000, 160, Output::new(0, 0, -125)), 160);
        assert_eq!(timing.adjust(3_000_000, 160, Output::new(0, 0, 125)), 410);
        assert_eq!(timing.adjust(3_000_000, 0, Output::new(0, 0, 125)), 0);
        assert!(!timing.aggregate(7_000_000).expect("timing").synced);
        s.error_ms = Some(-41);
        timing.observe(4_000_000, b, &s);
        assert!(!timing.aggregate(4_000_000).expect("timing").synced);
        choose(&mut v, a, Some(Listen), None);
        choose(&mut v, b, Some(Sing), None);
        timing.track(Some(playing()), &v);
        assert!(!timing.aggregate(4_000_000).expect("timing").synced);
    }

    #[test]
    fn repeated_positions_wrong_offsets_and_stale_readings_cannot_confirm() {
        let [a, b, ..] = ParticipantId::ALL;
        let mut v = Voices::default();
        choose(&mut v, a, Some(Sing), Some(31));
        choose(&mut v, b, Some(Listen), Some(50));
        assert_eq!(delay(&v, b, 40), 121);
        let mut timing = Alignment::default();
        timing.track(Some(playing()), &v);
        let sample = |timing: &mut Alignment, second, measured, applied, actual| {
            for who in [a, b] {
                let mut s = report(0);
                s.position_at = Some(measured * 1_000_000);
                s.position_ms =
                    Some(((measured - 1) * 1000) as u32 - if who == a { 0 } else { actual });
                let check = VoiceCheck {
                    singer: a,
                    manual_ms: 0,
                    applied_ms: if who == a { 0 } else { applied },
                    receiver_ms: if who == a { 0 } else { 40 },
                    complete: true,
                };
                s.voice_timing =
                    Some(VoiceTiming { output_ms: 0, synced: true, check: Some(check) });
                timing.observe(second * 1_000_000, who, &s);
            }
            timing.aggregate(second * 1_000_000).expect("timing").synced
        };
        assert!(!sample(&mut timing, 2u64, 2u64, 121, 121));
        assert!(!sample(&mut timing, 3, 2, 121, 121));
        assert!(sample(&mut timing, 4, 4, 121, 121));
        assert!(!sample(&mut timing, 5, 5, 121, 0));
        assert!(!sample(&mut timing, 6, 6, 321, 321));
        assert!(!sample(&mut timing, 7, 7, 321, 321));
        assert!(!sample(&mut timing, 8, 2, 121, 121));
        assert!(!sample(&mut timing, 9, 10, 121, 121));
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
