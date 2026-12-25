<!-- <wtl> project: orca | file: CHANGELOG.md | author: watchthelight </wtl> -->
# Changelog

Notable changes per release. Versions follow semantic versioning once the first prerelease exists.
Protocol-breaking changes are called out under their own heading.

## 3.1.54 - 2026-12-25

- Pods correct songs less often on a busy computer. A small difference now has to show up twice before Orca moves a song, and Orca rests when moving it does not help. In a simulation of busy computers, corrections fell by more than a third.
- A Pod no longer skips a song when YouTube Music, Apple Music or SoundCloud changes its artist or length while it plays.
- YouTube Music keeps playing when you mute it in Orca and minimize its window.
- The volume Orca shows for YouTube Music now matches the slider on its page.
- If somebody without YouTube Premium gets a long ad, the Pod waits up to five minutes so everyone starts together. Hosts can press "Start anyway".
- A Qobuz track that loads too late is held paused and leaves the queue in Qobuz alone.

## 3.1.53 - 2026-12-22

- A freshly started TIDAL could play its first song silently. When the Windows volume mixer still showed 0 for TIDAL, Orca kept that 0. It now keeps the volume set in TIDAL. If you set TIDAL to 0 yourself, it stays silent.
- If Orca is installed, opening a downloaded copy of Orca no longer takes over `orca:` links. They keep opening the installed one.

## 3.1.52 - 2026-12-20

- Pod hosts can turn off "Ask before letting anyone in" to let guests join automatically with a valid link or code. In a listed Pod, anyone who can see the listing can then join without asking. Refreshing the listing keeps your choice. New hosts start with approval on.
- TIDAL now follows disc and track order when loading albums. Orca skips to a song only when it knows its place in the album. It also waits for the mixer during startup and applies the same volume again after a player restart.
- Restarting YouTube Music, Apple Music or SoundCloud closes only the player tab. If you have several tabs open for the same service, close the extras and try again. Orca stops showing stale playback and ad status when the page stops responding.

## 3.1.51 - 2026-12-20

- Spotify libraries keep the first copy of each liked song, playlist and saved album when pages overlap. Repeated songs in a playlist stay in order. Search skips local and unavailable tracks.
- If Spotify loses its connection while loading more tracks, the tracks you already loaded stay visible. Use Show more to retry. Add all continues past pages with no playable tracks.
- Discord Sync checks both players against their reported positions and offsets. Install this update on both computers for the new checks. The singer can see whether Windows detects an active Discord mic session. Orca reads no microphone audio.
- Listeners can keep Discord Call Debug open to supply the incoming jitter buffer. Orca follows sustained buffer changes up to a total automatic delay of two seconds. `Delay estimated` means some timing information is missing. `Players synced` confirms player timing only. Orca cannot hear when a voice reaches you.

## 3.1.50 - 2026-12-20

- If the host briefly locks the Pod queue, Orca now leaves the guest's Spotify additions from that interval in Spotify. Capture resumes from a fresh snapshot when the host unlocks the queue.
- Orca remembers which Spotify entries it has seen in this Pod after a reconnect, a failed read or turning capture off and on. You can still add another copy of the same song.
- Spotify queue capture remains off by default in Settings > Music player. Queue reads and track lookups passed with Spotify desktop. Transfer and removal were tested with simulated entries.
- Player support, Pod protocol and sync timing are unchanged from 3.1.49.

## 3.1.49 - 2026-12-20

- Orca follows Windows text size when it opens or regains focus. Text and controls grow together as space allows. Enlarge the window to fit more of the requested size. The compact player keeps its fixed size.
- Turning off Windows animation effects during a switch to or from the compact player now finishes the switch immediately. Next and Mute stay separate in narrow Pod windows.
- Add tracks keeps results visible while a new search loads. Fast scrolling no longer leaves blank rows. Late replies no longer replace newer searches or undo a confirmed like.
- The cover and sky fade together. Restoring a maximized window after a display change brings the title bar back within reach.
- Discord presence retries failed connections and handles quick changes to the sharing setting. The restart check with Discord is still open.
- Player support, Pod protocol and sync timing are unchanged from 3.1.35.

## 3.1.35 - 2026-12-19

- Update both computers for Discord Sync. When the host and guest choose Sing or Listen, Orca checks Pod timing against UTC(NIST) and Cloudflare. Both time services see your IP address. Orca leaves your system clock alone and uses Pod timing if the checks fail or disagree.
- Voice arrival is still an estimate. Hover over a missing Ping or Buffer reading for help with Discord Call Debug.
- Friends and Join a Pod refresh while visible. Failed refreshes remove stale hosting and join options. Hosts send listing changes in order when a Pod closes.
- In Add tracks, open Your library to search playlists by name or owner across pages. Press Refresh after adding a playlist in Spotify. A failed album request no longer hides playlists.
- Restored the Spotify track lookup used to move new manual queue entries into a Pod on affected desktop builds. Orca still checks that the Pod accepted the exact entry before asking Spotify to remove it.

## 3.1.34 - 2026-12-19

- Update both computers for Discord Sync. Choose Sing or Listen. One person sings at a time, and the next singer takes over on the next track. Duet has been removed.
- Manual offset now stays set through Resync and preset changes. If the music reaches you before the singer, increase your offset and press Resync. A positive offset plays the music later on your computer.
- Discord Sync shows the applied manual offset separately from automatic delay. Orca now checks Discord's call window directly for timing. Delay estimated means some call readings are missing. Voice arrival remains an estimate.
- The Sync panel shows how much recent clock offset readings vary. Discord presence retries a stalled connection.
- Liminal shows co-fronting names together in Pods and Friends. Diagnostics remove more private member details and credentials.

## 3.1.29 - 2026-12-19

- Update both computers for Discord Sync. Choose Sing on one and Listen on the other. Orca adjusts the listener's music as the singer's player drifts ahead or behind.
- The live graph shows each delay adjustment, Discord ping and the jitter buffer when available. Players synced confirms reported player timing. Use the speaker icon to enable a short dial-up cue for this Pod.
- Orca checks which outputs the players use and estimates extra delay for recognized Bluetooth profiles. Participating clients share a timing flag and an output allowance. Device names stay local. Voice arrival remains an estimate. No microphone access is needed.
- The live Friends audit verified offline status, reconnects, picture visibility and removal across three isolated clients.

## 3.1.24 - 2026-12-19

- Spotify albums open again on desktop builds that omit the usual album lookup. Verified all 24 tracks of C418's Minecraft - Volume Alpha, including the last page.

## 3.1.23 - 2026-12-19

- Update both computers and create a fresh Pod. Ask to join and Orca links can use a relay both sides can reach, even when their first choices differ. Orca also retries direct connections and recovers missing relay routes after a disconnect.
- Discord Sync adds Sing, Listen and Duet. Solo singers and pairs rotate with the track. Listeners can follow the singing with a local music delay. Choosing a part shares your role and rounded ping with the Pod.
- A one-minute graph shows music delay and Discord ping separately. Orca reads available call timing on Windows without microphone access. Timing is an estimate.
- Track rows keep their position as search and library results fade in.

## 3.1.22 - 2026-12-19

- If Ask to join or a Pod link times out, update the host first and create a new Pod. Orca now checks which public relays answer over HTTPS before it picks one for invitations. Guests can still connect directly.
- In Settings > Profile, follow your signed-in Liminal system without a public profile address. You can use Orca's separate window or choose Chrome 144 or later. Sharing needs your permission. It stops when the window closes, the reading fails or the system changes.
- Orca checks all member pages seen by the Liminal window and reads active front entries alongside member flags. Friends clears an old group picture when the current front has no picture.
- The window follows display changes more closely. Settings and the sky dial prepare more of their first animation in advance. This can add time at startup. A short pause can still occur when closing the dial at night.
- Search ignores late results after a service switch. Orca remembers manual matches across restarts and distinguishes clean and explicit versions. Spotify artwork follows the visible rows. TIDAL skips unreliable album positions.
- Signing out discards late account replies. Diagnostics omit more private data. Leaving a Pod clears pending chat, reaction and phone control requests.

## 3.0.3 - 2026-12-18

- The sky dial now prepares its opening, stars and Milky Way ahead of time. Colors ease together as you turn or reverse the dial. Midnight stays selected. A click during startup can still wait for graphics preparation.
- Spotify listeners can turn on "Move new Spotify queue additions to my Pod" in Settings under Music player. The switch starts off. Once connected, queue a track manually in Spotify to share it with the Pod. Existing entries and recommendations stay in Spotify.
- Orca checks that the Pod accepted the track before asking Spotify to remove that exact entry. If the entry is ambiguous or Spotify is unavailable, check both queues. Queue reading was checked live. Transfer and removal were tested in simulation.

## 3.0.0 - 2026-12-18

This update includes the native window fixes and all the new Pod features in one release.

### Added

- SoundCloud as a sixth player, opened in an Edge app window of Orca's with a profile of its
  own that is kept, so you stay signed in. Orca asks SoundCloud's own page to load, search and
  control tracks, as for the other web players, and follows `on.soundcloud.com` share links.
  No SoundCloud API or key is used (docs/decisions/0026-soundcloud-through-its-page.md). A peer
  older than 3.0 reads the new service name as "other" and finds the track by its text, so the
  protocol minor does not change for it.
- Liminal profile sync: in Settings, Profile, give Orca the address of your public Liminal
  profile, or sign in to Liminal in the window Orca opens for it, and who is fronting can
  stand in for your name and picture. When several people front together, their pictures
  share the circle and the first person supplies the name. Disconnecting puts your own back. It fails quietly if
  Liminal changes (docs/decisions/0027-liminal-profile-sync.md).
- A Sponsor button in Settings, Help and about, beside "Show licenses". It opens
  watchthelight's GitHub Sponsors page.
- A Balance button in the Pod's queue, beside Shuffle and Repeat, and on the phone page: it puts
  the tracks to come in turns by who added them, so everybody gets equal turns. The track that
  plays and the next one stay where they are, and each person's tracks keep their own order.
  The host works the order out, so every side shows the same queue. It is off, with the reason
  as its tooltip, when the host has locked the queue, when one person added everything, when the
  queue is in turns already, and when the host's Orca is older than 3.0
  (docs/decisions/0028-queue-balance.md).
- Synced lyrics, like the ones Spotify shows: a panel of the Pod whose list scrolls with the
  track and lights the line being sung, for every member of the Pod who turns it on. Off
  until you turn it on. While it is on, Orca asks lrclib.net (no key, no account) for each
  track's lyrics with its title, first artist, album and length, and shows nothing when the
  service has none (docs/decisions/0029-synced-lyrics-from-lrclib.md). Nothing about lyrics
  goes over the Pod's connection, so Pods with older versions are not affected. The privacy
  policy says what is sent. For the native interface only: the lyrics button is in the Pod's
  controls and the switch is in the panel.

### Fixed

- The dial follows display refreshes. Orca prepares the night sky ahead of time and draws
  the stars together on the GPU. Golden Hour and Dawn blend when the dial crosses the horizon.
- Nested Settings pages now fade and blur when opened or closed.
- Late lyrics and Liminal replies no longer replace the current selection. Orca forgets the
  cached profile when it stops being public and protects the original picture if backup fails.

- The website, https://getorca.online, is dark whatever the browser's colour setting is.

### Protocol

- Minor 9 adds the action `balance`. The answer is the `reordered` event every version reads, so
  older guests in a Pod with a 3.0 host see the new order. A guest of 3.0 asks only a host of
  minor 9 or later.

## 2.6.0 - 2026-12-17

### Changed

- The interface is native Rust: Skia drawing on Direct3D 12, in one program, in place of
  WebView2 pages. The pictures are meant to stay as they were: 128 screens of 2.5.6 and 2.6 were
  taken the same way in the test machine and compared (median 1343 pixels apart of 814,000).
  Measured in the test machine, 10 runs each (`scripts/vm/vm-perf.ps1`): the main window with
  its content is there after 679 ms against 1550 ms (the first window on screen, 2.5.6's small
  loading window and 2.6's main window, is at 468 ms and 463 ms); idle private memory is 136 MB
  against 274 MB; idle processor use is 0.1 percent against 18.9 percent of one core. System
  Informer over 6 runs (`scripts/probes/si-profile.mjs`): one process against seven.
- The program is built from `apps/native` and carries its own installer and updater. Copies of
  2.5.6 are offered it through "Check for updates", signed with the same update key.
- Help and about shows Renderer and Graphics rows where it showed WebView2.

### Added

- The installer (a copy named `Orca-Install.exe`) replaces an older Orca installed by a setup
  program: it runs that one's uninstaller, keeps your data, and Home says once that it did.
- A start that stalls or fails shows a Windows message box that says why, in place of the
  loading window staying up.

### Fixed

- Who has a track: the marks of friends who have it now show inside opened playlists and lists.
  2.5.6 left them grey.
- Discord status: Orca now tries each of Discord's local connections until one answers, and its
  log says whether it is connected or why not. When Discord stopped answering, 2.5.6 gave up
  without a word.
- An installer takeover, when the older Orca's own uninstaller is missing or fails, removes the
  old program file and uninstaller it left behind (never any data).

## 2.5.6 - 2026-12-16

### Added

- Orca can install itself for your Windows account. A copy of the program named
  `Orca-Install.exe` moves itself to `%LOCALAPPDATA%\Programs\Orca`, adds Orca to the Start
  menu and to Installed apps, and opens it. There is no setup window and no question. Removing
  Orca from Installed apps takes the program and its shortcuts away again and leaves your
  settings. The release still holds `Orca.exe` only: to install, rename a copy of it. By
  samboland.
- Settings, Updates: "Desktop shortcut", in an installed copy. By samboland.
- A website, https://getorca.online, with the download for Windows. Its source is in `web/`.
  By samboland.

### Changed

- The loading window opens with its mark, its words and its bar in place. It used to open
  empty and fill in. By samboland.

### Fixed

- The installation knows its own Start menu and desktop links when Windows gives a folder by
  its short name (`RUNNER~1`): it compares what the two names lead to, not their spelling. An
  uninstall would have left the links behind there.

## 2.5.5 - 2026-12-16

There is no 2.5.1 to 2.5.4.

### Added

- Transfer host. The host can hand the Pod to someone in it, for example before going to
  sleep: "Transfer host to <name>" in that person's menu. They are asked first ("<host>
  offered to transfer host to you", Accept or Decline), and their Orca starts hosting only
  when they accept. The queue, the track that plays and its place, the people and the chat go
  with the Pod, the others stay in it, and no player stops. A no, or no answer within a
  minute, leaves the host the host and says so. The new host can hand the Pod on or back.

### Changed

- Who has a track, in Add tracks, is answered much faster. Measured in a Pod of three on
  Apple Music, Spotify and TIDAL: every mark on ten results after 0.7 to 1.0 seconds, where it
  took 5.0 and 9.0 seconds (docs/evidence/e2e/who-has-timing.md). Each side now only says
  whether it has the track, asks its service about several tracks in one request where the
  service allows it (TIDAL and Apple Music), asks six things at a time where it asked two,
  and answers track by track. The marks fill in as the answers arrive.
- Add tracks asks about the results as soon as they are there. It used to wait 350 ms.

### Protocol

- Minor 8: the host can offer the Pod to a guest, and on a yes the Pod moves to that guest's
  Orca (docs/decisions/0024-handing-the-pod-to-a-guest.md). Everyone in the Pod has to run
  2.5.5 or later for it; with an older Orca in the Pod the menu item is off and says why.
  Older versions still join and play.

### Fixed

- A player that went on playing while the Pod's clock was unknown for a moment is corrected
  for drift again afterwards. Nothing set that going again before; it could only happen
  when a Pod moves to a new host.

## 2.5.0 - 2026-12-15

There is no 2.4.0.

### Added

- Qobuz as a fourth player. Orca starts the Qobuz desktop app ("Open Qobuz" in Settings, Music
  player), searches its catalog, loads the exact track, and plays, pauses, seeks and sets its
  volume through the app. Qobuz links can be pasted into Add tracks.
- Apple Music as a fifth player, through its web player. Orca opens music.apple.com in a
  Microsoft Edge window of its own ("Open Apple Music"), searches its catalog, loads the exact
  track, and plays, pauses, seeks and sets its volume through its page. Sign in to Apple in
  that window once: the window has a profile of its own that is kept, so you stay signed in
  when Orca is closed, started again or updated. Without a sign-in or a subscription Apple
  plays 90 seconds of each track, and Orca says that it is a preview. Apple Music links can be
  pasted into Add tracks.
- Add tracks shows, on every result and before it is queued, who in the Pod has that track:
  the pictures of the people whose player found it, a struck-through one for whoever does not
  have it, and a faint one where it is not known yet. Up to ten results in sight are asked
  about at a time.
- A player that Orca starts opens behind the window you are in, and the keyboard stays where
  it was. Spotify, TIDAL and the YouTube Music window used to come up in front.

### Protocol

- Minor 7: a side can ask the Pod who has up to ten tracks, and every side answers from its
  own player's catalog. The host passes the questions and the answers on. A side older than
  2.5 does not answer and is shown as not known, and a host older than 2.5 is not asked.

### Fixed

- Friends: the lists on the Friends screen and in Settings arrive as one and their rows ease
  in, the way search results do. They used to pop in group by group and push each other down.
- A friend's page: the numbers and the rest arrive together under the name. They used to show
  at the top for a few frames and then jump down when the picture came.
- Settings: every tab stands complete in its first frame. In Profile the picture buttons used
  to come in late and push "Use my color instead" and what is below it; the sign-in rows in
  Music player and the switches in Privacy did the same.
- Text no longer changes width a moment after a screen opens: the fonts are loaded before the
  first screen is drawn.
- Add tracks: the rows no longer move down and back while a second search runs, and a row keeps
  the room of its heart and playlist buttons before they are there.
- Join a Pod: the line under a friend's Pod keeps its height when its words arrive.
- Your library: the first playlists of a long list no longer show a broken picture. Orca kept
  96 covers and let the oldest go even while it was still on its way to its row; with a
  hundred playlists drawn at once, the first two lost theirs. A cover that is on its way or
  was just asked for is kept now, there is room for 300, and a cover that cannot be drawn
  shows the plain tile and is asked for once more.
- YouTube Music: Orca now sees what a small correction of the player's place did (a new place
  is passed on when it differs by 60 ms, where it took 400), and a track loads and starts while
  the window is hidden or was minimized before its first track. Neither change has been run
  against YouTube Music itself yet; both were measured on Qobuz and on Apple Music.

### Changed

- The privacy policy names Qobuz and Apple Music, the Apple Music window's profile, and that
  the tracks you look at in Add tracks are asked of everyone in the Pod.

## 2.3.0 - 2026-12-15

From the design review of 2.2.0 (docs/design/audit-2.2.0.md) and a review of every movement
in the window.

### Added

- The night sky is the real one: 8874 stars from ESA's Hipparcos catalog and the Milky Way from
  NASA's Deep Star Maps, where they stand over your place at this moment, turning with the
  earth. They come out only in full dark. Finer maps for large and sharp screens (17.5 and
  60.8 MB) are fetched once from Orca's own service on the first start, as a step of the
  loading window ("Night sky ready"), and kept on disk.

### Fixed

- Pod chat: what you type while a message is on its way stays in the field, and so does a
  draft when the chat is closed and opened again. The list no longer jumps to the newest
  message while you read further up.
- Small text (times in the queue, a player's state, the version) reads on every sky. At sunset
  and under the high blue it was too faint, most of all on the row that plays.
- A skip in a long queue no longer stalls, a row you carry keeps up with the pointer, and a
  playing track no longer makes the window work on every frame.
- Search results in Add tracks show as soon as they are there. They used to wait for their
  covers and then rise one by one, and a row could be pressed before it was seen.
- Back and Escape give the keyboard focus back to what opened the chat, Sync, Phone, the
  policies and the friend settings.
- Saving your name says "Saved" once and moves nothing below it.
- With reduced motion a new cover appears in one cut.
- A track is no longer called unavailable for someone whose player was still starting when
  it was looked up. It stays "looking" and is asked about until the player answers. In 2.2.0
  it could stay unavailable for the whole Pod.
- The sun dial no longer stands still for a moment the first time it is opened after Orca
  is installed or the browser under it is updated (12 of 110 pictures missed before, none
  now), and turning the sun no longer stops once in a turn (a pause of 14 to 28 ms before,
  under 3 ms now). While you turn the sun across the horizon the text changes colour in one
  step, where it faded.
- A player that was minimized, or closed to the notification area, no longer stays up over
  what you were doing when the track changes. It is put back the moment it comes up. This
  happens with a Spotify or TIDAL that was started outside Orca, whose tracks load through a
  link: "Restart" on Spotify's row on Home makes Orca load them without the window moving at
  all.
- Ending or leaving a Pod shows the Pod's recap before Home, if a track played. Until now
  the host who ended it and a guest who left never saw it.
- With the queue hidden, opening Pod chat, Sync or the phone panel moves the cover aside in
  one movement. It used to jump there, by up to 432 px in a large window.
- "Clear queue" asks with Cancel where you pressed and "Clear queue" beside it. The question
  used to move the button by 6 px, and a double click cleared the queue.
- Add tracks: the note under the results keeps its place when you change the tab, and an
  album, a playlist or an artist takes the list's place in one fade. Back returns to where
  you had scrolled to, with the keyboard on what you had opened.
- A dialog that is answered (Remove friend, Close window, End Pod and quit, Send logs, the
  crash report) fades out and gives the keyboard back to what opened it. It used to be cut
  away.
- Home: what can be done about the player ("Open", "Restart") stands on the player's row.
  As a line of its own it pushed Create a Pod down by 18 px when it came.
- Now playing: the title and the artist change together, and the cover keeps its size when
  a track has no heart and when the last track ends. It used to grow by 11 and by 16 px.
- Reactions: pressing one no longer dims all four. Only the one pressed waits, and only when
  its answer is late.
- Let in: the request stays as it was until the player has taken its place. For a moment it
  used to show the Pod code. After Decline the code takes the request's place where it stood.
- Friends: reading the list again marks the friend whose line changed for a moment, and
  everybody keeps their place.
- Mute and repeat show their new state in the frame of the press.
- The phone panel: the two ways to connect and the code take each other's place in one fade.
  The code used to slide in part by part.

### Changed

- The chat button counts what was said since the chat was last open, up to "9+", where it
  showed a dot. The count goes when the chat opens. A number that goes up does not pulse.
- Settings: the first page gets the same soft arrival as the ones after it, and saving a
  place in Sky moves nothing under it.
- A track saved to your library is confirmed by the word alone, without the ring around the
  heart.
- Settings, Sky: the place stands under "Follow the sun", and latitude and longitude keep
  their names when filled in.
- Settings, Friends: when the friend settings cannot be read, the pane says so, with Retry.
- Sync: the preset, the settings and Resync come first, the measurements after them.
- A guest's menu says whom a right is about: "Guests can change the queue".
- Reaction buttons keep their width when a count appears, and have rounded corners.

## 2.2.0 - 2026-12-15

### Added

- YouTube Music as a third player. Orca opens it in a Microsoft Edge window of its own ("Open
  YouTube Music" in Settings, Music player), searches its catalog, loads the exact track, and
  plays, pauses, seeks and sets its volume through its page. YouTube and YouTube Music links
  can be pasted into Add tracks. Sign in to Google in that window for Premium.
- Advertisements: YouTube Music without Premium plays them before some tracks. The Pod waits
  for them, up to a minute more, and everyone sees "Playing an ad" under that person's name and
  "Waiting for an ad to finish" beside End Pod. Orca never skips or mutes them.

### Protocol

- Minor 6: a side says when its player plays an advertisement, and the host tells everyone. A
  side older than 2.2 skips it, and shows a YouTube Music listener as "Another player".

### Fixed

- A track that a player could not look up while it was busy, loading the first track of a Pod
  for one, was marked unavailable for good. Orca now asks again a few seconds later.

### Changed

- The panels beside the cover (the queue, Pod chat, Add tracks, Sync and Phone) open and close
  with one motion: the one arriving fades in as the one leaving fades out, in the same place.
  Pod chat had none. Reduced motion turns it off.

## 2.1.2 - 2026-12-15

2.1.1 was built but not released; everything it had is here.

### Added

- Pod chat: the chat button in the player's controls opens the chat in the queue's place, where
  everyone in the Pod can write, with each person's picture and name. It travels over the Pod's own connection, nobody
  keeps it, and it is gone when the Pod ends or you leave. It needs Orca 2.1.2 or later on the host.

### Changed

- Friend settings have a page of their own in Settings, Friends, and a friend's page opens with
  the same quick blur as the other Settings pages; each friend row shows that it opens.

### Fixed

- A track that fails to load is tried once more by itself a few seconds later, and a player
  that ran off the end of a track while the Pod was still in it gets the track again, once.
  Only a track that still won't load is reported as unavailable. Resync stays for when what you
  hear doesn't match what the player shows.
- At dusk the sun dial's sun no longer looks cut off: the crescent fades in.
- Collaborators can commit on branches; only main requires the owner's identity.

## 2.1.0 - 2026-12-15

### Added

- Friends in Settings: this month's Pod time and the friend you listened with most, each
  friend's streak and last Pod together, and a page per friend with hours together, Pods, the
  first time, songs you both loved, the streak, and top tracks and artists.
- "Keep our time together on Orca's service" (off until turned on): with a friend who turned it
  on too, the time together follows you to another computer. Turning it off or removing the
  friend deletes it. Without it, the numbers are this computer's own count.
- Reactions in a Pod: love, fire, funny and wow on the track that plays, also from the phone.
- Notes on a song you add, shown to everyone when it starts.
- A recap when a Pod ends: songs played, the top three, the most-reacted song, who added what.
- The phone page wears the window's live sky, ink and cover light, and follows it as it changes.

### Changed

- Remove deletes the time together for both friends; the question says so.
- The privacy policy says what "Keep our time together" stores, and where reactions and notes go.

### Fixed

- The "Saved" note in Settings no longer covers the first line of Friends, Music player, Sky,
  Privacy and Updates: it stands at the right end of the category's title row.

### Protocol

- Minor version 4: reactions and notes. A 2.1 copy and a 2.0 copy still share a Pod (minor 3);
  reactions and notes are off between them, with the reason on the buttons.

## 2.0.2 - 2026-12-15

### Fixed

- Friends saw "Orca listener" where they should have seen your name. The name went to the
  friends service only when friends were turned on, and the intro asks about friends before it
  asks your name, so the service kept no name; a later name, a new name or a new picture never
  reached it. Orca now sends your name, color and picture at every start and after every change
  while friends are on, so friends always see the current ones. A name kept wrong by 2.0.0 or
  2.0.1 is mended at the first start of 2.0.2.

## 2.0.1 - 2026-12-15

### Fixed

- The picture page, in the intro and in Settings, shows its ways to a picture as one stack of
  buttons of one width, with their own padding: the music services' and Discord's. "Use my
  color instead" and "Sign out of Discord" stand on their own quiet line under them.
- The Pod's row of people says "Invite someone" where it said "Invite one more", from the days
  of smaller Pods, and the button goes when the Pod is full at eight.
- The tray reads every guest of a Pod: it says "Reconnecting" or "Disconnected" when any guest
  is, where it read only the first, and "Waiting for someone to join" before anybody is in.

## 2.0.0 - 2026-12-14

### Added

- Orca in your Discord status, off until you turn it on in Settings (Privacy) or in the intro:
  Orca with its icon, and "In a Pod" with the head count as "3 of 8" while you are in one. Only
  counts, never a track or a name. It goes to the Discord app on your computer, and Orca carries
  on unchanged when Discord is not running (docs/design/discord-presence.md).
- Your Discord profile picture as your picture, off until you pick it in Settings (Profile) or
  on the intro's picture page, which offers it beside the music services' pictures. Discord is asked only who you are (`identify`), and Refresh
  takes the picture again after you change it in Discord. When Discord or the network is out,
  the last picture stays and the reason is said beside the button.
- The intro asks whether to use friends, with the same consent line as Settings, and keeps a
  choice made in 1.9.
- A name changed in Settings shows at once in the Pod you are in, as host or guest, through the
  profile message every version of the protocol has. Saving takes one press of Save or Enter.
- Mute, by the volume in a Pod: silences your own player on this computer only, in the Windows
  mixer. The player goes on playing on the Pod's timeline and nothing is sent to the others, so
  the music comes back in time when you unmute. Your volume is kept, a new track stays muted,
  and the mute comes off when you leave the Pod (docs/design/local-mute.md).

### Changed

- Settings is a list of seven categories (Profile, Music player, Sky, Friends, Privacy, Updates,
  Help & about) beside one pane. Every category shows at 880 by 600 and its controls need no
  scrolling; long texts scroll inside the pane. Friends opens its own category, the update
  button opens Updates, and Back returns to the screen, place and control you came from. A typed
  place for the sky must be two numbers in range or both empty, and a refused one is said beside
  the fields with the last good place kept. A setting that could not be read says so with Retry.
  Clear matches is disabled during a Pod, with the reason under it
  (docs/design/settings-2.0.md). One category's page gives way to the next in place with the
  quick blur, without moving, and the chosen row's ground glides to the new row. The phone
  panel's QR page and its two choices land with the intro's page motion, forward and back.
- The intro's privacy page is short: its heading, the two switches and the line that links the
  terms of use and the privacy policy, which say the rest.
- Everyone sees the whole intro once on the first start of 2.0, people updating from 1.x
  too, and never again unless they reset Orca. Checked in the test machine on a new profile and
  on a profile that 1.9.0 had finished its intro on.
- The intro's picture page stands on the middle line, and offers a sign-in for TIDAL beside the
  one for Spotify. A sign-in this build cannot make is shown disabled, with the reason.
- A Pod holds eight people, up from three (docs/decisions/0019-eight-person-pods.md). With
  four or more the row of people shows pictures only. Orca 1.9 and 2.0 do not share Pods: the
  older copy is offered the update.
- The sun dial has one switch between the sky and the cover of the track that plays, named by
  what the next press does: "Hide the sky" or "Show the sky". The picture button in the dial's
  corner is gone.
- The phone panel, once Web Control runs, shows only the code, the address for a phone that
  cannot scan, and Stop. What each way of connecting sends is still said before it starts.
- A window on a fast display that is not the main one draws at that display's rate: 165
  pictures a second where it drew 60, measured on a 165 Hz display beside a 60 Hz main one
  (docs/design/sun-dial-frames.md).
- The sun follows the hand on the dial with a little give, and comes to rest where it is let
  go.

### Fixed

- Text on the Pod screen can be read at sunrise and sunset with the cover not lighting the
  window. The sky turns from its light side to its dark side at the horizon, so one foreground
  reads on all of it: the dark ink on the six colours of the last light stood at 8.4 down to
  5.4 to 1, where 1.9.0 had 8.4 down to 1.3 (docs/design/live-sky.md). Passed simulation. While
  the sky turns, in its 2 s fade or 150 ms under a hand, it passes colours no ink reads on.
- "Show the sky" and "Hide the sky" in the sun dial stand in the middle under the kind of
  light, clear of the hour marks and the ring, in all 30 measured sizes and scales
  (docs/design/sun-dial.md).
- The sun dial missed frames while the sun was dragged: every frame restyled the whole window
  (270 elements) to repaint the sky. The sky's colours now go only to the few places that draw
  them (11 elements a frame), and on a computer with a graphics card at 165 Hz no frame was
  missed in the measured drags; the longest task fell from 47 ms to 8 ms
  (docs/design/sun-dial-frames.md).
- The music player menu on the start screen let the screen show through at night and over a
  cover, so "Create a Pod" stood across its choices. Its ground is solid in every tone.

## 1.9.0 - 2026-12-14

A sun dial in the title bar turns the sky by hand, the day is blue, the night has stars, and the
window's own buttons are Orca's.

### Added

- The sun dial: a small button in the title bar opens into a clock face of the day with the sun
  on its ring. Take the sun and turn it, and the light behind the window follows on the spot.
  Arrow keys, Page Up and Page Down move it too, Escape closes it. "Back to Sunrise" (or
  "Follow the sun") gives the sky back (docs/design/sun-dial.md).
- A time of day set on the dial is kept on this computer until it is given back. It works
  without a place: the dial then turns through an even day, sun up at six and down at six.
- Stars: once the sky is all but black, stars come out, the bright ones first. They are the
  same stars at every start.
- "Light the window with the cover", in Settings under Sky and on the dial: turned off, the sky
  stays behind the window while a track plays. It is on unless you turn it off.

### Changed

- The day is blue. With the sun high the sky is the blue of a clear day, and text and controls
  take a deep blue with it. The warm cream stays what the morning is, and what Orca starts
  with.
- The light is on the sun's side: left in the morning, at the top at noon, right in the
  evening.
- The night goes to near black, where it stopped at a deep blue.
- Minimize, maximize and close are drawn by Orca, small and square, in place of the Windows
  glyphs.

### Fixed

- The live sky changed in one step each minute where it was meant to fade over two seconds,
  and turning the Sky switch cut instead of fading. It fades now, and text and controls change
  over at the middle of the fade (docs/design/live-sky.md, "Updating").
- The privacy policy shown inside Orca has the three facts corrected after 1.8.3: the live
  sky's version, Web Control for guests, and the name of the update setting.

## 1.8.3 - 2026-12-14

The sky behind the window can follow the real sun, a guest can use a phone as a remote too,
going into a Pod is one movement, and Orca has type of its own.

### Added

- The live sky: with "Follow the sun" on, the light behind the window follows the sun where
  you are, from daylight through sunset to night (docs/design/live-sky.md). It is off until
  you turn it on. It needs a place: Windows' location, read once when you press the button,
  or a place you enter in Settings. The place stays on this computer.
- The intro has a page for it. Somebody new sees it with the rest of the intro. Somebody who
  finished an earlier intro sees that one page alone, once, on the first start of this
  version.
- Web Control for guests: a guest in a Pod has the phone button too. The phone can do what
  that guest may do, no more: where the host has locked the queue or playback, the page says
  so and the controls are off (decision 0016, "Guests, since 1.8.3").
- Orca ships three typefaces of its own and no longer draws its text in the system face:
  DM Sans for everything read at text size, Cormorant Garamond for large titles only, DM Mono
  for codes and measured numbers (docs/design/typography.md). Nothing is fetched; the license
  texts are in the third-party notices.

### Changed

- Creating or joining a Pod has no "Connecting" screen. The button you pressed says
  "Connecting" when it takes longer than a moment, with Cancel beside it, and the Pod then
  takes the screen's place in one crossing. A Pod that is there at once simply arrives. A
  failed join returns to the code field with the reason (docs/design/motion.md, "Screens").
- Screens cross over each other in one place where they used to cut and fade in.
- Nothing is set smaller than 12 px. Screen and panel titles are 18 px semibold.

### Fixed

- Settings: the Sky section's heading stood out of line with the others.
- The intro's sky page pointed at a field "below" that the page does not have.

## 1.8.2 - 2026-12-14

Corrections after a review of 1.8.0 that set out to break it. Every defect it named was there.
No new features. docs/design/audit-1.8.2.md has the table and what was measured.

### Fixed

- Phone page: an add whose answer was lost turned into "Added" as soon as anyone's copy of
  that track showed in the queue. "Added" is now said only on the Pod's yes to that request.
  A lost answer says "No response. Check the queue before retrying." and stays.
- Phone page and desktop: a second press on a button whose add was unanswered, or that still
  showed "Added", sent the track again. It sends nothing now. The same holds for Remove on the
  phone and for "Add all".
- Desktop queue: after two quick moves of one track, the place asked for last was announced
  even when the host refused that move. A move is said once, when nothing of yours is
  unanswered, with the place the host's list gives. The engine's view now counts this side's
  unanswered queue changes for that.
- Desktop queue: when two neighbours changed places, the wrong one could be named as moved.
  It says "Low tide and Night drive changed places" and marks both rows.
- Desktop queue: your own "Clear queue" was announced as tracks removed by someone, and
  another listener's shuffle went unsaid for a moment after your own.
- Phone page: results of an earlier search stayed usable after a later search failed. A failed
  search clears them, keeps what you typed and offers "Try again".
- Phone page: a title with a quotation mark cut the names of its buttons short. Rows are built
  without writing a title into markup, and the page's one script runs by a nonce that is new
  for every response, so nothing a title carries can run (decision 0016).
- Phone page: only the first 50 upcoming tracks were shown, with no word about the rest. All
  are shown and the heading counts them. When a queue is too long for one answer through the
  relay, the page says how many of its tracks it shows.
- Phone page: the play button flipped back and forth when a state arrived before the answer
  to its own command.
- Relay: a command the phone was told got no answer could still be carried out later. It is
  dropped when the wait runs out. This reaches phones when the relay is deployed.
- Friends: "Request sent" was said when the service answered that the two are friends.
  "Cancel request" on a list older than their yes ended the new friendship: the list is read
  first, and the page says "Sam accepted your request. You're friends now."
- Settings: a switch stayed flipped when its save failed, and a usage choice that could not be
  saved gave no reason.
- The focus ring of a queue row is the row's own size and corner.

### Changed

- Settings lists a service under Sign-in only if it has a sign-in. Spotify's row is gone. Its
  state and its Open button are under Music player.
- Wording across the app and the phone page: what happened, then the next step.
  docs/design/wording-1.8.2.md lists every sentence before and after.
- A queue row's Remove and Move to top buttons are named with their track for screen readers.
- The phone page is tested on every commit (`apps/desktop/src/webcontrol-page.test.js`, the
  page as shipped against a made-up Pod). Before, only a probe run by hand looked at it.

## 1.8.1 - 2026-12-14

### Fixed

- In the released program, everything Orca asks of the Spotify and TIDAL apps themselves
  failed: loading an exact track, search, the library, liking, and play, pause, seek and
  volume through the app. The library said "Spotify did not answer (unexpected answer from the
  provider: the page threw: SyntaxError: Unexpected token ';')". Every release from 1.5.5 to
  1.8.0 had this, and no development build did. Since 1.5.5 the release build tangles the
  player scripts before it embeds them, and what came out was several statements where Orca's
  call needs one function. The build step now writes one expression, calls nothing of the
  player to check it, and fails the build when the result does not parse inside Orca's call or
  is not the script's function. A test runs the step and calls its output the way Orca does.

## 1.8.0 - 2026-12-14

Two people can change the queue at once and each sees what happened to their change. No new
features.

### Changed

- The queue draws the host's list with your unanswered changes replayed on top, by the id of
  each row. A track you drag stays under the pointer while someone else adds, removes or moves
  tracks, the list scrolls when you hold a track at its edge, and Escape cancels a drag from
  anywhere in the window.
- A change you make is not called done before the host answered. A row that waits longer than
  180 ms dims and says "Waiting for host". "Added" stands on a track only after the host took
  it, and a slow add says "Adding" first. A refused change goes back and says why.
- The queue says who did what: "Kai added Weightless", a removal, a move, a shuffle. A row that
  just arrived or moved is marked for a moment. Screen readers hear the same lines.
- A refusal names a lock only when the Pod shows one. "The host has locked the queue" or
  "playback" is said when that is the case, and "The host did not allow that" otherwise.
- Friends: "Send request", "Request sent" and "Cancel request" replace "Ask", "Asked" and "Take
  back". "Ask to join" still asks a host for a place in a Pod. A request that was sent stays
  sent when the list cannot be read again afterwards, and the screen offers Refresh.
- The menu on a guest is called "Guest options". Its two permissions stand under "All guests",
  and removing names the guest.
- Web Control in the app: the panel uses the app's own type and buttons, and what each way of
  connecting costs stands under its button before you choose.
- Web Control on the phone: one page text for both ways of connecting. The heading is "Orca".
  A change by someone else touches only its own rows, so a tap or the keyboard focus is not
  lost. Playing a row now and removing it are two targets of at least 44 pixels. The page
  keeps clear of a phone's notch and home bar on every side.
- The soft text over a cover (artist, times, labels) is a little stronger, 85 percent of the
  main color instead of 82, so that it holds 4.5 to 1 against the brightest cover too.
- Group labels in Friends and under Join a Pod are the small labels Settings uses. They were
  drawn larger than the title of their screen.
- Words: lines that repeated their control are gone from Settings, the intro and Web Control.
  Track matches reads "Orca saves matches between Spotify and TIDAL tracks on this computer."
  The question before an update during a Pod says who is affected: a host ends the Pod for
  everyone, a guest leaves it.

### Fixed

- A guest's line in the host's view was cut 16 pixels short ("Reconnect...", "Invite one ...").
- A drop was lost, with rows left pushed aside, when the host locked the queue or the carried
  track was removed during a drag.
- A move was announced as done before the host answered, and again when it was refused.
- The phone page called a track "Added" at the tap, also when the Pod refused it. On the home
  network it went by the HTTP status, which is 200 for a refusal too. It now reads the Pod's
  answer. A refused add says "Not added" beside its button. An add whose answer was lost says
  to look at the queue first, and turns to "Added" by itself when the queue shows the track.
- The phone page rebuilt the whole queue on every change and played every row's entrance again.
- A search that failed on the phone looked like a search with no matches.
- A request from the phone that got no answer left its button waiting for ever.
- "Copied" was shown after a copy that Windows refused, in Friends and in Settings. A refused
  copy now says so and selects the text, so that Ctrl+C takes it.
- About named PolyForm Noncommercial 1.0.0 as the license. This version is under the Orca
  Source License 1.0, and a test now holds the line to the LICENSE file.
- A search the service refused told Spotify listeners that their account must be on the user
  list of Orca's app. That requirement went away with the search through the Spotify app.
- The Friends form went by the English text of its own notice to decide whether to clear the
  code field.

## 1.6.2 - 2026-12-14

Control a Pod from your phone.

### Added

- Web Control: a host can turn on a page that controls the Pod from a phone, opened by a QR code.
  Play, pause, skip, seek, shuffle, repeat, clear the queue, tap an upcoming track to play it now,
  and remove a track.
- Search the player's catalog from the phone, with results that come in as you type and show their
  covers.
- Browse your own library from the phone: your liked songs, playlists and saved albums, each with
  its cover, and add any track.
- Two ways to reach it. "Same Wi-Fi" runs a small server on your home network and nothing leaves
  it. "Any network" reaches the phone through Orca's relay, so a phone on cellular or another
  network can control the Pod; the controls and searches pass through the relay, never any audio.
- The phone page follows Orca's look: the album cover, the real controls, and the same motion, so
  a tap answers at once and a problem is clear.
- The page needs the token in the QR code, serves one phone, and stops when you turn Web Control
  off or close the Pod.

### Changed

- The in-app terms name the Orca Source License. The privacy policy covers Web Control.

## 1.5.5 - 2026-12-14

An intellectual-property and source-protection release. No code behavior changes for players; no
security vulnerability was found or fixed.

### Licensing

- Orca is now under the Orca Source License 1.0 (see LICENSE), replacing PolyForm Noncommercial
  1.0.0. It is source-available, not open source, and is not OSI-approved. It grants reading,
  building for personal use, and changing for personal use, and it does not grant redistribution
  or commercial use. Earlier versions keep the license they shipped under; those rights cannot be
  taken back (docs/LICENSING.md has the version-by-version history and the limits of the license).
- The Orca name, logo and artwork are reserved under a new branding policy (BRANDING.md).
- Contributions are governed by a Contributor License Agreement (CLA.md), checked on every pull
  request.

### Open-core

- The player attach layer (the scripts that drive the Spotify and TIDAL desktop apps) is now closed
  source and is not in the public repository, which carries a placeholder for each script. A build
  from the public source runs but cannot drive the two apps; the simulated player works fully. The
  signed release build pulls the real scripts from a private repository and obfuscates them before
  embedding them. The obfuscation raises the effort to read the shipped scripts; it does not make
  them secret, since they ship inside the binary.

### Fixed

- The back arrow on the Friends screen is no longer cut off at its left edge.
- Spotify playlists in Your library show their covers: the square of four covers Spotify makes
  for a playlist without its own picture, and the covers of the playlists Spotify makes (Top
  Songs, daylist, mixes, Blends). They were blank tiles.
- A track someone else added shows its cover in the queue at once. Each side looked up every
  added track in its own service before it had a cover, three at a time, so a batch (Add all)
  stayed gray for a while. A track now carries the cover the adding side shows (protocol field
  `artwork`); everyone needs 1.5.2 for it, and an older copy simply goes on as before.

## 1.5.1 - 2026-12-14

### Fixed

- On Windows 10, TIDAL showed as "Not visible to Orca" even while it played: Windows 10 names
  TIDAL's media session after its program file, and Orca only knew the Windows 11 name.

## 1.5.0 - 2026-12-14

### Added

- Friends. Turn them on in Settings, then add people with an eight-letter friend code or from
  the people row of a Pod. Friends see each other's name, color and picture, whether the other
  is online (only for those who show it) and whether they host a Pod. Each friend shows the time
  spent listening together, counted on this computer only. Friends, online status and the Pod
  listing use Orca's report service; requests are signed with an Orca id made on the computer
  (docs/decisions/0014-friends-presence-and-listed-pods.md). The privacy policy says what is kept.
- Join a Pod lists the Pods their hosts chose to list, for anyone using Orca. Asking to join
  goes through the host's yes: a listed Pod always asks first.
- A heart beside the artist likes the playing track on your own Spotify or TIDAL account.
- Spotify needs no sign-in any more. Orca asks the Spotify app it started for your library,
  likes and profile picture (decision 0015), so no Spotify account has to be on Orca's list at
  Spotify. A Spotify sign-in kept by an earlier version is deleted.
- TIDAL's sign-in now asks for the library permissions, so a TIDAL sign-in made with an older
  version has to be made again; the heart says so.
- Windows 10: the installer now starts Microsoft's WebView2 setup where the runtime is missing,
  so Orca can run on Windows 10 version 1809 or later as well as on Windows 11 (Windows 10 is Not
  tested yet). Where the runtime is there, nothing changes.
- Motion: the intro's pages slide and land part by part; buttons give a little under a press;
  menus and dialogs grow from 0.97 of their size, never from nothing; search results wait for
  their covers and come in top-down; and a success (a saved setting, a sign-in, a like, a track
  added to a playlist) is felt for a moment before it goes.
- Add tracks has a second tab, Your library: Liked Songs, playlists and saved albums. Search
  also finds albums and artists. An album, playlist, artist or Liked Songs opens in place with
  Add all, and each track has a heart and Add to playlist.

### Changed

- Installing an update during a Pod asks first: "Updating will end the current Pod. Are you
  sure?" A yes ends the Pod and installs.
- A new Pod opens on the player, also for a host who is alone in it, so tracks can be added and
  played before anyone joins. Invite is in the title bar and in the empty seat.

- The permissions in a guest's menu sit under "All guests", since they hold for both guests.
  Removing someone names that person.
- The compact player says the Pod is in sync only when every other person is here and in sync,
  and names whoever is reconnecting.
- When the window changes between Sunrise and a cover, the title bar and the player stay on
  screen. A backing of the new tone keeps the text legible while the cover crosses under it.
- An empty cover is a flat tint instead of a dashed outline, and Add tracks in an empty queue is
  the solid button.
- The intro speaks of up to three people and of the automatic update checks.

### Fixed

- The small covers in the queue show when a Pod first opens. They stayed blank until another
  screen was opened, because a row asked for its cover once, before this side had found where the
  cover is.
- With three long names at 880 by 600, the End Pod question no longer pushes Cancel out of the
  window. When the names do not fit it asks "End the Pod for everyone?".
- In Add tracks, a result of an earlier search text can no longer be added once the text changed.
- The intro shows the usage-count choice as it was saved, saves it on and off at once, keeps it on
  Skip, and says when it cannot be saved. Settings says so too.
- The artist on the playing row in the queue is legible on bright covers.
- The invite screen no longer says it waits for a friend while somebody asks to join.
- Pausing right after a Pod starts no longer makes Spotify show that it did not answer in time.
- Add all in Add tracks adds the whole album or playlist, not only the tracks on show, and TIDAL
  search shows the pictures of albums and artists.

## 1.4.0 - 2026-12-13

### Added

- A Pod takes three people: the host and two guests. Once the first guest is in, the host's
  invitation opens again for the second seat, and closes when both seats are taken. Each guest has
  their own menu in the row of people, and the host can take either one out. What a guest may do
  holds for both guests. See docs/decisions/0013-three-person-pods.md.

### Changed

- Orca 1.4 and Orca 1.3 do not share Pods. A copy of 1.3 that tries to join a 1.4 Pod is told
  its version is too old, and the other way round.

- Showing or hiding the queue moves the cover to its new place instead of jumping there. A second
  press while it moves turns it around from where it is.
- The window glides between the compact player and the full window instead of jumping in size;
  the content fades in once it is there. With Windows' animation effects off, both jump as before.

### Fixed

- A track no longer starts loud and then drops to its level. TIDAL raises its level as a track
  starts, after the load that Orca held muted. The first play after a load now stays muted until
  the player plays at the level it should, putting the level back each time the player raises it,
  for 1.5 seconds at most.
- A TIDAL track with a version (`resonance (midwest emo version)`) would not play, and Resync
  opened it in TIDAL only to pause it again. Orca expected the title without its version and took
  the right track for a wrong one. The version is now part of what Orca expects, and a player that
  leaves it off is believed when the length agrees.
- The progress bar moves smoothly again. It moved in whole seconds, because the browser rounds a
  slider to its step.
- The small covers in the queue no longer flash once a second: each update of the Pod faded them in
  again.
- Add tracks takes TIDAL's own share links, which end in `/u` (`https://tidal.com/track/<id>/u`),
  and also `www.tidal.com`, `listen.tidal.com/browse/track/...` and album paths on both hosts.

## 1.3.1 - 2026-12-13

### License

- From this version on, Orca is under the PolyForm Noncommercial License 1.0.0 instead of the
  MIT license. Anyone may use, copy, change and share it for a noncommercial purpose; commercial
  use needs watchthelight's permission. Versions 1.0.0 to 1.2.1 were published under MIT and stay
  under it. The licenses of the packages built into Orca still ship with every copy.

### Added

- Short invitation links. "Copy link" now gives `https://orca.watchthelight.org/j#<12 letters>`,
  45 characters instead of about 150. The invitation is left with Orca's report service, sealed
  under a key that only the link carries, and is deleted when your friend joins or after a day.
  A short link works once. When the service cannot be reached, "Copy link" gives the long link
  as before. The six-letter code and long links still work and need no service (decision 0006,
  "Short links"; privacy policy, "Short invitation links").
- A button in the title bar when a new version is out. Orca looks for one when it starts and
  once a day; pressing the button opens Settings with the install ready. "Look for updates by
  itself" in Settings turns the looking off (privacy policy, "Updates").

### Fixed

- A development copy of Orca keeps its log and crash notes in a folder of its own (`dev`
  inside the data folder). A test copy that failed to start had left its crash note where the
  installed Orca found it, so the installed Orca showed "Orca closed unexpectedly" after an
  update although nothing of its own had stopped.
- "Show licenses" in Settings works in the program downloaded on its own and in a copy that
  was updated: the license notices are now built into the program. Before, they had to be in
  a file beside it, and only the installer put one there.
- After installing an update, the new version waits for the old one to end before it opens its
  window, so the two never hold the window's browser at once.

## 1.3.0 - 2026-12-13

Not published on its own: these changes reach listeners in 1.3.1.

### Changed

- Motion, throughout (docs/design/motion.md). One set of durations, curves and two springs
  without overshoot, taken from Fluent, WinUI, Material and Apple's guidance, in
  `styles/tokens.css` and `lib/motion.ts`, held equal by a test.
- The queue moves rows instead of letting them jump. A dragged row is lifted and stays under
  the pointer, its neighbours make room to show where it will land, and it settles into place
  when let go. Moves from the keyboard, the other person's edits, a refused move, a new track
  coming up: every change of order travels from where the rows were drawn, also when it comes
  while the last one is still moving. New rows fade in, removed rows fade out without leaving a
  gap behind.
- A new screen fades in; the screen before goes at once, so nothing waits for an animation.
- Dialogs and menus fade in where they open. Panels beside the cover, a person arriving in the
  Pod, and covers in rows fade in where they stand.
- The playhead glides with the screen's frames instead of stepping four times a second.
- Hover and press answer on the same short timing everywhere, rows and menu items included.
- Every movement is left out when Windows' Animation effects are off.

### Fixed

- Two track changes in quick succession could darken the whole window for a moment.
- A cover that was slow to arrive left an empty frame on the stage; the cover before now fades
  out instead.
- The title bar appeared ahead of the screen when the compact player became the full window.

## 1.2.1 - 2026-12-13

### Fixed

- The screen with the Pod code showed the host's color and letter instead of the picture they
  chose. It shows the picture now, as the rest of the Pod does. A test reads every screen for
  an avatar of a Pod member without its picture.

## 1.2.0 - 2026-12-13

### Added

- An intro, shown once to everyone who has not seen it, also to people updating from 1.1.0:
  who made Orca, what it does, the picture to use, and a plain account of privacy with the
  switch for the usage counts. Settings can show it again.
- A privacy policy and terms of use, in the app (Settings, Privacy) and in `docs/legal`.
- A profile picture from Spotify or TIDAL can stand for the listener. With both signed in,
  they choose which. The picture, a 96 pixel WebP of at most 32 KiB, goes to the other side of
  the Pod (protocol minor version 1; an older Orca ignores it). TIDAL needs the scope
  `user.read`, so a TIDAL sign-in from before 1.2.0 has to be done again for it.
- Settings can be opened during a Pod, from the button next to the Pod's own controls.
- Orca keeps a scrubbed log, writes a note when it ends by a panic or by a native fault, and
  asks about it at the next start. "Send logs" and the crash window send a report only when
  the listener presses Send, after showing what goes (decision 0012).
- Usage counts, off unless the listener switches them on. No id of any kind.
- The support address, orca@watchthelight.org, in Settings, Help.
- A progress bar while an update downloads, is checked and installs.

### Fixed

- TIDAL could start a track loud for a moment before the volume settled. Orca now holds the
  level TIDAL settles on for the first seconds of a track and writes in its log when it has to.
  A muted test on 2026-12-13 did not show the loud start, so the fix is not confirmed yet.

## 1.1.0 - 2026-12-13

### Added

- Search and track lookup go through the player's own catalog when Orca started the player:
  Orca asks the player's page to run its own search and reads back the tracks. A listener
  needs no sign-in in Orca for it. The sign-in stays as the second way, for a player that runs
  without its port (decision 0009).
- "Copy link" hands over an HTTPS address, `https://orca.watchthelight.org/join#<invitation>`,
  which a chat program turns into a link. The page there passes the invitation to Orca and
  says how to get Orca where it is missing. The page is in `services/invite-page` and
  online since 2026-12-13 (decision 0010).
- A release program registers itself for `orca:` links when it starts, for the person who runs
  it. Until now only an installer did.

### Changed

- Play, pause, seek and volume go to the player's own page first when Orca started the player,
  and the volume in Orca is the player's own slider. The Windows media controls and the mixer
  take over for a press the page cannot do (decision 0011).
- A new Pod has its code about three seconds sooner. The first code is drawn while the Pod
  finds its relay, and no longer after it.
- The cover behind the Pod screen is a small copy blurred in its own pixels and drawn larger,
  so it is as soft in a large window as in a small one, with a saturation per cover.
- A change between Sunrise and a cover goes in three steps: the screen fades out, the ground
  changes, the screen fades in. No text is drawn over a ground halfway between light and dark.
- The title of what plays is set at weight 600 and grows with the stage, from 28 to 40 pixels.

### Security

- Script in a page can no longer send packets out through WebRTC. Orca's pages never did. The
  shell now takes the peer connection away in every frame (`scripts/probes/webrtc-leave.mjs`).

### Fixed

- A Pod no longer goes on to the next track seconds after a track began on Spotify. Spotify
  shows a track with one length while it is loaded and paused and with one millisecond more
  once it plays, and Orca took that for another track.
- A track on TIDAL no longer begins where an earlier track was left. TIDAL keeps a position
  it is given while paused and applies it to the next track that plays.
- A volume chosen in Orca stays after TIDAL loads the next track. TIDAL writes its own level
  into the Windows mixer at every load.
- Volume and the mute during a track load reach TIDAL again. TIDAL 2.48 plays its sound from
  a helper program, `TIDALPlayer.exe`, and Orca looked for `TIDAL.exe` only.
- A track lookup that could not be asked, because no catalog was reachable at that moment, is
  asked again at the next try. It used to be remembered as not found for five minutes.

## 1.0.0 - 2026-12-13

### Added

- "Check for updates" in the settings: reads the newest published release, and at a second
  press downloads the program, checks the update key's signature and replaces the running
  program. Nothing asks by itself (decision 0008).
- Orca loads an exact track through the player's own page when the player runs with a
  debugging port on the loopback address, and can restart a player that way (decision 0007).
- The tray menu says how the Pod stands and steers it: host or guest, one line for the Pod's
  state, play or pause, resync, and leaving or ending the Pod. A host with somebody else in the
  Pod is asked before the Pod ends. Outside a Pod the menu says so.
- `scripts/probes/tray-menu.ps1` reads the tray menu as Windows holds it, and the end-to-end
  script takes six of its steps on the tray icons.
- A compact player: the Pod in a window of 360 by 160 with the cover, the title and artists,
  previous, play or pause and next, the other person and one line on how the Pod stands. It can
  be kept above other windows. A join request is answered there. The full window comes back at
  its place and size.
- `scripts/probes/window-state.ps1` reads how Orca's window stands as Windows holds it, and the
  end-to-end script takes one step in the compact player.
- The first time a window is closed during a Pod, Orca says that the Pod goes on and that it
  stays in the tray, and closes the window on the answer. It is said once.
- Settings has a sign-in for Spotify and for TIDAL. It happens in the browser, with PKCE and
  without a client secret, and the refresh token is kept in the Windows Credential Manager. A
  Pod searches the listener's own catalog once they are signed in. A build that was not given a
  service's client id shows the sign-in disabled and says why. No sign-in has been finished
  yet.
- The sync panel says when an invitation named a relay server that Orca does not use and the
  connection was made without it.
- Settings shows Orca's license and the license texts of everything built into it, from the
  file the installer puts beside the program.
- Settings can clear the track matches Orca keeps on the computer.
- The design documents under `docs/design`: the visual direction, the two environments and the
  rule between them, the corners, and an audit of the interface from captures of a real window.
- `scripts/probes/backdrop-contrast.py` measures the contrast of the pale text against the
  cover behind the queue.

### Changed

- `scripts/e2e/two-machines.mjs` times a Pod between copies of Orca on two computers, step by
  step and on both sides.
- The release workflow can sign the installer, the uninstaller and both programs through Azure
  Artifact Signing. A repository variable switches it on, and without it the builds are
  unsigned as before. It is switched on since 2026-12-12 and a trial build was signed. No
  signed build is released.
- The cover behind the Pod screen is darkened by its lightest parts and no longer by its mean,
  so the text stays readable where a cover has a sun or lamps in it. Measured on six drawn
  covers, the main text went from as low as 2.7 to 1 to at least 5.4 to 1
  (docs/design/visual-audit.md).
- The blur of that cover grows with the window, so a cover's shapes do not show behind the
  queue in a large window.
- In a wide and tall window the Pod screen is wider than 1280 pixels, so the cover uses the
  height it has. At 1900 by 1000 the cover went from 567 to 657 pixels
  (docs/design/visual-audit.md).

### Fixed

- A track that TIDAL loaded through its page was taken for another track and skipped, because
  the media controls kept the length of the track before. It keeps the length the page named.
- After such a load the old track's position stood in the media controls for a moment, and the
  player was moved for nothing. That position is no longer passed on.
- The first start of a loaded track and a start after a pause are learned apart. One number
  for both made every other start early or late by some hundred milliseconds. Measured in a
  Pod between two computers (docs/evidence/e2e/two-machines.md).
- A Spotify from the Microsoft Store is found through its app execution alias.

## 0.1.0

Tagged on 2026-12-12, the first prerelease. The notes that go with its files are
docs/releases/v0.1.0.md.

### Added

- MIT license.
- Repository scaffolding: lint gate (secret scan, header check, prose and ASCII lint), git hooks,
  CI for the gate.
- The directive Orca is built from, verbatim, under `docs/prompts/`.
- Research notes: Attune, provider interfaces and terms, the provider capability matrix from live
  probes, the visual references, continuous corners, NotchPixel.
- Probe scripts for the real players: TIDAL catalog API, system media controls, link-scheme loading,
  per-application volume.
- Decision records 0001 to 0004, the architecture baseline, the security policy, licensing notes.
- Decision records 0005 and 0006 and the design pages for transport, invitations, protocol,
  queue, engine contracts and synchronization under `docs/architecture/`.
- The engine crates: protocol, queue, sync, transport, players, catalog, session and engine.
- The app shell: loading window, home and settings screens, player presence.
- Creating and joining a Pod in the app: the name, join and waiting screens, the Pod screen
  with the shared queue, playback controls for both listeners, the instrument strip and the
  sync panel, the tray icon, and the question before quitting an active Pod.
- A script that drives two Orca windows through a whole Pod, with simulated or real players
  (`scripts/e2e/two-instances.mjs`), and the record of its runs under `docs/evidence/e2e/`.
- A page server for that script that puts the built interface under the release program's
  content security policy (`scripts/e2e/serve-bundle.mjs`). The script then fails a run in which
  the policy blocked anything.
- The threat model (`docs/architecture/threat-model.md`), the measurements of what Orca and the
  browser under it connect to (`docs/evidence/network/`), and the probes that made them
  (`scripts/probes/`).
- Invitation links that open Orca. An `orca://` link opened outside the app starts Orca, or
  brings the copy that runs back, with the link in the code field. In a Pod the window asks
  before that Pod is left or ended.
- One copy of Orca at a time. A second start brings the window back, from the tray too.
- An installer for one account that asks for no administrator rights and downloads nothing, and
  the program by itself as a portable file. Version 0.1.0.
- A release workflow: GitHub Actions builds both from a version tag with SHA-256 sums, tries the
  installed program on a second machine and leaves a release draft (docs/RELEASING.md).
- The license notices of everything built into the program, written at release time and put
  next to the installed program.
- CI runs the Rust suites on Windows, the interface's checks and tests, and the protocol
  fixtures against a second implementation, on every push and pull request.

### Fixed

- A seek on the Spotify side was aimed with too short a lead. Spotify reports a seek twice, and
  by the second report a seek takes 113 to 240 ms. The lead for Spotify now starts at 180 ms and
  is learned from every seek.
- A track change was sometimes called the wrong track, because Spotify shows the new title
  with the old length for a moment. The load now waits a second and a half before it decides.
- A player stayed muted in the Windows volume mixer when Orca was ended while a track loaded.
  The next start of Orca takes that mute off.
- A queue row stayed dimmed when its drag lost the pointer, as it does when another window comes
  to the front. The drag now ends and nothing is moved.
- In the tray or minimized, the window's page went on drawing and looked for the music players
  every 2.5 s. The page is now told when its window is out of sight.
- "Open Orca" on the tray icon could show the main window before its first screen was ready.
  Until then the loading window comes to the front.
- The script that drives two windows waited without end for a window that had stopped
  answering. It now gives a window 30 s, fails, and says what the window's processes are doing.

### Security

- The windows load their pages from https addresses. With Tauri's default address, a question
  from a page to the shell that was under way while the main window closed went in clear text to
  port 80 of the same computer.
- The browser under the pages is started so that it finds no address for any name, asks for no
  proxy, fetches no configuration and updates no components from Microsoft's servers. One
  connection of the WebView2 runtime, to `substrate.office.com`, could not be stopped.
- A window stays on the pages that came with the build. A page that asked to go to another site
  used to be taken there.
- The transport library's check for a login page in the way, a request to a relay over plain
  http, is off.
- The diagnostics export no longer holds the length of the playing track.
- The crates and the npm packages are checked against the advisory databases on every push and
  every Monday. The rules also keep out a second TLS stack and the crates that would ask a
  router for a forwarding rule (`deny.toml`).
- A link that is opened outside Orca is only put into the code field, after the same grammar
  the field itself uses. Nothing else Orca is started with means anything to it.
- The installer leaves out the step that would download and run the setup program of the
  WebView2 runtime.

### Provider compatibility

Spotify hosting TIDAL and TIDAL hosting Spotify each passed a whole Pod on one machine in a
development build, by the positions the players report. No Pod has run in the release program.
Spotify with Spotify and TIDAL with TIDAL are not tested. What the probes measured is in
docs/research/provider-capabilities.md.
