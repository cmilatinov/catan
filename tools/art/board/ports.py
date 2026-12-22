"""Draws the port signs' pictures and writes the sign's model.

blender --background --factory-startup --python-exit-code 1 --python tools/art/board/ports.py -- [--out assets]

A sign is flat: the rate and an icon in the HUD icons' line style on navy, inside
a gold rim. Icons are drawn on a grid 48 wide, like `assets/icons`, with y down.
"""

import argparse
import math
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import bpy
import numpy as np

REPOSITORY = Path(__file__).resolve().parents[3]
PIXELS = 512
SAMPLES = 4

# The sign is as wide as 1, so the game scales it to its width.
SIGN_HEIGHT = 0.66
SIGN_THICKNESS = 0.07
SIGN_CORNER = 0.10
RIM = 0.026
# The least clear space inside the rim, and the space between the rate and the icon.
PADDING = 0.10
GAP = 0.10
# How much of the sign's width one unit of the icon and digit grids takes.
ICON_UNIT = 0.0068
DIGIT_UNIT = 0.0070
LINE = 4.8
DIGIT_LINE = 6.0

# `MUTED`, `PRIMARY` and `FOREGROUND` in `src/board_view/style.rs`. The table's lamp darkens
# the board, so `MUTED` shows there about as dark as the HUD's `BACKGROUND`.
BACKGROUND = (34, 57, 90)
RIM_COLOR = (240, 190, 72)
LETTER = (234, 241, 250)


@dataclass
class Layer:
    """One flat color where `inside` holds, given a grid of points."""

    color: tuple
    inside: Callable


@dataclass
class Drawing:
    layers: list
    left: float
    right: float
    top: float
    bottom: float


# Shapes ---------------------------------------------------------------------------------


def stroke(points, width):
    """A line through `points` with round ends and joins."""
    points = np.asarray(points, float)

    def inside(x, y):
        near = np.full(x.shape, np.inf)
        for (ax, ay), (bx, by) in zip(points[:-1], points[1:]):
            dx, dy = bx - ax, by - ay
            along = np.clip(((x - ax) * dx + (y - ay) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
            near = np.minimum(near, np.hypot(x - ax - along * dx, y - ay - along * dy))
        return near <= width / 2

    return inside


def area(points):
    points = np.asarray(points, float)

    def inside(x, y):
        within = np.zeros(x.shape, bool)
        for (ax, ay), (bx, by) in zip(points, np.roll(points, -1, axis=0)):
            if ay != by:
                crosses = (ay > y) != (by > y)
                within ^= crosses & (x < (bx - ax) * (y - ay) / (by - ay) + ax)
        return within

    return inside


def dot(x, y, width):
    return stroke([(x, y), (x, y)], width)


def closed(points):
    return [*points, points[0]]


def arc(x, y, across, down, start, end, steps=40):
    """Points on an oval. Angles are in degrees, clockwise from the right."""
    turns = np.radians(np.linspace(start, end, steps))
    return [(x + across * math.cos(turn), y + down * math.sin(turn)) for turn in turns]


def outlined(points, line, fill):
    """A closed shape with a flat fill."""
    return [Layer(fill, area(points)), Layer(line, stroke(closed(points), LINE))]


def drawing(layers):
    """The layers with the box around what they paint."""
    steps = np.arange(-40, 40, 0.1)
    x, y = np.meshgrid(steps, steps)
    painted = np.logical_or.reduce([layer.inside(x, y) for layer in layers])
    across, down = steps[painted.any(axis=0)], steps[painted.any(axis=1)]
    return Drawing(layers, across[0], across[-1], down[0], down[-1])


# Rate -----------------------------------------------------------------------------------

DIGITS = {
    "1": [(-5, -9), (1, -14), (1, 14)],
    "2": [*arc(0, -6, 8, 8, 190, 403.6), (-8, 14), (8.5, 14)],
    "3": [*arc(0, -7, 7.5, 7, 205, 450, 30), *arc(0, 7, 8.5, 7, 270, 515, 30)],
}


def rate_drawing(text):
    """The rate, such as "2:1", with even space between its three characters."""
    many, one = text.split(":")
    space = 5.5
    first, last = stroke(DIGITS[many], DIGIT_LINE), stroke(DIGITS[one], DIGIT_LINE)
    first_box, last_box = drawing([Layer(LETTER, first)]), drawing([Layer(LETTER, last)])
    colon = first_box.right + space + DIGIT_LINE / 2
    shift = colon + DIGIT_LINE / 2 + space - last_box.left
    return drawing(
        [
            Layer(LETTER, first),
            Layer(LETTER, dot(colon, -6, DIGIT_LINE + 0.6)),
            Layer(LETTER, dot(colon, 8, DIGIT_LINE + 0.6)),
            Layer(LETTER, lambda x, y: last(x - shift, y)),
        ]
    )


# Icons ----------------------------------------------------------------------------------


def question_mark():
    line = (126, 182, 240)
    hook = [*arc(0, -9, 9.5, 9.5, 190, 412), (0, 4), (0, 7)]
    return [Layer(line, stroke(hook, LINE + 1)), Layer(line, dot(0, 17.5, LINE + 2.5))]


def tree():
    line, fill, bark = (98, 196, 118), (34, 82, 58), (190, 132, 84)
    crown = [(0, -20), (12, -4), (7.5, -4), (16.5, 11), (-16.5, 11), (-7.5, -4), (-12, -4)]
    return [Layer(bark, stroke([(0, 12), (0, 20)], LINE)), *outlined(crown, line, fill)]


def wheat():
    grain_color, stem = (246, 200, 84), (184, 132, 48)
    layers = [Layer(stem, stroke([(0, -8), (0, 21)], 3.6))]
    for y in (11, 1, -9):
        layers += [Layer(grain_color, area(grain(side * 7.6, y, side * 38))) for side in (-1, 1)]
    return [*layers, Layer(grain_color, area(grain(0, -16.5, 0)))]


def grain(x, y, lean):
    """A pointed oval, `lean` degrees to the right of upright."""
    shares = np.linspace(0, math.pi, 24)
    side = [(4.6 * math.sin(share) ** 1.3, -7.6 * math.cos(share)) for share in shares]
    points = side + [(-across, down) for across, down in side[-2:0:-1]]
    c, s = math.cos(math.radians(lean)), math.sin(math.radians(lean))
    return [(x + across * c - down * s, y + across * s + down * c) for across, down in points]


def sheep():
    line, fill, dark = (244, 247, 251), (190, 201, 217), (134, 152, 182)
    wool = []
    # Round tufts about an oval body.
    for index, (x, y) in enumerate(arc(-2.5, -3, 10.6, 7.5, 0, 315, 8)):
        middle = index * 45
        wool += arc(x, y, 5.4, 5.4, middle - 62, middle + 62, 14)
    legs = [Layer(dark, stroke([(x, 8), (x, 19)], LINE)) for x in (-9, 4)]
    head = arc(15.0, -5, 5.6, 7.8, 0, 351, 40)
    return [*legs, *outlined(wool, line, fill), Layer(BACKGROUND, stroke(closed(head), 3.0)), Layer(dark, area(head))]


def bricks():
    line, fill = (240, 112, 78), (116, 46, 38)
    wall = [(-19, -16.5), (19, -16.5), (19, 16.5), (-19, 16.5)]
    joints = [
        [(-19, -5.5), (19, -5.5)],
        [(-19, 5.5), (19, 5.5)],
        [(5, -16.5), (5, -5.5)],
        [(-5, -5.5), (-5, 5.5)],
        [(5, 5.5), (5, 16.5)],
    ]
    return [*outlined(wall, line, fill), *(Layer(line, stroke(joint, LINE)) for joint in joints)]


def stone():
    line, fill = (160, 178, 204), (66, 80, 104)
    boulder = [(-18, 14), (-17, 0), (-10, -12), (2, -15), (12, -7), (16, 14)]
    pebble = [(3, 14), (5, 5), (13, 2), (18.5, 7), (19, 14)]
    return [*outlined(boulder, line, fill), Layer(line, stroke([(-10, -12), (-5, -3), (-9, 4)], LINE)), *outlined(pebble, line, fill)]


# Signs ----------------------------------------------------------------------------------


@dataclass
class Port:
    name: str
    rate: str
    icon: Callable


PORTS = (
    Port("any", "3:1", question_mark),
    Port("wood", "2:1", tree),
    Port("wheat", "2:1", wheat),
    Port("sheep", "2:1", sheep),
    Port("brick", "2:1", bricks),
    Port("stone", "2:1", stone),
)


def sign(port):
    """The sign's picture, sRGB from 0 to 1, top row first."""
    columns, rows = PIXELS, round(PIXELS * SIGN_HEIGHT)
    across = (np.arange(columns * SAMPLES) + 0.5) / (columns * SAMPLES) - 0.5
    down = ((np.arange(rows * SAMPLES) + 0.5) / (rows * SAMPLES) - 0.5) * SIGN_HEIGHT
    x, y = np.meshgrid(across, down)
    picture = np.empty((*x.shape, 3), np.float32)
    picture[:] = RIM_COLOR
    picture[face(x, y)] = BACKGROUND

    numbers, icon = rate_drawing(port.rate), drawing(port.icon())
    wide = (numbers.right - numbers.left) * DIGIT_UNIT
    total = wide + GAP + (icon.right - icon.left) * ICON_UNIT
    tall = max((numbers.bottom - numbers.top) * DIGIT_UNIT, (icon.bottom - icon.top) * ICON_UNIT)
    space = (0.5 - RIM - total / 2, SIGN_HEIGHT / 2 - RIM - tall / 2)
    if min(space) < PADDING:
        raise ValueError(f"{port.name} leaves only {min(space):.3f} clear inside the rim")
    paint(picture, x, y, numbers, -total / 2, DIGIT_UNIT)
    paint(picture, x, y, icon, -total / 2 + wide + GAP, ICON_UNIT)
    return picture.reshape(rows, SAMPLES, columns, SAMPLES, 3).mean(axis=(1, 3)) / 255.0


def face(x, y):
    """Whether each point is inside the rim."""
    corner = SIGN_CORNER - RIM
    over_x = np.maximum(np.abs(x) - (0.5 - SIGN_CORNER), 0.0)
    over_y = np.maximum(np.abs(y) - (SIGN_HEIGHT / 2 - SIGN_CORNER), 0.0)
    return np.hypot(over_x, over_y) <= corner


def paint(picture, x, y, thing, left, unit):
    """Paints the drawing with its left edge at `left`, centered from top to bottom."""
    grid_x = (x[0] - left) / unit + thing.left
    grid_y = y[:, 0] / unit + (thing.top + thing.bottom) / 2
    columns = slice(*np.searchsorted(grid_x, (thing.left - 1, thing.right + 1)))
    rows = slice(*np.searchsorted(grid_y, (thing.top - 1, thing.bottom + 1)))
    near_x, near_y = np.meshgrid(grid_x[columns], grid_y[rows])
    for layer in thing.layers:
        picture[rows, columns][layer.inside(near_x, near_y)] = layer.color


def save(path, picture):
    rows, columns, _ = picture.shape
    pixels = np.ones((rows, columns, 4), np.float32)
    pixels[..., :3] = picture[::-1]
    image = bpy.data.images.new(path.stem, columns, rows)
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()


# The sign's model -----------------------------------------------------------------------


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


def write_port_model(path):
    """The sign as a slab with rounded corners, its picture laid over the top and its edges."""
    outline = rounded_rectangle(1.0, SIGN_HEIGHT, SIGN_CORNER, steps=5)
    count = len(outline)
    lines = ["# Written by tools/art/board/ports.py", "o Port sign"]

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


def main():
    parser = argparse.ArgumentParser(prog="ports.py")
    parser.add_argument("--out", type=Path, default=REPOSITORY / "assets")
    options = parser.parse_args(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
    (options.out / "ports").mkdir(parents=True, exist_ok=True)
    for port in PORTS:
        save(options.out / "ports" / f"{port.name}.png", sign(port))
    write_port_model(options.out / "models" / "port.obj")


if __name__ == "__main__":
    main()
