<!-- <wtl> project: orca | file: TODO.md | author: watchthelight </wtl> -->
# Orca audit checklist

Start at **3.1.2**. Work from the top, one audit at a time. Each checkbox
shows the version **after** that audit passes. Add 5 to the patch number
for each completed audit. After 30 checks the version is **3.1.152**.

Before checking a box, fix confirmed defects, rerun the relevant tests and
record the test or script, environment, result and commit in PROJECT_STATE.md.
Link that evidence beside the checked item. Keep a live check open if only
simulation passed. Follow CLAUDE.md for player tests and private data.

In the same change, update Cargo.toml, Cargo.lock, apps/desktop/package.json
and apps/desktop/src/lab/fixtures.ts. Run the repository checks. A version
bump does not authorize a tag or release.

## Next feature - Show the installed version in Settings > Updates

Show the running Orca version even before the first update check or
while offline. Include the last check time, the latest version found
and a link to its release notes when available. Show whether Orca is
up to date, downloading an update or ready to restart. If a check
fails, show the reason and offer a retry. Verify each state, including
a failed check after a successful one.

## Pod admission

- [x] **Automatically let anyone in.** Turn off "Ask before letting
  anyone in" to admit guests with a valid link or code automatically.
  Turn it back on to approve each new guest. This also applies to
  listed Pods. [Host switch and local joins](PROJECT_STATE.md#pod-admission-switch-2026-12-20).

## Fixes to make next

- [ ] **SoundCloud linking and volume.** The owner reports that linking
  is unreliable and the volume slider glitches badly when adjusted from
  Orca. Reproduce the connection failure, then verify sign-in, linking
  and reconnection after restarting either app. Drag the slider slowly,
  quickly and back and forth. Check that the thumb follows the pointer
  and that Orca and SoundCloud settle on the same volume without jumps.
  Follow the player test rules in CLAUDE.md.
- [ ] **Center the Orca logo in the top-left corner.** Measure from the
  center of the visible artwork to the top and left edges of the window.
  Make those distances equal, accounting for transparent padding in the
  icon. Compare screenshots at different Windows display scales in both
  restored and maximized windows.
- [ ] **Make the Pod sync controls easier to scan.** Place Discord Sync
  and the connection readout (P2P or relay, RTT and drift) side by side
  or combine them into one button. Keep the turn indicator visible and
  both sets of details easy to reach. Check narrow windows and larger
  Windows text for overlap with the playback controls.

## Use an existing Chrome profile during onboarding

Check whether Google Chrome is installed and read its version before
showing the onboarding step. Only ask listeners with a supported version
([Chrome 144 or later](https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session) for direct attachment) whether they want
to use their existing Chrome sign-ins for Apple Music, YouTube Music,
SoundCloud and Liminal. Skip the entire step if Chrome is missing, too
old or its version cannot be verified.

Connect only after the listener opts in and approves access in Chrome. If they
decline or skip the step, keep using Orca's separate browser windows.
Never close or restart the listener's browser. Verify that the prompt
appears only for eligible installations and test both choices.

Partial progress in [decision 0031](docs/decisions/0031-liminal-in-chrome.md).
Settings > Profile offers Chrome for Liminal only. Verify approval in
Chrome. The onboarding step and the three music services remain to build.

## Identity and privacy

- [x] **3.1.7 - Liminal sign-in.** Switch between public and signed-in systems, expire the session and disconnect. Check that sharing stops and the original name and picture return. [Owner confirmation and retest](PROJECT_STATE.md#sign-in-audit-closed-2026-12-19). [Recovery and late replies](PROJECT_STATE.md#session-changes-and-late-replies-2026-12-18). [Public reader retest](PROJECT_STATE.md#public-reader-and-sign-in-retest-2026-12-19). [Chrome and public recovery](PROJECT_STATE.md#chrome-sign-in-and-public-recovery-2026-12-19). [Separate Chrome launch](PROJECT_STATE.md#separate-chrome-launch-and-location-fade-2026-12-19).
- [x] **3.1.12 - Liminal co-fronting.** Follow real changes from one to several fronters and back. Verify order, missing pictures, the extra-member count and what a peer sees in seats, Pod Chat and Friends. [Co-fronting name fix and live check](PROJECT_STATE.md#co-fronting-names-2026-12-19). [Owner confirmation at 3.1.22](PROJECT_STATE.md#co-fronting-confirmation-2026-12-19). [Steady public front and Friends fix](PROJECT_STATE.md#initial-co-fronting-checks-2026-12-19). [Public profiles and guest checks](PROJECT_STATE.md#public-profiles-and-guest-checks-2026-12-19).
- [x] **3.1.17 - Friends and presence.** Accept a friend request, go offline and remove the friend. Check that presence and picture updates reach only the intended people after reconnecting. [Passed live at 3.1.29](PROJECT_STATE.md#friends-reconnect-check-2026-12-19). [Removal fixes and local reconnect checks](PROJECT_STATE.md#friends-and-presence-audit-2026-12-19).
- [ ] **3.1.22 - Discord.** Restart Discord during a Pod and toggle presence. Verify reconnection, the participant count and removal of the status when disabled. [Quick toggle, count confirmation and live clear](PROJECT_STATE.md#discord-quick-toggle-and-count-confirmation-2026-12-20). [First activity retry and account check](PROJECT_STATE.md#discord-activity-retry-2026-12-19). [Early disconnect and switch retest](PROJECT_STATE.md#discord-connection-and-switch-retest-2026-12-19). [Pipe fixes, simulated restart and live handshake failure](PROJECT_STATE.md#discord-presence-audit-2026-12-19). [Stalled connection fix and live restart attempt](PROJECT_STATE.md#discord-reconnect-retest-2026-12-19).
- [x] **3.1.27 - Local data and diagnostics.** Inspect profile files, logs, crash reports and exported diagnostics after sign-out. Check for credentials, private member details and invitation links. [Sign-out fixes, isolated file checks and local scan](PROJECT_STATE.md#local-data-and-diagnostics-audit-2026-12-19). [Passed live at 3.1.34](PROJECT_STATE.md#sign-out-diagnostics-retest-2026-12-19).

## Windows rendering and interaction

- [ ] **3.1.32 - Radeon startup.** Launch on the affected integrated GPU after an update and from a cold start. Verify visible content and measure idle CPU with the overlay on and off. [Adapter selection fix and restart measurements](PROJECT_STATE.md#radeon-startup-retest-2026-12-20). [Intel and NVIDIA controls and Radeon probe](PROJECT_STATE.md#radeon-startup-audit-2026-12-19).
- [x] **3.1.37 - Multiple displays.** Move Orca between GPUs, refresh rates and DPI scales. Check sharpness, pointer alignment and frame pacing using real window captures. [Passed at 3.1.12 with a first-resize pause](PROJECT_STATE.md#multiple-displays-audit-2026-12-19).
- [ ] **3.1.42 - Window placement.** Snap, drag, minimize, restore from the tray and unplug a display. Confirm the title bar stays reachable and the window can always be moved. [Restore after maximize and display change](PROJECT_STATE.md#window-placement-after-maximize-2026-12-20). [Tray restore and simulated display loss](PROJECT_STATE.md#window-placement-audit-2026-12-19).
- [x] **3.1.47 - First interaction.** Press the dial during startup, enter night after idle and reverse across sunrise. Use scripts/probes/dial-idle.ps1 for opening and night timings and first_night_turn for reversal. [Passed at 3.1.17 with a longer launch](PROJECT_STATE.md#first-interaction-audit-2026-12-19).
- [x] **3.1.52 - Transitions and glass.** Compare recorded frames with 2.5.6 for nested Settings, menu acrylic, blur and sky color changes. Check for jumps and late effects. [Passed at 3.1.39 after dismissal fix](PROJECT_STATE.md#transitions-and-glass-retest-2026-12-20). [Cover and sky fade](PROJECT_STATE.md#cover-and-sky-fade-2026-12-19). [Pod menu and dismissal retest](PROJECT_STATE.md#pod-menu-and-dismissal-retest-2026-12-19). [Settings fix and dial dismissal timing](PROJECT_STATE.md#transitions-and-glass-audit-2026-12-19).
- [x] **3.1.57 - Search and scrolling.** Type rapidly while artwork loads, scroll a long library and switch services. Verify stable icons, selection, result order and last-used service. [Passed at 3.1.44 with TIDAL and Home](PROJECT_STATE.md#search-and-scrolling-retest-2026-12-20). [Late replies, service changes and long list tests](PROJECT_STATE.md#search-and-scrolling-audit-2026-12-19).
- [x] **3.1.62 - Accessibility.** Navigate Home, Settings and a Pod by keyboard and screen reader. Check focus return, control names, larger text and reduced motion during an animation. [Passed at 3.1.49 with keyboard and NVDA focus checks](PROJECT_STATE.md#accessibility-retest-2026-12-20). [Keyboard probe and mid-animation fixes](PROJECT_STATE.md#accessibility-audit-2026-12-19).

## Players and catalog matching

- [ ] **3.1.67 - Spotify queue capture.** Test host and guest additions, repeated songs, a locked queue and a dropped connection. Check that only the exact accepted entry leaves Spotify. [Brief locks, reconnects and live queue reads](PROJECT_STATE.md#spotify-queue-capture-retest-2026-12-20). [Exact item, lock and reconnect simulations](PROJECT_STATE.md#spotify-queue-capture-audit-2026-12-19).
- [ ] **3.1.72 - Spotify library.** Compare liked songs, playlists and albums across pages. Check reconnects, unavailable tracks and duplicate results. [Desktop paging and reconnect retest](PROJECT_STATE.md#spotify-library-retest-2026-12-20). [Pagination, repeated tracks and scrolling artwork](PROJECT_STATE.md#spotify-library-audit-2026-12-19).
- [ ] **3.1.77 - TIDAL.** Verify album order, exact track selection, seeking and volume restoration after restarting the player. [Silent first track fixed, live run open](PROJECT_STATE.md#tidal-silent-start-2026-12-22). [Album order and restart retest](PROJECT_STATE.md#tidal-retest-2026-12-20). [Album position fix and player simulations](PROJECT_STATE.md#tidal-audit-2026-12-19).
- [ ] **3.1.82 - YouTube Music.** Test sign-in persistence, background playback and recovery after closing the app window. Verify unrelated browser audio is untouched. [Browser restart and recovery retest](PROJECT_STATE.md#youtube-music-retest-2026-12-20). [Profile, page and mute checks](PROJECT_STATE.md#youtube-music-audit-2026-12-19).
- [ ] **3.1.87 - Qobuz.** Check link imports, recording selection, unavailable releases and recovery from a delayed load. [Late load fix and live retest](PROJECT_STATE.md#qobuz-retest-2026-12-21). [Link, identity and delayed load tests](PROJECT_STATE.md#qobuz-audit-2026-12-19).
- [ ] **3.1.92 - Apple Music.** Test signed-in and signed-out states, preview limits, catalog matching and mute restoration. [Preview and mute ownership tests](PROJECT_STATE.md#apple-music-audit-2026-12-19).
- [ ] **3.1.97 - SoundCloud.** Check short links, private or removed tracks, sign-in persistence and volume after restarting. [Link forms, profile and preview tests](PROJECT_STATE.md#soundcloud-audit-2026-12-19).
- [ ] **3.1.102 - Cross-service matching.** Compare studio, live, remastered, explicit and clean versions across providers. Verify manual corrections survive restart and can be cleared. [Manual choices after restart and clean versions](PROJECT_STATE.md#cross-service-matching-audit-2026-12-19).

## Pod behavior and reliability

- [ ] **3.1.107 - Invitations and access.** Try valid, expired and revoked invitations. Verify admission, refusal and participant limits from both sides. [Expired, replaced and cancelled invitation tests](PROJECT_STATE.md#invitations-and-access-audit-2026-12-19).
- [ ] **3.1.112 - Playback timing.** Measure start, pause, seek and drift recovery across different providers under latency and packet loss. Compare host and guest timelines. [Measured drift, seek and pause under simulated loss](PROJECT_STATE.md#playback-timing-audit-2026-12-19).
- [ ] **3.1.117 - Queue consistency.** Race additions, moves, removals, Shuffle and Balance from multiple participants. Verify permissions, order and identical item IDs after reconnecting. [Concurrent changes and queue order on reconnect](PROJECT_STATE.md#queue-consistency-audit-2026-12-19).
- [ ] **3.1.122 - Host handoff.** Transfer control during playback and with pending edits. Test acceptance, refusal and a disconnect during the transfer. [Disconnected offer and pending edit tests](PROJECT_STATE.md#host-handoff-audit-2026-12-19).
- [ ] **3.1.127 - Network recovery.** Switch networks, suspend Windows and resume with a peer offline. Check reconnection, stale controls and duplicate participants. [Offline guest, snapshots and stale controls](PROJECT_STATE.md#network-recovery-audit-2026-12-19).
- [ ] **3.1.132 - Pod Chat and reactions.** Check message ordering, limits, identity changes and disabled chat. Confirm a new Pod does not inherit old messages. [Late replies and pending reaction fixes](PROJECT_STATE.md#pod-chat-and-reactions-audit-2026-12-19).
- [ ] **3.1.137 - Synced lyrics.** Seek, change tracks and toggle lyrics across the Pod. Verify line timing, instrumental gaps and missing or mismatched lyrics. [Live public lookup and offline timing tests](PROJECT_STATE.md#synced-lyrics-audit-2026-12-19).
- [ ] **3.1.142 - Phone controls.** Pair, disconnect and revoke access. Verify queue and playback restrictions and that old links stop working when the Pod ends. [Pairing lifecycle and late replies](PROJECT_STATE.md#phone-controls-audit-2026-12-19).

## Long sessions and upgrades

- [ ] **3.1.147 - Resource use.** Track CPU, GPU, memory, handles and network activity during idle, playback, repeated joins and tray use. Compare with 2.5.6 on the same machine. [Isolated process measurements](PROJECT_STATE.md#resource-use-audit-2026-12-19).
- [ ] **3.1.152 - Installation and updates.** Test portable and installed upgrades in orca-test, including a legacy install, interrupted downloads and invalid signatures. Verify profile retention, recovery and a clean restart. [Interrupted transfer, rollback and retry tests](PROJECT_STATE.md#installation-and-updates-audit-2026-12-19).
