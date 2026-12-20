<!-- <wtl> project: orca | file: SECURITY.md | author: watchthelight </wtl> -->
# Security

## Reporting a problem

Write to admin@watchthelight.org. Say what was observed, on which build, and how to reproduce it.
Do not open a public issue for anything that could be used against a user.

## What Orca handles

| Data | Where it lives | Leaves the machine? |
| --- | --- | --- |
| Display name, the color of the avatar, the chosen music player | the WebView's local storage, in Orca's folder under `%LOCALAPPDATA%` | the name, the color and the name of the service go to the other member of a Pod |
| Pod state: track identity (ISRC, text, the services' track ids), playhead, queue | memory of both programs | sent between the two members, encrypted |
| Invitation code and link | memory of the host, and the clipboard when the listener copies one | shared by the host on a channel the host picks |
| Which track of one service matches which of the other. For each track that was found: its recording code, its title and artists in a simplified spelling, its length in seconds and the service's track id | one file per service in Orca's folder under `%LOCALAPPDATA%`, at most 20,000 entries each. Nothing in the app clears them yet. | never |
| Sign-in tokens of a music service | the Windows Credential Manager, once the listener signs in in Settings. TIDAL's sign-in asks for the scopes `search.read` and `user.read`; `user.read` is there for the profile picture only. Spotify's asks for none. | to that service's own API only |
| The picture chosen as the listener's own, and which service it came from (`avatar.webp`, `avatar.json`) | Orca's folder under `%LOCALAPPDATA%`, at most 32 KiB, removed by the `avatar_clear` command (Tested on a scratch folder). | never from this machine by itself. When the listener takes the picture of a service, Orca asks that service for it (below). |
| Audio | never touched | never |
| Covers | fetched by each program from its own service's image host, held in memory | never sent to the other member |
| Orca's log (`logs\orca.log`, `orca.1.log`) | Orca's folder, 1 MiB each. Only Orca's own lines; invitation links, the part of an address after `#`, email addresses, IP addresses, the account name in a profile path and long tokens are taken out before a line is written (`crates/diag/src/scrub.rs`, Tested) | only when the listener presses Send in "Send logs" or in the crash window, after seeing it |
| Crash notes (`crashes\`) | Orca's folder, the newest 5: version, time, place in the code, message and stack of a panic, or the exception code, module and offset of a native fault (Tested in the test machine) | only when the listener sends it from the crash window |
| Usage counts (`usage.json`) | Orca's folder, only while the listener has switched them on. Counts only, no id (decision 0012) | at most once a day to `api.orca.watchthelight.org`, only while switched on |
| Diagnostics | in memory, bounded. Copied to the clipboard only when the listener asks: numbers and states, with no name, title, id or address | only if the listener shares it |

Orca has no accounts and no advertising, and sends nothing about its use unless the listener switches the usage counts on (docs/decisions/0012-reports-a-listener-sends.md). It collects no provider passwords and reads
no cookies, caches or tokens that belong to the Spotify or TIDAL clients.

## What it connects to

Orca's own process connects to the relays and the lookup service of the iroh project during a
Pod, to the other member, and to the catalog and image hosts of TIDAL and Spotify. At the home
screen it connects to nothing, except to `api.orca.watchthelight.org` when the listener sends logs or a crash report, once a day when they switched the usage counts on, and when a short invitation link is copied or joined with: the invitation is left there sealed under a key that only the link carries, and is deleted when it is taken or after a day (decision 0006, "Short links"). Only when the listener asks to use the picture of a signed-in
account, it makes one more request to `api.spotify.com` (`/v1/me`) or to `openapi.tidal.com`
(`/v2/users/me`, then `/v2/artists/{id}`) and fetches the file from `i.scdn.co` or
`resources.tidal.com`. It reads the picture addresses and, for TIDAL, the artist id and the
country, and no email, name or id of the person. A picture on any other host, such as the
Facebook hosts of a Spotify account linked to Facebook, is not fetched. Read, not yet measured.
Every host, its purpose and what it learns is listed in the
[threat model](docs/architecture/threat-model.md#every-destination-orca-contacts).

One connection is not Orca's and could not be stopped. The WebView2 runtime that draws the
windows is Microsoft's and comes with Windows, and it connects to `substrate.office.com` a few
seconds after a start. What it sends is not known (issue #21). The other requests that runtime
made by itself were measured and turned off. The threat model has the records.

## Rules the code follows

- No secret in git, in logs or in the shipped app. A client secret is read from the environment
  of a development run and from nowhere else. Sign-in in Settings uses PKCE, which needs none.
- Peers authenticate each other and all traffic between them is encrypted end to end, including when
  a relay carries it.
- Invitation secrets come from the operating system's random generator. A code expires after ten
  minutes, is burned by three wrong tries and can be replaced, and joining is rate limited.
  New hosts approve link and code joins by default. Turning off "Ask before letting anyone in"
  admits anyone with a valid invitation automatically. For a listed Pod, anyone who can
  see the listing can get that invitation. Turn approval back on to check future joins.
- Every message has a size limit and a schema. Anything else closes the connection.
- Text from a peer or a music service is drawn as text. It never reaches `innerHTML`, a URL or a
  shell command.
- The interface runs under a restrictive content security policy, each window gets only the
  commands its own screens need, and a window cannot be sent to another site. The browser under
  the pages is started with a rule under which no name finds an address, so a request that got
  past the policy would reach nobody.
- Orca listens on no TCP port. During a Pod it holds UDP sockets for the encrypted link, and the
  endpoint behind them admits the invited guest and nobody else. At the home screen it holds no
  socket at all.
- Orca never changes router or firewall settings. The transport library's port mapper is compiled
  out.
- The join field takes a code or a link by a fixed grammar and contacts nobody until Join is
  pressed. An `orca://` link that is opened outside Orca goes through the same grammar and is
  only put into that field. In a Pod, Orca asks before the Pod is left. Nothing else Orca is
  started with means anything to it.
- One copy of Orca runs at a time. A second start hands its arguments to the first through a
  window message and ends. Any program of the same account can send that message, and it gets
  nothing from it that starting Orca with arguments would not give.

## Builds

No build has been released yet. GitHub Actions builds a release from a version tag
(docs/RELEASING.md): an installer for one account that downloads nothing, the program by itself,
the license notices and their SHA-256 sums. A second machine installs the build, starts it and
uninstalls it before a release draft is made, and only the owner publishes a draft. The workflow
can sign the programs through Azure Artifact Signing once the owner switches that on
(docs/RELEASING.md, #7). It is switched on since 2026-12-12 and one trial build is signed. No
signed build has been released. An unsigned build says so in its release
notes: Windows SmartScreen warns on first run. No token or repository credential is compiled
into the app. Orca updates itself only at a press of "Check for updates" in its settings, from
its release page, and installs a program only with the signature of its update key
(docs/decisions/0008-updates-on-request.md).

The crates and the npm packages are checked against the advisory databases on every push and
every Monday (`.github/workflows/audit.yml`, `deny.toml`).

## Threat model

[docs/architecture/threat-model.md](docs/architecture/threat-model.md) says what is worth
protecting, who could attack, what was measured on the network, what answers each threat and what
is left open.
