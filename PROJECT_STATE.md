<!-- <wtl> project: orca | file: PROJECT_STATE.md | author: watchthelight </wtl> -->
# Orca project state

Last updated: 2026-12-12.

## Current gate

**G1, architecture and protocol**, is still open on one document: the threat model (#16). The
rest of G1 is written and tested. G0 closed on 2026-12-11.

On 2026-12-11 the owner asked for the app to be built through to an end-to-end test without a stop
at each gate. Work that belongs to G2 (the interface), G3 (the vertical slice) and G4 (the real
players) is therefore under way alongside G1, and is listed below under the gate it belongs to.

What runs today: the app opens on its home screen and shows which player is running. It cannot
create or join a Pod yet, and the screen says so.

## Waiting on the owner

None of these stops the build. Items 1 to 4 have to be settled before G4 can finish.

| # | What | Issue |
| --- | --- | --- |
| 1 | Decide on the terms risk of connecting Spotify and TIDAL. Both providers' developer terms have clauses against combining services. | #1 |
| 2 | Register a Spotify developer app (Premium owner, loopback redirect URI) and pass on the client id. | #2 |
| 3 | Add a redirect URI to the TIDAL developer app "Orca". | #3 |
| 4 | The TIDAL account on the development machine plays previews only. A subscribed account is needed for real tests. | #4 |
| 5 | Approve a hostname and a static page for https invitation links, or leave them out. | #6 |
| 6 | Code signing: builds are unsigned until a certificate exists. | #7 |
| 7 | Say whether NotchPixel's source exists somewhere this machine cannot see. Only the installed Store package was found. | docs/research/notchpixel.md |
| 8 | Say whether Attune's live path (restart both players and inject script) should be run once for comparison. Default: not run. | docs/research/attune.md |
| 9 | Which of the two listeners is on which service, and is the Spotify account Premium? It decides which pairings get tested first. | |
| 10 | Say whether the icon built from the hand-corrected orca picture is right. | docs/design/identity/ |
| 11 | A second Windows machine on another network, for the link test between two homes. | |
| 12 | Where the orca picture comes from, and whether the Spotify and TIDAL marks may be shown. The repository is public now, so this comes first. | docs/LICENSING.md |

## Completed work

### G0, research and repository initialization

| Directive item | Result | Evidence |
| --- | --- | --- |
| Create private GitHub repository | done: `watchthelight/Orca`, `main` protected against force pushes and deletion. Made public on 2026-12-12 on the owner's instruction, after a scan of the whole history. | docs/LEDGER.md |
| Clone and inspect Attune | done: commit `021aa7c0`, built, 207 Rust and 262 Node tests pass against mocked players; live path not run | docs/research/attune.md |
| Locate PixelDock | the app is NotchPixel; only the installed Store package was found, no source; limitation recorded | docs/research/notchpixel.md |
| Research Luminous and Liquify | done | docs/research/visual-references.md |
| Research continuous-corner geometry | done; fitted values are marked DERIVED and get verified in G2 | docs/research/continuous-corners.md |
| Establish provider feasibility | done for what could be tested: media controls and link loading passed live on both players, TIDAL catalog API passed live; Spotify Web API not tested | docs/research/provider-capabilities.md, docs/research/provider-interfaces.md |
| Document licensing constraints | done. The owner chose the MIT license on 2026-12-12 (#5). | LICENSE, docs/LICENSING.md, docs/decisions/0001-no-attune-code.md |
| Establish baseline architecture | done | ARCHITECTURE.md |
| Initialize engineering records and CI | done: this file, the ledger, decision records, CI lint gate, issue templates, milestones G0 to G8, issues #1 to #19 | .github/workflows/ci.yml |

### G1, architecture and protocol

| Item | Result | Evidence |
| --- | --- | --- |
| Technology stack | decision 0004; Rust 1.99.1 pinned; workspace created | rust-toolchain.toml, Cargo.toml |
| Peer transport (#11) | QUIC through iroh 1.7.0 with its port mapper compiled out; a spike first, then the crate | docs/decisions/0005-peer-transport.md, docs/architecture/transport.md, spikes/link, crates/transport |
| Codes without a server of our own (#12) | a doorbell endpoint derived from the code hands out a one-time pass; links carry a token | docs/decisions/0006-invitations-without-a-server.md, docs/architecture/invitations.md |
| Session protocol (#13) | version 1, typed, with reference fixtures and vectors | docs/architecture/protocol.md, crates/protocol |
| Queue consistency model (#14) | written and implemented; a property test replays the host's events on a guest queue | docs/architecture/queue.md, crates/queue |
| Synchronization (#15) | designed, implemented and Passed simulation with all four pairings of two stand-in players. Against the real players: Not tested | docs/architecture/synchronization.md, crates/sync, crates/session |
| Contracts between the engine crates | written | docs/architecture/engine.md |
| Threat model (#16) | not written | |

### G2, interface (in part)

The owner replaced the first visual direction on 2026-12-11. His corrections are kept word for word
in docs/prompts/interface-language-correction.md and docs/prompts/design-intervention.md.

| Item | Result | Evidence |
| --- | --- | --- |
| Tauri shell with a loading window (#20) | done, captured and timed | docs/evidence/startup/README.md |
| Sunrise home and settings screens, custom title bar, one catalog of interface strings | done | apps/desktop/src |
| Player presence on the home screen | done through the Windows media controls | apps/desktop/src-tauri/src/players.rs |
| Icon and title-bar mark from the owner's picture | done, waiting for his word (item 10 above) | scripts/design/mark.py, docs/media/icon-sizes.png |
| Hosting, join and player screens, the artwork environment, compact player, tray | not built | |
| Text at 150 percent (#17), corner primitive (#18), second layout (#19) | not done | |
| Design documents under docs/design | not written | |

### G3 and G4, engine (in part)

| Crate | What it is | How far it is proven |
| --- | --- | --- |
| `crates/transport` | the encrypted link, the invitations, the doorbell, and a link in memory for tests | 43 tests Passed simulation; 18 tests over real iroh on loopback Passed live; `live_relay` Passed live once (one machine, public relay and lookup, path Direct). A relayed path and two networks: Not tested |
| `crates/players` | the real players through media controls, links and the audio session, and a simulated player | 37 tests Passed simulation; load, play, pause, seek and volume Passed live on both players; return of window focus Partially supported |
| `crates/catalog` | TIDAL and Spotify catalog clients, track matching, sign-in with PKCE | 120 tests Passed simulation; TIDAL token, search, ISRC lookup and matching Passed live with client credentials; every Spotify call Not tested; sign-in against the real services Not tested |
| `crates/queue` | the Pod queue | 14 tests Passed simulation |
| `crates/sync` | clock estimate, drift controller, latency estimate, tuning | 19 tests Passed simulation |
| `crates/session` | host and guest state machines, the follower that keeps one player on the timeline, and one object per side that joins the two | 40 tests Passed simulation, among them a Pod with both sides over a simulated link in all four pairings of a Spotify-like and a TIDAL-like stand-in |
| the engine that joins them | | not created |

## Pending work

1. The engine: session, transport, player and catalog joined; two engines with simulated players
   over the link in memory, then over the real link.
2. Commands and events in the shell, and the hosting, join and player screens.
3. Two copies of the app on this machine, host on Spotify and guest on TIDAL.
4. docs/architecture/threat-model.md (#16) and the design documents.
5. Release workflow: installer and portable exe built by GitHub Actions from a tag, with checksums,
   as a release draft that the owner publishes.
6. G5 to G8 as the directive lists them.

## Blockers

Nothing blocks the items above. For the end of G4:

- No Spotify developer app, so no Spotify catalog access (#2). Until then a Spotify listener cannot
  search, and a track added from TIDAL cannot be found on the Spotify side.
- No redirect URI on the TIDAL app, so no sign-in flow for a shipped build (#3).
- TIDAL plays previews only on the development machine (#4).
- The terms question is open (#1).
- A link between two homes needs a second machine (item 11 above).

## Architectural decisions

| Record | Decision |
| --- | --- |
| 0001 | No Attune code. It has no license. Orca is an independent implementation. |
| 0002 | Players are driven only through published interfaces: Windows media controls, registered link schemes, Core Audio sessions, official web APIs. No injection, no private endpoints. |
| 0003 | Each peer shows its own provider's artwork and text. Only ISRC, plain text, opaque ids and timing cross between peers. No audio, no artwork. |
| 0004 | Tauri 2, Rust, Svelte 5, TypeScript, Vite. Text rendering at 150 percent is tested before the design is fixed; Electron is the fallback if it fails. |
| 0005 | The peer link is QUIC through iroh, relay first and then a direct path. iroh's port mapper is compiled out, so no router is ever reconfigured. |
| 0006 | A six-character code works without a server of our own: a doorbell endpoint derived from the code gives out a one-time pass. Links carry a token. |

Fixed rules and the component map are in ARCHITECTURE.md. What each crate offers the others is in
docs/architecture/engine.md, and docs/HOW-IT-WORKS.md walks through the code in plain words.

## Provider capabilities

Spotify 1.3.13 and TIDAL 2.48.0 on Windows 11. The first matrix and its numbers are in
docs/research/provider-capabilities.md (probe scripts, 2026-12-11). The load, seek and silence rows
below come from `crates/players/examples/live.rs`, run by hand on 2026-12-11 with both players at
1 percent volume. The figures are the ones that run reported. Its raw output was not kept.

| Capability | Spotify | TIDAL |
| --- | --- | --- |
| Observe track, artwork, position | Passed live | Passed live |
| Play, pause, seek | Passed live | Passed live |
| Load an exact track and hold it paused | Passed live: 0.84 to 0.97 s in the last three loads, 0.83 to 1.2 s over about 25, a few at 1.4 to 2.1 s | Partially supported (preview account): 1.57 to 1.68 s in the last three loads, 1.46 to 2.13 s over about 20 |
| Stay silent while loading | Passed live: the audio session was sampled about every 30 ms and was never both playing and unmuted, in about 2,000 samples over both players. Sound itself was not measured. | same run |
| Seek, read back | Passed live: exact. A seek sent less than 1 s after another was lost in 3 of about 20 tries. | Passed live: lands 8 to 24 ms past the target. A seek to 0 is sent as 1 ms. |
| Window focus back after a link is opened | Passed live from a command line (more than 20 loads) | Partially supported: failed about 1 time in 4 from a command line. From inside the app: Not tested |
| Catalog search and ISRC lookup | Not tested (no developer app) | Passed live with client credentials (`cargo test -p orca-catalog -- --ignored`); sign-in flow Not tested |
| Player's own queue | Not tested | Unsupported through permitted interfaces |
| Local volume | Passed live | Passed live |
| All four pairings, end to end | Not tested | Not tested |

All timing so far is what the players report. Audible alignment has not been measured. How the
two players are kept together, and what a simulation of it showed, is in
docs/architecture/synchronization.md.

## Known limitations

- TIDAL has no link that loads an exact track. The workaround breaks under shuffle (#8).
- The media controls give no track id, so a track started by hand has to be identified by search (#9).
- Opening a track link takes window focus and replaces the player's own queue (#10).
- TIDAL ignores a seek to exactly 0 ms and loses a seek sent right after a track change.
- Spotify updates the duration before the title on a track change; TIDAL publishes a blank title for
  a moment. Observers wait for a consistent set.
- Each Spotify link starts a helper process (`spotify.exe --protocol-uri=...`), and some stay alive
  for more than a minute. They pile up during repeated loads. The cause is not known.
- A typed code that is wrong cannot be told from a host that is offline until the dial times out.
- Whoever watches the public lookup service can ring a code's doorbell with wrong proofs and burn
  the code after three. The Pod is not exposed by that, but the host needs a new code.
- The last 0.6 s of every track is not played, and there is a silence of about two seconds between
  two tracks: a player cannot load the next track while it plays, and a player left to reach the
  end by itself goes on to something of its own (docs/architecture/synchronization.md).
- On the first track of a Pod the two sides may start up to about a quarter second apart until one
  correction has been made. Seen in simulation, with the start time of a player still a guess.
- NotchPixel could only be observed from outside. No tokens, motion timings or geometry from it.
- Several provider terms were read from secondary renderings of the pages and are marked UNVERIFIED
  in docs/research/provider-interfaces.md.

## Relevant commits

| Commit | What |
| --- | --- |
| `07f3781` to `65ce4cd` | scaffolding, lint gate, the directive, probes, research, decisions 0001 to 0004, CI |
| `dbf0f21`, `67c7fe7` | transport spike and its measurements |
| `3fa40b6`, `114772e` | decisions 0005 and 0006 |
| `c81a75d` to `5745ea0` | transport, invitation and protocol documents |
| `8c39af7` to `9afcacb` | protocol crate with fixtures and vectors |
| `e2d997f` to `929dae2` | Tauri shell, loading window, captures |
| `15c433c` to `21671a2` | the owner's corrections, Sunrise shell, home and settings |
| `7330a24`, `0d0e150`, `a27c674` | the orca mark and icon |
| `a1b67be` | contracts between the engine crates |
| `f2d84be` to `e4f5f0e` | queue, sync, transport, players and catalog crates |
| `a7cc2cc` to `51ea387` | session crate: host, guest, follower, the two sides, and the simulation of a whole Pod |
| `1cd10fd`, `e696c10` | session contract and the synchronization design |

Upstream references: Attune `021aa7c0cdd87f92ff14d7da34c7584098fd9222`, Luminous
`8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e`, Liquify `c103c1473ad14b0b5646663d0d1f6a850584667b`.

## Latest release

None. No installer has been built yet.

## Current test results

Run on 2026-12-12 at commit `e696c10`.

| Suite | Result |
| --- | --- |
| `cargo test --workspace --all-targets` | 397 passed, 0 failed, 9 ignored (8 live checks that need the network or credentials, and one that only prints a review table) |
| by crate | catalog 120, desktop shell 38, players 37, protocol 68, queue 14, session 40, sync 19, transport 61 |
| `pnpm -C apps/desktop test` | 34 passed in 3 files |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| CI lint gate (headers, prose and ASCII, secret scan) | pass, run 48933441322 |

CI runs the lint gate only. The Rust and frontend suites run in the pre-commit hook on the
development machine.

## Next concrete actions

1. Create the engine crate and run two engines with simulated players over the memory link.
2. Wire the engine into the shell and build the hosting, join and player screens.
3. Run host and guest as two copies of the app on this machine, with the players at 1 percent
   volume, and record what was measured.
4. Write the threat model.
