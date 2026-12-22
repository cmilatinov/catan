"""The room's shell: floor, panelled walls, ceiling, windows and curtains."""

import math

from mathutils import Matrix, Vector

from shapes import Builder

WAINSCOT = 1.12


class Wall:
    """A stretch of wall: `frame` stands at its left end's floor, seen from its own +X
    axis, with +Y into the room. `windows` are the middles of its windows."""

    def __init__(self, frame, length, windows=()):
        self.frame = frame
        self.length = length
        self.windows = windows


WINDOW_WIDTH = 1.15
WINDOW_BOTTOM = 0.95
WINDOW_TOP = 2.32


def floor(palette, half_width, near, far):
    """Oak boards of random lengths, running from the back of the room to the fire."""
    boards = Builder("floor", palette.floor)
    random = boards.random
    width = 0.13
    x = -half_width
    while x < half_width:
        y = near - random.uniform(0, 1.8)
        while y < far:
            length = random.uniform(1.4, 2.8)
            lift = random.uniform(-0.0012, 0.0012)
            boards.box(
                (x + width / 2, y + length / 2, -0.012 + lift),
                (width - 0.002, length - 0.002, 0.024),
            )
            y += length
        x += width
    boards.finish(bevel=0.0012)


def ceiling(palette, half_width, near, far, height):
    above = Builder("ceiling", palette.ceiling)
    above.sheet(
        [
            (-half_width, near, height),
            (half_width, near, height),
            (half_width, far, height),
            (-half_width, far, height),
        ],
    )
    above.finish()
    beams = Builder("beams", palette.beam)
    count = 6
    for index in range(count):
        y = near + (far - near) * (index + 0.5) / count
        beams.box((0, y, height - 0.10), (half_width * 2, 0.17, 0.20))
    for x in (-half_width * 0.42, half_width * 0.42):
        beams.box((x, (near + far) / 2, height - 0.14), (0.23, far - near, 0.28))
    beams.finish(bevel=0.012)


def wall(palette, stretch, height):
    plaster = Builder("plaster", palette.plaster, stretch.frame)
    start = 0.0
    for middle in sorted(stretch.windows):
        left, right = middle - WINDOW_WIDTH / 2, middle + WINDOW_WIDTH / 2
        upright(plaster, start, left, 0, height)
        upright(plaster, left, right, 0, WINDOW_BOTTOM)
        upright(plaster, left, right, WINDOW_TOP, height)
        window(palette, stretch.frame @ Matrix.Translation((middle, 0, 0)))
        start = right
    upright(plaster, start, stretch.length, 0, height)
    plaster.finish()
    panelling(palette, stretch)


def upright(builder, left, right, low, high):
    builder.sheet([(left, 0, low), (right, 0, low), (right, 0, high), (left, 0, high)])


def panelling(palette, stretch):
    """Frame-and-panel wainscot under a cap rail, and a cornice under the ceiling."""
    boards = Builder("wainscot", palette.panel, stretch.frame)
    top = WINDOW_BOTTOM - 0.06 if stretch.windows else WAINSCOT
    boards.box((stretch.length / 2, 0.025, 0.09), (stretch.length, 0.05, 0.18))
    boards.box((stretch.length / 2, 0.02, top - 0.05), (stretch.length, 0.04, 0.10))
    boards.box((stretch.length / 2, 0.035, top + 0.012), (stretch.length, 0.075, 0.028))
    count = max(1, round(stretch.length / 0.62))
    pitch = stretch.length / count
    for index in range(count + 1):
        x = min(max(index * pitch, 0.045), stretch.length - 0.045)
        boards.box((x, 0.019, top / 2 + 0.04), (0.09, 0.038, top - 0.28))
    boards.finish(bevel=0.006)
    fields = Builder("panels", palette.panel, stretch.frame, seed=2)
    for index in range(count):
        middle = (index + 0.5) * pitch
        fields.box((middle, 0.006, top / 2 + 0.04), (pitch - 0.08, 0.012, top - 0.26))
        fields.box((middle, 0.014, top / 2 + 0.04), (pitch - 0.21, 0.022, top - 0.40))
    fields.finish(bevel=0.011)


def window(palette, frame):
    """A casement on the snowy night, with snow on its bars and curtains drawn back."""
    middle = (WINDOW_BOTTOM + WINDOW_TOP) / 2
    height = WINDOW_TOP - WINDOW_BOTTOM
    joinery = Builder("window", palette.panel, frame)
    for side in (-1, 1):
        joinery.box((side * (WINDOW_WIDTH / 2 + 0.03), 0.0, middle), (0.11, 0.09, height + 0.16))
        joinery.box((side * (WINDOW_WIDTH / 2 - 0.045), -0.10, middle), (0.05, 0.05, height))
        joinery.box((side * (WINDOW_WIDTH / 2 + 0.005), -0.09, middle), (0.02, 0.18, height))
        joinery.box((side * WINDOW_WIDTH / 6, -0.10, middle), (0.024, 0.032, height))
    joinery.box((0, -0.10, middle), (0.07, 0.055, height))
    joinery.box((0, 0.0, WINDOW_TOP + 0.05), (WINDOW_WIDTH + 0.17, 0.10, 0.11))
    joinery.box((0, 0.03, WINDOW_BOTTOM - 0.02), (WINDOW_WIDTH + 0.24, 0.26, 0.04))
    joinery.box((0, -0.10, WINDOW_TOP - 0.03), (WINDOW_WIDTH, 0.05, 0.06))
    joinery.box((0, -0.10, WINDOW_BOTTOM + 0.03), (WINDOW_WIDTH, 0.05, 0.06))
    bars = [WINDOW_BOTTOM + height * share for share in (0.27, 0.51, 0.75)]
    for z in bars:
        joinery.box((0, -0.10, z), (WINDOW_WIDTH, 0.032, 0.024))
    joinery.finish(bevel=0.005)
    settled_snow(palette, frame, [WINDOW_BOTTOM + 0.055, *bars])
    outside(palette, frame, middle)
    curtains(palette, frame)


def settled_snow(palette, frame, ledges):
    drifts = Builder("window snow", palette.snow, frame)
    bar = WINDOW_WIDTH / 6
    edge = WINDOW_WIDTH / 2 - 0.07
    panes = [
        (-edge, -bar - 0.012), (-bar + 0.012, -0.035), (0.035, bar - 0.012), (bar + 0.012, edge)
    ]
    for z in ledges:
        for left, right in panes:
            depth = drifts.random.uniform(0.012, 0.034)

            def drift(u, v, left=left, right=right, z=z, depth=depth):
                x = left + u * (right - left)
                sag = depth * (0.35 + 0.65 * abs(2 * u - 1) ** 2.0)
                return Vector((x, -0.125 - 0.012 * math.cos(v * math.pi), z + 0.01 + v * sag))

            drifts.grid(10, 4, drift)
    drifts.finish(smooth=True)


def outside(palette, frame, middle):
    """The night, a little behind the glass so it shifts with the window's bars."""
    view = Builder("night", palette.night, frame)
    view.sheet(
        [
            (-2.4, -1.4, middle - 1.15),
            (2.4, -1.4, middle - 1.15),
            (2.4, -1.4, middle + 1.25),
            (-2.4, -1.4, middle + 1.25),
        ],
    )
    view.finish()


def curtains(palette, frame):
    rail = WINDOW_TOP + 0.17
    pole = Builder("curtain pole", palette.brass, frame)
    reach = WINDOW_WIDTH / 2 + 0.42
    pole.rod((-reach, 0.11, rail), (reach, 0.11, rail), 0.013)
    for side in (-1, 1):
        pole.ball((side * reach, 0.11, rail), 0.028)
    pole.finish(smooth=True)
    drape = Builder("curtains", palette.curtain, frame)
    for side in (-1, 1):
        phase = drape.random.uniform(0, 6)

        def hang(u, v, side=side, phase=phase):
            tied = 1.0 - 0.42 * math.exp(-(((v - 0.42) / 0.17) ** 2))
            x = WINDOW_WIDTH / 2 + 0.36 - u * 0.36 * tied
            fold = math.sin(u * 38 + phase + 0.8 * math.sin(v * 5)) * 0.026 + math.sin(u * 17) * 0.010
            return Vector(
                (side * x, 0.115 + fold * (0.75 + 0.4 * (1 - v)), 0.03 + v * (rail - 0.03))
            )

        drape.grid(110, 40, hang)
    drape.finish(smooth=True)
