<!-- <wtl> project: orca | file: docs/LICENSING.md | author: watchthelight </wtl> -->
# Licensing and attribution

## Orca's own license

PolyForm Noncommercial License 1.0.0, from version 1.3.1 on. The owner chose it on 2026-12-13
("License decision: use PolyForm Noncommercial 1.0.0 starting with 1.3.0"), in place of the MIT
license he chose on 2026-12-12. Version 1.3.0 was then left unpublished at its tag, built before
the change, and the change ships with 1.3.1. The text is in the LICENSE file at the top of the repository,
with the required notice "Copyright 2026 watchthelight". It covers the code and the documents
written for Orca. The manifests carry it too (`license = "PolyForm-Noncommercial-1.0.0"` in the
workspace and in the two package files).

What was published under MIT stays under MIT: versions 1.0.0 to 1.2.1 and every commit before
the change. The change binds only what comes after. Every commit in the repository is the
owner's own, so there is no other author whose consent the change needed.

The license is source-available, not open source: anyone may use, copy, change and share Orca
for a noncommercial purpose (the license names personal use, study, hobby projects, and
charities, schools and public bodies), and commercial use needs the owner's permission. It
grants no right to Orca's name or marks.

The packages built into Orca keep their own licenses, and their texts ship with every copy
(scripts/notices/build.mjs, Settings, "Show licenses").

Two things in the repository are not Orca's to license:

- The names and marks of Spotify and TIDAL (see Provider content below).
- The orca picture under `docs/design/identity/`, until it is written down here where the picture
  comes from. The owner supplied it and a hand-corrected version of it. If it is not the owner's
  own drawing, it needs its own permission and its own line in this file before a build or the
  repository goes to anyone else.

## Sources that were studied

| Source | Version studied | License | What Orca may take | What Orca took |
| --- | --- | --- | --- | --- |
| Attune, https://github.com/curlily/Attune | commit `021aa7c0cdd87f92ff14d7da34c7584098fd9222` | none (all rights reserved) | facts and ideas only | findings in docs/research/attune.md; no code, text or assets |
| Luminous, https://github.com/streetraceing/luminous | commit `8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e`, tag 2.4.8 | MIT | code with attribution, ideas | techniques and starting values in docs/research/visual-references.md; no code so far |
| Liquify, https://github.com/NMWplays/Liquify | commit `c103c1473ad14b0b5646663d0d1f6a850584667b` | AGPL-3.0 | ideas only | techniques described in prose; no code |
| NotchPixel (Microsoft Store package) | version 0.5.140.0 | proprietary, reverse engineering forbidden | nothing from the package; what any user sees on screen | observations in docs/research/notchpixel.md |
| figma-squircle, https://github.com/phamfoo/figma-squircle | formulas as published | MIT | code with attribution, formulas | formulas in docs/research/continuous-corners.md; no code so far |

Rules that follow:

- `.research/` is ignored by git and is never a build input.
- If MIT code is ever ported (Luminous, figma-squircle), the file that holds it names the source and
  the license text goes into THIRD-PARTY-NOTICES.md in the same commit.
- AGPL code is never copied, translated or paraphrased line by line.

## Provider content

Track names, artist names, artwork and audio belong to the providers and the rights holders. Orca
plays nothing itself and stores no audio. What the providers' developer terms ask for when their
metadata and artwork are shown (attribution, a link back to the service, limits on caching and on
altering artwork) is collected in docs/research/provider-interfaces.md and has to be met by the
interface built in G2 and G5.

"Spotify" and "TIDAL" are trademarks of their owners. Orca uses the names in text to say which
service a listener is on. Any use of their logos follows the providers' brand guidelines, which get
checked when the design is built.

## Fonts

The candidates for the interface (Inter, JetBrains Mono, Geist, Geist Mono) are all under the SIL
Open Font License. A font that ships in Orca is stored under `assets/fonts/<family>/` together with
its license text and is listed in THIRD-PARTY-NOTICES.md.

## Dependencies

Rust crates and npm packages keep their own licenses.

- `cargo deny` checks every crate that is built for Windows against a list of allowed licenses
  and against the advisory database, on every push and every Monday
  (`.github/workflows/audit.yml`). The list is in `deny.toml`: MIT, Apache-2.0, the two BSD
  licenses, ISC, Unicode-3.0 and Zlib. Five crates under the Mozilla Public License 2.0 and one
  under CDLA-Permissive-2.0 are allowed by name, so that another crate under either license
  stops the check and gets read.
- `THIRD-PARTY-NOTICES.txt` is written at release time from what is installed for the build
  (`scripts/notices/build.mjs`, with cargo-about for the crates). The installer puts it next to
  the program, and it is one of the files of a release. It is not kept in the repository. The
  window has no view of it yet.
