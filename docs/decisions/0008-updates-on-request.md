<!-- <wtl> project: orca | file: docs/decisions/0008-updates-on-request.md | author: watchthelight </wtl> -->
# 0008: Orca updates itself when asked

Status: accepted on 2026-12-12, on the owner's word ("please incorporate a check for updates
button in settings that downloads/installs the latest version").

## What was decided

The settings have a "Check for updates" button. Pressed, it reads one small file from Orca's
release page on GitHub. When that file names a newer version, a second button downloads the
program, checks it and puts it in place of the running one, and Orca starts again.

Nothing asks the release page by itself: not at start, not on a timer. A listener who never
presses the button never makes the request.

## How a download is trusted

- The list is `latest.json` of the newest published release
  (`github.com/watchthelight/Orca/releases/latest/download/latest.json`). Orca follows GitHub's
  redirects to two of GitHub's file hosts and to no other host, over https only.
- The list must name a version above the running one and the address
  `.../releases/download/v<version>/Orca.exe`. An older or equal version is no offer, so a copy
  of an old list cannot take a listener back to an old program.
- The program must carry a signature of Orca's update key over its bytes, and the signed
  comment of that signature must name the file `Orca.exe` and the same version. The public half
  of the key is compiled into Orca (`crates/update/src/lib.rs`). The private half is a secret of
  the `signing` environment of the repository and is used by the release workflow only.
- The Authenticode signature is a second, separate one, made by the workflow before the update
  signature. Orca does not check it at update time. Windows does when the program starts.

## How the program is replaced

A running program cannot be overwritten on Windows and can be renamed. Orca writes the new
program beside itself as `Orca.exe.new`, renames itself to `Orca.exe.old`, renames the new file
into place and starts again. The next start removes the old file. A failure on the way puts the
running program back under its name. The install is refused during a Pod.

## Why not Tauri's updater

Tauri's updater plugin runs an installer. The release is the portable program, so there is no
installer to run. The list has the plugin's format and the signature comes from Tauri's signing
command, so a move to the plugin stays possible.

## What this costs

- Orca had no update channel, and nobody could push anything to it. Now whoever holds the update
  key and can publish a release on the repository can replace the program on a listener's
  machine, at the listener's own press of a button. Both are needed: the key alone has no place
  to publish, and a release without the key's signature is refused.
- A lost key ends updates for every copy already out. A new key needs a new program handed out
  by hand.
- Two more destinations, on request only: `github.com` and GitHub's file hosts.
