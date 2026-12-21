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
leads to a profile, a playlist or nothing is answered as "does not lead to a track". Passed live
on 2026-12-17 with a real code: the share box of a public track page, with "Shorten link" ticked,
gave `on.soundcloud.com/hA3DNScLQbAOKBJBFT`; the code `.hA3DNScLQbAOKBJBFT` loaded the track it
belongs to (Tanin Jazz by Horuko_) through the hidden frame, and the same link pasted into Add
tracks of a running Orca found that track and played it. A made-up code fails as it should.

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

## Live run, 2026-12-17

Run on the owner's word ("Do the SoundCloud check yourself too") in the Hyper-V test machine
`orca-test` (Windows 11, Edge), never on the owner's computer: the debug build of the native
program (`cargo build -p orca-native`) and `crates/players/examples/live.rs`, with the real
scripts of the private Orca-attach repository (branch `soundcloud-live`), SoundCloud signed out.
The machine's master volume was muted first (the machine has no speakers to the owner). SoundCloud's
own volume could not be set to 0 beforehand: its player bar, and so its volume slider, does not
exist until a track is shown, and the first press on it took nothing; the load script mutes the
page's own speaker button for as long as it runs, as 0023 does. Pictures taken inside the machine
were looked at one by one.

What the run found, and what changed (the page, signed out):

- A button pressed by a script (a dispatched click) opens SoundCloud's "Create an account or
  sign in" box instead of playing. A press through the browser's own input
  (`Input.dispatchMouseEvent` on the port, `cdp.rs` `press_at`) plays. The scripts now say where
  a button is (`{"ok": false, "press": [x, y]}`) and `attach::ask` presses it and asks again, up
  to eight times. These are the same play, volume and timeline controls 0011 names, pressed by
  an input event of the browser's instead of a click made by a script; nothing more is read
  through the port. The owner is asked to confirm that reading of 0011.
- The first play of a track the window has not played in this run (a bar that shows the track of
  the last run is one) may open that box too; the script closes it by a press and tries the
  track's own button and then the bar's, at most six times.
- The slider of the volume takes a script's press only now and then, and a press on the very end
  of its box not at all. It now takes presses through the browser's input after the pointer has
  come onto the control (`move_to`); the page mutes itself at 0, which the script no longer reads
  as a mute that is Orca's.
- `fit` and `elide` in `crates/ui/src/text.rs` ran past the end of their list of cut points when
  a title of which all but the last letter fitted was cut: the native program ended with a panic
  (found in a Pod, with a guest who had a 19 letter title). Fixed, with a test that fails
  without the fix.

Per item, as observed:

| Item | Status | Observed |
|---|---|---|
| Orca opens SoundCloud's own window, signed out, profile `soundcloud`, port 43126 | Passed live | "Open SoundCloud" on Home; the window opened behind Orca, page answered on the port. |
| Search a common query | Passed live | "piano jazz", "lofi" and "ambient" through `live search`; "piano jazz" through Add tracks of the native program (10 rows with cover, title, artist, length). |
| Add a found track | Passed live | Two rows added to a Pod's queue by their Add buttons; the queue showed them with their length. |
| Load | Passed live after the fixes above | Failed before them ("the page did not play the track"). After: 0.7 to 4 s from the track's own page; 49 to 66 s when an advertisement came first. |
| Play, pause | Passed live | Orca's Play and Pause buttons and `live play` / `live pause`; the page's own bar followed. |
| Seek to 1:00 | Passed live | A click on Orca's position bar at 11.2 percent: Orca and the page's bar both read 1:00; `live seek 60000` read back 60000 ms. |
| Next track | Passed live | Orca's Next loaded and started the next queued track; Orca and the page agreed within 90 ms drift. |
| Pasted full track link | Passed live | `https://soundcloud.com/jazzchillout/piano-jazz` in Add tracks found the track; added, it loaded and played. |
| Pasted `on.soundcloud.com` link | Passed live | See "Share links are followed". |
| Hidden search page does not move the visible player | Passed live | A search while a track played: the page stayed on the track, its time kept running (3 s to 6 s) and the five rows came back. The window stayed at the page where it was. |
| Window minimized | Passed live | Minimized through the port; a load, a play and an observe still worked and the time ran. It opens behind Orca, which covers it, and is not minimized by Orca itself. |
| Orca restart keeps the profile folder | Passed live for the folder | A marker file in `%LOCALAPPDATA%\org.watchthelight.orca\soundcloud` and the cookie file were still there after `live restart` (1707 files before, 1725 after), and the bar showed the last track again. |
| A signed-in window kept over a restart | Not tested | No SoundCloud account was available; only the folder is shown. |
| Audio advertisement on the free tier | Passed live | An advertisement came before a track five times in about 25 loads, never between loads made in quick succession on a window that had just played one (30 seconds, the bar shows 0:30 for a track of 8:53, with the page's "Ad" box beside the track). The script reads it by the bar's length differing from the track's, and Orca shows "Playing an ad" and "Waiting for your ad to finish" in the Pod, waits it out silent and then holds the track at its place. |
| Volume | Passed live after the fix | Failed before it (the slider stayed at 0.04 whatever was asked). After: 1 reads 1.0, 0 reads 0.0, 0.4 reads 0.44 (the page's own steps). |
| Two copies in a Pod, one Simulated and one SoundCloud | Passed live | SoundCloud host, simulated guest: a found track (id `326883565.jazzchillout:piano-jazz`, the catalog's own `<number>.<address>` form) played on the SoundCloud side and the guest said "Track unavailable on Simulated player". Simulated host, SoundCloud guest: a track the guest added was started by the Pod on the SoundCloud side, advertisement waited out, and the host showed "Waiting for an ad to finish for Cleo". A made-up simulated title is "Track unavailable on SoundCloud". The wire frames were not read, so the id is shown by the catalog rows and by the track loading, not by a capture. |
| Chrome instead of Edge | Not tested | |
| A Pod between SoundCloud and another real service | Not tested | Only the simulated player was the other side. |

## Status

Updated 2026-12-17 after the live run, for whoever takes this over.

Done: the provider entry, links (including share links by a frame nobody sees), catalog rows
with the number and address together, matching and preview rule, the player's name, mark and
colour, listing service entry, tests, the placeholders in the public repository, the real
scripts in the private Orca-attach repository (branch `soundcloud-live`, which holds the fixes of
the live run on top of `soundcloud`), the live run above and its fixes.

Next: the end-to-end Pod script for SoundCloud (a copy of `scripts/e2e/qobuz-pod.mjs` with
`--host-player soundcloud`), the lab states for the player list, and taking the network records
again for `i1.sndcdn.com`.

Still to try live: a signed-in window over an Orca restart, Chrome instead of Edge, a Pod with
a second real service, a Go+ account (no advertisement, full tracks), and the owner's word on
the browser-input presses named above.
