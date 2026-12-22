<!-- <wtl> project: orca | file: docs/RELEASING.md | author: watchthelight </wtl> -->
# Releasing

GitHub Actions builds every release, from a version tag. Nothing that is given out comes from a
developer's machine. The workflow is `.github/workflows/release.yml`, and this page says what it
makes, what it checks and what a person does around it.

## What a release holds

| File | What it is |
| --- | --- |
| `Orca.exe` | the program by itself. It runs from wherever it is put and replaces itself through "Check for updates" in its settings. |
| `latest.json` | the update list: the version, the address of `Orca.exe` in this release and the update key's signature over the program (see "Updates"). Missing from a build without the update key. |
| `Orca-v1.0.0-THIRD-PARTY-NOTICES.txt` | Orca's license and the license texts of what is built into it |
| `Orca-v1.0.0-SHA256SUMS.txt` | the SHA-256 of the files above |

Each of the files above the sums also gets a provenance attestation from
`actions/attest-build-provenance`: a signed statement of which workflow built the file, and from
which commit.

There is no installer file. Since version 1.0.0 the release is the portable program, on the
owner's word. From 2.5.6 that program can install itself (see "Installing"), and from 2.6.0 it
is the native program built from `apps/native` (package `orca-native`, renamed `Orca.exe` by the
workflow). The Tauri bundler and its NSIS installer are not part of the build any more.

## Installing

`Orca.exe` carries the installer's roles (`crates/install`). A copy of it named
`Orca-Install.exe` installs for one account and asks for no administrator rights: it moves
itself to `%LOCALAPPDATA%\Programs\Orca\Orca.exe`, makes the Start menu link `Orca.lnk`, writes
the entry `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca` (version, publisher,
the uninstall command `"<program>" --uninstall`), registers the `orca` link scheme for that
account (`HKCU\Software\Classes\orca`), starts the installed copy and deletes the copy it ran
from. It is the same file as `Orca.exe` under another name, so it carries the same signature.
What Orca does with an `orca://join/...` address is in SECURITY.md.

Started from the installed folder with `--uninstall` (what Installed apps runs), it removes the
program, the link, the list entry and the link scheme, the last only while it still leads to
that program. Orca's data folder, `%LOCALAPPDATA%\org.watchthelight.orca`, stays.

An older Orca installed by an NSIS setup (2.5.5 and before) is replaced: the installer runs that
one's own uninstaller silently, keeps the data, and the new program says once on Home that it
replaced it. The workflow cannot try that. It is tried by hand in the test machine
(`scripts/vm/vm-install-test.ps1`, which runs the replacement of a real older install end to end) before a release. A later update replaces the program file in
the program folder.

## The portable program

It is `Orca.exe` in a release, and it runs from wherever it is put. It uses the same data
folder as an installed Orca, and only one of the two runs at a time: a second start hands its
arguments to the copy that runs and ends. When it starts it registers the `orca` link scheme for the
account (`crates/app/src/scheme.rs`), so that links open the copy started last. When this account
has Orca installed, a portable copy leaves the scheme alone and links open the installed one. The
installer leaves a scheme that leads to another copy alone.

An installed program is the same file as the portable one, byte for byte.

## Updates

Decision 0008 has the reasons. "Check for updates" in the settings reads
`https://github.com/watchthelight/Orca/releases/latest/download/latest.json`. GitHub answers
that address only for a published release that is not a prerelease, so a draft is never
offered. Nothing asks by itself.

The `build` job copies `target/release/orca-native.exe` to `out/Orca.exe`, signs it with
Authenticode when signing is switched on, and then signs that file with the update key:
`tauri signer sign --app-version <version>` (the signer comes from the npm packages and is
the only part of Tauri left in the build). The public key is the one 2.5.6 trusts, so copies of
2.5.6 are offered 2.6.0. The job reads `latest.json` back with `update verify` before it goes on. The key and its
password are the secrets `ORCA_UPDATE_KEY` and `ORCA_UPDATE_KEY_PASSWORD` of the `signing`
environment, so only a build with signing switched on carries a list. The public half is in
`crates/update/src/lib.rs`. A copy of the private half is in the owner's vault. A lost key ends
updates for every copy already out.

To check a build's files by hand, without the network:

```sh
cargo run -p orca-update --example update -- verify latest.json Orca.exe
```

To ask the release page as an older copy would, into a scratch folder:

```sh
cargo run -p orca-update --example update -- fetch 0.9.0 target/update-try
```

## Signing

The workflow signs when the repository variable `ORCA_SIGNING_CLIENT_ID` is set, and builds
unsigned programs when it is not. The variable is set since 2026-12-12, and one trial build has
been signed (docs/LEDGER.md, #7). No signed build has been released.

A signed build carries an Authenticode signature with a timestamp on `Orca.exe`, which is also
the installer. Azure Artifact Signing makes
the signatures, with the certificate profile `orca-public-trust` of the account
`orca-app-signing`. Microsoft checked the owner's identity for that profile, so the certificate
names him as the publisher and Windows shows that name. Microsoft issues certificates that last
three days, and the timestamp keeps a signature valid after that.

The `build` job signs in to Azure with no stored secret. GitHub issues the job a token that says
which repository and which environment it runs in. Azure takes that token for one identity,
`orca-github-signing`, and only from the `signing` environment of this repository. The identity
has one role, the one that signs with the account's certificate profiles. Two repository
variables name it, `ORCA_SIGNING_CLIENT_ID` and `ORCA_SIGNING_TENANT_ID`, and both are public
values. Set them under Settings, Secrets and variables, Actions, Variables, or with
`gh variable set`. Deleting `ORCA_SIGNING_CLIENT_ID` switches signing off again.

What this costs: the job that runs the build's own code is the job that may ask for signatures.
Whoever can start a workflow of this repository in the `signing` environment
can have a file signed. GitHub makes the environment at its first run, without rules, and its
settings can limit it to chosen branches and tags.

An unsigned build carries no signature, and Windows SmartScreen warns when one of its programs
is started for the first time. The draft of a release says which of the two a build is. The
`verify` job fails when a file is not in the state the build was made in or when a signature has
no timestamp.

Tried once: run 49043237439 built signed without a tag and passed `verify` (docs/LEDGER.md).
Not tried: a signed build from a tag and its draft, a build with `ORCA_SIGNING_CLIENT_ID` removed
since the signing path exists, a signature that needs its second try, and whether Smart App
Control on another PC lets a signed build run.

Signed or not, a download is checked in two ways:

```sh
sha256sum --check Orca-v2.6.0-SHA256SUMS.txt
gh attestation verify Orca.exe --repo watchthelight/Orca
```

The sums show that the file is the one in the release. The attestation shows that the release
workflow of this repository built it.

## What the workflow does

| Job | Machine | What it does |
| --- | --- | --- |
| `build` | Windows | Checks that the tag, `Cargo.toml` and `apps/desktop/package.json` name one version. Installs the packages and crates the lock files name, with no cache. Writes the notices (`scripts/notices/build.mjs`, over `apps/native`), fetches the closed attach scripts, builds `orca-native` in release with `ORCA_OBFUSCATE=1`, the notices and the client ids from the repository variables, checks that the twenty player scripts inside the built program are each one expression Orca can call (`scripts/probes/embedded-scripts.mjs`), copies it to `out/Orca.exe`, signs it when signing is switched on, signs it with the update key and writes the update list (and reads it back with `update verify`), and writes the sums. `apps/native/build.rs` puts the icon, the version information (product Orca, the workspace version) and the manifest (common controls 6, per-monitor DPI awareness) into the file. |
| `verify` | a second Windows machine that built nothing | Checks the sums, the signature status, the version in the file's version resource and, if there is an update list, that it names this version and file. Starts `Orca.exe` from a scratch folder and checks after 25 s that it still runs, has a window named Orca and listens on no TCP port; starts it a second time with a link and checks that the second start ends with code 0 and one copy is left. Runs a copy named `Orca-Install.exe` and checks the installed program (the same bytes as the download, the same signature status), the Start menu link, the Installed apps entry (version, publisher, uninstall command), that the link scheme is the account's own and that nothing went into the machine-wide lists; checks that the installed copy shows its window and that a link opened through Windows reaches it and starts no second copy. Takes a picture of the screen. Runs the uninstall command and waits until the program, the link, the list entry and the link scheme are gone. |
| `draft` | Linux, for a tag only | Checks the sums again, attests the files and makes the release draft from `docs/releases/<tag>.md` and nothing else, except the line "The files are not signed." under the notes of an unsigned build. The draft holds `Orca.exe`, the update list, the notices and the sums. Fails when the notes say "the files are not signed" and the build is signed. A version below 1.0 is marked as a prerelease. |

Only `draft` may write to the repository, and it runs nothing but GitHub's own actions and the
`gh` command. With signing switched on, `build` also runs Microsoft's `azure/login` action, may
ask Azure for signatures (see "Signing") and is given the update key (see "Updates"). No other
job is given a secret, and the workflow starts for a tag or by hand, never for a pull request.

From 1.5.5 to 1.8.0 the obfuscated player scripts were several statements where Orca's call
needs one function, so nothing Orca asked of the Spotify and TIDAL apps themselves worked in a
released program, and no check looked. The build step (`scripts/obfuscate.mjs`) now refuses such
a result, and the probe above reads the built program. Neither shows that a player answers:
only a run with the player does, and a draft is tried with a real player before it is published.

What it does not try: a Pod, a music player, Windows 10, and an install over an older version,
which is tried by hand in the test machine with `scripts/vm/vm-install-test.ps1` before a
release. It finds the window by its title and does not read what is drawn in it. The picture
of the screen is kept with the run. The network records of docs/evidence/network/README.md are
taken by hand before a release.

## What the build fetches

| What | From | Held to |
| --- | --- | --- |
| the actions | github.com | the commit of a release, written in the workflow |
| Rust compiler | the rustup servers | the version in `rust-toolchain.toml` |
| Node | through `actions/setup-node` | the version in the workflow |
| pnpm | the npm registry | a SHA-256 in `scripts/ci/install-pnpm.sh` |
| npm packages | the npm registry | `pnpm-lock.yaml`, which holds a hash for each |
| crates | crates.io | `Cargo.lock`, which holds a hash for each |
| cargo-about, for the notices | its project's releases on github.com | a SHA-256 in the workflow |
| Microsoft's client for Azure Artifact Signing, only when signing is switched on | nuget.org | a SHA-256 in the workflow |

`signtool.exe` is not fetched. It comes with the Windows SDK on GitHub's machine. The license of
Microsoft's client says that using it accepts Microsoft's terms for it.

`.github/workflows/audit.yml` checks the crates and the npm packages against the advisory
databases on every push and every Monday. `deny.toml` holds its rules for the crates.

To move an action to a newer release, take the commit its tag points at:

```sh
gh api repos/actions/checkout/commits/v7.0.1 --jq .sha
```

## Steps

1. Set the version in `Cargo.toml` (under `[workspace.package]`), in `apps/desktop/package.json`
   and in `apps/desktop/src/lab/fixtures.ts`. `apps/native` and the crates take the workspace
   version, and `Cargo.lock` follows it.
2. Write `docs/releases/v<version>.md`. The release notes are that file and nothing more. The
   notes of a signed build do not say "the files are not signed", or the draft job stops. Move
   the entries under "Unreleased" in CHANGELOG.md to the version.
3. Take the network records again (docs/evidence/network/README.md).
4. Check the release commit and the local test results. Use the tag run for the build,
   signing and Windows checks. Skip the separate trial unless the owner requests one.
5. Merge the release pull request after CI passes. Run `git fetch origin main` and verify the
   version on `origin/main`. Tag the tested commit there with `git tag v0.1.0 origin/main`,
   then `git push origin v0.1.0`. The workflow checks that main contains the commit. A pushed tag
   is never moved. If something is wrong with it, the next version fixes it.
6. The run leaves a draft. Read it, download the files, check them as above and with
   `update verify`, start the program once and run a copy named `Orca-Install.exe` over an
   older install in the test machine. Then publish the draft by hand. Only the owner
   publishes, or a session on his word for that release. Once it is published, older copies
   are offered the version.
7. Build and deploy the website again (`web/wrangler.jsonc`). Its build asks GitHub for the
   newest release, so until then its download button names the release before.

If the run of a tag fails over the workflow file itself, fix the file on `main` and run it for
the tag: `gh workflow run release.yml -f tag=v0.1.0`. The tag's own source is built, with the
workflow as it is on `main`.

## The closed attach layer

The player attach scripts are closed source (CONTRIBUTING.md, "Closed parts"). They live in the
private `watchthelight/Orca-attach` repository. The release workflow reads them with a read-only deploy key kept as the repository secret `ORCA_ATTACH_DEPLOY_KEY`, copies them over the public placeholders, and builds with `ORCA_OBFUSCATE=1` so
build.rs obfuscates them (scripts/obfuscate.mjs). The step refuses to build if the token is missing
or if any placeholder is still in place, so a release can never ship the stub attach layer. To
change a script, commit it in Orca-attach; the public repo does not change.
