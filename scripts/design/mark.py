# <wtl> project: orca | file: scripts/design/mark.py | author: watchthelight </wtl>
"""Make the Orca mark and the program's icon from the picture the owner supplied.

    python scripts/design/mark.py [preview-folder]

Reads   docs/design/identity/orca-supplied.webp  360 by 360 pixels, the shape is its alpha channel
Writes  apps/desktop/src/assets/mark.svg         the outline, drawn by the interface in one color
        apps/desktop/src-tauri/icons/icon.ico    the orca on the Sunrise light, 16 to 256 pixels

With a preview folder it also writes every icon size as a picture, one sheet that shows them on
a light and on a dark ground, and a picture of which parts were taken for white.

The picture is small, so its outline is traced at eight times its size and curves are fitted
through the result. The icon is drawn from those curves at each size on its own, not scaled down
from one picture, so the small sizes can give the orca more of the tile.

Needs numpy, opencv-python and Pillow. Nothing in the build runs this: its two outputs are
committed, and the script is here so that they can be made again.
"""

from __future__ import annotations

import heapq
import io
import math
import struct
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "docs/design/identity/orca-supplied.webp"
MARK = ROOT / "apps/desktop/src/assets/mark.svg"
ICON = ROOT / "apps/desktop/src-tauri/icons/icon.ico"

# The outline is traced at this many times the picture's size.
UP = 8

# The widest opening, in the picture's pixels, that still counts as closed when the white parts
# are told from the ground around the orca. It is also the width of the disc that finds the
# recesses in the outline.
GAP = 5.0

# The least size of a white part, in square pixels: of its middle, where it is wider than GAP,
# or of the part of a recess that the disc cannot enter. A smaller such place is a corner.
LEAST = 4.0

# How far along each side of a recess its end is looked for, in the picture's pixels.
REACH = 20.0

# The icon's ground: the five Sunrise colors of docs/prompts/design-intervention.md in their
# order, from pale sunlight to muted blush-peach, at the angle the window uses and blended in
# Oklab as apps/desktop/src/styles/tokens.css blends them. The window starts one step lighter
# than this. An icon sits on a taskbar that may be white, so it starts at the first named color.
SUNRISE_ANGLE = 128.0
SUNRISE_STOPS = [
    (0.00, "#fff7d9"),
    (0.28, "#fff1d2"),
    (0.52, "#ffe8bf"),
    (0.78, "#f8d4ac"),
    (1.00, "#f1c3ac"),
]

# The orca's two colors on the icon: a warm near-black and a warm white.
BODY = "#231d1a"
PATCH = "#fffdf6"

# The tile's corner, in the terms of docs/design/geometry.md: a design radius as a share of the
# tile's side, enlarged and drawn as a superellipse.
CORNER_RADIUS = 0.225
CORNER_SCALE = 1.5
CORNER_EXPONENT = 2.0**1.7

# Icon sizes Windows asks for, and how much of the tile's side the orca spans at each.
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def span(size: int) -> float:
    if size <= 20:
        return 0.86
    if size <= 32:
        return 0.80
    return 0.74


# ---------------------------------------------------------------------------------------------
# The parts


def disc(radius: int) -> np.ndarray:
    return cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * radius + 1, 2 * radius + 1))


def parts() -> tuple[np.ndarray, np.ndarray]:
    """The orca's dark parts and its white parts, as true/false pictures at UP times the size.

    The picture holds only the dark parts. The eye is closed off inside them. The throat and
    the flank are not: each runs out into the ground around the orca through a gap a few pixels
    wide. So the ground is split in two steps. Where it is wider than a gap, it is the outside
    if the picture's corner can reach it, and a white part if not. The narrow places that are
    left are then flooded from both at once, widest first, so the two meet at the narrowest
    point of every passage. A white part therefore ends on the dark edge itself or across the
    neck of a gap, and nowhere short of either.

    The outline also has three recesses: behind the dorsal fin, in the back and above the tail.
    None is wider than a gap where it is deepest, and none has a neck, so the flood leaves them
    to the outside. The owner wants them white like the markings, each one whole, with the dark
    edges as they are. A disc GAP wide, rolled around the orca, cannot enter the deep end of a
    recess, and that is how each is found. `recess` then draws all of it.
    """
    alpha = np.asarray(Image.open(SOURCE).convert("RGBA").getchannel("A"), dtype=np.float32) / 255.0
    big = cv2.resize(alpha, None, fx=UP, fy=UP, interpolation=cv2.INTER_CUBIC)
    body = big >= 0.5
    ground = ~body
    depth = cv2.distanceTransform(ground.astype(np.uint8), cv2.DIST_L2, 5)
    height, width = body.shape

    outside, white = 1, 2
    wide = (depth > GAP * UP / 2).astype(np.uint8)
    cv2.floodFill(wide, np.zeros((height + 2, width + 2), np.uint8), (0, 0), 2)
    label = np.where(wide == 2, outside, 0).astype(np.uint8)
    count, pieces, sizes, _ = cv2.connectedComponentsWithStats((wide == 1).astype(np.uint8), connectivity=8)
    for piece in range(1, count):
        if sizes[piece][cv2.CC_STAT_AREA] >= LEAST * UP * UP:
            label[pieces == piece] = white

    free = ground & (label == 0)
    cross = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
    shore = (label > 0) & (cv2.dilate(free.astype(np.uint8), cross) > 0)
    # Plain lists: the flood below touches single cells a few hundred thousand times.
    labels, frees, depths = label.tolist(), free.tolist(), depth.tolist()
    queue = [(-depths[y][x], y, x) for y, x in zip(*(axis.tolist() for axis in np.nonzero(shore)))]
    heapq.heapify(queue)
    while queue:
        _, y, x = heapq.heappop(queue)
        for ny, nx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
            if 0 <= ny < height and 0 <= nx < width and frees[ny][nx]:
                frees[ny][nx] = False
                labels[ny][nx] = labels[y][x]
                heapq.heappush(queue, (-depths[ny][nx], ny, nx))
    label = np.array(labels, np.uint8)
    # A pocket that neither side reached lies inside the orca.
    patches = ground & (label != outside)

    # The recesses. `wide == 2` holds every place the middle of the disc can be, coming from
    # outside, so `shut` is the ground it cannot cover.
    away = cv2.distanceTransform((wide != 2).astype(np.uint8), cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
    shut = ground & ~patches & (away > GAP * UP / 2)
    beside = cv2.dilate(patches.astype(np.uint8), cross) > 0
    count, pieces, sizes, _ = cv2.connectedComponentsWithStats(shut.astype(np.uint8), connectivity=8)
    whole = np.zeros_like(body)
    for piece in range(1, count):
        deep = pieces == piece
        # Next to a white part it is the far side of that part's neck, which stays as it is.
        if sizes[piece][cv2.CC_STAT_AREA] >= LEAST * UP * UP and not (deep & beside).any():
            whole |= recess(body, deep)
    patches |= whole

    # The icon paints the white parts first and the dark parts over them, so let the white reach
    # a little way under the dark: then no line of the ground can show between the two.
    under = cv2.dilate(patches.astype(np.uint8), disc(6)).astype(bool) & (patches | body)
    return body, under


def recess(body: np.ndarray, deep: np.ndarray) -> np.ndarray:
    """The whole of a recess in the outline, given the deep end of it.

    A recess lies between two sides of the outline, and one of them ends first: at the point
    of a barb, or over the crest of a bump. From a place on a side, look straight across to
    the nearest place on the other side. Further out than the end, that line would have to
    pass through the side it starts on. The end is the last place where it does not, and the
    recess is closed along the line from there: level with the side that ends, square on the
    side that goes on. Everything between the two sides up to that line is the recess.
    """
    found, _ = cv2.findContours(body.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    points = max(found, key=len)[:, 0, :]
    count = len(points)
    line = smooth(points.astype(np.float64))

    # The stretch of the outline that runs around the deep end, as steps `first` to `last`.
    near = cv2.dilate(deep.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0
    touched = np.nonzero(near[points[:, 1], points[:, 0]])[0]
    widest = int(np.argmax(np.diff(np.append(touched, touched[0] + count))))
    first, last = int(touched[(widest + 1) % len(touched)]), int(touched[widest])
    if last < first:
        last += count
    middle = (first + last) // 2
    quarter = (last - first) // 4
    reach = int(REACH * UP)

    def across(here: int, outward: int, far: np.ndarray) -> tuple[float, int, float]:
        """From one step of a side: which way the line to the other side leaves it, where on
        the other side it lands, and how long it is."""
        point = line[here % count]
        back = line[(here - 3 * outward) % count] - line[(here + 3 * outward) % count]
        other = line[far % count] - point
        nearest = int(np.argmin((other**2).sum(axis=1)))
        turn = back[0] * other[nearest][1] - back[1] * other[nearest][0]
        return turn, int(far[nearest]), math.hypot(other[nearest][0], other[nearest][1])

    ends = []
    for outward, start, far in (
        (1, last, np.arange(first - reach, middle + 1)),
        (-1, first, np.arange(middle, last + reach + 1)),
    ):
        inside = across(start - outward * quarter, outward, far)[0] > 0
        for step in range(reach):
            turn, landing, length = across(start + outward * (step + 1), outward, far)
            if (turn > 0) != inside:
                _, landing, length = across(start + outward * step, outward, far)
                ends.append((length, start + outward * step, landing))
                break
    if ends:
        _, end, landing = min(ends)
        steps = np.arange(min(end, landing), max(end, landing) + 1)
    else:
        steps = np.arange(first, last + 1)

    picture = np.zeros(body.shape, np.uint8)
    cv2.fillPoly(picture, [points[steps % count].astype(np.int32)], 1)
    return picture.astype(bool) & ~body


# ---------------------------------------------------------------------------------------------
# The outline


def smooth(points: np.ndarray, sigma: float = 2.5) -> np.ndarray:
    """A closed run of pixel positions with the pixel steps taken out."""
    reach = int(3 * sigma)
    weights = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    weights /= weights.sum()
    wrapped = np.concatenate([points[-reach:], points, points[:reach]])
    return np.stack([np.convolve(wrapped[:, axis], weights, mode="valid") for axis in (0, 1)], axis=1)


def simplify(points: np.ndarray, tolerance: float) -> list[int]:
    """Which points of a closed outline to keep so that it strays less than `tolerance`."""
    count = len(points)
    far = int(np.argmax(((points - points[0]) ** 2).sum(axis=1)))
    keep = {0, far}
    spans = [(0, far), (far, count)]
    while spans:
        start, end = spans.pop()
        if end - start < 2:
            continue
        origin = points[start]
        chord = points[end % count] - origin
        length = math.hypot(chord[0], chord[1])
        between = points[np.arange(start + 1, end) % count] - origin
        if length == 0.0:
            away = np.hypot(between[:, 0], between[:, 1])
        else:
            away = np.abs(between[:, 0] * chord[1] - between[:, 1] * chord[0]) / length
        worst = int(np.argmax(away))
        if away[worst] > tolerance:
            middle = start + 1 + worst
            keep.add(middle % count)
            spans += [(start, middle), (middle, end)]
    return sorted(keep)


def unit(vector: np.ndarray) -> np.ndarray:
    length = math.hypot(vector[0], vector[1])
    return vector / length if length else vector


Curve = tuple[np.ndarray, list[tuple[np.ndarray, np.ndarray, np.ndarray]]]


def fit(points: np.ndarray) -> Curve:
    """Cubic curves through a closed outline: a start point and (control, control, end) pieces.

    A kept point where the outline turns sharply stays a corner. Everywhere else the curve
    leaves a point along the outline's own direction there.
    """
    count = len(points)
    keys = simplify(points, 0.5)
    corners = []
    directions = []
    for key in keys:
        before = unit(points[key] - points[(key - 6) % count])
        after = unit(points[(key + 6) % count] - points[key])
        turn = math.degrees(math.acos(max(-1.0, min(1.0, float(before @ after)))))
        corners.append(turn > 48.0)
        directions.append(unit(points[(key + 3) % count] - points[(key - 3) % count]))
    pieces = []
    for index, key in enumerate(keys):
        following = (index + 1) % len(keys)
        here, there = points[key], points[keys[following]]
        chord = there - here
        third = math.hypot(chord[0], chord[1]) / 3.0
        leave = here + (chord / 3.0 if corners[index] else directions[index] * third)
        arrive = there - (chord / 3.0 if corners[following] else directions[following] * third)
        pieces.append((leave, arrive, there))
    return points[keys[0]], pieces


def outlines(mask: np.ndarray) -> list[Curve]:
    """Every edge of a true/false picture as fitted curves, in the supplied picture's pixels."""
    found, _ = cv2.findContours(mask.astype(np.uint8), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
    curves = []
    for contour in found:
        points = contour[:, 0, :].astype(np.float64)
        if len(points) < 6 * UP:
            continue  # a speck
        start, pieces = fit(smooth(points))
        scale = 1.0 / UP
        curves.append((start * scale, [(a * scale, b * scale, c * scale) for a, b, c in pieces]))
    return curves


def bounds(curves: list[Curve]) -> tuple[float, float, float, float]:
    xs = [point[0] for start, pieces in curves for point in [start, *[end for _, _, end in pieces]]]
    ys = [point[1] for start, pieces in curves for point in [start, *[end for _, _, end in pieces]]]
    return min(xs), min(ys), max(xs), max(ys)


def flatten(curve: Curve, steps: int = 8) -> np.ndarray:
    """A fitted outline as a polygon."""
    start, pieces = curve
    points = [start]
    here = start
    for leave, arrive, there in pieces:
        for step in range(1, steps + 1):
            t = step / steps
            u = 1.0 - t
            points.append(u**3 * here + 3 * u * u * t * leave + 3 * u * t * t * arrive + t**3 * there)
        here = there
    return np.array(points)


def number(value: float) -> str:
    text = f"{value:.2f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def path(curves: list[Curve], left: float, top: float) -> str:
    """The outlines as one SVG path. Every number stands alone, so the text holds no run of
    digits and dots that reads as anything else."""
    commands = []
    for start, pieces in curves:
        commands.append(f"M{number(start[0] - left)} {number(start[1] - top)}")
        for leave, arrive, there in pieces:
            numbers = [leave[0] - left, leave[1] - top, arrive[0] - left, arrive[1] - top]
            numbers += [there[0] - left, there[1] - top]
            commands.append("C" + " ".join(number(value) for value in numbers))
        commands.append("Z")
    return "".join(commands)


# ---------------------------------------------------------------------------------------------
# Color


def rgb(color: str) -> np.ndarray:
    return np.array([int(color[index : index + 2], 16) for index in (1, 3, 5)], dtype=np.float64) / 255.0


def linear(srgb: np.ndarray) -> np.ndarray:
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def encoded(light: np.ndarray) -> np.ndarray:
    light = np.clip(light, 0.0, 1.0)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * light ** (1 / 2.4) - 0.055)


TO_LMS = np.array(
    [
        [0.4122214708, 0.5363325363, 0.0514459929],
        [0.2119034982, 0.6806995451, 0.1073969566],
        [0.0883024619, 0.2817188376, 0.6299787005],
    ]
)
TO_LAB = np.array(
    [
        [0.2104542553, 0.7936177850, -0.0040720468],
        [1.9779984951, -2.4285922050, 0.4505937099],
        [0.0259040371, 0.7827717662, -0.8086757660],
    ]
)


def oklab(srgb: np.ndarray) -> np.ndarray:
    return np.cbrt(linear(srgb) @ TO_LMS.T) @ TO_LAB.T


def from_oklab(lab: np.ndarray) -> np.ndarray:
    lms = (lab @ np.linalg.inv(TO_LAB).T) ** 3
    return encoded(lms @ np.linalg.inv(TO_LMS).T)


def sunrise(side: int) -> np.ndarray:
    """The Sunrise light over a square of `side` pixels, as sRGB values from 0 to 1."""
    angle = math.radians(SUNRISE_ANGLE)
    along = (math.sin(angle), -math.cos(angle))
    length = side * (abs(along[0]) + abs(along[1]))
    rows, columns = np.mgrid[0:side, 0:side] + 0.5
    place = ((columns - side / 2) * along[0] + (rows - side / 2) * along[1]) / length + 0.5
    places = [stop for stop, _ in SUNRISE_STOPS]
    colors = np.array([oklab(rgb(color)) for _, color in SUNRISE_STOPS])
    lab = np.stack([np.interp(place, places, colors[:, channel]) for channel in range(3)], axis=-1)
    return from_oklab(lab)


# ---------------------------------------------------------------------------------------------
# The icon


def tile(side: int) -> np.ndarray:
    """Which pixels of a square lie inside the tile's continuous corners."""
    radius = CORNER_RADIUS * CORNER_SCALE * side
    rows, columns = np.mgrid[0:side, 0:side] + 0.5
    across = np.maximum(np.maximum(radius - columns, columns - (side - radius)), 0.0) / radius
    down = np.maximum(np.maximum(radius - rows, rows - (side - radius)), 0.0) / radius
    return across**CORNER_EXPONENT + down**CORNER_EXPONENT <= 1.0


def filled(curves: list[Curve], side: int, scale: float, shift: np.ndarray) -> np.ndarray:
    polygons = [np.round((flatten(curve) * scale + shift) * 16).astype(np.int32) for curve in curves]
    picture = np.zeros((side, side), np.uint8)
    cv2.fillPoly(picture, polygons, 1, lineType=cv2.LINE_8, shift=4)
    return picture.astype(bool)


def icon(size: int, body: list[Curve], patches: list[Curve], weight: np.ndarray) -> Image.Image:
    """The icon at one size: the tile in the Sunrise light with the orca on it.

    `weight` is the middle of the orca's dark area. It does not sit at the middle of the box
    around the orca, so the orca is set halfway between the two.
    """
    oversample = max(4, 1024 // size)
    side = size * oversample
    left, top, right, bottom = bounds(body)
    scale = span(size) * side / max(right - left, bottom - top)
    middle = np.array([(left + right) / 2, (top + bottom) / 2])
    anchor = middle + (weight - middle) * 0.5
    shift = np.array([side / 2, side / 2]) - anchor * scale

    color = sunrise(side)
    color[filled(patches, side, scale, shift)] = rgb(PATCH)
    color[filled(body, side, scale, shift)] = rgb(BODY)
    inside = tile(side).astype(np.float64)

    # Average in light, not in encoded values, and weight each pixel by how much of it is tile.
    light = linear(color) * inside[..., None]
    small_light = cv2.resize(light, (size, size), interpolation=cv2.INTER_AREA)
    small_alpha = cv2.resize(inside, (size, size), interpolation=cv2.INTER_AREA)
    with np.errstate(invalid="ignore", divide="ignore"):
        small = encoded(np.where(small_alpha[..., None] > 0, small_light / small_alpha[..., None], 0.0))
    pixels = np.dstack([small, small_alpha])
    return Image.fromarray(np.round(pixels * 255).astype(np.uint8), "RGBA")


def layer(picture: Image.Image) -> bytes:
    """One picture as an icon file stores it: the largest as PNG, the rest as plain bitmaps."""
    size = picture.width
    if size >= 256:
        buffer = io.BytesIO()
        picture.save(buffer, format="PNG", optimize=True)
        return buffer.getvalue()
    rows = np.asarray(picture)[::-1, :, [2, 1, 0, 3]]  # bottom row first, blue first
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    mask_row = b"\x00" * (((size + 31) // 32) * 4)
    return header + rows.tobytes() + mask_row * size


def write_icon(pictures: list[Image.Image]) -> None:
    layers = [(picture.width, layer(picture)) for picture in pictures]
    offset = 6 + 16 * len(layers)
    directory = struct.pack("<HHH", 0, 1, len(layers))
    for size, data in layers:
        edge = 0 if size >= 256 else size
        directory += struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    ICON.write_bytes(directory + b"".join(data for _, data in layers))


def sheet(pictures: list[Image.Image], folder: Path) -> None:
    """Every size on a light and on a dark ground, each at its own size."""
    gap = 24
    width = sum(picture.width for picture in pictures) + gap * (len(pictures) + 1)
    page = Image.new("RGB", (width, 2 * (256 + 2 * gap)), "#f3f3f3")
    page.paste(Image.new("RGB", (width, 256 + 2 * gap), "#1f1f1f"), (0, 256 + 2 * gap))
    for band in (0, 1):
        x = gap
        base = band * (256 + 2 * gap) + gap
        for picture in pictures:
            page.paste(picture, (x, base + 256 - picture.height), picture)
            x += picture.width + gap
    page.save(folder / "icon-sheet.png")


def main() -> None:
    body_mask, patch_mask = parts()
    body, patches = outlines(body_mask), outlines(patch_mask)
    rows, columns = np.nonzero(body_mask)
    weight = np.array([columns.mean(), rows.mean()]) / UP

    left, top, right, bottom = bounds(body)
    width, height = number(right - left), number(bottom - top)
    MARK.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}">'
        f'<path fill-rule="evenodd" d="{path(body, left, top)}"/></svg>\n',
        encoding="utf-8",
        newline="\n",
    )

    pictures = [icon(size, body, patches, weight) for size in SIZES]
    write_icon(pictures)
    print(f"mark {width} by {height}, {sum(len(pieces) for _, pieces in body)} curves in {len(body)} outlines")
    print(f"white parts: {len(patches)} outlines")
    print(f"icon sizes {SIZES}, {ICON.stat().st_size} bytes")

    if len(sys.argv) > 1:
        folder = Path(sys.argv[1])
        folder.mkdir(parents=True, exist_ok=True)
        for picture in pictures:
            picture.save(folder / f"icon-{picture.width}.png")
        sheet(pictures, folder)
        icon(1024, body, patches, weight).save(folder / "icon-1024.png")
        check = np.full((*body_mask.shape, 3), 255, np.uint8)
        check[patch_mask] = (255, 120, 90)
        check[body_mask] = (30, 30, 30)
        Image.fromarray(check).resize((check.shape[1] // 2, check.shape[0] // 2), Image.LANCZOS).save(
            folder / "parts.png"
        )


if __name__ == "__main__":
    main()
