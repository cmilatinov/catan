"""The hexagonal tile and the number token. Their maps are drawn elsewhere for the UV layouts
here: both print the picture straight down, so a point's UV follows from where it is in plan."""

from dataclasses import dataclass
from math import cos, pi, sin

import bmesh

from figures import lathe
from scene import add_mesh, check_size, smooth, soften

TILE_THICKNESS = 0.06951
TILE_CORNER = 0.022
TILE_EDGE = 0.014
TOKEN_HALF_THICKNESS = 0.088366
TOKEN_EDGE = 0.045
TOKEN_SIDES = 64
TOKEN_EDGE_STEPS = 4


@dataclass(frozen=True)
class PlanUv:
    """Where the middle of the shape lands in the picture, and how far a unit reaches."""

    middle_u: float
    middle_v: float
    unit_u: float
    unit_v: float


TILE_UV = PlanUv(middle_u=0.499136, middle_v=0.499928, unit_u=0.495219, unit_v=-0.495219)
TOKEN_UV = PlanUv(middle_u=0.5, middle_v=0.503099, unit_u=0.330288, unit_v=0.330288)


def tile():
    """A hexagon of radius 1 with its top at zero, its corners eased and its rim bevelled."""
    corners = [
        (sin(pi / 3 * corner), -cos(pi / 3 * corner), height)
        for height in (-TILE_THICKNESS, 0.0)
        for corner in range(6)
    ]
    faces = [tuple(reversed(range(6))), tuple(range(6, 12))]
    faces += [(side, (side + 1) % 6, (side + 1) % 6 + 6, side + 6) for side in range(6)]
    made = add_mesh("tile", corners, faces)
    ease_corners(made)
    soften(made, TILE_EDGE, segments=3)
    return finished("tile", made, TILE_UV)


def ease_corners(item):
    """Rounds the upright edges a little more than the rim."""
    shape = bmesh.new()
    shape.from_mesh(item.data)
    upright = [
        edge for edge in shape.edges if abs(edge.verts[0].co.z - edge.verts[1].co.z) > 0.01
    ]
    bmesh.ops.bevel(
        shape, geom=upright, offset=TILE_CORNER, segments=3, profile=0.5, affect="EDGES"
    )
    shape.to_mesh(item.data)
    shape.free()


def token():
    """A disc of radius 1 with rounded rims, centred on the origin."""
    quarter = [pi / 2 * step / TOKEN_EDGE_STEPS for step in range(TOKEN_EDGE_STEPS + 1)]
    inner, flat = 1.0 - TOKEN_EDGE, TOKEN_HALF_THICKNESS - TOKEN_EDGE
    upper = [(inner + TOKEN_EDGE * cos(a), flat + TOKEN_EDGE * sin(a)) for a in quarter]
    lower = [(radius, -height) for radius, height in reversed(upper)]
    outline = [(0.0, -TOKEN_HALF_THICKNESS), *lower, *upper, (0.0, TOKEN_HALF_THICKNESS)]
    made = lathe("token", outline, TOKEN_SIDES)
    smooth(made)
    return finished("token", made, TOKEN_UV)


def finished(name, item, plan):
    mesh = item.data
    layer = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        at = mesh.vertices[loop.vertex_index].co
        layer.data[loop.index].uv = (
            plan.middle_u + at.x * plan.unit_u,
            plan.middle_v + at.y * plan.unit_v,
        )
    check_size(name, mesh)
    return mesh
