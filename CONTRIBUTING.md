<!-- <wtl> project: orca | file: CONTRIBUTING.md | author: watchthelight </wtl> -->
# Contributing

## Setup

1. Windows 11, Rust stable (MSVC toolchain), Node 22 or later with pnpm, Python 3.11 or later.
2. Clone and point git at the repo's hooks:

   ```sh
   git clone git@github.com:watchthelight/Orca.git
   cd Orca
   git config core.hooksPath .githooks
   ```

3. Read PROJECT_STATE.md. It says which gate is open and what the next steps are.

The hooks run `scripts/precommit.py` before every commit and `scripts/slop_lint.py --commit-msg` on
the message. Both are plain Python with no dependencies.

CI runs the same checks again on every push to main and pull request (`.github/workflows/ci.yml`): the
lint gate, the protocol fixtures against a second implementation in Python, formatting, clippy
and the workspace's tests on Windows, and the interface's checks, tests and build.
`.github/workflows/audit.yml` checks the crates and the npm packages against the advisory
databases, by the rules in `deny.toml`. Every action in a workflow is named by the commit of a
release. docs/RELEASING.md says how to move one on and how a release is made.

## Style

- Plain ASCII in every file. Straight quotes, `->` for arrows, no em or en dashes, no emoji.
- Every text file carries a `<wtl>` header that names its own path. JSON, lock files, images, fonts
  and fixtures are exempt. `scripts/check_headers.py` lists the rules.
- Prose passes `scripts/slop_lint.py`: no filler phrases, no self-answered questions, no stacked
  short fragments.
- A session is a Pod, in identifiers, strings and docs.
- Rust: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, no `unsafe` without a
  comment that says why, no panic on data that comes from the network, a provider or disk.
- TypeScript: strict mode, no `any`.
- User-facing strings live in `apps/desktop/src/strings/` so they can be linted and reviewed in one
  place.

## Commits

Start from the latest `origin/main`. Open a pull request to `main` for each change.
The maintainer merges reviewed changes after CI passes and verifies the result
on `origin/main`. Follow [the contributor instructions](AGENTS.md).

- Subject: lowercase `area: what changed`, under 72 characters, no trailing period.
- One change per commit. Push after every green commit. Never force-push, never amend a pushed
  commit, never skip the hooks.
- No trailers of any kind.
- Substantial architectural changes go on a branch and come in through a pull request with CI green.

## Tests and evidence

- Logic that can be tested without a window, a network or a player is tested that way: the session,
  queue and synchronization crates take time and events as inputs.
- A test against a simulated provider proves the engine, not the integration. Results are recorded
  with the fixed status words in CLAUDE.md.
- A number in a document names the script or test that produced it. Live measurements against the
  real players go through `scripts/probes/` so they can be repeated.
- Use a simulated player by default. A live playback run needs explicit permission. Follow
  CLAUDE.md for zero volume, mute on every device and restoring the original player state.

## Closed parts

Orca is open-core. Almost everything is in this public repository under the Orca Source License.
One layer is closed source and is not here: the player attach scripts under
`crates/players/src/attach/`, which drive the Spotify, TIDAL and Qobuz desktop apps and the
YouTube Music, Apple Music and SoundCloud pages through their debugging ports. The public repository carries a placeholder for each of those scripts. The
placeholders are valid and the project builds and runs from the public source alone, but a build
made this way cannot drive Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or SoundCloud. The simulated player (`ORCA_DEV_PLAYER=sim`) does not
use the attach layer, so you can develop and test everything else against it.

The real attach scripts live in a private repository. The release build pulls them in, obfuscates
them, and embeds them in the signed Orca.exe. Contributions to the attach layer are not taken
through pull requests; open an issue to discuss a change there.

## Contributor License Agreement

Orca is source-available under the Orca Source License (see LICENSE), not open source. To keep the
project maintainable and licensable, every contribution is covered by the Contributor License
Agreement in [CLA.md](CLA.md). You keep ownership of your work and grant watchthelight a broad
license to use, distribute and relicense it, including commercially.

You accept the agreement by submitting a pull request: the pull request template carries the
acceptance statement, and keeping it checked is how your agreement is recorded. A contribution
whose pull request does not carry that statement will not be merged.

## Decisions

A choice that constrains later work gets a record under `docs/decisions/` with the next number:
context, decision, consequences. PROJECT_STATE.md and docs/LEDGER.md are updated in the same push as
the work they describe.
