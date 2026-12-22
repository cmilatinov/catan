"""The stone fireplace: chimney breast, arch, hearth, mantel and the fire itself."""

import math

from mathutils import Matrix, Vector

import materials
import pictures
from shapes import Builder, lamp, leave_lighting_to_lamps, panel_light, tilted

HALF_BREAST = 1.35
BREAST_DEPTH = 0.60
HEARTH_TOP = 0.18
HEARTH_DEPTH = 0.62
HALF_OPENING = 0.68
SPRING = 0.92
ARCH_RISE = 0.22
VOUSSOIR = 0.21
MANTEL_TOP = 1.58
OUT = (0.0, 1.0, 0.0)

ARCH_RADIUS = (HALF_OPENING**2 + ARCH_RISE**2) / (2 * ARCH_RISE)
ARCH_CENTRE = SPRING + ARCH_RISE - ARCH_RADIUS
ARCH_ANGLE = math.asin(HALF_OPENING / ARCH_RADIUS)


def on_breast(x, z, y=BREAST_DEPTH):
    return Vector((x, y, z))


def on_arch(radius, angle):
    return on_breast(radius * math.sin(angle), ARCH_CENTRE + radius * math.cos(angle))


def build(palette, frame, ceiling):
    breast(palette, frame, ceiling)
    stones(palette, frame, ceiling)
    firebox(palette, frame)
    hearth(palette, frame)
    mantel(palette, frame)
    fire(palette, frame)
    log_basket(palette, frame @ tilted(-1.02, BREAST_DEPTH + 0.34, HEARTH_TOP))
    fire_tools(palette, frame @ tilted(1.06, BREAST_DEPTH + 0.30, HEARTH_TOP))


def breast(palette, frame, ceiling):
    """The mortar behind the stones, open where the fire is."""
    wall = Builder("breast", palette.mortar, frame)
    for side in (-1, 1):
        inner, outer = side * HALF_OPENING, side * HALF_BREAST
        wall.sheet(
            [
                on_breast(inner, 0), on_breast(outer, 0), on_breast(outer, SPRING),
                on_breast(inner, SPRING),
            ],
        )
        wall.sheet(
            [
                on_breast(inner, SPRING), on_breast(outer, SPRING), on_breast(outer, ceiling),
                on_breast(inner, ceiling),
            ],
        )
        wall.sheet(
            [
                on_breast(outer, 0, 0),
                on_breast(outer, 0),
                on_breast(outer, ceiling),
                on_breast(outer, ceiling, 0),
            ],
        )
    steps = 24
    for step in range(steps):
        first, last = (on_arch(ARCH_RADIUS, ARCH_ANGLE * (2 * (step + end) / steps - 1)) for end in (0, 1))
        above_first, above_last = on_breast(first.x, ceiling), on_breast(last.x, ceiling)
        wall.sheet([first, last, above_last, above_first])
        inward = Vector((0, -0.2, 0))
        wall.sheet([first, last, last + inward, first + inward])
    wall.finish()


def stones(palette, frame, ceiling):
    face = Builder("breast stones", palette.stone, frame, seed=4)
    random = face.random
    low = HEARTH_TOP
    while low < ceiling - 0.02:
        high = min(low + random.uniform(0.115, 0.215), ceiling)
        if ceiling - high < 0.08:
            high = ceiling
        clear = opening_half_width((low + high) / 2)
        if clear:
            course(face, -HALF_BREAST, -clear, low, high)
            course(face, clear, HALF_BREAST, low, high)
        else:
            course(face, -HALF_BREAST, HALF_BREAST, low, high)
        low = high
    voussoirs(face)
    face.finish(smooth=True)


def opening_half_width(height):
    """How far the opening and its arch stones reach to each side at a height."""
    if height < SPRING - 0.05:
        return HALF_OPENING
    up = height - ARCH_CENTRE
    outer = ARCH_RADIUS + VOUSSOIR * 0.9
    return math.sqrt(outer**2 - up**2) if up < outer else 0.0


def course(face, left, right, low, high):
    random = face.random
    start = left
    while start < right - 0.01:
        end = start + random.uniform(0.17, 0.46)
        if right - end < 0.13:
            end = right
        quad = [
            on_breast(start, low), on_breast(end, low), on_breast(end, high),
            on_breast(start, high),
        ]
        if high - low > 0.17 and end - start > 0.2 and random.random() < 0.35:
            middle = (low + high) / 2 + random.uniform(-0.02, 0.02)
            split = [on_breast(start, middle), on_breast(end, middle)]
            loose_stone(face, [quad[0], quad[1], split[1], split[0]])
            loose_stone(face, [split[0], split[1], quad[2], quad[3]])
        else:
            loose_stone(face, quad)
        start = end


def loose_stone(face, corners, depth=None):
    random = face.random
    centre = sum(corners, Vector()) / 4
    shrunk = []
    for corner in corners:
        inward = centre - corner
        jitter = Vector((random.uniform(-1, 1), 0, random.uniform(-1, 1))) * 0.008
        shrunk.append(corner + inward.normalized() * 0.009 + jitter)
    face.stone(shrunk, OUT, depth or random.uniform(0.022, 0.058))


def voussoirs(face):
    count = 11
    for index in range(count):
        first, last = (ARCH_ANGLE * 1.03 * (2 * (index + end) / count - 1) for end in (0, 1))
        outer = ARCH_RADIUS + VOUSSOIR * (
            1.16 if index == count // 2 else face.random.uniform(0.93, 1.03)
        )
        corners = [
            on_arch(ARCH_RADIUS - 0.012, first),
            on_arch(ARCH_RADIUS - 0.012, last),
            on_arch(outer, last),
            on_arch(outer, first),
        ]
        loose_stone(face, corners, 0.085 if index == count // 2 else 0.068)


def firebox(palette, frame):
    lining = Builder("firebox", palette.firebrick, frame)
    back, front, top = 0.08, BREAST_DEPTH, 1.45
    narrow = HALF_OPENING * 0.72
    base = HEARTH_TOP
    floor = [
        (-HALF_OPENING, front, base),
        (HALF_OPENING, front, base),
        (narrow, back, base),
        (-narrow, back, base),
    ]
    lining.sheet(floor, (1.3, 0.5))
    lining.sheet(
        [(-narrow, back, base), (narrow, back, base), (narrow, back, top), (-narrow, back, top)],
        (narrow * 2, top - base),
    )
    for side in (-1, 1):
        wall = [
            (side * HALF_OPENING, front, base),
            (side * narrow, back, base),
            (side * narrow, back, top),
            (side * HALF_OPENING, front, top),
        ]
        lining.sheet(wall, (0.55, top - base))
    lining.finish()


def hearth(palette, frame):
    slab = Builder("hearth core", palette.mortar, frame)
    middle = BREAST_DEPTH + HEARTH_DEPTH / 2
    slab.box(
        (0, middle, HEARTH_TOP / 2 - 0.02), (HALF_BREAST * 2 + 0.2, HEARTH_DEPTH, HEARTH_TOP - 0.04)
    )
    slab.finish()
    flags = Builder("hearth stones", palette.stone, frame, seed=2)
    half = HALF_BREAST + 0.12
    front = BREAST_DEPTH + HEARTH_DEPTH
    edges = [-half, -0.78, -0.1, 0.62, half]
    for left, right in zip(edges, edges[1:]):
        left, right = left + 0.006, right - 0.006
        top = [
            (left, front, HEARTH_TOP - 0.035),
            (right, front, HEARTH_TOP - 0.035),
            (right, 0.5, HEARTH_TOP - 0.035),
            (left, 0.5, HEARTH_TOP - 0.035),
        ]
        flags.stone(top, (0, 0, 1), 0.035, 0.004)
        face = [
            (left, front - 0.02, 0.0),
            (right, front - 0.02, 0.0),
            (right, front - 0.02, HEARTH_TOP),
            (left, front - 0.02, HEARTH_TOP),
        ]
        flags.stone(face, OUT, 0.035, 0.006)
    flags.finish(smooth=True)


def mantel(palette, frame):
    shelf = Builder("mantel", palette.beam, frame, seed=3)
    shelf.box((0, BREAST_DEPTH + 0.12, MANTEL_TOP - 0.085), (2.5, 0.30, 0.17))
    for x in (-0.95, 0.95):
        shelf.box((x, BREAST_DEPTH + 0.08, MANTEL_TOP - 0.25), (0.15, 0.19, 0.17))
    shelf.finish(bevel=0.014)
    top = frame @ Matrix.Translation((0, BREAST_DEPTH + 0.12, MANTEL_TOP))
    mantel_clock(palette, top @ tilted(0.0, -0.02, 0))
    for x, height in ((-1.05, 0.19), (-0.94, 0.13), (0.86, 0.15), (1.02, 0.21)):
        candle(palette, top, x, height)
    ornaments = Builder("mantel vases", palette.glaze, top)
    ornaments.lathe((-0.62, 0, 0), VASE)
    ornaments.lathe((0.60, 0, 0), [(radius * 0.8, height * 0.62) for radius, height in VASE])
    ornaments.finish(smooth=True)
    picture = frame @ Matrix.Translation((0, BREAST_DEPTH + 0.08, 2.13))
    painting(palette, picture, 1.1, 0.62)
    picture_light(palette, picture @ Matrix.Translation((0, 0, 0.36)))


VASE = [
    (0.0, 0.0), (0.045, 0.0), (0.075, 0.05), (0.082, 0.10), (0.06, 0.17), (0.03, 0.21),
    (0.028, 0.25), (0.042, 0.27), (0.03, 0.262), (0.0, 0.2),
]


def mantel_clock(palette, frame):
    case = Builder("clock case", palette.panel, frame)
    case.box((0, 0, 0.02), (0.34, 0.14, 0.04))
    case.box((0, 0, 0.13), (0.27, 0.11, 0.20))
    case.box((0, 0, 0.245), (0.31, 0.13, 0.03))
    case.finish(bevel=0.006)
    turned = Matrix.Rotation(math.radians(-90), 4, "X")
    dial = Builder("clock dial", palette.cream, frame)
    dial.lathe((0, 0.057, 0.135), [(0.0, 0.0), (0.072, 0.0)], frame=turned)
    dial.finish()
    trim = Builder("clock trim", palette.brass, frame)
    trim.lathe(
        (0, 0.055, 0.135), [(0.072, 0.0), (0.075, 0.01), (0.083, 0.008), (0.086, 0.0)], frame=turned
    )
    trim.box((0.0, 0.062, 0.158), (0.005, 0.002, 0.045))
    trim.box((0.016, 0.062, 0.135), (0.034, 0.002, 0.005))
    trim.finish()


def candle(palette, frame, x, height):
    stick = Builder("candlestick", palette.brass, frame)
    stick.lathe(
        (x, 0, 0),
        [
            (0.0, 0.0), (0.038, 0.0), (0.036, 0.012), (0.01, 0.022), (0.009, 0.05), (0.022, 0.058),
            (0.022, 0.066), (0.0, 0.066),
        ],
    )
    stick.finish(smooth=True)
    wax = Builder("candle", palette.wax, frame)
    wax.rod((x, 0, 0.064), (x, 0, 0.064 + height), 0.011)
    wax.finish()
    flame = Builder("candle flame", palette.candle_flame, frame)
    top = 0.064 + height + 0.008
    flame.lathe(
        (x, 0, top),
        [(0.0, 0.0), (0.0055, 0.008), (0.0065, 0.015), (0.0035, 0.029), (0.0, 0.042)],
        12,
    )
    leave_lighting_to_lamps(flame.finish(smooth=True))
    lamp("candle light", (frame @ Vector((x, 0.0, top + 0.03))), 0.1, (1.0, 0.58, 0.28), 0.012)


def painting(palette, frame, width, height):
    canvas = Builder("canvas", palette.canvas, frame)
    canvas.sheet(
        [
            (width / 2, 0.012, -height / 2),
            (-width / 2, 0.012, -height / 2),
            (-width / 2, 0.012, height / 2),
            (width / 2, 0.012, height / 2),
        ],
    )
    canvas.finish()
    moulding = Builder("frame", palette.brass, frame)
    for side in (-1, 1):
        moulding.box((side * (width / 2 + 0.02), 0.01, 0), (0.05, 0.05, height + 0.09))
        moulding.box((0, 0.01, side * (height / 2 + 0.02)), (width + 0.09, 0.05, 0.05))
    moulding.finish(bevel=0.012)


def picture_light(palette, frame):
    """A brass hood on an arm that lights the painting below it."""
    hood = Builder("picture light", palette.brass, frame)
    hood.rod((0, 0.0, 0.0), (0, 0.17, 0.05), 0.007)
    hood.rod((-0.17, 0.17, 0.05), (0.17, 0.17, 0.05), 0.020)
    hood.finish(smooth=True)
    down = frame @ Matrix.Translation((0, 0.165, 0.024)) @ Matrix.Rotation(math.radians(-32), 4, "X")
    panel_light("picture lamp", down, 0.32, 0.02, 0.6, (1.0, 0.70, 0.42))


def log(builder, start, end, radius):
    """A knobbly log with closed ends."""
    start, end = Vector(start), Vector(end)
    axis = end - start
    turn = Vector((0, 0, 1)).rotation_difference(axis).to_matrix().to_4x4()
    steps = 14
    random = builder.random
    outline = [(0.0, 0.0)]
    for step in range(steps + 1):
        outline.append((radius * random.uniform(0.88, 1.08), axis.length * step / steps))
    outline.append((0.0, axis.length))
    builder.lathe(start, outline, 18, turn)


def fire(palette, frame):
    base = HEARTH_TOP
    grate = Builder("grate", palette.iron, frame)
    for x in (-0.33, -0.11, 0.11, 0.33):
        grate.rod((x, 0.16, base + 0.07), (x, 0.50, base + 0.07), 0.011)
    for x in (-0.40, 0.40):
        grate.rod((x, 0.53, base), (x, 0.53, base + 0.30), 0.014)
        grate.ball((x, 0.53, base + 0.325), 0.03)
        grate.rod((x, 0.12, base + 0.07), (x, 0.53, base + 0.07), 0.013)
    grate.finish(smooth=True)
    logs = Builder("burning logs", palette.embers, frame, seed=6)
    log(logs, (-0.42, 0.22, base + 0.14), (0.40, 0.25, base + 0.14), 0.068)
    log(logs, (-0.38, 0.42, base + 0.135), (0.43, 0.38, base + 0.135), 0.060)
    log(logs, (-0.30, 0.40, base + 0.235), (0.27, 0.22, base + 0.25), 0.055)
    log(logs, (0.30, 0.41, base + 0.20), (-0.02, 0.20, base + 0.32), 0.042)
    for _ in range(90):
        spread = logs.random.gauss(0, 0.19), logs.random.uniform(0.14, 0.48)
        logs.ball(
            (*spread, base + logs.random.uniform(0.005, 0.03)), logs.random.uniform(0.014, 0.032), 7
        )
    logs.finish(smooth=True).visible_diffuse = False
    flames(frame, base)
    hearth_light(frame, base)


FLAME_BRIGHTNESS = 0.7


def flames(frame, base):
    """Sheets of flame between and in front of the logs, from the back to the front."""
    sheets = [
        {
            "seed": 1, "tongues": 9, "tall": 0.95, "depth": 0.20, "width": 1.10, "height": 0.84,
            "x": 0.02,
        },
        {
            "seed": 2, "tongues": 8, "tall": 0.85, "depth": 0.32, "width": 1.00, "height": 0.72,
            "x": -0.05,
        },
        {
            "seed": 3, "tongues": 7, "tall": 0.80, "depth": 0.455, "width": 0.84, "height": 0.42,
            "x": 0.06,
        },
    ]
    for sheet in sheets:
        glow = pictures.flames(
            sheet["seed"], sheet["tongues"], sheet["tall"]
        ) * FLAME_BRIGHTNESS / len(sheets)
        material = materials.flame(f"flames {sheet['seed']}", pictures.to_image("flames", glow))
        builder = Builder("flames", material, frame)
        left, right = sheet["x"] - sheet["width"] / 2, sheet["x"] + sheet["width"] / 2
        low, y = base + 0.07, sheet["depth"]
        high = low + sheet["height"]
        builder.sheet([(left, y, low), (right, y, low), (right, y, high), (left, y, high)])
        leave_lighting_to_lamps(builder.finish())


FIRE_COLOUR = (1.0, 0.42, 0.14)


def hearth_light(frame, base):
    """The fire's light on the room: one panel facing out and one low light in the logs."""
    outwards = frame @ Matrix.Translation((0, 0.46, base + 0.36)) @ Matrix.Rotation(math.radians(84), 4, "X")
    panel_light("firelight", outwards, 0.8, 0.45, 12.0, FIRE_COLOUR)
    lamp("firelight within", frame @ Vector((0.0, 0.34, base + 0.42)), 3.5, FIRE_COLOUR, 0.10)


def log_basket(palette, frame):
    wood = Builder("firewood", palette.bark, frame, seed=2)
    ends = Builder("firewood ends", palette.cut_wood, frame, seed=2)
    turned = Matrix.Rotation(math.radians(-90), 4, "X")
    rows = [(-0.15, -0.05, 0.05, 0.15), (-0.10, 0.0, 0.10), (-0.05, 0.06), (0.0,)]
    for level, row in enumerate(rows):
        for x in row:
            radius = wood.random.uniform(0.042, 0.052)
            z = 0.055 + level * 0.083
            tip = wood.random.uniform(0.15, 0.19)
            log(wood, (x, -0.2, z), (x, tip, z), radius)
            ends.lathe((x, tip + 0.001, z), [(0.0, 0.0), (radius * 0.86, 0.0)], 18, turned)
    wood.finish(smooth=True)
    ends.finish()
    cradle = Builder("log cradle", palette.iron, frame)
    for y in (-0.14, 0.12):
        cradle.rod((-0.22, y, 0.008), (0.22, y, 0.008), 0.008)
        for x in (-0.22, 0.22):
            cradle.rod((x, y, 0.0), (x, y, 0.36), 0.008)
    cradle.finish(smooth=True)


def fire_tools(palette, frame):
    stand = Builder("fire tools", palette.iron, frame)
    stand.lathe((0, 0, 0), [(0.0, 0.0), (0.10, 0.0), (0.10, 0.015), (0.0, 0.02)])
    stand.rod((0, 0, 0), (0, 0, 0.70), 0.009)
    stand.rod((-0.10, 0, 0.62), (0.10, 0, 0.62), 0.007)
    for x in (-0.09, 0.0, 0.09):
        stand.rod((x, 0.03, 0.08), (x, 0.03, 0.64), 0.006)
    stand.box((-0.09, 0.03, 0.11), (0.09, 0.012, 0.13))
    stand.box((0.09, 0.03, 0.12), (0.075, 0.03, 0.12))
    stand.finish(smooth=True)
    knobs = Builder("fire tool knobs", palette.brass, frame)
    knobs.ball((0, 0, 0.72), 0.024)
    for x in (-0.09, 0.09):
        knobs.ball((x, 0.03, 0.66), 0.014)
    knobs.finish(smooth=True)
