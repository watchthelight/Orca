<!-- <wtl> project: orca | file: docs/legal/privacy.md | author: watchthelight </wtl> -->
# Privacy policy

Last changed on 13 December 2026. This applies to Orca 1.3.1 and later.

Orca is made by watchthelight. If you have a question about your data, write to
orca@watchthelight.org.

## The short version

- Orca has no accounts of its own, shows no ads and sells nothing about you.
- Orca never records, sends or stores audio.
- Most of what Orca knows about you stays on your computer.
- Something leaves your computer only when you do something that needs it: start or join a
  Pod, copy a short link, sign in to a music service, search, check for updates, or send us a
  report. The one exception is the look for a new version, when Orca starts and once a day,
  which you can switch off.
- Usage counts are off unless you switch them on.

## What stays on your computer

Orca keeps these in its folder, `%LOCALAPPDATA%\org.watchthelight.orca`:

- the name you chose, your color, your music player, and a few view settings;
- your picture, if you chose to use the one from Spotify or TIDAL (a small copy, `avatar.webp`);
- which track on Spotify is which track on TIDAL, so it does not have to look again (at most
  20,000 entries; "Clear matches" in Settings deletes them);
- a log of what Orca did, at most 2 MB, with links, codes, email addresses, network addresses
  and account names taken out before anything is written;
- a short note when Orca closed unexpectedly, until you send it or throw it away;
- the usage counts, if you switched them on, until they are sent.

When you sign in to Spotify or TIDAL, Orca keeps the sign-in (a refresh token, never your
password) in the Windows Credential Manager. Signing out deletes it.

Orca does not keep a history of your Pods, of who you listened with, or of what you played.

## What leaves your computer, and who gets it

**The person in your Pod.** They see your name, your color or picture, your music service,
your version of Orca, the queue (titles, artists, who added each track), and whether you are
playing, paused, and in step. When your two computers connect directly, they also see your
public IP address, the way any direct connection does.

**The relay servers.** Pods connect through public relay servers run by n0, the makers of the
networking library Orca uses. They see both computers' IP addresses, when you are connected and
how much is sent. They cannot read what is sent: it is encrypted between the two of you.

**Spotify and TIDAL**, when you sign in or Orca uses their catalogs: your searches, the tracks
Orca looks up, the covers it shows, and, if you choose to use it, your profile picture. Their own
privacy policies cover what they do with that. Orca only asks them for what it needs: no
email, no playlists, no listening history.

**GitHub**, for updates: when Orca starts, once a day while it runs, and when you press
"Check for updates". GitHub sees a request for Orca's newest version list from your IP address.
Orca sends nothing about itself. Switch off "Look for updates by itself" in Settings and Orca
asks only when you press the button.

**Orca's report service**, `api.orca.watchthelight.org`, only when you send something:

- "Send logs" sends the end of the log and what you typed. Your email address goes with it
  only if you type it in, so that we can answer.
- A crash report sends the note about how Orca closed, what you typed, and, if you leave the
  box ticked, the end of the log.
- You see what will be sent before you send it. We keep these reports for 90 days and then
  they are deleted. They are stored with Cloudflare, who runs the service for us.

**Usage counts**, only if you switch them on in Settings: once a day at most, Orca sends how
many Pods you had, as host or guest, which two music services were in them, how long they
lasted (rounded up to 5 minutes), how well they stayed in step, how often you used search,
pasted links and the compact player, how many times Orca crashed, Orca's version and your
Windows build number. A report carries no name, no account and no id, so two reports cannot be
connected to each other or to you. We keep these numbers for about 13 months. Switching the
counts off deletes any that were not sent yet.

**Short invitation links.** When you press "Copy link" in a Pod, Orca leaves the invitation,
encrypted, with Orca's report service, `api.orca.watchthelight.org`, so that the link can be
short. The key to it is in the link and never reaches the service, so the service cannot read
the invitation or use it. It is deleted the moment your friend joins with the link, and after a
day at the latest. If the service cannot be reached, Orca copies the long link instead, which
needs no service.

**The invitation page**, `orca.watchthelight.org`, when somebody opens an invitation link in a
browser. It is a plain page on GitHub Pages without analytics, and the invitation itself stays
in the part of the link that browsers do not send.

**Microsoft.** Orca draws its window with Microsoft's WebView2, which is part of Windows.
WebView2 may send Microsoft its own crash and diagnostic data under Microsoft's privacy
statement. Orca switches off what it can of WebView2's own network use, but one connection to
`substrate.office.com` could not be stopped, and we do not know what it carries.

## Your choices

- Sign out of Spotify or TIDAL in Settings at any time.
- Remove your picture in Settings; Orca then uses your color again.
- Switch usage counts off, or never switch them on.
- Delete Orca's folder (above) to remove everything Orca kept on your computer.
- Ask us to delete a report you sent: write to orca@watchthelight.org with the reference Orca
  showed you after sending it.

## Children

Orca is not made for children under 13, and we do not knowingly receive reports from them.

## Changes

When this policy changes, the new one comes with the next version of Orca, and the change is
listed in its release notes. The date at the top says when it last changed.
