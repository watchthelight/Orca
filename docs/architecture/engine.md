<!-- <wtl> project: orca | file: docs/architecture/engine.md | author: watchthelight </wtl> -->
# Engine: crates and the contracts between them

Everything that makes a Pod work lives in Rust crates that know nothing about Tauri. The desktop
shell calls one of them, `orca-engine`, and shows what it reports. This page fixes what each crate
owns and the interface it offers, so that they can be written side by side.

## Crates

| Crate | Owns | Depends on |
| --- | --- | --- |
| `orca-protocol` | Messages, framing, clock packets, invitation formats and proofs | |
| `orca-queue` | The queue as one line with a mark: the host's edits, the guest's copy, the check | protocol |
| `orca-sync` | Clock filter for the guest, drift controller for both sides | protocol |
| `orca-session` | Host and guest state machines. No sockets, no clock, no player: inputs in, outputs out | protocol, queue, sync |
| `orca-transport` | The link over iroh, the Pod endpoint, the doorbell, invitation secrets and their limits, a link in memory for tests | protocol |
| `orca-players` | The `Player` trait, the Windows media controls adapter for Spotify and TIDAL, local volume, a simulated player | protocol |
| `orca-catalog` | The `Catalog` trait, TIDAL and Spotify web API clients, sign-in, link parsing, matching with confidence | protocol |
| `orca-engine` | The running Pod: tasks that connect session, transport, player and catalog, and the commands and state the interface sees | all of the above |

`orca-session` decides. `orca-engine` only carries: it feeds the session with what arrives and does
what the session says. A rule about the Pod that is found in `orca-engine` is in the wrong place.

## Time

- Host time is microseconds on the host's monotonic clock, zero when the Pod was created
  (`orca_protocol::HostMicros`). The session crates take it as a number. Only `orca-engine` reads a
  clock.
- The guest turns its own monotonic clock into host time with the offset from `orca-sync`.
- Each engine also notes what the wall clock read when its own clock was zero. The host sends
  that as `created_unix_ms`. The guest uses both readings only to say the clock offset as a
  difference of wall clocks (docs/architecture/synchronization.md).
- `orca-session` is told the time with every call and never waits, so its tests need no runtime:
  they move a number forward. Tests of the tasks in `orca-engine` run on `tokio::time` with the
  clock paused. Either way a test that covers ten minutes of a Pod takes milliseconds.

## Session contract

One object per role. Each holds the session state machine and the follower for that side's own
player, and passes what one of them decides to the other before it returns. The engine calls a
method when something happened and carries out the effects it gets back, in the order given.

```rust
pub enum HostEffect  { Session(HostOutput),  Player(Order) }
pub enum GuestEffect { Session(GuestOutput), Player(Order) }

pub enum HostOutput {
    Send(HostMessage),        // to the guest
    Close(u32),               // the guest's connection, after what was sent before it
    SeatFree,                 // PodListener::release_seat
    Refuse(RefuseReason),     // the join that was waiting for the host's answer
    Over(EndReason),          // the Pod is over, nothing more will come
}
pub enum GuestOutput {
    Send(GuestMessage),
    Datagram([u8; PING_LEN]), // a clock ping
    Close(u32),
    Redial,                   // connect again, then call `connected`
    Answered { op, outcome, reason },    // an intent got its answer: for the interface
    Over(Finish),
}

pub enum Order {
    Do { id: u64, command: Command },    // Load { item, start_ms }, Play, Pause, Seek { position_ms }
    Abandon { id: u64 },                 // took too long and counts as failed: stop waiting
}
pub enum Answer {
    Loaded { took_ms, position_ms, duration_ms, preview, track },
    LoadFailed(LoadFailure),
    Ok,
    Failed,
}
pub struct Observed {
    pub state: PlayerState,
    pub track: Option<u64>,              // equal for two reports exactly when they show one track
    pub position: Option<(u32, u64)>,    // milliseconds, and when on this side's clock
}
```

There is never more than one `Order::Do` under way. The engine runs it against the `Player`,
answers with `done(now, id, answer)`, and gets the next one from that call. A load has 30 seconds
and any other command 6 before `Abandon` comes, so the adapter's own time limits have to be
shorter. `Observed.track` and `Answer::Loaded.track` are a fingerprint the engine makes from what
the player reports about the track (title, artists, length). The session never sees a title.

The host's time is the Pod's time. The guest's methods take the guest's own monotonic clock, and
`GuestSide` converts with the clock estimate it keeps.

```rust
impl HostSide {
    pub fn new(config: HostConfig, tuning: Tuning, now: HostMicros) -> Self;

    // Somebody wants in. `Door` says what to do with that connection.
    pub fn knock(&mut self, now, key: Key, hello: &Hello) -> (Door, Vec<HostEffect>);
    pub fn proof(&mut self, now, key: Key, hello: &Hello, proven: Proven) -> (Door, Vec<HostEffect>);
    pub fn answer(&mut self, now, admit: bool) -> (Option<Door>, Vec<HostEffect>);
    pub fn knock_gone(&mut self);

    // The guest's link. Messages arrive decoded and validated.
    pub fn receive(&mut self, now, message: GuestMessage) -> Vec<HostEffect>;
    pub fn link_lost(&mut self, now) -> Vec<HostEffect>;
    pub fn violation(&mut self, now) -> Vec<HostEffect>;

    // What the host does in Orca.
    pub fn act(&mut self, now, action: Action) -> (Result<Outcome, RejectReason>, Vec<HostEffect>);
    pub fn set_permissions(&mut self, now, permissions: Permissions) -> Vec<HostEffect>;
    pub fn set_confirm_everyone(&mut self, on: bool);
    pub fn remove_guest(&mut self, now) -> Vec<HostEffect>;
    pub fn end(&mut self, now, reason: EndReason) -> Vec<HostEffect>;

    // The host's own player.
    pub fn saw(&mut self, now, observed: Observed) -> Vec<HostEffect>;
    pub fn done(&mut self, now, id: u64, answer: Answer) -> Vec<HostEffect>;
    pub fn set_playable(&mut self, now, item: ItemId, playable: Playable) -> Vec<HostEffect>;
    pub fn set_following(&mut self, now, following: bool) -> Vec<HostEffect>;
    pub fn resync(&mut self, now) -> Vec<HostEffect>;
    pub fn set_tuning(&mut self, tuning: Tuning);
    pub fn set_start_delay_guess(&mut self, ms: i32);

    // Time.
    pub fn deadline(&self) -> Option<HostMicros>;
    pub fn tick(&mut self, now) -> Vec<HostEffect>;

    // For the interface.
    pub fn session(&self) -> &HostSession;       // queue, timeline, participants, permissions
    pub fn status(&self, now) -> FollowStatus;   // lock state, error, corrections, learned times
    pub fn playable(&self, item: ItemId) -> Playable;
}

pub enum Door {
    Refuse(RefuseReason),     // send `refused` on that connection and close it with code 2
    Open,                     // the connection is the guest's: PodListener::admitted(key)
    Proof,                    // Incoming::check_admission, then `proof`
    Ask { wait_ms: u32 },     // send `pending`, ask the host, then `answer`
}

impl GuestSide {
    pub fn new(config: GuestConfig, tuning: Tuning) -> Self;

    // The link to the host.
    pub fn connected(&mut self, now, proof: Option<Proof>) -> Vec<GuestEffect>;
    pub fn link_lost(&mut self, now) -> Vec<GuestEffect>;
    pub fn receive(&mut self, now, message: HostMessage) -> Vec<GuestEffect>;
    pub fn datagram(&mut self, now, bytes: &[u8]) -> Vec<GuestEffect>;

    // What the guest does in Orca.
    pub fn intend(&mut self, now, op: OpId, action: Action) -> Vec<GuestEffect>;
    pub fn leave(&mut self, now) -> Vec<GuestEffect>;
    pub fn refetch(&mut self, now) -> Vec<GuestEffect>;
    pub fn reset_clock(&mut self, now) -> Vec<GuestEffect>;
    pub fn set_clock_config(&mut self, config: ClockConfig);

    // The guest's own player, time and the interface: as on the host.
}
```

When a guest is let in, the effects that come with `Door::Open` hold the participant event,
`welcome` and the snapshot in the order they have to be sent. The engine sleeps until
`deadline()`, calls `tick(now)`, and asks for the deadline again after every call, because any
call can move it.

The engine answers the guest's clock pings itself with `Ping::answer(received, sent)`: the host
time the datagram arrived and the host time the answer leaves. Nothing the session knows goes
into that answer, so `HostSide` has no method for it.

## Transport contract

```rust
pub struct Config {
    pub relays: Relays,          // Public (iroh's default relays), Disabled (tests), or a list of URLs
    pub relay_only: bool,        // tests: never use a direct path
}

// Host side: one per Pod, with a fresh random key.
impl PodListener {
    pub async fn bind(config: &Config) -> Result<Self, TransportError>;
    pub fn key(&self) -> [u8; 32];
    /// Waits until the endpoint can be reached from outside (home relay known), or the time is up.
    pub async fn ready(&self, wait: Duration) -> bool;
    /// Makes the invitation link. One link secret is open at a time; a second call replaces it.
    pub fn open_link(&self) -> Result<String, TransportError>;        // "orca://join/<ticket>"
    /// Draws a code and answers at its doorbell. An older code stops working at once.
    pub async fn open_code(&self, lifetime: Duration) -> Result<Code, TransportError>;
    /// Doorbell closed, every open secret forgotten.
    pub fn cancel_invitations(&self);
    /// The next connection that sent a well-formed `hello` in time. `None` when closed.
    pub async fn accept(&self) -> Option<Incoming>;
    /// The guest was let in: close the doorbell, forget the secrets, talk to this key only.
    pub fn admitted(&self, key: [u8; 32]);
    /// The seat is free again. New invitations can be made.
    pub fn release_seat(&self);
    /// What happened to invitations without anyone asking: code expired, code burned after wrong
    /// attempts, all invitations revoked after failed admissions.
    pub fn notices(&self) -> tokio::sync::mpsc::UnboundedReceiver<Notice>;
    pub async fn close(self);
}

impl Incoming {
    pub fn remote_key(&self) -> [u8; 32];
    pub fn hello(&self) -> &Hello;
    /// Four digits both sides can compare. Computed from this connection, never sent.
    pub fn match_number(&self) -> u16;
    /// Checks the proof in `hello` against the open secrets, in constant time. A valid pass is
    /// used up. A wrong proof is counted. Called once, and only when the session reaches that rule.
    pub fn check_admission(&mut self) -> Admission;     // Link, Code or Invalid
    pub fn accept(self) -> Link;
    /// Sends `refused` and closes with code 2.
    pub async fn refuse(self, reason: RefuseReason);
}

// Guest side: one per Pod, with a fresh random key that is kept for coming back.
impl GuestEndpoint {
    pub async fn bind(config: &Config) -> Result<Self, TransportError>;
    /// Code: stretch for three days, ring the doorbell, take the ticket, dial the Pod.
    /// Link or ticket: dial the Pod. Relays outside the configured list are ignored.
    pub async fn dial(&self, invitation: &Invitation) -> Result<Dialed, DialError>;
    /// Back to the seat held for this endpoint's key.
    pub async fn redial(&self, host: &HostAddress) -> Result<Dialed, DialError>;
    pub async fn close(self);
}

pub struct Dialed {
    pub link: Link,
    pub proof: Option<Proof>,    // the admission proof for `hello`; `None` after `redial`
    pub match_number: u16,
    pub host: HostAddress,       // key and relay, for `redial`
}

// Both sides. Cheap to clone. Works the same over iroh and in memory.
impl Link {
    pub fn remote_key(&self) -> [u8; 32];
    /// One whole frame as `orca_protocol::frame::encode` made it.
    pub async fn send(&self, frame: Vec<u8>) -> Result<(), LinkError>;
    /// The payload of the next frame. The size limit follows the reader's role.
    pub async fn recv(&self) -> Result<Vec<u8>, LinkError>;
    pub fn send_datagram(&self, bytes: &[u8]) -> Result<(), LinkError>;
    pub async fn recv_datagram(&self) -> Result<Vec<u8>, LinkError>;
    pub fn path(&self) -> PathReport;                    // kind and round-trip time, as read
    pub fn watch_path(&self) -> tokio::sync::watch::Receiver<PathReport>;
    pub fn close(&self, code: u32);
    pub async fn closed(&self) -> Closed;                // who closed, with which code, or lost
}

/// Two ends of a link in memory, with delay, jitter, loss and outages per direction.
pub fn memory_pair(conditions: Conditions) -> (Link, Link, MemoryControl);
```

`PathKind` is `Direct`, `Local`, `Relayed` or `Unavailable`, computed as
[transport.md](transport.md) says. Limits and lifetimes are the ones in
[invitations.md](invitations.md). The session applies the admission rules in their order and calls
`check_admission` only when it gets to the proof.

## Player contract

```rust
pub struct Observation {
    pub state: PlayerState,                  // absent, idle, loading, playing, paused, error
    pub track: Option<ObservedTrack>,        // title, artists, album, duration as the player reports
    pub position: Option<Position>,          // what the player last published
    pub changed: u64,                        // counts publications, so a watcher can tell two apart
}
pub struct Position { pub ms: u32, pub at: Instant }     // `at`: when the player published it

impl Observation {
    /// Where the player is now: the published position, carried forward while it plays.
    pub fn position_at(&self, now: Instant) -> Option<u32>;
}

pub struct LoadRequest {
    pub id: String,              // the provider's track id
    pub steps: u32,              // TIDAL: `next` presses after the album starts. Spotify: 0
    pub start_ms: u32,           // where to hold it
    pub expect: Expect,          // title, artists and duration, to tell a wrong track
}

#[async_trait]
pub trait Player: Send + Sync + std::fmt::Debug {
    fn provider(&self) -> ProviderKind;
    fn capabilities(&self) -> Vec<Capability>;
    fn observe(&self) -> Observation;
    fn watch(&self) -> tokio::sync::watch::Receiver<Observation>;
    /// Loads exactly this track and leaves it paused at `start_ms`, silent on the way there.
    async fn load(&self, request: &LoadRequest) -> Result<Loaded, LoadError>;
    async fn play(&self) -> Result<(), CommandError>;
    async fn pause(&self) -> Result<(), CommandError>;
    async fn seek(&self, position_ms: u32) -> Result<(), CommandError>;
    /// The player's volume, 0.0 to 1.0: its own slider through its page, or else its level in
    /// the Windows mixer.
    async fn volume(&self) -> Option<f32>;
    async fn set_volume(&self, level: f32) -> Result<(), CommandError>;
}
```

`LoadError` maps onto `orca_protocol::LoadFailure`: `Player`, `Timeout`, `Mismatch`, `Unavailable`.
`Loaded` carries how long the load took. The adapters keep to the routes of
[decision 0002](../decisions/0002-published-interfaces-only.md): media controls, link schemes, the
audio session. A load first asks the player's own page for the track
([decision 0007](../decisions/0007-attach-to-the-players.md)) and takes the link when the player
runs without its debugging port or the page cannot do it. Play, pause, seek and volume do the same
([decision 0011](../decisions/0011-the-players-own-controls.md)): the page first, the media
controls and the mixer for a press the page cannot do.

## Catalog contract

```rust
pub struct CatalogTrack {
    pub track: Track,                // protocol type, with this provider's id in `refs`
    pub album_id: Option<String>,
    pub steps: Option<u32>,          // TIDAL: place in the album's play order, counted from 0
    pub artwork: Option<String>,     // https address of the cover
}

#[async_trait]
pub trait Catalog: Send + Sync + std::fmt::Debug {
    fn provider(&self) -> ProviderKind;
    /// Whether lookups can work right now: signed in, or development credentials present.
    fn ready(&self) -> bool;
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError>;
    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError>;
    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError>;
}

/// A track address somebody pasted: a web link or an app link of either service.
pub fn parse_track_link(text: &str) -> Option<ProviderRef>;

impl Resolver {
    pub fn new(catalog: Arc<dyn Catalog>) -> Self;
    /// Finds this side's version of a track: by its own id, then by ISRC, then by text.
    pub async fn resolve(&self, wanted: &Track) -> Resolution;
}
pub struct Resolution {
    pub availability: Availability,      // matched, alternative or unavailable, with confidence
    pub found: Option<CatalogTrack>,
}
```

A different recording of the same song (live, remaster, radio edit, extended mix, cover,
instrumental, acoustic, re-recording) is never returned as `matched`. It is an `alternative`, and
the interface offers it. Client secrets do not ship: a development build may read them from the
environment, a released build signs the listener in with the authorization-code flow and PKCE and
keeps the refresh token in the Windows credential store.

## What is simulated and what is live

Every crate has a stand-in for tests: `memory_pair`, `SimPlayer`, `SimCatalog`. A result obtained
with one of them is reported as "Passed simulation" and never as a live integration.
