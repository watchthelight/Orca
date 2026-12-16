<!-- <wtl> project: orca | file: docs/plans/native-interface-2.6.md | author: watchthelight </wtl> -->
# The native interface for 2.6.0: how it is built and in which order

What is decided is in docs/decisions/0025-native-interface-on-skia.md. This is the work plan
that follows from it. It is a plan: nothing here is done unless PROJECT_STATE.md says so.

## The rule every step is held to

A screen counts as done when its picture has been laid over the picture 2.5.6 draws of the
same state at 100 and at 150 percent, the differing pixels have been counted, and every
difference is either fixed or written down with its reason. "Looks the same" by eye is not
a result. The two programs are driven into the same state through the design laboratory:
2.5.6 with `ORCA_DEV_LAB=<state>`, the new interface with the same word and the same
fixtures (`apps/desktop/src/lab`, ported with the screens).

The sky follows the time of day. Both programs are given the same sun for a comparison.

## The parts

1. `crates/ui`, the toolkit. Nothing of Orca in it.
   - `window`: a winit window without the system's frame, Skia on Direct3D 12, a frame only
     when something changed, per-monitor scale, the resize edges and the caption area.
   - `text`: the faces as the program ships them, shaping with HarfBuzz, the browser's text
     settings (decision 0025), measuring for layout, line breaking, ellipsis.
   - `layout`: Taffy (block, flex, grid) under a small tree of elements with styles named
     like the CSS they replace, so that a component can be read next to its Svelte original.
   - `paint`: rounded boxes, borders, shadows, gradients, clips, images, the blur behind a
     panel, opacity layers, icons from the SVG paths the interface has now.
   - `motion`: transitions with the motion tokens' durations and cubic curves, the enter
     and leave of a screen, the quick blur of Settings, reduced motion.
   - `input`: pointer, wheel and smooth scrolling, keyboard focus and its ring, text fields
     with selection, clipboard and the input method, drag.
   - `access`: the tree for screen readers through `accesskit`, with the names and roles
     the page has today (363 `aria-` and `role` attributes to carry over).
2. `crates/interface`, Orca's screens on that toolkit, in this order: the frame, title bar
   and sky ground with Home; the live sky, the sun dial and the stars; Settings with its
   Friends page; the Pod screen (stage, controls, queue, people, chat, adding tracks, the
   sync panel, reactions, the recap); Intro, Name, Join, Invite, Friends, Standby; the
   compact player; the dialogs. The state logic now in `apps/desktop/src/lib` (9140 lines
   with 35 test files) moves to Rust with its tests.
3. The shell. Today's 79 commands become plain calls. The tray, the single instance, links,
   updates, the loading window, the per-user installation and the phone page's server stay
   what they are and lose the WebView under them.

## The reports the owner asked for

- A/B pictures: every laboratory state from both programs side by side, with the count of
  differing pixels (`scripts/ab`, to be written with the first screen).
- A/B performance: start (`scripts/probes/window-capture.ps1`), memory, processor, threads
  and handles of the whole process tree from System Informer (`scripts/probes/si-profile.mjs`),
  frame times while the sun dial turns and while the queue scrolls.

Both are shown to the owner before he is asked whether 2.6.0 is published.

## What ships meanwhile

The WebView interface stays the program until every screen has passed the rule above. The
new interface is built next to it as its own program file and is not part of a release.
