"""The number tokens, and the parts that tokens and port signs share."""

from dataclasses import dataclass
from typing import Callable

import bpy
import numpy as np

from shapes import Part, ball, fbm, grid, mix, rgb, smoothstep

FONT = "Inter.woff2"
TOKEN_NUMBERS = (2, 3, 4, 5, 6, 8, 9, 10, 11, 12)
RED_NUMBERS = (6, 8)
# `assets/models/token.obj` maps the disc's radius to this much of the picture, about CENTRE_V.
TOKEN_UV_SCALE = 0.33029
TOKEN_CENTRE_V = 0.5031
INK = rgb("#33261d")
RED_INK = rgb("#c01a14")
IVORY = rgb("#f3ead6")


@dataclass
class View:
    width: float
    aspect: float
    pixels: int
    centre_x: float = 0.0
    centre_y: float = 0.0


@dataclass
class Marker:
    view: View
    fill: Callable


# Shared parts ---------------------------------------------------------------------------


def text(content, height, colour, weight=0.0, rise=0.02, bevel=0.008):
    """Raised lettering centred on the origin, its digits `height` tall."""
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
    return Part.new(points, faces, colour, 0.55, smooth=False)


def dome(radius, rise, colour, roughness=0.55):
    points, faces = ball(4)
    return Part.new(points, faces, colour, roughness).placed((0, 0, 0), scale=(radius, radius, rise))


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
        centre_y=(0.5 - TOKEN_CENTRE_V) / TOKEN_UV_SCALE,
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
    colour = mix(IVORY, rgb("#dfd0b0"), 0.35 * smoothstep(-0.1, 0.6, grain))
    colour = mix(colour, rgb("#b99b6b"), 0.65 * groove)
    return Part.new(np.column_stack([x, y, height]), faces, colour, 0.6)
