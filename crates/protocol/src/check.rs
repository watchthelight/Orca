// <wtl> project: orca | file: crates/protocol/src/check.rs | author: watchthelight </wtl>
//! The queue check: a short hash both sides compute over the order of the queue.
//!
//! The host puts it on every event. The guest applies the event to its own copy and compares.
//! A difference means the copies have drifted apart, and the guest asks for a snapshot. This is
//! a guard against defects, not against an attacker: the host is the authority anyway.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ids::ItemId;
use crate::message::RepeatMode;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// 64-bit FNV-1a over the queue order. Written as 16 hex characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Check(pub u64);

impl Check {
    /// Hash of a queue's order and repeat mode.
    ///
    /// The input is: the number of history items as four bytes big-endian, their ids (16 bytes
    /// each), one byte that is 1 when there is a current item followed by its id, the number of
    /// upcoming items as four bytes big-endian, their ids, and one byte for the repeat mode
    /// (0 off, 1 track, 2 queue).
    pub fn of<'a>(
        history: impl ExactSizeIterator<Item = &'a ItemId>,
        current: Option<&'a ItemId>,
        upcoming: impl ExactSizeIterator<Item = &'a ItemId>,
        repeat: RepeatMode,
    ) -> Self {
        let mut hash = Fnv::new();
        hash.write(&count(history.len()));
        for id in history {
            hash.write(id.as_bytes());
        }
        match current {
            Some(id) => {
                hash.write(&[1]);
                hash.write(id.as_bytes());
            }
            None => hash.write(&[0]),
        }
        hash.write(&count(upcoming.len()));
        for id in upcoming {
            hash.write(id.as_bytes());
        }
        hash.write(&[match repeat {
            RepeatMode::Off => 0,
            RepeatMode::Track => 1,
            RepeatMode::Queue => 2,
        }]);
        Self(hash.finish())
    }
}

/// A list length as four bytes. Queues are capped far below this, and a length that does not fit
/// is clamped so that the hash is still defined.
fn count(len: usize) -> [u8; 4] {
    u32::try_from(len).unwrap_or(u32::MAX).to_be_bytes()
}

struct Fnv(u64);

impl Fnv {
    const fn new() -> Self {
        Self(FNV_OFFSET)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    const fn finish(&self) -> u64 {
        self.0
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Debug for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Check({self})")
    }
}

impl Serialize for Check {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Check {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let ok = text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !ok {
            return Err(serde::de::Error::custom("a check is 16 lower-case hex characters"));
        }
        u64::from_str_radix(&text, 16).map(Self).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(bytes: &[u8]) -> u64 {
        let mut hash = Fnv::new();
        hash.write(bytes);
        hash.finish()
    }

    /// Published test vectors for 64-bit FNV-1a.
    #[test]
    fn fnv1a_reference_vectors() {
        assert_eq!(fnv(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn empty_queue_has_a_fixed_value() {
        let none: [ItemId; 0] = [];
        let check = Check::of(none.iter(), None, none.iter(), RepeatMode::Off);
        // Input: 00000000 00 00000000 00, ten zero bytes.
        assert_eq!(check.0, fnv(&[0; 10]));
    }

    #[test]
    fn order_and_position_matter() {
        let a = ItemId::from_u128(1);
        let b = ItemId::from_u128(2);
        let none: [ItemId; 0] = [];
        let ab = Check::of(none.iter(), None, [a, b].iter(), RepeatMode::Off);
        let ba = Check::of(none.iter(), None, [b, a].iter(), RepeatMode::Off);
        let a_current = Check::of(none.iter(), Some(&a), [b].iter(), RepeatMode::Off);
        let a_history = Check::of([a].iter(), None, [b].iter(), RepeatMode::Off);
        let repeat = Check::of(none.iter(), None, [a, b].iter(), RepeatMode::Queue);
        let all = [ab, ba, a_current, a_history, repeat];
        for (i, x) in all.iter().enumerate() {
            for y in &all[i + 1..] {
                assert_ne!(x, y);
            }
        }
    }

    #[test]
    fn text_form() {
        let check = Check(0x9f3c_1a57_d2e4_0b86);
        assert_eq!(check.to_string(), "9f3c1a57d2e40b86");
        let json = serde_json::to_string(&check).expect("serialize");
        assert_eq!(json, "\"9f3c1a57d2e40b86\"");
        assert_eq!(serde_json::from_str::<Check>(&json).expect("parse"), check);
        assert_eq!(serde_json::from_str::<Check>("\"0000000000000001\"").expect("parse"), Check(1));
        assert!(serde_json::from_str::<Check>("\"9F3C1A57D2E40B86\"").is_err());
        assert!(serde_json::from_str::<Check>("\"9f3c\"").is_err());
        assert!(serde_json::from_str::<Check>("\"+f3c1a57d2e40b86\"").is_err());
    }
}
