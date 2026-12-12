<!-- <wtl> project: orca | file: docs/evidence/release/README.md | author: watchthelight </wtl> -->
# Release evidence

What the release workflow did when it was tried (`.github/workflows/release.yml`,
docs/RELEASING.md). A trial is a run started by hand without a tag. It builds the files and tries
them on a second machine, and it leaves no release draft.

| Run | Commit | Result | Record |
| --- | --- | --- | --- |
| 49002580397 | `0a81e1d` | build passed, verify failed | none kept |
| 49005464727 | `94f5e8e` | build and verify passed | `trial-49005464727.txt`, `installed-orca-49005464727.png` |
| 49007316810 | `4ae3ef8` | build and verify passed | `trial-49007316810.txt` |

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

## Not tried

- A Pod in the installed program, and anything with a music player. The machine has none.
- A machine without the WebView2 runtime, Windows 10, and an install over an older version.
- A link clicked in a browser or a chat program.
- The `draft` job, which attests the files and makes the release draft. It runs for a tag only,
  and no tag has been pushed.
