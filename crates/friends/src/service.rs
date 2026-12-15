// <wtl> project: orca | file: crates/friends/src/service.rs | author: watchthelight </wtl>
//! The report service's routes for friends, online status and listed Pods
//! (services/reports/src/friends.js). Every request is signed with the Orca id.

use std::sync::{Arc, Once};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{FriendsError, Identity, OrcaId};

/// What became of asking someone to be friends. The service answers in two ways, and the
/// interface says which: "request sent" is not true of somebody who is a friend already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Asked {
    /// A request is on its way to them, or was already.
    Sent,
    /// The two are friends: they were before, or the other one had asked first.
    Friends,
}

impl Asked {
    /// Reads the service's answer: `{"friends": true}` or `{"asked": "<id>"}`.
    fn of(answer: &Value) -> Self {
        if answer.get("friends").and_then(Value::as_bool) == Some(true) {
            Self::Friends
        } else {
            Self::Sent
        }
    }
}

/// The service this build talks to.
pub const HOST: &str = "api.orca.watchthelight.org";
const TIMEOUT: Duration = Duration::from_secs(15);
/// Largest picture the service keeps, in bytes.
pub const MAX_PICTURE: usize = 64 * 1024;

/// What the person shows to friends and, for a listed Pod, to anyone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Me {
    pub name: String,
    pub hue: u16,
    /// A WebP file, 64 KB at most.
    pub picture: Option<Vec<u8>>,
    pub show_online: bool,
    /// "Keep our time together" (2.1): the service keeps time together with friends who also
    /// turned it on.
    pub share_stats: bool,
}

/// Someone as the service names them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub hue: u16,
    pub has_picture: bool,
}

/// A friend's Pod, as their friends see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hosting {
    pub provider: String,
    pub people: u8,
    pub seats: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    #[serde(flatten)]
    pub person: Person,
    pub since_ms: u64,
    pub online: bool,
    pub hosting: Option<Hosting>,
    /// The friend turned "Keep our time together" on. A service before 2.1 does not say.
    #[serde(default)]
    pub shares_stats: bool,
    /// When the two last shared a Pod, as the service kept it.
    #[serde(default)]
    pub last_together_ms: Option<u64>,
    /// Days in a row together, as the service keeps it while both share stats.
    #[serde(default)]
    pub streak: u32,
}

/// One of the tracks two friends listened to most.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopTrack {
    pub title: String,
    pub artist: String,
    pub ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopArtist {
    pub artist: String,
    pub ms: u64,
}

/// Time together with one friend, as the service keeps it. `shared` is false while either of
/// the two has "Keep our time together" off; then the rest is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedStats {
    pub shared: bool,
    pub listened_ms: u64,
    pub pods: u64,
    pub first_ms: Option<u64>,
    pub last_ms: Option<u64>,
    pub tracks: Vec<TopTrack>,
    pub artists: Vec<TopArtist>,
    /// Songs both loved.
    pub loved: u64,
    /// Days in a row together now, and the longest run.
    pub streak: u32,
    pub longest: u32,
}

/// The friend someone spent most of a month's Pods with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MostWith {
    #[serde(flatten)]
    pub person: Person,
    pub ms: u64,
}

/// A month on the service: own Pod time and the friend of the month.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    pub month: String,
    pub pod_ms: u64,
    pub most: Option<MostWith>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friends {
    pub friends: Vec<Friend>,
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
}

/// A Pod on the public list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedPod {
    pub host: Person,
    pub provider: String,
    pub people: u8,
    pub seats: u8,
    /// The host is a friend.
    pub friend: bool,
}

/// What a host puts on the list while the Pod is listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The Pod's invitation link. Every join of a listed Pod asks the host.
    pub invitation: String,
    pub provider: String,
    pub people: u8,
    pub seats: u8,
}

/// A friend code and when it stops working.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendCode {
    pub code: String,
    pub expires_ms: u64,
}

/// The routes on one service, signed with one id.
#[derive(Clone, Debug)]
pub struct Service {
    base: String,
    identity: Arc<Identity>,
    client: reqwest::Client,
}

fn install_crypto_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // The provider the rest of Orca uses: it builds without a C compiler.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

fn now_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Service {
    /// The real service, over https.
    pub fn new(identity: Arc<Identity>) -> Result<Self, FriendsError> {
        Self::at(&format!("https://{HOST}"), identity)
    }

    /// Another address, such as `wrangler dev` on this computer for a test.
    pub fn at(base: &str, identity: Arc<Identity>) -> Result<Self, FriendsError> {
        install_crypto_provider();
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|_| FriendsError::Network)?;
        Ok(Self { base: base.trim_end_matches('/').to_owned(), identity, client })
    }

    pub fn id(&self) -> OrcaId {
        self.identity.id()
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<reqwest::Response, FriendsError> {
        let bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        let authorization =
            self.identity.authorization(method.as_str(), path, &bytes, now_seconds());
        let mut request = self
            .client
            .request(method.clone(), format!("{}{path}", self.base))
            .header("authorization", authorization)
            .header("user-agent", concat!("Orca/", env!("CARGO_PKG_VERSION")));
        if method != reqwest::Method::GET {
            request = request.header("content-type", "application/json").body(bytes);
        }
        let response = request.send().await.map_err(|_| FriendsError::Network)?;
        match response.status().as_u16() {
            200..=299 => Ok(response),
            status => {
                let said: Value = response.json().await.unwrap_or(Value::Null);
                let error = said.get("error").and_then(Value::as_str).unwrap_or("").to_owned();
                Err(FriendsError::Refused { status, error })
            }
        }
    }

    async fn read<T: for<'de> Deserialize<'de>>(
        response: reqwest::Response,
    ) -> Result<T, FriendsError> {
        response.json().await.map_err(|_| FriendsError::BadAnswer)
    }

    /// Tells the service the name, color and picture to show, and whether friends see when
    /// this person is online. Makes the person known to the service.
    pub async fn put_me(&self, me: &Me) -> Result<(), FriendsError> {
        let picture = me
            .picture
            .as_ref()
            .filter(|bytes| bytes.len() <= MAX_PICTURE)
            .map(|bytes| data_encoding::BASE64.encode(bytes));
        let body = json!({
            "name": me.name,
            "hue": me.hue,
            "picture": picture,
            "show_online": me.show_online,
            "share_stats": me.share_stats,
        });
        self.call(reqwest::Method::PUT, "/v1/me", Some(body)).await.map(drop)
    }

    /// Deletes everything the service holds about this id.
    pub async fn forget_me(&self) -> Result<(), FriendsError> {
        self.call(reqwest::Method::DELETE, "/v1/me", None).await.map(drop)
    }

    /// Online for 150 s more (when the person shows it), and the Pod listed or not.
    pub async fn here(&self, listing: Option<&Listing>) -> Result<(), FriendsError> {
        let listed = listing.map(|l| {
            json!({ "invitation": l.invitation, "provider": l.provider, "people": l.people, "seats": l.seats })
        });
        self.call(reqwest::Method::POST, "/v1/me/here", Some(json!({ "listed": listed })))
            .await
            .map(drop)
    }

    pub async fn new_code(&self) -> Result<FriendCode, FriendsError> {
        Self::read(self.call(reqwest::Method::POST, "/v1/friends/code", None).await?).await
    }

    /// Asks to be friends with whoever has this code.
    pub async fn ask_by_code(&self, code: &str) -> Result<Asked, FriendsError> {
        let body = json!({ "code": code.trim() });
        let answer = self.call(reqwest::Method::POST, "/v1/friends/ask", Some(body)).await?;
        Ok(Asked::of(&Self::read::<Value>(answer).await?))
    }

    /// Asks to be friends with this id, as from a Pod.
    pub async fn ask_by_id(&self, id: OrcaId) -> Result<Asked, FriendsError> {
        let body = json!({ "id": id.hex() });
        let answer = self.call(reqwest::Method::POST, "/v1/friends/ask", Some(body)).await?;
        Ok(Asked::of(&Self::read::<Value>(answer).await?))
    }

    pub async fn answer(&self, id: OrcaId, accept: bool) -> Result<(), FriendsError> {
        let body = json!({ "id": id.hex(), "accept": accept });
        self.call(reqwest::Method::POST, "/v1/friends/answer", Some(body)).await.map(drop)
    }

    /// Ends a friendship, or takes back a request.
    pub async fn unfriend(&self, id: OrcaId) -> Result<(), FriendsError> {
        let path = format!("/v1/friends/{id}");
        self.call(reqwest::Method::DELETE, &path, None).await.map(drop)
    }

    pub async fn friends(&self) -> Result<Friends, FriendsError> {
        Self::read(self.call(reqwest::Method::GET, "/v1/friends", None).await?).await
    }

    /// A friend's picture, or a listed host's. `None` when there is none.
    pub async fn picture(&self, id: OrcaId) -> Result<Option<Vec<u8>>, FriendsError> {
        let path = format!("/v1/people/{id}/picture");
        match self.call(reqwest::Method::GET, &path, None).await {
            Ok(response) => {
                let bytes = response.bytes().await.map_err(|_| FriendsError::Network)?;
                Ok((bytes.len() <= MAX_PICTURE).then(|| bytes.to_vec()))
            }
            Err(FriendsError::Refused { status: 404, .. }) => Ok(None),
            Err(other) => Err(other),
        }
    }

    pub async fn listed(&self) -> Result<Vec<ListedPod>, FriendsError> {
        #[derive(Deserialize)]
        struct List {
            pods: Vec<ListedPod>,
        }
        let list: List =
            Self::read(self.call(reqwest::Method::GET, "/v1/listed", None).await?).await?;
        Ok(list.pods)
    }

    /// Sends running totals of Pods. Each is whole, so sending one twice changes nothing.
    pub async fn together(
        &self,
        pods: &[(String, crate::together::PodTally)],
    ) -> Result<(), FriendsError> {
        let rows: Vec<Value> = pods
            .iter()
            .map(|(key, tally)| {
                let with: Vec<Value> = tally
                    .with
                    .iter()
                    .map(|(id, pair)| {
                        let tracks: Vec<Value> = pair
                            .tracks
                            .iter()
                            .map(|(track, t)| {
                                json!({ "track": track, "title": t.title, "artist": t.artist, "ms": t.ms })
                            })
                            .collect();
                        json!({
                            "id": id, "ms": pair.ms, "tracks": tracks,
                            "loved": pair.loved.iter().take(60).collect::<Vec<_>>(),
                            // The service takes three days a Pod: the last three.
                            "days": pair.days.iter().rev().take(3).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                json!({
                    "pod": key, "first_ms": tally.first_ms, "last_ms": tally.last_ms,
                    "ms": tally.ms.min(tally.last_ms - tally.first_ms + 60_000),
                    "month": tally.month, "with": with,
                })
            })
            .collect();
        self.call(reqwest::Method::POST, "/v1/together", Some(json!({ "pods": rows })))
            .await
            .map(drop)
    }

    /// Sends the counts this computer kept before 2.1 (`Ledger::import_rows`), once. Each
    /// person is an "import" Pod of their own, with their own first and last time; the service
    /// keeps the larger of the two friends' imports, so both sending it counts it once.
    pub async fn import(&self, rows: &[crate::together::ImportRow]) -> Result<(), FriendsError> {
        for group in rows.chunks(crate::together::IMPORT_AT_ONCE) {
            let pods: Vec<Value> = group
                .iter()
                .map(|r| {
                    json!({
                        "pod": "import", "first_ms": r.first_ms, "last_ms": r.last_ms, "ms": 0,
                        "with": [{ "id": r.id.hex(), "ms": r.ms, "pods": r.pods, "tracks": [] }],
                    })
                })
                .collect();
            self.call(reqwest::Method::POST, "/v1/together", Some(json!({ "pods": pods }))).await?;
        }
        Ok(())
    }

    /// Time together with one friend.
    pub async fn stats(&self, id: OrcaId) -> Result<SharedStats, FriendsError> {
        let path = format!("/v1/friends/{id}/stats");
        Self::read(self.call(reqwest::Method::GET, &path, None).await?).await
    }

    /// Own Pod time in a month (YYYY-MM) and the friend of the month.
    pub async fn summary(&self, month: &str) -> Result<Summary, FriendsError> {
        let path = format!("/v1/me/summary?month={month}");
        Self::read(self.call(reqwest::Method::GET, &path, None).await?).await
    }

    /// The invitation of a listed Pod. Dialing it asks the host.
    pub async fn ask_to_join(&self, host: OrcaId) -> Result<String, FriendsError> {
        #[derive(Deserialize)]
        struct Given {
            invitation: String,
        }
        let path = format!("/v1/listed/{host}/ask");
        let given: Given = Self::read(self.call(reqwest::Method::POST, &path, None).await?).await?;
        Ok(given.invitation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_to_asking_says_whether_a_request_went_out_or_the_two_are_friends() {
        assert_eq!(Asked::of(&json!({ "asked": "0f" })), Asked::Sent);
        assert_eq!(Asked::of(&json!({ "friends": true })), Asked::Friends);
        assert_eq!(Asked::of(&json!({ "friends": false })), Asked::Sent);
        assert_eq!(serde_json::to_value(Asked::Friends).ok(), Some(json!("friends")));
        assert_eq!(serde_json::to_value(Asked::Sent).ok(), Some(json!("sent")));
    }
}
