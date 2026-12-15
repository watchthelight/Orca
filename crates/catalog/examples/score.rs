// <wtl> project: orca | file: crates/catalog/examples/score.rs | author: watchthelight </wtl>
//! What the matcher says about tracks handed to it, for `scripts/probes/cross-match.mjs`.
//!
//! Reads lines of JSON from standard input, each `{"wanted": Track, "candidates": [Track]}`,
//! and writes one line for each: the verdict on every candidate in the order given, and which
//! of them a lookup would take. It asks nobody and plays nothing.

use std::io::{self, BufRead, Write};

use orca_catalog::matching::score;
use orca_protocol::{AvailabilityState, Track};
use serde_json::{Value, json};

fn rank(state: AvailabilityState) -> u8 {
    match state {
        AvailabilityState::Matched => 2,
        AvailabilityState::Alternative => 1,
        _ => 0,
    }
}

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let read = |value: Option<&Value>| -> Option<Track> {
            serde_json::from_value(value?.clone()).ok()
        };
        let asked: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let Some(wanted) = read(asked.get("wanted")) else {
            writeln!(out, "{}", json!({ "error": "no wanted track on this line" }))?;
            continue;
        };
        let candidates: Vec<Track> = asked
            .get("candidates")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(|one| read(Some(one))).collect())
            .unwrap_or_default();
        let verdicts: Vec<_> = candidates.iter().map(|one| score(&wanted, one)).collect();
        // The best one wins and the first of equals, as in the resolver.
        let mut taken: Option<usize> = None;
        for (at, verdict) in verdicts.iter().enumerate() {
            let better = taken.is_none_or(|have| {
                (rank(verdict.state), verdict.confidence)
                    > (rank(verdicts[have].state), verdicts[have].confidence)
            });
            if rank(verdict.state) > 0 && better {
                taken = Some(at);
            }
        }
        let told: Vec<_> = verdicts
            .iter()
            .map(|verdict| json!({ "state": verdict.state, "confidence": verdict.confidence }))
            .collect();
        writeln!(out, "{}", json!({ "taken": taken, "verdicts": told }))?;
    }
    Ok(())
}
