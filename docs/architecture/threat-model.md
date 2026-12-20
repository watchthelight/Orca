<!-- <wtl> project: orca | file: docs/architecture/threat-model.md | author: watchthelight </wtl> -->
# Threat model

What Orca holds that is worth attacking, who could attack it, what stands in the way, and what is
left open. Written on 2026-12-12 for the code of that day. No build has been released.

Every claim below is one of three kinds and says which:

- **Measured**: seen on the development machine. The record is under
  [docs/evidence/network](../evidence/network/README.md) or docs/evidence/e2e.
- **Tested**: a named test holds it. A test over the link in memory is Passed simulation. A test
  over real iroh on loopback is Passed live on one machine.
- **Read**: taken from source code, Orca's own or a dependency's, and not observed.

Nothing here was tested from a second machine, and nobody has tried to break in. Where a
sentence rests on reasoning alone, it says so.

## The parts

One program per listener. Inside it:

- The shell, in Rust: the windows, the tray, the Pod engine, the encrypted link to the other
  listener, the catalog clients, and control of the music player.
- The pages, in a WebView2 window: they draw the screens and ask the shell for things through a
  fixed list of commands.
- The WebView2 runtime under the pages. It is Microsoft's, it comes with Windows 11 and updates
  itself, and Orca does not ship it. From 1.5.0 the installer carries Microsoft's signed
  bootstrapper and runs it only where the runtime is missing, as on some Windows 10 PCs; the
  bootstrapper then downloads the runtime from Microsoft.

Outside it:

- The other listener's Orca.
- The iroh relays and lookup service, and any Orca relays enabled in the build
  ([transport.md](transport.md)).
- The catalog and image servers of Spotify and TIDAL.
- The Spotify and TIDAL desktop players on the same machine. Orca drives them through the
  Windows media controls, their registered link schemes and the audio session
  ([decision 0002](../decisions/0002-published-interfaces-only.md)). It starts them with a
  debugging port on the loopback address and loads an exact track through the player's own page
  ([decision 0007](../decisions/0007-attach-to-the-players.md)). Through the same page it asks
  the player's own catalog for tracks
  ([decision 0009](../decisions/0009-the-players-own-catalogs.md)) and presses its own play,
  pause, seek and volume controls, with the media controls and the mixer behind them
  ([decision 0011](../decisions/0011-the-players-own-controls.md)).

Orca has no server of its own and no accounts. It has one update channel, used only when the
listener asks ([decision 0008](../decisions/0008-updates-on-request.md)).

## What is worth protecting

| What | Why |
| --- | --- |
| The listener's music player | A member of the Pod can make it load a track, play, pause and seek. Nobody else should. |
| The Pod | Who is in it, the queue, what is playing, the two display names. |
| An open invitation | A valid link or code needs host approval by default. Either lets its holder in when approval is off. |
| The listener's network address | It places a person roughly on a map. The other member and the relay learn it. |
| What someone listens to, and when | Private. Only the other member is meant to see it. |
| Catalog credentials | The listener's refresh token in the Windows Credential Manager once they sign in. The TIDAL token carries the scopes `search.read` and `user.read` (the second for the profile picture; Read from `AuthConfig::tidal`, tested by `crates/catalog` token tests). A TIDAL sign-in kept from before 1.2.0 lacks `user.read`: the picture call gets a 403 and Orca answers `sign_in_again` (Read, `a_403_from_tidal_asks_for_a_new_sign_in` tests the mapping on a handwritten answer). In development also a client id and secret from the environment. |
| The machine | Nothing that arrives from outside may run code, read files or reach past Orca's own commands. |
| The program people download | A build that was tampered with defeats everything else. |

## Who could attack

| | Who | Starts with |
| --- | --- | --- |
| A | A stranger on the internet | Nothing |
| B | Someone who saw an invitation | A code overheard, a link from a chat log or a clipboard |
| C | The other member of the Pod | A seat in the Pod |
| D | Someone on the network path | The packets: same Wi-Fi, the provider, a hostile hotspot |
| E | Whoever runs a relay or the lookup service | Keys, addresses and timing of every connection through them |
| F | A music service, or whoever controls its answers | Track text, cover pictures, catalog answers |
| G | Another program or another user on the same computer | The loopback interface, shared files, the clipboard |
| H | Someone who gets text in front of the listener | A link or a code to paste |
| I | The supply chain | A dependency, the WebView2 runtime, the build |

## The network surface, measured

Records and method: [docs/evidence/network](../evidence/network/README.md). The probe reads
Windows' own socket tables for Orca and every process it started, about every 30 ms.

| State | Orca's own process | The WebView2 processes under it |
| --- | --- | --- |
| Home screen, release program, 92 s (`home-release.json`) | No socket of any kind. It listens on nothing and connects to nothing. | No listening port. One connection out, to `substrate.office.com` on port 443 (see "The WebView2 runtime"). |
| A Pod from Create to End, two debug copies, simulated players, 100 s (`pod-sim.json`) | No listening TCP port and no accepted connection. UDP sockets bound to every address, an IPv4 and an IPv6 one per endpoint. TCP out on port 443 to `dns.iroh.link` and the four relays, and to nothing else. | The same connection out. The debugging port and the page server seen in that record belong to the test, and a release program has neither. |

What those UDP sockets are. An endpoint is one QUIC socket pair on a port the system picks. The
host has one for the Pod as long as the Pod lives, and a second, the doorbell, while a code is
open. In the record the first doorbell lived 4.4 s and went at about the time the run's own log
has the host letting the guest in. When the guest left, the host drew a new code and a new
doorbell came up. A guest has one endpoint from Join to Leave. Besides those, each copy opened
some dozens of UDP sockets that lived under a quarter of a second, 32 on the host and 55 on the
guest. That fits the transport library's name lookups, one socket per question. The probe
cannot see where a UDP socket sends, so this is a reading of the pattern.

When the Pod ended, every socket went with it. In the record both copies ran on for 18.5 s after
the last one closed, and neither opened another.

Who can reach an endpoint. Through a relay, anyone who knows the endpoint's public key: the
relay forwards to a key, whatever router or firewall is in between. That key is not a secret.
The guest, the relay, the lookup service and everyone who saw the link have it. So the Pod is
protected by admission alone. Directly, a packet has to find the UDP port. Measured after all
the runs (`firewall.txt`): Windows Firewall held no rule for Orca, to allow or to block, and all
three of its profiles were on and block inbound traffic that no rule allows. Orca's code adds no
rule and never calls the firewall. Microsoft's page on
[firewall rules](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules)
says that Windows asks the person at the screen the first time a program without an allow rule
"is launched or tries to communicate in the network", and that a no or a closed dialog leaves
block rules behind. With no rule of either kind, it seems that question never came up here. The
probe cannot tell. A direct path should come up all the same, because both sides send first and
a firewall lets the answers to its own side's packets back in. That is how the transport library
is meant to get through, and it was not tested between two machines. Neither was a stranger's
packet at the firewall.

At the home screen Orca binds nothing. The endpoint is made when the listener presses Create or
Join (the commands `pod_create` and `pod_join`, which bind it in
`crates/app/src/pod.rs`).

## Every destination Orca contacts

### Orca's own process

| Destination | When | What for | What the far end learns |
| --- | --- | --- | --- |
| `use1-1`, `usw1-1`, `euc1-1`, `aps1-1` under `relay.n0.iroh.link` and up to two build-time regions under `relay.watchthelight.org`, TCP 443 | From Create or Join until the Pod is left | Measuring which relay is nearest, staying reachable through it, carrying the link until a direct path works and for good when none does | Both endpoint keys of a connection, both public addresses, packet sizes and timing. No content. |
| The same hosts, UDP 7842 | The same | The relay tells the endpoint which public address its packets come from | The public address |
| `dns.iroh.link`, TCP 443 | The same | The host publishes which relay its two endpoints sit on. A guest with a code asks where the doorbell's key sits. | A key, the relay it uses, the address of whoever publishes or asks |
| The system's name servers | The same | Names of the hosts above and below | Those names |
| `openapi.tidal.com`, `auth.tidal.com` | A search, a pasted track link, a track the other side added | TIDAL's catalog | The query or track id, and the address |
| `api.spotify.com`, `accounts.spotify.com` | The same, once the listener is signed in to Spotify (#2). `accounts.spotify.com` also when a token is traded or renewed. | Spotify's catalog | The same |
| `login.tidal.com`, `accounts.spotify.com` in the listener's browser | The listener presses Sign in in Settings | The service's own sign-in page. Orca opens it and does not load it itself. | What a browser visit tells them, and Orca's client id |
| `resources.tidal.com`, `i.scdn.co` | A cover is shown | Cover pictures | Which cover, and the address |
| `api.spotify.com` `/v1/me`; `openapi.tidal.com` `/v2/users/me` and `/v2/artists/{id}` | The listener asks to use the picture of a signed-in account (1.2.0) | The picture's address. Spotify needs no scope. TIDAL needs `user.read`. | The account behind the token, and the address. Read, not yet measured. |
| `i.scdn.co`, `resources.tidal.com` | The same, once the address is known | The picture file, at most 2 MiB, https only, no redirect | The address and the public address. Any other host, such as Facebook's for a Spotify account linked to it, is never contacted (`a_picture_on_a_facebook_host_is_no_picture`, `the_production_fetch_refuses_other_hosts`: Tested on handwritten answers). |
| `api.orca.watchthelight.org`, TCP 443 | The listener presses Send in "Send logs" or in the crash window; once a day at most while the usage counts are switched on (1.2.0) | Orca's report service (`services/reports`, decision 0012) | What the listener sent and saw first, and the address, which the service uses only as the key of a rate limit and never stores. Read, not yet measured: the service is not deployed yet. |
| `api.orca.watchthelight.org` `/v1/links`, TCP 443 | "Copy link" in a Pod (host), and Join with a short link (guest) (1.3.0) | Keeping the sealed invitation of a short link for a day at most, handed over once | A lookup id made from the link's token, sealed bytes it cannot open, the times, and both addresses, used as a rate limit key and not stored. Not the token, the ticket, the Pod's key or its secret (decision 0006, "Short links"). Tested: `cargo run -p orca-diag --example short_link` against the live service on 2026-12-13. |
| `lrclib.net`, TCP 443 | Only while the listener has lyrics turned on (off by default): when the Pod's current track changes, one `GET /api/get`, and a `GET /api/search` when that found nothing usable (3.0, [decision 0029](../decisions/0029-synced-lyrics-from-lrclib.md)) | The synced lyrics of the track | The title, the first artist, the album and the length of the track, the public address, and a `User-Agent` naming Orca, its version and its project page. No key, no account, no audio, nothing about the Pod. Not yet measured: no network record was taken for it, and it must be taken before 3.0.0 is published (`docs/evidence/network/README.md`). Read: three public lookups on 2026-12-17 from the development machine (200, 404, 200). |
| The other member, UDP | During a Pod | The link itself | The public address, and the local ones offered for a direct path |

TCP 443 to the five iroh hosts is measured: `pod-sim.json` names each of them and shows nothing
else. UDP 7842 and the purposes are read from the iroh 1.7.0 sources. The TIDAL hosts were
called in the live Pods and by `cargo test -p orca-catalog -- --ignored`. No Spotify call has
ever been made.

Three things the transport library would do and Orca prevents or limits:

- Asking a router to open a port. Compiled out
  ([decision 0005](../decisions/0005-peer-transport.md)).
- A request over plain http to a relay, to find out whether a hotel-style login page sits in the
  way. Measured before the change (`pod-sim-portal-check.json`): attempts at port 80 of three
  relays, from both copies, none of which was seen connected. Turned off in
  `crates/transport/src/net.rs`, and `pod-sim.json` shows no port 80 at all.
- Public name servers (Cloudflare, Google, Quad9). The library's resolver keeps them as a last
  tier and asks them only when every system name server has failed or timed out. Read, not
  observed.

Setting the environment variable `IROH_FORCE_STAGING_RELAYS` moves all of this to the iroh
project's staging servers. Read from the sources. It takes control of Orca's environment, which
is attacker G with better options already.

The players are not on this list. Orca hands Windows a `spotify:` or `tidal:` link and the
player does its own talking to its own service.

The invitation host, `orca.watchthelight.org`, is not on this list either. Orca writes that
name into the link it copies and never connects to it. The browser of whoever opens the link
does (decision 0010).

### The WebView2 runtime

Orca's pages are inside the program and load nothing from the network. The browser under them
still talks, by itself. Measured on runtime 159.0.4402.55:

| What it did | When | Now |
| --- | --- | --- |
| Fetched a configuration from `config.edge.skype.com` | First start with a fresh profile | Stopped by `--disable-background-networking` |
| Asked `edge.microsoft.com/componentupdater` for browser components, and in two of those runs downloaded some over plain http from `msedge.b.tlu.dl.delivery.mp.microsoft.com` (5.15 MB in one) | 60 s after a start, in all three runs that lasted that long without the switch | Stopped by `--disable-component-update` |
| Looked up the name `wpad` on the local network, to find a proxy | Every start | Stopped by `--no-proxy-server` |
| Connected to port 80 of this computer | At the start and at the close of a build with its pages inside | Gone with the https page addresses (below) |
| Tried port 443 of this computer | The same, once the page addresses were https | Gone with the name rule (below) |
| Connected to `substrate.office.com` on port 443 | A few seconds after every start with a profile that was used before | **Still there** (#21) |

The arguments are `BROWSER_ARGUMENTS` and `NO_NAMES` in `apps/desktop/src-tauri/src/lib.rs`, in
every build. Orca adds five to the ones the WebView library passes anyway. Four are about the
network, and each of the four was measured against a run without it. The fifth, the feature
`UseCompositorClockVSyncInterval`, sets the rate a window draws at (docs/design/sun-dial-frames.md):
the records taken again with it on 2026-12-14 show the browser asking for nothing it did not
ask for before (docs/evidence/network/README.md). Microsoft's list of WebView2 browser flags has
`no-proxy-server` and not the other three, and says of flags in general that they "might be
removed or altered at any time". If a later runtime drops one, what it stopped comes back. The
name rule could also do harm one day: should the browser ever look up the address of the
program's own pages, a window would stay empty. That is reasoning. The probes would show either,
which is why the records want retaking before a release.

With all of them in place the browser's own log of a start holds no request, and the only name
in it is the rule's own `~notfound`. It still shows a few UDP sockets aimed at one public IPv6
address with no bytes on them. That is the browser asking Windows whether it has an IPv6 route,
and it sends nothing.

The `substrate.office.com` connection is the open point. Microsoft's list of Edge endpoints
files that host under sign-in. No account is signed in to Orca's profile, the connection is
made outside the browser's own network stack, so its log does not show it, and nothing tried
stopped it: `--disable-sync`, turning off the implicit sign-in feature, or all switches
together. What is sent is not known.

A later reading of Windows' own log of its Microsoft account service puts a token request about
3 s after a start with a used profile, and the connection follows it
(docs/evidence/network/README.md). So the runtime seems to ask Windows for a token of a
Microsoft account, although the option that lets pages sign in with the Windows account is
off. In one test start the browser under a window stood still for almost twelve minutes at
about that point and then went on (#25). That costs the listener the window, not anything they
keep secret, and its cause was not established.

Two more things come from Microsoft's documentation and were not observed. A WebView2 process
that crashes sends a minidump to Microsoft. The WebView library Orca uses (wry 0.58.2) has no
setting for the option that would stop it. And WebView2 "collects required data that's
necessary to maintain performance and reliability" whatever the Windows diagnostics setting
says. Whether that travels over the connection above was not established.

The SmartScreen lookup that WebView2 makes by default is off: wry turns the feature off and
Orca keeps that argument.

## The pages and the shell

The pages can do only what the shell lets them.

- Content security policy, release build: `default-src 'self'`, scripts and styles from the
  program only, pictures from the program, `data:` and `blob:`, connections to the shell and
  nowhere else, no objects, no base address, no form targets. Pinned by
  `the_shipped_content_policy_is_the_strict_one`. A whole Pod was driven on the built pages
  under that policy and nothing was blocked, while a block made on purpose was reported
  (docs/evidence/e2e, the runs with a 21st step).
- Each window is granted its own commands and nothing else. The main window: the Pod commands,
  player presence, search, covers, quit, taking the invitation link that was opened outside
  Orca, becoming the compact player and the full window again, clearing the match files,
  reading the license file that came with the program (a fixed name in the program's own
  folder, 4 MB at most, no argument), and four commands for sign-in. The clearing command removes two files with fixed names in Orca's
  own folder and takes no argument, so it cannot be pointed at another file. The sign-in
  commands take the name of a service and nothing else: the page cannot name an address to
  open, and it never receives a token. The loading window has four commands, including one to show itself when ready. No file access, no shell, no free network request. The pages have none
  of Tauri's own grants for a window's size, place or standing above others: the one command
  for the compact player makes the main window 360 by 160, keeps it above other windows or not,
  and puts it back. Pinned by
  `each_window_is_granted_exactly_its_own_commands`,
  `every_command_is_registered_permitted_and_granted_once` and
  `each_page_calls_what_it_is_granted_and_nothing_else`.
- One Tauri plugin is installed, the Tauri project's own for a single running copy. It gives
  the pages no command. `withGlobalTauri` is off.
- Text from a peer or a music service is drawn as text. The pages contain no `{@html}`, no
  `innerHTML` and no `eval`, and no network call of their own: no `fetch`, no WebSocket, no
  WebRTC (searched, not tested).
- A cover reaches a page as bytes from the shell. The shell fetches from two hosts only, and a
  page cannot name another.
- A window stays on the pages that came with the build. The shell is asked about every
  navigation and lets only the program's own page address pass (`own_page` in `lib.rs`,
  `a_window_stays_on_the_pages_that_came_with_its_build`). A request for a new window is
  refused, which is Tauri's default.
- The browser may look up no name: `--host-resolver-rules="MAP * ~NOTFOUND"`. A request that
  does get as far as the browser's network stack finds no address there, for a name and for a
  bare address alike. `the_browser_looks_up_no_name_and_the_windows_stay_on_their_pages` pins
  this and the guard.

So a page that was somehow made to run foreign script could drive the Pod, search, start the
music player, make its window small and keep it above others, and quit Orca. It has no command
that reads a file or runs a program. To send out what it can read, an open invitation included,
it would need a connection, and the three ways that were looked at are shut: the policy for
script, the guard and the name rule for a
navigation. WebRTC was not tried (#24). The policy's `connect-src` does not apply to it and a
peer connection to a bare address needs no name lookup.

Both findings below were made with the probes in `scripts/probes`, and both are behavior of the
WebView and not of code Orca added. Neither the Tauri project nor Microsoft has been told. That
is the owner's call.

### A question that left the program (found and closed)

On Windows, Tauri gives the pages the address `http://tauri.localhost` and has them ask the
shell by a request to `http://ipc.localhost/<command>`. The WebView hands those requests to the
program instead of the network. Measured: while the main window closes, it does not. A request
that is under way then goes to the browser's network stack, which resolves `ipc.localhost` to
this computer and sends the request, with its command name, its headers and its body, in clear
text to whatever listens on port 80.

- `ipc-at-close-http.txt`: four requests left that way in one close, 3,027 bytes, among them
  the close command itself. On the development machine port 80 belongs to Windows' own http
  service, which answered 404 to each.
- It happens at every close with Orca's own close button, and for whatever else is in the air at
  that moment. A poll of the player's state was seen leaving the same way.
- Any program can listen on loopback port 80 when it is free, with no special rights, and so
  can another user of a shared computer. A join in progress carries the invitation in its
  body, so closing Orca while joining could have handed an invitation to such a listener. That
  case is reasoned, not measured.

The fix has two parts.

The first is Tauri's own option `useHttpsScheme` on both windows, with the policy's
`connect-src` moved to `https://ipc.localhost`. A request that falls through then needs a TLS
connection to port 443 first. Measured on a build with this part alone:

- Nothing on port 443: every connection is refused and 0 bytes are sent
  (`ipc-at-close-https.txt`).
- A TLS server on port 443 with a certificate that nothing trusts: the browser connects, refuses
  the certificate, and 0 bytes of any request arrive (`ipc-at-close-https-listener.txt`).

That left the browser trying port 443 of this computer at every start and every close, so a
local listener learned that Orca started or closed, and one with a certificate that Windows
trusts for `ipc.localhost` would have been sent the request.

The second part is the name rule. The request that falls through finds no address and no socket
is opened (`ipc-at-close.txt`). A TLS server waiting on port 443 saw no connection at all
(`ipc-at-close-listener.txt`), and the attempt at the start is gone too (`home-embedded.json`).

What is left: the second part rests on a browser argument that Microsoft does not list. Should
a runtime update drop it, the state after the first part is back, where a listener gets a
request only with a certificate that Windows trusts. Installing one takes administrator
rights, and whoever has those needs no trick.

`every_window_uses_the_https_addresses` keeps the option on.
`no_shipped_window_opens_a_debugging_port_or_writes_a_net_log` holds that the two debug
switches, which would open a door of their own, exist only in debug builds.

### WebRTC, which neither rule covered (found and closed)

A peer connection sends packets to a bare address. `connect-src` is about requests and does
not apply to it, and the name rule does not either, because no name is looked up.
`scripts/probes/webrtc-leave.mjs` showed it on WebView2 159: asked from Orca's page, packets
arrived at a STUN port and at a peer's port on the loopback address
(`docs/evidence/network/webrtc-before.txt`). Orca's pages make no peer connection, so this was
a way out only for script that got into a page some other way.

No setting turned it off: `webrtc 'block'` in the policy and two browser arguments were
measured and changed nothing. The shell now runs a script in every document, the window's page
and every frame inside it, before any script of the document: it sets `RTCPeerConnection` and
its older name to nothing and locks them. With it, the page and two kinds of frame it made had
no peer connection to make, and nothing arrived (`webrtc.txt`).

What is left: the browser still has WebRTC, and this shuts the door to it that a page has.
A later runtime could give a page another one. The probe is how to see that, and it belongs
to the checks before a release. The probe's TURN way never connected, so TCP was not shown
either way.

### A navigation that sent its request anyway (found and closed)

`scripts/probes/leave-page.mjs` has the main window's page try four ways of leaving: set its
own address, open a new window, follow a link, and follow a link that asks for a new window.
Each run started with a browser profile of its own.

| Build | Where the window ended up | Sent beyond this computer |
| --- | --- | --- |
| Without the guard and without the name rule (`leave-page-no-guard.txt`) | At the other site. The shell refused that page's question. | 10,589 bytes |
| With the guard alone (`leave-page-guard-only.txt`) | On its own page, all four times | 8,555 bytes |
| With guard and name rule, as shipped (`leave-page.txt`, and `leave-page-address.txt` for a bare address) | On its own page | 0 bytes |

The guard keeps the window where it is. It does not keep the request in: with the guard alone,
one request for the other address was written to a connection before the refusal took effect.
An address can carry data, so script in a page could have sent out what the page can read by
asking to go somewhere. With the name rule the request finds no address and nothing is sent.

## Threats and what answers them

### A stranger, or someone who saw an invitation

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| Joining without an invitation | The first frame must be a hello with a proof made from an open invitation's secret and from this very TLS session. Anything else is refused and counted. | `the_host_can_say_no_or_nothing_and_a_proof_that_opens_nothing_is_refused`, `a_refusal_is_sent_and_closes_with_code_2`, `with_nothing_open_a_wrong_proof_is_invalid_and_silent` | |
| Replaying a proof heard on another connection | The proof is a keyed hash over a value exported from the TLS session | `a_proof_from_another_connection_is_useless`, `proofs_depend_on_key_and_session` | |
| Guessing at the Pod endpoint | Five failed admissions revoke every open invitation | `a_wrong_proof_is_counted_and_the_fifth_revokes_every_invitation`, `five_failed_admissions_revoke_everything` | The host then has to invite again. A stranger who knows the endpoint's key can force that. |
| Guessing a code at the doorbell | Three wrong proofs burn the code. A code lives 10 minutes. A pass from the doorbell is good once, for 60 s. | `three_wrong_proofs_at_the_doorbell_burn_the_code`, `a_right_proof_does_not_reset_the_count`, `a_code_expires_and_the_host_hears_of_it`, `a_pass_is_single_use_and_lasts_sixty_seconds` | Whoever can see the doorbell's key, which is the relay and the lookup service, can burn every code a host draws. |
| Guessing a code without touching the host | Each guess costs one Argon2id run of 64 MiB, about 75 ms on a desktop core (measured in the spike). The day is in the salt. | `stretching_separates_codes_and_days`, vectors in `crates/protocol/tests/vectors.rs` | [Decision 0006](../decisions/0006-invitations-without-a-server.md) has the arithmetic for whoever saw the doorbell's key: about one year of one core for half the codes. A guesser who saw nothing can ask the lookup service whether a guessed code's key is published. That is reasoned from the design and was not tried. With approval off a found code can admit its holder immediately. |
| Tying up the host with connections | At most 4 connections that are not admitted, 10 new ones in 10 s, 5 s to send the first frame, 4 KiB for it | `only_four_unadmitted_connections_at_once`, `ten_new_connections_in_ten_seconds_and_the_host_is_told`, `no_hello_in_five_seconds_closes_the_connection`, `a_first_frame_over_4_kib_is_a_violation` | Enough of them keep a real guest out for as long as they last. |
| A third person in a Pod | Two seats. Once the guest is in, the doorbell closes, every invitation secret is forgotten, and the endpoint talks to the admitted key only. | `a_third_person_does_not_get_in_and_cannot_take_the_seat`, `the_admitted_key_may_come_back_and_strangers_are_closed_at_once`, `admitting_forgets_everything_and_blocks_new_invitations_until_release` | |
| Taking the guest's seat after a dropped link | The seat belongs to the endpoint key that was admitted. A reconnect has to complete TLS with that key. | the same two tests | |
| Using an overheard code | With approval on it gets a request in front of the host, with a name and a four-digit match number that both screens compute from the TLS session. The host says yes or no. | `admission_switch_controls_links_and_codes_in_the_same_pod`, `a_code_leads_through_the_doorbell_to_an_admitted_link` | A name proves nothing, anyone can type the friend's. The number helps only if the two compare it over the channel they are talking on. |
| Answering the door in the host's place | Nothing. A code is a shared secret, so whoever knows it can derive the doorbell's key too, publish it, and hand a guest a ticket to a Pod of their own. | None. Reasoned from the design and not tried ([decision 0006](../decisions/0006-invitations-without-a-server.md)). | The match number shows it when compared, since the real host sees no request. A link does not have this weakness: it carries the Pod endpoint's key. |
| Using a leaked link | 128-bit secret, good for one admission, 24 hours at most, replaced by a newer link, and the host can remove a guest | `the_link_secret_admits_and_stays_open_until_admitted`, `a_link_lasts_a_day_at_most`, `a_second_link_replaces_the_first`, `cancel_forgets_every_secret_and_the_failure_count` | Only a host who turns off approval admits the first user automatically. A link sits in the clipboard and in chat logs. |
| Pointing Orca at a server through an invitation | A relay named in a ticket is used only when it is on Orca's own list. The parser takes `https`, a plain host name and a port, and nothing else. | `a_relay_that_is_not_on_the_list_is_ignored_and_said_so`, `tickets_refuse_bad_relays` | The app does not tell the listener that a relay was ignored. |
| Random numbers that are not | Codes and secrets come from the operating system. Each symbol of a code is uniform, and a failing source gives no code at all. | `every_symbol_comes_from_exactly_eight_byte_values`, `a_broken_source_gives_no_code`, `secrets_are_random` | |

### The other member of the Pod

The two are equals by default and the host can take rights away. A member can do what the
interface offers and nothing more.

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| Oversized or malformed messages | Every frame has a length limit that is checked before the bytes are read: 4 KiB before admission, 256 KiB from a guest, 4 MiB from a host. One JSON object, each key once, limited nesting. Then every field against its own limit. | `the_reader_refuses_a_length_over_the_limit_before_the_bytes_arrive`, `only_one_json_object_is_a_message`, `a_key_appears_once`, `nesting_is_limited`, `bad_guest_messages_are_refused_for_the_stated_reason`, and `names`, `shown_text`, `isrcs`, `provider_ids`, `integers` in `crates/protocol/src/validate.rs` | |
| Flooding the host with commands | 20 a second with a burst of 40, then refusals | `the_bucket_gives_a_burst_and_then_the_steady_rate` | |
| Replaying a command | Every command carries an id. The host answers a known id from memory and does not carry it out again. The link itself is TLS 1.3 without early data. | `the_same_intent_twice_is_carried_out_once`, `the_memory_forgets_the_oldest_answer_first` | The memory holds 1,024 answers. |
| A guest acting past its rights | The host checks every command against the guest's permissions before it changes anything | `a_guest_without_the_right_is_told_no`, and the step of the end-to-end runs in which the host locks the queue (step 17, and step 22 since the tray steps) | |
| Making the other player open something else | A track crosses as an ISRC, text and ids of fixed form. The player is handed a link built from an id that passed the service's own pattern, 22 letters and digits for Spotify and up to 12 digits for TIDAL. | `spotify_ids_are_22_base62_characters`, `tidal_ids_are_digits`, `provider_ids` | A member can put any track of the catalog on the other's player. That is the feature. Loading a track replaces what the player was playing from (#10). |
| Markup or control characters in a name or a title | Length limits, cleaning of provider text, and drawing as text. The name of someone at the door also stands in a line of the tray menu, where an `&` would mark a shortcut key and is doubled. | `names`, `shown_text`, the tests in `crates/catalog/src/sanitize.rs`, `the_host_reads_who_is_at_the_door_and_who_is_missing` | |
| Lying about time | A guest's clock claims move only that guest's own player | By design ([synchronization.md](synchronization.md)) | |
| Learning the other's address | Not prevented. A direct path shows each side the other's public address, and the local ones that were offered. | | The transport crate can keep to relays only. The app has no setting for it (#22). |
| A host that misbehaves | The guest's reader checks the host's frames the same way. On one that breaks the rules the guest closes the link and the Pod is over on its side (`violation` in `crates/session/src/guest.rs`). The guest can also stop following, and leave. | `bad_host_messages_are_refused_for_the_stated_reason` for the reader. The closing is read: no test sends a guest a bad frame over a link. | The host decides what plays. |

### The network path, the relays and the lookup service

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| Reading or changing the Pod's traffic | QUIC with TLS 1.3 between the two endpoints. The guest dials a key, and the handshake completes only with its holder. A relay forwards ciphertext. | `a_guest_with_the_link_is_admitted_and_frames_and_datagrams_cross` on loopback, and `code_to_doorbell_to_ticket_to_admitted_link_over_the_public_relay` in `crates/transport/tests/live_relay.rs`, run by hand, once | Sizes, timing and both addresses are visible. The relay names in the name lookups and in the TLS greetings show that a program built on iroh is running. That it is Orca shows in the first packets of the link itself, which carry the protocol name `orca/pod/1`. QUIC protects those with keys that anyone can compute, and [RFC 9001](https://www.rfc-editor.org/rfc/rfc9001.html#section-5) says they "are not considered to have confidentiality or integrity protection". A relay sees them, and so does anyone on a direct path. Read, not observed. |
| Posing as a relay or as the lookup service | TLS to those hosts, checked against the Mozilla root certificates compiled into the transport library (read in iroh-relay 1.7.0). A false relay still cannot complete the handshake for an endpoint key it does not hold, so it would gain what a real relay sees. | Read | |
| A lookup answer that names a hostile relay | Not on the list, not dialed. And a relay cannot complete the handshake for a key it does not hold. | `a_relay_that_is_not_on_the_list_is_ignored_and_said_so` | |
| Relays or the lookup service refusing to work | Both peers try reachable relays on the built-in list. A direct connection can survive relay loss. The guest can retry the last direct address for the same host key for two minutes. | `services/relay/check.py` | An initial join between networks still needs a shared reachable relay. The default build uses the iroh project relays (#22). |
| Changing a catalog answer on the way | https to a fixed list of hosts, no redirects, no proxy, body limits, a bounded number of retries. Certificates are checked by Windows' own verifier (read in reqwest 0.13.5), so a root certificate that an administrator installed is trusted. | `production_client_refuses_other_hosts_and_schemes`, `redirects_are_not_followed`, `an_oversized_body_is_refused`, `a_second_429_is_an_error_without_more_retries` | A machine with such a root, a company's or an antivirus program's, lets its owner read and change catalog traffic. |
| Anything sent in clear | Orca's own process sends nothing unencrypted except name lookups | Measured as far as ports go: `pod-sim.json` shows TCP 443 and UDP only. That the UDP is QUIC is read. | |

### What the music services send

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| A cover address that points somewhere else | Two hosts, https, no redirects, 4 MiB at most | `only_the_image_hosts_are_called` | |
| A cover that is not a picture | The first bytes must be those of a picture format before a page gets it. Decoding happens in the WebView's own sandboxed process. | `a_picture_is_told_by_its_first_bytes` | A flaw in the WebView's picture decoders is Microsoft's to fix. |
| Track text built to break the interface | Cleaned, cut to length, drawn as text | the tests in `crates/catalog/src/sanitize.rs`, `shown_text` | |
| A pasted track link that is something else | Fixed forms, 512 bytes at most, and the id is taken out and checked. The link itself is never opened. | `spotify_forms`, `tidal_forms`, `refused`, `long_text_is_refused`, `multibyte_text_does_not_panic` | |

### The same computer

A program running as the listener can already do what the listener can, so this is about not
making it easier, and about other users of a shared machine.

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| Connecting to Orca locally | It listens on no TCP port | Measured (`home-release.json`, `pod-sim.json`) | |
| Listening where the pages' requests fall | The https addresses, and the name rule under which such a request finds no address | Measured (`ipc-at-close.txt`, `ipc-at-close-listener.txt`), `every_window_uses_the_https_addresses`, `the_browser_looks_up_no_name_and_the_windows_stay_on_their_pages` | The name rule is a browser argument that Microsoft does not list. |
| Driving the window through a debugging port | No shipped build opens one | `no_shipped_window_opens_a_debugging_port_or_writes_a_net_log` | |
| Driving a music player through its debugging port | Not prevented, and made easier by Orca. A player that Orca started listens on a fixed port of the loopback address (TIDAL 43121, Spotify 43122) for as long as it runs, and the port asks for no password. Another machine cannot reach it. Orca itself checks that the port's browser names the player and that the page is the player's own before it sends one of its six scripts, and reads back only whether a load or a press worked, the player's volume and, for a track, its id, title, artists, album, length, ISRC and cover. Each such row is checked like any other provider data before it is used (`crates/catalog/src/page.rs`). | Read (`crates/players/src/attach`), measured (`live attached`, `live load`, `live press` in `crates/players/examples/live.rs`, `live_players_catalogs` in the shell) | Any program of the same account can connect to the port and do what the player's page can do: steer playback, read what the page shows, and read what the page holds, the player's session with its service included. Such a program could already read the player's files; the port spares it the work. A program that takes the port before the player starts is noticed by the name check, and the load goes through the link. |
| Starting Orca with arguments, or handing them to the copy that runs | An argument counts only when the invitation grammar accepts the whole of it as an `orca:` link, and then it is put into the code field and nothing more. No other argument means anything: a release build reads no switch. The hand-over is a window message that any program of the same account can send, and what arrives goes through the same filter. | `only_a_whole_invitation_link_counts_among_the_arguments`, measured (docs/evidence/links/open-link.txt, steps 2 and 3) | The plugin still takes an older form of the message, in which `\|` separates the arguments, so an argument with that character arrives in pieces. The pieces go through the filter one by one. Another program can also put a link in the field again and again, or bring the window to the front. |
| Choosing an entry of the tray menu from another program | Not prevented. A program of the same account can post the tray icon's window the click and the command, which is how `scripts/probes/tray-menu.ps1` works. It reaches what the menu offers and no more: play, pause, resync, the window with the question before a Pod is ended, and quitting, which in a Pod asks first. | Measured (docs/evidence/e2e/README.md, "The tray icons") | Such a program can pause the Pod, make a guest leave it, end the Pod of a host who is alone, or quit Orca outside a Pod, all without a question. |
| Reading an invitation off the clipboard | Not prevented. Copying puts the code or link where every program can read it, and clipboard history keeps it. | | Approval starts on for codes and links. Both can admit a guest immediately if it is off. |
| Reading Orca's files | Orca's folder under `%LOCALAPPDATA%` holds three things. The WebView's profile, with the display name, a color, the chosen player and whether the queue is hidden. One match file per service: for each track that was found in that service, its recording code, its title and artists in a simplified spelling with its length, and the service's id for it, at most 20,000 entries. And a one-word note while a load holds a player muted. Since 1.2.0 also `avatar.webp` (the picture the listener chose, a WebP of at most 32 KiB, checked by its header and size when written and when read) and `avatar.json` (which service it came from). The command `avatar_clear` removes both (`clearing_removes_both_files_and_is_fine_twice` in `crates/app/src/avatar.rs`: Tested on a scratch folder). Nothing sends them anywhere. No secret is stored today. An entry of a match file with an id of the wrong form is dropped when the file is read. | `the_cache_file_holds_keys_and_ids_and_survives_a_restart`, `a_damaged_cache_file_is_ignored`. The rest is read. | The match files say what was queued here, and nothing in the app clears them. Orca sets no access rights, so the folder has what `%LOCALAPPDATA%` hands down. Read on the development machine with `icacls`: the listener's account, the system, administrators, and one local group with read access that is no part of Windows' defaults and came down from a folder above. |
| Reading secrets from output | Codes and secrets print as `Code(..)`. Orca writes no log file. | `no_error_or_debug_output_carries_a_secret` | |
| The diagnostics export | Made only on request, into the clipboard. Numbers and states only: no name, no title, no id, no address, and no track length. | Read (`apps/desktop/src/pod/SyncPanel.svelte`) | |

### Text someone hands the listener

| Threat | What answers it | Held by | Left open |
| --- | --- | --- | --- |
| A code or link built to do something | The join field parses with a fixed grammar, at most 300 characters, and contacts nobody until the listener presses Join | `the_join_field_takes_every_form`, `the_join_field_refuses_everything_else`, `tickets_refuse_damaged_bytes`, `tickets_refuse_bad_text` | |
| An `orca://` link clicked somewhere, on a web page or in a chat | The installer registers the scheme for the account, and a release program without installer registers itself when it starts, under the person's own `Software\Classes\orca` (decision 0010). Windows starts Orca with the address as one quoted argument, and the address goes through the grammar above, 300 characters at most. A link that passes is put into the code field and nobody is contacted until Join is pressed. In a Pod the window asks first, and Cancel keeps the Pod. The address is not written to any log. | `only_a_whole_invitation_link_counts_among_the_arguments`, `the_installer_registers_the_orca_scheme_and_no_other`, measured in a debug build (docs/evidence/links) | A page can make the window come up and fill the field with a link of its choosing, as often as the browser lets it. A link leads to whoever made it, so pressing Join on a stranger's link joins the stranger's Pod, and that host then learns what any host learns: the name, the service and the address (see "The other member of the Pod"). No link was clicked in a real browser or chat program. |
| A link or a file dropped on a window | The guard: the window stays on its page | `a_window_stays_on_the_pages_that_came_with_its_build`, and the four ways measured above | A drop itself was not tried. |
| The invitation page on `orca.watchthelight.org` hands a ticket to Orca | The ticket is in the address fragment, which a browser does not send. The page is three static files from this repository, loads nothing from elsewhere, sends nothing, and its policy allows only its own script, style sheet and mark. What it hands over goes through the link grammar like any other link, and Join still has to be pressed. | `services/invite-page`, decision 0010. Nothing measured: the page is not on the host | Whoever controls the host or the DNS record can serve another page, which could send the fragment away or hand over a ticket of its own. A browser extension can read the fragment as well. The host name in a pasted link is not checked, so a look-alike host works the same way. |

### The supply chain

| Threat | Today | Left open |
| --- | --- | --- |
| A dependency with a known flaw | Both lock files are committed. `cargo deny check` and `pnpm audit` run on every push and every Monday (`.github/workflows/audit.yml`), and GitHub's dependency alerts are on. `deny.toml` also rules out OpenSSL, native-tls and a second set of cryptographic primitives, the two port mapping crates, and any crate that does not come from crates.io. | One advisory is set aside by its id: chrono is no longer maintained and comes in through iroh (`RUSTSEC-2026-0543`). Only what is built for Windows is audited. |
| More of a library than needed | iroh without default features and without its port mapper. One Tauri plugin, the project's own for a single running copy, read in its source. `unsafe` is forbidden in every crate but the players crate, which allows it in the one module that calls Windows. | The reading of the crates that agents wrote is not finished. |
| A runtime update that changes behavior | The WebView2 runtime updates itself. The browser arguments and the page addresses were measured on one version. | Measure again with the probes before a release (#21). |
| A build that was tampered with | Releases are built by GitHub Actions from a tag, with no cache, from the two lock files. The actions are named by commit. What the build fetches is held to a hash, or to a version for the compiler and Node (docs/RELEASING.md). The files come with SHA-256 sums, and a second machine installs and starts the build before a draft exists. The installer downloads nothing. | No release exists yet. The builds are unsigned until a certificate exists (#7), so the sums and the attestation are all a listener can check. The step that attests the files has not run. The action pins are moved on by hand. |
| A secret in the repository | The pre-commit gate and GitHub's push protection scan for them | |
| A false update | "Check for updates" asks only at the listener's press, follows redirects to GitHub's hosts only, over https, takes only a higher version, and installs a program only with the update key's signature over its bytes, its name and its version (`crates/update`). The key is a secret of the `signing` environment and is given to the release build alone. | Whoever holds the key and can publish a release on the repository can replace the program at a listener's press. The Authenticode signature is not checked at update time. A lost key ends updates. Nothing tells a listener of a fix: Orca asks only when asked. |

## Not built, so not covered

- A finished sign-in to a music service. Settings starts one since 2026-12-12: the shell opens
  the service's sign-in page in the listener's browser and listens on the loopback address
  (port 43117 for Spotify, 43118 for TIDAL) for one answer with this sign-in's `state` value,
  for three minutes at most or until the listener cancels. On a real window the listener was
  seen to open and to be gone after a cancel. What has not happened yet is a sign-in that came
  back, so the trade of the code for tokens and the entry in the Windows Credential Manager
  are covered by the tests in `crates/catalog` only.
- The https invitation page (#6).
- A setting for relays and for relay-only links. (A relay that was left out is named in the
  sync panel since 2026-12-12.)

## Open, in order of weight

1. The WebView2 runtime's connection to `substrate.office.com`. Orca cannot stop it and does not
   know what it carries (#21). The runtime's request for an account token at its start belongs
   with it, and so does the one window that stood still for twelve minutes (#25).
2. Every Pod between two networks depends on servers of the iroh project, which also see who
   connects to whom and from where (#22).
3. Turning off approval lets anyone with a valid code or link in. On a listed Pod this
   includes anyone who can see the listing. A name proves nothing.
4. Whoever knows a code can answer the door in the host's place. Only comparing the match
   number shows it.
5. The relay and the lookup service can burn codes.
6. Each member learns the other's address.
7. Nothing was tested between two machines: the firewall, real routers, a network that blocks
   UDP.
8. No signed build is released (#7), and no update between two published versions has been
   tried. One unmaintained crate, chrono, stays in the tree
   through iroh.
9. Orca passes the browser four arguments of its own and Microsoft lists one of them. A runtime
   update can undo the others without notice. Microsoft also documents crash dumps and
   "required data" that these runs did not see (#21).
10. A page that opens a WebRTC connection was not tried (#24).
11. The match files keep what was queued until the listener clears them in the settings.
    Nothing clears them by itself.
12. What a guest does with a rule-breaking frame from the host is read, not tested.
13. An `orca://` link was tried by starting Orca with the address. No link was clicked in a
    browser or a chat program, and the registration the installer writes was tried on a build
    machine of the release workflow only.
