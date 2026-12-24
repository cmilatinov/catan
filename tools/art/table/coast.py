"""Where the island lies on the table, for the shallow water and foam round it."""

import numpy as np

# As in `src/board_view.rs`: the tiles' radius and the rings of tiles round the middle one.
TILE_RADIUS = 1.25
RINGS = 2
APOTHEM = TILE_RADIUS * np.sqrt(0.75)


def from_coast(x, y):
    """The distance of each point from the nearest tile, 0 on the island."""
    nearest = np.full(np.shape(x), np.inf)
    for across in range(-RINGS, RINGS + 1):
        for down in range(-RINGS, RINGS + 1):
            if abs(across + down) > RINGS:
                continue
            middle_x = APOTHEM * (2 * across + down)
            middle_y = TILE_RADIUS * 1.5 * down
            nearest = np.minimum(nearest, _from_tile(x - middle_x, y - middle_y))
    return nearest


def _from_tile(x, y):
    """The distance from a tile round the origin, whose corners point along Y."""
    x, y = np.abs(x), np.abs(y)
    # The tile is symmetric across the line through its middle at 30 degrees, so one side is left.
    beyond = 2.0 * np.minimum(x * 0.5 - y * np.sqrt(0.75), 0.0)
    x, y = x - beyond * 0.5, y + beyond * np.sqrt(0.75)
    half_side = TILE_RADIUS * 0.5
    return np.hypot(np.maximum(x - APOTHEM, 0.0), np.maximum(np.abs(y) - half_side, 0.0))
