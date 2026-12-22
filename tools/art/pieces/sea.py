"""The ring of sea tiles around the island, laid under the supplied picture `assets/board.png`.

The picture shows the sea with a sandy coast around a black island, and is empty outside. It
was drawn by hand, so its coast wanders a little. The model pins each corner of the drawn
coast to the corner of the land tiles that it belongs to.
"""

from math import cos, dist, hypot, pi, sin, sqrt

from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from scene import add_mesh, check_size, soften

ISLAND_RINGS = 2
SEA_RINGS = 3
THICKNESS = 0.05
EDGE = 0.014
# The water starts under the land tiles and ends inside the picture's ragged outer edge.
UNDER_LAND = 0.06
INSIDE_PICTURE = 0.06

PICTURE_SIZE = 4096
# Where the middle of the island lies in the picture, and the pixels in one tile radius.
MIDDLE_ACROSS = 2048.6
MIDDLE_DOWN = 2050.6
TILE_PIXELS = 338.4
# The corners of the middle of the sand, in pixels from the picture's top left.
COAST_CORNERS = (
    (587, 1877), (880, 1711), (883, 1373), (1166, 1207), (1173, 873), (1459, 703),
    (1746, 864), (2060, 711), (2338, 865), (2633, 701), (2927, 871), (2932, 1205),
    (3220, 1374), (3224, 1700), (3516, 1874), (3516, 2213), (3224, 2385), (3220, 2724),
    (2935, 2897), (2927, 3231), (2632, 3403), (2345, 3243), (2049, 3405), (1750, 3236),
    (1461, 3403), (1165, 3237), (1165, 2896), (874, 2728), (868, 2390), (585, 2219),
)  # fmt: skip


def sea():
    """The ring, its top at zero and in units of one tile radius."""
    coast = outline(ISLAND_RINGS)
    drawn = [nearest(pixel(point), COAST_CORNERS) for point in coast]
    hidden = inset(coast, UNDER_LAND)
    shore = [
        (x + under[0] - at[0], y + under[1] - at[1])
        for (x, y), under, at in zip(drawn, map(pixel, hidden), map(pixel, coast))
    ]
    rim = inset(outline(SEA_RINGS), INSIDE_PICTURE)
    top = [*hidden, *coast, *rim]
    pixels = [*shore, *drawn, *map(pixel, rim)]
    count, sides = len(coast), len(rim)
    first = 2 * count
    faces = [
        (side + count, (side + 1) % count + count, (side + 1) % count, side)
        for side in range(count)
    ]
    faces += [upward(top, [corner + count for corner in face]) for face in ring_faces(coast, rim)]
    faces += [
        (first + side, len(top) + side, len(top) + (side + 1) % sides, first + (side + 1) % sides)
        for side in range(sides)
    ]
    corners = [(x, y, 0.0) for x, y in top] + [(x, y, -THICKNESS) for x, y in rim]
    made = add_mesh("sea", corners, faces)
    lay_picture(made.data, pixels + pixels[first:])
    soften(made, EDGE, segments=3)
    check_size("sea", made.data)
    return made.data


def outline(rings):
    """The corners around a hexagon of tiles with `rings` rings, counterclockwise."""
    cells = [
        (sqrt(3) * (across + down / 2), 1.5 * down)
        for across in range(-rings, rings + 1)
        for down in range(-rings, rings + 1)
        if abs(across + down) <= rings
    ]
    after = {}
    for x, y in cells:
        for side in range(6):
            middle = pi / 3 * side
            beyond = (x + sqrt(3) * cos(middle), y + sqrt(3) * sin(middle))
            if min(dist(beyond, cell) for cell in cells) < 0.1:
                continue
            start, end = (
                (round(x + cos(middle + turn), 6), round(y + sin(middle + turn), 6))
                for turn in (-pi / 6, pi / 6)
            )
            after[key(start)] = (start, key(end))
    corners, at = [], next(iter(after))
    for _ in after:
        corner, at = after[at]
        corners.append(corner)
    return corners


def key(point):
    return round(point[0] * 100), round(point[1] * 100)


def inset(corners, width):
    """The counterclockwise outline moved in by `width`."""
    moved = []
    for before, at, after in zip([corners[-1], *corners], corners, [*corners[1:], corners[0]]):
        (ax, ay), (bx, by) = inward(before, at), inward(at, after)
        reach = width / (1 + ax * bx + ay * by)
        moved.append((at[0] + (ax + bx) * reach, at[1] + (ay + by) * reach))
    return moved


def inward(start, end):
    x, y = start[1] - end[1], end[0] - start[0]
    length = hypot(x, y)
    return x / length, y / length


def pixel(point):
    """Where a point lies in the picture, whose rows run down."""
    return MIDDLE_ACROSS + point[0] * TILE_PIXELS, MIDDLE_DOWN - point[1] * TILE_PIXELS


def nearest(point, corners):
    return min(corners, key=lambda corner: dist(corner, point))


def ring_faces(inner, outer):
    """Triangles between two outlines, as indices into `inner` and then `outer`."""
    loops = [[Vector((*point, 0.0)) for point in corners] for corners in (inner, outer)]
    return tessellate_polygon(loops)


def upward(points, face):
    a, b, c = (points[corner] for corner in face)
    turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    return tuple(face) if turn > 0 else tuple(reversed(face))


def lay_picture(mesh, pixels):
    layer = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        across, down = pixels[loop.vertex_index]
        layer.data[loop.index].uv = (across / PICTURE_SIZE, 1.0 - down / PICTURE_SIZE)
