<!-- <wtl> project: orca | file: docs/research/notchpixel.md | author: watchthelight </wtl> -->
# NotchPixel: the craftsmanship reference, by observation only

The directive names an app called PixelDock as the bar for interface craftsmanship and asks for its
source, tokens, typography, components, window chrome, motion and geometry to be inspected. On
2026-12-11 the owner corrected the name: the app is NotchPixel. Its source could not be located, so
this note records what was found, what was observed from the running app, and what is missing.

## What was found

| Item | Value |
| --- | --- |
| Installed package | `KOREINDUSTRIES.NotchPixel`, version 0.5.140.0, from the Microsoft Store |
| Source code | not found in the local workspace, in the owner's GitHub repositories or anywhere else reachable |
| License | proprietary; the package's NOTICE.txt forbids decompiling and reverse engineering |
| Searches for "PixelDock" | no folder, repository or package of that name exists on the machine |

## Limitation

The directive's list (source code, design tokens, components, motion design) cannot be met. There is
no source to read, and the package's own notice rules out taking it apart. Nothing below comes from
inside the package apart from the names and licenses of the fonts it ships, which are ordinary font
files with their own open licenses. Everything else was read off screenshots of the app's windows as
any user sees them. Those screenshots stay on the development machine and are not in this repository,
because they show someone else's product.

Measurements of motion (durations, easing) were not possible from still captures and are missing.

## What the interface looks like

- Background: true OLED black, with no gradient and no tint.
- Color: monochrome. One small green status pixel is the only saturated color on screen.
- Type: Geist for interface text. Geist Mono in uppercase with wide letter spacing for section
  labels and small captions.
- Controls: pill-shaped toggles, buttons and one segmented control, each drawn with a 1 px border
  instead of a filled surface.
- Structure: hairline dividers between groups, generous spacing, no cards with shadows.
- Icons: thin line icons, one weight throughout.
- Window: a minimal custom title bar that belongs to the content area visually.

## Fonts the package ships

Geist, Geist Mono, Geist Pixel (Square), Inter, Manrope and several others, each with the SIL Open
Font License text beside it. The font names are the only thing taken from the package contents.

## What Orca takes from it

- The discipline: one accent, used once per view, against a near-black field.
- Monospace uppercase micro-labels for instrumentation (the telemetry strip, the sync inspector).
- 1 px borders and hairlines as the main structural device, with fills kept for state.
- Geist and Geist Mono join Inter and JetBrains Mono as candidates in the type evaluation of the
  design lab (G2). All four are under the SIL Open Font License.
- Concept B of the design lab is built from these observations. It is Orca's own reading of the
  style, not a copy of NotchPixel's layout or assets.

## What Orca does not do

- No decompiling, unpacking for study or reverse engineering of the package.
- No NotchPixel assets, icons or screenshots in the repository or the product.
- No claim that concept B reproduces NotchPixel's implementation.

## Open point for the owner

If the source of NotchPixel (or of a project called PixelDock) exists somewhere this machine cannot
see, pointing Orca at it would let the missing parts of the list be filled in: tokens, motion timing
and exact geometry.
