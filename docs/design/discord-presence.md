<!-- <wtl> project: orca | file: docs/design/discord-presence.md | author: watchthelight </wtl> -->
# Orca in the Discord status

Asked for on 2026-12-14: "please add Discord Presence/RPC so Orca shows as a utility with an
icon that people are using", then "Make it show X of X people when there is an active Pod".

## What Discord is given

Code: `crates/app/src/discord.rs`, test `the_activity_has_the_icon_and_never_a_track_or_a_name`.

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
- If Discord quits or closes the pipe, the worker reconnects. It also drops a pipe if
  Discord does not answer the latest activity request within five seconds. A ping or
  an earlier reply does not extend the wait. On reconnect the worker sends the current
  count and the original start time, even if the Pod has not changed again.
- Each handshake or activity gets five seconds for the write and the reply together.
  A stuck write, refused activity or failed handshake leads to another attempt while
  sharing is on. If a clear fails, the connection closes and the worker stays off.
- If Discord answers READY and then drops the first activity, Orca checks
  the remaining pipes for the same account. When READY includes a user id,
  the worker keeps that number in memory to match replies on retries. It
  never writes the number to settings or logs or sends it back to Discord.
  The worker forgets it when sharing stops. To switch accounts, turn sharing
  off, open the desired Discord account on its own and turn sharing on again.
- If sharing goes off and back on before the worker runs, it still clears
  the old activity and reconnects. A count from the new Pod cannot go down
  the old connection. If the switch changed during the handshake, the
  worker closes that connection without sending an activity.
- Privacy checks `discord_state` every two seconds while the switch is on and visible.
  It distinguishes waiting for the desktop app, failing to connect, receiving
  no activity confirmation and Discord accepting the activity. Each change
  to the count needs its own confirmation. Discord controls who can see it.

## Default: off

The status is seen by other people: everyone who can see the listener's Discord profile, in
every server they share. Turning it on tells them that the listener uses Orca and when they are
in a Pod. Orca's rule is that something leaves the listener's hands only for things they start
(privacy policy, "The short version"), and the other choices that show the listener to others,
friends and online status, are off until turned on. So this is off too, and offered once in the
intro's privacy page with the same line as Settings, saved to the same value (`discord.presence`
in the page's storage, lib/profile.ts).

## The Discord application

Bash made it on 2026-12-14: name Orca, the whale as the app icon. Its Application ID (the
client id, a public value) is kept out of the repository like the music services' ids: the
release workflow reads it from the repository
variable `ORCA_DISCORD_CLIENT_ID`, set the same day; a run reads the environment variable of
that name first. One application serves both the status and the picture sign-in.

No client secret exists anywhere in Orca: not in the program, the repository or CI. A desktop
program cannot keep one.

What the Developer Portal must have, at https://discord.com/developers/applications , Orca:

1. Rich Presence, Art Assets: the Orca icon uploaded with the key `orca`, at least 512 by 512.
   The status asks for `large_image: "orca"`; the app icon alone is not an art asset, and
   Discord shows no picture for a key it does not have.
2. OAuth2, Redirects: `http://127.0.0.1:43119/callback`, exactly (the picture sign-in's
   loopback address, `DISCORD_REDIRECT_PORT` in crates/catalog/src/token.rs).
3. OAuth2, Public Client: on. Discord's OAuth2 page accepts a code exchange with the client id
   and an S256 PKCE verifier and no secret (token auth method `none`), and accepts a refresh
   that way "only for applications configured as public clients". The same page also says every
   call needs a secret, so the first live sign-in is the proof; if Discord refuses the exchange
   without a secret, the exchange would have to go through Orca's Worker, which needs Bash's
   word before any deploy.

Until a copy has the id, the switches in Settings and in the intro are disabled and say "This
copy of Orca can't show itself in Discord: it was built without Orca's Discord app id.", and
the picture choice says the build has no sign-in for Discord.

## The Discord picture

Profile in Settings, and the intro's one picture page (just before privacy), beside the music services' pictures.
Off until picked.

- Connect signs in to Discord in the browser with the authorization code and PKCE, asking for
  `identify` only. The line before the press says what Orca gets: the user id, name and picture,
  of which it keeps the picture. The refresh token is kept in the Windows Credential Manager
  (entry `orca-discord-refresh-token`), as TIDAL's is.
- The picture: `GET https://discord.com/api/v10/users/@me`, then the PNG at
  `cdn.discordapp.com/avatars/<id>/<hash>.png?size=256`, or Discord's default picture for an
  account without one. Id and hash are checked to be plain before an address is made
  (`discord_picture_from`, crates/catalog/src/picture.rs). Only those two hosts are reachable.
- It is shrunk and kept exactly as a music account's picture is (`avatar_save`, source
  `discord`), and reaches the Pod the same way.
- Refresh takes it again. Discord or the network out, a cancelled or expired sign-in, or a
  sign-out: the last picture stays and the reason is said beside the button.
- Local RPC was not used: its AUTHORIZE is open only to approved apps and up to 50 testers, and
  its token route needs the client secret (Discord's RPC page).

## Checks

Run `cargo test --locked -p orca-app -p orca-native discord` for the local checks.
The Windows tests use their own named pipes. They do not publish an activity.

To check the connection without showing a Pod, supply `ORCA_DISCORD_CLIENT_ID`
and run `cargo test --locked -p orca-app --lib live_discord_acknowledges_a_clear -- --ignored --nocapture`.
If no pipe returns READY, the test opens fresh pipes without writing anything and
reports whether they close within 100 ms. It prints no Discord account data.

For a live check, use a test profile with Discord running and no call in progress.
The following test shows a temporary Pod to people who can see that profile.
Set `ORCA_DISCORD_CLIENT_ID` for the test process and opt in with
`ORCA_DEV_DISCORD_PRESENCE=on`. Run
`cargo test --locked -p orca-app --lib live_discord_presence_across_restart -- --ignored --nocapture`.

1. Check that Discord shows 2 of 8. When the test reports the acknowledgement,
   quit and reopen Discord within 90 seconds.
2. The worker resends 2 of 8, then asks for 3 of 8. Check the profile during the
   15 seconds before the test turns the switch off.
3. Check that Orca disappears from the profile. The worker can also report that
   it stopped showing the activity if the pipe broke. Record the visible result
   separately from the test result.

See the [Discord presence audit](../../PROJECT_STATE.md#discord-presence-audit-2026-12-19)
for the measured results.
