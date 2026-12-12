<!-- <wtl> project: orca | file: docs/prompts/design-intervention.md | author: watchthelight </wtl> -->

# Orca — Design Intervention Directive

Pause your current visual implementation and critically reassess the interface.

The current visual direction looks AI-generated. This is not an acceptable aesthetic outcome.

This directive supersedes conflicting visual requirements in the original project specification. Preserve the existing engineering architecture, provider integrations, host-authoritative networking, shared queue, synchronization engine, repository structure, release automation, and functional requirements.

Do not restart the entire project. Correct the design.

## 1. Understand the actual problem

The objective is not to make the interface look more decorated, more futuristic, more premium, or more complicated.

The objective is to make it look intentionally designed by a highly skilled human product designer.

Research the phenomenon of design homogenization in AI-generated interfaces before proceeding.

Read:

- https://www.microsoft.com/en-us/research/publication/interrogating-design-homogenization-in-web-vibe-coding/
- https://www.mdpi.com/2079-9292/15/15/3458
- https://www.nngroup.com/articles/visual-hierarchy-ux-definition/
- https://www.nngroup.com/articles/gestalt-proximity/
- https://developer.apple.com/design/human-interface-guidelines/layout
- https://developer.apple.com/design/human-interface-guidelines/typography
- https://github.com/febbhav/signs-of-ai-design
- https://impeccable.style/

Treat the informal AI-design antipattern catalogs as critique tools, not scientific authorship detectors.

Read the existing Orca repository's own research again:

- docs/research/visual-references.md
- docs/research/notchpixel.md
- docs/research/continuous-corners.md
- PROJECT_STATE.md
- docs/prompts/orca-directive.md

Your existing Luminous research already identifies several important principles: restrained interface motion, flat tinted surfaces, limited backdrop blur, cached rendering, and the preservation of native interaction patterns.

Apply those findings instead of substituting generic glassmorphism.

The fundamental problem with generated interfaces is that models often reproduce the visual vocabulary of contemporary software without establishing a coherent design rationale.

Every visual element must have a reason to exist.

If a border, shadow, label, badge, gradient, animation, container, or decorative element cannot be justified by function, hierarchy, identity, or meaningful visual composition, remove it.

## 2. Branding correction

The application is named **Orca**.

Not ORCA.

Not O R C A.

Not orca.

Use the title-case spelling consistently across:

- The application wordmark.
- Window titles.
- Dialogs.
- User-facing text.
- Installer.
- GitHub README.
- Release descriptions.
- Documentation.
- Application metadata.

Internal programming identifiers may follow language conventions.

The repository remains watchthelight/Orca.

A session remains a Pod.

Avoid excessive brand repetition. The wordmark should appear once in the primary application chrome, not on every screen.

Do not use widely spaced uppercase letters to manufacture a sense of sophistication.

Develop an original identity that works at 16, 24, 32, 48, and 256 pixels.

Avoid generic sparkle icons, gradient-filled geometric logos, cartoon whales, elaborate aquatic illustrations, or unnecessarily literal ocean imagery.

The name establishes the nautical association. The interface does not need to continually explain it.

## 3. Establish two environmental states

Orca has two primary visual environments.

These are not unrelated themes.

They are two emotional states of the same application, using the same typography, geometry, layout, component anatomy, and interaction system.

### State A: Sunrise

This is the default environment before a song begins playing.

It applies to:

- Application startup.
- Provider discovery.
- Home.
- Creating a Pod.
- Joining a Pod.
- Waiting for a friend.
- An active Pod that has not begun playback.
- Empty playback.
- Missing or unusable album artwork.

The color direction is light, warm, yellowish peach.

Imagine pale sunlight entering a quiet room in the early morning.

Not sunset.

Not a saturated orange gradient.

Not pink.

Not a purple-and-peach AI-generated landing page.

Not a beige productivity dashboard.

Not dark mode with an orange accent.

Use the following as an initial palette to evaluate:

- Pale sunlight: #FFF7D9
- Warm ivory: #FFF1D2
- Light apricot: #FFE8BF
- Soft peach: #F8D4AC
- Muted blush-peach: #F1C3AC
- Primary text: #49372D
- Secondary text: #786455
- Muted structural line: #A98B72 at restrained opacity.

These are starting values, not a requirement to blindly distribute every color throughout the application.

Use perceptually coherent color relationships. Investigate OKLCH for palette generation and contrast correction.

The environment should be primarily luminous yellow-cream with a gentle peach undertone. Peach must not overpower the yellow.

The background may use a carefully constructed, broad, low-frequency color transition.

Avoid visible gradient circles, individual floating orbs, hard color bands, noisy decorative textures, and obvious mesh-gradient presets.

The light should feel continuous and environmental.

The window chrome should participate in this environment.

Foreground controls should use warm charcoal or deep brown neutrals rather than pure black where appropriate.

Do not use peach as the fill for every button.

Use dark text on light surfaces.

Preserve meaningful contrast.

### State B: Luminous

Once a song actually begins playing, transition into an artwork-derived environment inspired directly by Luminous.

Do not activate this environment merely because:

- A provider is detected.
- A Pod is created.
- A track is added to the queue.
- A track is selected but has not begun playing.
- An artwork URL is available.
- The application has cached artwork from a previous session.

The first confirmed playback event initiates the transition.

Use the actual current album artwork as the environmental background where permitted.

Do not simply pick two dominant colors and create an unrelated gradient.

Inspect the Luminous implementation already cloned into the research workspace.

Use its actual visual and technical principles as the starting point:

- Two independently prepared artwork buffers.
- Decoding before presentation.
- Oversized artwork to prevent blurred edge artifacts.
- Gaussian-style image blur.
- Adaptive brightness.
- Restrained palette-derived lighting.
- Opacity-based transitions.
- Cancellation of stale artwork requests.
- Bounded caches.
- Suspension of unnecessary rendering when hidden.

Your research records Luminous's baseline as approximately:

- 24 px background blur.
- 75% background brightness.
- 50% tinted surface opacity.
- 16 px selective surface blur.
- 250 ms artwork crossfade.
- 700 ms palette dissolve.

Treat these as empirically observed reference values, not arbitrary design instructions.

Evaluate them at Orca's actual window dimensions and display scaling.

Orca should look substantially closer to the real Luminous aesthetic than to a generic frosted-glass dashboard.

Retain the unblurred album artwork as the visual centerpiece.

The rest of the interface should emerge naturally from that environment.

Preserve the layout during the transition. Only environmental color, material, foreground contrast, and applicable artwork should change.

No layout jumps.

No white flash.

No intermediate generic black screen.

No independent animations on every component.

### Playback environment state machine

Implement an explicit visual state machine.

SUNRISE:
No confirmed active recording has begun.

TRANSITION_TO_LUMINOUS:
Playback begins and valid artwork is being prepared.

LUMINOUS:
A recording has begun and its artwork environment is available.

TRACK_TRANSITION:
The next recording has begun; the new environment is prepared in the inactive buffer.

RETURN_TO_SUNRISE:
Playback is cleared, the session ends, or no valid current artwork is available after a bounded recovery period.

Pausing a song must not immediately return the application to Sunrise.

Keep its artwork environment during an ordinary pause.

Seeking and buffering must not trigger unnecessary environmental changes.

Rapid track changes must never allow an old artwork request to overwrite a newer recording's environment.

When a song has no artwork, use Sunrise or an appropriate restrained fallback instead of inventing artwork.

The artwork transformation must remain within the provider usage constraints already documented by the project.

## 4. Design antipattern prohibition

Actively audit against the following patterns.

### Cardification

Do not surround every piece of information with an independently rounded rectangle.

Do not place cards inside cards inside larger cards.

Do not create separate boxed sections for information that belongs together naturally.

Use whitespace, alignment, proximity, typography, and occasional hairlines to establish grouping.

Containers are justified only when they communicate a real surface, interaction boundary, scrolling region, or distinct functional context.

The now-playing section does not need an enclosing card simply because it is a section.

### Bento dashboard syndrome

Do not arrange Orca as a grid of interchangeable rectangular tiles.

This is a desktop music companion, not an analytics dashboard.

The composition must be specific to listening together.

Album artwork, track information, playback controls, participants, and queue should occupy positions determined by their importance and interaction relationships.

Do not distribute screen space equally among them.

### Excessive eyebrow labels

Do not prepend every heading with tiny uppercase text.

Prohibited examples include:

- LIVE SESSION
- YOUR EXPERIENCE
- NOW SYNCHRONIZING
- CONNECTION OVERVIEW
- SESSION CONTROL
- SHARED EXPERIENCE

Use ordinary natural-language headings.

Queue.

Settings.

Playback.

Invite.

Technical uppercase labels may appear only where they genuinely function as instrumentation.

### Excessive pills and badges

Do not wrap every status, provider, participant role, or connection state in a capsule.

Prefer inline text, restrained icons, small indicators, and contextual hierarchy.

Spotify and TIDAL are provider identities, not decorative green and blue badges.

Do not display a permanent "LIVE" badge merely because the app is running.

Reserve status treatments for states that users genuinely need to distinguish.

### Generic glassmorphism

Do not put backdrop-filter on every visible component.

Do not use translucent nested cards to simulate depth.

Do not use white glowing borders around every surface.

Do not add glass highlights that have no relationship to the environment.

Luminous's own implementation demonstrates restraint. Its ordinary surfaces are mostly tinted fills, with true backdrop blur reserved for selected elements.

Follow that principle.

### Generic typography

Do not use a large marketing headline, followed by a generic subtitle, followed by three promotional features.

Do not use the same typographic hierarchy as a SaaS landing page.

Do not force every title into the center of its container.

Do not apply excessive negative tracking to ordinary UI text.

Do not use monospace as a decorative substitute for thoughtful typography.

Do not use four unrelated typefaces to communicate different moods.

Choose one primary interface typeface and one secondary instrumentation typeface.

Evaluate Geist, Inter, and Windows' native typography.

Readability and optical balance are more important than fashion.

### Decorative effects

Prohibited without a concrete functional justification:

- Gradient text.
- Neon borders.
- Colored glowing shadows.
- Floating gradient blobs.
- Excessive grain overlays.
- Animated sparkle effects.
- Arbitrary decorative rings.
- Pulsating status indicators.
- Continuous animated borders.
- Decorative waveforms unrelated to actual playback.
- Shimmering backgrounds.
- Hover effects that lift every item.
- Oversized decorative icons.
- Arbitrary lines connecting elements.

A decorative treatment is not intrinsically forbidden because AI uses it. However, in Orca it must be demonstrably part of the visual identity or interaction model, not a default embellishment.

### Excessive rounding

Do not use the same 20 or 24 pixel radius everywhere.

Do not make rectangular inputs and panels look like oversized capsules.

Do not assume increasing the radius makes a component more Apple-like.

Continuous curvature is a geometric treatment, not an excuse to make everything round.

### Excessive explanatory copy

Remove marketing copy from the operational application.

The application does not need to explain that synchronized listening creates magical connections across music platforms.

Instead of:

"Create a synchronized listening experience and connect seamlessly with your favorite people."

Use:

"Create a Pod"

Instead of:

"Your session is currently awaiting the arrival of another participant."

Use:

"Waiting for your friend"

Instead of:

"Your listening experience is perfectly synchronized."

Use:

"In sync"

Do not place descriptions beneath obvious controls.

Do not add motivational messages, slogans, or unnecessary subtitles.

The product's functionality should communicate its purpose.

## 5. Design through composition, not components

Stop thinking of the interface as a collection of reusable cards arranged on a page.

Think of the entire window as one composition.

Start by designing the following:

1. The dominant visual object.
2. The main interaction.
3. The supporting interaction.
4. The secondary information.
5. The quietest information.

In the active Pod, that hierarchy should be:

1. Album artwork and track identity.
2. Playback controls.
3. Shared queue.
4. Participant presence.
5. Technical synchronization information.

The hierarchy may shift temporarily when the user is performing a queue-oriented task.

Do not force all five areas to compete simultaneously.

Establish optical balance through asymmetry where useful.

Do not center every object.

Do not fill every empty area.

Whitespace is part of the composition.

Use negative space to distinguish groups instead of immediately adding borders.

Keep consistent vertical and horizontal alignment across unrelated sections.

Ensure the title bar, now-playing composition, queue, and playback surface feel like one designed window.

The user should not perceive five independently styled web components.

## 6. Sunrise home screen

The home screen should be exceptionally quiet.

It is not a marketing page.

It should contain:

- A small Orca wordmark in the custom window chrome.
- A clear primary action: Create a Pod.
- A clear secondary action: Join a Pod.
- A discreet indication of which music provider is available.
- Settings access.
- Only the additional information necessary to complete the task.

The Sunrise environment is the visual identity of this state.

Do not compensate for its simplicity by adding:

- Feature cards.
- Animated illustrations.
- Provider comparison panels.
- Technical statistics.
- Welcome badges.
- Decorative connection diagrams.
- Promotional copy.
- A giant central whale logo.

The application should feel like an object the user opens, uses, and enjoys, not a product attempting to sell itself.

Explore a compact, optically balanced composition rather than expanding two buttons across an unnecessarily large empty dashboard.

Provide a deliberately designed waiting state when hosting a Pod.

The invitation code should be easy to find and copy.

The empty participant position should feel natural, not like an incomplete dashboard widget.

## 7. Active Pod composition

Once music begins, the application becomes Luminous.

The layout must retain a strong visual hierarchy.

Use a main now-playing region and a dedicated shared queue region.

Do not use multiple oversized panels.

Let the album artwork anchor the main composition.

The artwork should be large enough to establish identity, but it must not make the app feel like a full-screen media poster.

The track title should be the strongest typographic element during playback.

Artist and album information should occupy a subordinate tier.

Both participants should be present without receiving equal visual weight to the recording.

Their identities can appear in a compact shared row or other integrated arrangement.

Show who is hosting and which provider each participant uses, but do not create unnecessarily prominent role badges.

Connection state should be readable at a glance.

Use one small meaningful indicator rather than decorative animated lines between avatars.

Playback controls should feel familiar.

The primary play/pause control should have clear visual priority.

Secondary controls should be quieter.

Volume must remain local to each user.

Do not wrap every transport control in a circular background.

Use background fills only for genuine interactive emphasis.

## 8. Shared queue

The queue is a fundamental part of Orca, not a secondary feature hidden behind several screens.

Both participants must be able to:

- Add tracks.
- Add a track next.
- Remove tracks.
- Reorder tracks.
- Drag tracks.
- Skip tracks.
- Shuffle the queue.
- See who added each track.

Preserve the host-authoritative queue architecture.

Visually, the queue should resemble a thoughtfully designed native music library.

Do not make each track a separate floating card.

Use continuous, aligned list rows.

Each row should have:

- Compact album artwork.
- Track title.
- Artist.
- Duration where space permits.
- Small participant attribution.
- Contextual reorder and removal controls.

Use spacing and alignment to define the list.

Reveal secondary actions on hover or keyboard focus where appropriate.

Ensure those actions remain discoverable and accessible.

The current track may receive one restrained state treatment.

Avoid filling the entire queue with tinted pills and redundant borders.

Dragging should produce a clear insertion position and a coherent preview.

Concurrent queue modifications must reconcile naturally.

The interface should not abruptly jump or lose the user's scroll position after another participant edits the queue.

Keep the add-track action prominent enough to find without turning it into a large promotional button.

Support collapsing the queue for a more minimal listening mode.

## 9. Technical details should be miniature instrumentation

Keep the technical details. They are an intentional part of Orca's personality.

But they must be tiny relative to the primary interface.

Example:

P2P · RTT 38ms · Offset +12ms · Drift −24ms

Use approximately 10–11 logical-pixel monospaced type as an initial reference, subject to accessibility and display-scaling tests.

Use tabular numerals.

Choose a restrained contrast level that remains legible.

Keep the telemetry in a stable location, preferably near the lower window edge or integrated playback area.

Do not give it a dashboard card.

Do not label every measurement with a badge.

Do not add a separate heading called "Synchronization Metrics."

Do not turn the main application into an engineering console.

Clicking the instrumentation should reveal the existing advanced synchronization inspector.

The inspector may display:

- Host-clock offset.
- Network RTT.
- Jitter.
- Estimated playback drift.
- Uncertainty.
- Provider command latency.
- Last correction.
- Correction threshold.
- Correction cooldown.
- Transport path.
- Synchronization presets.
- Manual resynchronization.

Graphs should be thin, precise, and purposeful.

Preserve the distinction between clock offset and playback error.

Never fabricate displayed metrics.

The technical sophistication should reveal itself to the interested user without dominating the experience of someone who simply wants to listen to music.

## 10. Continuous corner geometry

Revisit docs/research/continuous-corners.md.

You have already researched the required geometry.

Now apply it consistently.

Use continuous-curvature corners rather than default circular CSS corners where the actual WebView2 runtime supports them.

Investigate the existing derived native CSS superellipse implementation and compare it visually with the Figma 60% smoothing reference.

Feature-test CSS corner-shape in the shipping Tauri WebView, not merely desktop Chromium.

Do not claim derived geometry is Apple's exact proprietary formula.

Establish a small number of size-dependent geometry tokens.

A tiny icon button, a text input, an album cover, a large panel, and a window corner do not all require the same nominal radius.

Use optical judgment.

For nested surfaces, derive inset corners from the outer geometry rather than assigning unrelated radii.

Inspect the corner transitions at 100%, 125%, 150%, and 200% Windows scaling.

Ensure:

- Borders follow the intended shape.
- Focus outlines remain visible.
- Clipping is accurate.
- Shadows are coherent.
- Hit testing remains correct.
- No corner artifacts appear during transitions.
- Geometry remains stable during resize.

Use an appropriate fallback if native continuous-corner support fails.

The outcome should feel mathematically considered, not excessively rounded.

## 11. Window chrome

The application must retain its custom title bar.

The title bar should participate in the Sunrise or Luminous environment.

Do not visually separate it from the application with an unrelated black header.

Do not make it look like a website navigation bar.

It is window chrome.

Include the small Orca identity and familiar Windows window controls.

Preserve functional dragging, double-click maximize, restore, resize hit zones, keyboard navigation, and native Snap behavior where supported.

The title bar should be compact without feeling cramped.

Window control icons must be optically aligned and use a coherent stroke weight.

Do not use decorative borders around the minimize, maximize, and close controls.

Their normal, hover, pressed, and destructive states should feel native.

## 12. Typography and spacing discipline

Build the design around optical consistency.

Use a limited typography scale.

As an initial desktop reference:

- Instrumentation: 10–11 px.
- Supporting metadata: 11–12 px.
- Ordinary interface text: 13–14 px.
- Section headings: 15–16 px.
- Current track title: 24–32 px depending on available space.

These values are starting points. Evaluate them in the real application.

Use typography hierarchy rather than unnecessary containers.

Do not create near-identical text sizes that differ by one pixel without a reason.

Use consistent line heights.

Use only a few meaningful font weights.

Do not bold every label.

Avoid overly pale gray text.

In Sunrise, secondary text should remain warm and readable.

In Luminous, derive appropriate foreground contrast from the actual environment.

Establish a coherent spacing system, initially based on 4 px increments with permitted optical adjustments.

Use tighter spacing inside related groups and greater spacing between unrelated groups.

Do not distribute an identical 24 px gap between every component.

Mathematical consistency should support visual judgment, not replace it.

## 13. Motion discipline

Motion should communicate state and continuity.

Use animation for:

- Transitioning from Sunrise to Luminous.
- Changing album artwork.
- Adding and removing queue items.
- Reordering queue items.
- Expanding the queue.
- Opening and closing settings.
- Participant arrival.
- Playback-state changes.

Avoid animation for:

- Every hover event.
- Permanent status decoration.
- Arbitrary entrance effects.
- Continuous movement of ordinary controls.
- Large spring animations.
- Unrelated bouncing icons.

Inspect NotchPixel's visible behavior where available.

Do not claim its undocumented timings or implementation are known.

The visual reference is its restraint and precision.

Use quiet easing curves and short interaction transitions.

Background transitions may be longer than ordinary control transitions.

The main application should feel stable during extended listening.

Do not animate the entire interface whenever a new track begins.

Respect reduced-motion preferences.

## 14. Use a deliberate rendering and critique loop

You must stop evaluating the UI exclusively through source code, component existence, and successful compilation.

Launch the actual application.

Capture full-window screenshots at real desktop dimensions.

Use the actual Tauri/WebView2 application where practical, not only a browser preview.

Inspect the resulting screenshots as a visual designer.

Evaluate the current implementation before changing it.

Create a baseline screenshot.

Write a design audit identifying the actual problems visible in that screenshot.

For each problem, record:

- What is visually wrong.
- Which design principle it violates.
- What should change.
- Why that change improves the composition.

Do not perform arbitrary rounds of adding more effects.

After the first correction, produce at least two meaningfully different composition alternatives.

These alternatives must differ in hierarchy, spatial organization, typography, and surface treatment, not merely background color.

Keep the Sunrise and Luminous environmental system common to the alternatives.

Evaluate each against:

- Visual hierarchy.
- Composition.
- Optical alignment.
- Typography.
- Negative space.
- Functional clarity.
- Brand specificity.
- Native desktop character.
- Continuous geometry.
- Material restraint.
- Readability.
- Interaction quality.
- Consistency between environmental states.

Select the strongest composition.

Perform a second refinement pass on the selected direction.

Capture before-and-after screenshots.

Do not present a generic generated concept image as proof that the actual application has been improved.

## 15. Anti-slop acceptance checks

Before considering a screen complete, answer the following:

- Does the composition immediately communicate its primary purpose?
- Is there one clear visual focal point?
- Is the typography hierarchy meaningful?
- Are related controls grouped through proximity?
- Could any container be removed without losing clarity?
- Could any border be removed?
- Could any status badge become ordinary text?
- Could any icon be removed?
- Could any heading be shortened?
- Does each color serve the environment, interaction state, or identity?
- Does the design depend on gratuitous glass effects?
- Does it resemble an interchangeable AI-generated SaaS template?
- Does the interface feel like a desktop application?
- Is the queue easy to use?
- Are keyboard and hover states coherent?
- Are small technical details still readable?
- Does the application remain visually stable when the album artwork changes?
- Does the sunrise environment feel distinctly warm, pale, and natural?
- Is Orca written with the correct capitalization?

Use blur and grayscale inspection to evaluate hierarchy.

Use contrast checks to evaluate accessibility.

Use screenshot comparisons to identify inconsistent spacing and geometry.

Automated linting may help detect suspicious patterns, but it cannot substitute for visual judgment.

Do not game an anti-slop detector by mechanically replacing one cliché with another.

A UI can pass a checklist and still look generic.

The final decision requires actual visual inspection.

## 16. Required design validation states

Inspect and capture:

- Sunrise home screen.
- Sunrise provider selection.
- Sunrise create Pod.
- Sunrise join Pod.
- Sunrise waiting state.
- First transition into Luminous.
- Active Luminous Pod.
- Bright album artwork.
- Dark album artwork.
- Monochromatic artwork.
- Highly saturated artwork.
- Queue with one item.
- Queue with many items.
- Both participants editing the queue.
- Paused playback.
- Buffering.
- Rapid track skipping.
- Missing artwork.
- Reconnecting.
- Compact player.
- Advanced synchronization inspector.
- Settings.
- Maximized window.
- Minimum supported window dimensions.
- Windows scaling at 100%, 125%, 150%, and 200%.

Check for clipping, layout instability, contrast failures, excessive empty space, unnatural spacing, and inconsistent surfaces.

Validate loading and failure states with the same care as successful playback.

A polished happy-path screenshot is insufficient.

## 17. Repository maintenance

Preserve the existing private GitHub repository.

Update the canonical design documentation to reflect this directive.

Create:

- docs/design/visual-direction.md
- docs/design/anti-patterns.md
- docs/design/environment-state-machine.md
- docs/design/geometry.md
- docs/design/visual-audit.md

Adapt paths if the repository already has equivalent documentation.

Do not create redundant files purely to satisfy this list.

Update PROJECT_STATE.md.

Record the visual correction in the engineering ledger.

Maintain meaningful Git commits.

Store representative before-and-after screenshots where permitted, with appropriate test artwork rather than unauthorized copyrighted assets.

Do not commit provider credentials, private user information, or unnecessary generated assets.

Maintain the Windows .exe release pipeline.

Produce a revised prerelease when the visual correction has been implemented and functionally validated.

Do not treat this design intervention as permission to remove features, alter the networking architecture, or weaken provider integration requirements.

## 18. Definition of visual success

Orca should look like an independent desktop music application whose designer has a particular point of view.

Its personality comes from:

- Pale yellow-peach sunrise light before playback.
- Actual artwork-derived Luminous environments during playback.
- Continuous-curvature geometry.
- Precise typography.
- Unobtrusive custom window chrome.
- Quietly presented two-person presence.
- A functional collaborative queue.
- Miniature technical instrumentation.
- Restrained motion.
- Thoughtful negative space.

It does not need to prove that it is sophisticated by adding more visible complexity.

Do not produce another dashboard.

Do not produce another collection of glass cards.

Do not produce a landing page masquerading as a desktop application.

Design the actual experience of opening a small, carefully crafted application, inviting a friend, beginning a song, and watching the entire environment gently change around the music.

The interface should become quieter as the engineering underneath it becomes more sophisticated.

Begin by auditing the current running implementation. Preserve its functionality, correct its visual language, implement the Sunrise-to-Luminous environmental system, and iterate through real rendered screenshots until the product meets this standard.
