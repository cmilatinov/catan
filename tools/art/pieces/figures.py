"""The road, and shapes turned on a lathe, in units of one tile radius."""

from math import cos, pi, sin

import paint
from houses import Box, box
from scene import add_mesh, soften

ROAD_LENGTH = 0.83
ROAD_WIDTH = 0.096
ROAD_HEIGHT = 0.080


def road():
    shape = Box(
        x=0.0, y=0.0, foot=0.0, width=ROAD_LENGTH, depth=ROAD_WIDTH, height=ROAD_HEIGHT
    )
    made = box("road", shape, paint.ROAD)
    soften(made, 0.017, segments=3)
    return made


def lathe(name, outline, sides):
    """`outline`, radius and height from the bottom up and closed on the axis, turned round Z."""
    rings = outline[1:-1]
    vertices = [
        (radius * cos(2 * pi * side / sides), radius * sin(2 * pi * side / sides), height)
        for radius, height in rings
        for side in range(sides)
    ]
    faces = [
        (
            ring * sides + side,
            ring * sides + (side + 1) % sides,
            (ring + 1) * sides + (side + 1) % sides,
            (ring + 1) * sides + side,
        )
        for ring in range(len(rings) - 1)
        for side in range(sides)
    ]
    faces.append(tuple(reversed(range(sides))))
    top = (len(rings) - 1) * sides
    faces.append(tuple(range(top, top + sides)))
    return add_mesh(name, vertices, faces)
