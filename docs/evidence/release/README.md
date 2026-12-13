<!-- <wtl> project: orca | file: docs/evidence/release/README.md | author: watchthelight </wtl> -->
# Release evidence

What the release workflow did when it was tried and when it ran for the first tag
(`.github/workflows/release.yml`, docs/RELEASING.md). A trial is a run started by hand without a
tag. It builds the files and tries them on a second machine, and it leaves no release draft. The
run of a tag does the same and then attests the files and makes the draft.

| Run | Commit | Result | Record |
| --- | --- | --- | --- |
| 49002580397 | `0a81e1d` | build passed, verify failed | none kept |
| 49005464727 | `94f5e8e` | build and verify passed | `trial-49005464727.txt`, `installed-orca-49005464727.png` |
| 49007316810 | `4ae3ef8` | build and verify passed | `trial-49007316810.txt` |
| 49014450873 | `b0a2650`, the tag `v0.1.0` | build, verify and draft passed | `tag-49014450873.txt` |

## The first trial

The verify job stopped at a check of its own that was wrong. It asked for the installed
`orca.exe` to be the same file as the portable one, and the two differ in three bytes. Tauri's
bundler writes the kind of package into the copy that goes into an installer
(`__TAURI_BUNDLE_TYPE_VAR_NSS`) and leaves the plain program at `__TAURI_BUNDLE_TYPE_VAR_UNK`. The
check now puts those three letters into a copy of the portable program in memory and compares
its SHA-256 with that of the installed program.

## The second trial

Two machines of GitHub's `windows-2025-vs2026` image: one built the files, the other built
nothing and has the WebView2 runtime 158.0.4370.61 that the image carries. On the second one:

- The three files matched their sums. Both programs are unsigned, as the release notes say.
- The installer ran silently for one account and wrote nothing under `HKEY_LOCAL_MACHINE`. The
  installed program was the portable one with the package mark of an installer.
- The `orca` link scheme was registered for the account and led to the installed program.
- The program was started. After 25 s it was running, had a visible window titled Orca and
  listened on no TCP port.
- A second start with an invitation address ended with code 0.
- Another invitation address was opened through the registration, by handing Windows the address
  alone. One copy was running afterwards.
- The uninstaller ran silently. The program folder, the entry in the list of installed programs
  and the link scheme were gone, and the data folder was kept.

The picture was taken before the uninstall. It shows the Orca window in front, on the screen that
asks for a name. That is where a link leads on a machine where Orca has never run: the page goes
to Join a Pod, and joining starts with the name (`wantJoin` in `apps/desktop/src/App.svelte`).
Without a link the window shows the home screen. So a link reached the page of the release
program. The picture cannot say which of the two links it was, and the code field is not on that
screen.

Of the three windows in the record, `org.watchthelight.orca-siw` belongs to the plugin that keeps
Orca to one copy. It has no size, and a second start sends its arguments there. The window
without a title was not identified.

## The third trial

The same on `main`, three commits later. One of the three changed the program (`001e49e`).
Everything the second machine checked held again (`trial-49007316810.txt`). The notices file
came out with the same SHA-256 as in the second trial, and the two programs with other ones, as
they must after a change to the source. The run's picture showed the same screen as the one
kept from the second trial and was not kept.

The portable program of this run is the one whose sockets were recorded at the home screen
(`../network/home-release.json`). It was downloaded from the run, checked against the run's
sums and started on the development machine without being installed.

## The tag `v0.1.0`

Pushed on 2026-12-12 at `b0a2650`, after CI had passed there (run 49013203747). Between the third
trial's commit and this one only documents and records changed:
`git diff --stat 4ae3ef8 b0a2650 -- crates apps Cargo.toml Cargo.lock rust-toolchain.toml pnpm-lock.yaml package.json .github scripts/notices scripts/ci`
prints nothing.

The run took eight minutes. The second machine found what it had found in the trials. The
`draft` job ran for the first time: it checked the sums once more, attested the three files and
left a draft prerelease named "Orca v0.1.0" with the installer, the portable program, the
notices and the sums. Its notes are docs/releases/v0.1.0.md with the sums and the command
below added at the end.

The attestation says which workflow built the files, at which tag and from which commit. It is
kept by GitHub (attestation 80344792 of the repository) and entered in Sigstore's public
transparency log (entry 4371815070). That entry is public and cannot be taken back. It names
the repository, the workflow, the tag, the commit and the three SHA-256 values, and nothing
else.

Checked afterwards from the development machine, on the files downloaded from the draft
(`tag-49014450873.txt`, second part):

- `sha256sum --check --strict Orca-v0.1.0-SHA256SUMS.txt` held for the three files.
- `gh attestation verify <file> --repo watchthelight/Orca` ended with code 0 for each of them.
- Without signing in, GitHub showed no release for the repository. The draft is not public.

The two programs have other SHA-256 values than in the third trial, although the same source
went in. The portable programs of the two runs were compared byte by byte: 24 of 15646208 bytes
differ, namely the time the linker writes into the file, three more copies of it, and one
identifier of 16 bytes beside them. So a second build of the same source does not give the same
file, and the sums of a release can only be checked against the attestation, not by building
again. The notices file has the same SHA-256 in the second trial, the third and this run.

The draft's files were not installed on the development machine and not started there. The
installed program of this run was started on GitHub's second machine only.

Publishing the draft is the owner's step (docs/RELEASING.md, step 6).

## The tag `v1.0.0`

Pushed on 2026-12-13 at `5ccc4f3`, after CI had passed there on the pull request (#27). Run
49052439031 went from 01:41:42 to 01:54:11 UTC: `build`, `verify` and `draft` all ended in
success. The build signed `Orca.exe` with Azure Artifact Signing and wrote `latest.json` with
the update key's signature. The draft held four files and the notes "Initial Release".

Read from the draft on the development machine, in a new folder, before it was published:

| Check | Result |
| --- | --- |
| `sha256sum` of the three files against `Orca-v1.0.0-SHA256SUMS.txt` | the same, `Orca.exe` is `a79126a6028148aa242bf7301b03dbbaf3b4796e032eee45a859b3817a7fe242` |
| `Get-AuthenticodeSignature Orca.exe` | `Valid`, issuer "Microsoft ID Verified CS AOC CA 03", with a time stamp |
| file version and product name | 1.0.0, Orca |
| `cargo run -p orca-update --example update -- verify latest.json Orca.exe` | "the signature holds for these 17505040 bytes" |
| `gh attestation verify Orca.exe --repo watchthelight/Orca` | accepted (exit code 0) |

The release was published at 01:55:22 UTC, not as a prerelease, and GitHub names it the latest.
After that, from the published address:

| Check | Result |
| --- | --- |
| `cargo run -p orca-update --example update -- fetch 0.9.0 <new folder>` | "offered: 1.0.0 after 555 ms", "downloaded and checked 17505040 bytes after 1448 ms", and the file it placed has the sum above |

The second machine of the `verify` job checks an installer, and this release has none. What it
did with the program alone is in the run's log and was not copied here. `Orca.exe` of this
release was not started on the development machine: the owner's own copy ran there.

## Not tried

- A Pod in the installed program, and anything with a music player. The machine has none.
- A machine without the WebView2 runtime, Windows 10, and an install over an older version.
- A link clicked in a browser or a chat program.
- A download of the published release in a browser by somebody who is not signed in. The
  update example fetched `latest.json` and `Orca.exe` without a token.
- A build that gives the same file twice.
