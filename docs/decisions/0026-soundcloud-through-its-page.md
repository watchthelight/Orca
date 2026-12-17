<!-- <wtl> project: orca | file: docs/decisions/0026-soundcloud-through-its-page.md | author: watchthelight </wtl> -->
# 0026: SoundCloud through its web player, in an Edge window of Orca's

Status: accepted on 2026-12-17 and carried out the same day, on branch `v3-soundcloud`, for
Orca 3.0.0. On the owner's word of 2026-12-16, repeated on 2026-12-17:

> "SoundCloud as a Pod service, attached to its web player like the others (no API)."

This is a new use of the debugging port, which CLAUDE.md allows only on his word and with a
record like this one first. It is the sixth player, and the third that is a web page after
YouTube Music (docs/decisions/0020-youtube-music-through-its-page.md) and Apple Music
(docs/decisions/0023-apple-music-through-its-page.md). It builds on 0007 (the attach), 0009 (the
player's own catalog) and 0011 (the player's own controls), and does for SoundCloud's page what
they did for the other players' pages. There is no SoundCloud API in it: Orca holds no client
id, no key and no sign-in of its own, and sends SoundCloud nothing itself.

## What it is

SoundCloud's web player (soundcloud.com) opens in Microsoft Edge in app mode, or else Google
Chrome, with a browser profile of Orca's own and a debugging port on the loopback address
(43126). `orca_players::WebPlayer` is the one player for every page of this kind, so
SoundCloud adds a provider entry, a Target (port, page address, three scripts) and a name, and
no new player code. Three closed scripts ask the page what the listener's own clicks ask it
(`crates/players/src/attach/soundcloud*.js`, placeholders in the public repository, the real
ones in the private Orca-attach repository, branch `soundcloud`):

| Script | What it does |
|---|---|
| `soundcloud.js` | loads one exact track, held paused at a place |
| `soundcloud-catalog.js` | searches the catalog; reads one track's details by number or by address |
| `soundcloud-control.js` | play, pause, seek, volume, mute, and what the player shows |

## Own profile, kept sign-in

The window runs with `--user-data-dir=%LOCALAPPDATA%\org.watchthelight.orca\soundcloud`, a
folder of its own beside Orca's data, never shared with YouTube Music's or Apple Music's.
SoundCloud plays without an account (some tracks play as a snippet, see below), and a listener
may sign in in that window for Go+ and their own likes. That sign-in lives in the profile as the
browser stores it and the profile is kept across restarts and updates, as Apple Music's is. Orca
closes that window only through the browser's own `Browser.close` on the port, never by program
name or by force (the owner's own Edge shares `msedge.exe`), and never by the mixer.

## What Orca does through the page

The same three things as the other pages, and the same controls:

1. Load an exact track. The page's own player is told to play the track's page as a click on it
   would: the script goes to the track's own address inside the page, lets the player take it,
   plays it with the page's volume at 0 until its first moment has played, pauses it, moves it
   to the wanted place and puts the volume back (as 0023 does). Nothing is heard on the way.
2. Search the catalog. The script lets the page search as its own search field does, through the
   page's own route, and reads the answer the page itself received for it: title, uploader and
   credited artist, length, ISRC when the uploader gave one, cover address, the track's number
   and its address. It reads nothing of the listener. The window shows the search page of the
   page's own route while this runs (and the track's page after a load), as it would after the
   listener's own click; what plays goes on playing, as the page's player bar stays.
3. Read one track's details, by number or by address: the page of one track holds the same
   fields the search returns (the sound's own record, which the page's server writes into the
   page).
4. Play, pause, seek, volume and mute, by the page's own play button, timeline, volume slider
   and speaker button, so the page's own controls follow. The mute is SoundCloud's own, read
   back from the page.

## What is never read

No cookie, no token, no account detail, no client id of the page's, no library, no likes, no
listening history, no message, no comment. The scripts return whether a request worked, the
volume, the mute, and for a track its number, address, title, artists, length, position, ISRC
and cover address. Orca adds no header and no request of its own to SoundCloud; the page asks
its own service, as for its own search field. No audio is captured, sent or stored.

## A page that is hidden

A browser holds back the sound of a page that is hidden and has never played. As 0023 has it,
the connection that loads a track, presses play or seeks first asks the browser to treat the
page as one on show for as long as the connection lasts (`Emulation.setFocusEmulationEnabled`,
`crates/players/src/attach/cdp.rs`). Nothing is read by it and nothing on screen changes. The
window also opens behind Orca, and starts with `--autoplay-policy=no-user-gesture-required` like
the other two pages.

## Links and track ids

A SoundCloud track has three forms of id inside Orca, all of them accepted by `valid_track_id`
and by the protocol's id alphabet (letters, digits, `_`, `-`, `:` and `.`, at most 64 bytes),
so no frame changes:

- the number, 1 to 12 digits without a leading 0 (the one the page's record carries, for
  example 2302601423). This is what the catalog answers with and what two sides of a Pod
  share. A row of the catalog always has one.
- the address, written `<user>:<track>` in lower case (`forss:flickermood`). A pasted link
  names a track only by its address, and the address has to fit in 64 bytes, so a track with a
  very long address cannot be added by link (it can by search). The page's script follows the
  address to the track's own page and answers the number; the catalog accepts the one row it
  answers for such a question.
- `.<code>`, the code of an `on.soundcloud.com` share link.

SoundCloud has no page that answers a bare number without an API key, and Orca holds none. So
the page's script keeps, in the window's own storage (`orca.sc.tracks`, number to address, at
most 600), the tracks the window has seen: every track in an answer the page received for its
own requests, and every track page the script fetched. A number a Pod brings that this window
has never seen cannot be loaded by number; the lookup then finds the same recording by its
code, or by its title and artist, as for any other service, and says so when it cannot.

`parse_track_link` reads `soundcloud.com`, `www.` and `m.soundcloud.com` links of the form
`/<user>/<track>` (with a query such as `utm_source`, a fragment or a trailing slash) and
`on.soundcloud.com/<code>`. It refuses a profile, `sets`, `likes`, `reposts`, `tracks` and the
other pages of a listener, a private link (`/<user>/<track>/s-...`), and the places of the
site. Hosts are matched exactly: `soundcloud.com.evil.example` is no link.

On 2026-12-17 `fetch` from a SoundCloud page to `on.soundcloud.com` failed (the answer has no
cross-origin allowance, so a page's script cannot follow it). A share code therefore parses and
is kept, and the page's script answers that it cannot follow it from inside the page: the item
stays one the listener names by hand (the lookup falls back as it does when no catalog
answers). Following it needs Orca itself to ask the browser to open the short link in the
window, which is a different use of the port from the three here. It is not done; it is the
owner's decision (below).

## Matching to other services (crates/players matching, crates/catalog)

Matching is by recording and not by words alone. The catalog rows carry the ISRC when the
uploader gave one (`publisher_metadata.isrc`, set mostly on label releases, absent on most
user uploads). The resolver's steps are the same as for every service: the Pod's own id, an
earlier verified match, then a search of SoundCloud by title and artist, scored with the
recording's ISRC when both sides have one and else by normalized title, artists and length.
SoundCloud has no search by code, so `by_isrc` asks nothing and the title and artist search
carries the lookup. A row gives its artists as the credited artist (`publisher_metadata.artist`)
first and the uploader second, since a user upload often names the artist in the title.

A SoundCloud snippet (a track the listener's plan only previews, 30 seconds) is read by the
same rule as a Spotify preview (`Verdict::Preview`). A track the page lists with no means to
play it (blocked in the listener's country, or not streamable) is left out of the rows.

## Names and marks

"SoundCloud" is a trademark of SoundCloud Global Limited and Co. KG. Orca uses the name in text
to say which service a listener is on. The mark in the player list is drawn for Orca, five
bars of a waveform cut out of a disc, in one quiet colour like the others; it is not
SoundCloud's logo and uses none of it. Covers come from `i1.sndcdn.com`, which joins the hosts
covers are fetched from (`ARTWORK_HOSTS`), so the network records under docs/evidence/network
have to be taken again before a release.

## Compatibility

`ProviderKind::SoundCloud` is `soundcloud` on the wire. A peer older than 3.0 reads it as `Other`
and finds the track by its text, as it does for any provider it does not know. The listing
service (`services/reports`) accepts `soundcloud` as the service of a listed Pod.

## What a simulation covers, and what only a live run does

Passed simulation: the arguments that open the window (own profile, port, no private mode),
the id and link forms, the catalog row conversion and its checks, the preview rule, the
interface (name, mark, colour in every theme, player select, Home, Pod rows, who-has marks),
the accounts and listing entries. The page itself was read in a headless browser on 2026-12-17
without signing in and without playing: the sound's record in the page, the search through
the page's own route and the answer it received, the mute and the control elements.

Not covered: advertisements. A listener without the plan hears audio advertisements between
tracks on SoundCloud's page. The scripts do not detect them (the page's element for one was not
seen, since nothing may be played), so Orca does not say "Playing an ad" for SoundCloud, and a
Pod may start a little apart behind one. The owner's live run decides whether they need the
treatment 0020 gave YouTube Music's.

Not tested: loading and playing a track, seek, volume set, the hidden-window start, a signed-in
window, Chrome instead of Edge, and a Pod between SoundCloud and another service. They need a
run that plays, which only the owner asks for (CLAUDE.md, "STOP TESTING OUT LOUD").
