// <wtl> project: orca | file: crates/protocol/src/clock.rs | author: watchthelight </wtl>
//! Clock packets: the four-timestamp exchange, in binary.
//!
//! They travel as QUIC datagrams so that a lost packet never delays the next one. The layouts are
//! fixed, so the same bytes can also be read from a stream when a path has no datagrams.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::HostMicros;

/// Estimated UTC at monotonic zero. Shared only by the host with opted-in guests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UtcAnchor {
    pub unix_zero_us: u64,
    pub measured_us: u64,
    pub uncertainty_us: u32,
}

/// First byte of a ping.
pub const KIND_PING: u8 = 0x01;
/// First byte of a pong.
pub const KIND_PONG: u8 = 0x02;
/// Bytes in a ping.
pub const PING_LEN: usize = 13;
/// Bytes in a pong.
pub const PONG_LEN: usize = 29;

/// Guest to host: "what time is it?"
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ping {
    /// Counts up per ping, wraps around.
    pub seq: u32,
    /// When the guest sent it, in microseconds on the guest's own monotonic clock. The host only
    /// echoes it.
    pub t0: u64,
}

/// Host to guest: the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pong {
    /// The ping's number.
    pub seq: u32,
    /// The ping's send time, echoed.
    pub t0: u64,
    /// Host time when the ping arrived.
    pub t1: HostMicros,
    /// Host time when this pong left.
    pub t2: HostMicros,
}

/// Either packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockPacket {
    /// A question.
    Ping(Ping),
    /// An answer.
    Pong(Pong),
}

/// A datagram that is not a clock packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ClockError {
    /// No bytes at all.
    #[error("empty clock packet")]
    Empty,
    /// The first byte names no packet of this version.
    #[error("unknown clock packet kind {0:#04x}")]
    Kind(u8),
    /// The length does not fit the kind.
    #[error("clock packet of kind {kind:#04x} has {len} bytes")]
    Length {
        /// First byte.
        kind: u8,
        /// Bytes received.
        len: usize,
    },
}

impl Ping {
    /// The 13 bytes on the wire.
    pub fn encode(&self) -> [u8; PING_LEN] {
        let mut out = [0u8; PING_LEN];
        out[0] = KIND_PING;
        out[1..5].copy_from_slice(&self.seq.to_be_bytes());
        out[5..13].copy_from_slice(&self.t0.to_be_bytes());
        out
    }

    /// The host's answer to this ping.
    pub const fn answer(&self, received: HostMicros, sent: HostMicros) -> Pong {
        Pong { seq: self.seq, t0: self.t0, t1: received, t2: sent }
    }
}

impl Pong {
    /// The 29 bytes on the wire.
    pub fn encode(&self) -> [u8; PONG_LEN] {
        let mut out = [0u8; PONG_LEN];
        out[0] = KIND_PONG;
        out[1..5].copy_from_slice(&self.seq.to_be_bytes());
        out[5..13].copy_from_slice(&self.t0.to_be_bytes());
        out[13..21].copy_from_slice(&self.t1.to_be_bytes());
        out[21..29].copy_from_slice(&self.t2.to_be_bytes());
        out
    }
}

impl ClockPacket {
    /// How many bytes a packet has, given its first byte. For reading packets from a stream.
    pub const fn len_for(kind: u8) -> Option<usize> {
        match kind {
            KIND_PING => Some(PING_LEN),
            KIND_PONG => Some(PONG_LEN),
            _ => None,
        }
    }

    /// Reads one packet. The slice must hold exactly one.
    pub fn decode(bytes: &[u8]) -> Result<Self, ClockError> {
        let Some(&kind) = bytes.first() else {
            return Err(ClockError::Empty);
        };
        let expected = Self::len_for(kind).ok_or(ClockError::Kind(kind))?;
        if bytes.len() != expected {
            return Err(ClockError::Length { kind, len: bytes.len() });
        }
        let seq = u32::from_be_bytes(array(&bytes[1..5]));
        let t0 = u64::from_be_bytes(array(&bytes[5..13]));
        Ok(match kind {
            KIND_PING => Self::Ping(Ping { seq, t0 }),
            _ => Self::Pong(Pong {
                seq,
                t0,
                t1: u64::from_be_bytes(array(&bytes[13..21])),
                t2: u64::from_be_bytes(array(&bytes[21..29])),
            }),
        })
    }
}

/// Copies a slice whose length was checked by the caller into an array.
fn array<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(bytes);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_layout() {
        let ping = Ping { seq: 0x0102_0304, t0: 0x1112_1314_1516_1718 };
        let bytes = ping.encode();
        assert_eq!(
            bytes,
            [0x01, 0x01, 0x02, 0x03, 0x04, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18]
        );
        assert_eq!(ClockPacket::decode(&bytes), Ok(ClockPacket::Ping(ping)));
    }

    #[test]
    fn pong_layout() {
        let ping = Ping { seq: 7, t0: 1_000_000 };
        let pong = ping.answer(183_250_000, 183_250_042);
        let bytes = pong.encode();
        assert_eq!(bytes.len(), 29);
        assert_eq!(bytes[0], 0x02);
        assert_eq!(&bytes[1..5], &[0, 0, 0, 7]);
        assert_eq!(&bytes[5..13], &1_000_000u64.to_be_bytes());
        assert_eq!(&bytes[13..21], &183_250_000u64.to_be_bytes());
        assert_eq!(&bytes[21..29], &183_250_042u64.to_be_bytes());
        assert_eq!(ClockPacket::decode(&bytes), Ok(ClockPacket::Pong(pong)));
    }

    #[test]
    fn refuses_anything_else() {
        assert_eq!(ClockPacket::decode(&[]), Err(ClockError::Empty));
        assert_eq!(ClockPacket::decode(&[0x03; 13]), Err(ClockError::Kind(0x03)));
        assert_eq!(ClockPacket::decode(&[0x01; 12]), Err(ClockError::Length { kind: 1, len: 12 }));
        assert_eq!(ClockPacket::decode(&[0x01; 14]), Err(ClockError::Length { kind: 1, len: 14 }));
        assert_eq!(ClockPacket::decode(&[0x02; 13]), Err(ClockError::Length { kind: 2, len: 13 }));
        assert_eq!(ClockPacket::decode(&[0x02; 30]), Err(ClockError::Length { kind: 2, len: 30 }));
    }

    #[test]
    fn stream_lengths() {
        assert_eq!(ClockPacket::len_for(KIND_PING), Some(13));
        assert_eq!(ClockPacket::len_for(KIND_PONG), Some(29));
        assert_eq!(ClockPacket::len_for(0), None);
    }
}
