<!-- <wtl> project: orca | file: docs/plans/native-shell-2.6.md | author: watchthelight </wtl> -->
# The native shell for 2.6.0: step one, the shell without a window

This is step three of docs/plans/native-interface-2.6.md ("The shell. Today's 79 commands
become plain calls"), first half. What is done is written here as done. What is not done is
written as not done.

## What step one did

The logic that sat between the page and the engine crates (about 8,500 lines in
`apps/desktop/src-tauri/src`) moved into a library crate that does not depend on Tauri:
`crates/app`, package `orca-app`. The Tauri shell stays and keeps building on top of it. Each
`#[tauri::command]` in `apps/desktop/src-tauri/src/lib.rs` is now a wrapper of one line or a few
over the method of `orca_app::App` that has its name.

Moved into `orca-app` unchanged in behavior: pod, friends, accounts, library, discord, avatar,
cover, players, update, startup (the tracker), diag (logs, crash notes, usage), skymap, short
links, Web Control (server, relay client and the phone's page `webcontrol.html`), the `orca:`
scheme registration, and the decisions that used to sit in `lib.rs` and `tray.rs`: which
arguments count as an invitation link, what a second start does, what closing the window does
in a Pod, what Quit does, what the tray menu says and what a chosen entry means, how startup
is supervised.

Stayed in `apps/desktop/src-tauri`: the two windows and their hooks, the WebView's arguments
and navigation guard, the tray icon and its menu objects, the compact player's window
placement (`compact.rs`), the single-instance plugin, the page-visibility tell (`Seen`), and
the wrappers.

What was measured: `env -u CC cargo build -p orca-desktop`, `cargo test --workspace
--all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo deny check`,
`pnpm -C apps/desktop check` and `pnpm -C apps/desktop test` all pass on the branch (the
pre-commit gate runs the same). What was not done: no window was opened and no program was
started, so the wrappers are checked by the compiler and by the existing configuration test
(`apps/desktop/src-tauri/tests/shell_config.rs`, which pins the command list in `lib.rs`,
`build.rs` and the capability files), not by a running page.

## The API

```rust
let app = orca_app::App::new(host, runtime_handle, Config::from_env(launched));
```

- `Host` (a trait): what only a window system has. `data_dir()` (Tauri's `app_local_data_dir`),
  `resource_dir()`, `webview_version()` (default none), `exit(code)`, `before_exit()` (default
  nothing; the update restart calls it just before the process ends).
- `Config { launched, quiet_accounts }`. `Config::from_env` reads the one switch taken once
  (`ORCA_DEV_PLAYER=sim` or `ORCA_DEV_ACCOUNTS=off`, debug builds). The other development
  switches (`ORCA_DEV_PLAYER`, `ORCA_DEV_DATA_DIR`, `ORCA_DEV_SKY_DIR`, `ORCA_DEV_MANY`,
  `ORCA_DEV_HOLD_INTERFACE`, `ORCA_DEV_FAIL_MAIN`, `ORCA_DEV_CRASH`) are read where they were
  read before, inside the moved code. `dev_fault` and `dev_many` are public for a front end.
- The runtime: `App` runs its tasks on the tokio handle it is given. A native front end that
  has no tokio runtime of its own builds one and passes its handle. `App::spawn` and
  `App::runtime` give the same handle back.
- Methods have the names of the commands, the argument types of the commands and the result
  types of the commands, with three kinds of change that leave the JSON as it was:
  1. A command that could not fail but returned `Result<T, ()>` for Tauri's sake returns `T`
     (`pod_view`, `pod_telemetry`, `pod_reach`, `library_state`, `accounts`, `pod_close`,
     `webcontrol_stop`, `webcontrol_opened`, `quit_orca`). The wrapper puts the `Ok` back.
  2. A command that returned a Tauri `Response` of bytes returns `Vec<u8>`.
  3. The two picture commands map `PictureError` to the same strings inside `orca-app`.
- Startup: `start_services()` (friends and the Discord status), `supervise(&dyn StartupDriver)`
  (the loop that opens the main window, reveals it and quits), `start_background_work(monitors)`
  (leftover mute, night sky maps, usage report, the shell stage), `advance`, `fail`,
  `splash_closed`, `is_revealed`, `has_failed`.
- Decisions the window only carries out: `second_start(arguments)`, `keep_opened_link`,
  `close_requested() -> CloseAction`, `quit_from_tray()`, `tray_toggle()`, `tray_resync()`,
  `tray_leave()`, `tray_lines()`.

### Events and how a native front end receives them

The `.emit` calls became the enum `orca_app::Event`. `Event::name()` is the name the page
listens for, `Event::json()` is the payload as the page reads it. A front end takes them one
of two ways:

- `App::on_event(callback)`: runs in place, on the thread that raised the event, in order,
  and misses none. Keep it short: post to the window's thread and return. The WebView shell
  forwards each event to its page this way (`forward` in `lib.rs`), and a native front end
  turns the callback into a window wake (a winit `EventLoopProxy` user event, then drain
  state on the next frame). The callback must not call `App::tray_lines`: the tray event is
  raised under the lock that call takes.
- `App::subscribe()`: a `tokio::sync::broadcast` receiver, for a front end that polls or
  awaits. It holds 512 events, and a reader that falls behind gets `Lagged` and loses the
  oldest. The Pod view and the telemetry are whole states, so the next one makes a lost one
  good, and `pod_view()` reads the current one.

| Event | Name on the page | Payload | Raised by |
| --- | --- | --- | --- |
| `PodView` | `pod-view` | `PodView` | the Pod's view pump, on every change and once more when the engine ends |
| `PodTelemetry` | `pod-telemetry` | `Telemetry` | the telemetry pump, about once a second |
| `PodRefused` | `pod-refused` | `Refusal` | a play, pause or resync from the tray that the Pod refused |
| `LeaveAsked` | `leave-asked` | `null` | the tray's Leave or End Pod entry |
| `QuitAsked` | `quit-asked` | `null` | Quit on the tray while in a Pod |
| `CloseAsked` | `close-asked` | `null` | the first close of the window in a Pod in a run |
| `InvitationOpened` | `invitation-opened` | `null` | a second start that carried an `orca:` link |
| `UpdateProgress` | `update-progress` | `{step, received, total}` | `update_install` |
| `StartupProgress` | `startup-progress` | `Snapshot` | any startup change |
| `Tray` | none (not a page event) | `Option<Lines>` | the tray lines of the Pod that counts changed, or ended |

For `PodRefused`, `LeaveAsked` and `QuitAsked` the WebView shell brings its window forward
before it tells the page, because a menu that has closed cannot say why. A native front end
does the same.

## The 81 commands

Sync means the method is a plain `fn`; async means `async fn` (the native front end awaits it on
the runtime it gave `App`, never on its draw thread). "Shell" in the method column means the
command has a window part that stays in the Tauri crate; the part that is not a window's is
named.

| Command | What it does | orca-app method | Sync | Events |
| --- | --- | --- | --- | --- |
| `startup_state` | Where startup stands, read once by the loading window | `startup_state` | sync | `startup-progress` after |
| `splash_ready` | Shows the loading window once its page laid out | shell, with `is_revealed` | sync | none |
| `splash_painted` | The loading window drew a frame; the main window may be made | `splash_painted` | sync | `startup-progress` |
| `interface_ready` | The interface built its screen; last startup stage | `interface_ready` | sync | `startup-progress` |
| `quit_app` | The loading window's close button | `quit_app` | sync | none |
| `app_info` | Name, version, protocol, WebView version, startup snapshot | `app_info` | sync | none |
| `player_status` | Which players are open | `player_status` | async | none |
| `open_player` | Opens a player | `open_player` | async | none |
| `restart_player` | Restarts a player with its debugging port | `restart_player` | async | none |
| `desktop_shortcut` | Reads or sets the installed copy's desktop shortcut | `desktop_shortcut` | sync | none |
| `update_check` | Asks the release page for a newer version | `update_check` | async | none |
| `update_install` | Downloads, verifies, places, restarts; `in_pod` unless `end_pod` | `update_install` | async | `update-progress`, `pod-view` (if it ends the Pod) |
| `pod_create` | Starts a Pod as host | `pod_create` | async | `pod-view`, `pod-telemetry`, tray lines |
| `pod_join` | Joins a Pod by invitation (opens a short link first) | `pod_join` | async | `pod-view`, `pod-telemetry`, tray lines |
| `pod_command` | Any request of the page to its Pod | `pod_command` | async | `pod-view` follows |
| `pod_view` | The Pod as it stands | `pod_view` | async | none |
| `pod_telemetry` | The inspector's numbers as last read | `pod_telemetry` | async | none |
| `pod_reach` | What this side can look things up in | `pod_reach` | async | none |
| `pod_close` | Leaves or ends the Pod; stops Web Control; tells the friends service | `pod_close` | async | `pod-view` (last), tray lines end |
| `webcontrol_start` | Starts the phone server (home network or relay) | `webcontrol_start` | async | none |
| `webcontrol_stop` | Stops it | `webcontrol_stop` | async | none |
| `webcontrol_opened` | What it serves now | `webcontrol_opened` | async | none |
| `sky_locate` | Latitude and longitude from the Windows location service | `sky_locate` | async | none |
| `track_search` | Search in the Pod's catalog | `track_search` | async | none |
| `track_link` | Resolves a pasted track link | `track_link` | async | none |
| `cover` | Bytes of a cover from a service's image host | `cover` | async | none |
| `player_cover` | Bytes of the cover the player shows now | `player_cover` | sync, blocks briefly | none |
| `sky_map` | Bytes of the night sky's finer map for a level | `sky_map` | async | none |
| `quit_orca` | The page's answer to `quit-asked`: close the Pod, then exit | `quit_orca` | async | `pod-view` (last) |
| `sync_presets` | The named sync value sets and their ranges | `sync_presets` | sync | none |
| `take_invitation` | The link opened outside Orca, handed out once | `take_invitation` | sync | `invitation-opened` tells when to ask |
| `compact_player` | Main window as compact player and back | shell (`compact.rs`); `compact_player_used` counts it | async | none |
| `clear_matches` | Removes the kept track matches; `in_pod` during a Pod | `clear_matches` | sync | none |
| `license_notices` | The license texts | `license_notices` | sync | none |
| `accounts` | How each service's sign-in stands | `accounts` | async | none |
| `account_sign_in` | Opens the sign-in page and waits up to three minutes | `account_sign_in` | async | none |
| `account_cancel` | Ends that wait | `account_cancel` | sync | none |
| `account_sign_out` | Forgets the listener at a service | `account_sign_out` | async | none |
| `library_state` | Whether a library can be shown | `library_state` | async | none |
| `library_playlists` | Playlists, a page at a time | `library_playlists` | async | none |
| `library_albums` | Saved albums, a page at a time | `library_albums` | async | none |
| `library_tracks` | Tracks of a playlist, album or liked songs | `library_tracks` | async | none |
| `library_find` | Search on the listener's own sign-in | `library_find` | async | none |
| `library_artist` | An artist's page | `library_artist` | async | none |
| `library_liked` | Which tracks the listener liked | `library_liked` | async | none |
| `library_like` | Likes or unlikes a track | `library_like` | async | none |
| `library_add` | Adds tracks to a playlist | `library_add` | async | none |
| `friends_state` | Whether friends are on, what is shown, the Orca id | `friends_state` | sync | none |
| `friends_set` | Turns friends, online status and listing on or off | `friends_set` | async | none |
| `friends_forget` | Deletes the Orca id and what is kept | `friends_forget` | async | none |
| `friends_stats` | One friend's time together | `friends_stats` | async | none |
| `friends_summary` | This month's Pod time and friend of the month | `friends_summary` | async | none |
| `friends_list` | Friends and requests | `friends_list` | async | none |
| `friends_code` | A new friend code | `friends_code` | async | none |
| `friends_ask` | Asks to be friends | `friends_ask` | async | none |
| `friends_answer` | Accepts or declines | `friends_answer` | async | none |
| `friends_remove` | Ends a friendship or takes a request back | `friends_remove` | async | none |
| `friends_picture` | A friend's or listed host's picture | `friends_picture` | async | none |
| `listed_pods` | Pods their hosts listed | `listed_pods` | async | none |
| `listed_ask` | The invitation of a listed Pod | `listed_ask` | async | none |
| `log_page` | A line from the page for the log | `log_page` | sync | none |
| `logs_preview` | What "Send logs" would send | `logs_preview` | sync | none |
| `logs_send` | Sends the log | `logs_send` | async | none |
| `crash_pending` | The oldest unsent crash note | `crash_pending` | sync | none |
| `crash_send` | Sends a crash note | `crash_send` | async | none |
| `crash_forget` | Throws a crash note away | `crash_forget` | sync | none |
| `usage_state` | Usage counts on or off, and the next report | `usage_state` | sync | none |
| `usage_set` | Switches them | `usage_set` | sync | none |
| `web_control_theme` | The app's look for the phone page | `web_control_theme` | sync | none |
| `discord_set` | What the page wants shown in Discord | `discord_set` | sync | none |
| `discord_state` | Whether Discord has the status | `discord_state` | sync | none |
| `discord_account` | How the Discord sign-in stands | `discord_account` | sync | none |
| `discord_sign_in` | Discord sign-in in the browser | `discord_sign_in` | async | none |
| `discord_sign_out` | Forgets it | `discord_sign_out` | async | none |
| `discord_picture` | The Discord picture as the original file | `discord_picture` | async | none |
| `open_page` | Opens one of two named addresses | `open_page` | sync (blocks on the launcher) | none |
| `link_shorten` | Short form of the invitation link | `link_shorten` | async | none |
| `account_picture` | The account picture at a service | `account_picture` | async | none |
| `avatar_save` | Keeps the chosen picture; `source` is `spotify`, `tidal` or `discord` | `avatar_save(source, bytes)` | sync | none |
| `avatar_get` | The kept picture and its source | `avatar_get` | sync | none |
| `avatar_clear` | Removes it | `avatar_clear` | sync | none |

Counted from `build.rs` `COMMANDS`: 81 (the plan and the task brief say 79; the list has 81, and the table above has one row for each). `splash_ready` and `compact_player` are the only two
whose body is a window's; the rest is plain Rust.

## What stays Tauri-specific, and what the native shell provides instead

| Thing | In the Tauri shell | What the native shell must provide |
| --- | --- | --- |
| The windows | `splash` and `main` from `tauri.conf.json`, hidden at first; hooks for page load, close, resize, destroy | A winit window for the loading screen and one for the main screen. Implement `StartupDriver` (`open_main`, `show_main`, `close_splash`) and call `App::supervise` on its own thread. Page-load stages (`Request`, `Page`) become the native interface's own: call `App::advance`. |
| Close in a Pod | `CloseRequested` calls `close_requested()`; `Ask` keeps the window, `Hide` hides it | The same call from the window's close event. On `Ask` the interface shows its one-time notice on `CloseAsked`. |
| Page visibility (`Seen`) | Tells the WebView it is hidden or shown | Nothing: there is no page. The native interface stops drawing while the window is hidden or minimized. |
| Tray icon and menu | `tray.rs` draws two menus and sets text from `Event::Tray(Lines)`; entries call `quit_from_tray`, `tray_toggle`, `tray_resync`, `tray_leave` | A tray icon (for example the `tray-icon` crate) that draws `Lines` and calls the same four methods, with the words from `orca_app::tray::words`. All text and every decision is already in `orca-app`. |
| Single instance | `tauri-plugin-single-instance` hands a second start's arguments to `second_start` | A named mutex plus a message to the running copy (or a local pipe), then `second_start(arguments)` and bring the window forward. |
| Deep link `orca://` | The scheme is registered by `orca_app::scheme::register()` (a first start only); links arrive as arguments | Nothing new: call `scheme::register()` and `keep_opened_link` on a first start. The interface asks `take_invitation` at start and on `InvitationOpened`. |
| Updater install and restart | `update_install` does everything; the restart spawns the new copy with `--after-update=<pid>` and calls `Host::before_exit` | A `Host` whose `exit` and `before_exit` close the native windows. At start call `wait_for_replaced_copy()` and `update::clear_leftover()`. The interface draws `UpdateProgress` and handles the process ending. |
| Loading (splash) window | `splash.html`, painted report through `splash_painted`, `splash_ready` shows it | A native loading screen that draws `Snapshot` from `StartupProgress`, reports its first frame with `splash_painted`, and offers `quit_app` when startup stalls or fails. |
| Notifications | None exist today | None needed. |
| Compact player | `compact.rs` sizes, places and layers the main window; `compact_player` wrapper | The same placement logic against winit windows (the glide and the saved place), and `compact_player_used()` for the usage count. Not moved: it is a window's logic. |
| WebView-only | `web_control_theme` (the page tells the phone's look), `log_page` (page errors), `BROWSER_ARGUMENTS`, the navigation guard, `NO_PEER_CONNECTIONS`, `ORCA_DEV_LAB`, `ORCA_DEV_SIZE`, `ORCA_DEV_AT`, `ORCA_DEV_DEBUG_PORT`, `ORCA_DEV_NET_LOG` | `web_control_theme` stays callable: the native interface passes its own theme object so the phone page keeps matching. `log_page` stays callable for errors the interface catches. The rest have no meaning without a WebView. The network records in docs/evidence/network must be taken again for the native program. |
| Location | `sky_locate` in `orca-app` (Windows Runtime) | Nothing; call the method. |
| Monitors | `available_monitors` in setup | Pass the displays' pixel sizes to `start_background_work` so the right finer sky map is fetched. |

## Risks

- The wrappers are not run. The compiler and `shell_config.rs` check names, types and the
  capability grants, and the JSON is the same types serialized by the same code, but no page
  has called a command through this build. A pass with a real window on a machine where the
  owner is not working is the first thing to do before 2.6.0 depends on it.
- Event delivery changed shape. The Tauri `emit` calls ran inline on the thread that raised
  them. `on_event` keeps that, and the WebView shell uses it. The `subscribe` channel can lose
  events to a slow reader (see above), so a front end that must not miss `QuitAsked`,
  `LeaveAsked` or `InvitationOpened` uses `on_event`.
- Event JSON is produced by `Event::json()` and sent with `emit_str`. It is the same
  serialization `emit` made; key order inside an object is the serde derive order in both.
- `App` is built before the Tauri app exists, so `Host::data_dir` answers `None` until setup
  sets the handle. Nothing reads it earlier: friends, the sky maps and the Pod start after
  setup. A front end whose folders are known at once has no such gap.
- The tray state moved from the main thread to the bus. Two reports about one Pod now reach
  the tray in the order they were made, and a report about an earlier Pod is still dropped. The
  menu is still changed on the main thread.
- If the page cannot be told `close-asked`, the shell hides the window as before, but the
  decision to ask is taken (and remembered) in `close_requested` first.
- `startup_state` and `app_info` read the tracker under its lock. `supervise` holds that lock
  into its wait and gives it up before touching a window, as before. A front end must not call
  `advance` or `fail` from inside a `StartupDriver` method that the supervisor is waiting on
  with the lock held; the driver methods run without it.
- `orca-app` keeps `windows`, `windows-registry` and `reqwest` in its tree: it is not
  portable, and it is not meant to be. It does not depend on Tauri, WebView2, winit or Skia.
- The 81 commands are a contract with `apps/desktop/src/lib/shell.ts` until the WebView
  interface is retired. Do not rename a method or change a type that serializes without
  changing the page.
- The pre-commit gate needs `pnpm install` in a new worktree (it runs the page's check and
  tests), which is why a branch's first commit can fail on a missing `node_modules`.
