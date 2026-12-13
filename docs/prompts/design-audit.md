<!-- <wtl> project: orca | file: docs/prompts/design-audit.md | author: watchthelight </wtl> -->

# Orca: design audit directive

The owner's message of 2026-12-13, word for word. It came without the screenshots it names,
so the baseline is a set of captures of `main` taken at the start of the work
(docs/design/audit-2026-12.md).

Conduct a comprehensive visual, linguistic and engineering design audit of Orca, followed by implementation of the resulting improvements. Use the attached screenshots as your visual baseline. Read CLAUDE.md, PROJECT_STATE.md and existing project directives before proceeding.

Before implementing changes, develop an underlying understanding of why professionally designed software feels human.

RESEARCH

Research Apple’s Human Interface Guidelines, Microsoft’s Windows design guidelines, Nielsen Norman Group’s usability research, and academic research into AI design homogenization, particularly Shin et al. (2026), Wadinambiarachchi et al. (2024), and Sourati et al. (2026).

Investigate why AI-assisted design converges on predictable compositions, unnecessary containers, decorative hierarchy, excessive symmetry, explanatory filler and artificially concise language.

Study actual shipping desktop applications. Examine how experienced designers exercise contextual judgment through optical alignment, typography, negative space, proportional scaling, material composition and interaction design.

Develop an understanding of the underlying principles rather than memorizing another collection of stylistic prohibitions.

VISUAL DESIGN

Critically evaluate the current implementation, including these observations:

- Track titles appear disproportionately thin relative to surrounding typography.
- Maximized windows expose weaknesses in spatial composition.
- Saturated artwork produces recognizable background geometry that competes with foreground content. Investigate resolution-dependent Gaussian blur and luminance management.
- Participant information and secondary controls need stronger intentional hierarchy.
- Independent foreground and environmental transitions produced contrast as low as 1.04:1 during an external audit.
- Evaluate continuous corners, spacing, iconography, control proportions, typography and motion at actual rendering sizes.

INTERFACE LANGUAGE

- "The player holds an excerpt of this track only" exposes internal engineering terminology.
- The invitation screen communicates waiting twice.
- Queue totals exclude the current track without clearly communicating that distinction.
- Audit every visible string, tooltip, error, accessibility label and confirmation for clarity, necessity, naturalness and contextual accuracy.
- Understand why excessive minimalism can sound equally artificial as excessive explanation.
- Examine how professional UX writers decide when additional explanation is genuinely helpful.

ENGINEERING AND INTERACTION

Independently reproduce these external audit findings against current main.

- Queue.svelte permits actions inconsistent with current permissions and loses focus and scroll position during certain interactions.
- Controls.svelte, SyncPanel.svelte and standing.ts can communicate misleading synchronization states.
- AddTracks.svelte recommends actions that cannot succeed under certain catalog configurations.
- surroundings.svelte.ts and Artwork.svelte require investigation into premature transitions and obsolete artwork under reduced motion.
- Stage.svelte can clip track information during failures.
- scripts/slop_lint.py skips Svelte components and relies on lexical matching incapable of evaluating contextual meaning. Improve coverage, false-positive handling and regression testing.

Examine the entire application for related deficiencies beyond this list. Skip anything already resolved.

DESIGN REQUIREMENTS

Preserve the established identity and functionality of Orca.

- Orca, never ORCA.
- No slogans, marketing language, redundant subtitles or unnatural minimalist prose.
- Pale yellow-peach Sunrise environment before playback.
- Luminous-style Gaussian-blurred album artwork during playback.
- Apple-inspired continuous corners.
- Integrated custom title bar.
- Restrained typography, surfaces and motion.
- Collaborative queue and miniature synchronization telemetry.

Preserve intentional whitespace. Resist filling it with decorative components, explanatory prose or arbitrary surfaces. Avoid unnecessary architectural changes.

IMPLEMENTATION AND VERIFICATION

For each proposed correction, establish the problem, its underlying cause, its effect on the listener and the design principle supporting the solution. Distinguish empirical findings from aesthetic preferences.

Produce meaningfully different working composition alternatives and evaluate actual rendered screenshots at minimum, default, maximized and 150% display scaling.

Test artwork extremes, transitions, reduced motion, empty states, failure states and compact mode. Target 4.5:1 normal text contrast throughout transitions.

Implement the strongest refinements, preserve working functionality and develop meaningful regression tests. Provide measured before-and-after comparisons and explicitly identify anything unverified.

Document your research and resulting design principles within the repository so future development consistently applies them.

Your ultimate objective is to develop lasting design judgment that extends beyond the specific corrections in this prompt. Research thoroughly, critique independently, implement deliberately and verify everything you reasonably can.
