"""The number tokens and the port signs, and the port sign's model."""

import math
from dataclasses import dataclass
from typing import Callable

import bpy
import numpy as np
from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from shapes import (
    Part,
    ball,
    fbm,
    grid,
    joined,
    lathe,
    lumpy_ball,
    mix,
    rgb,
    smoothstep,
    triangles,
)

FONT = "Inter.woff2"
TOKEN_NUMBERS = (2, 3, 4, 5, 6, 8, 9, 10, 11, 12)
RED_NUMBERS = (6, 8)
# `assets/models/token.obj` maps the disc's radius to this much of the picture, about CENTER_V.
TOKEN_UV_SCALE = 0.33029
TOKEN_CENTER_V = 0.5031
INK = rgb("#33261d")
RED_INK = rgb("#c01a14")
IVORY = rgb("#f3ead6")

# The port sign: as wide as 1, so the game scales it to its width.
SIGN_HEIGHT = 0.68
SIGN_THICKNESS = 0.07
SIGN_CORNER = 0.09
SIGN_RIM = 0.044
# The least clear space left of the rate, between it and the medal, and right of the medal.
SIGN_CLEARANCE = 0.08
RATE_HEIGHT = 0.185
RATE_WEIGHT = 0.009
MEDAL_RADIUS = 0.232
MEDAL_SCALE = 0.7


@dataclass
class View:
    width: float
    aspect: float
    pixels: int
    center_x: float = 0.0
    center_y: float = 0.0


@dataclass
class Marker:
    view: View
    fill: Callable


# Shared parts ---------------------------------------------------------------------------


def text(content, height, color, weight=0.0, rise=0.02, bevel=0.008):
    """Raised lettering centerd on the origin, its digits `height` tall."""
    curve = bpy.data.curves.new("text", "FONT")
    fonts = bpy.utils.system_resource("DATAFILES", path="fonts")
    curve.font = bpy.data.fonts.load(f"{fonts}/{FONT}")
    curve.body = content
    curve.offset = weight
    curve.extrude = rise / height
    curve.bevel_depth = bevel / height
    curve.bevel_resolution = 2
    curve.resolution_u = 24
    thing = bpy.data.objects.new("text", curve)
    bpy.context.collection.objects.link(thing)
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    points = np.array([vertex.co[:] for vertex in mesh.vertices])
    faces = np.array([triangle.vertices[:] for triangle in mesh.loop_triangles])
    bpy.data.objects.remove(thing)
    low, high = points.min(axis=0), points.max(axis=0)
    points = (points - (low + high) / 2) * (height / (high[1] - low[1]))
    return Part.new(points, faces, color, 0.55, smooth=False)


def slab(outline, low, high, bevel, color, roughness=0.7):
    """An outline extruded from `low` to `high` with a beveled top edge."""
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
    return Part.new(points, faces, color, roughness, smooth=False)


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


def dome(radius, rise, color, roughness=0.55):
    points, faces = ball(4)
    return Part.new(points, faces, color, roughness).placed((0, 0, 0), scale=(radius, radius, rise))


# Number tokens --------------------------------------------------------------------------


def token(number):
    def fill(stage):
        ink = RED_INK if number in RED_NUMBERS else INK
        stage.add(token_disc(number))
        stage.add(text(str(number), 0.80, ink, 0.012, 0.012, 0.014).placed((0, 0.15, 0.030)))
        dots = 6 - abs(7 - number)
        for index in range(dots):
            x = (index - (dots - 1) / 2) * 0.18
            stage.add(dome(0.070, 0.035, ink).placed((x, -0.50, 0.022)))

    view = View(
        width=1.0 / TOKEN_UV_SCALE,
        aspect=1.0,
        pixels=512,
        center_y=(0.5 - TOKEN_CENTER_V) / TOKEN_UV_SCALE,
    )
    return Marker(view, fill)


def token_disc(number):
    """A turned ivory disc: a rounded rim, then a groove around a faintly dished face."""
    x, y, faces = grid(-1.6, 1.6, 620, 620)
    away = np.hypot(x, y)
    groove = np.exp(-(((away - 0.845) / 0.022) ** 2))
    height = 0.022 - 0.030 * groove
    height -= 0.05 * smoothstep(0.93, 1.0, away) * (away < 1.02)
    height += 0.006 * smoothstep(0.55, 0.84, away)
    height += 0.0022 * fbm(x, y, 100 + number, 9.0, 4)
    grain = fbm(x * 0.7, y * 6.0, 200 + number, 2.2, 4)
    color = mix(IVORY, rgb("#dfd0b0"), 0.35 * smoothstep(-0.1, 0.6, grain))
    color = mix(color, rgb("#b99b6b"), 0.65 * groove)
    return Part.new(np.column_stack([x, y, height]), faces, color, 0.6)


# Port signs -----------------------------------------------------------------------------


@dataclass
class Port:
    name: str
    rate: str
    field_color: np.ndarray
    symbol: Callable


def port(sign):
    def fill(stage):
        rate = rate_text(sign.rate)
        half = np.ptp(rate.points[:, 0]) / 2
        radius = MEDAL_RADIUS * MEDAL_SCALE
        inside = 0.5 - SIGN_RIM
        space = (2 * inside - 2 * half - 2 * radius) / 3
        if space < SIGN_CLEARANCE:
            raise ValueError(f"the {sign.name} sign has only {space:.3f} of clear space")
        stage.add(sign_board(), rate.placed((half + space - inside, 0.0, 0.030)))
        x = inside - space - radius
        stage.add(*[part.placed((x, 0.0, 0.018), scale=MEDAL_SCALE) for part in medal(sign.field_color)])
        stage.add(*[part.placed((x, 0.0, 0.038), scale=1.2 * MEDAL_SCALE) for part in sign.symbol()])

    return Marker(View(width=1.0, aspect=1.0 / SIGN_HEIGHT, pixels=640), fill)


def rate_text(content):
    """The rate, centered on the origin and made bolder by copies of it around a small circle.

    Blender's own bevel and offset leave dark nicks where the outlines of a digit overlap.
    """
    digits = text(content, RATE_HEIGHT - 2 * RATE_WEIGHT, INK, rise=0.012, bevel=0.0)
    copies = []
    for step in range(16):
        angle = step * math.tau / 16
        # Each copy is a little higher, so no two faces share a plane.
        at = (RATE_WEIGHT * math.cos(angle), RATE_WEIGHT * math.sin(angle), step * 1e-4)
        copies.append(digits.placed(at))
    return joined(copies)


def sign_board():
    """A pale plank panel inside a darker wooden rim."""
    x, y, faces = grid(-0.52, 0.52, 700, 700)
    inset_x = np.abs(x) - (0.5 - SIGN_CORNER)
    inset_y = np.abs(y) - (SIGN_HEIGHT / 2 - SIGN_CORNER)
    outside = np.hypot(np.maximum(inset_x, 0), np.maximum(inset_y, 0))
    edge = SIGN_CORNER - outside - np.minimum(np.maximum(inset_x, inset_y), 0)
    rim = 1.0 - smoothstep(SIGN_RIM - 0.010, SIGN_RIM, edge)
    seam = np.exp(-((((y + 0.0975) % 0.195 - 0.0975 + 0.0) / 0.0035) ** 2)) * (1.0 - rim)
    seam = np.where(np.abs(y) < 0.25, seam, 0.0)
    plank = np.floor((y + 0.4875) / 0.195)
    grain = fbm(x * 0.8 + plank * 3.1, y * 11.0, 301, 3.0, 4)
    face = mix(rgb("#ecdcb8"), rgb("#cfb583"), 0.8 * smoothstep(-0.15, 0.55, grain))
    wood = mix(rgb("#8a5a32"), rgb("#6a4124"), smoothstep(-0.3, 0.4, grain))
    color = mix(mix(face, wood, rim), rgb("#8d6d43"), 0.8 * seam)
    height = 0.022 + 0.020 * rim - 0.012 * seam + 0.0012 * grain
    height -= 0.016 * (1.0 - smoothstep(0.0, 0.012, edge))
    return Part.new(np.column_stack([x, y, height]), faces, color, 0.72)


def medal(color):
    sides = 96
    radii = [MEDAL_RADIUS, MEDAL_RADIUS, 0.226, 0.216, 0.210, 0.206]
    heights = [0.0, 0.028, 0.034, 0.034, 0.028, 0.016]
    points, faces = lathe(radii, heights, sides)
    rim = Part.new(points, faces, rgb("#f4e9cd"), 0.6)
    points, faces = lathe([0.208, 0.0001], [0.018, 0.018], sides)
    return [rim, Part.new(points, faces, color, 0.65)]


PALE = rgb("#fbf4e0")


def pine_symbol():
    tiers = [(0.115, -0.085, 0.015), (0.092, -0.030, 0.070), (0.066, 0.030, 0.125)]
    parts = [slab([(-0.018, -0.13), (0.018, -0.13), (0.018, -0.07), (-0.018, -0.07)], -0.02, 0.004, 0.003, PALE)]
    for index, (half, low, high) in enumerate(tiers):
        outline = [(-half, low), (half, low), (0.0, high + 0.012)]
        rise = 0.010 + 0.007 * index
        parts.append(slab(outline, -0.02, rise, 0.006, PALE * (0.86 + 0.07 * index)))
    return parts


def wheat_ear():
    """An ear lying along X: two rows of grains with a bright tip."""
    parts = []
    points, faces = ball(1)
    for step in range(6):
        for side in (-1, 1):
            color = mix(rgb("#d99a1f"), rgb("#f6cf62"), step / 5.0)
            grain = Part.new(points, faces, color, 0.7)
            at = (step * 0.3 - 0.75, side * 0.14, 0.1)
            parts.append(grain.placed(at, turn=side * 0.45, scale=(0.25, 0.13, 0.13)))
    return joined(parts)


def wheat_symbol():
    ear = wheat_ear()
    ear.color = ear.color * 0 + PALE
    stem = slab([(-0.007, -0.14), (0.007, -0.14), (0.007, 0.0), (-0.007, 0.0)], -0.02, 0.0, 0.002, PALE)
    middle = [stem, ear.placed((0.0, 0.035, 0.0), math.pi / 2, 0.096)]
    sides = []
    for side in (-1, 1):
        sides.append(ear.placed((side * 0.072, 0.0, 0.0), math.pi / 2 - side * 0.35, 0.070))
        stalk = [(0.0, -0.135), (side * 0.05, -0.06), (side * 0.036, -0.055)]
        sides.append(slab(stalk[:: side], -0.02, 0.0, 0.001, PALE))
    return middle + sides


def sheep_symbol():
    rng = np.random.default_rng(5)
    parts = []
    for index in range(46):
        out, angle = math.sqrt((index + 0.5) / 46), index * 2.39996
        points, faces = lumpy_ball(rng, 2, 0.25, 2.0)
        at = (math.cos(angle) * out * 0.082 - 0.012, math.sin(angle) * out * 0.054 + 0.018, 0.016 * (1 - out))
        parts.append(Part.new(points, faces, PALE, 0.8).placed(at, scale=0.021))
    dark = rgb("#33291f")
    for x in (-0.062, -0.036, 0.018, 0.044):
        leg = [(x - 0.009, -0.105), (x + 0.009, -0.105), (x + 0.009, -0.03), (x - 0.009, -0.03)]
        parts.append(slab(leg, -0.02, 0.002, 0.002, dark))
    points, faces = ball(3)
    head = Part.new(points, faces, dark, 0.6)
    parts.append(head.placed((0.098, 0.044, 0.012), -0.7, (0.040, 0.026, 0.024)))
    parts.append(head.placed((0.074, 0.066, 0.014), 2.6, (0.022, 0.010, 0.012)))
    return parts


def brick_symbol():
    parts = []
    courses = [(-0.066, (-0.056, 0.056)), (0.0, (-0.084, 0.0, 0.084)), (0.066, (-0.056, 0.056))]
    for y, centers in courses:
        for x in centers:
            half = 0.050 if len(centers) == 2 else (0.050 if x == 0.0 else 0.022)
            outline = np.array([(-half, -0.027), (half, -0.027), (half, 0.027), (-half, 0.027)])
            parts.append(slab(outline + (x, y), -0.02, 0.012, 0.006, PALE))
    return parts


def stone_symbol():
    front = [(-0.125, -0.085), (0.075, -0.085), (-0.030, 0.090)]
    back = [(0.0, -0.085), (0.130, -0.085), (0.066, 0.045)]
    snow = [(-0.0608, 0.034), (-0.043, 0.018), (-0.030, 0.034), (-0.014, 0.016), (0.0036, 0.034), (-0.030, 0.090)]
    slate = rgb("#33404f")
    return [
        slab(back, -0.02, 0.004, 0.005, rgb("#c3ccd6")),
        slab(front, -0.02, 0.014, 0.006, slate),
        slab(snow, -0.02, 0.018, 0.003, PALE),
    ]


def any_symbol():
    return [text("?", 0.225, PALE, 0.02, 0.012, 0.006)]


PORTS = (
    Port("any", "3:1", rgb("#5b4a3c"), any_symbol),
    Port("wood", "2:1", rgb("#23572f"), pine_symbol),
    Port("wheat", "2:1", rgb("#b87412"), wheat_symbol),
    Port("sheep", "2:1", rgb("#5c9a2f"), sheep_symbol),
    Port("brick", "2:1", rgb("#a03a20"), brick_symbol),
    Port("stone", "2:1", rgb("#7488a0"), stone_symbol),
)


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
