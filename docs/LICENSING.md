<!-- <wtl> project: orca | file: docs/LICENSING.md | author: watchthelight </wtl> -->
# Licensing and attribution

## ORCA's own license

None yet. The repository is private and has no LICENSE file, so all rights stay with the owner. A
license has to be chosen before the repository or a build is given to anyone beyond the two intended
users. That choice is the owner's and is listed in PROJECT_STATE.md.

## Sources that were studied

| Source | Version studied | License | What ORCA may take | What ORCA took |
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

Track names, artist names, artwork and audio belong to the providers and the rights holders. ORCA
plays nothing itself and stores no audio. What the providers' developer terms ask for when their
metadata and artwork are shown (attribution, a link back to the service, limits on caching and on
altering artwork) is collected in docs/research/provider-interfaces.md and has to be met by the
interface built in G2 and G5.

"Spotify" and "TIDAL" are trademarks of their owners. ORCA uses the names in text to say which
service a listener is on. Any use of their logos follows the providers' brand guidelines, which get
checked when the design is built.

## Fonts

The candidates for the interface (Inter, JetBrains Mono, Geist, Geist Mono) are all under the SIL
Open Font License. A font that ships in ORCA is stored under `assets/fonts/<family>/` together with
its license text and is listed in THIRD-PARTY-NOTICES.md.

## Dependencies

Rust crates and npm packages keep their own licenses. Once the workspace exists:

- `cargo deny` checks every crate against an allow list of licenses and against the advisory
  database, in CI.
- THIRD-PARTY-NOTICES.md is generated from the lock files for every release and ships inside the
  installer.
