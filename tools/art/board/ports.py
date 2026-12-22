"""The port signs: the traded goods on soft rays in a cream frame, and the sign's model."""

import math
from dataclasses import dataclass
from typing import Callable

import numpy as np
from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from markers import Marker, View, dome, text
from shapes import Part, ball, fbm, grid, joined, lumpy_ball, mix, rgb, smoothstep, triangles

# The sign is as wide as 1, so the game scales it to its width.
SIGN_HEIGHT = 0.72
SIGN_THICKNESS = 0.07
SIGN_CORNER = 0.10
FRAME = 0.045
# Where the goods lie and the rays start.
GOODS_X = 0.235
# Squeezes the digits, so the colon keeps clear of them at board size.
NARROW = (0.80, 1.0, 1.0)
# The goods are shaded from the top left, which keeps their shapes clear at board size.
LIGHT = np.array([-0.45, 0.70, 0.55])

CREAM = rgb("#f6e9bd")
LETTER = rgb("#fffaf0")
DARK = rgb("#1d1613")


@dataclass
class Port:
    name: str
    rate: str
    bright: np.ndarray
    deep: np.ndarray
    goods: Callable


def port(sign):
    def fill(stage):
        stage.add(sign_board(sign))
        stage.add(*rate_letters(sign.rate))
        stage.add(*[part.placed((GOODS_X, 0.0, 0.03)) for part in sign.goods()])

    return Marker(View(width=1.0, aspect=1.0 / SIGN_HEIGHT, pixels=768), fill)


def sign_board(sign):
    """A cream frame like the cards' around rays in the resource's colours."""
    x, y, faces = grid(-0.52, 0.52, 900, 900)
    inset_x = np.abs(x) - (0.5 - SIGN_CORNER)
    inset_y = np.abs(y) - (SIGN_HEIGHT / 2 - SIGN_CORNER)
    outside = np.hypot(np.maximum(inset_x, 0), np.maximum(inset_y, 0))
    edge = SIGN_CORNER - outside - np.minimum(np.maximum(inset_x, inset_y), 0)
    frame = 1.0 - smoothstep(FRAME - 0.004, FRAME + 0.004, edge)
    angle = np.arctan2(y, x - GOODS_X)
    ray = smoothstep(-0.12, 0.12, np.sin(angle * 7.0))
    paint = mix(sign.deep, sign.bright, ray) * (1.0 + 0.10 * fbm(x, y, 41, 14.0))[:, None]
    colour = mix(paint, CREAM, frame)
    height = 0.022 + 0.018 * frame - 0.014 * (1.0 - smoothstep(0.0, 0.012, edge))
    return Part.new(np.column_stack([x, y, height]), faces, colour, 0.65)


def rate_letters(rate):
    """The rate as raised letters on a thin dark edge."""
    many, one = rate.split(":")
    parts = []
    for letter, x in ((many, -0.350), (one, -0.085)):
        parts.append(text(letter, 0.305, DARK, 0.024, 0.002, 0.004).placed((x, 0.0, 0.026), scale=NARROW))
        parts.append(text(letter, 0.285, LETTER, 0.0, 0.010, 0.008).placed((x, 0.0, 0.040), scale=NARROW))
    for y in (-0.068, 0.068):
        parts.append(dome(0.041, 0.010, DARK).placed((-0.215, y, 0.024)))
        parts.append(dome(0.032, 0.030, LETTER).placed((-0.215, y, 0.040)))
    return parts


# Shared shapes --------------------------------------------------------------------------


def slab(outline, low, high, bevel, colour, roughness=0.7):
    """An outline extruded from `low` to `high` with a bevelled top edge."""
    outline = np.asarray(outline, float)
    ahead = np.roll(outline, -1, axis=0) - outline
    normal = np.column_stack([ahead[:, 1], -ahead[:, 0]])
    normal /= np.linalg.norm(normal, axis=1, keepdims=True).clip(1e-9)
    inward = -(normal + np.roll(normal, 1, axis=0))
    inward /= np.linalg.norm(inward, axis=1, keepdims=True).clip(1e-9)
    levels = [(low, 0.0), (high - bevel, 0.0), (high - bevel * 0.3, bevel * 0.3), (high, bevel)]
    count = len(outline)
    points = np.concatenate(
        [np.column_stack([outline + inward * inset, np.full(count, z)]) for z, inset in levels]
    )
    side, after = np.arange(count), (np.arange(count) + 1) % count
    quads = np.concatenate(
        [np.column_stack([side, after, after + count, side + count]) + ring * count for ring in range(3)]
    )
    top = tessellate_polygon([[Vector((*point, 0.0)) for point in outline]])
    faces = np.concatenate([triangles(quads), np.array(top) + 3 * count])
    return Part.new(points, faces, colour, roughness, smooth=False)


def rounded_rectangle(width, height, radius, steps=6):
    points = []
    for quarter, (sx, sy) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        for step in range(steps + 1):
            angle = (quarter + step / steps) * math.pi / 2
            points.append(
                (
                    sx * (width / 2 - radius) + radius * math.cos(angle),
                    sy * (height / 2 - radius) + radius * math.sin(angle),
                )
            )
    return points


def limb(path, radius, colour):
    """A round limb through the points of `path`."""
    points, faces = ball(2)
    bead = Part.new(points, faces, colour, 0.6)
    path = [np.array(point, float) for point in path]
    beads = []
    for start, end in zip(path[:-1], path[1:]):
        for share in np.linspace(0.0, 1.0, max(2, round(np.linalg.norm(end - start) / radius * 4))):
            beads.append(bead.placed(start + (end - start) * share, scale=radius))
    return joined(beads)


def lit(part, contrast=0.42):
    """The part with its colour shaded by how far each vertex faces the light."""
    corners = part.points[part.faces]
    across = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    normal = np.zeros_like(part.points)
    for corner in range(3):
        np.add.at(normal, part.faces[:, corner], across)
    normal /= np.linalg.norm(normal, axis=1, keepdims=True).clip(1e-12)
    shade = 0.80 + contrast * (normal @ (LIGHT / np.linalg.norm(LIGHT)))
    return part.placed((0, 0, 0), tint=shade[:, None])


def faceted(part):
    """The part with corners of its own for each face, so `lit` gives every face one tone."""
    points = part.points[part.faces].reshape(-1, 3)
    faces = np.arange(len(points)).reshape(-1, 3)
    colour = part.colour[part.faces].reshape(-1, 3)
    return Part(points, faces, colour, part.roughness[part.faces].reshape(-1), smooth=False)


def circle(radius, at=(0.0, 0.0), sides=40):
    turns = np.arange(sides) * math.tau / sides
    return np.column_stack([np.cos(turns), np.sin(turns)]) * radius + np.asarray(at)


# Goods ----------------------------------------------------------------------------------


def logs():
    """Three logs in a pile, seen from their sawn ends."""
    parts = []
    radius, reach = 0.080, np.array([0.092, 0.075, -0.030])
    for x, y, z in ((-0.125, -0.110, 0.0), (0.043, -0.110, 0.045), (-0.041, 0.030, 0.090)):
        end = np.array([x, y, z])
        parts.append(lit(limb([end + reach, end], radius, rgb("#7a4a2a"))))
        rings = [(1.0, "#5d3820"), (0.86, "#eec27c"), (0.56, "#b97f42"), (0.46, "#eec27c"), (0.20, "#b97f42")]
        for step, (share, code) in enumerate(rings):
            top = z + radius + 0.004 * (step + 1)
            parts.append(slab(circle(radius * share, (x, y)), z, top, 0.002, rgb(code), 0.8))
    return parts


def sheaf():
    """A sheaf of wheat with a red tie."""
    parts = []
    straw = rgb("#d99a26")
    for index in range(11):
        lean = (index - 5) / 5
        rise = 0.020 + 0.014 * ((index * 2) % 5)
        foot = (lean * 0.085, -0.265, rise)
        waist = (lean * 0.034, -0.110, rise)
        neck = (lean * 0.112, 0.065 - 0.030 * abs(lean), rise)
        parts.append(lit(limb([foot, waist, neck], 0.011, straw * (0.80 + 0.06 * (index % 4)))))
        parts += [part.placed(neck, lean * -0.36) for part in ear()]
    tie = [(-0.052, -0.106, 0.070), (0.0, -0.116, 0.088), (0.052, -0.106, 0.070)]
    parts.append(lit(limb(tie, 0.018, rgb("#c23a2b"))))
    return parts


def ear():
    points, faces = ball(3)
    grain = Part.new(points, faces, rgb("#f6bb3a"), 0.6)
    parts = []
    for step in range(5):
        for side in (-1, 1):
            at = (side * 0.018, step * 0.033, 0.0)
            parts.append(lit(grain.placed(at, side * -0.45, (0.017, 0.030, 0.018), tint=0.90 + 0.04 * step)))
    parts.append(lit(grain.placed((0, 0.172, 0.0), scale=(0.015, 0.030, 0.016))))
    return parts


def sheep():
    """A woolly sheep from the side."""
    rng = np.random.default_rng(5)
    dark, wool = rgb("#40332f"), rgb("#fbf6ea")
    parts = []
    for x in (-0.115, -0.050, 0.030, 0.085):
        parts.append(lit(limb([(x, -0.100, 0.0), (x, -0.215, 0.0)], 0.020, dark)))
    for index in range(46):
        out, angle = math.sqrt((index + 0.5) / 46), index * 2.39996
        at = (
            math.cos(angle) * out * 0.150 - 0.020,
            math.sin(angle) * out * 0.115,
            0.020 + 0.060 * math.sqrt(1 - out * out),
        )
        points, faces = lumpy_ball(rng, 3, 0.12, 1.6)
        parts.append(lit(Part.new(points, faces, wool, 0.9).placed(at, scale=0.046)))
    head = (0.150, 0.050, 0.100)
    parts.append(lit(dome(1.0, 1.0, dark).placed(head, 0.35, (0.046, 0.066, 0.040))))
    parts.append(lit(dome(1.0, 1.0, dark).placed((0.098, 0.082, 0.120), 0.45, (0.038, 0.016, 0.014))))
    for x, y in ((0.108, 0.098), (0.138, 0.110), (0.120, 0.120)):
        points, faces = lumpy_ball(rng, 3, 0.12, 1.6)
        parts.append(lit(Part.new(points, faces, wool, 0.9).placed((x, y, 0.110), scale=0.028)))
    parts.append(dome(0.011, 0.008, LETTER).placed((0.156, 0.064, 0.139)))
    parts.append(dome(0.006, 0.005, DARK).placed((0.158, 0.063, 0.146)))
    return parts


def bricks():
    """Six bricks in a stack."""
    parts = []
    order = 0
    for row in range(3):
        for column in range(3 - row):
            x = (column - (2 - row) / 2) * 0.138 - 0.014
            tone = (1.0, 0.90, 1.07, 0.95)[(row * 2 + column) % 4]
            parts += brick(x, -0.105 + row * 0.090, 0.008 * order, rgb("#d2492f") * tone)
            order += 1
    return parts


def brick(x, y, z, colour):
    """A brick with its front to the viewer, and its top and right side in slanted view."""
    width, height, slant = 0.128, 0.080, 0.028
    left, right, low, high = x - width / 2, x + width / 2, y - height / 2, y + height / 2
    top = [(left, high), (right, high), (right + slant, high + slant), (left + slant, high + slant)]
    side = [(right, low), (right + slant, low + slant), (right + slant, high + slant), (right, high)]
    front = np.array(rounded_rectangle(width, height, 0.008, 3)) + (x, y)
    return [
        slab(top, -0.01, 0.020 + z, 0.003, np.clip(colour * 1.45, 0, 1), 0.85),
        slab(side, -0.01, 0.020 + z, 0.003, colour * 0.45, 0.85),
        slab(front, -0.01, 0.034 + z, 0.007, colour, 0.85),
    ]


def rocks():
    """A heap of grey boulders."""
    rng = np.random.default_rng(23)
    parts = []
    heap = (
        (-0.095, -0.085, 0.020, 0.108),
        (0.100, -0.070, 0.010, 0.100),
        (0.000, 0.060, 0.010, 0.118),
        (0.020, -0.130, 0.080, 0.092),
    )
    for x, y, z, size in heap:
        points, faces = lumpy_ball(rng, 2, 0.45, 1.1)
        stone = Part.new(points, faces, rgb("#aab4bf"), 0.85)
        placed = stone.placed((x, y, z), rng.uniform(0, 6), (size * 1.1, size, size * 0.8))
        parts.append(lit(faceted(placed), 0.75))
    return parts


def anything():
    """A question mark, for any goods."""
    return [
        text("?", 0.430, DARK, 0.035, 0.002, 0.004),
        text("?", 0.400, rgb("#ffcf4a"), 0.010, 0.014, 0.010).placed((0, 0, 0.014)),
    ]


PORTS = (
    Port("any", "3:1", rgb("#2f918e"), rgb("#27807d"), anything),
    Port("wood", "2:1", rgb("#3a7a50"), rgb("#306a44"), logs),
    Port("wheat", "2:1", rgb("#9a5f1a"), rgb("#875114"), sheaf),
    Port("sheep", "2:1", rgb("#76ab35"), rgb("#68992b"), sheep),
    Port("brick", "2:1", rgb("#5a4a45"), rgb("#4d3f3b"), bricks),
    Port("stone", "2:1", rgb("#4d6980"), rgb("#425b71"), rocks),
)


# The sign's model -----------------------------------------------------------------------


def write_port_model(path):
    """The sign as a slab with rounded corners, its picture laid over the top and its edges."""
    outline = rounded_rectangle(1.0, SIGN_HEIGHT, SIGN_CORNER, steps=5)
    count = len(outline)
    lines = ["# Written by tools/art/board/render.py", "o Port sign"]

    def ring(inset, y):
        for x, z in outline:
            lines.append(f"v {x * (1 - inset):.6f} {y:.6f} {-z * (1 - inset):.6f}")

    bevel = 0.012
    ring(0.0, 0.0)
    ring(0.0, SIGN_THICKNESS - bevel)
    ring(bevel, SIGN_THICKNESS)
    for inset in (0.03, 0.01, bevel):
        for x, z in outline:
            u, v = 0.5 + x * (1 - inset), 0.5 - z * (1 - inset) / SIGN_HEIGHT
            lines.append(f"vt {u:.6f} {v:.6f}")
    lines.append("vn 0 1 0")
    for x, z in rounded_rectangle(2.0, 2.0, 1.0, steps=5):
        lines.append(f"vn {x:.6f} 0 {-z:.6f}")

    def corner(level, index, normal):
        at = level * count + index % count + 1
        return f"{at}/{at}/{normal}"

    for level in range(2):
        for index in range(count):
            after = (index + 1) % count
            low, next_low = corner(level, index, index + 2), corner(level, after, after + 2)
            high, next_high = corner(level + 1, index, index + 2), corner(level + 1, after, after + 2)
            lines.append(f"f {low} {next_low} {next_high}")
            lines.append(f"f {low} {next_high} {high}")
    for index in range(1, count - 1):
        lines.append(f"f {corner(2, 0, 1)} {corner(2, index, 1)} {corner(2, index + 1, 1)}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", newline="\n")
