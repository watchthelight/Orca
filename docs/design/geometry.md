<!-- <wtl> project: orca | file: docs/design/geometry.md | author: watchthelight </wtl> -->

# Corners

Every rounded thing in the interface takes its corner from one class, `.corner` in
`apps/desktop/src/styles/ui.css`. The research behind the numbers is in
docs/research/continuous-corners.md.

## The primitive

An element sets `--r` to a design radius and takes the class. Where the runtime draws
superellipse corners, the class sets `border-radius` to 1.5 times the design radius and
`corner-shape: superellipse(1.7)`, so the curve eases into the straight edge and does not
begin at one point as a circle's does. Elsewhere it is a plain round corner of the design
radius. Because it is the element's own corner and not a mask, the border, the outline, the
shadow and the clipping follow it.

Read from a laboratory window on 2026-12-12, WebView2 159: `CSS.supports` says yes to
`corner-shape: superellipse(1.7)`, and a control with a design radius of 10 has a computed
radius of 15 pixels and the shape `superellipse(1.7)`.

## Design radii

| Token | Pixels | Used for |
| --- | --- | --- |
| `--r-thumb` | 5 | thumbnails in the queue |
| `--r-row` | 8 | rows and menu entries |
| `--r-control` | 10 | buttons and fields |
| `--r-panel` | 12 | menus and the question before quitting |
| `--r-art` | 18 | the cover |

A shape inside another takes a smaller token. Discs for people and the play button are
circles and do not use the class.

## Not verified

Issue #18 asks for more than was done: a comparison of these values against a reference
drawing of the shapes they were fitted to, a picture of circular beside continuous corners,
and a test that a click in the cut-off part of a corner misses the element. The fitted values
1.5 and 1.7 are still marked as derived in the research.
