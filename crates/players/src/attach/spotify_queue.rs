// <wtl> project: orca | file: crates/players/src/attach/spotify_queue.rs | author: watchthelight </wtl>
//! Manual additions only, through the queue controls in decision 0030.

use super::{AttachError, CONTROL_PATIENCE, cdp, page_of, script_body, target};
use orca_protocol::ProviderKind;
use serde_json::{Value, json};

/// The service assigns a different uid to each copy of a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    uid: String,
    id: String,
}

impl Entry {
    /// Spotify catalog id, checked before lookup.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Stable only within the player's queue.
    pub fn uid(&self) -> &str {
        &self.uid
    }

    /// The page rechecks both ids and refuses ambiguous removals.
    pub async fn remove(&self) -> Result<(), AttachError> {
        request("dequeue", json!({"uid":self.uid,"id":self.id})).await.map(|_| ())
    }
}

async fn request(op: &str, args: Value) -> Result<Value, AttachError> {
    let target = target(ProviderKind::Spotify).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    let expression = format!("({})(\"{op}\", {args})", script_body(target.control));
    let answer = page.evaluate(&expression, CONTROL_PATIENCE).await?;
    if answer["ok"] != true {
        return Err(AttachError::Refused("Spotify queue unavailable or changed".into()));
    }
    Ok(answer)
}

/// A snapshot in queue order. Reject incomplete snapshots as a whole.
pub async fn read() -> Result<Vec<Entry>, AttachError> {
    parse(&request("queue", Value::Null).await?["entries"])
        .ok_or_else(|| AttachError::Protocol("Spotify queue entries".into()))
}

/// Validate a complete manual queue snapshot, rejecting duplicate entry IDs.
pub fn parse(value: &Value) -> Option<Vec<Entry>> {
    let rows = value.as_array().filter(|rows| rows.len() <= 2000)?;
    let mut seen = std::collections::HashSet::new();
    rows.iter()
        .map(|row| {
            let id = row["id"].as_str()?;
            let uid = row["uid"].as_str()?;
            (id.len() == 22
                && id.bytes().all(|b| b.is_ascii_alphanumeric())
                && (1..=128).contains(&uid.len())
                && uid.bytes().all(|b| b.is_ascii_graphic())
                && seen.insert(uid))
            .then(|| Entry { id: id.into(), uid: uid.into() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_need_distinct_entry_ids() {
        let a = json!({"id":"A".repeat(22),"uid":"one"});
        let b = json!({"id":"A".repeat(22),"uid":"two"});
        assert_eq!(parse(&json!([a, b])).expect("distinct entries").len(), 2);
        assert!(parse(&json!([a, a])).is_none());
        assert!(parse(&json!([a,{"uid":"two","id":"bad"}])).is_none());
        assert!(parse(&json!([{"uid":"","id":"A".repeat(22)}])).is_none());
    }
}
