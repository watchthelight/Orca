<!-- <wtl> project: orca | file: docs/legal/privacy.md | author: watchthelight </wtl> -->
# Privacy policy

Last changed on 17 December 2026. This applies to Orca 1.5.0 and later.

Orca is made by watchthelight. If you have a question about your data, write to
orca@watchthelight.org.

## The short version

- Orca has no accounts of its own, shows no ads and sells nothing about you.
- Orca never records, sends or stores audio.
- Most of what Orca knows about you stays on your computer.
- Something leaves your computer only when you do something that needs it: start or join a
  Pod, copy a short link, sign in to a music service, search, turn on lyrics, check for
  updates, or send us a report. The one exception is the look for a new version, when Orca starts and once a day,
  which you can switch off.
- Usage counts are off unless you switch them on.
- Friends, showing friends when you are online, and listing your Pod under Join a Pod are off
  unless you turn them on.
- Showing Orca in your Discord status is off unless you turn it on.
- Lyrics (from version 3.0) are off unless you turn them on. While they are on, Orca sends the
  title, artist, album and length of each track to lrclib.net to find its lyrics.
- Following who is fronting in your Liminal system is off unless you give Orca the address of
  your public Liminal profile, sign in through Orca's window or choose to use Chrome.

## What stays on your computer

Orca keeps these in its folder, `%LOCALAPPDATA%\org.watchthelight.orca`:

- the name you chose, your color, your music player, and a few view settings, among them
  whether lyrics are on (from version 3.0). The lyrics themselves are kept in Orca's memory
  only, for the tracks of the run, and are dropped when Orca closes or you turn lyrics off;
- your picture, if you chose to use the one from Spotify or TIDAL (a small copy, `avatar.webp`);
- which track on one service is which track on another (Spotify, TIDAL, YouTube Music, and
  from version 2.5 Qobuz and Apple Music, from version 3.0 SoundCloud), so it does not have to look again (at most 20,000 entries for each; "Clear matches" in Settings
  deletes them);
- from version 2.2, if you use YouTube Music, the browser profile of the YouTube Music window
  Orca opens (`youtube-music`): what Microsoft Edge keeps for any site, and your Google sign-in
  if you sign in there. Orca does not read it. Deleting the folder signs that window out;
- from version 2.5, if you use Apple Music, the browser profile of the Apple Music window Orca
  opens (`apple-music`), in the same way: what Microsoft Edge keeps for any site, and your
  Apple sign-in if you sign in there, which is how you stay signed in when Orca is closed,
  started again or updated. Orca does not read it. One number of Orca's is in it: the volume
  to go back to after you mute the player from Orca. Deleting the folder signs that window out;
- from version 3.0, if you connect Liminal: the user name of your public Liminal profile, whether
  you use who is fronting as your name and picture, and a copy of what your public profile
  showed last time (the system's name, the public members' names, nicknames, colors and picture
  addresses, and who was fronting), so Settings shows it before Liminal has answered. If you
  use a signed-in Liminal page in Chrome or Orca's window, the members Orca sees there,
  including those you do not share publicly, are held in memory only and are never written to
  the disk by Orca. The separate window has its own browser profile (`liminal`). Edge keeps
  your Liminal sign-in there. Orca does not read it. Deleting the folder signs that window out.
  Your own name and picture are kept aside while a member's stand in their place;
- from version 3.0, if you use SoundCloud, the browser profile of the SoundCloud window Orca
  opens (`soundcloud`), in the same way: what Microsoft Edge keeps for any site, and your
  SoundCloud sign-in if you sign in there, which is how you stay signed in when Orca is closed,
  started again or updated. Orca does not read it. Deleting the folder signs that window out;
- your latitude and longitude, if you turn on the live sky (from version 1.8.3) and give a place.
  Orca uses it only to work out where the sun is, so the window's light can follow it. Whether
  you type the place or take it from the Windows location service, it stays on your computer and
  is never sent anywhere. The live sky is off until you turn it on;
- a log of what Orca did, at most 2 MB, with links, codes, email addresses, network addresses
  and account names taken out before anything is written;
- a short note when Orca closed unexpectedly, until you send it or throw it away;
- the usage counts, if you switched them on, until they are sent;
- if you use friends: what you chose in Settings, and how much time you spent in Pods with each
  person who also uses friends (listening time, number of Pods and tracks, first and last
  time), by their Orca id. This is counted on your computer and never sent.

If you use friends, Orca also makes an Orca id for you: a key pair whose private half stays in
the Windows Credential Manager and never leaves your computer. Its public half is your Orca id.

When you sign in to TIDAL, Orca keeps the sign-in (a refresh token, never your password) in the
Windows Credential Manager. Signing out deletes it. Spotify needs no sign-in in Orca: Orca asks
the Spotify app on your computer, the one Orca started, for your library and your picture. A
Spotify sign-in kept by an older version of Orca is deleted.

Orca does not keep a history of your Pods or of what you played. It keeps time spent with other
people only as described above, only when you use friends.

## What leaves your computer, and who gets it

**The people in your Pod.** They see your name, your color or picture, your music service,
your version of Orca, your Orca id if you use friends, the queue (titles, artists, who added
each track), and whether you are playing, paused, and in step. When your computers connect
directly, they also see your public IP address, the way any direct connection does.

Reactions you give to a track and a note you add to a track (from version 2.1.0) go to everyone
in the Pod with the queue, and to the phone of anyone using Web Control in it; with Web Control
on any network they pass through Orca's relay like the rest of what the phone shows, and the
relay keeps nothing. Orca does not keep them after the Pod ends.

When a host hands a Pod to someone in it (from version 2.5.5), that person is asked first, and
their Orca starts to accept the others' connections only when they accept. The others are then
told the public key and the relay address of the new host's connection, as an invitation would
tell them, and connect to it; the new host is told the keys the others connect with, by the old
host. Nothing about an account is in that.

Messages you write in a Pod's chat (from version 2.1.2) go to everyone in the Pod over the Pod's
connection. Orca does not send them to us and does not keep them after the Pod ends.

While Add tracks is open in a Pod with someone else in it (from version 2.5.0), Orca asks the
others' copies whether their music service has the tracks in the list you are looking at, so
each row can show who can play it. For that, the titles, artists and ids of up to ten of those
tracks at a time go to everyone in the Pod over the Pod's connection, and each copy looks them
up at its own music service, as it does for a track in the queue. The same happens with the
tracks someone else is looking at: your copy looks them up and answers with found, not found
or not known. Orca does not send any of this to us and does not keep it after the Pod ends.

**The relay servers.** Pods connect through public relay servers run by n0, the makers of the
networking library Orca uses. They see the computers' IP addresses, when you are connected and
how much is sent. They cannot read what is sent: it is encrypted between you.

**Spotify and TIDAL**, when Orca uses their catalogs or your library: your searches, the tracks
Orca looks up, the covers it shows, your playlists, saved albums and liked songs when you open
them, and, if you choose to use it, your profile picture. For Spotify, Orca asks the Spotify
app on your computer, which asks Spotify as it does for its own search and library; for TIDAL,
Orca asks TIDAL's web service with your sign-in.

**YouTube Music** (from version 2.2), when it is your player: Orca opens YouTube Music in a
Microsoft Edge window of its own and asks that page for tracks and presses its play, pause,
seek, volume and mute, as you would. The page asks YouTube for your searches and the tracks it
plays, as it does for its own search field. Orca reads no cookie or account detail from it.
When the page plays an advertisement, the people in your Pod are told that it does, so the Pod
can wait for it; nothing else about it is sent.

**Apple Music** (from version 2.5), when it is your player: Orca opens Apple Music's web
player (music.apple.com) in a Microsoft Edge window of its own and asks that page for tracks
and presses its play, pause, seek and volume, as you would. The page asks Apple for your
searches and the tracks it plays, as it does for its own search field. Orca reads no cookie,
token or account detail from it, and nothing from your library.

**SoundCloud** (from version 3.0), when it is your player: Orca opens SoundCloud's web player
(soundcloud.com) in a Microsoft Edge window of its own and asks that page for tracks and
presses its play, pause, seek, volume and mute, as you would. The page asks SoundCloud for your
searches and the tracks it plays, as it does for its own search field. Orca reads no cookie,
token or account detail from it, and nothing from your library.

**Qobuz** (from version 2.5), when it is your player: Orca asks the Qobuz app on your computer
for tracks and presses its play, pause, seek and volume, as you would. The app asks Qobuz for
your searches and the tracks it plays, as it does for its own search field. Orca reads no
account detail from it.

**Liminal** (liminaldid.com, from version 3.0), only if you give Orca the address of your public
Liminal profile or choose a signed-in page. With an address, Orca asks
Liminal's data service for what your public profile page asks for: the profile row, the public
members and who is fronting, four requests when you connect and every six hours, and one every
five minutes. Liminal sees Orca's request and your public IP address, as it would for a browser.
It first reads the site's front page and script once to learn where its data service is. Orca
sends nothing about you to Liminal. A member's picture is fetched once from Liminal's picture
storage, or from PluralKit or PluralSpace where the member keeps it.

You can sign in through Orca's separate window or choose Google Chrome. If Chrome already
accepts debugging requests, Orca asks permission to use your regular browser. Chrome grants
browser-wide access. If you decline, Orca stops. If Chrome has no local debugging address,
Orca launches Chrome with a separate profile (liminal-chrome) and a local debugging port.
Chrome keeps your sign-in in that profile. Orca uses only the new Liminal tab it opens.

In either browser, Orca gives the Liminal page one small script
that keeps the answers to the page's own requests for your members and who is fronting. Orca
reads no cookie, storage or token from the window and never sees your password. When you turn
on "Use who is fronting as my name and picture", your Pod and friends see the names and
pictures of the members shown as fronting in Settings. This can include private members
when you use a signed-in window. When several members front together, Orca joins their
names with + and combines their pictures. Orca leaves out inactive members, nicknames
and your system's name. If Liminal changes what it answers,
Orca keeps the last public copy and says nothing about it. Liminal's own privacy policy covers
what it does with your account.

Their own privacy policies cover what they do with that. Orca never asks for your email or listening history, and it changes your library
(a like, or tracks added to a playlist) only when you press for it.

**Lyrics** (from version 3.0), only while you have them turned on, in the Lyrics panel of a
Pod or in Settings. Each time the track of the Pod changes, Orca asks lrclib.net, a free and
open lyrics database, for that track's lyrics. It sends the title, the first artist, the album
(if the track has one) and the length of the track. Like any request, it carries a name that
says the request comes from Orca, with Orca's version and the address of its project page.
lrclib.net sees your public IP address with it. Orca uses no key and no account there and
sends nothing else: no audio, no name of yours, nothing about the Pod or the other people in
it. Everyone in the Pod who has lyrics on asks for themselves, and nothing about lyrics goes
over the Pod's connection. lrclib.net's own policy covers what it does with the requests. What
comes back is kept in Orca's memory only. When you turn lyrics off, Orca stops asking and drops
it.

**GitHub**, for updates: when Orca starts, once a day while it runs, and when you press
"Check for updates". GitHub sees a request for Orca's newest version list from your IP address.
Orca sends nothing about itself. Switch off "Check for updates automatically" in Settings and Orca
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

**Discord Sync time checks.** When you and the Pod host choose Sing or Listen
on compatible versions, your computers check time with time.nist.gov and
time.cloudflare.com over UDP port 123. A participating host starts checks
once a compatible guest joins Discord Sync. Both services see your IP address
and when you ask. Each request contains a random value to match the reply.
It contains no identity, Pod code, track or audio. The host shares a UTC time
estimate and its uncertainty with participating guests. Leaving Discord Sync
or leaving the Pod stops the checks. Orca never sets your system clock.

**Your Discord status**, only if you turn on "Show Orca in my Discord status" in Settings or in
the intro. Orca tells the Discord app on your computer, through its local connection, that Orca
is running and since when, and while you are in a Pod, that you are in one and how many people
it has out of how many seats. Orca sends no track, no name and nothing else, and nothing of this
goes to us. The Discord app then shows it in your status to the people Discord shows your
status to, under Discord's own privacy policy.

**Your Discord picture**, only if you choose "Use my Discord picture" in Settings or in the
intro. Orca signs you in to Discord in your browser and asks Discord only who you are (the
`identify` permission). Discord gives Orca your user id, user name and picture; Orca keeps the
picture, and the sign-in in the Windows Credential Manager so that Refresh can take the picture
again. Your password never reaches Orca. "Sign out of Discord" forgets the sign-in; the picture
stays until you choose another.

**Friends, online status and listed Pods**, only if you turn friends on in Settings. They use
Orca's report service, `api.orca.watchthelight.org`, run for us by Cloudflare. Each request is
signed with your Orca id, and the service keeps:

- your Orca id, the name you chose, your color and your picture, so that your friends see who
  you are;
- your friend codes (each works for a day), the friend requests you send and receive, and your
  friendships;
- if "Show friends when I am online" is on: that Orca is running, renewed every minute and
  forgotten two and a half minutes after it stops. Only your friends see it;
- if "List my Pod under Join a Pod" is on and you host a Pod: the Pod's invitation, your music
  service and how many people are in it. Anyone using Orca sees your name, color, picture,
  service and the number of people under Join a Pod, and can ask to join; the invitation is
  handed only to someone who asks, and Orca asks you before anyone comes in. The listing goes
  when the Pod ends, or two and a half minutes after Orca last renewed it.
- if "Keep our time together on Orca's service" is on (from version 2.1.0), and only with
  friends who turned it on too: the time you listened together, the number of Pods, the first
  and last time, the days you were in a Pod together, and the titles and artists of the songs
  that played while you were both in a Pod, with how long each played; which songs you both
  loved (a track code only); and your own time in Pods per month. Your friend sees the same
  numbers. Turning it off deletes all of it, for every friend; removing a friend deletes what you
  kept with them, for both of you.

Your friends see your name, color, picture, whether you are online (only if you show it) and
whether you host a Pod. With "Keep our time together" off, the service never learns what you
listen to, and the time you spend together is counted only on your computer. The service also sees your IP address with each
request, uses it to limit how many requests one address can make, and does not store it.
"Forget my Orca id" in Settings deletes everything the service keeps about you, your friendships
and requests included, and the counts on your computer. The service also deletes everything about
an Orca id that has not been used for a year.

**Web Control** (from version 1.6.0), when you, as host or guest, turn it on for a Pod so a phone can
control it. There are two ways to reach the phone:

- Same Wi-Fi: Orca runs a small server on your home network, and the phone on the same network
  reads the Pod (the now-playing track, the queue, who added each track) and sends controls and
  searches straight to your computer. Nothing goes to us or over the internet. The server is up
  only while you have Web Control on, and it needs the token in the QR code.
- Any network: the phone reaches your computer through Orca's report service relay,
  `api.orca.watchthelight.org`, run for us by Cloudflare. Your controls and the text you search go
  through the relay, which can see that control metadata in transit; no audio ever does, and the
  relay keeps nothing. The room needs the token in the QR code, serves one phone at a time, expires
  on its own, and stops the moment you turn Web Control off or close the Pod.

In both ways the phone can do what you can do in the Pod: play, pause, skip, seek, change the queue,
and search and add tracks. Web Control is off until you turn it on.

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

- Sign out of TIDAL in Settings at any time. Spotify has no sign-in in Orca.
- Remove your picture in Settings; Orca then uses your color again.
- Switch usage counts off, or never switch them on.
- Turn Web Control off in a Pod, or leave it off; it is off until you turn it on.
- Turn the live sky off in Settings, or leave it off; it is off until you turn it on. Clearing the
  place stops it using one.
- Turn lyrics off in the Lyrics panel or in Settings, or leave them off; they are off until you
  turn them on. Orca then asks lrclib.net for nothing.
- Turn the Discord status off in Settings, or leave it off; it is off until you turn it on.
- Sign out of Discord in Settings, Profile. Your picture then stays until you choose another.
- Disconnect Liminal in Settings, Profile: Orca forgets the address and the copy of your public
  profile, and puts your own name and picture back. "Stop using Chrome" or "Sign out" stops
  Orca reading the page. Sign out on Liminal itself to end your browser sign-in. You can also
  turn off remote debugging in Chrome.
- Keep our time together on Orca's service: off unless you turn it on in Settings, Friends.
- Turn friends, online status or the Pod listing off in Settings. "Forget my Orca id" deletes
  your Orca id and everything kept about it, on the report service and on your computer.
- Delete Orca's folder (above) to remove everything Orca kept on your computer.
- Ask us to delete a report you sent: write to orca@watchthelight.org with the reference Orca
  showed you after sending it.

## Children

Orca is not made for children under 13, and we do not knowingly receive reports from them.

## Changes

When this policy changes, the new one comes with the next version of Orca, and the change is
listed in its release notes. The date at the top says when it last changed.
