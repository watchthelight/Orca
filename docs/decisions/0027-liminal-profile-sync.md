<!-- <wtl> project: orca | file: docs/decisions/0027-liminal-profile-sync.md | author: watchthelight </wtl> -->
# 0027: Liminal profile sync

Status: accepted by the owner on 2026-12-17 (his answers are under "How sign-in works"), on
branch `v3-liminal` for Orca 3.0.0. Phase 1 (public profiles) and phase 2 (Liminal's own
window) are built. The owner's words of 2026-12-16, repeated 2026-12-17:

> "Liminal sync: use github.com/kalil0321/reverse-api-engineer, driven by browser control, to
> reverse liminaldid.com so profile pictures, nicknames and who's fronting sync into Orca,
> connected in Settings. Fail quietly if Liminal changes."

Liminal is a tracker for plural and dissociative systems. What its pages and data calls look
like is in docs/research/liminal-api.md. Nothing there is published by Liminal as an interface.

## Signed-in source isolation (2026-12-18)

The public username does not identify the account in the separate window.
Orca leaves the signed-in snapshot's username empty. It can follow that
window without a public URL, only when the listener turns on sharing for
that source. Public consent does not authorize private sharing. A public
address entered while signed in switches back to the public reader.
Disconnect stops both readers. Liminal's own sign-in stays in its window.

Window consent lasts in memory while the reader sees a continuous set
of members. Loss of the window, a failed refresh or a new set with no
member ids in common ends it. This checks continuity of the membership
only. Orca does not ask for an account identifier. The older shared
preference is cleared on startup when window sync was enabled.

The window refreshes the member pages it observed, in offset order, and
the open front log if the page asked for it. It waits for the page's
requests to settle. A changed request set, missing page, duplicate id,
empty membership or failed read produces no signed-in snapshot. A member
flag or an open front entry counts. Deleted or unknown members do not.
Only the public snapshot goes through the disk cache. Public failures
mark that snapshot as cached. Checking for a closed window has its own
timer and cannot shorten the public polling interval.

## Sign-in audit (3.1.7, open)

Edge needs `Page.enable` before it will run the reader registered by
`Page.addScriptToEvaluateOnNewDocument`. The reader still asks for only
the members and the current front. A timeout loading the reader now
counts as a failed window read.

Only a public profile uses the avatar file described below. A signed-in
picture, including a merged one, stays in memory with its window session.
The Pod and Friends use that picture until sharing stops. A new session
cannot accept a late picture from an earlier one. Friends sends the display
name with the profile and leaves it out of local preferences.

## The tool

reverse-api-engineer was read (MIT license) and not run: every way to run it needs a language
model credential or the owner's real browser session, and the owner's rule is that no credential
is fetched or used for this. The interface was read by hand instead, from the two public test
profiles, 8 requests. The tool stays a candidate for a later session where the owner provides a
key on purpose. Orca itself contains none of it and needs none of it at run time: the program
asks the site's data service the same four questions the public profile page asks.

## What Orca reads

From the profile the listener names, with no sign-in:

- the system's name, and which members are public: each one's name, nicknames (Liminal's "aka"),
  color and picture address;
- whether the system shares who is fronting, and who: the member ids, in the site's order, those
  fronting before those near the front.

It does not read biographies, descriptions, pronouns, moods, notes, tags, custom fields, groups,
a member's history, or anything of a member that is not public. A system that is not public, or
a member that is not public, is not returned by the site and so is never seen.

How often: four calls when a profile is connected and every six hours after; one call (who is
fronting) every five minutes; after a failure a wait of ten minutes, doubled up to an hour. The
pages of the site are fetched once to learn where its data service is and the publishable key
the page sends (see below), and again only when the service refuses the key. A picture is
fetched once, when the member who is fronting changes.

The key is not a secret: the site sends it to every browser. It is still not written into
Orca's source. Orca reads it from the site's front page and script when it first needs it, keeps
it in the data folder (`liminal/service.json`) and looks for it again if the service refuses it.

## What Orca stores

In the data folder, in `liminal/`: the service address and key just described, and
`snapshot.json`, the last good picture of the system (system name, public members with names,
nicknames, colors and picture addresses, who is fronting). In Orca's settings: the profile's
user name and whether the fronting member stands for the listener. The picture of the fronting
member goes through the same step as every other picture of Orca (shrunk to a small WebP,
`avatar.webp` with the note `{"source": "liminal"}`), so it is the one place a picture lives.
Disconnecting removes `liminal/snapshot.json`, the user name and the setting, and the kept
picture if it came from Liminal. Nothing is stored in the Windows Credential Manager, because
there is no secret.

Pictures are fetched only over https from `liminaldid.com` and its subdomains, `pluralkit.me`
and `pluralspace.app` (where members imported from those services keep theirs), at most 2 MB,
without redirects. Any other host is refused.

## What goes to the Pod

On 2026-12-19 the owner asked for both names when two members front together.
With "Use who is fronting as my name and picture" on, the Pod and Friends see
the names shown as fronting in Settings, in the same order as the picture.
For example, two members appear as `Alex + River`. The Pod name can hold 40
characters and 120 UTF-8 bytes. When the full list does not fit, Orca keeps
whole names in order and adds a count such as ` +2`. It shortens the first
name only if necessary. Changes to the list trigger a rename even if the
first member stays the same.

Sharing is off by default. A signed-in window requires its own choice.
Nicknames, inactive members and the system's name stay on this computer.
Turning the setting off restores the listener's saved name and picture.

The member's name is used, not a nickname, because the name is what the other members of the
system call that member in Liminal's own pages. Which of a member's nicknames to show is an open
question for the owner (below).

## Co-fronting picture

Decided by the owner on 2026-12-17, in his words:

> "When two or more members are fronting, build one merged avatar from their pictures, split
> like this:
> - 2 fronting: one diagonal cut, top-left to bottom-right.
> - 3 fronting: three equal wedges meeting at the center, like a Y.
> - 4 fronting: an X, four wedges.
> - 5 or more: the first 4 as wedges plus a small "+N" mark.
> Each slice keeps its face centered, with thin dark seams between slices, inside the circle
> crop the app already uses. Slices follow Liminal's fronter order so they don't jump around.
> When someone switches in or out, crossfade using the existing motion tokens, no sliding.
> Show it everywhere that member's picture appears: seats, Friends and Pod Chat."

The name decision above supersedes the original first-member rule.
With one member fronting, Orca still uses that member's name and picture.

Geometry, in `crates/interface/src/cofront.rs`, in the picture's pixels with y down and
angles in degrees clockwise from east (90 is down). Slices go in Liminal's order of the front,
as the site gives it:

| fronting | cut | slice 0, 1, 2, 3 |
|---|---|---|
| 2 | one diagonal, the rays at 45 and 225 (top left to bottom right) | upper right (225 to 405), lower left (45 to 225) |
| 3 | a Y, rays at 210, 330 and 90 (the stem down), wedges of 120 | top (210 to 330), lower right (330 to 450), lower left (90 to 210) |
| 4 | an X, rays at 225, 315, 45 and 135, wedges of 90 | top, right, bottom, left, clockwise |
| 5 or more | the X of the first four, and a badge | as 4; the badge reads "+N", N the members past the fourth |

The badge sits on the rim at the lower right (45 degrees, where the right and bottom slices
meet): a dark disc with the count in DM Sans 600 in the pale ink, which is as large as fits.

"Face centered": there is no face detection, and none is added. Each picture is cut to its
middle square (as every avatar of Orca is), and drawn into a square centred on the slice's
centroid and as large as it takes to cover the slice's bounding area; the part outside the
slice is clipped. A face that is in the middle of its picture, which is where a profile
picture usually has it, is therefore in the middle of its slice. The centroid and the bounds
are counted from the pixels inside the circle and the wedge, and the tests hold them to the
closed forms (4r/3pi for the half disc, 55.1 percent of the radius for a third, 60.0 for a
quarter).

Seams: thin lines along the rays in the one dark colour the theme has (the pale ink's
`--on-solid`, now `theme::DARK`, 0x1a1826), 1.5 pixels at one device pixel to the CSS pixel
and `1.5 * scale` as the screen's scale rises. The circle is the one the avatars are drawn
in; outside it the picture is transparent. A member without a picture has the app's own
avatar in their slice: the initial on the soft colour of their hue (`oklch(0.73 0.045 hue)`,
ink `oklch(0.3 0.03 hue)`), the letter at the slice's centroid. A member's hue is the hue of
their Liminal color when they have one, else a hue of their name.

What is sent: the picture is composed locally, 96 by 96 pixels as every avatar is, with the
seams made for a scale of 2 (3 pixels, since the picture is shown at about 48 CSS pixels), and
goes through the one avatar path as the listener's picture (a small WebP, `avatar.webp`, source
`liminal`), under the existing 32 KiB limit. Peers on any version receive a picture; the
protocol is not changed. A circle with transparent corners is sent, so a peer that draws a
square sees a round picture. When the front is one member the picture is that member's own, as
before. When the switch is off, or nobody is fronting, the listener's own picture is sent, as
before.

When it is composed again: only when the list of fronters (who, in which order), a fronter's
name, color or picture address changes. The result is kept under that key and nothing is
composed or fetched again for the same key. The pictures themselves are fetched once per
address and kept in memory while that member is among the fronters; one that cannot be fetched
leaves that member's slice as the initial on the color, and the picture is composed again when
the front changes next.

Crossfade: wherever an avatar's picture changes (seats, Friends, Pod Chat) the old picture
stays whole under the new one and the new one fades in over it for `duration::STATE` (150 ms,
linear, as a picture fading in over a disc does in `widgets::avatar_picture`), with no
movement. Windows' setting for less motion makes the change at once (`Tweens::reduced`).

Where the picture shows, found in this branch: the interface in Rust drew a picture of a
person only in Friends and in the small marks of the queue and of who has a track; the seats
of the invitation, the people row of a Pod and Pod Chat drew the letter's disc only (as
2.5.6's do not take the picture either, apart from the invitation's seats). On the owner's
words "everywhere that member's picture appears: seats, Friends and Pod Chat", the picture of
a person who keeps one is now drawn in those three, as it is in Friends. A person with no
picture looks as before. The small marks of who has a track (18 pixels) are not crossfaded:
they take a drawn cover without an identity to fade from, and are not named in the owner's
list. On `v3.1`, after 2.6.0 was merged in (2026-12-18), the queue's marks of who added a
track are drawn by the same `avatar_face` and so show the picture and cross-fade with it.

## Consent

Reading a profile starts when the listener types its address and presses Connect, and ends when
they press Disconnect. The text beside the field says what is read and what leaves the computer.
Sharing a fronting member into a Pod needs the second, separate switch. A listener who is not a
Liminal user sees a field and a disabled sign-in button with the reason beside it.

The public profile is the profile owner's choice: the listener can only connect a profile that
its owner made public, and Liminal itself returns nothing for one that is not. Connecting
somebody else's public profile is possible, as it is for anyone with the link. Orca does not
check that the profile is the listener's own and cannot. The fronting members' names and picture
are then shown to the Pod as the listener's; that is the listener's act, and the text says so.

## How sign-in works without Orca reading a password

Decided by the owner on 2026-12-17, by his own answers in the main conversation:

> Sign-in: "Own window". Orca opens its own Liminal window (an Edge app window, Orca's own kept
> profile, a debugging port on the loopback address, like YouTube Music, decision 0020). He
> signs in there once and stays signed in; Orca never sees the password, never reads cookies,
> local storage or the token; the page runs its own calls and hands back only members and
> front.
>
> Operator: "Ship, no ask": keep the small cached schedule and quiet failure.
>
> Pod display: "Name, first fronter": the fronting member's name and picture, the first one if
> several.

and, of his own Chrome: "Yes, read only": a new tab on liminaldid.com, to observe which requests
the signed-in page makes.

So Orca has two sources, and the public one needs no sign-in:

1. The public profile, as above.
2. Liminal's own window (`crates/players/src/attach/liminal_window.rs`), when the listener
   presses "Sign in to Liminal" in Settings. Orca starts Edge (or else Chrome) in app mode on
   `liminaldid.com/app`, with `--user-data-dir=%LOCALAPPDATA%\org.watchthelight.orca\liminal`
   and `--remote-debugging-port=43127`. The listener signs in in that window, as in any browser,
   and stays signed in, because the profile is kept. Orca is never given the password.

What Orca does through the port is one small script and one read. Before the page's own scripts
run, Orca hands the page a script (`TAP` in that file, readable in the repository) that wraps
the page's `fetch` and keeps the answers to two of the page's own requests: the member list
(`rpc/members_slim`) and who is fronting (`front_log`, the open rows). It reads no cookie, no
local storage, no session and no token, never looks at a request's headers, and sends nothing
anywhere. To ask again, five minutes later, it has the page repeat its own two requests, inside
the page, with what the page itself sent; the repeat and its answer stay in the page. What Orca
reads back is, for each member, the id, name, nicknames, picture address, color and whether the
member is fronting, and for who is fronting the start times. The page is loaded once more when
the script is first given to it, so that it is there before the page's own. A test checks that
the script contains no word for storage, cookie, header or token and that Orca asks the port for
nothing during reader setup and refresh except `Runtime.evaluate`,
`Page.enable`, `Page.addScriptToEvaluateOnNewDocument` and `Page.reload`.

Where the script lives, decided 2026-12-17: it stays public, as a Rust constant in
`crates/players/src/attach/liminal_window.rs`, and is not moved to the private Orca-attach
repository. CLAUDE.md closes the attach layer's scripts because they drive other companies'
players through names and functions Orca found in their pages, which is work Orca keeps to
itself. This script is the opposite case: it drives nothing, it reads nothing private (the
listener's own members, through the page's own two requests), and the only reason a listener
can trust it is that anyone can read it, which is the privacy argument for keeping it open. It
is also not obfuscated in the release build (`scripts/obfuscate.mjs` runs over the `.js`
files that `crates/players/build.rs` lists, and this is not one of them), so the text a
listener reads in the repository is the text that runs. `build.rs` expects nothing from
Orca-attach for it: its list is of seventeen named files, none for Liminal, and a public clone
builds with the window working. The port code that is shared with the closed layer (`cdp.rs`)
is already public Rust.

Once the listener is found signed in, Orca minimizes the window, through the browser's own
window call on the same port (`Browser.setWindowBounds`, once); "Open the Liminal window" brings
it back.

While the window is signed in, Orca asks the site for nothing itself: the picture of the system
is the window's. What it shows is every member that is not deleted, whatever it is shared as.
It is kept in memory and never written to the disk. When the window is closed the picture of it
is dropped and the public profile, if one is connected, shows again.

"Sign out" in Settings stops Orca reading the window and lets go of what came from it. It clears
nothing of the window or its profile: the listener is still signed in there until they sign out
of Liminal in the window, which the text beside the button says.

This is a new use of the debugging port, on the owner's word above. It is recorded in
CLAUDE.md's Providers section.

### Testing another account

Signing out of Liminal can leave Google signed in. For a test with another account,
close Orca's Liminal window and run
`cargo run --locked -p orca-app --example liminal-live -- --private-window`.
This opens a separate test profile in Edge InPrivate or Chrome Incognito.
The usual profile stays as it was. Close the private window when finished.
The test uses the same Liminal reader. No Google account details are read by Orca.

## Fail quietly

Liminal can change its pages, calls, fields, key or address at any time. Orca reads every
answer for the fields it knows and takes a missing or changed one as "not this shape":

- the last good picture of the system stays and keeps being used;
- one line goes to the log for each kind of fault, once per run (`orca::liminal`), without
  addresses of the profile or any content;
- nothing is shown to the listener, the Pod is not interrupted, and the section reads as it did.
  After a failure Orca waits ten minutes, then twenty, up to an hour, so a broken site is not
  hammered;
- a profile that has not been read yet shows "Reading your profile." and goes on trying.

The one thing said aloud is that an address names no public profile (a missing profile, or one
set to private), because the listener typed it, can mend it, and a control must not fail
silently. A name that is not even a possible name is said before Connect is enabled.

## Terms and the robots file

Liminal has no terms of service page. Its privacy policy says anyone with the link can see what
is public. Its `robots.txt` disallows crawlers from everything except a list of site pages, and
says why: public profiles are kept from being aggregated by a crawler. Orca is not a crawler: it
reads one profile the listener named, on the listener's computer, with an honest `User-Agent`
(`Orca/<version> (Liminal profile sync)`), a few times an hour. That is a reading of the file
and not a permission. The owner's answer on 2026-12-17 was "Ship, no ask": the operator is not
written to first, the schedule stays small and cached, and a failure stays quiet. Orca should
stop at once if the operator ever asks, and the section can be taken out without touching
anything else. Orca's own reading of the public profile does not log in, bypass any limit or hide what it is.

## Network record

This adds a destination to what Orca connects to: `liminaldid.com` (the front page and script,
once), the project address of Liminal's data service (`*.supabase.co`) and the picture hosts
above. docs/evidence/network has to be taken again before a release
(`docs/evidence/network/README.md`), and Settings' privacy text should name Liminal. Neither is
done in this branch.

## Not tested

A Pod with a Liminal name and picture on real peers; a real sign-in in Orca's own window (the
owner has not yet signed in there, and no Edge window was opened by tests: the reading of the
window is tested against a made-up debugging port); a Liminal change in the wild (the shape
change is tested against made-up answers); the network records.

What the owner's signed-in Chrome showed (a new tab of mine, read only, closed after; no cookie,
token, header or real member data was copied): on opening `liminaldid.com/app` the page asks
the data service for the person's own profile row (`profiles?select=*&id=eq.<user>`), the
person's systems (`systems?created_by=eq.<user>`), the members (`rpc/members_slim`, a POST with
paging, once or twice), who is fronting (`front_log?select=member_id,started_at&...&ended_at=is.null`),
memories, notifications, glossary terms and a few `systems` columns, and writes one `PATCH` of
the person's own profile row (the site does this itself on every load; Orca's window does the
same as any browser would). The public calls do not appear: a signed-in page uses these. The
request headers are not shown by that tool, so which calls need the bearer token was not seen;
it is expected for all of these, and Orca never needs to know, because the page repeats its
own requests.

## Status

Updated 2026-12-17 on branch `v3-liminal`; the co-fronting picture on branch `v3-cofront`
(from `v3-liminal`), below.

### Live check of the public path, 2026-12-17 (branch `v3-liminal-live`)

Run against the real site, without the owner: the owner's Chrome was used through the browser
tools (a new tab, read only, closed after; nothing was clicked, typed or accepted, and no cookie,
token or header was read), and Orca's own reader was run for real by
`cargo run -p orca-app --example liminal-live -- <profile> [folder]` (no window).

Passed live (the public, signed-out path; a reading by Orca's own `Reader` compared with what
the page showed, on 2026-12-17):
- `sameoldshell` (Silly Goose Squad): the six member cards of the page (Blurry, Colt, Mihou,
  Simon, Six, Sun Wu'Kong) are the six members Orca read, with the same nicknames (Colt 5, Mihou 1,
  Simon 1, Six 1, Sun Wu'Kong 3, Blurry none), the same fronting (Mihou only) and a picture
  address for every member but Blurry, who has none and shows an initial on the page too. The
  page's own header says "Members (5)" over six cards; Orca counts the cards' rows, six.
- `geministarlights` (A Stellar Constellation, shown as Gemini by the profile row): the four
  members of the page (Alex, Arri, Kittychu, Sage), Sage's five nicknames, Kittychu's one,
  Sage fronting, four picture addresses, on two hosts (`media.liminaldid.com`, `cdn.pluralkit.me`).
- The system name, the nicknames, the picture addresses and who is fronting needed no change of
  parse or row shape: the row shapes written from the site's script held against the real
  answers. The seven pictures fetched (four of one profile, three of the other) were all
  real WebP files, 17 to 63 KB, under the 2 MB limit.
- The page makes the same calls as Orca (`profiles`, `public_profile_systems`,
  `get_shared_members`, `get_public_fronting`), and repeats the front call about a minute later.

Found and fixed, with tests from made-up fixtures:
- The front page `liminaldid.com/` is now a plain landing page with no application script, so
  Orca's first step (find the data service and key in the script) failed with "no script in the
  front page" and no profile could be read. Orca now reads `/app` first, where the script is,
  and `/` second. The first live run failed there and the second passed.
- Liminal's pictures are WebP files (some with an alpha plane and a colour profile), and the
  program's picture step drew them through Skia, whose build here has no WebP decoder: every
  Liminal picture, single or in the co-fronting picture, would have been refused and shown as an
  initial. `apps/native/src/picture.rs` now falls back to `image-webp`. Found by running the
  program's own reading on the real pictures; both profiles' pictures read and compose now.

Seen and not changed: the page asks `get_shared_members` with `?offset=0&limit=1000` in the
address, which Orca does not send; the answers were the same lists. A system of more than the
service's own row limit would be cut short, and Orca keeps at most 500 members anyway.

Not tested, and not claimed:
- The signed-in path. The owner is not a system himself and there is no signed-in system
  account to try, so the window, the `TAP` script, `members_slim` and `front_log` rows were not
  seen in a real answer. Those row shapes stay unconfirmed. (The owner's Chrome was itself
  signed in to some account, and on `/public/geministarlights/` it showed a consent screen of
  Liminal's for that account; it was not accepted, and Orca's public reading does not meet it.)
- Neither profile has two or more fronting, so a real co-fronting state was not read. The merged
  picture was looked at as an off-screen still at scale 2 (seat, Pod Chat, Friends) from the
  first 2, 3 and 4 members' real pictures of `geministarlights`, and the first four of
  `sameoldshell` (with Blurry's missing picture drawn as an initial), as a stand-in for a real
  front. They were kept outside the repository. The seams, the order of the slices, the cuts and
  the initial looked as the table above says; a still is not a live window.
- A Pod with a Liminal name or picture on real peers, the network records, a change in the
  wild: as before.

Done:
- research of the public interface, two public test profiles (docs/research/liminal-api.md);
- `crates/app/src/liminal.rs`: profile address parsing, the four reads, fronting merge, the
  quiet failure rule, cache, a worker on a respectful timer; tests with fixtures;
- avatar source `liminal`, with the listener's own picture put aside and given back;
- Settings, Profile: a Liminal section (address field, Connect or Disconnect, status lines,
  the switch for using the front as name and picture) and lab states `settings-liminal-*`;
  the shell keeps the profile and the choice and applies the name and picture
  (apps/native/src/more_liminal.rs);
- the privacy policy (docs/legal/privacy.md, which Settings shows) names Liminal: what is read,
  from where, what is kept, that the signed-in members are in memory only;
- the window is minimized once the listener is found signed in, and brought back by "Open the
  Liminal window";
- sign-in through Liminal's own window: `crates/players/src/attach/liminal_window.rs` (start,
  the script, the read, tests against a made-up port), the worker's window branch, Sign in and
  Sign out in Settings, lab states `settings-liminal-sign-*`.

### Live check of the co-fronting picture, 2026-12-17 (branches `v3-cofront-live` and `v3.1`)

Run without the owner, after he said one of the two public test systems would put two or more
members in front. No window and no browser were used. Orca's own reader watched both profiles
(`cargo run -p orca-app --example liminal-watch`, one read of the front of each every 180
seconds, written to a log outside the repository).

Passed live (a real co-front, `sameoldshell`, Silly Goose Squad, 2026-12-17):
- From 22:50 UTC the reader found two fronting, in the site's order: Mihou, then a member named
  `test` (no picture, color `#6A5C8A`; the system's seventh member). Mihou has a WebP picture on
  `media.liminaldid.com`. `geministarlights` kept Sage alone throughout.
- The merged picture was composed from the real picture by the program's own path (the
  `real_liminal_front_is_followed_by_the_worker_and_recomposed_once` test of
  `apps/native/src/more_cofront_tests.rs`, below) and as off-screen stills of a seat, Pod Chat and
  Friends at scales 1 and 2 (`still` with `ORCA_DEV_COFRONT_DIR`, the picture converted to PNG
  for the lab). They were looked at: two slices, one diagonal cut from top left to bottom
  right, Mihou's picture in the upper right (slice 0) and `test` in the lower left (slice 1) as
  the initial T on the soft color of its hue, a thin dark seam, the circle crop, Mihou's picture
  centred in its half, the same picture in all three places. The picture the program kept and
  would send (96 pixels, 4.5 KB WebP, source `liminal`) looked the same. The live run did not
  read the Pod name back. At the time, `more_cofront_tests.rs` checked the first member's
  name alone. The 2026-12-19 change above replaces that expectation.
- Orca's own worker (`orca_app::liminal::Liminal` on the real site, five-minute schedule, the
  shell's `liminal_changed` and composer behind it, no window) read the profile, found the two
  fronting at its first read and composed once. The shell was told again every five seconds
  with nothing new and composed nothing more: one composition for one key.

Not seen live: a change of the front. For the whole watch, which ran until the report below was
written, `sameoldshell` stayed at Mihou and `test`. What stands in for it: the worker follows a
front that changes through one call each, tested against a made-up site
(`the_worker_follows_a_front_that_changes_in_one_reading_each` in
`crates/app/src/liminal_tests.rs`, with the interval shortened by a test-only setting), and the
composer is made again once per key (`it_is_made_again_only_when_the_front_changes`, made-up
members).

Simulated checks on `v3.1`: the composer with 2, 3, 4 and 6 made-up fronters (6 has one member
with no picture and the "+2" badge) as stills of the seat, Pod Chat and Friends at scales 1 and
2, looked at: the cuts, the order (upper right and lower left; top, lower right and lower left;
top, right, bottom and left), faces centred in their slices, the seams, the circle and the badge
are as the table says, and legible at scale 1.

Status of the co-fronting picture: Passed live for composing and showing a real co-front
(`sameoldshell`, 2026-12-17); Passed simulation for the change of front (worker and composer);
Not tested: a change of front on the real site, and a peer in a Pod seeing the picture.

Co-fronting picture, built on `v3-cofront`:
- the composer, `crates/interface/src/cofront.rs`: the cuts for 2 to 4 members, the "+N" badge
  for 5 or more, the seams, the circle, the initial for a member with no picture. Tests
  (`cofront_tests.rs`, 14) read pixels at known points for 1 to 6 members: which picture lands
  in which slice, that the seams are dark and as wide as asked (1.5 at 1x, growing with the
  scale), that outside the circle is transparent, that each picture's middle lands on the
  slice's centroid (held to the closed forms), that the order is kept and a different order is a
  different picture, the badge's writing, and the fallback letter;
- the program side, `apps/native/src/more_cofront.rs`: with the switch on and two or more
  fronting, the pictures are fetched once per address, composed at 96 pixels with the seams of
  scale 2, shrunk to the WebP under 32 KiB and kept as the listener's picture from Liminal, which
  is what is told to the Pod and to friends; composed again only when the key of the front
  (members in order, names, colors, picture addresses) changes. Tests (`more_cofront_tests.rs`):
  the key, the hue, the order of slices, a kept merged picture that is round and under the
  limit (also for 6), that the merged picture is what is kept and sent while the switch is on
  and the listener's own is back when it is off, that it is made once per change of front (and
  not for a member who is only in the system or near the front), the Pod's pictures reaching
  the screens as images, and a friend's picture coming again;
- the screens: `widgets::avatar_face` cross-fades a changed picture (the old whole under the
  new, `duration::STATE`, linear, no movement, immediate under reduced motion), used by the
  invitation's seats, the people row, Pod Chat (`tests/avatar_fade.rs`, 8 tests; and
  `tests/cofront_places.rs`, 4, which count the pictures each place draws) and Friends. Friends'
  pictures are asked for again every 30 seconds while the lists are read, since a friend's front
  changes theirs, and a picture that came again unchanged is not faded into itself;
- lab states `cofront-<2|3|4|6>-<seat|chat|friends>`, and off-screen stills of all twelve
  (`cargo run -p orca-interface --example still -- cofront-3-chat out.png --cpu --scale 2`).
  They were looked at, with made-up heads on flat colors: no member's picture is in the
  repository.

On 2026-12-18 UTC, after the stale picture write fix, the public profile test
`real_liminal_front_is_followed_by_the_worker_and_recomposed_once` in
`apps/native/src/more_cofront_tests.rs` ran for one minute. Its log reported one
composition and the test kept one WebP. No change of front occurred during that run.

The 3.1 audit also rendered the twelve simulated states above with
`crates/interface/examples/still.rs --cpu --scale 1.5`. Each place produced a distinct
image at each count. This checks the off-screen output only.

Still untested are a signed-in window with a real co-front, a peer seeing the picture
in a real Pod, and a live capture of the crossfade.

Next:
- the owner signs in once in the window (press "Sign in to Liminal" in Settings > Profile), and
  a real read is compared with the made-up one: the shapes of `members_slim` and `front_log`
  rows are those of the page's own script, and not yet seen in an answer;
- take the network records again (docs/evidence/network);
- A/B captures of Profile against 2.5.6 will differ by the new section, as intended.

Open:
- Chrome in place of Edge when Edge is not there: the window opens in whichever is found, and
  has been tried in neither.
