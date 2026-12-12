// <wtl> project: orca | file: crates/protocol/tests/vectors.rs | author: watchthelight </wtl>
//! Checks this crate against `fixtures/v1/vectors.json`.
//!
//! The derived values in that file were computed by `scripts/checks/protocol_vectors.py`, a
//! second implementation written from the documents with other libraries (argon2-cffi, the
//! blake3 Python package, Python's own base64). Agreement here means the Rust code and that
//! script derive the same keys, proofs, ticket text and queue checks.

use std::fs;
use std::path::Path;

use data_encoding::HEXLOWER;
use orca_protocol::invite::{
    Code, SECRET_LEN, Ticket, admission_key, admission_proof, code_proof, match_number, stretch,
};
use orca_protocol::{Check, ItemId, RepeatMode};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
struct Vectors {
    stretch: Vec<StretchVector>,
    proofs: Vec<ProofVector>,
    tickets: Vec<TicketVector>,
    checks: Vec<CheckVector>,
}

#[derive(Deserialize)]
struct StretchVector {
    code: String,
    utc_day: u64,
    doorbell_secret: String,
    code_key: String,
}

#[derive(Deserialize)]
struct ProofVector {
    exported: String,
    code_key: String,
    invitation_secret: String,
    code_proof: String,
    admission_key: String,
    admission_proof: String,
    match_number: u16,
}

#[derive(Deserialize)]
struct TicketVector {
    host: String,
    invitation_secret: String,
    relay: Option<String>,
    text: String,
}

#[derive(Deserialize)]
struct CheckVector {
    name: String,
    history: Vec<Uuid>,
    current: Option<Uuid>,
    upcoming: Vec<Uuid>,
    repeat: RepeatMode,
    check: Check,
}

fn vectors() -> Vectors {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join("v1").join("vectors.json");
    serde_json::from_slice(&fs::read(path).expect("read vectors")).expect("parse vectors")
}

fn bytes<const N: usize>(hex: &str) -> [u8; N] {
    let decoded = HEXLOWER.decode(hex.as_bytes()).expect("lower-case hex");
    decoded.try_into().unwrap_or_else(|v: Vec<u8>| panic!("{} bytes, expected {N}", v.len()))
}

#[test]
fn codes_stretch_to_the_same_keys() {
    let vectors = vectors();
    assert!(vectors.stretch.len() >= 3);
    for vector in vectors.stretch {
        let code = Code::parse(&vector.code).expect("code");
        let stretched = stretch(&code, vector.utc_day).expect("stretch");
        assert_eq!(HEXLOWER.encode(&stretched.doorbell_secret), vector.doorbell_secret);
        assert_eq!(HEXLOWER.encode(&stretched.code_key), vector.code_key);
    }
}

#[test]
fn proofs_and_match_numbers_agree() {
    let vectors = vectors();
    assert!(vectors.proofs.len() >= 2);
    for vector in vectors.proofs {
        let exported: [u8; 32] = bytes(&vector.exported);
        let secret: [u8; SECRET_LEN] = bytes(&vector.invitation_secret);
        assert_eq!(
            HEXLOWER.encode(&code_proof(&bytes(&vector.code_key), &exported).0),
            vector.code_proof
        );
        assert_eq!(HEXLOWER.encode(&admission_key(&secret)), vector.admission_key);
        assert_eq!(HEXLOWER.encode(&admission_proof(&secret, &exported).0), vector.admission_proof);
        assert_eq!(match_number(&exported), vector.match_number);
    }
}

#[test]
fn tickets_have_the_same_text() {
    let vectors = vectors();
    assert!(vectors.tickets.len() >= 3);
    for vector in vectors.tickets {
        let ticket = Ticket {
            host: bytes(&vector.host),
            secret: bytes(&vector.invitation_secret),
            relay: vector.relay.clone(),
        };
        assert_eq!(ticket.encode().expect("encode"), vector.text);
        assert_eq!(Ticket::decode(&vector.text).expect("decode"), ticket);
    }
}

#[test]
fn queue_checks_agree() {
    let vectors = vectors();
    assert!(vectors.checks.len() >= 10);
    for vector in vectors.checks {
        let history: Vec<ItemId> = vector.history.into_iter().map(ItemId).collect();
        let upcoming: Vec<ItemId> = vector.upcoming.into_iter().map(ItemId).collect();
        let current = vector.current.map(ItemId);
        let ours = Check::of(history.iter(), current.as_ref(), upcoming.iter(), vector.repeat);
        assert_eq!(ours, vector.check, "{}", vector.name);
    }
}
