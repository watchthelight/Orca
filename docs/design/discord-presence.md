<!-- <wtl> project: orca | file: docs/design/discord-presence.md | author: watchthelight </wtl> -->
# Orca in the Discord status

Asked for on 2026-12-14: "please add Discord Presence/RPC so Orca shows as a utility with an
icon that people are using", then "Make it show X of X people when there is an active Pod".

## What Discord is given

Code: `apps/desktop/src-tauri/src/discord.rs`, test `the_activity_has_the_icon_and_never_a_track_or_a_name`.

| When | Activity |
| --- | --- |
| Switch off | nothing; an activity set before is cleared |
| On, no Pod | Orca's name and icon (art asset `orca`), the time Orca started |
| On, in a Pod (open, or away and coming back) | the same, plus state "In a Pod" and party size [people now, 8] |

No track, no title, no name of anybody, no invitation, no address. The party id only ties the
size to this copy's activity (`orca-<pid>-<start>`); it carries nothing about the Pod and no
join or spectate secret is set, so Discord offers no "Join" button.

The count is `people(view).length` on this side (App.svelte), so it moves when somebody joins or
leaves, and the Pod's seats are `SEATS` (8).

## How it gets there

Through the Discord app's local connection: the named pipe `\\.\pipe\discord-ipc-0` to `-9` on
this computer, frames of opcode, length and JSON (handshake, then `SET_ACTIVITY`). Orca sends
nothing over the network for it and nothing to Orca's services.

- Discord not running: the pipe is missing, the open fails at once, and the worker tries again
  every 10 seconds in the background (`RETRY`). Nothing waits on it and nothing is shown as an
  error. When Discord starts, the next try sets the activity.
- Discord quits or closes the pipe: the worker drops it and goes back to trying.
- Discord refuses the handshake (an unknown application id): logged at info, tried again later.
- Settings shows "Discord shows Orca now." or "Discord isn't running, or hasn't answered yet"
  from `discord_state`, read every 2 seconds while Settings is open.

## Default: off

The status is seen by other people: everyone who can see the listener's Discord profile, in
every server they share. Turning it on tells them that the listener uses Orca and when they are
in a Pod. Orca's rule is that something leaves the listener's hands only for things they start
(privacy policy, "The short version"), and the other choices that show the listener to others,
friends and online status, are off until turned on. So this is off too, and offered once in the
intro's privacy page with the same line as Settings, saved to the same value (`discord.presence`
in the page's storage, lib/profile.ts).

## The Discord application: not made yet

Discord shows an activity under the name and art of a Discord application. None exists for Orca
(no entry in the vault, no note). Making one needs the owner's Discord sign-in, so it was not
made. What has to be made, at https://discord.com/developers/applications :

1. New Application, named `Orca` (the name Discord shows in the status).
2. Rich Presence, Art Assets: upload the Orca icon, at least 512 by 512 PNG
   (`apps/desktop/src-tauri/icons/icon.png` scaled up from the source art, or the source art
   itself), with the key `orca`. The code asks for that key.
3. Optional: App Icon set to the same picture, and a description.
4. Copy the Application ID (a number; public, not a secret). Give it to the build as
   `ORCA_DISCORD_CLIENT_ID`: a repository variable read by the release workflow like
   `ORCA_SPOTIFY_CLIENT_ID`, or the environment variable when Orca starts for a test copy.

No client secret, bot or OAuth redirect is needed; local presence uses the id only.

Until the id is built in, the switches in Settings and in the intro are disabled and say "This copy of Orca can't
show itself in Discord: it was built without Orca's Discord app id."

## Checks

Results are filled in from the test machine runs in docs/design/settings-2.0.md, section
"Discord".
