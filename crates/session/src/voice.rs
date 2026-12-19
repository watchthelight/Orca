// <wtl> project: orca | file: crates/session/src/voice.rs | author: watchthelight </wtl>
//! The host orders simultaneous choices. An unmatched duet waits without blocking solos.
use orca_protocol::{ParticipantId, VoiceMode, VoiceSeat, Voices};

pub(crate) fn choose(
    turns: &mut Voices,
    who: ParticipantId,
    mode: Option<VoiceMode>,
    ping_ms: Option<u16>,
) -> bool {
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
    for i in 0..seats.len() {
        match seats[i].mode {
            VoiceMode::Sing => {
                seats[..=i].rotate_right(1);
                turns.active = 1;
                return;
            }
            VoiceMode::Duet => {
                if let Some(j) = (i + 1..seats.len()).find(|j| seats[*j].mode == VoiceMode::Duet) {
                    seats[..=i].rotate_right(1);
                    seats[1..=j].rotate_right(1);
                    turns.active = 2;
                    return;
                }
            }
            _ => {}
        }
    }
}

/// Keep singing until Listen or Off. Give a waiting solo or pair the next track.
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
/// In a duet use the midpoint of the two singers' estimates.
pub(crate) fn delay(turns: &Voices, me: ParticipantId, buffer: u16) -> u16 {
    let Some(local) = turns.seats.iter().find(|s| s.who == me) else { return 0 };
    let singers = &turns.seats[..usize::from(turns.active)];
    if singers.is_empty() || singers.iter().any(|s| s.who == me) {
        return 0;
    }
    let rtt = |s: &VoiceSeat| s.ping_ms.unwrap_or(40).min(1000);
    let remote = singers.iter().map(rtt).sum::<u16>() / u16::from(turns.active);
    (40 + buffer.min(200) + (remote + rtt(local)) / 2).min(400)
}

/// One sample per measured player report, never one per UI or engine tick.
/// Only the host combines singers. Listeners use its filtered result directly.
#[derive(Clone, Debug, Default)]
pub(crate) struct Alignment {
    turn: Option<(orca_protocol::Timeline, [Option<ParticipantId>; 2])>,
    sources: [Lead; 2],
    from_host: Option<(u64, i16)>,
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

impl Alignment {
    pub(crate) fn track(&mut self, timeline: Option<orca_protocol::Timeline>, turns: &Voices) {
        let turn = timeline
            .filter(|t| t.state == orca_protocol::PlayState::Playing && turns.active > 0)
            .map(|t| {
                let mut singers = turns.seats.iter().take(usize::from(turns.active)).map(|s| s.who);
                (t, [singers.next(), singers.next()])
            });
        if self.turn != turn {
            *self = Self { turn, ..Self::default() };
        }
    }

    pub(crate) fn observe(
        &mut self,
        now: u64,
        who: ParticipantId,
        status: &orca_protocol::PeerStatus,
    ) {
        let Some((timeline, singers)) = self.turn else { return };
        let Some(i) = singers.iter().position(|s| *s == Some(who)) else { return };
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
            self.sources[i].add(now, ms as i16);
        }
    }

    pub(crate) fn receive(&mut self, now: u64, status: &orca_protocol::PeerStatus) {
        if self.turn.is_some_and(|(t, _)| t.generation == status.generation)
            && let Some(ms) = status.singer_lead_ms.filter(|ms| ms.unsigned_abs() <= 120)
        {
            self.from_host = Some((now, ms));
        }
    }

    pub(crate) fn lead(&self, now: u64) -> Option<i16> {
        let (_, singers) = self.turn?;
        if let Some((at, ms)) = self.from_host
            && now.saturating_sub(at) <= FRESH_US
        {
            return Some(ms);
        }
        let first = self.sources[0].stable(now)?;
        if singers[1].is_some() {
            Some(i16::midpoint(first, self.sources[1].stable(now)?))
        } else {
            Some(first)
        }
    }

    pub(crate) fn adjust(&self, now: u64, delay: u16) -> u16 {
        if delay == 0 {
            return 0;
        }
        // A singer already ahead needs less delay. Keep zero reserved for
        // releasing the follower when the local listener starts singing.
        delay.saturating_add_signed(-self.lead(now).unwrap_or_default()).clamp(25, 400)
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
        }
    }

    #[test]
    fn duet_uses_both_clocks_and_forgets_the_old_turn() {
        let [a, b, ..] = ParticipantId::ALL;
        let mut v = Voices::default();
        choose(&mut v, a, Some(Duet), None);
        choose(&mut v, b, Some(Duet), None);
        let mut timing = Alignment::default();
        timing.track(Some(playing()), &v);
        for (i, lead) in [60, -110, 62].into_iter().enumerate() {
            timing.observe((2 + i as u64) * 1_000_000, a, &report(lead));
        }
        assert_eq!(timing.lead(4_000_000), None);
        for i in 2..=4 {
            timing.observe(i * 1_000_000, b, &report(-10));
        }
        assert_eq!(timing.adjust(4_000_000, 150), 125);
        assert_eq!(timing.adjust(4_000_000, 0), 0);
        assert_eq!(timing.lead(8_000_000), None);
        choose(&mut v, b, Some(Sing), None);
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
        assert!(timing.sources[0].samples.is_empty());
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
        assert_eq!(timing.adjust(11_000_000, 350), 400);
        assert_eq!(timing.adjust(16_000_000, 350), 350);
        timing.track(Some(orca_protocol::Timeline { at: 12_000_000, ..playing() }), &v);
        assert_eq!(timing.lead(12_000_000), None);
    }

    #[test]
    fn solos_and_pairs_take_turns_without_stealing_or_blocking() {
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
        assert_eq!(active(&v), [a, c]);
        assert_eq!(delay(&v, b, 40), 122);
        assert_eq!(delay(&v, c, 40), 0);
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
