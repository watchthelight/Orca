<!-- <wtl> project: orca | file: docs/evidence/network/README.md | author: watchthelight </wtl> -->
# Network evidence

What Orca and the WebView2 runtime under it connect to, measured on the development machine on
2026-12-12: Windows 11, WebView2 runtime 159.0.4402.55, one home network without an IPv6 route. The
[threat model](../../architecture/threat-model.md) takes its measured claims from here.

One machine, one network, one runtime version, and mostly one run per state. Nothing here was
watched from a second machine.

Five of the records were taken a second time later the same day, after the work on invitation
links and on the page of a hidden window, at the source of commit `4ae3ef8`. "Taken again", near
the end, lists them. Some were taken once more on 2026-12-14, after the shell got a fifth
browser argument: "Taken with the fifth argument" has those.

## The probes

All are in `scripts/probes`.

`net-surface.ps1` reads Windows' own socket tables for `orca.exe` and every process it started,
about every 30 ms. It sees the TCP ports they listen on, the UDP ports they have bound and the far
ends of their TCP connections. It cannot see where a UDP socket sends, and it can miss a TCP
connection that opens and closes between two readings. It needs no administrator rights, captures
no traffic and works on a release build. It writes no address: a far end gets the name that was
asked for, or a class (loopback, private, "other" with a number). Its records are the `.json`
files.

`net-log-read.py` reads the browser's own net log, which a debug build writes when it is started
with `ORCA_DEV_NET_LOG=<file>`. The log lists every request the browser's network stack began,
every name it resolved and every socket it opened, with byte counts. It covers that stack and
nothing else, and a release build cannot write one. The readings are the `.txt` files.

The reader was wrong twice before it was right. Its first version listed TCP sockets only and so
missed a request that left over QUIC. Its second could not tell a request that was sent from one
that the browser answered from its cache, so it now says for every request how many of its
instances were written to a connection ("sent 1"). Every text here holds the reading of the
reader as it is committed, made from the log of that run.

`ipc-at-close.mjs` and `leave-page.mjs` work inside Orca's own main window, through the debugging
port a debug build opens when it is started with `ORCA_DEV_DEBUG_PORT=<port>`. The first keeps the
page asking the shell while the window closes. The second has the page try to leave for another
address, and with `--profile <empty folder>` it gives the browser a profile of its own for the
run, so that nothing an earlier run cached answers the request. Both end with the reader's
account of the net log.

`firewall-rules.ps1` counts the Windows Firewall rules in force that name a program, by its path
or by the rule's display name, and prints the state of the three profiles. It prints nothing
about any other rule. Its record is `firewall.txt`.

The net logs themselves, and the files that say which address is behind "other 1", stay out of
the repository. A net log names every address that browser profile asked for.

Two builds were watched. A release build has its pages inside and loads them from
`https://tauri.localhost`. A debug build either has them inside too ("embedded") or loads them
from the page server on port 1420 of this computer ("dev"). Connections to loopback port 1420 and
the listening ports 9341 and 9342 in the records belong to the test setup.

## What the runtime does by itself

Orca's pages load nothing from the network. The browser under them made requests of its own.
Each row is one start of the dev build at the home screen. "Fresh" is a profile folder that did
not exist before the start. The arguments under test went in through a switch that existed only
for these runs.

| Record | Profile | Arguments added | Seconds | What the browser did |
| --- | --- | --- | --- | --- |
| `home-dev-fresh-before` | fresh | none | 80 | Fetched `config.edge.skype.com/config/v1/Edge/159.0.4402.55` at the start. Asked `edge.microsoft.com/componentupdater/api/v1/update` at 60 s and downloaded one file over plain http. |
| `home-dev-used-before` | used | none | 80 | The update question at 60 s, then 8 downloads over plain http from `msedge.b.tlu.dl.delivery.mp.microsoft.com`, 5,150,783 bytes. A connection on port 443 from 7.3 s that is not in the net log. |
| `switch-e0` | fresh | none | 36 | The configuration fetch |
| `switch-e3` | fresh | `--disable-component-update` | 36 | The configuration fetch, still |
| `switch-e4` | fresh | `--disable-background-networking` | 36 | No request |
| `switch-e8` | used | `--disable-background-networking` | 92 | The update question at 60 s, still. `substrate.office.com` |
| `switch-e2` | used | `--disable-component-update` | 92 | No request in the net log. `substrate.office.com` |
| `switch-e1` | used | both | 90 | No request in the net log. `substrate.office.com` |
| `switch-e5` | used | both, `--disable-sync`, feature `msImplicitSignin` off | 36 | `substrate.office.com`, still |
| `switch-e6` | used | feature `msImplicitSignin` off | 36 | `substrate.office.com`, still |
| `switch-e7` | used | `--disable-sync` | 36 | One connection on port 443 from 6.3 s, not named in that record |
| `home-dev-fresh` | fresh | both | 92 | Nothing but the page server |
| `home-dev-used` | used | both | 92 | The page server and `substrate.office.com` |
| `home-dev-noproxy` | used | both and `--no-proxy-server` | 40 | The same, and no lookup of the name `wpad` |

The two "before" records are in the probe's first format, with one `connections` list where the
later ones have `made` and `accepted`. The switch runs e5, e6 and e7 kept no net log.

So `--disable-background-networking` stops the configuration fetch, `--disable-component-update`
stops the update question and its downloads, and `--no-proxy-server` stops the `wpad` lookup that
every earlier run shows at its start. All three are in `BROWSER_ARGUMENTS` in
`apps/desktop/src-tauri/src/lib.rs`.

Nothing that was tried stops the connection to `substrate.office.com` on port 443. It comes up
about 6 s into the watch, which is a few seconds after the window, on every start with a profile
that has been used before, and it is absent on a first start with a fresh profile. It is not in
the browser's net log, so a browser process makes it without the browser's network stack, and
none of Orca's arguments for that stack reach it. What it carries is not known. The socket probe
has the name from the system's name cache.

A reading of Windows' own log of its Microsoft account service
(`Microsoft-Windows-LiveId/Operational`), made later the same day, has that service asking
Microsoft's account server for a token about 3 s after a start, with the answer within a second.
Times are UTC:

| Start with a used profile | Request in the service's log | The connection in the socket record |
| --- | --- | --- |
| two debug copies at 18:02:42 (the run that stalled, see `../e2e/README.md`) | 18:02:45 | not watched to its end |
| the release program at 18:37:56 | 18:37:59 | first seen 7649 ms into a watch that began at 18:37:52 (`home-release.json`) |
| the embedded debug build at 18:44:08 (`ipc-at-close.txt`) | 18:44:11 | not watched |

Starts that came within about five minutes of such a request have no entry of their own, the
Pod of `pod-sim.json` among them. The log does not say which program asked, and it has entries
that fit no start of Orca: something starts the service about every half hour, and requests
stand at 18:14:33 and at 18:19:40 with no start near them. The times are what ties the requests
in the table to the runtime, and in the run that stalled the browser process started threads in
`oneauth.dll`, a library of the runtime, in the second of the next request. The entries were
read for their times and kinds only.

So the runtime seems to ask Windows for a token of a Microsoft account at its start, and the
connection follows. Microsoft's reference for
[the environment options](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2environmentoptions)
gives `AllowSingleSignOnUsingOSPrimaryAccount`, which lets pages sign in with the Windows
account, as off by default, and the library that makes Orca's window creates its options with
the defaults (`wry` 0.58.2, `src/webview2/mod.rs`). The request is made all the same.

Microsoft's page on [WebView2 browser flags](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags)
lists `no-proxy-server` and not the other three arguments Orca adds
(`disable-background-networking`, `disable-component-update`, `host-resolver-rules`), and says of
flags in general that they "might be removed or altered at any time". Its page on
[Edge endpoints](https://learn.microsoft.com/en-us/deployedge/microsoft-edge-security-endpoints)
lists `substrate.office.com` under sign-in.

## Zero-byte UDP sockets

Every net log shows one to seven UDP sockets "connected" to one fixed public IPv6 address on port
443, each failing at once with `ERR_ADDRESS_UNREACHABLE`: 76 such sockets in the 30 logs that
were kept, and 0 bytes on every one. The log's next event names them: the browser's check for an
IPv6 route, made before a name lookup. Connecting a UDP socket sends no packet, with or without a
route. They appear in the readings as "other port 443 over UDP: 0 sent".

## The pages' questions to the shell, at close

A page asks the shell by a request to the host `ipc.localhost`, which the WebView hands to the
program. While the main window closes it does not, and a request that is under way goes to the
browser's network stack instead.

| Record | Build | What happened to the requests that fell through |
| --- | --- | --- |
| `ipc-at-close-http.txt` | Page address `http://tauri.localhost`, Tauri's default on Windows | 4 requests went in clear text to port 80 of this computer, 3,027 bytes, the close command among them. Windows' own http service holds that port on this machine. |
| `home-embedded-http.json`, `home-release-http.json`, `home-release-before.json` | The same | A connection to loopback port 80 at every start. In the first, a poll of the player's state left the same way at the close. |
| `ipc-at-close-https.txt` | `useHttpsScheme` on | 20 connection attempts to port 443 of this computer, all refused, 0 bytes sent |
| `ipc-at-close-https-listener.txt` | The same, with a TLS server of the probe on that port whose certificate nothing trusts | 9 connections, the browser refused the certificate each time, 0 bytes of any request arrived |
| `home-embedded-before-name-rule.json` and its part of `net-logs.txt` | The same | 10 refused attempts at port 443 of this computer at the start as well |
| `ipc-at-close.txt` | The same and `--host-resolver-rules="MAP * ~NOTFOUND"` | The requests end with `ERR_NAME_NOT_RESOLVED`. No socket is opened. |
| `ipc-at-close-listener.txt` | The same, with the probe's TLS server | The server saw 0 connections |
| `home-embedded.json` and its part of `net-logs.txt` | The same | No attempt at the start either |

## A page asked to send through WebRTC

`webrtc-leave.mjs` listens on four ports of the loopback address and has the main window's page
try to reach them through a peer connection: a STUN question over UDP, a check of a path to a
peer it was told of, a TURN server over TCP, and the STUN question again with a peer connection
taken out of a frame the script made. Both runs: development build, the pages served by
`scripts/e2e/serve-bundle.mjs` under the release policy, a new browser profile, WebView2 159.

| Record | Build | What arrived |
| --- | --- | --- |
| `webrtc-before.txt` | before any change | 5 packets at the STUN port, 62 at the peer's port, 10 at the frames' port, no TCP connection |
| `webrtc.txt` | the shell takes `RTCPeerConnection` away in every frame | nothing at any port. The page and both frames read the name as undefined. |

Three other ways were tried before that one, each with the same probe, and each left the
packets as they were: `webrtc 'block'` in the pages' policy (the page server sent it, checked
with `curl -I`), and the browser arguments
`--force-webrtc-ip-handling-policy=disable_non_proxied_udp` (it was on the browser process's
command line, read with `Get-CimInstance Win32_Process`) and
`--disable-blink-features=PeerConnection`. Those three runs were not kept as records.

Not shown: the TURN way never connected, before or after, so the probe says nothing about TCP.
The far ends stood on this computer. No run used the embedded or the release build, whose
pages have another address.

## A window asked to leave its page

`leave-page.mjs` has the main window's page try four ways: set its own address, open a new
window, follow a link, and follow a link that asks for a new window. Each of the four runs
started with a browser profile of its own. A first round used Orca's own profile, and there the
browser answered the request for the other site from its cache, so the readings showed a request
and no bytes for it.

| Record | Build | Where the window ended up | Sent beyond this computer |
| --- | --- | --- | --- |
| `leave-page-no-guard.txt` | dev, without the shell's guard and without the name rule | At `https://example.org`. The shell refused that page's question. | 10,589 bytes |
| `leave-page-guard-only.txt` | dev, with the guard only | On its own page, all four times | 8,555 bytes. Of the two requests for the other address, one was written to a connection before the guard's refusal took effect. |
| `leave-page.txt` | embedded, guard and name rule | On its own page | 0 bytes. Both requests are begun and end with `ERR_NAME_NOT_RESOLVED`. |
| `leave-page-address.txt` | the same, asked to go to a bare address | On its own page | 0 bytes, with the same error |

Two requests for the other address were begun in every run, which fits the two ways that stay in
the same window. A request for a new window gave nothing in every run. The byte counts take in
everything the browser sent to the other site, the handshakes of its TCP and QUIC connections
included.

## Orca's own process

| Record | State | What `orca.exe` held |
| --- | --- | --- |
| `home-release.json` | The release program at the home screen, started 4 s into a watch of 92 s. It is the portable file that GitHub's machines built from `4ae3ef8` in release trial 49007316810, SHA-256 `5eca6d0767f74e90c031346faa6dca00b5b5326077b28148cbb45b82129790d5`. | No socket of any kind. The WebView2 processes: no listening port, and the one connection to `substrate.office.com`. |
| `home-embedded.json` | Embedded debug build at the home screen, 50 s, before the link work | The same |
| `pod-sim-portal-check.json` | A whole Pod, before the change to `crates/transport/src/net.rs` | As below, and attempts at port 80 of three relays, from both copies, none of which the probe saw connected: the transport library's check for a login page in the way, over plain http |
| `pod-sim.json` | A whole Pod between two copies of the dev build with simulated players, on the built pages, driven by `scripts/e2e/two-instances.mjs --linger 20`, 100 s | See below |

In `pod-sim.json`, with times in milliseconds from the start of the watch:

- Neither copy of `orca.exe` listened on a TCP port or accepted a connection.
- TCP out, port 443 only, to `dns.iroh.link` and to `use1-1`, `usw1-1`, `euc1-1` and `aps1-1`
  under `relay.n0.iroh.link`: the host's from 8132 to 56228, the guest's from 14979 to 54694.
  Nothing on port 80 and nothing to any other host.
- The host's Pod endpoint, one UDP socket for IPv4 and one for IPv6 on ports the system picked,
  from 7992 to 56195.
- The host's doorbell for the first code, the same kind of pair, from 11221 to 15837, which is
  4.6 s. The run's own log has the host letting the guest in at about the time it closed. The two
  clocks can be matched to the second only.
- The guest's endpoint from 14839 to 52157, when the guest left.
- A new doorbell on the host from 52218, drawn when the guest left, until 56195.
- The guest's second endpoint, for coming back with the link, from 52500 to 54662.
- Short UDP sockets, each gone within a quarter of a second: 31 on the host (longest 47 ms), 54
  on the guest (longest 217 ms). The probe cannot see where they sent. The pattern fits the
  transport library's name lookups, one socket per question.
- After 56228 neither copy held any socket, and both stayed open until 74762.
- The WebViews held the connection to `substrate.office.com` from 9424 and from 9457 until they
  closed.

All 21 steps of that run passed, the last being that the pages' policy blocked nothing
(`../e2e/bundle-sim-4ae3ef8.json`).

## The firewall

This is the reading of 2026-12-12. The one of 2026-12-14 counts two rules: see "Taken with the
fifth argument".

`firewall.txt`, taken after all the runs above and after the second round: no rule in force
names Orca, by program path or
by display name, and the Domain, Private and Public profiles are all on, with inbound traffic
blocked and outbound traffic allowed where no rule says otherwise. Orca's code adds no rule.

Microsoft's page on
[firewall rules](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules)
says that for a program without an allow rule "a dialog box prompts the user to either allow or
block an application's packets the first time the app is launched or tries to communicate in the
network", and that block rules are created when the answer is no or the dialog is closed. No
rule of either kind exists for Orca, so it seems that dialog never came up for it on this
machine. The probe cannot tell whether one was shown.

## Taking them again

A runtime update can change any of this, so the records want retaking before a release.

```
# sockets of a release build at the home screen; start target/release/orca.exe during the watch
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/net-surface.ps1 `
    -Root orca -Seconds 92 -Names edge.microsoft.com,config.edge.skype.com -Out target/net/home.json

# the embedded debug build, for the two page probes
pnpm -C apps/desktop tauri build --debug --no-bundle
node scripts/probes/ipc-at-close.mjs --net-log <file outside the repository>
node scripts/probes/leave-page.mjs --net-log <file outside the repository> `
    --profile <empty folder outside the repository>

# the firewall rules that name Orca
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/firewall-rules.ps1 `
    -Name orca -Out docs/evidence/network/firewall.txt

# a Pod: the dev build, the built pages served on port 1420, and the socket probe around it
cargo build -p orca-desktop
node scripts/e2e/serve-bundle.mjs
node scripts/e2e/two-instances.mjs --linger 20
```

For the Pod record the socket probe needs the names of the five iroh hosts in `-Names`, because
Orca's own networking resolves names itself and leaves nothing in the system's name cache.

### Taken again

On 2026-12-12, on runtime 159.0.4402.55 still, with every program at the source of commit
`4ae3ef8`. Times are UTC.

| Record | Taken | Program |
| --- | --- | --- |
| `pod-sim.json` | 18:34:24 | the dev build, with the pages built from the same source |
| `home-release.json` | 18:37:52 | the portable program of release trial 49007316810 |
| `ipc-at-close.txt` | 18:44:08 | the embedded debug build |
| `leave-page.txt` | 18:44:14 | the same, with a browser profile of its own |
| `firewall.txt` | 18:44:32 | |

Each says what the record before it said, with other times and port numbers. The earlier five
are in this repository's history at commit `f6e48fc`. The home record was started by hand
before, from a program built on the development machine. This time the program came from
GitHub's machines and was started 4 s into the watch, without being installed.

Not taken again: the rows under "What the runtime does by itself", `home-embedded.json`,
`leave-page-address.txt`, `net-logs.txt`, and the records that measure a build without one of
the changes ("before", "http", "https", "listener", "no-guard", "guard-only", "portal-check").

A first try at the Pod record, at 18:02 UTC, ended in a run that stalled: the browser under one
of the two windows stopped answering for almost twelve minutes. That run and what was read
about it are in `../e2e/README.md`.

### Taken with the fifth argument

On 2026-12-14 the shell got a fifth argument of its own,
`--enable-features=UseCompositorClockVSyncInterval`, which sets the rate a window draws at
(`../../design/sun-dial-frames.md`). It is not about the network. The records an argument of
the browser could change were taken again all the same, on runtime 159.0.4402.55 still, with
the embedded debug build of commit `2b98e8c`. Times are UTC.

| Record | Taken | What it says |
| --- | --- | --- |
| `home-embedded-fifth.json` | 21:47:36 | 92 s at the home screen with a used profile, the program started 4 s into the watch. The WebView2 processes: no listening port and no connection. `orca.exe` itself: see below. |
| `home-embedded-fifth-net-log.txt` | the same run | No request. The only name is the rule's own `~notfound`. One UDP socket of the IPv6 check, 0 bytes. |
| `ipc-at-close.txt` | 21:49:26 | What it said before: the 4 requests that fell through end with `ERR_NAME_NOT_RESOLVED`, no socket, 0 bytes |
| `leave-page.txt` | 21:49:33 | What it said before: on its own page all four times, 0 bytes |
| `webrtc-embedded.txt` | 21:49:44 | Nothing at any port, and this time from the embedded build, whose pages have the release program's address. `webrtc.txt` is still the development build's. |
| `firewall.txt` | 21:49:53 | 2 rules name Orca where there were none. See below. |

So with the fifth argument the browser asks for nothing that it did not ask for with four.
Microsoft's list of WebView2 browser flags does not have the feature (the source of that page,
read the same day). The earlier `ipc-at-close.txt`, `leave-page.txt` and `firewall.txt` are in
this repository's history at commit `b6904a5`.

The program of the home record was a copy of `target/debug/orca.exe` under the name
`orcaprobe.exe`, so that the watch did not count the Orca in use on the computer, and it ran
with `ORCA_DEV_PLAYER=sim` and `ORCA_DEV_ACCOUNTS=off`. The connection to
`substrate.office.com` is not in that record. The same profile had been started a few minutes
before. Why the connection is absent was not looked into, and the account service's log was
not read this time.

What `orca.exe` itself held in that record is not what `home-embedded.json` had on
2026-12-12, and none of it is the browser's: one connection to `api.orca.watchthelight.org` on
port 443 for the whole watch, two of a quarter of a second at the start, to `github.com` and
to an address the name cache has for `raw.githubusercontent.com` and
`release-assets.githubusercontent.com`, and two short ones to loopback port 43122, the port
Orca gives Spotify for its own page. The program has parts now that it did not have then: the
report service and short links (`crates/diag`), friends (`crates/friends`), the phone's
control (`crates/app/src/webcontrol.rs`) and the update check (`crates/update`).
Which part made which connection was not looked into here, and the run had the settings of
whoever uses the computer. The table under "Orca's own process" is from before those parts.

`firewall.txt` counts two rules now. Read by hand with `Get-NetFirewallRule`, both allow
inbound traffic, one TCP and one UDP, in the Private and Public profiles, for a copy of the
release program in a downloads folder. They look like the pair Windows writes when its dialog
is answered with yes, which was not checked. No rule names a build in this repository's
folders.

Not taken again: `home-release.json`, because no release build has the argument yet,
`pod-sim.json`, and everything listed as not taken again above.

### Taken with the sky maps

On 2026-12-15 the shell got a request of its own: the night sky's finer maps, fetched whole from
`api.orca.watchthelight.org` at launch (`crates/app/src/skymap.rs`,
`../../design/milky-way.md`). The record of a first start was taken with the embedded debug
build of branch `milky-way`, again as `orcaprobe.exe`, with `ORCA_DEV_PLAYER=sim`,
`ORCA_DEV_ACCOUNTS=off`, an empty WebView2 profile and an empty map folder
(`ORCA_DEV_SKY_DIR`), started 4 s into a watch of 40 s.

| Record | Taken | What it says |
| --- | --- | --- |
| `home-embedded-sky.json` | 18:29:59 | `orca.exe` itself: to `api.orca.watchthelight.org` on port 443 from 4167 ms, 0.2 s after the start, to the end of the watch; to `github.com` and `raw.githubusercontent.com` for a quarter of a second at the start; loopback port 43123. No listening port, no UDP socket. The WebView2 processes: one connection, to `nw-umwatson.events.data.microsoft.com`, from 33753 ms. |
| `home-embedded-sky-net-log.txt` | the same run | No request from the pages' browser. The only name is the rule's own `~notfound`. One UDP socket of the IPv6 check, 0 bytes. |

The probe counts connections by far end, so the two map downloads and the report service share
the one row for `api.orca.watchthelight.org`; the record cannot tell them apart. The shell's own
log of that run is what says the maps were fetched. The pages' browser asked for nothing: the maps
reach the page from the shell, as covers do. The connection to `nw-umwatson` began when the watch
ended the program by force (`timeout`, 30 s after the start); it looks like Windows' report of a
program that ended badly, and was not looked into further.

## Not measured

"Check for updates" (decision 0008) is not in these records. At a press it asks `github.com`
and follows GitHub's redirect to one of its file hosts, `release-assets.githubusercontent.com`
or `objects.githubusercontent.com`. The code refuses any other host
(`crates/update/src/lib.rs`). No record of that request has been taken.

- Synced lyrics (3.0, decision 0026). With the switch on, Orca asks `lrclib.net` over https,
  from the shell's own process and not the pages' browser, when the Pod's track changes: one
  `GET /api/get`, then a `GET /api/search` when that found nothing usable. No record of it has
  been taken, and none was taken for the change that added it. Take the records again before
  3.0.0 is published, as for any change to what the program connects to: with the switch off
  (the record must show no connection to `lrclib.net`) and with it on in a Pod that plays one
  track (the record must show `lrclib.net` and nothing else new). Only the shell's connections
  show in `net-surface.ps1`'s socket tables, as for the report service.
- Anything from a second machine: a stranger's packet at the firewall, a path through two real
  routers, a network that blocks UDP.
- What the `substrate.office.com` connection carries, which program asks Windows' account
  service for the token, and what is done with it.
- A page that opens a WebRTC connection (issue #24). WebRTC does not go through the browser's
  name lookups for a bare address, so the name rule may not cover it. Orca's pages contain no
  such code.
- A machine with an IPv6 route.
- A join in progress while the window closes. That an invitation could have left to loopback
  port 80 before the fix is reasoned from the requests that were seen leaving.
- The crash reports and the "required" diagnostic data that Microsoft's documentation describes
  for WebView2. No run showed either.
