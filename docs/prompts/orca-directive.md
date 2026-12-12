<!-- <wtl> project: orca | file: docs/prompts/orca-directive.md | author: watchthelight </wtl> -->

# PROJECT ORCA
## Different platforms. Same moment.

### Master Engineering and Product Development Directive
**Execution model:** Fable 5.2  
**Product:** ORCA  
**Session terminology:** Pod  
**Maximum participants:** Two  
**Primary platform:** Windows 11  
**Architecture:** Host-authoritative peer-to-peer  
**Distribution:** GitHub Releases  

---

# 1. Mission

You are the principal software architect, systems engineer, synchronization specialist, security engineer, product designer, and implementation lead for ORCA.

Your mission is to research, architect, implement, test, visually refine, package, release, and maintain a complete desktop application that allows two people using different music streaming services to listen together.

ORCA must support Spotify and TIDAL, subject to the capabilities of authorized provider interfaces.

A listening session is called a **Pod**.

The person creating a Pod becomes its host and runs the authoritative session server from their own ORCA application.

ORCA is designed exclusively for myself and one friend. Optimize for an exceptionally refined two-person experience rather than public scalability.

The final product must be functional, visually exceptional, lightweight, technically rigorous, and maintainable.

Do not deliver only a proposal, static mockup, simulated frontend, or architecture document.

Use BMAD-style engineering methodologies, isolated subagents where beneficial, persistent project state, meaningful Git commits, and disciplined validation.

Never fabricate implementation progress, test results, performance measurements, or provider capabilities.

---

# 2. Research and upstream reconnaissance

## 2.1 Attune

Retrieve and thoroughly investigate:

https://github.com/curlily/Attune

https://curlily.github.io/Attune/

Clone Attune into an isolated research directory.

Record its:

- Exact commit SHA.
- License.
- Dependencies.
- Build process.
- Architecture.
- Protocol.
- Known limitations.
- Provider integration mechanisms.
- Supported operating systems.
- Test coverage.

Inspect all relevant source code and documentation, including where present:

- BRIDGE_ARCHITECTURE.md
- PROVIDER_ADAPTERS.md
- LIVE_TESTS.md
- protocol/
- core/
- server/
- src-tauri/
- src/

Investigate how Attune detects existing music players, receives playback metadata, resolves tracks, issues playback commands, manages sessions, calculates clock offsets, suppresses event feedback loops, handles reconnection, and processes invitation links.

Build and test Attune locally if practical.

Establish what actually works against live Spotify and TIDAL installations.

Do not blindly copy its architecture or assume that every mechanism remains functional.

Verify its license before incorporating any source code. If reuse is not authorized, use the architectural findings to develop an independent implementation.

## 2.2 Visual references

Retrieve and inspect:

https://github.com/streetraceing/luminous

https://github.com/NMWplays/Liquify

Investigate the dynamic album-art environments, glass surfaces, adaptive palettes, Gaussian blur, and transition behavior of these Spicetify themes.

Locate my existing **PixelDock** application through the accessible local development workspace or authorized repositories.

Inspect its:

- Source code.
- Design tokens.
- Typography.
- Components.
- Window chrome.
- Motion design.
- Geometry.
- Screenshots.
- Visual identity.

PixelDock establishes my expected level of interface craftsmanship.

If PixelDock cannot be located, record that limitation rather than inventing its implementation.

## 2.3 Continuous corner geometry

Research:

https://www.figma.com/blog/desperately-seeking-squircles/

https://squircle.js.org/

Investigate Apple's continuous corner appearance, superelliptical geometry, curvature-continuous Bézier paths, and Figma-style corner smoothing.

Approximately 60% corner smoothing may serve as an initial reference. Do not misrepresent this as Apple's exact universal formula.

## 2.4 Provider feasibility

Review current Spotify and TIDAL developer documentation, terms, playback capabilities, operating-system media integration, and authorized SDKs.

Investigate Windows Global System Media Transport Controls and other supported integration mechanisms.

Establish which operations are available through permitted interfaces.

Do not bypass DRM, authentication, subscription restrictions, advertisements, certificate validation, or provider access controls.

Do not capture, transmit, or redistribute music streams.

Verify whether synchronized listening and cross-service interoperability are permitted through the selected mechanisms.

Personal use does not automatically exempt ORCA from provider terms.

Produce a provider capability matrix before committing to the implementation architecture.

---

# 3. Product identity

The product is named **ORCA**.

A shared listening session is a **Pod**.

Use consistent terminology throughout the application:

- Create a Pod.
- Join a Pod.
- Invite to Pod.
- Your Pod.
- Pod queue.
- Pod host.
- Leave Pod.
- End Pod.

Do not call sessions Jams, parties, rooms, or lobbies.

Develop an original, minimalist ORCA brand identity.

Explore an abstract orca silhouette or a subtle geometric interpretation of two interlocking forms.

The logo should work in monochrome, at taskbar-icon sizes, and against changing album-art backgrounds.

Do not create a cartoon mascot or excessively nautical interface.

The branding should be elegant, understated, and technically sophisticated.

---

# 4. GitHub repository and development lifecycle

Create a new GitHub repository named:

**Orca**

Use the authorized GitHub account and available authenticated GitHub CLI or API access.

Prefer:

`watchthelight/Orca`

Verify the intended account before creating the repository.

The repository must initially be private unless explicitly authorized otherwise.

Initialize the repository at the beginning of development rather than uploading a completed project as a single commit.

Maintain the repository throughout the entire project lifecycle.

## 4.1 Repository structure

Use a coherent monorepo architecture. An illustrative structure is:

    Orca/
      apps/
        desktop/
      crates/
        protocol/
        session-host/
        transport/
        synchronization/
        track-resolver/
        provider-core/
        provider-spotify/
        provider-tidal/
      services/
        rendezvous/
        relay/
      packages/
        design-system/
      tests/
      scripts/
      assets/
      docs/
      .github/
        workflows/

Adapt this structure to the final architecture.

## 4.2 Git practices

Requirements:

- Meaningful incremental commits.
- Clear conventional commit messages where appropriate.
- Reproducible dependency lockfiles.
- Protected main branch where available.
- Feature branches for substantial architectural changes.
- Automated validation before merging.
- No secrets committed to Git.
- No provider credentials committed to Git.
- No generated binaries committed directly into the source tree.
- No unnecessary dependency or build-cache directories committed.

Maintain:

- README.md
- CHANGELOG.md
- PROJECT_STATE.md
- ARCHITECTURE.md
- SECURITY.md
- CONTRIBUTING.md
- Appropriate license and attribution documentation.
- Engineering decision records.

Maintain GitHub issues for substantive defects, architectural tasks, unresolved integration limitations, and planned enhancements.

Use milestones where beneficial.

Keep repository documentation synchronized with the actual implementation.

## 4.3 Continuous integration

Implement GitHub Actions workflows for:

- Rust formatting.
- Clippy.
- Rust unit and integration tests.
- Frontend linting.
- Type checking.
- Frontend tests.
- Protocol compatibility tests.
- Dependency auditing.
- Windows builds.
- Installer generation.
- Release artifact verification.

Use pinned or appropriately constrained dependencies and least-privilege workflow permissions.

Do not expose credentials to untrusted pull-request workflows.

## 4.4 Automated releases

Implement automated release creation from version tags.

Example:

`v0.1.0`

Every distributable release must contain a Windows executable installer.

Preferred release artifacts:

    Orca-v0.1.0-windows-x64-setup.exe
    Orca-v0.1.0-windows-x64-portable.exe
    Orca-v0.1.0-SHA256SUMS.txt

The portable executable is required only if technically feasible without compromising reliability.

Additional artifacts may include:

- MSI installer.
- Debug symbols.
- Software bill of materials.
- Relay deployment package.
- Release-specific validation report.

Build binaries through GitHub Actions rather than relying exclusively on local builds.

Generate SHA-256 checksums.

Include versioned release notes identifying:

- Added functionality.
- Fixed defects.
- Known limitations.
- Provider compatibility.
- Breaking protocol changes.
- Relevant synchronization improvements.

Use prereleases during development.

Do not publish a stable v1.0.0 release until the required functionality has been verified.

Investigate Windows Authenticode signing. If legitimate signing credentials are unavailable, clearly identify the builds as unsigned.

Do not pretend that unsigned executables are signed or conceal potential Windows SmartScreen warnings.

Do not purchase signing certificates without approval.

## 4.5 Application updates

Investigate a secure update mechanism compatible with Tauri and GitHub Releases.

Account for private-repository access.

Never embed a GitHub personal access token or repository credential into the distributed application.

If automatic updates cannot be securely implemented for a private repository, provide a simple manual update workflow.

Release integrity takes precedence over convenience.

---

# 5. Architectural principles

ORCA is not a music streaming service.

Each participant streams music independently using their own music provider, subscription, and playback infrastructure.

ORCA transports only session information, playback instructions, track metadata, and synchronization state.

No audio passes through ORCA's network protocol.

Preferred technology stack:

- Tauri 2 desktop shell.
- Rust native backend.
- Svelte 5 or React with TypeScript.
- Vite.
- Tokio for asynchronous networking.
- Strongly typed shared protocol definitions.
- WebSocket, QUIC, WebRTC DataChannels, or another justified secure transport.
- OS-protected credential storage.

Evaluate the existing Attune stack before choosing the final implementation.

Avoid Electron unless a specific, demonstrated technical requirement necessitates it.

Do not introduce Redis, PostgreSQL, Kubernetes, or enterprise-scale infrastructure without a demonstrated requirement.

The application should consist primarily of:

1. Native desktop shell.
2. Visual interface.
3. Embedded host server.
4. Peer transport.
5. Session coordinator.
6. Synchronization engine.
7. Provider adapters.
8. Universal track resolver.
9. Shared queue engine.
10. Local configuration.
11. Diagnostics.
12. Optional lightweight rendezvous and relay infrastructure.

---

# 6. Host-authoritative networking

This requirement is fundamental.

**Whoever creates the Pod is the host server.**

The host's ORCA instance must create and maintain the authoritative session.

The host machine owns:

- Session identity.
- Participant admission.
- Invitation validity.
- Participant permissions.
- Current track.
- Playback timeline.
- Queue contents.
- Queue revision.
- Playback generation.
- Session event sequence.
- Synchronization reference clock.
- Session lifecycle.

The guest connects to the host.

A guest may issue authorized session commands, but the host validates and commits them.

A centralized service must not become the authoritative session server.

## 6.1 Connection establishment

Investigate secure direct connectivity using:

- LAN discovery.
- IPv6.
- NAT traversal.
- STUN.
- ICE.
- QUIC.
- WebRTC DataChannels.
- Authenticated rendezvous.
- TURN or equivalent transport relaying where required.

Select mechanisms based on measured reliability, complexity, operating-system compatibility, and security.

Do not assume that all residential networks permit direct incoming connections.

Account for:

- Carrier-grade NAT.
- Symmetric NAT.
- Windows Firewall.
- Restrictive institutional networks.
- Dynamic public IP addresses.
- IPv4-only networks.
- IPv6 availability.
- Changing network interfaces.

The normal user experience must not require manually configuring router port forwarding.

Do not automatically modify router or firewall configuration without understandable consent.

## 6.2 Optional rendezvous and relay

If internet connectivity requires supporting infrastructure, implement a minimal rendezvous service.

The rendezvous service may:

- Register a host's temporary invitation.
- Resolve short invitation codes.
- Exchange connection-establishment information.
- Help establish a peer connection.
- Relay encrypted protocol traffic when direct connectivity fails.

It must not:

- Own the session state.
- Own the queue.
- Control playback.
- Become the session clock authority.
- Require provider credentials.
- Access decrypted session traffic when end-to-end encrypted transport is implemented.

Investigate hosting this supporting infrastructure on my authorized server under a configurable domain, potentially within watchthelight.org.

Do not change production DNS records or deploy public infrastructure without approval.

The host must remain authoritative even when a relay is used.

Clearly distinguish between:

- Direct peer connection.
- Relayed peer connection.
- Local network connection.
- Connection unavailable.

## 6.3 Host lifecycle

The host's application must continue maintaining the Pod when minimized or placed in the system tray.

Closing the visible window should not accidentally terminate an active Pod.

If the host explicitly ends the Pod, both participants must receive a clear session-ended event.

If the host loses connectivity, the guest enters a reconnecting state while retaining the last confirmed session snapshot.

If the host returns within the configured grace period, restore the session securely.

Do not implement automatic host migration in the initial version unless it can be done without violating session consistency.

If the host quits permanently, the Pod ends.

Both users should retain the ability to continue listening independently.

---

# 7. Invitations and Pod creation

The home screen must present two primary actions:

**Create a Pod**

**Join a Pod**

Creating a Pod must:

1. Detect the local music provider.
2. Connect to the provider.
3. Start the embedded host server.
4. Establish available transport mechanisms.
5. Generate a secure session identity.
6. Generate an invitation code.
7. Generate an invitation link.
8. Present a waiting-for-friend state.
9. Admit the guest.
10. Enter the synchronized listening experience.

Use a six-character, unambiguous short code, such as:

`K7VX4P`

Exclude easily confused characters.

Support a custom URI scheme:

`orca://join/K7VX4P`

Support secure HTTPS invitation links through the configured rendezvous domain.

The production invitation link should contain a sufficiently high-entropy invitation token.

Short codes are convenience identifiers, not substitutes for strong authentication.

Implement rate limiting, expiration, revocation, and protection against invitation guessing.

The host must enforce a maximum of two participants.

Support one-click copying of:

- Invitation code.
- Invitation link.

The guest must be able to join directly through a received link.

If ORCA is not installed, provide clear installation instructions.

Avoid mandatory account creation.

Allow both participants to configure a local display name and optional avatar.

---

# 8. Automatic provider discovery

When ORCA launches, detect Spotify and TIDAL.

Differentiate:

- Not installed.
- Installed but not running.
- Running.
- Available for control.
- Connected.
- Actively playing.
- Connected with limited capabilities.
- Temporarily unavailable.
- Error.

If one provider is available, select it by default.

If both are available, present a polished provider selection interface.

If a supported provider is installed but closed, offer to launch it.

Remember the last selected provider.

Support:

- Spotify ↔ Spotify.
- TIDAL ↔ TIDAL.
- Spotify ↔ TIDAL.
- TIDAL ↔ Spotify.

Verify each combination independently.

Provider adapters must expose explicit capability flags for:

- Track observation.
- Artwork.
- Playback position.
- Play.
- Pause.
- Seek.
- Next.
- Previous.
- Track loading.
- Search.
- Queue observation.
- Queue modification.
- Playback event subscription.

Unsupported capabilities must be visibly disabled or otherwise accurately represented.

Do not implement controls that silently fail.

Observe authorized playback changes made in the native streaming applications where supported.

---

# 9. Universal track identification

Develop a provider-independent canonical track representation.

Use ISRC where available, supplemented by:

- Track title.
- Artist.
- Featured artists.
- Album.
- Duration.
- Release information.
- Explicit-content status.
- Recording version.
- Provider-specific identifiers.

Distinguish between live recordings, remasters, radio edits, extended mixes, covers, instrumentals, acoustic versions, and re-recordings.

Develop a confidence-based matching algorithm.

Do not silently substitute substantially different recordings.

Cache verified mappings where permitted.

Display availability and matching failures in the queue and now-playing interface.

If a matching recording cannot be resolved:

- Notify both participants.
- Offer to skip the recording.
- Offer an alternative where permitted.
- Allow temporarily independent playback.
- Avoid endless automatic retries.

---

# 10. Collaborative shared Pod queue

The shared queue is a primary product feature, not an optional enhancement.

Both participants must be able to manage the same queue in real time.

The Pod queue is independent of provider-specific native queues.

The host maintains the authoritative queue and commits all accepted mutations.

## 10.1 Queue representation

Each queue item should contain:

- Globally unique queue item ID.
- Canonical track identity.
- Provider-specific track mappings.
- Track title.
- Artist.
- Album.
- Duration.
- Artwork reference.
- Participant who added it.
- Creation timestamp.
- Resolution status.
- Availability for each participant.
- Matching confidence where relevant.

A duplicate song must remain distinguishable as a separate queue item.

## 10.2 Shared actions

Both participants should be able to:

- Search for tracks through supported provider interfaces.
- Add tracks.
- Add a track next.
- Append tracks.
- Reorder tracks.
- Drag and drop tracks.
- Remove tracks.
- Skip tracks.
- Move a track to the top.
- Clear upcoming tracks with appropriate confirmation.
- Shuffle the shared queue.
- Repeat the current track.
- Repeat the shared queue.

Both participants have equal queue-editing privileges by default.

The host may optionally restrict playback or queue management through settings.

## 10.3 Queue consistency

Use stable item identifiers and authoritative queue revisions.

Do not implement reordering exclusively through fragile numerical indexes.

Each mutation should contain:

- Unique operation ID.
- Participant ID.
- Base queue revision.
- Mutation type.
- Target queue item ID.
- Relevant destination or ordering reference.

Implement deterministic handling of:

- Simultaneous additions.
- Simultaneous reorders.
- Removal while another participant is dragging.
- Duplicate operations.
- Stale revisions.
- Conflicting mutations.
- Reconnection.
- Out-of-order network delivery.
- Concurrent skip commands.

Optimistic frontend updates are permitted, but rejected or conflicting changes must reconcile against the authoritative snapshot.

Prevent accidental duplicate queue entries caused by retransmission.

## 10.4 Queue interface

Provide a permanently accessible queue panel in the active Pod experience.

At normal desktop dimensions, prefer displaying the queue beside the now-playing area.

Allow the panel to collapse for a cinematic listening mode.

Every queue row should display:

- Album artwork.
- Track title.
- Artist.
- Duration.
- Added-by participant.
- Drag handle when appropriate.
- Availability warning when applicable.
- Context menu.

Use small participant avatars or initials to indicate who added each song.

Distinguish the current track from upcoming tracks.

Show queue length and estimated remaining listening time.

Provide tasteful insertion, removal, and reorder animations.

Do not turn the queue into a spreadsheet or administration panel.

The shared queue must feel immediate, collaborative, and native.

---

# 11. Synchronization engine

Develop a dedicated synchronization engine.

The host's monotonic clock provides the authoritative session time reference.

Maintain:

- Current canonical track.
- Playback state.
- Reference playback position.
- Host reference timestamp.
- Playback generation.
- Playback sequence.
- Queue revision.
- Participant readiness.
- Per-peer connection status.
- Estimated clock offset.
- Estimated clock uncertainty.
- Measured network latency.

Investigate NTP-inspired clock synchronization using four timestamps:

- Guest send time.
- Host receive time.
- Host send time.
- Guest receive time.

Estimate host-to-guest clock offset and round-trip latency.

Use robust filtering to reduce the effect of scheduling delays, asymmetric latency, and outliers.

Do not assume that network round-trip time directly represents one-way latency.

Account for:

- Clock offset.
- Clock drift.
- Network jitter.
- Command dispatch latency.
- Provider command execution latency.
- Playback observation latency.
- Track-loading delays.
- Buffering.
- Operating-system scheduling.

Estimate expected playback position from authoritative session time.

Investigate scheduled playback transitions where both providers support them.

Where scheduled starts or preloading are unavailable, use a best-effort coordinated start and measured correction.

Implement a drift controller with:

- Deadband.
- Hysteresis.
- Correction threshold.
- Correction cooldown.
- Outlier rejection.
- Adaptive latency estimation.
- Maximum correction frequency.
- Track-transition stabilization.
- Reconnection recovery.

Avoid aggressive repeated seeking.

Do not assume that modifying playback speed is supported.

Initial engineering targets:

- Preferred steady-state alignment: below 150 ms.
- Acceptable steady-state alignment: below 300 ms.
- Meaningful desynchronization detection: within approximately two seconds.
- Ordinary reconnection recovery: within approximately five seconds after connectivity returns.

These are engineering targets, not guaranteed outcomes.

Report actual measured results.

Explicitly distinguish provider-reported position alignment from verified audible alignment.

## 11.1 Event provenance

Observe authorized native-player actions and propagate them into the Pod.

Avoid feedback loops when a remote action causes the local provider to emit a new event.

Implement:

- Command provenance.
- Correlation identifiers.
- Event deduplication.
- Playback generations.
- Sequence numbers.
- Command acknowledgment.
- Stale-event rejection.
- Remote-command suppression windows where necessary.

Host and guest must be able to control playback without fighting each other's clients.

---

# 12. Technical telemetry and synchronization tuning

ORCA should expose meaningful technical information without sacrificing its premium visual design.

The main interface should contain a very small, understated telemetry strip.

Example:

`P2P · RTT 38ms · OFFSET +12ms · DRIFT −24ms · LOCKED`

For a relayed connection:

`RELAY · RTT 84ms · OFFSET −17ms · DRIFT +61ms · LOCKED`

The values must come from actual instrumentation.

Do not fabricate or randomly animate telemetry.

Use compact monospaced typography, restrained opacity, and consistent alignment.

The strip should feel like a subtle piece of precision instrumentation.

It should be visible to technically interested users without distracting from the artwork.

## 12.1 Compact telemetry

Display where available:

- Direct or relayed transport.
- Round-trip latency.
- Estimated host-clock offset.
- Estimated playback drift.
- Synchronization state.

Use explicit signs and units.

Do not confuse clock offset with playback-position error.

Provide tooltips explaining each quantity.

Indicate stale or uncertain measurements.

## 12.2 Expanded synchronization inspector

Clicking the telemetry strip should open a compact diagnostics inspector.

Include:

- Host or guest role.
- Connection transport.
- Protocol version.
- Session uptime.
- Round-trip latency.
- Latency distribution.
- Jitter.
- Estimated host clock offset.
- Clock offset uncertainty.
- Estimated clock drift.
- Local playback position.
- Expected playback position.
- Playback-position error.
- Provider command latency.
- Last successful correction.
- Number of corrections.
- Current correction threshold.
- Packet loss where measurable.
- Connection recovery history.
- Provider capability information.

Provide small live time-series graphs for:

1. Playback error.
2. Network latency.
3. Clock offset.

Keep graphs bounded in memory.

Avoid pretending a provider-reported position is a direct measurement of acoustic output.

## 12.3 Synchronization tuning

Provide an advanced tuning panel.

Investigate configurable parameters for:

- Clock sampling interval.
- Sample window size.
- Playback observation interval.
- Drift deadband.
- Correction threshold.
- Correction cooldown.
- Track-start lead time.
- Maximum correction rate.
- Latency compensation.
- Reconnection behavior.

Provide presets:

- **Balanced:** Default general-purpose behavior.
- **Precision:** More aggressive correction where supported.
- **Smooth:** Fewer corrections and reduced playback interruption.
- **Custom:** User-defined advanced parameters.

Recommended starting values must be derived from actual testing.

Clamp settings to reasonable, validated ranges.

Clearly explain the trade-off between tight synchronization and audible interruption.

Provide:

- Restore defaults.
- Resynchronize now.
- Reset clock estimator.
- Export redacted diagnostics.

Do not require the user to tune these parameters to obtain a functional experience.

The default configuration must be robust.

---

# 13. Visual direction

ORCA must feel like a premium desktop music application.

It must not resemble:

- A generic shadcn dashboard.
- An administration console.
- A developer utility.
- A generic Electron application.
- An AI-generated SaaS template.
- A Spotify clone with a different logo.

The visual direction combines:

- PixelDock's craftsmanship.
- Spicetify Luminous.
- Cinematic album-art environments.
- Refined glass materials.
- Apple-inspired continuous curvature.
- Subtle technical instrumentation.

The central design principle is:

**The music creates the environment.**

The two participants create the presence.

The synchronization engine creates the shared experience.

Everything else should quietly support those three elements.

---

# 14. Dynamic Gaussian-blurred artwork

Build a dedicated ambient rendering system.

When a track changes:

1. Obtain permitted album artwork.
2. Prepare an appropriately sized texture.
3. Analyze dominant and secondary colors.
4. Generate an adaptive ambient palette.
5. Generate a Gaussian-blurred version of the actual artwork.
6. Calculate surface tints and accent colors.
7. Crossfade into the new environment.
8. Maintain consistent text and control contrast.

Do not merely derive a generic two-color gradient from the artwork.

The actual artwork should establish the background's composition, color distribution, and visual atmosphere where provider permissions allow.

Use a layered environment containing:

- Oversized Gaussian-blurred artwork.
- Adaptive darkening or luminance overlay.
- Restrained vignette.
- Optional extremely subtle material grain.
- Translucent foreground surfaces.

Avoid gratuitous gradients and excessive saturation.

Evaluate GPU-accelerated rendering, cached blurred textures, and efficient compositing.

Suggested initial motion ranges:

- Album artwork transition: 350–550 ms.
- Background transition: 700–1200 ms.
- Surface tint transition: 400–800 ms.
- Interactive feedback: 100–180 ms.

Tune these through visual evaluation.

Test:

- Bright white covers.
- OLED-black covers.
- Highly saturated covers.
- Monochromatic covers.
- Noisy covers.
- Missing artwork.
- Rapid track changes.
- Artwork retrieval failures.

Maintain WCAG AA contrast where applicable.

Verify provider artwork usage, transformation, and caching permissions.

When artwork processing is unavailable or not permitted, use an independently generated ambient fallback.

The default visual environment should use near-black surfaces, restrained sage accents, and premium monochromatic styling.

---

# 15. Apple-inspired continuous corners

Implement a centralized continuous-corner geometry primitive.

Do not rely exclusively on ordinary CSS border-radius.

Investigate superelliptical geometry:

    |x/a|^n + |y/b|^n = 1

Also investigate curvature-continuous Bézier-based rounded rectangles.

Do not assume a single superellipse exponent accurately reproduces every Apple component.

Use approximately 60% corner smoothing as a starting visual reference.

Develop a reusable component that supports:

- Independent width and height.
- Nominal radius.
- Corner smoothing.
- Border.
- Background.
- Clip path.
- Focus outline.
- Nested corner geometry.

Apply consistent geometry to:

- Album artwork.
- Participant surfaces.
- Buttons.
- Inputs.
- Queue rows.
- Settings panels.
- Popovers.
- Dialogs.
- Compact player.
- Floating controls.

Ensure nested surfaces follow mathematically coherent corner relationships.

Avoid awkward corner spacing.

Validate the implementation against the actual WebView2 runtime.

Ensure geometry does not break accessibility, scrolling, pointer interaction, shadows, or keyboard focus.

Produce comparative visual documentation showing conventional circular radii versus the final continuous-corner implementation.

---

# 16. Integrated custom window chrome

Remove the conventional Windows title bar.

Implement a custom integrated title bar using supported Tauri and operating-system mechanisms.

The title bar should visually merge into the ambient artwork background.

Include:

- ORCA identity.
- Pod status.
- Invite action.
- Settings access.
- Minimize.
- Maximize.
- Restore.
- Close.

Support:

- Native dragging.
- Double-click maximize and restore.
- Resize hit zones.
- Windows Snap where supported.
- DPI awareness.
- Multi-monitor operation.
- Taskbar integration.
- Alt-Tab integration.
- Accessible window controls.
- Keyboard shortcuts.
- Correct maximized behavior.

Use restrained monochromatic window-control icons.

Use native Windows window corner geometry where available.

Do not simulate rounded window corners through broken transparent margins.

Validate behavior on Windows 11 rather than assuming a frameless window behaves correctly.

---

# 17. Main active Pod layout

Design the desktop application around an approximately 1100 × 740 logical-pixel starting size.

Tune the dimensions through visual evaluation.

The default composition should contain five principal areas.

## A. Integrated title bar

Minimal ORCA wordmark, connection state, invite action, settings, and custom window controls.

## B. Participant presence

Display both participants as visually equal members of the Pod.

Show:

- Avatar.
- Display name.
- Provider.
- Host or guest role.
- Connection state.
- Listening status.

Use a subtle visual connection between participants when synchronized.

Do not present the participants as administrative table rows.

## C. Now playing

The dominant visual centerpiece.

Include:

- Large continuous-corner album artwork.
- Track title.
- Artist.
- Album.
- Local provider identification.
- Optional verified playback-quality details.

The artwork should receive substantial visual prominence.

## D. Shared queue

A dedicated right-side panel, visible by default on sufficiently wide windows.

Include:

- Queue heading.
- Add-track control.
- Current track.
- Upcoming tracks.
- Participant attribution.
- Reorder handles.
- Availability indicators.
- Context actions.
- Remaining queue duration.

Allow collapsing the panel.

## E. Playback controls and telemetry

Provide an integrated lower control surface containing:

- Previous.
- Play or pause.
- Next.
- Timeline.
- Elapsed time.
- Total duration.
- Repeat.
- Shuffle.
- Local volume.

Volume remains independent for each listener.

Below or within the lower surface, include the extremely compact technical telemetry strip.

The technical information should never compete visually with the music.

---

# 18. Design system

Create a centralized design-token architecture.

Define:

- Spacing.
- Typography.
- Font weights.
- Line heights.
- Letter spacing.
- Continuous corners.
- Surface opacity.
- Material blur.
- Elevation.
- Border thickness.
- Shadow.
- Motion.
- Easing.
- Focus indicators.
- Adaptive color palettes.

Evaluate Inter for interface typography and JetBrains Mono for telemetry and invitation codes.

Use a coherent icon library.

Avoid emoji as interface icons.

Avoid oversized badges, inconsistent cards, excessive shadows, and needless visual ornamentation.

Make all screens feel like parts of the same carefully designed product.

---

# 19. Screens and interaction states

Fully implement and visually refine:

1. Startup.
2. Provider discovery.
3. Provider selection.
4. Home.
5. Create Pod.
6. Join Pod.
7. Waiting for friend.
8. Active Pod.
9. Track search.
10. Shared queue.
11. Settings.
12. Synchronization inspector.
13. Synchronization tuning.
14. Compact player.
15. Connection lost.
16. Provider disconnected.
17. Invalid invitation.
18. Expired invitation.
19. Pod full.
20. Track unavailable.
21. Reconnecting.
22. Friend temporarily away.
23. Host disconnected.
24. Session ended.
25. Empty playback.
26. Update available, if implemented.

Do not leave raw browser alerts, unfinished dialogs, placeholder components, or unstyled errors.

Every state should feel intentionally designed.

---

# 20. Compact player and system tray

Provide a dedicated compact player mode.

Suggested minimum composition: approximately 360 × 160 logical pixels.

Include:

- Album artwork.
- Track title.
- Artist.
- Playback controls.
- Friend presence.
- Tiny synchronization indicator.

Allow optional always-on-top behavior.

Provide system tray integration.

The tray should expose:

- Open ORCA.
- Current Pod status.
- Host or guest state.
- Play or pause.
- Resynchronize.
- Leave or end Pod.
- Quit.

Hosting must continue while ORCA is minimized.

The user must be warned before quitting an active host session.

Reduce rendering and unnecessary polling while minimized.

---

# 21. Security and privacy

ORCA is a private two-person application.

Requirements:

- No advertising.
- No analytics by default.
- No unnecessary cloud accounts.
- No music-stream interception.
- No provider password collection.
- No provider session-cookie interception.
- No credentials in logs.
- Secure peer authentication.
- Encrypted transport.
- Secure random invitation tokens.
- OS-protected secret storage.
- Strict Tauri capabilities.
- Restrictive content security policy.
- Input validation.
- Secure deep-link handling.
- Bounded protocol messages.
- Rate limiting.
- Protection against participant impersonation.
- Protection against replayed session commands.

Evaluate the host server's exposed network surface.

Do not expose privileged local control interfaces to the public network.

Use least-privilege permissions.

Treat all remote metadata, artwork URLs, invitation parameters, and peer messages as untrusted.

Provide redacted diagnostic exports.

Document all external network destinations and their purposes.

Audit the dependency supply chain.

---

# 22. Performance

ORCA should be sufficiently lightweight to leave running continuously.

Measure:

- Startup time.
- CPU usage.
- GPU usage.
- Memory consumption.
- WebView2 child-process memory.
- Host server overhead.
- Network traffic.
- Artwork processing cost.
- Queue mutation latency.
- Synchronization performance.
- Background rendering smoothness.

Initial engineering targets:

- Near-zero idle CPU utilization where practical.
- Smooth 60 FPS interface animations.
- Warm startup around three seconds or less.
- Preferably below 200 MB desktop memory consumption, including attributable WebView2 processes.
- Minimal host-server overhead.
- No persistent high-frequency polling without justification.

These targets are not permission to fabricate favorable results.

Measure and report actual behavior.

---

# 23. Visual concept laboratory

Before finalizing the interface, implement at least three genuinely distinct visual directions.

## Concept A — Luminous

Cinematic album-art environments, translucent glass, and large expressive compositions.

## Concept B — PixelDock

OLED-oriented precision, restrained colors, compact information density, and carefully engineered geometry.

## Concept C — Continuum

A refined synthesis of both, with continuous corners, ambient artwork, balanced participant presence, collaborative queue, and subtle instrumentation.

Concept C is the preferred initial direction.

Produce actual rendered screenshots from functioning frontend prototypes.

For each concept, demonstrate:

- Waiting for friend.
- Active synchronized Pod.
- Spotify and TIDAL participants.
- Shared queue.
- Queue reordering.
- Technical telemetry.
- Expanded synchronization inspector.
- Compact player.
- Bright artwork.
- Dark artwork.
- Saturated artwork.
- Missing artwork.
- Reconnecting state.

Evaluate:

- Visual refinement.
- Composition.
- Typography.
- Geometry.
- Readability.
- Originality.
- Motion.
- Accessibility.
- Performance.
- Interaction efficiency.

Do not settle for the first acceptable design.

Iterate until the interface feels genuinely premium.

---

# 24. Testing and verification

Create deterministic simulated providers for automated testing.

## Protocol testing

Verify:

- Pod creation.
- Secure admission.
- Two-person limit.
- Guest authentication.
- Invitation expiration.
- Invitation revocation.
- Direct connection.
- Relayed connection.
- Host authority.
- Reconnection.
- Stale events.
- Duplicate events.
- Out-of-order events.
- Invalid commands.
- Concurrent playback commands.

## Queue testing

Verify:

- Both users adding tracks simultaneously.
- Both users reordering simultaneously.
- Queue additions during playback transitions.
- Duplicate songs.
- Removing the current track.
- Removing a track being reordered.
- Reconnection with an outdated queue revision.
- Failed track resolution.
- Optimistic update reconciliation.
- Queue persistence throughout the active session.

## Synchronization testing

Simulate:

- Network latency from 0–1000 ms.
- Jitter.
- Packet loss.
- Temporary disconnects.
- Clock offsets.
- Clock drift.
- Asymmetric network delays.
- Slow provider commands.
- Delayed observation events.
- Buffering.
- Concurrent controls.
- Provider failures.

Record actual synchronization-error distributions.

Produce median, percentile, maximum, and recovery-time measurements where meaningful.

## Live provider testing

Test real Spotify and TIDAL installations using authorized accounts and supported control mechanisms.

Do not classify a simulated provider as a successful live integration.

If two real accounts or separate computers are unavailable, report that limitation explicitly.

Maintain a compatibility matrix distinguishing:

- Passed live.
- Passed simulation.
- Partially supported.
- Not tested.
- Failed.
- Unsupported through permitted interfaces.

## UI testing

Verify:

- Onboarding.
- Provider discovery.
- Host creation.
- Joining.
- Clipboard actions.
- Deep links.
- Queue editing.
- Diagnostics.
- Tuning controls.
- Window resizing.
- Custom title bar.
- Windows Snap behavior.
- DPI scaling.
- Keyboard navigation.
- Reduced motion.
- Artwork transitions.
- Compact player.
- Tray behavior.

## Release validation

Verify the executable installer on a clean Windows installation where practical.

Confirm:

- Installation.
- Launch.
- Provider discovery.
- Pod creation.
- Uninstallation.
- Upgrade behavior.
- Artifact checksum.
- Version consistency.
- Required runtime dependencies.

---

# 25. Development gates

## G0 — Research and repository initialization

- Create private GitHub repository.
- Clone and inspect Attune.
- Locate PixelDock.
- Research Luminous and Liquify.
- Research continuous-corner geometry.
- Establish provider feasibility.
- Document licensing constraints.
- Establish baseline architecture.
- Initialize engineering records and CI.

## G1 — Architecture and protocol

- Select the technology stack.
- Design embedded host server.
- Define peer transport.
- Design optional rendezvous infrastructure.
- Define session protocol.
- Define queue consistency model.
- Define synchronization invariants.
- Establish the threat model.

## G2 — Design laboratory

- Create ORCA branding.
- Implement design tokens.
- Implement continuous corners.
- Implement Gaussian artwork rendering.
- Implement custom window chrome.
- Produce three functional visual concepts.
- Capture comparative screenshots.
- Select and refine the final design.

## G3 — Functional peer-to-peer vertical slice

Demonstrate two ORCA instances using simulated providers.

Complete:

- Host creation.
- Guest joining.
- Shared playback.
- Play and pause.
- Seek.
- Shared queue.
- Concurrent queue editing.
- Clock synchronization.
- Telemetry.
- Disconnect and reconnect.
- Session termination.

## G4 — Live provider integration

- Implement authorized Spotify adapter.
- Implement authorized TIDAL adapter.
- Implement cross-provider track matching.
- Validate live playback operations.
- Record unsupported capabilities.
- Measure real synchronization behavior.

## G5 — Complete product experience

- Finish collaborative queue.
- Finish artwork environment.
- Finish onboarding.
- Finish share links.
- Implement compact player.
- Implement tray hosting.
- Implement diagnostics and tuning.
- Refine error states.

## G6 — Hardening

- Perform fault injection.
- Audit security.
- Profile performance.
- Test prolonged sessions.
- Test concurrent commands.
- Test queue conflicts.
- Validate accessibility.
- Validate packaging.

## G7 — Release

- Build Windows installer through GitHub Actions.
- Generate checksums.
- Create GitHub prerelease.
- Attach .exe release artifacts.
- Publish accurate release notes within the private repository.
- Complete installation documentation.
- Record validation evidence.
- Capture final screenshots.

## G8 — Maintenance readiness

- Establish release automation.
- Establish issue templates.
- Document regression-testing procedures.
- Document provider integration maintenance.
- Document protocol compatibility.
- Maintain a prioritized backlog.
- Ensure the project can be resumed by another engineering agent without reconstructing undocumented context.

Proceed autonomously through reversible development steps.

The creation and maintenance of the private ORCA GitHub repository and its private releases are authorized.

Stop before public repository publication, public infrastructure deployment, DNS changes, paid purchases, or actions requiring credentials that have not been provided.

---

# 26. Persistent engineering records

Maintain PROJECT_STATE.md throughout development.

It must identify:

- Current gate.
- Completed work.
- Pending work.
- Blockers.
- Architectural decisions.
- Provider capabilities.
- Known limitations.
- Relevant commits.
- Latest release.
- Current test results.
- Next concrete actions.

Maintain an engineering ledger and architectural decision records.

Record upstream commit references.

Store reproducible test procedures and validation evidence.

Do not allow critical implementation knowledge to exist exclusively inside transient conversation context.

The repository itself must remain the authoritative engineering record.

---

# 27. Definition of done

ORCA is complete when:

- A maintained GitHub repository exists.
- GitHub Actions builds and tests the application.
- Downloadable .exe release artifacts exist.
- Both users can install ORCA.
- Spotify and TIDAL discovery works for verified configurations.
- The creator becomes the authoritative host server.
- The guest can join using a code or shared link.
- Direct or relayed connectivity functions as documented.
- Exactly two participants are enforced.
- Both users can independently stream through their providers.
- Supported playback operations synchronize correctly.
- Both users can add, reorder, and remove shared queue items.
- Concurrent queue changes reconcile correctly.
- Cross-provider track matching works for verified recordings.
- The album artwork dynamically establishes the visual environment where permitted.
- Continuous corner geometry is implemented consistently.
- Custom integrated window chrome works.
- Technical synchronization telemetry is accurate and unobtrusive.
- Advanced synchronization tuning is functional.
- The host continues operating in the tray.
- Security-sensitive data is handled appropriately.
- Actual integration and performance results are documented.

A critical unverified integration must not be concealed behind a visually complete interface.

If a provider restriction makes a requirement impossible through authorized mechanisms, explicitly identify the limitation and deliver the maximum permitted functionality.

---

# 28. Final directive

ORCA should feel like a small digital environment that two people share through music.

It should be visually beautiful enough to leave open on a second monitor for hours, technically interesting enough for an engineer to inspect its synchronization behavior, and simple enough for a friend to install, paste an invitation link, and immediately understand.

The user should never need to understand networking, NAT traversal, clock synchronization, queue consistency, or provider APIs merely to listen to music with a friend.

Those complexities belong beneath the surface.

Begin with G0.

Research the actual implementations, initialize the repository, establish technical feasibility, and then engineer ORCA end to end.
