<!-- <wtl> project: orca | file: docs/decisions/0026-soundcloud-through-its-page.md | author: watchthelight </wtl> -->
# 0026: SoundCloud through its web player, in an Edge window of Orca's

Status: accepted on 2026-12-17 and carried out the same day, on branch `v3-soundcloud`, for
Orca 3.0.0. On the owner's word of 2026-12-16, repeated on 2026-12-17:

> "SoundCloud as a Pod service, attached to its web player like the others (no API)."

Then, on 2026-12-17, to settle the open choices of this record:

> "SoundCloud make the best decision for user easement."

and, about the windows it may use:

> "It can use any sort of debugging window for soundcloud it needs, as long as once someone is
> logged in, they stay logged in."

This is a new use of the debugging port, which CLAUDE.md allows only on his word and with a
record like this one first. These words are the owner's approval of this record and of the
choices below that make the player easiest for the listener. It is the sixth player, and the
third that is a web page after YouTube Music
(docs/decisions/0020-youtube-music-through-its-page.md) and Apple Music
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
may sign in in that window for Go+ and their own likes. On the owner's word that someone who is
logged in stays logged in, that profile is kept for good: it is never a temporary or private
profile, Orca never clears its storage (no code removes it, and "Clear matches" removes the
match files only), and it is the same folder on every start of Orca, restart of the player,
recovery of the window and update (an update replaces `Orca.exe` and leaves the folder). The
sign-in lives in the profile as the browser stores it; Orca never reads it. Orca closes that
window only through the browser's own `Browser.close` on the port, never by program name or
by force (the owner's own Edge shares `msedge.exe`), and never by the mixer, so the browser
writes what it keeps before it ends. The restart path closes that browser and starts it again
with the same arguments, so the same folder. Tests:
`soundcloud_opens_as_an_app_in_a_profile_that_is_kept` (no private, guest or temporary
profile, a folder of its own) and `clearing_matches_leaves_the_kept_browser_profiles_alone`
(the profile folder survives, and its path is fixed and outside the temporary folder).

Any page the scripts need beside the player lives in that same profile, and on the same port:
the owner allows any sort of debugging window for SoundCloud that is needed. This record uses
two, and both are frames inside the player's own page, not windows: see below.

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

A SoundCloud track has four forms of id inside Orca, all accepted by `valid_track_id` and by
the protocol's id alphabet (letters, digits, `_`, `-`, `:` and `.`, at most 64 bytes), so no
frame changes:

- the number SoundCloud gives it, 1 to 12 digits without a leading 0 (2302601423);
- its address, `<user>:<track>` in lower case (`forss:flickermood`), which is all a pasted link
  tells; the page's script follows it to the track's own page;
- both together, `<number>.<address>` (`293.forss:flickermood`). This is what the catalog
  answers with whenever it fits 64 bytes;
- `.<code>`, the code of an `on.soundcloud.com` share link.

`parse_track_link` reads `soundcloud.com`, `www.` and `m.soundcloud.com` links of the form
`/<user>/<track>` (with a query such as `utm_source`, a fragment or a trailing slash) and
`on.soundcloud.com/<code>`. It refuses a profile, `sets`, `likes`, `reposts`, `tracks` and the
other pages of a listener, a private link (`/<user>/<track>/s-...`), and the places of the
site. Hosts are matched exactly: `soundcloud.com.evil.example` is no link.

### Share links are followed

The page's own player resolves `on.soundcloud.com` links, and a page script cannot follow one
with `fetch` (checked on 2026-12-17: the request fails, the answer has no cross-origin
allowance). So the script opens the link in a frame nobody sees, inside SoundCloud's own page,
and reads the address the frame ends on once it is on soundcloud.com's own origin; the frame is
taken away at once. Only that address is read: no cookie, token or account detail. A link that
leads to a profile, a playlist or nothing is answered as "does not lead to a track". Not yet seen
with a live share code (none could be found without a SoundCloud app); the frame mechanism up to
the hand-over of origin was checked with an ordinary track address, and a made-up code fails
as it should.

### Why the number and the address travel together

A number alone cannot be turned into a page without an API key, which Orca does not hold. A
peer whose window has never seen the track could not load a number it was handed. So the id
the catalog gives carries both: any side that receives `293.forss:flickermood` loads the track
from the address and checks it by the number, with no lookup and no protocol change, and
without a version bump. SoundCloud itself is new in 3.0, so no older peer reads a SoundCloud id
as anything but an unknown service (found by its text); an id of two parts changes nothing for
them. When the pair does not fit in 64 bytes, the id is the number alone. The window also
keeps, in its own storage, the numbers it has seen (`orca.sc.tracks`, at most 600), so a
number alone still loads where it was seen.

### The 64 byte limit stays

The limit is the protocol's (`MAX_REF_BYTES`, checked in every frame by every version). A
SoundCloud id of more than 64 bytes would make an older peer refuse the whole frame, so the
limit is not lifted. What it costs: a track whose address is longer than 64 bytes cannot be
added by pasting its link, and its catalog id is the number alone. It can still be found by
search. A new protocol minor with a longer id for SoundCloud alone is possible later if this
turns out to matter.

### Searches are made out of sight

The searches (and the lookups of a track page) are made in a second page of SoundCloud's own
site: a frame of the player's page that nobody sees (1 pixel, kept off the edge, created once
and reused), in the same profile. The player's own page is not moved: what plays goes on, and
the view of the window stays where the listener left it. The frame uses the page's own search
route and its answer is read as before (headless, the search left the page at its address).
A second copy of SoundCloud's app beside the player might make SoundCloud tell the player's tab
about it (the site coordinates tabs through their storage); that was not seen and is for the
live run. Loading a track still goes to the track's page in the player's own view, as a click
would.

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

Not tested: loading and playing a track, seek, volume set, the hidden-window start, a share link
with a real code, the hidden frame beside a playing player, a signed-in window kept over a restart
(only the folder is tested), Chrome instead of Edge, and a Pod between SoundCloud and another service. They need a
run that plays, which only the owner asks for (CLAUDE.md, "STOP TESTING OUT LOUD").

## Status

Updated 2026-12-17, for whoever takes this over.

Done: the provider entry, links (including share links by a frame nobody sees), catalog rows
with the number and address together, matching and preview rule, the player's name, mark and
colour, listing service entry, tests, the placeholders in the public repository, and the real
scripts in the private Orca-attach repository (branch `soundcloud`). Searches run in a hidden
frame of SoundCloud's own page, in the kept profile.

Next: the end-to-end Pod script for SoundCloud (a copy of `scripts/e2e/qobuz-pod.mjs` with
`--host-player soundcloud`), the lab states for the player list, and taking the network records
again for `i1.sndcdn.com`.

Needs a live run (plays, so only the owner asks for it): load, pause and seek of a track, the
volume slider and the timeline against a real player bar, the hidden-window start, a share link
with a real code, the hidden frame beside a playing player, advertisements, a signed-in window
over an Orca restart, and a Pod with another service.
