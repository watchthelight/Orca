<!-- <wtl> project: orca | file: docs/research/visual-references.md | author: watchthelight </wtl> -->

# Visual references: Luminous and Liquify

Date: 2026-12-11. Research gate G0.

This note analyses two Spicetify themes, Luminous and Liquify, as visual references for Orca's artwork-driven interface: blurred artwork backgrounds, an adaptive palette and glass surfaces. Luminous is the restrained, more carefully engineered theme. Liquify is the expressive "liquid glass" theme with a WebGL background pipeline. Both were read from local clones, and key screenshots from both were reviewed. The note records how each builds its background, crossfades between tracks, extracts a palette, builds glass surfaces and moves. It lists the pitfalls both show, the techniques and starting values Orca's design lab should try, and the limits that follow from the licenses.

## Sources and licenses

Both repositories were examined on 2026-12-11 from local clones under `.research/` (gitignored, study only).

| Repo | Commit | Tag | License | What Orca may do |
|---|---|---|---|---|
| Luminous, https://github.com/streetraceing/luminous (clone `luminous/`, copyright 2026 streetraceing, `luminous/LICENSE:1`) | `8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e` | 2.4.8 | MIT | Reuse ideas. Reuse code with attribution, though Orca writes its own. |
| Liquify, https://github.com/NMWplays/Liquify (clone `liquify/`, `liquify/LICENSE.txt:1-2`) | `c103c1473ad14b0b5646663d0d1f6a850584667b` | none recorded | AGPL-3.0 (GNU Affero General Public License, Version 3, 19 November 2007) | Techniques only. No code. |

Path prefixes used in this note:

- L: `luminous/src/` (the CSS and TypeScript are mirrored in `release/`).
- Q: the `liquify/` root.
- Q/js: `liquify/theme.js`, an unminified esbuild bundle that contains Liquify's own TypeScript sources and the `@kawarp/core` library.

Liquify is strong copyleft, not permissive. Its numbers are used as ideas only. Its glass surface is itself a port of reactbits.dev/components/glass-surface (`user.css:8`).

## Luminous

### Artwork source

- The artwork URL comes from `Spicetify.Player.data.item` via `getTrackImage` (`L/api/song.ts:308-320`).
- Candidates are tried in order: `track.images`, then `album.images`, then `metadata.image_xlarge_url`, `image_large_url`, `image_url`, `image_small_url`.
- `spotify:image:ID` is rewritten to `https://i.scdn.co/image/ID` (`song.ts:296-305`).
- No resolution upgrade is applied.
- Settings offer the source `auto` or `artwork` (video Canvas is supported), plus toggles for the dynamic background and the dynamic palette.

### Background structure

- All layers sit inside `#luminous-dynamic-background`: fixed, inset 0, z-index 0, `isolation: isolate`, `contain: layout paint style` (`render/background.ts:207-226`).
- Child order: a base div (`var(--spice-sidebar)`, shown only when no art is set), a media stage, then two effect buffers.
- The media stage holds two `<img>` buffers (A/B) and two `<video>` buffers for Canvas loops. All use `decoding=async`.
- The background is a CSS `<img>` with a filter. It is not canvas or WebGL.
- Each buffer is 120% width and height with `object-fit: cover` (`background.ts:132-145`).
- Filter and transform:

```css
filter: blur(var(--luminous-background-blur)) brightness(var(--luminous-background-brightness));
transform: scale(1.2) translateZ(0);
```

- Defaults are blur 24px and brightness 0.75 (`luminous.css:3-4`, `config/settings.ts:90-103`). The user range is blur 0-48px and brightness 30-120%.
- Net oversize is 1.2 x 1.2 = 1.44x the viewport, about +/-12% bleed per side (derived arithmetic).
- The scale is applied after the filter, so the on-screen blur is about 29px (inference).
- Saturation and contrast are not applied to the artwork itself.
- There is no darkening overlay. Darkening is only the brightness filter.
- Vignette and grain are not present. They were removed controls (`docs/technical/settings.md`, "Removed experimental controls").

### Adaptive light layer

A palette-driven effects layer sits above the art (`luminous.css:86-259`).

- Each buffer holds one mesh, one halo, 2 ribbons and 4 blobs.
- Blend is `mix-blend-mode: screen`. Light-toned covers switch the buffer to `soft-light` (`luminous.css:445`).
- Effect-layer opacity defaults to 38% (`:14`). The slider maps to `min(78, round(v*1.6))`, so the default v=24 gives 38%.
- Blurs: mesh 34px, halo 24px, ribbons 30px with saturate(1.16), blobs 44px with saturate(1.16).
- Per-element opacity: mesh .56, halo .48, ribbons .44 and .32, blobs .62.
- Sizing is in vmax: blobs 56-76vmax, halo 84vmax, ribbons 128 x 24vmax.
- Layer filter: saturate of `0.92 + min(.68, chroma*.9)` (range 0.92-1.6), brightness 1.08 for dark covers, 0.9 for light covers and 1 for balanced covers, and contrast of `0.94 + c*0.16` (`api/palette.ts:419-425`).
- The adaptive palette feeds the background lighting only. It is not applied to Spotify's controls.

### Track-change crossfade

- Two layers. `renderImage` preloads and `decode()`s the next image in a hidden buffer first (`background.ts:306-434`). Only then does it swap, on a `requestAnimationFrame` (`:370`).
- The crossfade is `transition: opacity 250ms linear` (`:24`, `:142`, `:1236-1239`). The incoming buffer goes to opacity 1 and the outgoing buffer to 0 at the same time.
- Preloading uses an LRU of at most 4 images with a decoded-pixel budget of 8 x 1024 x 1024 (`:25-26`, `:436-505`). `DynamicBackgroundFeature` preloads on `songchange` (`:58`). It does not prefetch neighbour tracks.
- Rapid changes: a monotonic `imageRenderId` plus an AbortController cancels stale waits and listeners and releases the pending buffer's `src` (`:383-388`). The previous cover stays visible until the new one is decoded.
- Palette dissolve: a separate 700ms `ease` opacity fade between two complete effect scenes (`luminous.css:97`, `palette.ts:3`). Colours are not interpolated. The inactive scene is prepared with transitions off and shown after 2 animation frames. Rapid changes reuse the same 2 buffers.
- The code also handles video Canvas, protected NPV video, and background pause while hidden (`VisibilityHoldFeature`, `luminous-visibility-hold`). The freeze releases 2 frames after the window returns.

### Palette extraction (`L/api/palette.ts`)

- Sampling: the artwork is drawn once to a 48 x 48 canvas (`SAMPLE_SIZE`, `:32`) and read once. Pixels with alpha under 0.45 are skipped. Near-black and near-white pixels (L under 0.025 or over 0.975) are excluded from candidate buckets. Global metrics (saturation, lightness, contrast, hue diversity, warmth) are accumulated with weights.
- Quantization: colours are bucketed in RGB at `>>5` per channel, which gives 8^3 = 512 buckets (`:299`). Each bucket's weight is multiplied by a saturation term and a "near L about 0.52" term. Primary, secondary and accent are picked with minimum colour distances of 0.14 and 0.10. If a candidate is missing, a hue-offset harmony colour is synthesised.
- No library is used. HSL is used for clamps and relative luminance for the light/dark pick.
- Clamps (`createSceneColors`, `normalizeColor`), as minimum saturation and lightness range:

| Role | Min saturation | Lightness range |
|---|---|---|
| primary | .34 | .24-.74 |
| secondary | .38 | .20-.78 |
| accent | .46 | .34-.78 |
| halo scene primary | 0 | .22-.72 |

- Derived tones: `light` is the brightest colour mixed 34% to white. `dark` is the darkest colour mixed 62% to black.
- Scene picking: chroma under .18 gives `halo`. Diverse and chromatic gives `prism`. Hue 68-166 deg gives `bloom`. Warm gives `ember`. Otherwise `aurora`.
- Tone is `dark` if average L is under .31 and `light` if over .68. Energy is soft, flow or vivid, from score thresholds .34 and .57.
- Cache: 24 profiles by artwork URL, with abort and stale protection (`MAX_CACHED_PALETTES`).
- Text colours are not chosen from the cover. Text uses Spotify `--spice-*` variables, and `src/color.ini` has an empty `[Base]`.
- `--luminous-accent` defaults to `var(--spice-button-active)` (`luminous.css:23`). It is used only in Luminous's own settings dialog (`theme-menu.css:48,171,268,301,338,509,560`).

### Motion

Ambient motion:

- The default mode is "drift" (`luminous.css:599-660`). Drift moves the media stage by translate +/-1.6% and +/-1.1% and rotate +/-0.35 deg, over `--luminous-motion-duration` (default 20s, range 8-60s), `ease-in-out infinite alternate`.
- "Float" is a 3-keyframe closed loop of about +/-1.7% and 1.5% and +/-0.45 deg, also `ease-in-out`.
- Effect nodes orbit with `ease-in-out` over 24, 31, 38 and 46s. The energy classes change this: soft is 42, 51, 60 and 70s, and vivid is 14, 18, 23 and 29s (`palette.ts:~588`).
- Motion is applied to a wrapper (the media stage), not to the blurred element itself, so the filter is not re-rastered each frame (`docs/technical/background.md`, "Adaptive effect compositor").
- Modes are `still`, `drift` and `float`. A reduce-motion toggle exists. `prefers-reduced-motion` and the setting both disable all animations (`luminous.css:626-632`, `:925-931`).

UI motion is almost absent, and Spotify's native behaviour is left alone:

- Settings modal: backdrop 140ms `ease-out`. Panel 180ms `cubic-bezier(.2,.75,.25,1)`, rising 8px. Tab-in 180ms on the same curve with an 8px slide. Control hover 150ms `ease`. Toggle knob 150ms.
- There is no hover lift, press scale or spring.
- Background timings: 250ms linear for the cover, 700ms `ease` for the palette.

### Surfaces

Real backdrop blur is sparse.

- Panel fills: Spotify panels (`#main-view`, left sidebar, now-playing bar, right sidebar sections) get a flat tinted fill with no blur: `--luminous-ui-background = color-mix(in srgb, var(--spice-sidebar) <uiOpacity>%, transparent)` (`luminous.css:24-28`). `uiOpacity` defaults to 50% (alpha 0.5, range 0-100). `uiBlur` defaults to 16px (range 0-32).
- Backdrop-filter is used only as `blur(var(--luminous-ui-blur))`, with no saturate or brightness, on: the Marketplace top bar (`overrides/main-view.css:61`), the search header (`:72`), the NPV open-panel wrapper (`:208`) and the global-nav buttons (`top-bar.css:32`). The splash uses `blur(calc(blur+10px))` (`splash.css:76`).
- There are no borders, inner highlights or noise. No inset shadows or noise appear anywhere in the theme CSS. Only the settings modal has a border.
- Settings modal (`theme-menu.css:1-40`): scrim `rgba(0,0,0,.68)` with no backdrop-filter, deliberately (documented). The panel is 98% opaque with `1px solid rgba(255,255,255,.16)`, radius 16px and shadow `0 24px 72px rgba(0,0,0,.5)`. Controls have `rgba(255,255,255,.12 / .14 / .1)` borders and radii 6-10px, with 999px toggles.
- Playlist header: an overlay gradient from `rgba(0,0,0,.25)` to `rgba(0,0,0,.75)` over the playlist art (`main-view.css:120-130`).
- Radii: now-playing bar 8px (`bottom-bar.css:6`). Nav buttons are 36px circles (`top-bar.css:~40`).

### Typography

- No font stack or sizes are set for the app. Spotify's own type is used.
- Own UI (settings dialog only): 16px/700 title, 15px/700 section heading, 14px/650 tabs, 13px/600 buttons, 12px/600-650 labels, 11px/700 small caps-like labels.
- No letter-spacing is set anywhere.

### Performance engineering

- `translateZ(0)` on the media layers.
- `contain: layout paint style` on the root and the effect buffers.
- `will-change: transform` only while motion is actually running, never in Still mode (`luminous.css:450-457`).
- Blur stays on the static inner surface while the outer node animates, so Chromium can cache the filtered paint.
- The palette scene swap is an opacity-only dissolve, with no per-frame colour or filter interpolation.
- A single document-wide MutationObserver (`DomPulse`) disconnects while the window is hidden.
- The preload cache is bounded at 4 images and 8 MP.
- The settings modal avoids fullscreen backdrop-filter.
- Animations pause when the window is hidden or Settings is open.
- `docs/troubleshooting.md:20-29` admits that "Track-change stutter or increasing UI lag" was a real problem. It was fixed at source level, with GPU-specific cases unconfirmed.

### Settings and presets

| Control | Default | Range |
|---|---|---|
| Background blur | 24px | 0-48 |
| Background brightness | 75% | 30-120 |
| Surface opacity | 50% | 0-100 |
| Surface blur | 16px | 0-32 |
| Effect intensity | 24 | 0-50, mapped to 0-78% |
| Motion duration | 20s | 8-60 |

Four presets (`settings.ts:335-413`):

| Preset | Blur | Brightness | UI opacity | UI blur | Palette | Motion |
|---|---|---|---|---|---|---|
| Balanced | 24 | 75 | 50 | 16 | 24 | drift, 20s |
| Cinematic | 16 | 88 | 38 | 20 | 36 | float, 26s |
| Calm | 36 | 62 | 68 | 18 | 14 | still |
| Performance | 18 | 72 | 72 | 10 | 10 | still |

The Performance preset is defined at `config/settings.ts:~392-403` as uiBlur 10, uiOpacity 72, artwork-only and still motion.

The design intent is dim, soft art with little chroma, restrained. It draws a clear line between background strength and panel density. After 2.2.0 the author removed transition duration, parallax, vignette, grain, glass highlights and effect quality (`docs/technical/settings.md`). Decorative controls were cut deliberately for stability.

### Screenshot review

`assets/preview.png` (2560 x 1392 playlist page):

- Background: a monochrome navy and blue wash from the cover. The blur is heavy enough that no forms survive in the main area. The palette effect lightens the upper left and right. Saturation is moderate and the mood is calm.
- Surfaces: the left sidebar and main view are flat, slightly translucent dark-blue panes with a visible gradient. They are not frosted glass, and show no rim, edge light or refraction.
- Inconsistencies: the playlist header is a flat brownish rectangle that clashes with the blue field. The right NPV shows the sharp unblurred cover in full, and the cards under it are near-opaque dark grey. Both look pasted in.
- Text: white primary text is legible. Secondary grey-blue text ("Playlist", dates) has lower contrast over the lighter central gradient, but is passable on this dark cover.
- Overall: cohesive, restrained and readable. It is not premium glass and not dramatic.

`assets/luminous.png` (512 x 512 logo) is a dim, desaturated teal-tinted dark UI screenshot (left sidebar, readme page, right cover panel) with a large white ring-and-dots sun logo over it. It shows no extra design information. The Luminous `docs/` folder has no images.

## Liquify

Liquify is AGPL-3.0. This section describes techniques and constants in prose only.

### Artwork source

- The artwork URL is read from `Spicetify.Player.data.item.metadata`: `image_xlarge_url`, then `image_large_url`, `image_url`, `image_small_url` (`Q/js:1417-1500`).
- It upgrades the size code to the 640px variant (`ab67616d0000b273`).
- It then probes the 2000px variant (`ab67616d000082c1`) with an `Image()` and uses it if it loads. Until the probe settles, the cover URL is null.

### Background modes

Modes are `dynamic` (static, the default), `animated`, `playlist`, `custom` and `url` (`Q/js:1772-1790`, selector at `:10655`). The `animated` mode has two engines: Kawarp (the default) and "tiles" (`:966`). Per-mode blur and brightness are stored separately.

Static mode (`user.css:43-64`):

- Two fixed layers, each with a CSS background image and `background-size: cover`.
- Defaults are a 7px blur and 45% brightness, exposed as `--liquify-bg-blur` and `--liquify-bg-brightness` (`Q/js:975-1005`). Blur range is 0-100px and brightness range is 0-200%.
- There is no scale or oversize. The layer is exactly the viewport.
- There is no saturation or contrast in this mode.

### Kawarp pipeline

Kawarp is the default animated engine. It is WebGL, from `@kawarp/core` (`Q/js:196-915`). The pipeline has these stages, in order:

1. The source image.
2. A tint shader.
3. A Kawase blur on a 128 x 128 framebuffer.
4. A domain-warp pass at screen resolution.
5. An output shader.

Details:

- The tint shader pulls dark areas (luma under 0.5) toward the colour [0.157, 0.157, 0.235] (about rgb 40,40,60) at intensity 0.15 (`:253-266`, `:420`).
- The Kawase blur runs N passes with offset `i+0.5`. The 0-100 slider maps to `round(v/100*40)` passes (`:1095`). The default of 10 gives 4 passes. The library default is 8 passes (`:413`).
- The domain warp uses simplex noise with time `t = u_time*0.05`. It has two octaves at frequencies 0.35 and 0.9, weighted 0.65 and 0.35, and a center weight of `1 - smoothstep(0, .7, |uv-.5|)` (`:270-318`).
- The output shader applies a vignette of `1 - dot(c,c)*0.3` (`:342`), a saturation mix, and per-pixel dithering noise at 0.008 to avoid banding (`:351`, default `:420`).
- Defaults (`:1064-1071`):

| Setting | Default | Range |
|---|---|---|
| warp | 50 | 0-100 |
| speed | 100 | 0-400 |
| saturation | 150 | 0-500 |
| scale | 100 | 10-400 |
| contrast | 100 | 0-300 |
| blur | 10 | 0-100 |
| brightness | 45% | 0-200 |

- CSS applies only brightness 45% and contrast 100%, once on the container, so there is a single full-screen filter pass (`user.css:66-84`).
- The canvas backing store is capped at 1280px on the longest side and at 1.5 DPR, with a 60fps cap and a maximum frame step of 250ms (`Q/js:1079-1084`).
- The render loop stops when the document is hidden (`:1195-1205`).

### Tiles engine

The tiles engine is the CSS fallback animation (`user.css:105-175`).

- It uses 4 circular divs with the cover as background, each a viewport-width circle centred at +/-25%.
- Filter: blur 50px, brightness 60%, saturate 1.2.
- Spin: 360 deg rotation, 30s and 25s (reverse), linear, infinite.
- A comment in the CSS explains that darkening is done by filter and not by opacity, because opacity made the blobs see-through.

### Track-change crossfade

Static layers (`Q/js:1624-1700`, `user.css:59-60`):

- Two divs, A and B, are toggled by an `.active` class.
- Both fade with a 0.6s ease opacity transition, in and out at the same time.
- The background image is set directly. No decode or wait is done.

Kawarp layers:

- Two WebGL canvases are stacked with a 0.6s ease opacity transition (`user.css:88-101`).
- The outgoing canvas stays fully opaque until the incoming one covers it. The in-code comment reads "Two layers at 50% don't composite back to 100%, they leave a hole."
- The outgoing canvas is deactivated after `CROSSFADE_MS + 80` = 680ms (`Q/js:1079`, `:1242`).
- Kawarp's own blend is disabled by setting its transition duration to 0 (`:1101`).

Rapid changes:

- A `token` counter discards stale async decodes (`:1229-1244`).
- `lastRenderKey` and `lastUrl` dedupe repeat renders.
- `updateBackgroundAndAccent` is also polled every 500ms (`:1832`).

### Neighbour prefetch

- `prefetchNeighbourCovers` probes the next 2 and the previous 1 queue covers on `songchange` and every 2s (`:1445-1455`).
- Kawarp decodes with `Image.decode()` and CORS anonymous. If CORS fails, that URL falls back to the static layers (`:1311-1320`, `:1776-1790`).

### Palette and accent (`Q/js:1458-1640`, `accent.ts:3894-3935`)

- Method: a canvas mean of all pixels, downscaled to at most 128 x 128 (`MAX_SAMPLE_PIXELS`). It is a plain average with no quantization.
- Colour boost: the mean is converted to HSL, saturation is multiplied by `satBoost` and lightness by `lightBoost`, and both are clamped to 1 (`enhanceColor`). Defaults are 1.7 and 1.1 (stored as 17 and 11, divided by 10, `:1618-1619`). The user range is 0.1-10.
- Source: `liquify-accent-source` is `background` (default) or `cover`. If the canvas is tainted by CORS, it retries without CORS. It then falls back to `Spicetify.colorExtractor` in the order VIBRANT, PROMINENT, LIGHT_VIBRANT, DESATURATED (`:1583-1600`). The last fallback is `rgb(30,215,96)` (`:1405`).
- Output: written to `--accent-color`. When dynamic accent is enabled it also sets `--spice-button`, `--spice-button-active`, `--background-highlight` and `--liquify-accent`. It also generates hover and active fills for primary buttons and selected chips, icon fills, and the visualizer bars (`accent.ts`). The glow accent defaults to `var(--accent-color)`.
- Text is forced white throughout: `color.ini` has text=FFFFFF and background=000000, and `user.css` has many white-colour rules. There is no contrast clamp and no light-cover handling. Legibility rests on the 45% brightness filter on the background.

### Glass surfaces and rims

Panel fills and rim:

- Nearly every Spotify surface is a transparent background plus a shared rim (`user.css:177-186`).
- The rim, `--liquify-shadow`, is three inset shadows: `0 1px 1px` at white alpha .55, `0 -1px 1px` at white alpha .12, and a `0 0 0 1px` hairline at white alpha .06.
- The rim is used 282 times, plus 3 with `!important` and 1 doubled for the 40px tracklist covers.
- There are no outer drop shadows and no borders on main surfaces.
- The blurred cover shows straight through. Glass legibility depends on the 45% brightness background.

Lens refraction (`Q/js:3-195`):

- The `applyGlass` path builds a backdrop-filter from an SVG filter reference plus a blur (`--liquify-glass-blur`, default 2px), optionally with a brightness term.
- The SVG filter uses an `feImage` displacement map (400 x 200, corner radius 20, edge inset 3.5% of the short side, 50% grey, 0.93 alpha, 2px blur). It applies `feDisplacementMap` per RGB channel at scale -80 plus (0, 6, 10), screen-blends the channels, then applies `feGaussianBlur` 0.2. The result is chromatic-aberration refraction.
- It is applied to a single target (`GLASS_TARGETS = [".main-topBar-background"]`, `:11233`). The glass-blur slider range is 0-30px.
- Performance mode swaps the lens for a plain backdrop blur (`--liquify-backdrop-blur`, default 2rem = 32px, range 0-80) with saturate 1.4. Non-Chromium browsers fall back automatically.
- `window.liquifyGlass.enable/disable/toggle` is exposed for devtools.

Other backdrop-filters:

- Blur 2rem on the right-sidebar overlay and on one `.oA2x...` element (`user.css:2730`, `:4269`). Blur 1rem on `.ou4x...` (`:4243`).
- Optional per-sidebar blur, default 24px, off by default.
- Settings UI header: blur 2rem, saturate 1.25, brightness 1.08 (`Q/js:7633`).
- Library modal: the SVG glass filter plus blur 5px and brightness 0.8 (`:8048`).
- Toggle knob rim: inset `0 1px 1px` white alpha .55, inset `0 -1px 1px` black alpha .28, and an outer `0 1px 3px` black alpha .35 (`:8496`).
- Artist-header scroll effect: blur 15px, brightness .70, scale 1.5 (`:3976-3996`).

Noise: the only noise is the Kawarp dithering at 0.008.

### Radii

Counts are from `user.css`.

| Surface | Radius |
|---|---|
| default (cards, boxes) | 20px (202 uses) |
| tooltips, controls | 12px (92 uses) |
| `.e-...legacy-box--elevated` | 15px (30 uses) |
| nav buttons, search | 17px |
| top-bar action buttons | 47 x 47 box |
| now-playing bar | 25px in CSS, JS default 30px (`player.ts:5425`), width 65-70% |
| playbar cover | 12px |
| nav, main and right panels | 20px each (settings) |

### Hover and UI motion

- Hover: transform scale 1.03 (55 uses), 1.05 (24 uses), 1.1 (7 uses), once each 1.07 and 1.02, and some `scale` property variants of 1.15, 1.3 and 1.45.
- Easing is an overshoot spring: transform over .28s with cubic-bezier(.3, 2.25, .32, 1) (58 uses, plus 26 uses that add a box-shadow .28s ease). Variants use (.4, 3, .32, 1), (.4, 2.25, ...) and (.3, 2, ...).
- Popups (`popupBounce.ts`): enter in 240ms with cubic-bezier(.34, 1.7, .64, 1) from scale .86 (`Q/js:1844-1853`). Exit in 180ms with cubic-bezier(.8, 0, .2, 1) and a 150ms fade.
- Other timings: cover crossfade 0.6s ease. Player resize width and height .5s ease. One filter and scale transition at .2s ease-out. Settings buttons .2s ease.
- No distinct press or `:active` scale was found. `:active` appears only for colour changes.
- Reduced motion is not evidenced.

### Typography

- The default is Spotify's stack, `SpotifyMixUI, CircularSp, CircularSp-Arab, CircularSp-Cyrl, ..., sans-serif` (`Q/js:6224-6226`), with `SpotifyMixUITitle` for headings.
- The user can pick from a Google Fonts catalogue (sans, serif, display, handwriting, mono; `Q/js:6200-6215`) for body and heading separately.
- No letter-spacing and no size scale are set in `user.css`. Only lyric font size is injected at runtime (`user.css:1685` comment).
- The settings title is weight 700.

### Performance

- Performance mode replaces the SVG-lens glass with a plain blur ("lighter on the GPU", `Q/js:2213`).
- `will-change: auto !important` on Spotify buttons. The measured result recorded in the source is "332 -> 155 layers, track list scrolling ~33 -> ~57fps" (`user.css:3256-3265`).
- Kawarp techniques: blur at 128 x 128 only, capped canvas size and DPR, loop stopped when the window is hidden, one filter on the container rather than on each canvas, and a 60fps cap with a 250ms maximum frame step.
- Known weak points:
  - The 500ms and 2s `setInterval` polls and the 1s fullscreen poll never stop.
  - WebGL needs CORS-readable images, otherwise it falls back to static.
  - The settings panel uses `will-change: transform` and a backdrop-filter.
  - Many filter stacks run at once (SVG displacement plus blur on the settings and library panels).

### Settings and design intent

- Background modes: dynamic, animated, playlist cover, custom image library, URL.
- Kawarp warp, speed, saturation, scale and contrast sliders.
- Accent source and the saturation and lightness boosts.
- Glass blur and performance mode. Sidebar blur (off by default). Per-corner radii for the nav, main and right panels, and for the player (width, height, radius).
- Popup bounce toggle, transparent controls, fonts, cover styles (vinyl, comfy, swipe), mini-player, visualizers, themed lyrics, hi-res cover toggle, and artist-header scroll blur and brightness.
- The intent is that the liquid-glass look and expressive customisation come first. There is no preset system.

### Screenshot review

`preview.png` (2556 x 1377):

- Background and surfaces: the cover is a saturated orange and red anime panel, blurred but still clearly recognisable, with strong contrast and visible chromatic fringing on edges. Everything sits on it as transparent rounded containers with a faint white inner rim.
- Strengths: the thin top-lit rim gives a convincing glass edge. Large 20px corners are friendly and consistent. The vinyl-disc cover with an orange centre ties the accent to the art.
- Problems: playlist rows and secondary text ("Dein Mixtape 4", artist names) sit directly on high-contrast orange and white detail. White titles are fine, but grey secondary text and the glass "Show all" strip are weak. The top bar and header text are partly overlaid by blurred track text from the playlist behind. The orange accent is neon and clashes with warm art. Cards and the now-playing bar blend into the background with little separation beyond the rim, and the busy art plus the visualizer strip make the bottom bar noisy.
- Overall: energetic and fun, but partly overdone or hard to read.

`screenshots/Playlist.png`:

- Same background, with track rows floating without a fill.
- The chromatic-lens top bar warps the text behind it ("Chill", row titles appear smeared and doubled). This looks like a rendering glitch rather than glass.
- White titles are readable. Albums, dates and durations in dimmed grey are hard to read over the orange and white art.
- The active row gets a clear pill highlight, the best-looking element.

`screenshots/Fullscreen.png`:

- The blurred art is the strongest-looking state here: big shapes and a centred vinyl cover.
- Titles are white and readable.
- A hard-edged lens glitch is visible at the bottom, where the "About the artist" and "Credits" cards fade into the player bar.

The other five Liquify screenshots and `preview-compressed.gif` in the Liquify repo were not opened.

## Pitfalls both themes show

### Evidenced in code or comments

- Double crossfade dip. Liquify's own comment says two 50% layers "leave a hole" (`user.css:73-77`), yet its static A/B mode still fades both layers at once. Luminous does the same: 250ms linear on both buffers, with the base layer shown only when no art is set (`background.ts:142`, `:1230-1240`).
- Layer-promotion cost. Liquify measured a layer explosion: about 150 `will-change` buttons dropped scroll to about 33fps. Many compositor layers hurt.
- Fullscreen backdrop-filter. Luminous removed a fullscreen backdrop-filter from its modal for performance (`docs/technical/ui.md`). Liquify's modal comment says a dark scrim made the glass "read as a black box", because a backdrop-filter refracts whatever is behind it.
- Animating blur or filter. Luminous moves a wrapper while the blurred inner element is static, and avoids interpolating colour or filter values, to keep the filtered paint cached.
- Banding. Liquify adds per-pixel dither noise (0.008) in the Kawarp output. Luminous has no dither or grain.
- CORS tainting. Liquify's WebGL path and palette sampling need CORS-readable images and fall back otherwise.
- Stale async work. Both guard with tokens (`imageRenderId` in Luminous, the Kawarp `token` in Liquify) against late decodes after rapid skips.
- Hidden-window resume jump. Luminous freezes the ambient animation while hidden and unfreezes 2 frames after return, to avoid a visible jump.
- Accent contrast. Liquify's accent can wash out on a bright cover (lightness x1.1 clamped at 1, white text on top). Neither theme has a contrast clamp for text on bright covers, and text colour is not adaptive in either.
- Settings sprawl. Luminous deleted several decorative settings (vignette, grain, parallax, effect quality) after 2.2.0, which suggests the experimental stack was unstable.

### Visible in screenshots

- Chromatic displacement on the Liquify top bar smears the text behind it. This is the clearest readability failure in `Playlist.png`.
- Secondary grey text over busy orange and white art is weak in Liquify.
- Luminous's flat opaque NPV cards and brownish playlist header break the glass consistency.
- A neon accent on a warm cover in Liquify.

### Judgment, not evidenced in code or screenshots

- Luminous's 24px blur and Liquify's 7px blur would both leave white-heavy covers (light album art) as a bright, low-contrast field behind white text. Luminous's 75% brightness will not rescue that. A per-cover luminance clamp would.
- Liquify's static layer has no oversize, so a CSS blur with transparent edges will darken or vignette the screen borders. Luminous's 1.44x oversize avoids it.
- Luminous's 512-bucket palette holds up better than Liquify's mean colour, which turns muddy for multi-hue covers.
- At 4K, large backdrop-filter areas (any full panel) are costly. Both themes mostly avoid them, which is the right call.
- The overshoot spring with scale 1.05 or more on many elements may feel heavy for a music app. Scale 1.03 and 280ms is the safer end.

## What Orca takes

Each item names the theme it came from. These are starting points for the design lab, not final values.

### Techniques

- Luminous: an oversized background (120% box and scale 1.2, 1.44x total) so blurred edges never show.
- Luminous: an A/B buffer with decode-before-swap. Preload and `decode()` the next image in the hidden buffer, then swap on a `requestAnimationFrame`.
- Luminous: the wrapper-motion trick. Animate a wrapper and keep the blurred inner element static, so the filtered paint stays cached.
- Luminous: small palette sampling (48 x 48 canvas, read once), 512 RGB buckets, and HSL clamps per role (primary, secondary, accent).
- Luminous: separate "panel density" (surface opacity and blur) from "background strength" (art blur and brightness) as independent controls.
- Luminous: an opacity-only palette dissolve of 700ms ease between two prepared scenes, with no colour interpolation.
- Luminous: `will-change` only while motion runs, `contain: layout paint style` on the root, and a bounded preload cache (4 images, 8 MP).
- Luminous: freeze ambient motion while the window is hidden and release it 2 frames after return.
- Liquify: a Kawarp-style pipeline for the animated background. Do a Kawase blur on a tiny 128 x 128 framebuffer, then a domain warp at screen resolution, then an output pass with a light vignette and dither noise.
- Liquify: a stacked crossfade that holds the outgoing layer fully opaque until the incoming layer covers it, then retires the outgoing layer at 680ms (600ms plus 80ms).
- Liquify: neighbour-cover prefetch (next 2 and previous 1 queue covers), with a static-layer fallback when CORS blocks the WebGL path.
- Liquify: a thin three-layer inset rim as the only glass cue.
- Liquify: a performance-mode fallback that swaps the displacement lens for a plain backdrop blur.
- Liquify: one filter on the container instead of one per canvas, a canvas capped at 1280px and 1.5 DPR, and a render loop that stops while the window is hidden.
- Liquify: an HSL saturation and lightness boost on the extracted accent, clamped to 1.
- Both: a token or monotonic render id so a late decode after a rapid skip cannot overwrite a newer cover.

### Starting values

Values the source lists as worth starting from, with the source theme for each.

| Parameter | Luminous | Liquify |
|---|---|---|
| BG blur (default) | 24px CSS (about 29px after the 1.2x scale), range 0-48 | static 7px (0-100). Kawarp 10 gives 4 Kawase passes on 128 x 128 (0-100 maps to 0-40 passes). Tiles 50px (0-150). |
| BG blur relative to viewport | 24px at 1080p is about 2.2% of height, effective about 2.7% | 7px static is about 0.65% (art stays recognisable). Tiles 50px is about 4.6%. |
| BG scale / oversize | 120% box x scale(1.2) = 1.44x (+/-12% bleed) | static: none (1.0, edge fade risk). Kawarp scale 1.0 (range 0.1-4.0). Tiles: one viewport-width circle at +/-25%. |
| Darkening | brightness .75 (.30-1.20), no overlay layer | brightness 45% (0-200) for static and Kawarp. Tiles 60%. |
| Saturation (art) | none on art. Effect layer 0.92-1.6. | Kawarp 150% (0-500). Tiles saturate(1.2). Static none. |
| Contrast | effect layer 0.94-1.10, art none | Kawarp 100% (0-300) |
| Vignette / grain | not present (removed) | vignette 1 - 0.3 r^2, dither noise 0.008 |
| Palette/effect overlay | 38% opacity (0-78%), `screen` blend | not present as a separate layer |
| Glass backdrop blur | 16px (0-32) on few elements only | lens glass: 2px (0-30) plus SVG displacement. Plain/performance: 32px (0-80) with saturate 1.4. Popovers: 16-32px. Settings 5px with brightness .8. |
| Glass fill alpha | `color-mix(spice-sidebar 50%)` (alpha 0.5, range 0-1). Settings modal 98%. | transparent (alpha 0). Fill comes from the dark background. |
| Border alpha | settings only: .16 / .12 / .08 / .10 | no borders. Inset rim .55 top, .12 bottom, .06 hairline. |
| Outer shadow | settings modal only: `0 24px 72px rgba(0,0,0,.5)` | none on surfaces. Toggle only `0 1px 3px rgba(0,0,0,.35)`. |
| Cover crossfade | 250ms linear (both layers fade at once) | 600ms ease (static, both fade) |
| Kawarp crossfade | n/a | 600ms ease, outgoing held opaque, retired at 680ms |
| Palette/scene dissolve | 700ms ease (opacity only) | not present |
| Ambient motion | drift +/-1.6% and +/-1.1%, +/-0.35 deg over 20s, ease-in-out, alternate | Kawarp noise warp (50% warp, speed 1.0). Tiles 360 deg spin, 25-30s linear. |
| UI easing | 140-180ms ease-out / cubic-bezier(.2,.75,.25,1) | 280ms cubic-bezier(.3,2.25,.32,1) hover spring (scale 1.03-1.1). Popup 240ms (.34,1.7,.64,1) from .86. Exit 180ms (.8,0,.2,1). |
| Corner radii | bar 8px, modal 16px, buttons 36px circle, controls 6-10px | 20px cards and panels, 12px small, 15-17px buttons, 25-30px player bar, 12px playbar cover |
| Accent boost | none | HSL saturation x1.7, lightness x1.1 (clamped to 1) |

Specific recommendations from the source:

- Luminous's 1.44x oversize avoids the edge darkening that Liquify's un-oversized static layer shows.
- Hover scale 1.03 at 280ms is the safer end of Liquify's range.
- A per-cover luminance clamp is needed for white-heavy covers. Luminous's brightness .75 does not rescue them.

## What Orca must not do

License limits:

- Do not copy any Liquify code. Liquify is AGPL-3.0 and Orca must not copy AGPL code. This covers the Kawarp shader code, the SVG lens filter, the CSS and the TypeScript. Only techniques and numbers described here may inform Orca's own implementation.
- Liquify's glass is itself a port of reactbits.dev/components/glass-surface, so the lens glass has a second upstream origin.
- Luminous is MIT. Ideas may be reused, and code may be reused with attribution. Orca writes its own implementation anyway.
- The clones under `.research/` are for study only and are gitignored. They must stay out of the repository.

Design and engineering limits drawn from the pitfalls:

- Do not crossfade by fading both layers at the same time. Hold the outgoing layer opaque until the incoming one covers it.
- Do not promote many elements to compositor layers with `will-change`. Use it only while motion runs.
- Do not put a fullscreen backdrop-filter on a large panel, and do not put a dark scrim behind a glass modal.
- Do not animate blur or filter values, and do not interpolate colours per frame. Animate a wrapper or fade opacity.
- Do not ship a blurred gradient without dither or grain. Banding appears without it.
- Do not read pixels from cross-origin images without a CORS-safe path and a fallback. A tainted canvas breaks palette sampling and WebGL.
- Do not force white text over every cover, and do not boost the accent without a contrast clamp. Neither theme clamps contrast for bright covers, and Orca needs a per-cover luminance clamp.
- Do not rely on a plain mean colour for the palette. It turns muddy on multi-hue covers.
- Do not run a static background layer without oversize, since blur with transparent edges darkens the screen borders.
- Do not apply chromatic displacement to a surface that sits over text. It smears the text.
- Do not leave secondary grey text on busy art without a legibility check.
- Do not mix flat opaque cards into a glass layout. Luminous's NPV cards and playlist header break the consistency.
- Do not pair a neon accent with warm art without adjustment.
- Do not apply overshoot springs at scale 1.05 or more across many elements.
- Do not add decorative settings (vignette, grain, parallax, effect quality) that are hard to keep stable. Luminous removed them after 2.2.0.
- Do not leave `setInterval` polls running when the window is hidden.
