<!-- <wtl> project: orca | file: PROJECT_STATE.md | author: watchthelight </wtl> -->
# ORCA project state

Last updated: 2026-12-11, at the close of G0.

## Current gate

**G1, architecture and protocol.** G0 (research and repository) closed on 2026-12-11.

## Waiting on the owner

None of these stops G1, G2 or G3. Items 1 to 4 have to be settled before G4 can finish.

| # | What | Issue |
| --- | --- | --- |
| 1 | Decide on the terms risk of connecting Spotify and TIDAL. Both providers' developer terms have clauses against combining services. | #1 |
| 2 | Register a Spotify developer app (Premium owner, loopback redirect URI) and pass on the client id. | #2 |
| 3 | Add a redirect URI to the TIDAL developer app "Orca". | #3 |
| 4 | The TIDAL account on the development machine plays previews only. A subscribed account is needed for real tests. | #4 |
| 5 | Choose a license before anyone else gets the code or a build. | #5 |
| 6 | Approve a hostname and a static page for https invitation links, or leave them out. | #6 |
| 7 | Code signing: builds are unsigned until a certificate exists. | #7 |
| 8 | Say whether NotchPixel's source exists somewhere this machine cannot see. Only the installed Store package was found. | docs/research/notchpixel.md |
| 9 | Say whether Attune's live path (restart both players and inject script) should be run once for comparison. Default: not run. | docs/research/attune.md |
| 10 | Which of the two listeners is on which service, and is the Spotify account Premium? It decides which pairings get tested first. | |

## Completed work

### G0, research and repository initialization

| Directive item | Result | Evidence |
| --- | --- | --- |
| Create private GitHub repository | done: `watchthelight/Orca`, private, `main` protected against force pushes and deletion | docs/LEDGER.md |
| Clone and inspect Attune | done: commit `021aa7c0`, built, 207 Rust and 262 Node tests pass against mocked players; live path not run | docs/research/attune.md |
| Locate PixelDock | the app is NotchPixel; only the installed Store package was found, no source; limitation recorded | docs/research/notchpixel.md |
| Research Luminous and Liquify | done | docs/research/visual-references.md |
| Research continuous-corner geometry | done; fitted values are marked DERIVED and get verified in G2 | docs/research/continuous-corners.md |
| Establish provider feasibility | done for what could be tested: media controls and link loading passed live on both players, TIDAL catalog API passed live; Spotify Web API not tested | docs/research/provider-capabilities.md, docs/research/provider-interfaces.md |
| Document licensing constraints | done | docs/LICENSING.md, docs/decisions/0001-no-attune-code.md |
| Establish baseline architecture | done | ARCHITECTURE.md |
| Initialize engineering records and CI | done: this file, the ledger, four decision records, CI lint gate green, issue templates, milestones G0 to G8, issues #1 to #19 | CI run 48906060775 |

## Pending work

### G1, architecture and protocol (open)

| Item | Issue |
| --- | --- |
| Select the technology stack: done in decision 0004; versions get pinned at scaffold time | |
| Design the embedded host server | #13, #14 |
| Define the peer transport, with a working spike | #11 |
| Design the optional rendezvous: resolve a six-character code without a server ORCA runs | #12 |
| Define the session protocol | #13 |
| Define the queue consistency model | #14 |
| Define the synchronization invariants | #15 |
| Establish the threat model | #16 |

### Later gates

G2 design laboratory (#17, #18, #19), G3 vertical slice with simulated providers, G4 live provider
integration (#8, #9, #10 and the owner items), G5 complete product, G6 hardening, G7 release, G8
maintenance readiness. Each gets its issues when it opens.

## Blockers

Nothing blocks G1 to G3. For G4:

- No Spotify developer app, so no Spotify catalog access (#2).
- No redirect URI on the TIDAL app, so no sign-in flow for the shipped app (#3).
- TIDAL plays previews only on the development machine (#4).
- The terms question is open (#1).

## Architectural decisions

| Record | Decision |
| --- | --- |
| 0001 | No Attune code. It has no license. ORCA is an independent implementation. |
| 0002 | Players are driven only through published interfaces: Windows media controls, registered link schemes, Core Audio sessions, official web APIs. No injection, no private endpoints. |
| 0003 | Each peer shows its own provider's artwork and text. Only ISRC, plain text, opaque ids and timing cross between peers. No audio, no artwork. |
| 0004 | Tauri 2, Rust, Svelte 5, TypeScript, Vite. Text rendering at 150 percent is tested in G2 before the design is fixed; Electron is the fallback if it fails. |

Fixed rules and the component map are in ARCHITECTURE.md.

## Provider capabilities

Measured on 2026-12-11 with Spotify 1.3.13 and TIDAL 2.48.0 on Windows 11. Full matrix and numbers:
docs/research/provider-capabilities.md.

| Capability | Spotify | TIDAL |
| --- | --- | --- |
| Observe track, artwork, position | Passed live | Passed live |
| Play, pause, seek, next, previous | Passed live | Passed live |
| Load an exact track | Passed live (one link, about 0.7 s) | Partially supported (link plus `next` presses, about 1.3 s for item 3; preview-mode account) |
| Catalog search and ISRC lookup | Not tested (no developer app) | Passed live with client credentials; sign-in flow Not tested |
| Player's own queue | Not tested | Unsupported through permitted interfaces |
| Local volume | Passed live | Passed live |
| All four pairings | Not tested | Not tested |

All timing so far is what the players report. Audible alignment has not been measured.

## Known limitations

- TIDAL has no link that loads an exact track. The workaround breaks under shuffle (#8).
- The media controls give no track id, so a track started by hand has to be identified by search (#9).
- Opening a track link takes window focus and replaces the player's own queue (#10).
- TIDAL ignores a seek to exactly 0 ms and loses a seek sent right after a track change.
- Spotify updates the duration before the title on a track change; TIDAL publishes a blank title for
  a moment. Observers must wait for a consistent set.
- NotchPixel could only be observed from outside. No tokens, motion timings or geometry from it.
- Several provider terms were read from secondary renderings of the pages and are marked UNVERIFIED
  in docs/research/provider-interfaces.md.

## Relevant commits

| Commit | What |
| --- | --- |
| `07f3781` | repository scaffolding |
| `ebb57af` | lint gate and hooks |
| `05efb36` | the directive, verbatim |
| `035f8f4` to `d70dd3a` | probes against the real players and the TIDAL API |
| `08d3bb7` to `88695e8` | research notes |
| `6fcbf57` to `9639e62` | decision records 0001 to 0004 |
| `73def8a` | architecture baseline |
| `65ce4cd` | CI |

Upstream references: Attune `021aa7c0cdd87f92ff14d7da34c7584098fd9222`, Luminous
`8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e`, Liquify `c103c1473ad14b0b5646663d0d1f6a850584667b`.

## Latest release

None. No build exists yet.

## Current test results

| Suite | Result | When |
| --- | --- | --- |
| Lint gate (headers, prose and ASCII, secret scan), CI run 48906060775 | pass | 2026-12-11 |
| ORCA unit and integration tests | none exist yet; the first code lands in G1 and G3 | |
| Live probes against Spotify and TIDAL | see Provider capabilities | 2026-12-11 |

## Next concrete actions

1. Transport spike: two processes on this machine and across a relay, encrypted, with the path type
   reported. Decide the transport (#11).
2. Rendezvous spike: publish and resolve a record derived from a six-character code without a server
   of ORCA's own. Decide the invitation design (#12).
3. Write docs/architecture/protocol.md and the typed messages in `crates/protocol` with golden
   fixtures (#13).
4. Write docs/architecture/queue.md and the queue crate with property tests (#14).
5. Write docs/architecture/synchronization.md, then the clock estimator and drift controller with
   simulated-time tests (#15).
6. Write docs/architecture/threat-model.md (#16).
7. Add the Rust jobs to CI in the commit that creates the workspace.
