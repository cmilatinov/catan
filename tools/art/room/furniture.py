"""What stands in the room. Every piece faces along its frame's +Y axis."""

import math

from mathutils import Matrix, Vector

from shapes import Builder, lamp, tilted

LAMPLIGHT = (1.0, 0.66, 0.38)


def rug(palette, pattern, frame, size):
    width, depth = size.width, size.depth
    carpet = Builder("rug", pattern, frame)

    def pile(u, v):
        ripple = 0.0015 * math.sin(u * 23 + 2 * math.sin(v * 9))
        return Vector(((u - 0.5) * width, (v - 0.5) * depth, 0.013 + ripple))

    carpet.grid(120, 90, pile)
    carpet.finish(smooth=True)
    fringe = Builder("rug fringe", palette.wool, frame)
    random = fringe.random
    for side in (-1, 1):
        for index in range(int(depth / 0.012)):
            y = -depth / 2 + index * 0.012
            reach = random.uniform(0.045, 0.065)
            start = Vector((side * (width / 2 - 0.004), y, 0.010))
            end = start + Vector((side * reach, random.uniform(-0.012, 0.012), -0.007))
            fringe.rod(start, end, 0.0028, 5)
    fringe.finish()


# The rolled arms of an armchair, as cushions. The left one mirrors this middle.
ARM = Vector((0.355, 0.01, 0.615))
ARM_SIZE = Vector((0.19, 0.78, 0.155))
ARM_ROUNDNESS = 2.6


def arm_front(side, angle):
    """Where a stud of the ring on an arm's rounded front sits on the leather."""
    across, up = 0.75 * math.cos(angle), 0.75 * math.sin(angle)
    left = 1 - abs(across) ** ARM_ROUNDNESS - abs(up) ** ARM_ROUNDNESS
    out = left ** (1 / ARM_ROUNDNESS)
    half = ARM_SIZE / 2
    return Vector((side * ARM.x + across * half.x, ARM.y + out * half.y, ARM.z + up * half.z))


def armchair(palette, frame, pillow):
    """A leather club chair with rolled arms and a wing back."""
    hide = Builder("armchair", palette.leather, frame, seed=round(frame.translation.x * 10))
    hide.cushion((0, 0.0, 0.27), (0.80, 0.76, 0.24), 9)
    hide.cushion((0, 0.06, 0.43), (0.56, 0.66, 0.19), 5, ripple=0.012)
    lean = Matrix.Rotation(math.radians(11), 4, "X")
    hide.cushion((0, -0.33, 0.70), (0.66, 0.19, 0.86), 6, lean)
    hide.cushion((0, -0.235, 0.74), (0.52, 0.15, 0.60), 4, lean, 0.012)
    for side in (-1, 1):
        hide.cushion((side * 0.345, 0.0, 0.42), (0.15, 0.74, 0.40), 7)
        hide.cushion((side * ARM.x, ARM.y, ARM.z), ARM_SIZE, ARM_ROUNDNESS)
        wing = lean @ Matrix.Rotation(math.radians(side * 14), 4, "Z")
        hide.cushion((side * 0.33, -0.27, 0.88), (0.09, 0.28, 0.46), 4, wing)
    hide.finish(smooth=True)
    studs = Builder("armchair studs", palette.brass, frame)
    for side in (-1, 1):
        for step in range(12):
            studs.ball(arm_front(side, math.tau * step / 12), 0.006, 8)
    studs.finish(smooth=True)
    feet = Builder("armchair feet", palette.panel, frame)
    for x in (-0.33, 0.33):
        for y in (-0.31, 0.31):
            feet.lathe((x, y, 0), [(0.0, 0.0), (0.019, 0.0), (0.03, 0.10), (0.034, 0.16)], 14)
    feet.finish(smooth=True)
    soft = Builder("pillow", pillow, frame)
    soft.cushion((0.06, -0.10, 0.66), (0.40, 0.13, 0.38), 3.0, tilted(0, 0, 0, 16, 8), 0.012)
    soft.finish(smooth=True)


def side_table(palette, frame):
    table = Builder("side table", palette.panel, frame)
    table.lathe(
        (0, 0, 0),
        [(0.0, 0.53), (0.23, 0.53), (0.24, 0.54), (0.24, 0.55), (0.23, 0.56), (0.0, 0.56)],
        40,
    )
    table.lathe(
        (0, 0, 0),
        [
            (0.0, 0.14), (0.05, 0.14), (0.03, 0.20), (0.022, 0.32), (0.035, 0.42), (0.02, 0.50),
            (0.06, 0.53),
        ],
        24,
    )
    for step in range(3):
        angle = math.tau * step / 3 + 0.5
        out = Vector((math.cos(angle), math.sin(angle), 0))
        table.rod(Vector((0, 0, 0.17)), out * 0.20 + Vector((0, 0, 0.015)), 0.016)
    table.finish(smooth=True)
    mug = Builder("mug", palette.glaze, frame)
    mug.lathe(
        (0.09, 0.06, 0.56),
        [
            (0.0, 0.0), (0.036, 0.0), (0.040, 0.01), (0.040, 0.088), (0.036, 0.09), (0.035, 0.02),
            (0.0, 0.015),
        ],
    )
    mug.finish(smooth=True)
    reading = Builder("book on table", palette.books, frame, seed=3)
    reading.box((-0.06, -0.02, 0.575), (0.15, 0.21, 0.03), Matrix.Rotation(0.4, 4, "Z"))
    reading.box((-0.055, -0.02, 0.602), (0.13, 0.19, 0.024), Matrix.Rotation(0.1, 4, "Z"))
    reading.finish(bevel=0.003)


def shade(palette, frame, bottom, top, height):
    """A tapered linen shade, open above and below, standing from `frame`."""
    linen = Builder("lampshade", palette.shade, frame)
    linen.lathe((0, 0, 0), [(bottom, 0.0), ((bottom + top) / 2, height / 2), (top, height)], 48)
    linen.finish(smooth=True)


def floor_lamp(palette, frame, watts=9.0):
    stem = Builder("floor lamp", palette.brass, frame)
    stem.lathe(
        (0, 0, 0),
        [
            (0.0, 0.0), (0.15, 0.0), (0.15, 0.015), (0.05, 0.035), (0.013, 0.05), (0.013, 1.36),
            (0.03, 1.38), (0.02, 1.42), (0.0, 1.44),
        ],
    )
    stem.finish(smooth=True)
    shade(palette, frame @ Matrix.Translation((0, 0, 1.30)), 0.23, 0.15, 0.27)
    lamp("floor lamp light", frame @ Vector((0, 0, 1.46)), watts, LAMPLIGHT)


def table_lamp(palette, frame, watts=5.0):
    base = Builder("table lamp", palette.glaze, frame)
    base.lathe(
        (0, 0, 0),
        [
            (0.0, 0.0), (0.06, 0.0), (0.06, 0.012), (0.035, 0.025), (0.07, 0.08), (0.078, 0.13),
            (0.05, 0.19), (0.02, 0.23), (0.012, 0.30), (0.0, 0.30),
        ],
    )
    base.finish(smooth=True)
    shade(palette, frame @ Matrix.Translation((0, 0, 0.27)), 0.165, 0.10, 0.19)
    lamp("table lamp light", frame @ Vector((0, 0, 0.37)), watts, LAMPLIGHT, 0.03)


def sconce(palette, frame, watts=3.2):
    """A shaded wall light; its frame is on the wall, facing out."""
    arm = Builder("sconce", palette.brass, frame)
    arm.lathe(
        (0, 0.0, 0),
        [(0.0, 0.02), (0.045, 0.015), (0.05, 0.0)],
        frame=Matrix.Rotation(math.radians(-90), 4, "X"),
    )
    arm.rod((0, 0.01, 0), (0, 0.12, 0.02), 0.008)
    arm.rod((0, 0.12, 0.01), (0, 0.12, 0.09), 0.011)
    arm.finish(smooth=True)
    shade(palette, frame @ Matrix.Translation((0, 0.12, 0.05)), 0.088, 0.055, 0.13)
    lamp("sconce light", frame @ Vector((0, 0.12, 0.12)), watts, LAMPLIGHT, 0.02)


def bookcase(palette, frame, width, height, games=(), seed=1, depth=0.33):
    """Shelves of books; the shelves numbered in `games` hold board games instead."""
    case = Builder("bookcase", palette.panel, frame, seed)
    board = 0.028
    for side in (-1, 1):
        case.box((side * (width / 2 - board / 2), depth / 2, height / 2), (board, depth, height))
    case.box((0, 0.008, height / 2), (width - board, 0.016, height))
    case.box((0, depth / 2 + 0.012, height + 0.015), (width + 0.06, depth + 0.05, 0.05))
    case.box((0, depth / 2, 0.05), (width - 0.02, depth - 0.02, 0.10))
    count = round((height - 0.1) / 0.36)
    gap = (height - 0.1) / count
    fill = Shelves(palette, frame, seed)
    for index in range(count):
        bottom = 0.1 + index * gap
        case.box((0, depth / 2, bottom + board / 2), (width - board, depth - 0.02, board))
        space = Bay(-width / 2 + board, width / 2 - board, bottom + board, gap - board, depth)
        if index in games:
            fill.games(space)
        else:
            fill.books(space)
    case.finish(bevel=0.004)
    fill.finish()


class Bay:
    """The space over one shelf."""

    def __init__(self, left, right, bottom, height, depth):
        self.left = left
        self.right = right
        self.bottom = bottom
        self.height = height
        self.depth = depth


class Shelves:
    """What fills a bookcase, gathered over all of its shelves."""

    def __init__(self, palette, frame, seed=1):
        self.covers = Builder("books", palette.books, frame, seed)
        self.bands = Builder("book bands", palette.brass, frame, seed)
        self.boxes = Builder("game boxes", palette.boxes, frame, seed)
        self.labels = Builder("game labels", palette.labels, frame, seed)
        self.vases = Builder("shelf vases", palette.glaze, frame, seed)
        self.random = self.covers.random

    def books(self, bay):
        x = bay.left + 0.01
        while x < bay.right - 0.05:
            choice = self.random.random()
            if choice < 0.045 and bay.right - x > 0.24:
                x = self.pile(x, bay)
            elif choice < 0.075 and bay.right - x > 0.24:
                self.vases.lathe(
                    (x + 0.09, bay.depth * 0.55, bay.bottom),
                    [(r * 0.8, z * 0.75) for r, z in VASE],
                    24,
                )
                x += 0.19
            else:
                x = self.run(x, bay)

    def run(self, x, bay):
        """A few upright books of one set, or of any sizes."""
        random = self.random
        matching = random.random() < 0.3
        thick, tall, deep = self.sizes(bay)
        for _ in range(random.randint(3, 9)):
            if not matching:
                thick, tall, deep = self.sizes(bay)
            if x + thick > bay.right - 0.005:
                return bay.right
            front = bay.depth - random.uniform(0.045, 0.06 if matching else 0.09)
            centre = (x + thick / 2, front - deep / 2, bay.bottom + tall / 2)
            self.covers.box(centre, (thick - 0.0015, deep, tall))
            if matching or random.random() < 0.35:
                for share in (0.16, 0.80):
                    band = (centre[0], front + 0.0004, bay.bottom + tall * share)
                    self.bands.box(band, (thick - 0.002, 0.002, 0.006))
            x += thick
        return x + random.choice((0.0, 0.0, 0.012, 0.05))

    def sizes(self, bay):
        random = self.random
        tall = min(random.uniform(0.17, 0.285), bay.height - 0.02)
        return random.uniform(0.018, 0.05), tall, random.uniform(0.14, 0.20)

    def pile(self, x, bay):
        random = self.random
        z = bay.bottom
        for _ in range(random.randint(3, 5)):
            thick = random.uniform(0.02, 0.04)
            size = (random.uniform(0.17, 0.22), random.uniform(0.14, 0.18), thick)
            self.covers.box(
                (x + 0.115, bay.depth * 0.55, z + thick / 2),
                size,
                Matrix.Rotation(random.uniform(-0.12, 0.12), 4, "Z"),
            )
            z += thick
        return x + 0.245

    def games(self, bay):
        """Flat stacks of game boxes, each with a plain label and a badge on its side."""
        random = self.random
        x = bay.left + 0.02
        while bay.right - x > 0.27:
            width = min(random.uniform(0.27, 0.38), bay.right - x - 0.01)
            z = bay.bottom
            while True:
                thick = random.uniform(0.045, 0.085)
                if z + thick > bay.bottom + bay.height - 0.03:
                    break
                self.game_box(
                    Vector((x + width / 2, bay.depth - 0.17, z)), Vector((width, 0.28, thick))
                )
                z += thick + 0.001
                if z > bay.bottom + bay.height * 0.45 and random.random() < 0.3:
                    break
            x += width + random.uniform(0.02, 0.05)

    def game_box(self, foot, size):
        random = self.random
        size = Vector((size.x * random.uniform(0.86, 1.0), size.y, size.z))
        centre = foot + Vector(
            (random.uniform(-0.008, 0.008), random.uniform(-0.012, 0.008), size.z / 2)
        )
        turn = Matrix.Rotation(random.uniform(-0.03, 0.03), 4, "Z")
        self.boxes.box(centre, (size.x, size.y, size.z - 0.002), turn)
        front = centre + Vector((0, size.y / 2 + 0.0008, 0))
        self.labels.box(
            front + Vector((size.x * 0.06, 0, 0)), (size.x * 0.52, 0.002, size.z * 0.42), turn
        )
        badge = tilted(0, 0, 0, -90)
        self.labels.lathe(
            front + Vector((-size.x * 0.36, 0, 0)),
            [(0.0, 0.002), (size.z * 0.27, 0.002), (size.z * 0.27, 0.0)],
            6,
            badge,
        )

    def finish(self):
        self.covers.finish(bevel=0.0025)
        self.bands.finish()
        self.boxes.finish(bevel=0.002)
        self.labels.finish()
        self.vases.finish(smooth=True)


VASE = [
    (0.0, 0.0), (0.05, 0.0), (0.09, 0.06), (0.095, 0.12), (0.07, 0.20), (0.032, 0.25),
    (0.045, 0.29), (0.035, 0.28), (0.0, 0.2),
]


def desk(palette, frame):
    """A writing desk with a lamp, papers and an ink-dark blotter, and its chair."""
    body = Builder("desk", palette.oak, frame)
    body.box((0, 0.36, 0.75), (1.45, 0.70, 0.035))
    for side in (-1, 1):
        body.box((side * 0.50, 0.36, 0.42), (0.38, 0.62, 0.62))
        for z in (0.23, 0.42, 0.61):
            body.box((side * 0.50, 0.675, z), (0.33, 0.018, 0.165))
        for y in (0.09, 0.63):
            for x in (0.33, 0.67):
                body.box((side * x, y, 0.055), (0.05, 0.05, 0.11))
    body.box((0, 0.10, 0.50), (0.66, 0.03, 0.44))
    body.box((0, 0.66, 0.68), (0.62, 0.02, 0.10))
    body.finish(bevel=0.005)
    pulls = Builder("desk pulls", palette.brass, frame)
    for side in (-1, 1):
        for z in (0.23, 0.42, 0.61):
            pulls.ball((side * 0.50, 0.695, z), 0.014)
    pulls.finish(smooth=True)
    papers = Builder("papers", palette.paper, frame)
    for x, y, turn in ((0.02, 0.42, 0.06), (0.10, 0.40, -0.12), (0.36, 0.34, 0.3)):
        papers.box((x, y, 0.770), (0.21, 0.297, 0.002), Matrix.Rotation(turn, 4, "Z"))
    papers.finish()
    volumes = Shelves(palette, frame, seed=9)
    volumes.pile(0.42, Bay(0, 1, 0.768, 0.4, 0.62))
    volumes.finish()
    table_lamp(palette, frame @ tilted(-0.50, 0.30, 0.768))
    wooden_chair(palette, frame @ tilted(0.08, 1.05, 0, turn=192))


def wooden_chair(palette, frame):
    chair = Builder("wooden chair", palette.oak, frame, seed=2)
    chair.cushion((0, 0, 0.45), (0.44, 0.43, 0.045), 8, ripple=0.0)
    for x in (-0.18, 0.18):
        chair.rod((x * 1.12, 0.19, 0), (x, 0.16, 0.44), 0.017)
        chair.rod((x * 1.12, -0.21, 0), (x, -0.17, 0.44), 0.017)
        chair.rod((x, -0.17, 0.44), (x * 1.05, -0.26, 0.96), 0.015)
        chair.rod((x * 1.07, 0.17, 0.2), (x * 1.07, -0.18, 0.2), 0.010)
    chair.rod((-0.2, 0.0, 0.2), (0.2, 0.0, 0.2), 0.010)
    for step in range(5):
        x = -0.12 + step * 0.06
        chair.rod((x, -0.18, 0.46), (x * 1.05, -0.245, 0.88), 0.008)
    chair.cushion((0, -0.255, 0.92), (0.46, 0.035, 0.13), 6, tilted(0, 0, 0, 9), 0.0)
    chair.finish(smooth=True)


def sideboard(palette, frame, width=1.7):
    """A low cupboard with a chess set, a lamp and a stack of games on it."""
    body = Builder("sideboard", palette.oak, frame, seed=4)
    body.box((0, 0.24, 0.84), (width, 0.50, 0.035))
    body.box((0, 0.23, 0.47), (width - 0.06, 0.44, 0.70))
    count = 4
    for index in range(count):
        x = -width / 2 + 0.06 + (index + 0.5) * (width - 0.12) / count
        body.box((x, 0.455, 0.47), ((width - 0.12) / count - 0.02, 0.02, 0.62))
        body.box((x, 0.466, 0.47), ((width - 0.12) / count - 0.12, 0.016, 0.50))
    body.box((0, 0.23, 0.06), (width - 0.12, 0.38, 0.12))
    body.finish(bevel=0.006)
    knobs = Builder("sideboard knobs", palette.brass, frame)
    for index in range(count):
        x = -width / 2 + 0.06 + (index + 0.5) * (width - 0.12) / count
        knobs.ball((x + (0.15 if index % 2 == 0 else -0.15), 0.478, 0.5), 0.013)
    knobs.finish(smooth=True)
    top = frame @ Matrix.Translation((0, 0, 0.858))
    table_lamp(palette, top @ tilted(-width / 2 + 0.25, 0.24, 0))
    chess(palette, top @ tilted(0.02, 0.25, 0, turn=8))
    stack = Shelves(palette, top, seed=21)
    z = 0.0
    for thick in (0.075, 0.062, 0.07, 0.05):
        stack.game_box(Vector((width / 2 - 0.27, 0.24, z)), Vector((0.31, 0.29, thick)))
        z += thick
    stack.finish()


def chess(palette, frame):
    board = Builder("chess board", palette.panel, frame)
    board.box((0, 0, 0.012), (0.40, 0.40, 0.024))
    board.finish(bevel=0.003)
    light = Builder("chess light squares", palette.cream, frame)
    square = 0.045
    for column in range(8):
        for row in range(8):
            if (column + row) % 2:
                light.box(
                    ((column - 3.5) * square, (row - 3.5) * square, 0.0243),
                    (square, square, 0.0012),
                )
    light.finish()
    for name, material, rows in (("light", palette.cream, (0, 1)), ("dark", palette.panel, (7, 6))):
        men = Builder(f"chessmen {name}", material, frame)
        for row in rows:
            for column in range(8):
                tall = 1.0 if row in (1, 6) else 1.35 + 0.14 * min(column, 7 - column)
                outline = [
                    (0.0, 0.0), (0.015, 0.0), (0.015, 0.006), (0.007, 0.014), (0.006, 0.030),
                    (0.011, 0.034), (0.010, 0.044), (0.0, 0.050),
                ]
                foot = ((column - 3.5) * square, (row - 3.5) * square, 0.025)
                men.lathe(foot, [(radius, height * tall) for radius, height in outline], 14)
        men.finish(smooth=True)


def plant(palette, frame, seed=1):
    """A leafy pot plant."""
    pot = Builder("plant pot", palette.cream, frame)
    pot.lathe(
        (0, 0, 0),
        [(0.0, 0.0), (0.12, 0.0), (0.17, 0.28), (0.18, 0.31), (0.16, 0.31), (0.155, 0.27)],
    )
    pot.finish(smooth=True)
    soil = Builder("soil", palette.soil, frame)
    soil.lathe((0, 0, 0.27), [(0.0, 0.0), (0.156, 0.0)])
    soil.finish()
    leaves = Builder("leaves", palette.leaf, frame, seed)
    random = leaves.random
    for index in range(34):
        turn = index * 2.4 + random.uniform(-0.3, 0.3)
        reach = random.uniform(0.35, 0.78)
        rise = random.uniform(0.55, 1.0) * (1.25 - reach)
        width = random.uniform(0.045, 0.075)

        def blade(u, v, turn=turn, reach=reach, rise=rise, width=width):
            along = v * reach
            z = 0.28 + rise * 1.5 * (v - 0.62 * v**2.6)
            spread = width * math.sin(math.pi * min(1.0, max(0.03, (v - 0.35) / 0.65))) + 0.004
            side = (u - 0.5) * 2 * spread
            point = Vector((along * 0.75, side, z + abs(u - 0.5) * spread * 0.9))
            return Matrix.Rotation(turn, 3, "Z") @ point

        leaves.grid(4, 16, blade)
    leaves.finish(smooth=True)


def dartboard(palette, frame):
    """On the wall, in a wooden surround; its frame faces out of the wall."""
    flat = tilted(0, 0, 0, -90)
    surround = Builder("dartboard surround", palette.panel, frame)
    surround.lathe((0, 0, 0), [(0.33, 0.0), (0.33, 0.03), (0.23, 0.035), (0.0, 0.035)], 48, flat)
    surround.finish(bevel=0.004)
    for name, material, shift in (("dark", palette.soil, 0), ("light", palette.paper, 1)):
        wedges = Builder(f"dartboard {name}", material, frame)
        for index in range(shift, 20, 2):
            span = [math.tau * (index + end) / 20 for end in (0, 1)]
            rim = [Vector((0.19 * math.cos(angle), 0.037, 0.19 * math.sin(angle))) for angle in span]
            hub = [Vector((0.02 * math.cos(angle), 0.037, 0.02 * math.sin(angle))) for angle in span]
            wedges.sheet([hub[0], rim[0], rim[1], hub[1]])
        wedges.finish()
    ring = Builder("dartboard rings", palette.boxes, frame)
    for radius in (0.185, 0.115, 0.012):
        ring.lathe(
            (0, 0, 0), [(radius - 0.006, 0.038), (radius, 0.039), (radius + 0.006, 0.038)], 48, flat
        )
    ring.finish()
