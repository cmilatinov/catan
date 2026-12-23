"""Draws the mouse icons that explain a dialog's controls.

blender --background --factory-startup --python-exit-code 1 --python tools/art/icons/mouse.py

Each icon is white on clear, so the HUD can tint it: the mouse's outline, and each of its
two buttons to lay over the outline. The left button and the wheel come with an arrow on either
side of the mouse, for a drag.
"""

from pathlib import Path

import bpy
import numpy as np

ICONS = Path(__file__).resolve().parents[3] / "assets" / "icons"
SIDE = 48
SAMPLES = 8
HALF_WIDTH = 14.0
HALF_HEIGHT = 21.0
CORNER = 13.0
LINE = 3.5
# How far down the mouse its buttons reach, from its middle.
BUTTONS_END = -2.0
# The wheel, from the mouse's middle.
WHEEL_Y = -10.0
WHEEL_HALF_LENGTH = 6.0
WHEEL_HALF_WIDTH = 3.5
# The tips and the backs of the drag arrows, from the mouse's middle.
ARROW_TIP = 24.0
ARROW_BACK = 18.0


def body(x, y, inset):
    """Whether each point is inside the mouse drawn `inset` smaller on every side."""
    corner = CORNER - inset
    over_x = np.maximum(np.abs(x) - (HALF_WIDTH - inset - corner), 0.0)
    over_y = np.maximum(np.abs(y) - (HALF_HEIGHT - inset - corner), 0.0)
    return np.hypot(over_x, over_y) <= corner


def outline(x, y):
    shell = body(x, y, 0.0) & ~body(x, y, LINE)
    split = (np.abs(x) <= LINE / 2) & (y <= BUTTONS_END)
    crease = np.abs(y - BUTTONS_END) <= LINE / 2
    return shell | (body(x, y, 0.0) & (split | crease))


def button(x, y, side):
    inside = body(x, y, LINE) & (y < BUTTONS_END - LINE / 2)
    return inside & (x * side > LINE / 2)


def wheel(x, y):
    past_end = np.maximum(np.abs(y - WHEEL_Y) - (WHEEL_HALF_LENGTH - WHEEL_HALF_WIDTH), 0.0)
    return np.hypot(x, past_end) <= WHEEL_HALF_WIDTH


def arrows(x, y):
    from_tip = ARROW_TIP - np.abs(x)
    return (np.abs(x) >= ARROW_BACK) & (np.abs(y) <= from_tip)


def save(name, shape):
    steps = (np.arange(SIDE * SAMPLES) + 0.5) / SAMPLES - SIDE / 2
    x, y = np.meshgrid(steps, steps)
    coverage = shape(x, y).astype(np.float32)
    coverage = coverage.reshape(SIDE, SAMPLES, SIDE, SAMPLES).mean(axis=(1, 3))
    pixels = np.ones((SIDE, SIDE, 4), dtype=np.float32)
    pixels[..., 3] = coverage[::-1]
    image = bpy.data.images.new(name, SIDE, SIDE, alpha=True)
    image.alpha_mode = "STRAIGHT"
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = str(ICONS / f"{name}.png")
    image.file_format = "PNG"
    image.save()


save("mouse", outline)
save("mouse_left", lambda x, y: button(x, y, -1))
save("mouse_right", lambda x, y: button(x, y, 1))
save("mouse_left_drag", lambda x, y: button(x, y, -1) | arrows(x, y))
save("mouse_middle_drag", lambda x, y: wheel(x, y) | arrows(x, y))
