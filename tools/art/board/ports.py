"""The port signs: a silly character for each resource on a sunburst, and the sign's model."""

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
# Where the character stands and the sunburst starts.
CHARACTER_X = 0.235
# Squeezes the digits, so the colon keeps clear of them at board size.
NARROW = (0.80, 1.0, 1.0)

CREAM = rgb("#f6e9bd")
STICKER = rgb("#fffaf0")
DARK = rgb("#1d1613")
WHITE = rgb("#ffffff")
RED = rgb("#d3201c")


@dataclass
class Port:
    name: str
    rate: str
    bright: np.ndarray
    deep: np.ndarray
    character: Callable


def port(sign):
    def fill(stage):
        stage.add(sign_board(sign))
        stage.add(*rate_letters(sign.rate))
        stage.add(*[part.placed((CHARACTER_X, 0.0, 0.03)) for part in sign.character()])

    return Marker(View(width=1.0, aspect=1.0 / SIGN_HEIGHT, pixels=768), fill)


def sign_board(sign):
    """A cream frame like the cards' around rays in the resource's colours."""
    x, y, faces = grid(-0.52, 0.52, 900, 900)
    inset_x = np.abs(x) - (0.5 - SIGN_CORNER)
    inset_y = np.abs(y) - (SIGN_HEIGHT / 2 - SIGN_CORNER)
    outside = np.hypot(np.maximum(inset_x, 0), np.maximum(inset_y, 0))
    edge = SIGN_CORNER - outside - np.minimum(np.maximum(inset_x, inset_y), 0)
    frame = 1.0 - smoothstep(FRAME - 0.004, FRAME + 0.004, edge)
    angle = np.arctan2(y, x - CHARACTER_X)
    ray = smoothstep(-0.12, 0.12, np.sin(angle * 9.0))
    paint = mix(sign.deep, sign.bright, ray) * (1.0 + 0.10 * fbm(x, y, 41, 14.0))[:, None]
    colour = mix(paint, CREAM, frame)
    height = 0.022 + 0.018 * frame - 0.014 * (1.0 - smoothstep(0.0, 0.012, edge))
    return Part.new(np.column_stack([x, y, height]), faces, colour, 0.65)


def rate_letters(rate):
    """The rate in fat letters that do not stand straight."""
    many, one = rate.split(":")
    places = [(many, -0.360, 0.008, 0.07, 0.29), (one, -0.078, -0.006, -0.05, 0.29)]
    parts = []
    for letter, x, y, turn, height in places:
        parts.append(text(letter, height + 0.040, DARK, 0.045, 0.002, 0.004).placed((x, y, 0.026), turn, NARROW))
        parts.append(text(letter, height, STICKER, 0.012, 0.010, 0.008).placed((x, y, 0.040), turn, NARROW))
    for y in (-0.068, 0.068):
        parts.append(dome(0.045, 0.010, DARK).placed((-0.218, y, 0.024)))
        parts.append(dome(0.033, 0.030, STICKER).placed((-0.218, y, 0.040)))
    return parts


# Character parts ------------------------------------------------------------------------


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


def googly_eye(at, radius, look):
    """A craft eye: a dark rim, a white cap and a pupil gone astray towards `look`."""
    x, y, z = at
    drift = radius * 0.42
    pupil = (x + math.cos(look) * drift, y + math.sin(look) * drift, z + radius * 0.62)
    return [
        dome(radius * 1.16, radius * 0.45, DARK).placed(at),
        dome(radius, radius * 0.85, WHITE, 0.25).placed(at),
        dome(radius * 0.50, radius * 0.42, DARK, 0.2).placed(pupil),
    ]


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


def cutout(outline, low, high, bevel, colour, border=0.016):
    """A flat shape on a pale paper border, as if cut out with scissors."""
    outline = np.asarray(outline, float)
    return [slab(grown(outline, border), -0.01, 0.006, 0.002, STICKER), slab(outline, low, high, bevel, colour)]


def grown(outline, border):
    """The outline moved outwards by `border`, with its corners cut short."""
    ahead = np.roll(outline, -1, axis=0) - outline
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True).clip(1e-9)
    out = np.column_stack([ahead[:, 1], -ahead[:, 0]])
    corner = out + np.roll(out, 1, axis=0)
    corner /= (corner * out).sum(axis=1, keepdims=True).clip(0.45)
    return outline + corner * border


def smile(centre, width, drop, thickness, colour, rise):
    x, y = centre
    shares = np.linspace(-1.0, 1.0, 13)
    return limb([(x + s * width / 2, y - drop * (1.0 - s * s), rise) for s in shares], thickness, colour)


# Characters -----------------------------------------------------------------------------


def pine():
    """A startled fir with a moustache."""
    bark = rgb("#8a5530")
    trunk = [(-0.034, -0.265), (0.034, -0.265), (0.034, -0.16), (-0.034, -0.16)]
    parts = cutout(trunk, -0.01, 0.014, 0.006, bark)
    tiers = [
        (0.190, -0.185, 0.030, "#2f9e44"),
        (0.158, -0.070, 0.140, "#40b556"),
        (0.118, 0.055, 0.268, "#58cb68"),
    ]
    for index, (half, low, high, code) in enumerate(tiers):
        sag = 0.030
        outline = [
            (-half, low), (-half * 0.62, low - sag), (-half * 0.30, low - sag * 0.2), (0.0, low - sag),
            (half * 0.30, low - sag * 0.2), (half * 0.62, low - sag), (half, low), (0.012, high), (-0.012, high),
        ]
        border, shape = cutout(outline, -0.01, 0.016 + 0.012 * index, 0.007, rgb(code))
        parts += [border, shape]
    parts += googly_eye((-0.058, 0.045, 0.040), 0.054, 2.3)
    parts += googly_eye((0.060, 0.060, 0.040), 0.042, -0.6)
    for side in (-1, 1):
        path = [
            (side * 0.006, -0.040, 0.050),
            (side * 0.050, -0.064, 0.050),
            (side * 0.092, -0.040, 0.046),
            (side * 0.106, -0.012, 0.044),
        ]
        parts.append(limb(path, 0.017, bark * 0.8))
    return parts


def wheat():
    """A sheaf that lifts, with two proud arms."""
    skin, straw = rgb("#f2b48a"), rgb("#ffd84a")
    parts = []
    for side in (-1, 1):
        arm = [(side * 0.055, -0.075, 0.014), (side * 0.165, -0.085, 0.022), (side * 0.185, 0.045, 0.026)]
        parts.append(limb([(x, y, 0.0) for x, y, _ in arm], 0.050, STICKER).placed((0, 0, 0), scale=(1, 1, 0.25)))
        parts.append(limb(arm, 0.032, skin))
        parts.append(dome(0.050, 0.050, skin).placed((side * 0.118, -0.062, 0.016)))
        parts.append(dome(0.044, 0.046, skin).placed((side * 0.183, 0.062, 0.026)))
    bundle = [(-0.062, -0.255), (0.062, -0.255), (0.040, -0.150), (0.088, 0.045), (-0.088, 0.045), (-0.040, -0.150)]
    parts += cutout(bundle, -0.01, 0.026, 0.010, straw * 0.86)
    for index, lean in enumerate((-0.62, 0.62, -0.31, 0.31, 0.0)):
        root = np.array([0.045 * lean, 0.02, 0.0])
        parts += [part.placed(root, -lean) for part in ear(straw, 0.012 + 0.004 * index)]
    parts.append(limb([(-0.052, -0.150, 0.026), (0.0, -0.160, 0.034), (0.052, -0.150, 0.026)], 0.017, RED))
    parts += googly_eye((-0.046, -0.030, 0.045), 0.047, 0.4)
    parts += googly_eye((0.048, -0.038, 0.045), 0.040, 2.9)
    parts.append(smile((0.0, -0.092), 0.070, 0.018, 0.009, DARK, 0.032))
    return parts


def ear(colour, rise):
    """A plump ear pointing up, with whiskers."""
    points, faces = ball(3)
    border = Part.new(points, faces, STICKER, 0.7)
    grain = Part.new(points, faces, colour, 0.6)
    parts = [border.placed((0, 0.135, -0.004), scale=(0.056, 0.128, 0.006))]
    for step in range(5):
        for side in (-1, 1):
            tint = 0.88 + 0.05 * step
            at = (side * 0.021, 0.055 + step * 0.036, rise)
            parts.append(grain.placed(at, side * -0.45, (0.017, 0.031, 0.016), tint=tint))
    parts.append(grain.placed((0, 0.242, rise), scale=(0.015, 0.030, 0.015)))
    return parts


def sheep():
    """A sheep with nothing on its mind and its tongue out."""
    rng = np.random.default_rng(5)
    parts = []
    points, faces = ball(3)
    for index in range(17):
        angle = index * math.tau / 17
        at = (math.cos(angle) * 0.172, math.sin(angle) * 0.168 + 0.010, 0.0)
        parts.append(Part.new(points, faces, rgb("#2c5b16"), 0.8).placed(at, scale=(0.072, 0.072, 0.008)))
    for index in range(64):
        out, angle = math.sqrt((index + 0.5) / 64), index * 2.39996
        lump, triangles = lumpy_ball(rng, 3, 0.22, 2.0)
        at = (math.cos(angle) * out * 0.178, math.sin(angle) * out * 0.172 + 0.010, 0.012 + 0.030 * (1 - out))
        parts.append(Part.new(lump, triangles, STICKER * rng.uniform(0.90, 1.0), 0.9).placed(at, scale=0.052))
    face, blush = rgb("#4a3b36"), rgb("#f58aa0")
    for side in (-1, 1):
        parts.append(dome(1.0, 1.0, face).placed((side * 0.142, 0.030, 0.060), side * -0.45, (0.064, 0.028, 0.016)))
        parts.append(dome(1.0, 1.0, blush).placed((side * 0.142, 0.028, 0.070), side * -0.45, (0.040, 0.014, 0.012)))
    parts.append(dome(1.0, 1.0, face).placed((0.0, -0.045, 0.060), scale=(0.108, 0.138, 0.030)))
    parts.append(dome(1.0, 1.0, blush).placed((0.034, -0.176, 0.078), 0.25, (0.030, 0.052, 0.014)))
    parts.append(smile((0.0, -0.120), 0.110, 0.020, 0.008, DARK, 0.088))
    parts += googly_eye((-0.050, 0.005, 0.080), 0.056, 0.1)
    parts += googly_eye((0.054, 0.012, 0.080), 0.050, 3.0)
    for index in range(6):
        lump, triangles = lumpy_ball(rng, 3, 0.25, 2.0)
        at = (-0.055 + index * 0.022, 0.098 + 0.018 * math.sin(index * 1.7), 0.090)
        parts.append(Part.new(lump, triangles, STICKER, 0.9).placed(at, scale=0.032))
    return parts


def brick():
    """Bricks in a very bad mood."""
    parts = [slab(rounded_rectangle(0.430, 0.400, 0.03), -0.01, 0.006, 0.002, STICKER)]
    codes = ("#e0603a", "#d4512e", "#ec7148", "#d85a36", "#e56a40")
    courses = [(-0.138, 0.0), (-0.046, 0.5), (0.046, 0.0), (0.138, 0.5)]
    count = 0
    for y, shift in courses:
        edges = [-0.2, 0.0, 0.2] if shift == 0.0 else [-0.2, -0.1, 0.1, 0.2]
        for left, right in zip(edges[:-1], edges[1:]):
            outline = rounded_rectangle(right - left - 0.012, 0.080, 0.010, 3) + np.array([(left + right) / 2, y])
            parts.append(slab(outline, -0.01, 0.022, 0.007, rgb(codes[count % 5]), 0.85))
            count += 1
    parts += googly_eye((-0.078, 0.040, 0.026), 0.062, -0.7)
    parts += googly_eye((0.080, 0.040, 0.026), 0.062, -2.4)
    brow = [(-0.160, 0.142, 0.058), (-0.030, 0.082, 0.066), (0.030, 0.082, 0.066), (0.160, 0.142, 0.058)]
    parts.append(limb(brow, 0.021, DARK))
    mouth = rounded_rectangle(0.210, 0.082, 0.022) + np.array([0.0, -0.112])
    parts.append(slab(mouth, -0.01, 0.030, 0.004, DARK))
    for index in range(4):
        x = -0.069 + index * 0.046
        tone = rgb("#f2b41c") if index == 2 else WHITE
        for y in (-0.095, -0.129):
            tooth = rounded_rectangle(0.040, 0.029, 0.006, 3) + np.array([x, y])
            parts.append(slab(tooth, 0.0, 0.040, 0.004, tone, 0.3))
    return parts


def stone():
    """A sleepy boulder in a cap that is too small for it."""
    rng = np.random.default_rng(11)
    corners = np.sort(rng.uniform(0, math.tau, 5) * 0.12 + np.arange(5) * math.tau / 5)
    angles = np.sort(np.concatenate([corners, corners + 0.62]))
    outline = np.column_stack([np.cos(angles) * 0.205, np.sin(angles) * 0.178 - 0.045])
    parts = [slab(grown(outline, 0.018), -0.01, 0.006, 0.002, STICKER)]
    rings = [(1.0, 0.0), (0.86, 0.030), (0.62, 0.044)]
    levels = [
        np.column_stack([(outline - (0, -0.045)) * scale + (0, -0.045), np.full(len(outline), z)])
        for scale, z in rings
    ]
    centre = np.array([0.0, -0.045, 0.048])
    corners, tones = [], []
    count = len(outline)
    for index in range(count):
        after = (index + 1) % count
        for low, high in zip(levels[:-1], levels[1:]):
            tone = rgb("#9aa3ad") * rng.uniform(0.72, 1.12)
            corners += [low[index], low[after], high[after], low[index], high[after], high[index]]
            tones += [tone] * 6
        corners += [levels[-1][index], levels[-1][after], centre]
        tones += [rgb("#a9b1ba") * rng.uniform(0.92, 1.06)] * 3
    faces = np.arange(len(corners)).reshape(-1, 3)
    parts.append(Part.new(np.array(corners), faces, np.array(tones), 0.85, smooth=False))
    for x, radius, look in ((-0.070, 0.055, -1.2), (0.072, 0.062, -1.9)):
        parts += googly_eye((x, -0.030, 0.050), radius, look)
        reach = radius * 1.15
        angles = np.linspace(0.0, math.pi, 14)
        lid = [(math.cos(a) * reach + x, math.sin(a) * reach - 0.022) for a in angles]
        parts.append(slab(lid, 0.04, 0.110, 0.006, rgb("#77808b")))
    parts.append(limb([(-0.045, -0.140, 0.052), (0.020, -0.146, 0.054), (0.070, -0.126, 0.052)], 0.011, DARK))
    cap = [(math.cos(a) * 0.118 - 0.01, math.sin(a) * 0.115 + 0.118) for a in np.linspace(0.0, math.pi, 22)]
    gold = rgb("#ffc62e")
    parts += [part.placed((0, 0, 0.055)) for part in cutout(cap, -0.01, 0.030, 0.012, gold, 0.012)]
    brim = rounded_rectangle(0.215, 0.040, 0.019) + np.array([0.075, 0.116])
    parts.append(slab(brim, 0.05, 0.100, 0.008, RED))
    parts.append(dome(0.016, 0.014, RED).placed((-0.01, 0.228, 0.080)))
    return parts


def anything():
    """A question mark with big shoes, as puzzled as everyone else."""
    yellow = rgb("#ffd23c")
    border = text("?", 0.440, STICKER, 0.085, 0.002, 0.003).placed((0, 0.030, 0.0))
    mark = text("?", 0.400, yellow, 0.050, 0.022, 0.012).placed((0, 0.030, 0.012))
    parts = [border, mark]
    for side in (-1, 1):
        parts.append(limb([(side * 0.014, -0.170, 0.012), (side * 0.040, -0.232, 0.014)], 0.012, DARK))
        shoe = dome(1.0, 1.0, RED).placed((side * 0.080, -0.246, 0.016), scale=(0.060, 0.030, 0.030))
        sole = dome(1.0, 1.0, STICKER).placed((side * 0.080, -0.250, 0.006), scale=(0.074, 0.042, 0.010))
        parts += [sole, shoe]
    parts += googly_eye((-0.068, 0.128, 0.044), 0.062, 1.2)
    parts += googly_eye((0.066, 0.140, 0.044), 0.048, -2.6)
    return parts


PORTS = (
    Port("any", "3:1", rgb("#8d5bd0"), rgb("#6b3bb0"), anything),
    Port("wood", "2:1", rgb("#2b7a4b"), rgb("#1c5c37"), pine),
    Port("wheat", "2:1", rgb("#f08a1d"), rgb("#d46c0c"), wheat),
    Port("sheep", "2:1", rgb("#a4d63a"), rgb("#7fb81f"), sheep),
    Port("brick", "2:1", rgb("#a8321f"), rgb("#7e2015"), brick),
    Port("stone", "2:1", rgb("#6fb0dc"), rgb("#4a8dc0"), stone),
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
