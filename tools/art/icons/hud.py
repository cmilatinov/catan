"""Draws the icons of the scoreboard's card count and of the button that sorts the hand.

blender --background --factory-startup --python-exit-code 1 --python tools/art/icons/hud.py
"""

import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent))

from drawing import save  # noqa: E402

CARD_HALF_WIDTH = 9.0
CARD_HALF_HEIGHT = 13.5
CARD_CORNER = 3.0
# The clear line around a card that lies on another.
CARD_GAP = 3.0
# The fan turns around a point this far below the middle of the upright card.
FAN_RADIUS = 26.0
FAN_TILT = np.radians(24.0)
FAN_TOP = -4.0


def card(x, y, tilt, grown=0.0):
    """A card of the fan turned clockwise by `tilt`, `grown` larger on every side."""
    sin, cos = np.sin(tilt), np.cos(tilt)
    from_pivot = y - (FAN_TOP + FAN_RADIUS)
    along = x * cos + from_pivot * sin
    up = -x * sin + from_pivot * cos + FAN_RADIUS
    corner = CARD_CORNER + grown
    over_x = np.maximum(np.abs(along) - (CARD_HALF_WIDTH - CARD_CORNER), 0.0)
    over_y = np.maximum(np.abs(up) - (CARD_HALF_HEIGHT - CARD_CORNER), 0.0)
    return np.hypot(over_x, over_y) <= corner


def cards(x, y):
    shape = np.zeros_like(x, dtype=bool)
    for tilt in (-FAN_TILT, 0.0, FAN_TILT):
        shape = (shape & ~card(x, y, tilt, CARD_GAP)) | card(x, y, tilt)
    return shape


def sort(x, y):
    shaft = (np.abs(x + 13.0) <= 2.5) & (y >= -18.0) & (y <= 8.0)
    head = (y >= 6.0) & (np.abs(x + 13.0) <= 18.0 - y)
    bars = np.zeros_like(shaft)
    for top, length in ((-18.0, 9.0), (-6.0, 15.0), (6.0, 21.0)):
        bars |= (x >= 1.0) & (x <= 1.0 + length) & (y >= top) & (y <= top + 6.0)
    return shaft | head | bars


save("cards", cards)
save("sort_hand", sort)
