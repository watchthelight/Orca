<!-- <wtl> project: orca | file: docs/plans/native-app-2.6.md | author: watchthelight </wtl> -->
# The native program for 2.6.0: the two halves in one

This is the last step of docs/plans/native-interface-2.6.md before the release: `apps/native`,
package `orca-native`, binary `orca-native` (the release renames it). It joins the shell library
(`crates/app`, docs/plans/native-shell-2.6.md) to the Rust interface (`crates/interface`, drawn by
`crates/ui`) in one program with no WebView. The Tauri program in `apps/desktop/src-tauri` is
untouched and is still the program that ships.

What is written here as done was run in the test machine with `scripts/vm/vm-perf.ps1` and
`scripts/vm/vm-shots.ps1`. What was not run is written as not run.

## How it is put together

```
main.rs        starts like src-tauri/src/lib.rs `run`, builds the shell, opens the window
host.rs        `Host` for the shell library: the data folder, the resource folder, a way out
single.rs      one copy at a time: a named mutex and a message window for the hand-over
inbox.rs       how other threads leave what happened for the window (`Msg`) and wake it
shell.rs       `Shell`: the page's App.svelte as state and rules (no drawing)
scenes.rs      `Shell` as a window: which screen shows, which control calls what
tray.rs        the tray icon and its two menus (tray-icon crate)
store.rs       profile.ts as a small JSON file in the data folder
covers.rs      covers fetched by the shell, decoded and kept on the window's thread
question.rs    the question dialog (the interface crate has none yet)
words.rs       the words the interface crate does not hold yet
marks.rs       the `orca: startup` lines
dev.rs         ORCA_DEV_LAB, ORCA_DEV_SIZE, ORCA_DEV_AT
icon.rs        the program's picture, drawn from the title bar's mark
invite_link.rs lib/invite.ts, the https form of an invitation link
build.rs       embeds a manifest for the common controls, version 6
```

`build.rs` is there because a build of the whole workspace (`cargo test --workspace`, which the
pre-commit gate runs) gives the tray menu's crate the common controls' version 6 imports, and a
program without a manifest that asks for them loads version 5 and does not start
(`STATUS_ENTRYPOINT_NOT_FOUND`, found when the gate ran the program's tests). The linker writes
the manifest, so the program and its tests carry it however they are built.

Two kinds of thread meet in `Shell`:

- The window's thread owns every piece of state. `orca_ui::window` calls `App::view` to build a
  frame and `App::event` for each press, key and wake.
- Everything else (the shell library's events, every call that can take time, the second-start
  listener, the tray's menu handler) puts a `Msg` in the `Inbox` and calls `Waker::wake`. The
  window takes the lot out at the start of its next event (`Shell::drain`). No call waits for
  the window and the window never waits for the shell.

`orca-ui` gained what a program around the window needs (all additions, nothing that was
renamed): `Command::{Hide, Show, Compact, Exit}`, `Waker::{show, exit}`, `Event::Seen`,
`Options::icon`, and `App::{created, presented}` as default methods. `created` is called when
the window exists and `presented` when its first frame has been drawn; the startup marks and the
tray come from them.

### Startup, in order (as `run` in lib.rs does it)

1. `diag::start`, `wait_for_replaced_copy`, `update::clear_leftover`.
2. `single::claim`: the named mutex `Local\org.watchthelight.orca.native`. A second start hands
   its arguments (a JSON list, the program's own path first) to the first copy's message-only
   window and ends with code 0 and no window. The first copy gives them to
   `App::second_start` and brings its window forward. `ORCA_DEV_MANY` skips all of this.
3. A tokio runtime of two worker threads; `App::new(host, handle, Config::from_env)`.
4. `keep_opened_link(arguments)` and `scheme::register()` (a first start only).
5. `on_event` puts every event in the inbox. `start_services()`. The supervisor runs on its own
   thread with a `StartupDriver` that does nothing, because the window exists from the start and
   shows itself when its first frame is drawn.
6. The window opens (1100 by 740 logical pixels, least 880 by 600, as tauri.conf.json says).
   `created`: mark `window_created`, stages `request` and `splash_painted`, the tray, and the
   first reads (version, players, sign-ins, crash note, a link opened outside, the update look,
   the friends' name). First frame: mark `first_frame`, stage `interface`, then
   `start_background_work(displays)` and mark `services_up`.

The window of the Tauri program was not remembered between runs (there is no window-state
plugin in `src-tauri/Cargo.toml`), so this one does not remember either.

### Data

`host::data_folder` is `%LOCALAPPDATA%\org.watchthelight.orca`, the folder Tauri's
`app_local_data_dir` gives, so an installed copy finds its friends, sign-ins, crash notes and
Web Control state. `ORCA_DEV_DATA_DIR` replaces it in debug builds. The resource folder is the
folder the program file is in.

What the page kept in localStorage is `profile.json` in that folder with the same keys and
values as text: `orca.player`, `orca.name`, `orca.hue`, `orca.queue-hidden`,
`orca.compact-on-top`, `orca.tray-told`, `orca.intro-seen`, `orca.updateChecks`, `sky.live`,
`sky.lat`, `sky.lon`, `sky.held`, `cover.light`, `discord.presence`. The values an install kept
in the WebView's own database are not read: a person who moves from the Tauri program to this
one is asked for the name again and sees the intro again (risk 3 below).

## The state machine

The screens and the order that chooses between them are `App.svelte`'s (`screenKey`):

| State | Screen |
| --- | --- |
| a Pod, and Settings opened in it | Settings |
| a Pod over; a guest connecting or waiting (outside the compact player's window) | standby |
| a Pod, host, invitation face | invitation |
| a Pod otherwise | the Pod: people, stage, queue, controls |
| a guest whose Pod is connecting | Join, its button saying it waits |
| the intro is owed | intro |
| `screen` = settings, name, join, friends | that screen |
| a Pod this side left that had tracks | standby with "You left the Pod." |
| otherwise | Home |

The compact player replaces the whole window while it is on and a Pod exists. A question or the
crash report stands over any screen; they are asked in the page's order: quit, an opened link
while in a Pod, leave, the crash report, close (once), then this program's own (clear queue,
remove a friend).

Rules that were carried over, each with a test in `shell_tests.rs`: a Pod new to the window
opens on the player; somebody asking brings the host back to the invitation, a friend coming in
takes the host to the player; a join that was turned down or never reached the host goes back to
the code field with the reason and is never a Pod on this side; a link opened outside goes into
the code field and nothing is contacted before Join is pressed; leaving after tracks played
shows the Pod's last screen before Home; the compact player gives way to the full window when
the Pod is gone or a question comes up; closing the window follows `close_requested`.

## What a control calls

"Call" is the method of `orca_app::App` that the page's `invoke("...")` maps to. Commands to the
Pod go through `pod_command` with the JSON the page sends (`{"do": ...}`), built with
`serde_json::json!` and read by the engine's own `Command` type.

| Screen | Control | Calls |
| --- | --- | --- |
| Title bar | minimize, maximize | window |
| | close | `close_requested`: Close ends the program, Ask waits for `CloseAsked`, Hide hides |
| | update arrow | Settings at Updates |
| Home | player row, menu | none (choice kept in `profile.json`) |
| | Open, Restart | `open_player`, `restart_player`, then `player_status` |
| | Create a Pod | name first if it does not fit; `pod_create(player, name, hue)` |
| | Join a Pod | name first; Join screen |
| | Settings, Friends | screens |
| Name | Continue, Enter | keeps the name; `friends_set` (tell the friends); goes on |
| Join | Join, Enter | `pod_join(player, name, hue, invitation)` |
| | Cancel, Back while connecting | `pod_close` (the start is abandoned) |
| | Refresh | `friends_state` |
| Invitation | Copy link | `link_shorten`, else the https form; clipboard |
| | Copy code | clipboard |
| | New link, New code | `pod_command` `new_link`, `new_code` |
| | Let in, Decline | `pod_command` `answer` |
| | Ask before letting anyone in | `pod_command` `confirm_everyone` |
| | End Pod | `pod_close` |
| | Queue (title bar) | the player face |
| Standby | Cancel, Home | `pod_close`, Home |
| | Join (a join that failed) | `pod_close`, Join |
| Pod | previous, play or pause, next | `pod_command` `previous`, `play` or `pause`, `next` |
| | mute | `pod_command` `mute` |
| | queue toggle | kept in `profile.json` |
| | compact | `compact_player_used`, the window as the compact player |
| | shuffle, repeat | `pod_command` `shuffle`, `repeat` |
| | clear queue | question, then `pod_command` `clear` |
| | a queue row | `pod_command` `jump` |
| | a reaction | `pod_command` `react` |
| | invite (title bar, empty seat) | the invitation face |
| | Leave or End Pod | `pod_close` |
| | gear (title bar) | Settings over the Pod |
| | Pod chat (controls) | opens the chat panel; Enter in its field sends `pod_command` `chat` |
| | Add tracks (queue) | opens the panel (`pod_reach`, `library_state` are read); its Search tab, search field and note field take typing |
| Add tracks | the search field | after 280 ms of rest: `track_link` for a pasted link, `library_find` when the library can be read, else `track_search`; an answer for an older text is dropped |
| | Play next, Add (a row) | `pod_command` `add` with `place` `next` or `end`, the cover address along, the note with the first track; the row says "Adding" after 180 ms and "Added" when the Pod took it |
| | the measurements strip | opens the sync panel with `sync_presets` |
| Sync panel | Balanced, Precision, Smooth | `pod_command` `tuning` (the preset, the hand-set offset kept) |
| | Restore defaults | `pod_command` `tuning` (Balanced) |
| | Follow the Pod | `pod_command` `follow` |
| | Resync, Reset clock | `pod_command` `resync`, `reset_clock` |
| | Export diagnostics | clipboard, the report the page copies |
| | the three sliders | pressed and dragged: the value is shown while the knob is held and `pod_command` `tuning` goes once, at the release; the arrow keys on a focused slider move it by its step |
| Pod controls | the seek slider | dragged: the knob is shown where it is held, `pod_command` `seek` goes at the release, and the knob stays 1.5 s or until the Pod's timeline has a new generation |
| | the volume slider | dragged: `pod_command` `volume` at most every 80 ms and always at the release |
| Compact | previous, play or pause, next | as in the Pod |
| | pin | kept in `profile.json`, the window's level |
| | full window | the full window again |
| | close | as the title bar's close |
| Settings | tabs | which pane; Friends also `friends_list`; opening reads `app_info`, `usage_state`, `discord_state`, `desktop_shortcut(None)`, `sync_presets`, `friends_summary`, `accounts` |
| Music player | a player's row | kept in `profile.json` (as Home's menu) |
| | Open <player> | `open_player`, then `player_status` |
| | Sign in, Cancel, Sign out | `account_sign_in`, `account_cancel`, `account_sign_out`, then `accounts` |
| | Clear matches | `clear_matches` (the result is said under the Pod's line) |
| Sky | Follow the sun | `sky.live` in `profile.json`; with no place kept, `sky_locate` stores `sky.lat` and `sky.lon` |
| | Light the window with the cover | `cover.light` in `profile.json` |
| Friends (Settings) | Refresh, Make a code, Copy, Send request, Accept, Decline, Cancel, Remove, Ask to join | as on the Friends screen, the code in its own field |
| Privacy | Send usage counts | `usage_set`, then `usage_state` |
| | Show Orca in my Discord status | `discord_set` (through `tell_discord`); `discord_state` is read every 2 s while the pane shows |
| Updates | Check for updates | `update_check` |
| | Install (after a check found one) | `update_install(None)`; in a Pod a question first, then `update_install(Some(true))` |
| | Check automatically | `orca.updateChecks` in `profile.json` |
| | Desktop shortcut | `desktop_shortcut(Some(on))` |
| Help and about | Copy address | clipboard |
| | Show the intro again | `orca.intro-seen` is owed again; Home shows the intro |
| | Save, Enter in the name | `friends_set`; in a Pod `pod_command` `rename` |
| | back | back |
| Friends | Make a code | `friends_code` |
| | Copy | clipboard |
| | Send request, Enter | `friends_ask(code)` then `friends_list` |
| | Accept, Decline | `friends_answer` then `friends_list` |
| | Cancel request | `friends_remove` then `friends_list` |
| | Remove (after a question) | `friends_remove` then `friends_list` |
| | Ask to join | `listed_ask` then `pod_join` |
| | Refresh | `friends_list` |
| | Open Settings | Settings at Friends |
| Intro | Next, Back, Skip | the page, `intro-seen` kept at the end |
| | the artist's name | `open_page("artist")` |
| Questions | quit | `quit_orca` |
| | an opened link in a Pod | `pod_close`, the code field |
| | leave | `pod_close` |
| | close, once | `profile.json` `orca.tray-told`, then `close_requested` again |
| Crash report | Send report | `crash_send(id, "", "", with_log)` |
| | Don't send | `crash_forget` |
| Tray | click, Open Orca | the window comes forward |
| | Play or Pause, Resync | `tray_toggle`, `tray_resync` |
| | Leave Pod, End Pod | `tray_leave` (the window asks first when somebody else is in) |
| | Quit | `quit_from_tray` (asks first in a Pod) |

Of the 81 commands, 51 are called from this program (counted with the list in
`apps/desktop/src-tauri/build.rs` against the method names in `apps/native/src`: 50 methods, and
the window's part of `compact_player`; the count was made by a short script of that kind and is
not a test. The five that the add panel brought are `pod_reach`, `library_state`,
`library_find`, `track_link` and `track_search`). Reading is also done by event: the Pod view and the
telemetry come as `Event::PodView` and `Event::PodTelemetry`, so `pod_telemetry` is not asked
for; `startup_state`, `splash_ready` and `quit_app` have no counterpart because there is no
loading window. What the loading window said when startup stalls or fails is said in a message
box (`notice.rs`, in the words of strings/startup.ts): "Still loading" once startup has waited
ten seconds for a step before the first picture (not for the night sky, which a window that
is up does not wait on), with OK to close Orca and Cancel to keep waiting, and "Loading
stopped" for a failed start or for a window that could not be made, with OK to close Orca
(exit code 1). A message box has no button named "Close Orca". A run whose error mode asks
for no error boxes (`SEM_NOGPFAULTERRORBOX`, as the installer's report does) writes the
words to standard error instead.

The events are handled as `App.svelte` and `session.svelte.ts` handle them: `PodRefused`,
`LeaveAsked` and `QuitAsked` bring the window forward first (a menu that has closed cannot say
why), `CloseAsked` opens the one-time question, `InvitationOpened` reads `take_invitation`,
`Tray` is written on the menu on the window's thread.

## The tray, closing and quitting

`tray.rs` makes the icon once, with the outside menu, and keeps a second menu for a Pod whose
entries are changed in place (as `src-tauri/src/tray.rs` does). The words are
`orca_app::tray::words` and `as_written`. A click on the icon and Open Orca bring the window
forward. The picture is drawn at start from the title bar's mark (`icon.rs`), so the tray and
the taskbar need no file.

Closing the window outside a Pod ends the program. In a Pod the first close asks (once per
run, and not again for somebody who read it, `orca.tray-told`), and later closes hide the window
so that the tray icon brings it back. A window that is hidden or minimized (`Event::Seen`)
stops looking for the players.

## The development switches

`ORCA_DEV_MANY`, `ORCA_DEV_PLAYER=sim`, `ORCA_DEV_ACCOUNTS=off`, `ORCA_DEV_DATA_DIR` work as
they did (the shell library reads them). `ORCA_DEV_LAB=<state>` shows a state of
`orca_interface::lab::build` in place of the screens (the compact player with
`ORCA_DEV_LAB="playing&compact=1"` and `ORCA_DEV_SIZE=360x160`). `ORCA_DEV_SIZE=<w>x<h>` sets
the size and lowers the least size to it. `ORCA_DEV_AT=<x>,<y>` places the window. A release
build reads none of the window switches.

## Startup marks

Each of `window_created`, `first_frame` and `services_up` prints a line on standard output
that starts with `orca: startup ` and holds JSON with every mark so far, in milliseconds since
the program began: `orca: startup {"first_frame_ms":623,"services_up_ms":623,"window_created_ms":294}`.
`scripts/probes/window-capture.ps1` reads the last such line from standard output or standard
error (it read standard error only before) and prints it with the capture. A release build has no
console of its own; its lines reach a parent that redirects its output, as the capture script does
(the release run below shows them).

## What is wired, and what is not

Not wired because the interface crate has no control for it (nothing was invented):

- Pod panels. The add panel is wired as pod/AddTracks.svelte has it: search with albums and
  artists, the Your library tab (shelves, Liked Songs, a list opened in place and Back, Add all),
  the heart and Add to playlist on a row, the marks of who in the Pod has a track (`ask`) and the
  chip in the head (`apps/native/src/library.rs`, `whohas.rs`; the parts are
  `crates/interface/src/screens/pod/found.rs` and `library.rs`). Not matched: the body's crossing
  when the tab or the open list changes and each row's arrival, the menu of playlists does not
  flip above its button near the window's lower edge and closes only on a press on a control or
  Escape, and the marks carry no pictures of people
  (the interface crate draws none anywhere). The phone's panel is wired (see below).
- Settings panes, what has no control in the interface crate: Sky's place (latitude, longitude, Use my location: switching Follow the sun on with no place
  kept asks `sky_locate` itself, and a refusal switches it off again, which the page does not
  do); the Friend settings button and a friend's own page (`friends_set`'s choices,
  `friends_forget`, `friends_stats`, `friends_picture`); Privacy policy, Terms and What the next
  report holds; Show licenses (`license_notices`); Send logs (the dialog has no field to type
  into, so `logs_preview` and `logs_send` are not called); the install's progress line
  (`Event::UpdateProgress`: the pane has no place for it).
- Values with no source in orca-app, shown as the interface shows them when it has none: the
  WebView2 version row reads "Version unknown" because this program has no WebView2
  (`app_info.webview` is empty), and the pane still carries the row's name. While `player_status`
  has not answered, the Music player list is empty and not guessed. Usage, Discord, the shortcut
  and the month are read when Settings opens; the month is left out when friends are off or the
  service does not answer.
- The sun dial's panel is wired (`dial.rs`, `gaps.rs`, `localtime.rs`): the button opens it, the
  sun is taken, thrown, sent to a place on the ring and stepped by the keys, and Back to
  Sunrise, Follow the sun and the sky's switch work. What it keeps is `sky.held` (a time kept
  when the sun stops, cleared when the sky is given back) and `cover.light`; `sky.live`,
  `sky.lat` and `sky.lon` are not the dial's, they are Settings' and the intro's. Not done: the
  panel shuts on Escape and on any other control's press, but a
  press on bare ground outside it does not shut it (a press on no control sends no event; it
  waits for `Event::Away`), and the focus mark on the sun (a handle is not reached by the
  keyboard, the arrows work while the panel is open). The unseen rehearsal dial is ported as the
  first-frame warm-up of the panel (`Shell::warm`: both grounds, half and fully open, covered,
  hovered, moved).
- The intro's choices are wired: Use my location (asked on the press, answered through
  `sky_locate`), Use friends and Not now (`friends_set`), the usage count and the Discord
  status, and somebody who saw an earlier intro is shown its new page, the sky, alone. The
  picture page stands before the privacy page as in `Intro.svelte` (six pages in all): it holds
  the picture choices of Settings' Profile pane (`picture_choices` with `centered`, state and
  presses of `more_picture.rs`, the small WebP made by `picture.rs` with the `image-webp`
  encoder), and the kept picture is read when the page comes up. The browser's laboratory gives
  its intro no picture snippet, so the laboratory states `intro` and `intro-2` to `intro-5` are of
  five pages, and `intro-picture` shows the sixth, which has no reference. The terms and the privacy policy are read in place
  (`screens/doc.rs`, the reader of `lib/doc.ts`), the friends choice says when it could not be
  saved, the usage and Discord choices are read back and say so when they did not stay, and a
  saved choice shows its moment of "Saved". A choice that cannot be read at the start (the page's
  `usageNotRead`, `friendsUnread`) cannot fail here: the state is read in the program.
- Join lists the Pods that hosts listed (`listed_pods`, Ask to join) and Friends says what a
  change came to (the request sent, You're friends, a request taken back too late, a failure,
  the list that could not be read again with its Refresh). A friend's or a listed host's
  picture is asked for (`friends_picture`), decoded off the window's thread (`pictures.rs`, the
  `image-webp` crate, since the Skia build reads no WebP) and drawn in the disc; it appears at
  once where the page fades it in. The window's copy now says when it failed
  (`Event::CopyFailed`) and the button says the code could not be copied; the code is not
  selected for a hand copy.
- Home carries a Pod being made: the buttons say Connecting and Cancel once WAIT has gone by
  and Cancel gives the Pod up. Join's button crosses its words as Home's do.
- The crash report takes the note and the reply address (a text area of the interface crate,
  `Field::area`) and sends them with the report, says why a send failed and shows the
  reference once it went. The logs dialog is not built as a window of its own here (see
  Settings above).
- The chat's Send button is enabled as the page enables it, and a line the Pod refused stays in
  the field, with the page's line under it, to send again.
- Scrolling is done for the regions that have a name and scroll (`Node::scrolls`: Settings,
  Friends, the panels' lists, the queue's rows). The Settings pane keeps its offset when the tab
  changes (the page does not say whether it does). The queue list ends where the list does: a
  queue of 500 rows scrolls to its last row. A click on a row does nothing and a double click
  or Enter plays it, as the page's (`Node::double`, `Event::Double`); the up and down arrows
  walk the focus along the rows as the page's do, and Tab and the arrows bring the focused
  control into view as a browser does for a focus from the keyboard: not at all when it is in
  view, to the nearer edge when it is partly in view, to the middle when it is out of view
  (`scroll::reveal_delta`, Blink's `ScrollAlignment::CenterIfNeeded`, from memory of its
  source and not read on a date). The focused row and two on each side are always built.
  The dim of a row that waits for the host (`row--waiting`, after 180 ms), the dedication under
  a title (`row__note`, italic as the browser slants a face with no italic) and the question
  before the queue is cleared (in the footer, not a dialog) are drawn as the page draws them.
- Motion: a screen whose Pod this side let go fades from the Pod as it last stood. Not built:
  the cover cross-fade. What crosses live is in the next section.

Not done in this program, for its own reasons:

- The compact player's saved place is kept for the run only.
- `log_page`: nothing logs what a page caught, because there is no page.
- The dates in the crash report are UTC (the page used the locale).
- `ORCA_DEV_DEBUG_PORT` and `ORCA_DEV_NET_LOG` mean nothing without a WebView. The records in
  docs/evidence/network must be taken again for this program.

## The people row, the end of a Pod and four motions

- The guest's menu (`people.rs`, `podrow.rs`). The host opens it from a guest's name; Escape, a
  press anywhere else (`Event::Away`, sent only while the menu is open: `App::dismissable`) and
  the same name again close it, the arrows walk its items round the ends, and it opens with the
  focus on its first item. Guests may change the queue and Guests can control playback send
  `pod_command` `permissions` with the other one kept and leave the menu open. Transfer host to
  <name> sends `offer_host` and closes; it is off (soft, with its reason under it) unless the
  view says `can_offer` is "yes", and says why for "needs_update" and "unsupported". With an offer
  standing the item reads Take back the offer. Remove <name> from Pod asks once ("Yes, remove
  <name>") and then sends `remove_guest`.
- The offer from both sides, at the end of the row. The guest it is offered to reads "<host>
  offered to transfer host to you" with Accept (off while accepting and for a build that cannot
  host) and Decline (`answer_offer`); the host reads "Asked <name> to host" with Take back; the
  others read whom it is between. How an offer came out (`offer_past`) is said once under the
  Pod, and the number of the first view is the one already past.
- Add friend: the people icon beside a name and the guest menu's item, for a person with an Orca
  id who is not this side and not yet a friend or asked. The friends and this side's id are read
  when the Pod opens (`friends_state`, `friends_list`); the press sends `friends_ask` with the id,
  the icon goes once the service has answered, and "You and X are friends", "Friend request sent
  to X" or the failure is said for 6 s ahead of the offer's lines.
- A seat that arrives, the empty seat that comes back and the offer's words and buttons fade in
  where they stand over the enter time on the enter curve (`@starting-style`).
- The focus a menu opens with is drawn only when a key opened it: after a pointer press
  `:focus-visible` shows no ring (`Command::FocusQuiet`). Home's player menu is dismissed by
  Escape, a press away or any other control, and its arrows, Home and End walk its rows, as the
  popover of PlayerSelect.svelte does.
- End Pod with others in the Pod asks first ("End the Pod for <name> too?", or for everyone when
  there are two or the name is over 16 characters) with End Pod and Cancel.
- The line the Pod last said stands at the row's end, and who the Pod waits for while an
  advertisement plays.
- The stage's trouble line (`stage.rs`, `lib/standing.ts` `troubleOf`) with Open <player>
  (`open_player`), Follow the Pod (`follow`) or Resync (`resync`); the cover shrinks by what the
  line takes, as in the page.
- The card at the end of a Pod (`recap.rs`, `lib/recap.ts`): on the standby screen of a Pod this
  side ended with a track played, and of one the host ended, from the Pod as it last stood open.
- A screen whose Pod is gone fades out as it did in the page: it is drawn from the Pod as it last
  stood (`PodRow::gone`) while the screens cross.
- The cover cross-fade (`artfade.rs`, `Artwork.svelte`, `Backdrop.svelte`): the new cover comes in
  over 400 ms on the ambient curve over the old one, which stays whole until then; a cover not
  there after 600 ms lets the old one fade out on the exit curve; a track known to have no cover
  takes the picture at once. The stage, the picture behind the window and the compact player's
  cover use it.
- The compact player's glide (`crates/ui/src/glide.rs`): the window goes from one size to the
  other over 240 ms on the standard curve, one step with each frame on the display's beat
  (`SetWindowPos`, one call for place and size), unless Windows' animation effects are off. Only
  the environment shows meanwhile, as in the page (`switching`), and `Event::Compacted` ends it
  (or 800 ms of patience). The compact player's cover and environment are the track's.

## The phone's panel (Web Control)

`phone.rs` (apps/native) and `screens/pod/phone.rs` (interface crate) are
pod/WebControl.svelte. The phone button opens the panel and asks the shell library whether Web
Control runs (`webcontrol_opened`); until it answers the panel shows neither face. The two
choices (Same Wi-Fi, Any network) start it (`webcontrol_start` with `local` or `relay`), a
start in progress disables both and says "Starting", a refusal is said under them, and once it
runs the panel shows the address as a QR code with the address under it and a Stop button
(`webcontrol_stop`). The two faces cross in the time of a state change. The code is made by
`crates/interface/src/qr.rs`, a port of the `qrcode-generator` package the page uses, and
`crates/interface/tests/qr.rs` holds that package's output for four texts, which the port
gives module for module. While Web Control runs, `Shell::tell_phone` hands the shell library
what the window wears (`web_control_theme`: the mode, the six sky colours, the ground and the
foreground, rule and solid colours) whenever it changed, as lib/remotetheme.ts did every 400 ms
with the page's computed styles. The port and relay rules are unchanged: the panel calls
only the shell library's own functions and opens nothing of its own.

The address under the code is selectable as the page's is (`user-select: text`): a drag
selects, a double press takes a word, a triple press all of it, Ctrl+C or Ctrl+Insert copies
and Ctrl+A selects all (`selectable.rs`).

Not matched: the colours are written as `#rrggbb` or `rgba()` where the page read the
browser's own text for them.

## Installing over an older Orca, and the taskbar identity

`orca_install::run()` is the first call of this program's `main`, as it is of the WebView
program's: the running `Orca-Install.exe` installs, an installed copy given `--uninstall`
removes itself, and any other start only reads its own entry. The installer replaces an older
Orca of the same account (`crates/install`): its own install (`Programs\Orca\Orca.exe`) is
updated in place, with the old program moved aside and put back if the launch fails; an older
NSIS install (the 0.1.0 setup, whose entry names an `uninstall.exe`) is uninstalled silently
(`/S _?=<folder>`, no flag that deletes the data folder) and, where that does not work or its
uninstaller is gone, taken over: its entry is replaced and a Start menu link that still points
into its folder is removed. A version newer than the installer's is never touched, an entry of
any other kind still stops the install, and no step reaches the data folder
(`%LOCALAPPDATA%\org.watchthelight.orca`). The tests run these cases against a sandbox key and
folder, with a stand-in for the old uninstaller; the real NSIS uninstaller was not run.

A replace is said once. When the installer takes the place of an older NSIS install (uninstalled,
or taken over after the uninstaller failed) it writes the older version into the program's own
entry (`ReplacedVersion`); a first install and an in-place update write nothing. The first start
reads and clears it (`orca_install::take_replaced`, the running program's entry only) and Home
shows one line in the place of the failure line under the buttons, as a polite live status:
"Orca 0.1.0 was replaced. Your settings are kept." (or "An older Orca ..." when the old entry
named no version). A press on it, or on anything else on Home, puts it away; it has no motion
of its own, as the failure line has none. The lab state is `home-replaced`.

The taskbar identity: neither program sets an explicit AppUserModelID. Tauri 2.13, tao and wry
have no call to it (searched in the crates this tree builds with), `crates/install` writes the
Start menu link with only a target and a working folder, and the native program and its window
library have none. Windows then groups a window by the path of its program, and a pin made
from a running window or from the Start menu link names that path. So pins and grouping carry
over to this program as long as it is installed at `Programs\Orca\Orca.exe`. Adding an explicit
ID to this program alone would split a window from its pin: if one is ever added, the Start
menu link has to carry the same `System.AppUserModel.ID`, and pins made before would still
break.

## Scrolling, dragging and moving, as they run

- Wheel and keys (`crates/ui/src/scroll.rs`, `window.rs`). A wheel notch is 120 of Windows'
  delta, times Windows' lines (`SPI_GETWHEELSCROLLLINES`, read at every turn, 3 by default) times
  100/3 pixels, so 100 pixels at the default; `WHEEL_PAGESCROLL` makes a notch a page. A key
  steps 40 pixels, a page key 0.875 of the view. The wheel animates along
  cubic-bezier(0.42, 0, 0.58, 1) for 14 - delta/60 sixtieths of a second kept in 6 to 12 (200 ms
  to 100 ms), a key for 9 sixtieths, and a scroll that arrives on a running one retargets it
  from where it stands. A touchpad's pixel deltas and Windows' animation setting off scroll at
  once. All of it is Chromium's, read from its source on 2026-12-16; `scroll.rs` names each
  file. The innermost region under the pointer that can move that way takes the wheel, an outer
  one takes it when the inner is at its end. Home, End, Page keys and the up and down arrows
  scroll the region that holds the focused control or else the one under the pointer; a focused
  slider keeps its keys. Regions are known by the key of their name, and the window keeps their
  offsets between frames, so a screen built again keeps its scroll.
- The queue's rows (`screens/pod/queue.rs`). The rows are a region named `queue-rows` with the
  thin bar. Every row is 56 pixels, so only the rows within four rows of the view (the place
  the list stands and the place it is going to, and the rows still on their way from a place
  in view) are built, and a spacer of the right height stands for each stretch left out: the
  bar and the offsets are the whole list's, and a frame costs what the view holds and not what
  the queue holds. A row held by its grip (`Node::carry_in`) is carried along by the window:
  while the pointer is within 36 pixels of the list's top or bottom edge or beyond it, the list
  moves at up to 720 pixels a second (`scroll::edge_speed`, the page's `EDGE` and `EDGE_SPEED`),
  by the time since the last frame, at most 50 ms, with frames only while it can still move, and
  the window tells the shell with a `Carry` whose `scroll` is the offset; the gap and the place
  of the held row are read from where the rows stand in the layout, so they do not depend on
  where they are drawn. A row's own buttons show while it is pointed at or holds the focus
  (`:hover`, `:focus-within`, 150 ms): the other recording (Use it, `accept_alternative`), a
  link to paste (Paste link, for a track the service does not have unless the player is the
  simulated one, with its field, Use link and Cancel; `track_link` and then `attach`, a link of
  another service refused in words under the field), move to top (not on the first row, a
  `move` to `next` shown at once like a drag) and remove (`remove`, which stays in the list until
  the Pod has answered, as the page's does). Delete removes the focused row and Alt with an
  arrow moves it. A row that left fades out where it was drawn (150 ms, the exit curve) and the
  rows after it close the gap on the spring, as `lib/reflow.ts` has it.
- Tooltips (`crates/ui/src/tooltip.rs`, `Node::title`). A box with a `title` shows its text 500
  ms after the pointer came to rest on it, 10 pixels right of and 15 below the pointer, for 10
  seconds; moving on the same title does not start the wait again and a showing tooltip stays
  where it came up; another title or none, a press, the wheel, a held button and leaving the
  window take it away. The numbers are from Chromium's `tooltip_controller.cc`,
  `tooltip_state_manager.cc`, `tooltip_aura.cc` and `tooltip_view_aura.cc`, read on 2026-12-17.
  Those files draw the tooltip as a window of Chromium's own (`TooltipAura`); the native Win32
  tooltip the coordinator named (`TooltipWin`) is gone from main. Here it is the same: a popup
  of its own (`crates/ui/src/tipwin.rs`) that is never active (`WS_EX_NOACTIVATE`), not in the
  taskbar (`WS_EX_TOOLWINDOW`) and click-through, kept inside the work area of the display the
  pointer is on, and made and destroyed with the tooltip, so while none shows there is no
  window and no frame of the main window is asked for. Its colours follow the system's apps
  setting (`AppsUseLightTheme`: white and gray 900 at 0xDE alpha, or 0x292A2D and gray 200),
  not the page's `color-scheme`, which Chromium does not use for its own windows; the 2.5.6
  program sets no theme on its WebView2. The popup has not been opened by a session on this
  computer (no window may be), so its look on screen waits for the VM.
- A row with an unanswered change tells a screen reader it is busy (`Node::busy`, AccessKit's
  busy flag), as the page's `aria-busy` does.
  Escape lets go of a carried row (`Carrying::Cancelled`, from the window, for a carry along a
  list) and the queue says "Move cancelled". The queue also speaks to a screen reader as the page
  does: each row's description ("Enter plays the track now..."), the hidden "Added by X", and a
  polite live region that says what the others added, removed and moved and where this side's own
  moves ended up (`pod/news.rs` reads two queues, `apps/native/src/queue_news.rs` keeps what
  carries across them). A row somebody else added or moved is lit for 1.4 seconds (`row--fresh`).
  The accessibility tree takes a description, a live region, toggled, a value in words and
  expanded from any node (`Speech`, `Node::description`, `live`, `toggled`, `value_text`,
  `expanded`); a node with words and no key is a note, told of and not reached (`Tree::notes`).
  Every `title=` of the Svelte sources has its native counterpart, with the page's text and the
  dynamic ones (the people row's hints, the offers, the reasons a button is off, the sign-in
  that is not in the build, the player's state). crates/interface/tests/titles.rs counts the
  sites file by file and says where each is, so a new one fails the test until it is looked at.
  Four are not tooltips that were forgotten but features the native interface does not draw:
  the stage's heart (Like.svelte), and the compact player's asking, offer and end of a Pod.
- Sliders (`Node::slider`, `Event::Slide`). The press, every move while held and the release
  each give the place of the knob as a share of its travel (the knob's middle under the
  pointer, as a range control reads it). The shell does what `Slider.svelte` hands the page
  (`oninput` while held, `onchange` at the release), see the table above.
- Motion (`router.rs`, `scenes.rs`). Screens cross with `Crossing` (in 200 ms after 50 ms, out
  140 ms), the middle softening and the whole fading, the leaving screen built again from the
  state as it is and taking no pointer. The Settings page crosses on a tab change, the intro's
  parts land on the spring while the old page slides back, the player menu and the dialogs
  grow in and out, a panel fades in over the queue and out again. Frames are asked for by the
  tweens and by `WakeAt` while anything moves, and not otherwise; Windows' reduced motion makes
  every change at once.

## How to test it

Never start it on the desktop of the person who works there.

- `env -u CC cargo test -p orca-native`: the rules of `Shell` without a window
  (`shell_tests.rs`), the store, the words, the single-instance hand-over's reader, the tray's
  entries, the marks and the dev switches.
- `env -u CC cargo clippy -p orca-native -p orca-ui -p orca-interface -p orca-app --all-targets -- -D warnings`.
- In the test machine, from the repository:

  ```
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/vm/vm-perf.ps1 `
    -Exe target/debug/orca-native.exe -Out <dir> -Runs 2 -IdleSeconds 5 -Name orca-native.exe `
    -Set 'ORCA_DEV_PLAYER=sim','ORCA_DEV_ACCOUNTS=off','ORCA_DEV_MANY=1'
  ```

  gives times to the window and to its first content, memory and processor time.
  `scripts/vm/vm-shots.ps1` keeps the pictures: `-Steps 'Create a Pod;Invite'` presses controls
  by accessible name and keeps a picture after each (a step `Wheel:-4:0.6,0.6` turns the mouse
  wheel at that place in the window), `-ProfileFile` gives the run a
  `profile.json` (a name and the intro seen), `-SecondStart 'orca://join/K7VX4P'` starts a second
  copy and takes a picture of the first (leave `ORCA_DEV_MANY` out for that), `-Inspect` lists
  what UI Automation sees. The machine is shared: one job at a time.

## Measured

These were measured in the test machine `orca-test` (the laptop's GPU shared to it) with
`scripts/vm/vm-perf.ps1`. The times are on that script's stopwatch from
just before the process is created; the marks are on the program's own, from its first line of
`main`.

`scripts/vm/vm-perf.ps1 -Runs 3 -IdleSeconds 10` (one start first, not counted), three runs of each:

| Build | window on screen | first content | idle private memory | idle working set | idle processor |
| --- | --- | --- | --- | --- | --- |
| debug, with `ORCA_DEV_PLAYER=sim`, `ORCA_DEV_ACCOUNTS=off`, `ORCA_DEV_MANY=1` | 694.5 ms (605.7 to 807.5) | 820.7 ms (744.4 to 893.1) | 130.2 MB (130.0 to 131.5) | 86.8 MB (86.6 to 86.9) | 0.6 percent of one core (0.16 to 0.62) |
| release (the switches are not read) | 655.6 ms (521.8 to 682.8) | 755.7 ms (612.9 to 792.8) | 130.3 MB (129.7 to 131.9) | 82.8 MB (82.4 to 82.9) | 0.3 percent of one core (0 to 0.62) |

Medians, with the lowest and the highest in brackets. The marks the program printed in those runs
(milliseconds since its first line of `main`): debug, `window_created` 357 to 490, `first_frame`
581 to 766; release, `window_created` 317 to 425, `first_frame` 500 to 638. `services_up` was
within one millisecond of `first_frame` in every run, because `start_background_work` only
starts threads. Each run was one process: the program has no helper processes. The idle
processor figure is the process tree's over the ten seconds; the values came in steps of about
0.15 percent. No run of the Tauri program was made, so there is no comparison
here; `scripts/vm/vm-perf.ps1` on `orca.exe` would give one.

What was seen with `scripts/vm/vm-shots.ps1`: the intro on a first start; Home with the player's
menu; Settings, Friends and Join reached by presses; a Pod created with the simulated player
(the engine's own view, drawn by the Rust Pod screen, then the invitation face, then back); a
second start with an `orca:` link handed to the first copy, which showed the Join screen with the
link in the field and contacted nobody (the second copy ended with code 0 after 176 ms);
`ORCA_DEV_LAB="playing&compact=1"` at 360 by 160; and, in a Pod made with the simulated player,
the compact player entered with its button, left with Full window, and End Pod back to Home.
After the settings panes and panels were wired, two more runs of `vm-shots.ps1` (debug build,
`-Steps 'Wait;Settings;Music player;Sky;Friends;Privacy;Updates;Check for updates;Help & about'`
and `'Wait;Create a Pod;...;Pod chat'`): every pane drew and took its press; Music player listed
the five players with their states and Open buttons, and TIDAL's sign-in disabled as "Not in this
build" (the run had `ORCA_DEV_ACCOUNTS=off`); Check for updates ended at "This is the newest
version." (the VM reached the release page); Help and about showed the version, protocol and
license; the chat panel opened beside the stage in a Pod. The first step of such a run must be a
press of nothing (`Wait`): a press right after the window appears is lost. Not looked at: the add
panel (the queue column with its button was not on screen), the sync panel (its strip has no fixed
name to press), a sign-in, an install, the shortcut, Discord, Follow the sun (it would ask
Windows for a location), typing in the code or chat field, and Settings Friends with friends on.
One of nine runs of `vm-shots.ps1` saw no window at all (the program had printed its marks
and the log was normal); two runs of the same command straight after showed it. That was not
explained. What was not seen: the tray icon (the log says
it was made, and nothing more was looked at), a second window in a real Pod with a guest, a
player that really plays, the question dialogs, the crash report, the update arrow, an update
install, IME input, a display of another scale, and the program on a computer with the WebView
program installed next to it.

After scrolling, dragging, moving and the add panel were built, two runs of `vm-shots.ps1` (debug
build, simulated player, 2026-12-16): at 900 by 600 the Help and about pane of Settings was
turned by the mouse wheel (`Wheel:-4`, `Wheel:-8`, then `Wheel:20`), and each picture showed
the pane scrolled to its end with the bar's thumb at the bottom and then back at the top, so the
wheel reaches the pane, the offset is kept between frames and the bar follows; and in a Pod the
add panel opened with its search field and note, and Close brought the queue back. Not seen:
rows of results (the simulated player has no catalog, so no search can be made against it, and
the run cannot type), a slider dragged, the key scrolling, a touchpad, and the screens
crossing (a picture is taken 900 ms after a press, when a crossing is over). The rows were seen
in an off-screen picture of the laboratory state `add-results` only.

## Risks in replacing the Tauri program with this one

1. Two copies at once. The mutex and the message window have names of their own, so a copy of
   each program can run at the same time on one data folder (friends, sign-ins, the Pod's
   cache). The release has one program, but an update from the Tauri program to this one must
   end the old copy first (the update's `--after-update` wait does that) and the installer must
   not leave the old program file next to it.
2. A Pod's panels are partly there: chat, sync and the add panel's search and rows work, and the
   sliders are dragged. Tracks can be added by search or by a pasted link; the library tab, the
   hearts and the marks of who has a track are not built. None of
   the add panel's calls was run against a real catalog: the simulated player has none.
3. What the page kept in localStorage is carried over once, at the first start, by `carry.rs`
   (apps/native): it reads the LevelDB folder `EBWebView\Default\Local Storage\leveldb` under
   the data folder, for the origin `https://tauri.localhost`, with the reader in `leveldb.rs`
   (no dependency), and fills the keys `profile.json` does not have. Its tests run over fixture
   folders made up to the documented file formats (`apps/native/tests/fixtures`), not over files
   a real WebView wrote: the first run on a computer with 2.5.6's data is the test of that.
4. Settings has all seven panes. What is left (see the list above) is the licenses, the logs
   dialog, the policies and the friend settings. A Settings pane taller than the window, and the
   sync panel below its first screen, cannot be scrolled (point 5).
5. Scrolling, slider dragging and the crossing of screens run (see the section on them), seen in
   the test machine for the wheel and the add panel's opening only; dragging a slider and
   typing a search were not run there, because `vm-shots.ps1` presses controls and turns the
   wheel and does not drag or type.
6. Nothing here was run against a real player (Spotify, TIDAL and the rest) or against a second
   computer; the end-to-end scripts (`scripts/e2e`) drive the WebView's debugging port and do
   not work against this program. They need a counterpart that presses by accessible name.
7. Accessibility is what AccessKit gives the controls that have a name; text in a field and the
   Pod's lists are not exposed beyond that. Nothing was run against a screen reader.
8. The icon in the taskbar and the tray is drawn at start from the mark; the installer's icon
   file is still the Tauri program's.
9. The window of the Tauri program never showed anything before the page loaded; this one shows
   its first frame when it is drawn, on the card's own time. A machine with no Direct3D 12 card
   makes the program end with a message on standard error and exit code 1; the Tauri program
   would have run on WebView2's software path.
10. The first content takes about three quarters of a second in the test machine for debug and
    release alike, and the time before the window exists (`window_created`) is about half of it.
    Where that goes was not looked into.
