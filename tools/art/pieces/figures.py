"""The road and the robber, in units of one tile radius."""

from math import cos, pi, sin

import paint
from houses import Box, box
from scene import add_mesh, smooth, soften

ROAD_LENGTH = 0.83
ROAD_WIDTH = 0.096
ROAD_HEIGHT = 0.080

ROBBER_SIDES = 36
HEAD_RADIUS = 0.112
HEAD_CENTRE = 0.485


def road():
    shape = Box(
        x=0.0, y=0.0, foot=0.0, width=ROAD_LENGTH, depth=ROAD_WIDTH, height=ROAD_HEIGHT
    )
    made = box("road", shape, paint.ROAD)
    soften(made, 0.017, segments=3)
    return made


def robber():
    """A turned pawn: a stepped foot, a waisted body, a collar and a round head."""
    outline = [
        (0.0, 0.0),
        (0.160, 0.0),
        (0.170, 0.010),
        (0.172, 0.034),
        (0.164, 0.048),
        (0.146, 0.056),
        (0.142, 0.066),
        (0.146, 0.080),
        (0.140, 0.094),
        (0.126, 0.108),
        (0.108, 0.140),
        (0.090, 0.190),
        (0.076, 0.250),
        (0.068, 0.310),
        (0.066, 0.346),
        (0.098, 0.354),
        (0.110, 0.364),
        (0.110, 0.376),
        (0.098, 0.386),
        (0.066, 0.394),
        *head_outline(),
        (0.0, HEAD_CENTRE + HEAD_RADIUS),
    ]
    made = lathe("robber", outline, ROBBER_SIDES, paint.ROBBER)
    smooth(made)
    return made


def head_outline():
    """The head's radius and height from just above the collar to just below the crown."""
    low, high, steps = -0.92, 1.36, 9
    angles = [low + (high - low) * step / steps for step in range(steps + 1)]
    return [
        (HEAD_RADIUS * cos(angle), HEAD_CENTRE + HEAD_RADIUS * sin(angle)) for angle in angles
    ]


def lathe(name, outline, sides, coat=None):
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
    return add_mesh(name, vertices, faces, paint.material(coat) if coat else None)
