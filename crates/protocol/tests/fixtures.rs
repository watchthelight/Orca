// <wtl> project: orca | file: crates/protocol/tests/fixtures.rs | author: watchthelight </wtl>
//! Holds the code to the reference encoding in `fixtures/v1`.
//!
//! - `guest/` and `host/`: every file must parse, pass the rules, and come back out as the same
//!   JSON value. A field that is dropped, renamed or reshaped fails here.
//! - `reject/`: every file must be refused, and for the reason `reject/reasons.json` gives. A
//!   file that is refused for some other reason, such as a typing mistake in a field name, would
//!   prove nothing about the rule it is named after.
//! - `tolerate/`: files from an imagined newer peer. They must parse, with the unknown parts
//!   mapped to the `Other` and `Unknown` variants.
//!
//! The fixtures are written by `scripts/checks/protocol_fixtures.py` as plain data. They are not
//! output of this crate. A fixture file is the payload of one frame followed by one line feed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};

use orca_protocol::frame::{self, FrameReader, MAX_FRAME_GUEST, MAX_FRAME_HOST};
use orca_protocol::{
    Action, Admit, AvailabilityState, Capability, Check, EndReason, Event, FollowMode,
    GuestMessage, HostMessage, ItemId, LoadFailure, LockState, ParticipantChange, Place,
    PlayerState, ProviderKind, RefuseReason, RejectReason, RepeatMode, TimelineCause,
    TransitionReason, Validate,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

fn folder(group: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join("v1").join(group)
}

/// The payloads of a group, by file name without the extension.
fn files(group: &str) -> Vec<(String, Vec<u8>)> {
    let dir = folder(group);
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("directory entry").path();
        if path.extension().is_some_and(|extension| extension == "json") {
            let name = path.file_stem().expect("file stem").to_string_lossy().into_owned();
            let mut bytes = fs::read(&path).expect("read fixture");
            assert_eq!(bytes.pop(), Some(b'\n'), "{group}/{name} does not end with a line feed");
            // A checkout that rewrote line ends must not change what is tested.
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
            out.push((name, bytes));
        }
    }
    out.sort();
    assert!(!out.is_empty(), "no fixtures in {group}");
    out
}

fn round_trip<T>(group: &str, limit: usize) -> Vec<(String, T)>
where
    T: DeserializeOwned + Serialize + Validate + PartialEq + Debug,
{
    files(group)
        .into_iter()
        .map(|(name, bytes)| {
            let message: T =
                frame::decode(&bytes).unwrap_or_else(|e| panic!("{group}/{name}: {e}"));
            let ours = serde_json::to_value(&message).expect("message to JSON");
            let theirs: Value = serde_json::from_slice(&bytes).expect("fixture is JSON");
            assert_eq!(ours, theirs, "{group}/{name} does not come back out the same");

            let framed = frame::encode(&message, limit).expect("encode");
            let mut reader = FrameReader::new(limit);
            reader.extend(&framed);
            let payload = reader.next_frame().expect("frame").expect("complete frame");
            let again: T = frame::decode(&payload).expect("decode");
            assert_eq!(again, message, "{group}/{name} changes when framed");
            (name, message)
        })
        .collect()
}

/// Every value found under `key` anywhere in the fixtures of a group.
fn values_of(group: &str, key: &str) -> BTreeSet<String> {
    fn walk(value: &Value, key: &str, out: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (name, inner) in map {
                    if name == key
                        && let Value::String(text) = inner
                    {
                        out.insert(text.clone());
                    }
                    walk(inner, key, out);
                }
            }
            Value::Array(list) => list.iter().for_each(|inner| walk(inner, key, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    for (_, bytes) in files(group) {
        walk(&serde_json::from_slice(&bytes).expect("fixture is JSON"), key, &mut out);
    }
    out
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn guest_fixtures_round_trip() {
    let messages = round_trip::<GuestMessage>("guest", MAX_FRAME_GUEST);
    assert!(messages.iter().all(|(_, message)| *message != GuestMessage::Unknown));
}

#[test]
fn host_fixtures_round_trip() {
    let messages = round_trip::<HostMessage>("host", MAX_FRAME_HOST);
    assert!(messages.iter().all(|(_, message)| *message != HostMessage::Unknown));
}

#[test]
fn every_kind_of_message_has_a_fixture() {
    assert_eq!(
        values_of("guest", "t"),
        set(&["hello", "intent", "ready", "status", "resync", "leave"])
    );
    assert_eq!(
        values_of("host", "t"),
        set(&["welcome", "pending", "refused", "snapshot", "event", "ack", "status", "ended"])
    );
    assert_eq!(values_of("guest", "via"), set(&["invitation", "seat"]));
    assert_eq!(
        values_of("guest", "do"),
        set(&[
            "add",
            "move",
            "remove",
            "clear",
            "shuffle",
            "balance",
            "repeat",
            "play",
            "pause",
            "seek",
            "skip",
            "previous",
            "jump",
            "availability",
            "profile",
        ])
    );
    assert_eq!(values_of("guest", "at"), set(&["next", "end", "after", "before", "between"]));
    assert_eq!(
        values_of("host", "e"),
        set(&[
            "added",
            "moved",
            "removed",
            "reordered",
            "repeat",
            "availability",
            "transition",
            "timeline",
            "readiness",
            "participant",
            "permissions",
        ])
    );
}

/// Why each rejected fixture has to be refused, as a piece of the error text.
#[derive(Deserialize)]
struct Reasons {
    guest: BTreeMap<String, String>,
    host: BTreeMap<String, String>,
}

fn reasons() -> Reasons {
    let path = folder("reject").join("reasons.json");
    serde_json::from_slice(&fs::read(path).expect("read reasons")).expect("parse reasons")
}

fn refused<T>(group: &str, reasons: &BTreeMap<String, String>)
where
    T: DeserializeOwned + Validate + Debug,
{
    let files = files(group);
    let present: BTreeSet<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    let listed: BTreeSet<&str> = reasons.keys().map(String::as_str).collect();
    assert_eq!(present, listed, "{group} and reasons.json name different fixtures");
    for (name, bytes) in &files {
        match frame::decode::<T>(bytes) {
            Ok(message) => panic!("{group}/{name} was accepted as {message:?}"),
            Err(error) => {
                let text = error.to_string();
                let expected = &reasons[name];
                assert!(
                    text.contains(expected.as_str()),
                    "{group}/{name} was refused for another reason.\n  expected: {expected}\n  got: {text}"
                );
            }
        }
    }
}

#[test]
fn bad_guest_messages_are_refused_for_the_stated_reason() {
    refused::<GuestMessage>("reject/guest", &reasons().guest);
}

#[test]
fn bad_host_messages_are_refused_for_the_stated_reason() {
    refused::<HostMessage>("reject/host", &reasons().host);
}

/// Prints why each rejected fixture is refused. Run with `--ignored --nocapture` to review.
#[test]
#[ignore = "prints a review table, checks nothing"]
fn print_refusals() {
    for (name, bytes) in files("reject/guest") {
        let error = frame::decode::<GuestMessage>(&bytes).expect_err("refused");
        println!("guest/{name}\t{error}");
    }
    for (name, bytes) in files("reject/host") {
        let error = frame::decode::<HostMessage>(&bytes).expect_err("refused");
        println!("host/{name}\t{error}");
    }
}

fn tolerated<T>(group: &str) -> Vec<(String, T)>
where
    T: DeserializeOwned + Validate + Debug,
{
    files(group)
        .into_iter()
        .map(|(name, bytes)| {
            let message =
                frame::decode::<T>(&bytes).unwrap_or_else(|e| panic!("{group}/{name}: {e}"));
            (name, message)
        })
        .collect()
}

/// Looks up fixtures by name and remembers which ones a test looked at, so that a tolerated
/// fixture nobody asserts anything about is noticed.
struct Looked<'a, T> {
    messages: &'a [(String, T)],
    seen: BTreeSet<String>,
}

impl<'a, T> Looked<'a, T> {
    fn new(messages: &'a [(String, T)]) -> Self {
        Self { messages, seen: BTreeSet::new() }
    }

    fn at(&mut self, name: &str) -> &'a T {
        self.seen.insert(name.to_owned());
        let found = self.messages.iter().find(|(candidate, _)| candidate == name);
        &found.unwrap_or_else(|| panic!("no fixture named {name}")).1
    }

    fn assert_all_seen(&self) {
        let all: BTreeSet<String> = self.messages.iter().map(|(name, _)| name.clone()).collect();
        assert_eq!(all, self.seen, "fixtures without an assertion");
    }
}

fn find<'a, T>(messages: &'a [(String, T)], name: &str) -> &'a T {
    let found = messages.iter().find(|(candidate, _)| candidate == name);
    &found.unwrap_or_else(|| panic!("no fixture named {name}")).1
}

#[test]
fn a_newer_guest_does_not_break_an_older_host() {
    let messages = tolerated::<GuestMessage>("tolerate/guest");
    let mut look = Looked::new(&messages);

    assert_eq!(*look.at("unknown-type"), GuestMessage::Unknown);
    assert_eq!(*look.at("text-huge-integer-in-unknown"), GuestMessage::Unknown);
    assert_eq!(*look.at("text-127-levels"), GuestMessage::Unknown);
    assert_eq!(*look.at("text-white-space-inside"), GuestMessage::Resync);

    let hello = |look: &mut Looked<'_, GuestMessage>, name: &str| {
        let GuestMessage::Hello(hello) = look.at(name) else {
            panic!("{name} is not a hello");
        };
        hello.clone()
    };
    let extra = hello(&mut look, "hello-extra-fields");
    assert_eq!(extra.profile.name, "Sam");
    assert_eq!(extra.profile.avatar.hue, 212);
    assert_eq!(hello(&mut look, "hello-unknown-provider").profile.provider, ProviderKind::Other);
    assert_eq!(
        hello(&mut look, "hello-unknown-capability").profile.caps,
        [Capability::Play, Capability::Other]
    );
    assert_eq!(hello(&mut look, "hello-unknown-admit").admit, Admit::Unknown);
    assert!(hello(&mut look, "hello-without-caps").profile.caps.is_empty());
    assert_eq!(hello(&mut look, "text-type-last").admit, Admit::Seat);
    assert_eq!(hello(&mut look, "text-surrogate-pair").profile.name, "S\u{1F3B5}m");

    let intent = |look: &mut Looked<'_, GuestMessage>, name: &str| {
        let GuestMessage::Intent(intent) = look.at(name) else {
            panic!("{name} is not an intent");
        };
        intent.clone()
    };
    assert_eq!(intent(&mut look, "intent-unknown-action").action, Action::Unknown);
    assert!(matches!(
        intent(&mut look, "intent-unknown-place").action,
        Action::Move { place: Place::Unknown, .. }
    ));
    let Action::Add { items, .. } = intent(&mut look, "intent-add-optional-fields-missing").action
    else {
        panic!("not an add");
    };
    assert_eq!(items[0].track.isrc, None);
    assert_eq!(items[0].track.album, None);
    assert_eq!(items[0].track.version, None);
    assert_eq!(items[0].track.explicit, None);
    assert_eq!(items[0].track.year, None);

    let GuestMessage::Status(status) = look.at("status-unknown-labels") else {
        panic!("not a status");
    };
    assert_eq!(status.follow, FollowMode::Other);
    assert_eq!(status.player, PlayerState::Other);
    assert_eq!(status.lock, LockState::Other);

    let GuestMessage::Ready(ready) = look.at("ready-unknown-failure") else {
        panic!("not a ready");
    };
    assert_eq!(ready.reason, Some(LoadFailure::Other));

    look.assert_all_seen();
}

#[test]
fn a_newer_host_does_not_break_an_older_guest() {
    let messages = tolerated::<HostMessage>("tolerate/host");
    let mut look = Looked::new(&messages);

    assert_eq!(*look.at("unknown-type"), HostMessage::Unknown);

    let event = |look: &mut Looked<'_, HostMessage>, name: &str| {
        let HostMessage::Event(envelope) = look.at(name) else {
            panic!("{name} is not an event");
        };
        envelope.clone()
    };
    assert_eq!(event(&mut look, "event-unknown").ev, Event::Unknown);
    assert!(matches!(
        event(&mut look, "event-unknown-reason").ev,
        Event::Transition { reason: TransitionReason::Other, .. }
    ));
    assert!(matches!(
        event(&mut look, "event-unknown-cause").ev,
        Event::Timeline { cause: TimelineCause::Other, .. }
    ));
    assert!(matches!(
        event(&mut look, "event-unknown-change").ev,
        Event::Participant { change: ParticipantChange::Other, .. }
    ));
    let bare = event(&mut look, "event-without-by-and-op");
    assert_eq!((bare.by, bare.op), (None, None));

    let HostMessage::Refused(refused) = look.at("refused-unknown-reason") else {
        panic!("not a refusal");
    };
    assert_eq!(refused.reason, RefuseReason::Other);

    let HostMessage::Ended(ended) = look.at("ended-unknown-reason") else {
        panic!("not an end");
    };
    assert_eq!(ended.reason, EndReason::Other);

    let HostMessage::Ack(ack) = look.at("ack-unknown-reason") else {
        panic!("not an ack");
    };
    assert_eq!(ack.reason, Some(RejectReason::Other));

    let HostMessage::Welcome(welcome) = look.at("welcome-extra-fields") else {
        panic!("not a welcome");
    };
    assert_eq!(welcome.grace_ms, 120_000);

    let HostMessage::Snapshot(snapshot) = look.at("snapshot-unknown-availability") else {
        panic!("not a snapshot");
    };
    assert_eq!(
        snapshot.queue.upcoming[0].availability.get(orca_protocol::ParticipantId::HOST).state,
        AvailabilityState::Other
    );

    look.assert_all_seen();
}

/// The event fixtures tell one story that starts at the snapshot fixture. This walks the story
/// by hand and compares the queue check on every event with the check of the queue it should
/// leave behind.
#[test]
fn the_event_fixtures_carry_the_right_queue_checks() {
    let id = |n: u128| ItemId::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0000 + n);
    let check = |history: &[u128], current: Option<u128>, upcoming: &[u128], repeat| {
        let history: Vec<ItemId> = history.iter().map(|n| id(*n)).collect();
        let upcoming: Vec<ItemId> = upcoming.iter().map(|n| id(*n)).collect();
        let current = current.map(id);
        Check::of(history.iter(), current.as_ref(), upcoming.iter(), repeat)
    };
    let host = round_trip::<HostMessage>("host", MAX_FRAME_HOST);

    let HostMessage::Snapshot(snapshot) = find(&host, "snapshot") else {
        panic!("not a snapshot");
    };
    assert_eq!(snapshot.queue.check(), check(&[1], Some(2), &[3, 4], RepeatMode::Off));
    assert_eq!(snapshot.queue.len(), 4);

    let HostMessage::Snapshot(idle) = find(&host, "snapshot-idle") else {
        panic!("not a snapshot");
    };
    assert_eq!(idle.queue.check(), check(&[], None, &[], RepeatMode::Off));
    assert!(idle.queue.is_empty());

    let off = RepeatMode::Off;
    let queue = RepeatMode::Queue;
    let story = [
        ("event-added", 412, 42, check(&[1], Some(2), &[5, 6, 3, 4], off)),
        ("event-moved", 413, 43, check(&[1], Some(2), &[5, 4, 6, 3], off)),
        ("event-removed", 414, 44, check(&[1], Some(2), &[5, 4, 3], off)),
        ("event-reordered", 415, 45, check(&[1], Some(2), &[3, 5, 4], off)),
        ("event-repeat", 416, 46, check(&[1], Some(2), &[3, 5, 4], queue)),
        ("event-availability", 417, 46, check(&[1], Some(2), &[3, 5, 4], queue)),
        ("event-transition", 418, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-readiness", 419, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-readiness-failed", 420, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-timeline", 421, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-timeline-pause", 422, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-participant", 423, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        ("event-permissions", 424, 46, check(&[1, 2], Some(3), &[5, 4], queue)),
        // Much later: repeat is off again and everything has played.
        ("event-transition-idle", 500, 47, check(&[1, 2, 3, 5, 4], None, &[], off)),
    ];
    let events = host.iter().filter(|(_, message)| matches!(message, HostMessage::Event(_)));
    assert_eq!(events.count(), story.len(), "an event fixture is missing from the story");
    for (name, seq, rev, expected) in story {
        let HostMessage::Event(envelope) = find(&host, name) else {
            panic!("{name} is not an event");
        };
        assert_eq!(envelope.seq, seq, "{name}");
        assert_eq!(envelope.rev, rev, "{name}");
        assert_eq!(envelope.check, expected, "{name}");
    }
}
