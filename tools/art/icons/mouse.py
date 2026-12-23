"""Draws the mouse icons that explain a dialog's controls.

blender --background --factory-startup --python-exit-code 1 --python tools/art/icons/mouse.py

Each icon is white on clear, so the HUD can tint it: the mouse's outline, and each of its
two buttons to lay over the outline. Each button and the wheel also come with an arrow on either
side of the mouse, for a drag. Those are wider, with the mouse as large as in the others.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent))

from drawing import save  # noqa: E402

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
# The width of a drag icon.
DRAG_WIDTH = 84
# The drag arrows, from the mouse's middle: where the shaft and the head start and the tip is.
ARROW_START = 19.0
ARROW_HEAD = 30.0
ARROW_TIP = 41.0
ARROW_HALF_HEIGHT = 12.0
ARROW_LINE = 5.0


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
    out = np.abs(x)
    slope = ARROW_HALF_HEIGHT / (ARROW_TIP - ARROW_HEAD)
    head = (out >= ARROW_HEAD) & (np.abs(y) <= (ARROW_TIP - out) * slope)
    shaft = (out >= ARROW_START) & (out <= ARROW_HEAD) & (np.abs(y) <= ARROW_LINE / 2)
    return head | shaft


def save_drag(name, pressed):
    save(name, lambda x, y: pressed(x, y) | arrows(x, y), DRAG_WIDTH)


save("mouse", outline)
save("mouse_left", lambda x, y: button(x, y, -1))
save("mouse_right", lambda x, y: button(x, y, 1))
save_drag("mouse_left_drag", lambda x, y: button(x, y, -1))
save_drag("mouse_middle_drag", wheel)
save_drag("mouse_right_drag", lambda x, y: button(x, y, 1))
