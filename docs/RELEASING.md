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

The installer is still built and tried by `verify`, and stays with the run as an artifact. It is
not part of a release since version 1.0.0, on the owner's word: the release is the portable
program. The draft of v0.1.0 held the installer and the program under longer names.

From 2.5.6 the program can also install itself for one Windows account (`crates/install`): a
copy named `Orca-Install.exe` moves itself to `%LOCALAPPDATA%\Programs\Orca`, writes the
Installed apps entry and the Start menu link, and starts. It is the same file as `Orca.exe`
under another name, so it carries the same signature. It is not a file of a release either,
for the same reason. `scripts/vm/vm-install-walk.ps1` tries it in the test machine.

## The installer

It installs for one account, into `%LOCALAPPDATA%\Orca`, and asks for no administrator rights. It
adds a Start menu entry and an entry in that account's list of installed programs. Run with `/S`
it shows nothing and also puts a shortcut on the desktop.

It registers the `orca` link scheme for that account
(`HKCU\Software\Classes\orca`), so that Windows starts Orca with the address when somebody opens
an `orca://join/...` link. What Orca does with such an address is in SECURITY.md. The registration
comes from `plugins.deep-link` in `tauri.conf.json`, which the bundler reads. The plugin of that
name is not part of the program.

From 1.5.0 it carries Microsoft's WebView2 bootstrapper (`webviewInstallMode`
`embedBootstrapper` in `tauri.conf.json`, about 1.8 MB), so that Orca also runs on a Windows 10
PC without the runtime, on the owner's word for 1.5.0. Where the runtime is installed, as on every
Windows 11 PC, the installer finds it in the registry, downloads nothing and starts nothing else.
Where it is missing, it starts the bootstrapper silently, and the bootstrapper downloads the
runtime from Microsoft and installs it for the account when the installer is not elevated. The
bootstrapper is fetched when the installer is built, not when it runs, and the workflow fails
unless Microsoft signed it and the installer script asks for exactly this mode. Before 1.5.0 the
step was left out (`skip`) because Tauri's default fetched the setup program at install time
without checking who signed it. A Windows 10 PC without the runtime has not been tried.

The uninstaller removes the program, the shortcuts, the list entry and the link scheme, the last
only while it still leads to the program being removed. Orca's data folder,
`%LOCALAPPDATA%\org.watchthelight.orca`, stays unless the box in the uninstaller is ticked.

An installed Orca updates like the portable one (see "Updates"): the program file in the
program folder is replaced, and the list entry keeps the version it was installed with.

## The portable program

It is `Orca.exe` in a release, and it runs from wherever it is put. It uses the same data
folder as an installed Orca, and only one of the two runs at a time: a second start hands its
arguments to the copy that runs and ends. It registers nothing, so links do not open it unless an
installed Orca registered the scheme, and then they open that one.

The installed program differs from it in three letters. Tauri's bundler writes into the program
how it was packaged: `NSS` inside this installer, `UNK` in the plain file. Tauri's updater reads
that mark, and Orca's own does not. The `verify` job puts `NSS` into a copy of the portable
program and requires the result to have the SHA-256 of the installed one.

## Updates

Decision 0008 has the reasons. "Check for updates" in the settings reads
`https://github.com/watchthelight/Orca/releases/latest/download/latest.json`. GitHub answers
that address only for a published release that is not a prerelease, so a draft is never
offered. Nothing asks by itself.

The `build` job copies the program to `Orca.exe`, after its Authenticode signature, and signs
that file with the update key: `tauri signer sign --app-version <version>`. The key and its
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

A signed build carries an Authenticode signature with a timestamp on the installer, on the
uninstaller, on the installed program and on the portable program. Azure Artifact Signing makes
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
A separate job would not change that, because the program is signed before the installer is
packed around it. Whoever can start a workflow of this repository in the `signing` environment
can have a file signed. GitHub makes the environment at its first run, without rules, and its
settings can limit it to chosen branches and tags.

An unsigned build carries no signature, and Windows SmartScreen warns when one of its programs
is started for the first time. The draft of a release says which of the two a build is. The
`verify` job fails when a file is not in the state the build was made in, when a signature has
no timestamp, or when two files of one build have different signers.

Tried once: run 49043237439 built signed without a tag and passed `verify` (docs/LEDGER.md).
Not tried: a signed build from a tag and its draft, a build with `ORCA_SIGNING_CLIENT_ID` removed
since the signing path exists, a signature that needs its second try, and whether Smart App
Control on another PC lets a signed build run.

Signed or not, a download is checked in two ways:

```sh
sha256sum --check Orca-v0.1.0-SHA256SUMS.txt
gh attestation verify Orca-v0.1.0-windows-x64-setup.exe --repo watchthelight/Orca
```

The sums show that the file is the one in the release. The attestation shows that the release
workflow of this repository built it.

## What the workflow does

| Job | Machine | What it does |
| --- | --- | --- |
| `build` | Windows | Checks that the tag, `Cargo.toml` and `apps/desktop/package.json` name one version. Installs the packages and crates the lock files name, with no cache. Writes the notices, builds the program and the installer, checks that the seventeen player scripts inside the built program are each one expression Orca can call (`scripts/probes/embedded-scripts.mjs`), signs them when signing is switched on, signs `Orca.exe` with the update key and writes the update list, and writes the sums. |
| `verify` | a second Windows machine that built nothing | Checks the sums, the signature status and the version written into both programs. Installs with `/S` and checks the signature status of the installed program and the uninstaller, that the installed program is the portable one apart from the package mark and what signing adds, that the list entry and the link scheme are the account's own and that nothing went into the machine-wide lists. Starts the installed program and checks after 25 s that it still runs, has a window named Orca and listens on no TCP port. Starts it a second time with a link, once directly and once through Windows, and checks that the second start ends by itself and one copy is left. Takes a picture of the screen. Uninstalls with `/S` and waits until the program folder, the list entry and the link scheme are gone. |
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

What it does not try: a Pod, a music player, a start on a machine without the WebView2 runtime,
Windows 10, and an install over an older version. It cannot read the window of a release build.
The picture of the screen shows only where a link led, and on a machine where Orca has never run
that is the screen that asks for a name (docs/evidence/release/README.md).
`scripts/probes/open-link.mjs` reads the code field in a debug build
(docs/evidence/links/open-link.txt). The network records of docs/evidence/network/README.md are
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
| NSIS and Tauri's plug-in for it | github.com, by the Tauri bundler | hashes that are compiled into the bundler |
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
   and in `apps/desktop/src/lab/fixtures.ts`. A build brings `Cargo.lock` along.
2. Write `docs/releases/v<version>.md`. The release notes are that file and nothing more. The
   notes of a signed build do not say "the files are not signed", or the draft job stops. Move
   the entries under "Unreleased" in CHANGELOG.md to the version.
3. Take the network records again (docs/evidence/network/README.md).
4. Run a trial: `gh workflow run release.yml`, or "Run workflow" on the Actions page with the tag
   field left empty. Everything is built and tried, and nothing is released. The files stay with
   the run as an artifact for 30 days.
5. Tag the commit and push the tag: `git tag v0.1.0`, then `git push origin v0.1.0`. A pushed tag
   is never moved. If something is wrong with it, the next version fixes it.
6. The run leaves a draft. Read it, download the files, check them as above and with
   `update verify`, and start the program once. Then publish the draft by hand. Only the owner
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