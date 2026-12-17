<!-- <wtl> project: orca | file: docs/decisions/0027-liminal-profile-sync.md | author: watchthelight </wtl> -->
# 0027: Liminal profile sync

Status: draft, written 2026-12-17 on branch `v3-liminal` for Orca 3.0.0. Phase 1 (public
profiles) is built; phase 2 (sign-in) is prepared and waits for the owner at the computer. The
owner's words of 2026-12-16, repeated 2026-12-17:

> "Liminal sync: use github.com/kalil0321/reverse-api-engineer, driven by browser control, to
> reverse liminaldid.com so profile pictures, nicknames and who's fronting sync into Orca,
> connected in Settings. Fail quietly if Liminal changes."

Liminal is a tracker for plural and dissociative systems. What its pages and data calls look
like is in docs/research/liminal-api.md. Nothing there is published by Liminal as an interface.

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

Only when the listener turns on "Use who is fronting as my name and picture", which is off until
they do: the name of the member who is fronting first, and that member's picture, as the Pod's
name and picture for this listener, as any saved name and picture are. The people in the Pod see
them and see them change when the front changes (the name goes by the Pod's rename, the picture
by the same path as a new picture). Nicknames, the other members, who else is near the front and
the system's name stay on this computer. Friends see the same name Orca tells them for the
listener. Turning the setting off puts the listener's own saved name and picture back at once.

The member's name is used, not a nickname, because the name is what the other members of the
system call that member in Liminal's own pages. Which of a member's nicknames to show is an open
question for the owner (below).

## Consent

Reading a profile starts when the listener types its address and presses Connect, and ends when
they press Disconnect. The text beside the field says what is read and what leaves the computer.
Sharing a fronting member into a Pod needs the second, separate switch. A listener who is not a
Liminal user sees a field and a disabled sign-in button with the reason beside it.

The public profile is the profile owner's choice: the listener can only connect a profile that
its owner made public, and Liminal itself returns nothing for one that is not. Connecting
somebody else's public profile is possible, as it is for anyone with the link. Orca does not
check that the profile is the listener's own and cannot. The fronting member's name and picture
are then shown to the Pod as the listener's; that is the listener's act, and the text says so.

## How sign-in will work without Orca reading a password

Phase 2, not built. Public profiles cover who is fronting and the members' names and pictures
for a system that made itself public. Signing in would add the members and fronts a system
shares only with friends, and a system that is not public at all. There are three ways, in the
order Orca prefers them. None has been tried; each needs the owner at the computer.

1. A sign-in window of Orca's own, the way YouTube Music and Apple Music already work (decisions
   0020 and 0023): an Edge app window of `liminaldid.com` with a browser profile that belongs
   to Orca and a debugging port on the loopback address. The listener signs in there, as in
   any browser, and Orca never sees the password. The session stays in that profile. Orca then
   asks the page, through the port, to run the same calls the page runs and hand back only the
   answers (members, front); the page's token never leaves the window, and Orca does not read
   cookies, local storage or the token. This is the use of the port that decision 0007 allows
   in its own terms ("the port is used for those things and nothing else"), so it needs the
   owner's word and this record accepted first.
2. The page's own widget token: the page calls `create_widget_token` and hands it to an Android
   widget. If that is a narrow, read-only token the listener makes in Liminal and pastes into
   Orca, Orca could hold only that. Whether it exists for the web and what it allows is not
   known until read with a session.
3. Nothing: public profiles only.

What the owner has to do, at the computer, for phase 2:

1. Say which way (1, 2 or 3), and, for way 1, say in words that Orca may open a Liminal window
   of its own with a debugging port on the loopback address and ask its page for the members and
   the front, as decision 0020 does for YouTube Music. Accept or change this record.
2. Sign in to Liminal himself, in the window Orca opens, with his own account. Nobody types or
   reads the password for him, and no other browser is touched.
3. Tell the session when that is done. It then makes the calls of the section above through the
   page, reads only the answers, and records their shapes (without values) in
   docs/research/liminal-api.md. Making a widget token (way 2) changes his Liminal account
   (a token is created), so it is done only if he says so.

In every case the sign-in window never touches the listener's real browsers, their cookies or
saved passwords, and Orca does not use the watchthelight vault or any credential that was not
provided for Orca.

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
and not a permission. Before 3.0.0 is published the owner should decide whether to write to
Liminal's operator (an independent developer) about it, and may want Orca to stop at once on a
request. Orca does not log in, bypass any limit or hide what it is.

## Network record

This adds a destination to what Orca connects to: `liminaldid.com` (the front page and script,
once), the project address of Liminal's data service (`*.supabase.co`) and the picture hosts
above. docs/evidence/network has to be taken again before a release
(`docs/evidence/network/README.md`), and Settings' privacy text should name Liminal. Neither is
done in this branch.

## Open for the owner

- The name shown in the Pod: the member's name (built), or a chosen nickname.
- Several fronting at once: the first is used (built); a joined name such as "A and B" is
  possible.
- Whether to ask Liminal's operator first (above).
- Phase 2: which of the three sign-in ways, and the owner at the computer to try one.

## Not tested

A Pod with a Liminal name and picture on real peers; a signed-in profile; a Liminal change in
the wild (the shape change is tested against made-up answers); the network records.

## Status

Updated 2026-12-17 on branch `v3-liminal`.

Done:
- research of the public interface, two public test profiles (docs/research/liminal-api.md);
- `crates/app/src/liminal.rs`: profile address parsing, the four reads, fronting merge, the
  quiet failure rule, cache, a worker on a respectful timer; tests with fixtures;
- avatar source `liminal`, with the listener's own picture put aside and given back;
- Settings, Profile: a Liminal section (address field, Connect or Disconnect, status, the
  switch for using the front as name and picture, a disabled sign-in with its reason) and lab
  states `settings-liminal-*`; the shell keeps the profile and the choice and applies the name
  and picture (apps/native/src/more_liminal.rs).

Next:
- phase 2, sign-in, after the owner says which way (above) in person;
- take the network records again and name Liminal in Settings' privacy text;
- A/B captures of Profile against 2.5.6 will differ by the new section, as intended.

Open:
- the questions under "Open for the owner" above;
- a browser session of the owner's was offered second hand on 2026-12-17 ("take control of it").
  It was not used: the instruction for this work is that no cookie or token is read from his
  real browsers, and sign-in is to be a flow of his own in Settings.
