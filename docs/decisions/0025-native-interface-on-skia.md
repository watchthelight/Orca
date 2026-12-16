<!-- <wtl> project: orca | file: docs/decisions/0025-native-interface-on-skia.md | author: watchthelight </wtl> -->
# 0025: the interface moves from the WebView to Rust, drawn with Skia

- Status: accepted for how it is drawn. The performance part stays open until the new
  interface itself is measured against 2.5.6 (see "Not measured yet").
- Date: 2026-12-16

## Context

The owner asked on 2026-12-16: "Please release 2.6 as a full Rust UI, but carefully research
how to do it perfectly and most performantly without making visual changes." And: "Show me
A/B visual and perf reports before asking me if you can publish." The interface of 2.5.6 is
17363 lines of Svelte, 9140 of TypeScript and 1112 of CSS in 51 components, drawn by WebView2
(counted with `git ls-files` and `wc -l` over `apps/desktop/src`, tests left out). It talks to
the shell through 79 commands. The engine crates stay as they are.

"Without visual changes" decides the question. Layout, colors, gradients and motion can be
copied by any toolkit that lets a program draw what it wants. Text cannot: how a letter's
edge is antialiased belongs to the rasterizer, and two rasterizers give two pictures of the
same font at the same size. So the first thing measured was the text.

## What the browser does with Orca's text

Read from the program itself, WebView2 159 on Windows 11 build 26200, ClearType on in Windows:

- Shaping is HarfBuzz and the fonts go through Skia's DirectWrite font manager
  (chromium: `third_party/blink/renderer/platform/fonts/win/font_cache_skia_win.cc`,
  `shaping/harfbuzz_shaper.cc`).
- The sans face's optical size follows the font size in CSS pixels, at 100 and at 150 percent.
  `text-match opsz` finds every line closest at its own size.
- The browser asks Skia for ClearType text. Orca's screens are drawn on layers that cannot
  take color-fringed text (no opaque ground, or a filter, or a transform:
  `cc/layers/picture_layer_impl.cc`), so the surface names no pixel layout. Asked for ClearType text
  on such a surface, Skia makes the ClearType mask and turns it into gray: the probe below
  gets the browser's picture that way and no other. That is another picture than plain gray
  antialiasing: plain gray came out 12464 of
  17103 text pixels more than 3 levels away in the first run of the probe. Measured on the
  home screen of 2.5.6: 0 of 660 text pixels of the "Create a Pod" button carry a color fringe.
- Text contrast 1.0 and the sRGB curve for the text gamma, which is what Chromium's Windows
  build sets when the registry holds no `Avalon.Graphics` entry for the display
  (`skia/BUILD.gn`, `ui/gfx/font_util_win.cc`). This computer has none. A computer that has
  one gets its values, and the new interface has to read them the same way.

## Measured: who can draw that text

`scripts/probes/text-match` puts eight lines into the page of a debug build of 2.5.6 (the
sans at 12, 14, 16 and 18 pixels in three weights, the serif at 34, the mono at 14), dark on
light and light on dark, takes the browser's picture and the place it gave each line, draws
the same lines three ways and counts the pixels of each line's box that differ. Each way was
tried over the settings a program can choose and the closest is reported. "Text pixels" are
those the browser drew more than 3 levels away from the ground.

| Drawn by | Scale | Text pixels | More than 3 levels apart | More than 16 apart | Worst |
| --- | --- | --- | --- | --- | --- |
| Skia through DirectWrite, ClearType asked, contrast 1.0, sRGB gamma | 100 | 17103 | 0 | 0 | 2 |
| the same | 150 | 32361 | 146 | 66 | 31 |
| swash (hinted, blended at 2.2) | 100 | 17103 | 14051 | 6953 | 118 |
| the same | 150 | 32361 | 22170 | 11142 | 118 |
| Skia's path filler on the font's own outlines | 100 | 17103 | 13009 | 5472 | 152 |
| the same | 150 | 32361 | 20992 | 9131 | 219 |

At 100 percent Skia through DirectWrite is the browser's picture to within rounding: no pixel
more than 2 levels away in any of the sixteen lines. At 150 percent 146 pixels in two of the
sixteen lines differ (the 12 pixel line on dark, the serif line on light) and fourteen lines
are again within 1 level. Why those two differ is not established; a letter that lands in the
neighbouring quarter-pixel position would look like this, and the probe places letters with
Skia's shaper and not with the browser's own arithmetic. The 150 percent picture is the
browser drawing at a device scale of 1.5 through its debugging port, on a display at 100
percent, and not a display at 150 percent.

swash stands for the Rust rasterizers: 41 percent of the text pixels are more than 16 levels
away. Seen at its real size the text is the same face in the same place with visibly softer
and differently weighted edges.

How to run it:

    python scripts/probes/text-match/unpack-fonts.py apps/desktop/node_modules <fonts>
    ORCA_DEV_MANY=1 ORCA_DEV_ACCOUNTS=off ORCA_DEV_PLAYER=sim ORCA_DEV_LAB=home \
      ORCA_DEV_DEBUG_PORT=9390 target/debug/orca.exe        (the build with the pages inside)
    node scripts/probes/text-match/overlay.mjs 9390 runs.json browser.png [1.5]
    cargo run --release --manifest-path scripts/probes/text-match/Cargo.toml -- \
      runs.json browser.png <fonts> <out>

## The options

What each toolkit does was read from its own repository, documentation and issue tracker on
2026-12-16. Versions are the newest released that day.

| Option | Text on Windows | What rules it out |
| --- | --- | --- |
| egui 0.38.1 | its own rasterizer, gray only (issue 2354 open) | text; no optical size (PR 8707 open); rectangular clips only; no blur behind a panel |
| iced 0.14.0 | cosmic-text and swash, gray only | text; linear gradients only; no screen reader support released (issue 552 open) |
| Xilem 0.5.0 with Vello 0.12.1 | Parley and its own glyph renderer, gray | text; calls itself experimental; no blur behind a panel found; 430 MB for a hello world reported (xilem issue 918) |
| GPUI 0.3.0 | DirectWrite, drawn by itself | a variable font draws only its named instances on Windows (gpui issue 420), and Orca's sans is one file with a weight and an optical size axis; no blur of an element, two-color linear gradients only, no shader of the program's own |
| Slint 1.19.1 | Skia can be its renderer; layout by Parley | the nearest of the toolkits: blur behind a panel, conic gradients, AccessKit. No way to set optical size or OpenType features, and no way to ask for the browser's ClearType-to-gray text, its contrast or its gamma. Its free license wants an "About Slint" entry or a badge on the download page, which is a visible change |
| a renderer of our own on wgpu | cosmic-text and swash | text, as measured above |
| a renderer of our own on Skia (`skia-safe` 0.159.0, Skia m159) | Skia through DirectWrite, HarfBuzz | nothing found. Everything above the drawing is ours to write |

Sources: github.com/emilk/egui (releases, issues 2354, 3050; PRs 8707, 8843),
github.com/iced-rs/iced (releases, CHANGELOG.md, issues 552, 3189, 3409; docs.rs/iced
`gradient::Gradient`), github.com/linebender/xilem (README, releases, issues 918, 1767),
github.com/linebender/vello (releases, issues 204, 1694), github.com/zed-industries/gpui
(crates `gpui_platform_windows` and `gpui_renderer_d3d11`, issues 420, 221),
github.com/slint-ui/slint (CHANGELOG.md, `internal/renderers/skia`, slint.dev/legal),
github.com/rust-skia/rust-skia (README, release 0.159.0), github.com/chromium/chromium (the
files named above).

Published numbers for start and memory are thin and not from one machine: an egui music
player at 72 MB and its iced port at 143 MB idle on Windows 11
(michaelblaess.de/en/blog/egui-vs-iced), nothing for Slint or GPUI against WebView2. They
decide nothing here.

## Decision

**The interface is written in Rust and drawn with Skia through DirectWrite**, with the text
settings the browser uses: ClearType asked for when Windows has it on, a surface without a
pixel layout wherever the browser's layer could not take color fringes, contrast 1.0 and the
sRGB curve unless the registry says otherwise, HarfBuzz for shaping. It is the only option
that can draw Orca's text as it is drawn now, and Skia is also what the browser draws the
rest with: the blur behind a panel, the blur and darkening of the cover, shadows, gradients
and clips are the same library's own functions (`SaveLayerRec` with a backdrop filter,
`image_filters`, `RuntimeEffect` for the sky's shader).

Said plainly, because the request says "full Rust": the interface code is Rust. Skia is C++,
linked into the program from the binaries the `skia-safe` project builds. A rasterizer
written in Rust would change how every letter looks, and "without making visual changes" is
the stronger word.

Everything above the drawing is ours to write, since no toolkit comes with it: layout, the
widgets, text fields with selection and the input method, transitions with the motion
tokens, scrolling, focus, menus and tooltips, the tree a screen reader reads (the
`accesskit` crate), the window frame and the tray.

## Measured: what the stack costs at least

`scripts/probes/native-window` is one window drawn by Skia on Direct3D 12 with the home
screen's ground, buttons and words and nothing else of the program: no engine, no tray, no
player. Its numbers are the floor of the stack, not the cost of the new interface. Next to it
stands 2.5.6 as an optimized build that still reads the development switches
(`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`, `tauri build --no-bundle` with the laboratory
configuration), with the simulated player and its own data folder, on its home screen. Both
were watched by `scripts/probes/window-capture.ps1` on the same computer on 2026-12-16:
Windows 11 build 26200, an NVIDIA GeForce RTX 5070 Laptop GPU, the window on a display the
compositor ran at 144 Hz and 100 percent.

| | 2.5.6 (WebView2) | the probe window |
| --- | --- | --- |
| Main window there, five starts, no pictures | 917 to 940 ms, the first start 1209 | 18 to 30 ms |
| Content in the main window, one start with pictures | 1156 ms | 284 ms |
| Processes, idle | 7 | 1 |
| Private memory, idle over 10 s | 429.3 MB | 179.4 MB |
| Working sets, idle over 10 s | 531.2 MB | 131.3 MB |
| Processor, idle over 10 s | 1.09 percent of one core | 0.15 percent |

The same two programs read by System Informer 4.0.26345.1956 through
`scripts/probes/si-profile.mjs` (the owner asked for its numbers), each left alone for 12
seconds and then watched for 10:

| | 2.5.6 (WebView2) | the probe window |
| --- | --- | --- |
| Processes | 7 | 1 |
| Private bytes | 431.3 MB | 180.3 MB |
| Working sets | 546.8 MB | 132.6 MB |
| of them private | 244.5 MB | 92.7 MB |
| Threads | 272 | 19 |
| Handles | 3448 | 412 |
| Processor time since the start | 3.86 s | 0.28 s |
| Processor over the 10 seconds | 0.147 percent of one | 0.131 percent of one |

Once both have settled they idle alike: the 1.09 percent in the first table has the seconds
right after the start in it. Of 2.5.6's private bytes 258.3 MB are the browser's graphics
process and 110.6 MB its renderer; the program itself holds 7.4 MB.

2.5.6 shows its loading window first, at 234 to 249 ms (511 on the first start); the probe
has none. The probe's own count while a dot crossed the window for five seconds, each time
taken when `Present` returned: 713 frames, the middle one 6.94 ms after the one before, 99 of
100 within 7.40 ms, the longest 31.31 ms, and one frame later than one and a half periods of
the 144 Hz display. The same for 2.5.6 is not measured yet. The probe took the NVIDIA card;
its 180 MB of private memory is mostly what Direct3D 12 and the driver hold for one window,
which is a guess from the size of the program (12 MB) and from the browser's graphics
process holding as much, and not a measurement.

## What can come out different, and why

- Text at 150 percent in rare places, until letters are placed with the browser's own
  arithmetic: 146 of 32361 pixels in the probe.
- Of what is not text, one thing is measured: the window's ground, the style sheet's
  `linear-gradient(in oklab 128deg, ...)` of the sky's six colours, drawn by Skia with the
  same interpolation (`native-window ground`) and laid over the home screen of 2.5.6 with
  the sun at 30 degrees. Of the 631400 pixels that are bare ground there, 290952 are equal
  and 340448 are one level apart; none is further. Whether the browser dithers or rounds
  another way was not found out; a level cannot be seen. Everything else (the blur behind a
  panel, shadows, the cover's blur, the stars) is expected to match because it is the same
  library, and expected is not measured: each screen is laid over 2.5.6 before it counts as
  done.
- Scrolling. The browser's scroll animation and its scroll bars are the browser's own. They
  are written again from captures and can differ in feel.
- Text fields: the caret, the selection color and where the input method puts its window.
- What a screen reader says. The browser builds its tree from the page; the new tree is
  built by hand with the same names and roles, and its order and grouping can differ.

## Measured: the first screen

The home screen of the Rust interface (`crates/interface`, drawn off screen by
`cargo run -p orca-interface --example still -- home <out.png>`) was laid over the picture
2.5.6 draws of the laboratory's `home` state with the sun at 30 degrees, 1100 by 740 at 100
percent (`scripts/ab/reference.mjs`, `scripts/ab/compare.py`), on 2026-12-16:

| | pixels more than 3 levels apart | more than 16 | worst |
| --- | --- | --- | --- |
| whole window | 129 of 814000 | 54 | 104 |
| player row, both buttons, footer, ground | 0 | 0 | 2 |
| title bar: the mark | 31 | 31 | 104 |
| title bar: the sun at rest | 74 | 16 | 35 |
| title bar: the window's controls | 24 | 7 | 32 |

Getting there showed five things the browser does that the new interface now does too:

- WebView2 draws this page's shapes with four samples a pixel: every smoothed edge of an icon,
  a corner or the mark has a coverage of a quarter, a half or three quarters. Drawn on the
  graphics card with four samples, the edges came out the same; drawn with smoothing by
  coverage, on the card or off it, 984 pixels were more than 3 levels apart.
- The sun in the title bar is drawn without samples, by coverage, as in a layer of its own.
- A corner is Chromium's own curve for `corner-shape: superellipse(1.7)`, two cubic curves
  per corner from a fitted formula (crates/ui/src/shape.rs follows it step by step).
- A line of text takes a box as wide as its advance rounded up to a 64th of a pixel, and a
  place in its parent kept in 64ths: a centered child at half the room less half the child,
  each half rounded up; the gaps of `space-between` rounded half up.
- An inline icon is painted from a whole pixel; the mark is fitted to its box put on whole
  pixels. And a test copy's picture shows a control under the pointer of whoever sits at the
  computer as pointed at: the reference script now moves the page's pointer to an empty
  corner first.

What is left in the title bar are single samples at the mark's edge and the sun's rays, which
come out a quarter of a pixel lighter. 150 percent is not compared yet.

## Not measured yet

- Start time, memory and frame times of the new interface itself against 2.5.6. The numbers
  above are an empty window's. If the interface does not beat 2.5.6 on this computer, this
  record is opened again.
- Frame times of 2.5.6 with the same count as the probe's, and whether another graphics
  interface or the built-in adapter holds less memory.
- Whether the sky's shader, moved from WebGL to Skia's shader language, gives the same pixels.
- Whether the text matches on a display that really runs at 150 percent, and on Windows 10.
- Whether Skia's Direct3D surface presents every frame of a 165 Hz display.

## Cost

This is a new interface for the whole program and a small toolkit under it, not a port that
a tool can do. It is built screen by screen next to the WebView interface, which keeps
shipping until every screen has been laid over 2.5.6 and the two reports the owner asked for
exist. 2.6.0 is not published without his word.
