<!-- <wtl> project: orca | file: docs/LEDGER.md | author: watchthelight </wtl> -->
# Engineering ledger

Dated, append-only. Each entry says what was done, what ran, and what came out. Newest at the
bottom. Decisions live in `docs/decisions/`, the current picture lives in PROJECT_STATE.md, and this
file is the trail between them.

## 2026-12-11: gate G0, research and repository

### Repository

- Confirmed the GitHub account with `gh auth status` and over SSH: `watchthelight`.
- Created `watchthelight/Orca` as a private repository. Protected `main` against force pushes and
  deletion. No required checks yet, because CI did not exist at that point.
- Ported the owner's lint gate from his C4 repository: `scripts/scan.py`, `check_headers.py`,
  `slop_lint.py`, `precommit.py`, and the two git hooks. All three checks report 0 problems on the
  tree.
- Committed the directive verbatim at `docs/prompts/orca-directive.md` (commit `05efb36`).

### Upstream study

| Source | Commit | Result |
| --- | --- | --- |
| Attune | `021aa7c0cdd87f92ff14d7da34c7584098fd9222` | no license file; study only; decision 0001 |
| Luminous | `8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e` (tag 2.4.8) | MIT; techniques recorded |
| Liquify | `c103c1473ad14b0b5646663d0d1f6a850584667b` | AGPL-3.0; techniques recorded in prose only |

Attune built and tested locally, mocked players only:

```
env -u CC cargo test -p attune-protocol -p attune-core -p attune-server
  -> built in 1 m 24 s; 207 passed, 0 failed (23, 19, 47, 51, 9, 44, 1, 13 per test binary)
node --test (five suites)
  -> 262 tests, 262 pass, 0 fail, about 97.6 s
npm run check:bridges
  -> exit 0
```

Attune's live path (restart both players with a debugging port, inject script) was not run. It is
outside what ORCA allows itself (decision 0002), and running it on the owner's machine needs his
explicit go-ahead.

NotchPixel (the app the directive calls PixelDock; the owner corrected the name): found only as the
installed Store package `KOREINDUSTRIES.NotchPixel` 0.5.140.0. No source anywhere. Recorded as a
limitation in docs/research/notchpixel.md.

### Provider feasibility

- The owner registered a third-party app named "Orca" in the TIDAL developer portal, with no
  redirect URI yet. Its client id and secret are in the owner's vault and in a DPAPI-protected file
  under `%LOCALAPPDATA%\orca-dev`. Neither is in git.
- `scripts/probes/tidal-api-probe.ps1`: token, search, tracks by id, single and batched ISRC lookup,
  cover art. All returned 200. Timings and details in docs/research/provider-capabilities.md.
- `scripts/probes/gsmtc-control-probe.ps1` on Spotify 1.3.13 and TIDAL 2.48.0: seek, play, pause,
  next, previous accepted on both; reaction times between 21 ms and 305 ms.
- `scripts/probes/uri-load-probe.ps1`: `spotify:track:<id>` loads and starts the exact track in
  about 0.7 s. `tidal://track/<id>?play=true` starts the track's album from item 1 in about 0.9 s.
  Four other TIDAL link forms were tried: one plays the album, three do nothing.
- `scripts/probes/tidal-load-probe.ps1`: link plus two `next` presses lands on the third track of an
  album in 1251 ms and 1261 ms (two runs), title verified.
- `scripts/probes/app-audio.ps1`: per-application volume set and read back on both players.
- The TIDAL account on the machine is in preview mode (30 s and 60 s excerpts). Full-track playback
  on TIDAL is untested.
- No Spotify developer app exists, so the Spotify Web API is untested.

During the audible tests the owner asked for both players to be turned down to 1 percent. Done
through `app-audio.ps1`, and the earlier levels (Spotify 0.63, TIDAL 1.00) were put back afterwards.
This is now a standing rule in CLAUDE.md.

State left on the machine after the tests:

- Spotify: paused, same track and position as before (25.8 s). Its play context is now the single
  track, because opening a track link replaces whatever was queued.
- TIDAL: paused, same track as before, near the start. Its play context is now the album instead of
  the artist's top tracks.
- Both player windows minimized.

### Records written

Research notes (commits `08d3bb7` to `88695e8`), decision records 0001 to 0004, ARCHITECTURE.md
baseline, SECURITY.md, CONTRIBUTING.md, CLAUDE.md, docs/LICENSING.md, CHANGELOG.md, README.md,
PROJECT_STATE.md, the CI workflow for the lint gate, issue templates, milestones G0 to G8.
