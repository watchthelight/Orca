// <wtl> project: orca | file: crates/protocol/src/frame.rs | author: watchthelight </wtl>
//! Frames of the control stream: a four-byte big-endian length, then that many bytes of UTF-8
//! JSON holding one object. The payload starts with `{` and ends with `}`.
//!
//! The limits exist so that no peer can make the other allocate without bound. They are sized so
//! that the largest message the rules allow still fits: the test `largest_messages_fit` builds
//! those messages and measures them.

use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::validate::{Invalid, Validate};

/// Bytes of the length prefix.
pub const HEADER_LEN: usize = 4;
/// Largest frame from a peer that has not been admitted.
pub const MAX_FRAME_UNADMITTED: usize = 4 * 1024;
/// Largest frame from an admitted guest to the host.
pub const MAX_FRAME_GUEST: usize = 256 * 1024;
/// Largest frame from the host to a guest.
pub const MAX_FRAME_HOST: usize = 4 * 1024 * 1024;

/// A frame that cannot be sent or must not be accepted. On receipt, every one of these is a
/// protocol violation and the connection is closed.
#[derive(Debug, Error)]
pub enum FrameError {
    /// The frame is longer than the limit for its direction.
    #[error("frame of {len} bytes is over the limit of {limit}")]
    TooLarge {
        /// Length announced or produced.
        len: usize,
        /// Limit in force.
        limit: usize,
    },
    /// The length prefix is zero.
    #[error("empty frame")]
    Empty,
    /// The payload does not start with `{` and end with `}`.
    #[error("frame is not a JSON object")]
    NotAnObject,
    /// The payload is not valid JSON for the expected message.
    #[error("frame does not parse: {0}")]
    Json(#[from] serde_json::Error),
    /// The message parsed and breaks a limit.
    #[error("message breaks a rule: {0}")]
    Invalid(#[from] Invalid),
}

/// Checks a message against the rules, writes it as a frame, and checks the size.
pub fn encode<T: Serialize + Validate>(message: &T, limit: usize) -> Result<Vec<u8>, FrameError> {
    message.validate()?;
    let mut out = vec![0u8; HEADER_LEN];
    serde_json::to_writer(&mut out, message)?;
    let len = out.len() - HEADER_LEN;
    let prefix = u32::try_from(len).ok().filter(|_| len <= limit);
    let Some(prefix) = prefix else {
        return Err(FrameError::TooLarge { len, limit });
    };
    out[..HEADER_LEN].copy_from_slice(&prefix.to_be_bytes());
    Ok(out)
}

/// Reads the payload of one frame as a message and checks it against the rules.
///
/// The parser refuses a key that appears twice in one object and anything nested deeper than
/// 127 levels, so a hostile frame can neither say two things at once nor exhaust the stack.
pub fn decode<T: DeserializeOwned + Validate>(payload: &[u8]) -> Result<T, FrameError> {
    match (payload.first(), payload.last()) {
        (None, _) | (_, None) => return Err(FrameError::Empty),
        (Some(b'{'), Some(b'}')) => {}
        _ => return Err(FrameError::NotAnObject),
    }
    let message: T = serde_json::from_slice(payload)?;
    message.validate()?;
    Ok(message)
}

/// Cuts a byte stream into frame payloads. It holds no socket: the caller feeds it whatever
/// arrived and takes out whatever is complete.
#[derive(Debug)]
pub struct FrameReader {
    limit: usize,
    buffer: Vec<u8>,
    start: usize,
}

impl FrameReader {
    /// A reader that refuses frames longer than `limit`.
    pub const fn new(limit: usize) -> Self {
        Self { limit, buffer: Vec::new(), start: 0 }
    }

    /// Changes the limit, for example when a peer has been admitted.
    pub const fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Adds bytes that arrived.
    pub fn extend(&mut self, bytes: &[u8]) {
        if self.start > 0 && self.start >= self.buffer.len() / 2 {
            self.buffer.drain(..self.start);
            self.start = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// Bytes held that are not part of a returned frame yet.
    pub const fn buffered(&self) -> usize {
        self.buffer.len() - self.start
    }

    /// Takes out the next complete payload, if there is one.
    ///
    /// An error is final: the stream cannot be trusted after it and the reader stays in error.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, FrameError> {
        let pending = &self.buffer[self.start..];
        let Some(header) = pending.first_chunk::<HEADER_LEN>() else {
            return Ok(None);
        };
        let len = usize::try_from(u32::from_be_bytes(*header)).unwrap_or(usize::MAX);
        if len == 0 {
            return Err(FrameError::Empty);
        }
        if len > self.limit {
            return Err(FrameError::TooLarge { len, limit: self.limit });
        }
        let Some(payload) = pending.get(HEADER_LEN..HEADER_LEN + len) else {
            return Ok(None);
        };
        let payload = payload.to_vec();
        self.start += HEADER_LEN + len;
        if self.start == self.buffer.len() {
            self.buffer.clear();
            self.start = 0;
        }
        Ok(Some(payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ItemId, OpId, ParticipantId, PerPeer};
    use crate::message::{
        Action, Avatar, Capability, GuestMessage, HostMessage, Intent, NewItem, Participant,
        Permissions, Place, PlayState, Presence, Profile, QueueSnapshot, Readiness, RepeatMode,
        Snapshot, Timeline,
    };
    use crate::track::{Availability, ProviderKind, ProviderRef, QueueItem, Track};
    use crate::validate::{
        MAX_ADD_ITEMS, MAX_ARTIST_BYTES, MAX_ARTISTS, MAX_CAPS, MAX_NAME_CHARS, MAX_QUEUE_ITEMS,
        MAX_REF_BYTES, MAX_REFS, MAX_TITLE_BYTES, MAX_VERSION_BYTES,
    };

    #[test]
    fn a_frame_is_a_length_and_json() {
        let bytes = encode(&GuestMessage::Leave, MAX_FRAME_GUEST).expect("encode");
        assert_eq!(&bytes[..4], &[0, 0, 0, 13]);
        assert_eq!(&bytes[4..], br#"{"t":"leave"}"#);
        let back: GuestMessage = decode(&bytes[4..]).expect("decode");
        assert_eq!(back, GuestMessage::Leave);
    }

    #[test]
    fn the_reader_handles_any_split() {
        let mut stream = Vec::new();
        for message in [GuestMessage::Resync, GuestMessage::Leave, GuestMessage::Resync] {
            stream.extend(encode(&message, MAX_FRAME_GUEST).expect("encode"));
        }
        for chunk in 1..=stream.len() {
            let mut reader = FrameReader::new(MAX_FRAME_GUEST);
            let mut seen = Vec::new();
            for piece in stream.chunks(chunk) {
                reader.extend(piece);
                while let Some(payload) = reader.next_frame().expect("frame") {
                    seen.push(decode::<GuestMessage>(&payload).expect("decode"));
                }
            }
            assert_eq!(seen, [GuestMessage::Resync, GuestMessage::Leave, GuestMessage::Resync]);
            assert_eq!(reader.buffered(), 0);
        }
    }

    #[test]
    fn the_reader_refuses_a_length_over_the_limit_before_the_bytes_arrive() {
        let mut reader = FrameReader::new(MAX_FRAME_UNADMITTED);
        reader.extend(&[0, 0, 0x10, 0x01]);
        match reader.next_frame() {
            Err(FrameError::TooLarge { len: 4097, limit: 4096 }) => {}
            other => panic!("unexpected {other:?}"),
        }
        let mut reader = FrameReader::new(MAX_FRAME_UNADMITTED);
        reader.extend(&[0xff, 0xff, 0xff, 0xff]);
        assert!(matches!(reader.next_frame(), Err(FrameError::TooLarge { .. })));
    }

    #[test]
    fn the_reader_takes_exactly_the_limit() {
        let mut reader = FrameReader::new(8);
        reader.extend(&[0, 0, 0, 8]);
        reader.extend(b"{\"a\":12}");
        assert_eq!(reader.next_frame().expect("frame").as_deref(), Some(&b"{\"a\":12}"[..]));
    }

    #[test]
    fn the_reader_refuses_an_empty_frame() {
        let mut reader = FrameReader::new(MAX_FRAME_GUEST);
        reader.extend(&[0, 0, 0, 0]);
        assert!(matches!(reader.next_frame(), Err(FrameError::Empty)));
    }

    #[test]
    fn a_raised_limit_applies_to_the_next_frame() {
        let mut reader = FrameReader::new(4);
        reader.set_limit(16);
        reader.extend(&[0, 0, 0, 13]);
        reader.extend(br#"{"t":"leave"}"#);
        assert!(reader.next_frame().expect("frame").is_some());
    }

    #[test]
    fn only_one_json_object_is_a_message() {
        assert!(matches!(decode::<GuestMessage>(b""), Err(FrameError::Empty)));
        for payload in [
            &b"[]"[..],
            b"\"leave\"",
            b"null",
            b"13",
            b"{",
            b" {\"t\":\"leave\"}",
            b"{\"t\":\"leave\"} ",
            b"{\"t\":\"leave\"}\n",
            b"{\"t\":\"leave\"} x",
            b"\xef\xbb\xbf{\"t\":\"leave\"}",
        ] {
            assert!(
                matches!(decode::<GuestMessage>(payload), Err(FrameError::NotAnObject)),
                "{}",
                String::from_utf8_lossy(payload)
            );
        }
        for payload in [&b"{}"[..], b"{\"t\":7}", b"{\"t\":\"leave\"}{}", b"{\"t\":\"leave\",}"] {
            assert!(
                matches!(decode::<GuestMessage>(payload), Err(FrameError::Json(_))),
                "{}",
                String::from_utf8_lossy(payload)
            );
        }
        // White space between the braces is ordinary JSON.
        let spaced: GuestMessage = decode(b"{ \"t\" :\t\"leave\"\r\n}").expect("decode");
        assert_eq!(spaced, GuestMessage::Leave);
        assert!(matches!(
            decode::<GuestMessage>(b"{\"t\":\"le\xffve\"}"),
            Err(FrameError::Json(_))
        ));
    }

    #[test]
    fn a_key_appears_once() {
        let hello = concat!(
            r#"{"t":"hello","minor":0,"app":"0.1.0","name":"Sam","avatar":{"hue":212},"#,
            r#""provider":"tidal","caps":[],"admit":{"via":"seat"}}"#
        );
        assert!(decode::<GuestMessage>(hello.as_bytes()).is_ok());
        for (once, twice) in [
            (r#"{"t":"hello","#, r#"{"t":"hello","t":"leave","#),
            (r#""minor":0,"#, r#""minor":0,"minor":1,"#),
            (r#""name":"Sam","#, r#""name":"Sam","name":"Eve","#),
            (r#"{"hue":212}"#, r#"{"hue":212,"hue":1}"#),
            (r#"{"via":"seat"}"#, r#"{"via":"seat","via":"invitation"}"#),
        ] {
            let doubled = hello.replace(once, twice);
            assert_ne!(doubled, hello);
            let result = decode::<GuestMessage>(doubled.as_bytes());
            assert!(matches!(result, Err(FrameError::Json(_))), "{twice}: {result:?}");
        }
    }

    #[test]
    fn integers_are_written_as_integers() {
        let ready = |generation: &str| {
            let text = format!(r#"{{"t":"ready","generation":{generation},"outcome":"ready"}}"#);
            decode::<GuestMessage>(text.as_bytes())
        };
        assert!(ready("8").is_ok());
        assert!(ready("9007199254740991").is_ok());
        for bad in ["8.0", "8e0", "-0", "-1", "\"8\"", "null", "9007199254740992", "1e400"] {
            assert!(ready(bad).is_err(), "{bad}");
        }
    }

    /// serde_json stops at 128 levels. The outer object is one of them.
    #[test]
    fn nesting_is_limited() {
        let nested = |depth: usize| {
            let text = format!(r#"{{"t":"wave","x":{}{}}}"#, "[".repeat(depth), "]".repeat(depth));
            decode::<GuestMessage>(text.as_bytes())
        };
        assert_eq!(nested(126).expect("127 levels"), GuestMessage::Unknown);
        assert!(matches!(nested(127), Err(FrameError::Json(_))));
        // As deep as an admitted guest's largest frame can go, and as deep as a host's.
        assert!(matches!(nested(MAX_FRAME_GUEST / 2), Err(FrameError::Json(_))));
        assert!(matches!(nested(MAX_FRAME_HOST / 2), Err(FrameError::Json(_))));
    }

    #[test]
    fn an_unknown_message_type_is_not_an_error() {
        let message: GuestMessage =
            decode(br#"{"t":"wave","fingers":5,"nested":{"deep":[1,2,3]}}"#).expect("decode");
        assert_eq!(message, GuestMessage::Unknown);
        let message: HostMessage = decode(br#"{"t":"fanfare"}"#).expect("decode");
        assert_eq!(message, HostMessage::Unknown);
    }

    #[test]
    fn a_picture_message_round_trips_and_is_checked() {
        let mut bytes = b"RIFF\x04\x00\x00\x00WEBPVP8 ".to_vec();
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        let message = GuestMessage::Picture(crate::message::Picture {
            of: ParticipantId::GUEST,
            image: Some(crate::message::PictureBytes::new(bytes).expect("valid")),
        });
        let frame = encode(&message, MAX_FRAME_GUEST).expect("encode");
        let json = std::str::from_utf8(&frame[HEADER_LEN..]).expect("utf8");
        assert!(
            json.starts_with(r#"{"t":"picture","of":1,"image":"UklGRgQAAABXRUJQVlA4IAECAwQ=""#)
        );
        assert_eq!(decode::<GuestMessage>(&frame[HEADER_LEN..]).expect("decode"), message);
        let none =
            HostMessage::Picture(crate::message::Picture { of: ParticipantId::HOST, image: None });
        let frame = encode(&none, MAX_FRAME_HOST).expect("encode");
        assert_eq!(&frame[HEADER_LEN..], br#"{"t":"picture","of":0,"image":null}"#);
        assert_eq!(decode::<HostMessage>(&frame[HEADER_LEN..]).expect("decode"), none);

        // Wrong magic, too big, not base64.
        let b64 = |bytes: &[u8]| data_encoding::BASE64.encode(bytes);
        let json = |image: String| format!(r#"{{"t":"picture","of":1,"image":"{image}"}}"#);
        assert!(decode::<GuestMessage>(json(b64(b"RIFF....WAVEfmt ")).as_bytes()).is_err());
        assert!(decode::<GuestMessage>(json(b64(b"GIF89a......")).as_bytes()).is_err());
        assert!(decode::<GuestMessage>(json(b64(b"RIFF")).as_bytes()).is_err());
        let mut big = b"RIFF\x00\x00\x00\x00WEBP".to_vec();
        big.resize(crate::validate::MAX_PICTURE_BYTES + 1, 0);
        assert!(decode::<GuestMessage>(json(b64(&big)).as_bytes()).is_err());
        big.truncate(crate::validate::MAX_PICTURE_BYTES);
        assert!(decode::<GuestMessage>(json(b64(&big)).as_bytes()).is_ok());
        assert!(decode::<GuestMessage>(json("not base64!".to_owned()).as_bytes()).is_err());
        assert!(crate::message::PictureBytes::new(big).is_ok());
    }

    #[test]
    fn sending_checks_the_rules_too() {
        let intent = GuestMessage::Intent(Intent {
            op: OpId::from_u128(1),
            base_rev: 0,
            generation: 0,
            action: Action::Seek { position_ms: u32::MAX },
        });
        assert!(matches!(encode(&intent, MAX_FRAME_GUEST), Err(FrameError::Invalid(_))));
        assert!(matches!(
            encode(&GuestMessage::Leave, 12),
            Err(FrameError::TooLarge { len: 13, limit: 12 })
        ));
    }

    /// The longest text the rules allow, made of a character that JSON has to escape, which
    /// doubles it on the wire.
    fn longest(bytes: usize) -> String {
        "\"".repeat(bytes)
    }

    /// The longest note there may be: 80 characters of three bytes each.
    fn largest_note() -> String {
        "\u{20ac}".repeat(crate::validate::MAX_NOTE_CHARS)
    }

    fn largest_track() -> Track {
        Track {
            // The longest cover address the rules allow. It is plain ASCII, so nothing in it is
            // escaped on the wire.
            artwork: Some(format!(
                "https://{}",
                "a".repeat(crate::validate::MAX_ARTWORK_BYTES - 8)
            )),
            isrc: Some("USRC17607839".to_owned()),
            title: longest(MAX_TITLE_BYTES),
            artists: vec![longest(MAX_ARTIST_BYTES); MAX_ARTISTS],
            album: Some(longest(MAX_TITLE_BYTES)),
            version: Some(longest(MAX_VERSION_BYTES)),
            duration_ms: 86_400_000,
            explicit: Some(false),
            year: Some(2026),
            refs: vec![
                ProviderRef {
                    provider: ProviderKind::Simulated,
                    id: "x".repeat(MAX_REF_BYTES)
                };
                MAX_REFS
            ],
        }
    }

    fn largest_profile() -> Profile {
        Profile {
            name: "\u{10FFFF}".repeat(MAX_NAME_CHARS - 10),
            avatar: Avatar { hue: 359 },
            provider: ProviderKind::Simulated,
            caps: vec![Capability::ObserveQueue; MAX_CAPS],
            orca_id: None,
        }
    }

    #[test]
    fn largest_messages_fit() {
        let hello = GuestMessage::Hello(crate::message::Hello {
            minor: u16::MAX,
            app: longest(crate::validate::MAX_APP_BYTES),
            profile: largest_profile(),
            admit: crate::message::Admit::Invitation { proof: crate::message::Proof([0xff; 32]) },
        });
        let hello = encode(&hello, MAX_FRAME_UNADMITTED).expect("the largest hello fits");
        assert!(hello.len() < MAX_FRAME_UNADMITTED / 2, "hello is {} bytes", hello.len());

        let add = GuestMessage::Intent(Intent {
            op: OpId::from_u128(u128::MAX),
            base_rev: crate::validate::MAX_SAFE_INTEGER,
            generation: crate::validate::MAX_SAFE_INTEGER,
            action: Action::Add {
                items: (0..MAX_ADD_ITEMS)
                    .map(|i| NewItem {
                        id: ItemId::from_u128(i as u128),
                        track: largest_track(),
                        // One note an add, on its first item.
                        note: (i == 0).then(largest_note),
                    })
                    .collect(),
                place: Place::Between {
                    after: ItemId::from_u128(u128::MAX),
                    before: ItemId::from_u128(u128::MAX - 1),
                },
            },
        });
        let add = encode(&add, MAX_FRAME_GUEST).expect("the largest add fits");

        let item = |i: usize| QueueItem {
            id: ItemId::from_u128(i as u128),
            added_by: ParticipantId::GUEST,
            added_unix_ms: crate::validate::MAX_SAFE_INTEGER,
            track: largest_track(),
            availability: PerPeer::both(Availability::CERTAIN),
            note: Some(largest_note()),
            // Every seat with every reaction.
            reactions: ParticipantId::ALL
                .into_iter()
                .flat_map(|who| {
                    crate::track::Reaction::ALL
                        .into_iter()
                        .map(move |reaction| crate::track::Reacted { who, reaction })
                })
                .collect(),
        };
        let participant =
            |id| Participant { id, profile: largest_profile(), presence: Presence::Reconnecting };
        let snapshot = HostMessage::Snapshot(Box::new(Snapshot {
            seq: crate::validate::MAX_SAFE_INTEGER,
            // A full Pod: every seat taken (docs/decisions/0019-eight-person-pods.md).
            participants: ParticipantId::ALL.into_iter().map(participant).collect(),
            queue: QueueSnapshot {
                rev: crate::validate::MAX_SAFE_INTEGER,
                repeat: RepeatMode::Queue,
                history: Vec::new(),
                current: Some(item(0)),
                upcoming: (1..MAX_QUEUE_ITEMS).map(item).collect(),
            },
            timeline: Timeline {
                generation: crate::validate::MAX_SAFE_INTEGER,
                item: Some(ItemId::from_u128(0)),
                state: PlayState::Preparing,
                position_ms: 86_400_000,
                at: crate::validate::MAX_SAFE_INTEGER,
            },
            readiness: PerPeer::both(Readiness::Waiting),
            permissions: Permissions::default(),
        }));
        let snapshot = encode(&snapshot, MAX_FRAME_HOST).expect("the largest snapshot fits");

        let webp = || {
            let mut bytes = b"RIFF\x00\x00\x00\x00WEBP".to_vec();
            bytes.resize(crate::validate::MAX_PICTURE_BYTES, 0xff);
            crate::message::PictureBytes::new(bytes).expect("a picture at the limit")
        };
        let picture = crate::message::Picture { of: ParticipantId::GUEST, image: Some(webp()) };
        let picture = encode(&GuestMessage::Picture(picture), MAX_FRAME_GUEST)
            .expect("the largest picture fits from a guest");
        assert!(picture.len() < MAX_FRAME_GUEST / 2, "picture is {} bytes", picture.len());
        let host_picture = crate::message::Picture { of: ParticipantId::HOST, image: Some(webp()) };
        encode(&HostMessage::Picture(host_picture), MAX_FRAME_HOST).expect("fits from the host");
        // A picture must not fit in a frame from a peer that is not admitted.
        let hello_sized = crate::message::Picture { of: ParticipantId::GUEST, image: Some(webp()) };
        assert!(
            encode(&GuestMessage::Picture(hello_sized), MAX_FRAME_UNADMITTED).is_err(),
            "a picture is an admitted-only message"
        );

        // Shown with `--nocapture`. docs/architecture/protocol.md quotes these numbers.
        println!(
            "largest hello {} bytes, largest add {} bytes, largest snapshot {} bytes, \
             largest picture {} bytes",
            hello.len(),
            add.len(),
            snapshot.len(),
            picture.len()
        );
        // Leave room, so that a field added in a later minor version does not break the limit.
        assert!(add.len() < MAX_FRAME_GUEST * 9 / 10, "add is {} bytes", add.len());
        assert!(snapshot.len() < MAX_FRAME_HOST * 9 / 10, "snapshot is {} bytes", snapshot.len());
    }
}
