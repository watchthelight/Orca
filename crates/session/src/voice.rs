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

#[cfg(test)]
mod tests {
    use super::*;
    use orca_protocol::{Validate, VoiceMode::*};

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
