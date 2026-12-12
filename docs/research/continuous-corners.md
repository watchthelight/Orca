<!-- <wtl> project: orca | file: docs/research/continuous-corners.md | author: watchthelight </wtl> -->

# Continuous corners: definitions and how to build them in WebView2

Research gate G0, 2026-12-11. Orca uses continuous-curvature ("squircle") corners, built as one central primitive. The development machine runs WebView2 runtime version 159 (Chromium). CSS `corner-shape` shipped in Chrome 139, so it is expected in that runtime, but this is not confirmed from WebView2 documentation. The native route, `border-radius` plus `corner-shape: superellipse(K)`, is the only option where border, shadow, outline, overflow clip, backdrop-filter and hit testing all follow the shape. Fitted values for K and the radius multiplier are DERIVED and must be checked in the real runtime. Anything marked UNVERIFIED was not confirmed at the time of writing.

## What "continuous" means

A plain `border-radius` corner is a circular arc joined to a straight edge. Curvature is 0 on the edge and jumps to 1/R at the start of the arc. That is G1 continuity (tangent continuous, curvature not).

A continuous corner ramps curvature up gradually. Curvature is 0 where the corner meets the edge and rises smoothly toward the corner. The eye reads the sudden curvature jump of a circular arc as a visible seam where the straight edge ends. The ramped version has no seam, and the corner looks softer and larger at the same nominal radius.

Superellipse background (Lame curve): `|x/a|^n + |y/b|^n = 1`.

- n=2 is an ellipse, n=4 is the "squircle", and n -> infinity is a rectangle.
- A whole-rectangle superellipse has no straight edges, and its corner size scales with the box aspect ratio.
- A rounded rectangle with superelliptic corners (what CSS does) has straight edges, and the corner size is set independently by the radius.
- For n>2, the curvature of a superellipse quadrant is 0 at the endpoint. Linebender (https://linebender.org/wiki/curves/squircle/) states continuity is G(ceil(n)-1), so n=3 is G2. Figma's Bezier version is G1 at the arc joins.
- Linebender recommends an n=3 superellipse with a flat side as the closest Apple match, in CSS `superellipse(1.585)` with `border-radius: 46.2%`. That applies to the full icon shape, not to every radius.

## Figma corner smoothing

Source: the Figma blog article (https://www.figma.com/blog/desperately-seeking-squircles/). The article's equations are images, so the exact formulas below come from code, not from the article text.

Model from the article:

- It uses R (radius), xi in [0,1] (smoothing), and theta (corner turning angle, pi/2 for a square).
- xi=0 is a plain rounded rectangle.
- Each corner is a flat edge, then one cubic Bezier, then a circular arc, then one cubic Bezier, then the next flat edge.
- Each Bezier has collinear control points 1 to 3, so curvature is 0 where it meets the edge. It is tangent to the arc and reaches curvature 1/R at the arc.
- The circle's center stays fixed as xi changes, so the radius handle does not move.
- The a:b split is 2/3 to 1/3.
- The article calls the resulting curvature profile "pretty rough".

Formulas, from the figma-squircle source (src/draw.ts, https://raw.githubusercontent.com/phamfoo/figma-squircle/main/src/draw.ts), for a 90 degree corner. The library credits MartinRGB's original (https://github.com/MartinRGB/Figma_Squircles_Approximation).

```
p          = (1 + xi) * R
arcMeasure = 90 * (1 - xi)                       (degrees; remaining circular arc angle)
arcSection = sin(arcMeasure/2) * R * sqrt(2)     (per-axis extent of the arc chord)
alpha      = (90 - arcMeasure)/2  (= 45*xi);  beta = 45*xi
p3p4       = R * tan(alpha/2)
c = p3p4 * cos(beta);   d = c * tan(beta)
b = (p - arcSection - c - d) / 3;   a = 2*b
```

- This gives `a + b + c + d + arcSection = p`. The sum was checked numerically.
- The code comments cite the article's figs 11.1 and 12.2.

Top-right corner path (the other three corners are rotations of it):

```
M (w-p) 0
c a 0,  a+b 0,  a+b+c d                  (cubic 1)
a R R 0 0 1  arcSection arcSection       (circular arc)
c d c,  d b+c,  d a+b+c                  (cubic 2)
L w (h - p_nextCorner)
```

- If R=0 the code emits a plain `l p 0`.
- Numbers are written to 4 decimals.

Clamping (src/index.ts, https://raw.githubusercontent.com/phamfoo/figma-squircle/main/src/index.ts):

- Budget = min(w,h)/2, and R = min(R, budget). So 2p never exceeds the side.
- With `preserveSmoothing=false` (the default, and what Figma does), `xi = min(xi, budget/R - 1)` and `p = min(p, budget)`. Past that radius, more smoothing has no effect.
- With `preserveSmoothing=true`, xi is kept. When p exceeds the budget, a and b are shrunk so that:
  - `a + b = budget - d - arcSection - c`
  - `minA = (a + b) / 6`
  - `b = min(b, (a + b) - minA)`
  - `a = (a + b) - b`
  - `p = budget`
- Source: the library README (https://raw.githubusercontent.com/phamfoo/figma-squircle/main/README.md).
- The article says Figma "figure[s] out the largest value of corner rounding we have room to apply" and backs off smoothing when space runs out.
- Non-uniform radii go through `distribute.ts`, which was not read (UNVERIFIED).

License: figma-squircle (https://github.com/phamfoo/figma-squircle) is MIT, read from the repository's license field on 2026-12-11. No license was found for MartinRGB's original write-up (UNVERIFIED), so only the published formulas are used from it, not code.

Relation to iOS:

- The article says "xi = 0.6 just about nails the iOS shape". That is a visual match, not an exact fit.
- It calls the n of about 5 superellipse "fundamentally incorrect".
- It says the real iOS shape is Beziers found by Mike Swanson (genetic-algorithm fit) and Manfred Schwind (reading iOS code).
- It says the iOS corners are not exactly symmetric and have one tiny extraneous straight segment, "at least at the time of investigation". Figma mirrors the clean half.

Note: 60% Figma smoothing is a design reference. It is not Apple's exact formula, and Apple publishes no universal formula.

## Apple's rounded rectangle

Documented by Apple: almost nothing about geometry.

- SwiftUI `RoundedCornerStyle.continuous` (https://developer.apple.com/documentation/swiftui/roundedcornerstyle/continuous.md) says only "Continuous curvature rounded rect corners."
- `CALayer.cornerCurve` (https://developer.apple.com/documentation/quartzcore/calayer/cornercurve.md) is a bare declaration (iOS 13+).
- Everything below is reverse-engineered.

UIBezierPath structure, from PaintCode, "Drawing Code for iOS 7 Rounded Rectangles" (https://www.paintcodeapp.com/news/code-for-ios-7-rounded-rectangles):

- The page says all UIKit rounded rects use the new shape since iOS 7.
- For shape_1, each corner is 5 segments: lineTo, curveTo, lineTo, curveTo, curveTo. That is 21 segments plus close.
- The extent along each edge is `1.52866483 * limitedRadius`, with `limit = min(w,h)/2/1.52866483`.
- Per-corner coordinates in units of r, measured from the vertex (X along the edge):
  - Curve 1 goes from (1.52866471, 0) to (0.66993427, 0.065496). Its control points are (1.08849323, 0) and (0.86840689, 0).
  - A short line goes to (0.63149399, 0.07491100).
  - Curve 2 goes to (0.07491176, 0.63149399). Its control points are (0.37282392, 0.16905899) and (0.16906013, 0.37282401).
  - Curve 3 goes to (0, 1.52866483). Its control points are (0, 0.86840701) and (0, 1.08849299).
- The page does not call any part a circular arc. The small "arc" is the middle curve plus the short line.
- Liam Rosenfeld (https://liamrosenfeld.com/posts/apple_icon_quest/) independently reports the same constants: 1.528665, 0.63149379, 0.07491139, 0.86840694, 1.08849296, 0.37282383, 0.16905956.

Three regimes, from the same PaintCode page:

- shape_1 when w>3r and h>3r.
- shape_2 when exactly one side exceeds 3r.
- shape_3 when both are below 3r. The threshold is about 3.0573299, roughly 2 * 1.52866.
- The shape_2 and shape_3 coefficients are only in PaintCode's "complete" downloads and were not read.
- PaintCode also reports a UIKit malformation (radius 50, 150x153), rdar://15491334. An Apple forum thread (https://developer.apple.com/forums/thread/789134) describes related size-to-radius artifacts.

App icon versus generic shape:

- Rosenfeld matched the icon to `UIBezierPath(roundedRect:)` at his radius parameter "45%", which is r = 0.225 * side, with 0 px error. He found a squircle with n=4 was far off (best n=5.2).
- Linebender (https://linebender.org/wiki/curves/squircle/) says the icon is a "flat-sided squircle" with no free parameter, a lack of symmetry and one extraneous straight segment. It rejects n=5.
- Conflict between sources: the Linebender analysis and Rosenfeld's match are not reconciled by either source. Whether the icon template and the UIKit curve differ is UNVERIFIED.

## CSS corner-shape in Chromium

Spec status: the CSS Borders 4 editor's draft (https://drafts.csswg.org/css-borders-4/) is the live spec. The fetched page text says it is a W3C Working Draft dated 16 Nov 2026, with a First Public Working Draft of 22 July 2025.

Syntax (MDN, https://developer.mozilla.org/en-US/docs/Web/CSS/corner-shape):

- One to four values, in the order TL, TR, BR, BL. With two values the pairs are TL/BR then TR/BL. With three, the order is TL, TR/BL, BR.
- The initial value is `round`.
- Longhands are `corner-top-left-shape` and so on, plus logical forms.

Keywords:

| Keyword | Equivalent |
|---|---|
| square | superellipse(infinity) |
| squircle | superellipse(2) |
| round | superellipse(1) |
| bevel | superellipse(0) |
| scoop | superellipse(-1) |
| notch | superellipse(-infinity) |

Parameter and exponent:

- The spec (https://drafts.csswg.org/css-borders-4/#corner-shape-values, section 3.7) says K gives "an exponent of 2^K", so `x^(2^K) + y^(2^K) = 1`. The keyword table is consistent with this: squircle is K=2 (n=4), round is K=1 (n=2).
- The interpolation section uses `n = 2^|K|` and a half-corner point at `0.5^(1/n)`. Negative K is mirrored.

Radius interaction:

- `border-radius` defines the corner box. With a radius of 0, `corner-shape` has no effect.
- The curve is a quarter superellipse inside that box.
- Midpoint of the curve, measured as a fraction of the corner box rho (DERIVED):

| Corner | Offset per axis | Diagonal distance |
|---|---|---|
| round (n=2) | 0.2929 rho | 0.4142 rho |
| squircle (n=4) | 0.1591 rho | 0.2250 rho |

- At the same radius, a squircle sits 0.54x as far into the corner, so it looks tighter.
- To match the round-at-r midpoint, use `rho = 1.84r` (DERIVED).
- To match removed corner area (round 21.5% of rho^2, n=4 7.3%), use `rho = 1.72r` (DERIVED).
- No source gives a standard multiplier. The Smashing article (https://www.smashingmagazine.com/2026/03/beyond-border-radius-css-corner-shape-property-ui/) gives none. Its demos use larger radii in the enhanced layer, for example 12px to 40px.

What follows the shape (MDN lists these as following the shape):

- backgrounds
- border
- outline
- box-shadow
- overflow clipping
- backdrop-filter

The spec says box-shadow and the overflow clip edge use an axis-aligned scaled version of the corner path, not the exact path. The inner border edge is "not necessarily expressible as a superellipse".

Hit testing:

- MDN says "hover or click areas still use the original box".
- A test in Chrome 159 (not WebView2), using a 200px box with `border-radius:100px; corner-shape:squircle`, found otherwise. `elementFromPoint(8,8)` returned BODY and `(20,20)` returned the div, so hit testing followed the squircle edge.
- The same test with a plain round-radius box also followed its curve.
- The spec says pointer events clip to the curved border edge (https://drafts.csswg.org/css-borders-4/, section 3.1). The MDN line is treated as outdated. Verify in the WebView2 build.

Shipping:

- Chrome 139 stable on desktop and Android. The Intent to Ship (https://groups.google.com/a/chromium.org/g/blink-dev/c/OoX4xjqSPt4) also lists WebView in 139. The Chrome 139 release notes (https://developer.chrome.com/release-notes/139) list it. ChromeStatus: https://chromestatus.com/feature/5357329815699456.
- web.dev, August 2025 (https://web.dev/blog/web-platform-08-2025) lists Edge 139.
- The WebView2 release notes page could not be read. The Intent to Ship does list WebView in 139, so a 155+ runtime should have it. This is not confirmed from WebView2 docs (UNVERIFIED).
- `CSS.supports('corner-shape','squircle')` returned true in Chrome 159.

Known gaps and limitations (Chrome blog, Feb 2026, https://developer.chrome.com/blog/implementing-corner-shape):

- Borders and shadows are not strokes. The offset method is exact enough for round and squircle. Values between -1 and 1 (bevel to round) look uneven and use a normal-based approximation.
- Mixed border colors at concave corners can overlap or bleed.
- Superellipses are two-Bezier approximations (a fit by symbolic regression). The shape is exact only at the half-corner point.
- The article says nothing on hit testing or performance.
- No Chromium bug was found on backdrop-filter, inset shadow or non-uniform borders. The WebKit and Mozilla mirror (https://bugzilla.mozilla.org/show_bug.cgi?id=2067879) shows WebKit-side failures there. For Chromium, each case needs a test.
- Animation: it is animatable via the superellipse parameter (MDN). Interpolation is non-linear, using the half-corner mapping, so keyword jumps (bevel to round to square) stay even.
- `border-shape` disables `corner-shape`.
- Opposite concave corners get shrunk to avoid overlap.

Other browsers:

- Firefox: not shipped. Bugs 1726232 (https://bugzilla.mozilla.org/show_bug.cgi?id=1726232) and 2005007 (https://bugzilla.mozilla.org/show_bug.cgi?id=2005007) are open.
- Safari: not supported through 26.5 per caniuse (https://caniuse.com/wf-corner-shape). The Intent to Ship thread lists WebKit as "Support".

## Fallbacks

All fallbacks cut or paint inside the element box, so each loses part of what native `corner-shape` keeps.

- `clip-path: path()`: fixed pixel coordinates, so it is not responsive. The path must be regenerated on resize (figma-squircle's `getSvgPath` does this).
  - It clips the border, box-shadow and outline at the element, and the clip cuts them off. Smashing states "borders don't follow the clip, and shadows get cut off".
  - Hit testing follows the clip-path per the masking spec (general knowledge, UNVERIFIED).
- `clip-path: shape()`: `CSS.supports` returned true in Chrome 159. MDN (https://developer.mozilla.org/en-US/docs/Web/CSS/basic-shape/shape) lists Chrome and Edge as supported and the page shows "Baseline 2026". It is responsive. The clipping side effects are the same as `path()`.
- CSS mask with SVG: the same limits as clip-path, plus it affects shadow and focus ring clipping.
- squircle.js (https://squircle.js.org/blog/squircles-in-css): it generates an SVG clip-path and sets it as CSS `clip-path`. It is not a Houdini worklet. Its parameters are `cornerRadius` and `cornerSmoothing`, and it needs React 18+ (https://squircle.js.org/).
- Houdini Paint Worklet: MDN (https://developer.mozilla.org/en-US/docs/Web/API/CSS_Painting_API) marks it limited availability and experimental. A worklet paints only inside the element's box (background, border-image or mask-image), so shadows, outlines and focus rings do not follow. WebView2 availability is UNVERIFIED. `CSS.paintWorklet` was undefined in a data: URL test, which may only reflect an insecure context.

## Fitted starting values (DERIVED)

No source gives a K or radius scale for Figma 60% or iOS. The values below are DERIVED: the actual Figma path (from the formulas above) and the PaintCode iOS Beziers were sampled, and a corner superellipse (radius rho and exponent 2^K) was fitted to each by least squares, minimizing bidirectional RMS distance. They are starting points to verify in the real WebView2 runtime, not specification values.

| Target | Free fit (rho, K) | RMS / max error | rho locked to the path extent |
|---|---|---|---|
| Figma xi=0.6 | rho=1.53R, K=1.73 (n=3.31) | 0.015R / 0.10R | rho=1.6R: K=1.80 (n=3.48), max error 0.12R |
| iOS continuous corner | rho=1.47r, K=1.66 (n=3.16) | 0.013r / 0.087r | rho=1.529r: K=1.72 (n=3.30), max error 0.10r |

Exact diagonal match (DERIVED): both Figma and the iOS curve pass through the circle's midpoint, at 0.414R from the vertex (iOS 0.412r). So the diagonal-exact K for `rho = (1 + xi) * R` is:

```
n = ln(0.5) / ln(1 - 0.29289 / rho)
```

- For Figma 0.6 (rho=1.6R) this gives n=3.43, K=1.78.
- For iOS (rho=1.5287r) this gives K=1.71.

Practical values (DERIVED):

- (a) Figma 60% at R: `border-radius: 1.55R` to `1.6R; corner-shape: superellipse(1.75)`.
- (b) iOS at r: `border-radius: 1.5r; corner-shape: superellipse(1.7)`.
- The two are within about 0.1R of each other, so one token pair covers both.
- `squircle` (K=2) must not be used as a stand-in without raising the radius. Its diagonal is too tight, so K=2 at the same radius looks like a different corner.

Limits of the fit: the error is largest near the straight-edge tangent, where a superellipse's curvature ramps differently from Figma's. Cubic fits are G1 at the arc joins, while the superellipse is smoother (G2 for n>=3). Only Chrome 159 was available for testing; the fit was not checked visually in WebView2.

## Nested radii

- Circles: an inner radius of `R - gap` is exactly concentric, since the offset of a circle is a circle.
- Superellipses: the offset curve of a superellipse is not a superellipse. The spec (section 3.7) says the inner border edge follows the outer one "in a way that's not necessarily expressible as a superellipse curve". The padding edge is therefore not a true concentric curve.
- What stays aligned: the straight edges, the corner box edges, and the 45 degree diagonal approximately. What does not: exact curve offset, and the center of curvature.
- The mismatch was not measured (UNVERIFIED).
- Token rule (DERIVED): define `radius-inner = max(0, radius-outer - gap)`, with the same K on both. Define the base radius on the outer element and derive nested ones. Keep the gap small relative to radius, and review any nested pair at large gaps by eye.

## What Orca does

Primitive: native `border-radius` plus `corner-shape: superellipse(K)`, defined once centrally. For Chromium 155+ this is the recommended route because border, shadow, outline, overflow clip, backdrop-filter and hit testing all follow the shape. A `@supports not (corner-shape: squircle)` fallback with a plain radius stays in place for safety (WebView2 is evergreen).

Token scheme:

- One token pair covers both Figma 60% and iOS: a radius multiplier of 1.5 to 1.6 on the design radius, and K of 1.7 to 1.75 (the DERIVED practical values above).
- The base radius is defined on the outer element. Nested radii derive from it with `radius-inner = max(0, radius-outer - gap)` and the same K.
- `squircle` (K=2) is not used as a shortcut.

Still to verify in the actual WebView2 159 runtime during the design lab (G2):

- That `corner-shape` is supported (`CSS.supports('corner-shape','squircle')`), since WebView2 support is inferred from the Intent to Ship and not confirmed from WebView2 docs.
- Visual match of the DERIVED values (multiplier and K) against the Figma 60% and iOS shapes.
- Hit testing following the curved edge (the spec says yes, MDN says no, Chrome 159 testing says yes).
- Behavior of backdrop-filter, inset shadow and non-uniform borders with `corner-shape` (no Chromium bug found, WebKit shows failures).
- Visual mismatch of nested pairs, especially at large gaps (not measured).
- Mixed border colors at concave corners, and values of K between -1 and 1 if ever used.
- If a fallback is needed: hit testing of `clip-path`, and WebView2 availability of the Paint Worklet.
