"""One 3D scene for each terrain, seen from straight above."""

import math

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from shapes import (
    Part,
    ball,
    box,
    fbm,
    grid,
    hex_distance,
    joined,
    lathe,
    lumpy_ball,
    mix,
    noise,
    rgb,
    smoothstep,
    spread,
)

# The cream frame starts here, in apothems from the centre.
FRAME_START = 0.905
CREAM = rgb("#efe2bd")
# The number token's radius on the tile.
TOKEN_RADIUS = 0.29


def frame(stage):
    """The cream frame: flat to the tile's edge and rounded down to the ground inside."""
    apothems = [FRAME_START + step for step in (-0.025, -0.009, 0.0, 0.007, 0.017, 0.030, 0.1, 0.8)]
    heights = [-0.06, -0.012, 0.008, 0.016, 0.0205, 0.022, 0.022, 0.022]
    points, faces = lathe(apothems, heights, 6)
    points = points @ np.array([[0, 1, 0], [-1, 0, 0], [0, 0, 1]])
    stage.add(Part.new(points, faces, CREAM, 0.72, smooth=False))


def ground(stage, height, colour, roughness=0.92, cells=520):
    x, y, faces = grid(-1.0, 1.0, cells, cells)
    z = height(x, y) if callable(height) else np.full(x.shape, height)
    inside = hex_distance(x, y) < 0.93
    faces = faces[inside[faces].all(axis=1)]
    tones = colour(x, y, z) if callable(colour) else colour
    stage.add(Part.new(np.column_stack([x, y, z]), faces, tones, roughness))


def within(limit, clear=0.0):
    return lambda x, y: hex_distance(x, y) < limit and math.hypot(x, y) > clear


# Forest ---------------------------------------------------------------------------------


def conifer(rng, tone):
    """A spruce: tiers of drooping boughs, lighter at their tips."""
    parts = []
    tiers = 7
    for tier in range(tiers):
        level = tier / (tiers - 1)
        boughs = 13 - tier
        sides = boughs * 6
        radius = 1.0 - 0.86 * level
        angles = np.arange(sides) * math.tau / sides
        reach = np.repeat(rng.uniform(0.86, 1.08, boughs), 6)
        tooth = np.abs(((angles * boughs / math.tau) % 1.0) - 0.5) * 2.0
        wobble = (1.0 - 0.34 * tooth**1.3) * reach
        points, faces = lathe(
            [0.02, radius * 0.45, radius * 0.8, radius],
            [0.55 + 1.9 * level, 0.38 + 1.9 * level, 0.18 + 1.85 * level, 1.8 * level],
            sides,
            wobble,
        )
        points[:, 2] -= 0.1 * np.concatenate([tooth * r for r in (0.0, 0.5, 0.9, 1.0)])
        out = np.repeat([0.0, 0.4, 0.8, 1.0], sides)
        light = (0.62 + 0.5 * level) * (0.72 + 0.55 * out**2)
        part = Part.new(points, faces, tone * light[:, None], 0.88)
        parts.append(part.placed((0, 0, 0), turn=rng.uniform(0, math.tau)))
    return joined(parts)


def broadleaf(rng, tone):
    """A round crown of leafy clumps with small leaf tufts on them."""
    parts = []
    for index in range(26):
        slope = math.sqrt((index + 0.5) / 26.0)
        angle = index * 2.39996 + rng.uniform(-0.3, 0.3)
        at = np.array([math.cos(angle) * slope * 0.72, math.sin(angle) * slope * 0.72, 0.0])
        at[2] = 0.62 + 0.62 * math.sqrt(max(0.0, 1.0 - slope**2))
        points, faces = lumpy_ball(rng, 3, 0.55, 3.2)
        shade = (0.66 + 0.42 * points[:, 2].clip(0, 1)) * rng.uniform(0.86, 1.14)
        colour = tone * shade[:, None] * (1.0 - 0.25 * slope**2)
        parts.append(Part.new(points, faces, colour, 0.85).placed(at, scale=rng.uniform(0.25, 0.36)))
    for _ in range(170):
        angle, slope = rng.uniform(0, math.tau), math.sqrt(rng.uniform(0, 1))
        at = (math.cos(angle) * slope * 0.98, math.sin(angle) * slope * 0.98, 0.72 + 0.86 * math.sqrt(1 - slope**2 * 0.9))
        points, faces = ball(1)
        part = Part.new(points, faces, tone * rng.uniform(0.85, 1.35), 0.82)
        parts.append(part.placed(at, turn=angle, scale=(0.085, 0.05, 0.03), lean=slope * 0.9))
    return joined(parts)


def forest(stage, rng):
    def floor(x, y, _):
        tone = mix(rgb("#48632c"), rgb("#738a40"), smoothstep(-0.4, 0.5, fbm(x, y, 3, 5.0)))
        return mix(tone, rgb("#6a5a35"), 0.5 * smoothstep(0.1, 0.6, fbm(x, y, 9, 9.0)))

    ground(stage, lambda x, y: -0.02 + 0.012 * fbm(x, y, 4, 8.0), floor)
    pines = [conifer(rng, rgb(code)) for code in ("#56a87b", "#4c9b64", "#68b679", "#4c9d8c")]
    crowns = [broadleaf(rng, rgb(code)) for code in ("#5f9f3f", "#4c8f3c", "#7fb045", "#a3ae45")]
    for x, y in spread(rng, 135, 0.108, within(0.83, TOKEN_RADIUS + 0.03)):
        room = (0.892 - hex_distance(x, y)) * 0.866
        grove = fbm(x, y, 21, 1.6, 2) + rng.uniform(-0.25, 0.25)
        kinds = pines if grove > -0.02 else crowns
        weights = [0.32, 0.32, 0.22, 0.14] if kinds is pines else [0.38, 0.34, 0.2, 0.08]
        tree = kinds[int(rng.choice(4, p=weights))]
        size = min(rng.uniform(0.078, 0.120), room)
        lean = rng.uniform(-0.05, 0.05)
        stage.add(tree.placed((x, y, -0.03), rng.uniform(0, math.tau), size, lean, lean, rng.uniform(0.85, 1.15)))
    bushes(stage, rng, 260, within(0.88), ("#4c7a34", "#5e8436", "#3a6a34"), (0.013, 0.032))


def bushes(stage, rng, count, inside, codes, sizes):
    kinds = []
    for code in codes:
        points, faces = lumpy_ball(rng, 3, 0.6, 2.8)
        shade = 0.7 + 0.45 * points[:, 2].clip(0, 1)
        kinds.append(Part.new(points, faces, rgb(code) * shade[:, None], 0.88))
    for x, y in spread(rng, count, sizes[0] * 1.6, inside):
        kind = kinds[int(rng.integers(len(kinds)))]
        size = rng.uniform(*sizes)
        stage.add(kind.placed((x, y, -0.015), rng.uniform(0, 6.28), size, tint=rng.uniform(0.85, 1.15)))


# Wheat ----------------------------------------------------------------------------------


def wheat_ear():
    """An ear lying along X: two rows of grains with a bright tip."""
    parts = []
    points, faces = ball(1)
    for step in range(6):
        for side in (-1, 1):
            colour = mix(rgb("#d99a1f"), rgb("#f6cf62"), step / 5.0)
            grain = Part.new(points, faces, colour, 0.7)
            at = (step * 0.3 - 0.75, side * 0.14, 0.1)
            parts.append(grain.placed(at, turn=side * 0.45, scale=(0.25, 0.13, 0.13)))
    return joined(parts)


def wheat(stage, rng):
    """Three parcels with their own row directions, parted by grassy paths."""
    middle = np.array([0.06, 0.02])
    arms = np.array([1.35, 3.60, 5.45])
    rows = [0.35, 1.45, -0.6]
    tones = [rgb("#edb032"), rgb("#dba02a"), rgb("#f3c254")]

    def parcel(x, y):
        angle = np.arctan2(y - middle[1], x - middle[0]) + 0.16 * noise(x * 2.2, y * 2.2, 5)
        angle = np.mod(angle - arms[0], math.tau) + arms[0]
        return (angle > arms[1]).astype(int) + (angle > arms[2]).astype(int)

    def path(x, y):
        angle = np.arctan2(y - middle[1], x - middle[0]) + 0.16 * noise(x * 2.2, y * 2.2, 5)
        away = np.abs(np.mod(angle[..., None] - arms + math.pi, math.tau) - math.pi)
        return np.sin(np.minimum(away.min(axis=-1), 1.5)) * np.hypot(x - middle[0], y - middle[1])

    def floor(x, y, _):
        soil = mix(rgb("#bd8a2a"), rgb("#d49f3a"), smoothstep(-0.5, 0.5, fbm(x, y, 8, 12.0)))
        grass = mix(rgb("#8a9038"), rgb("#a59b48"), smoothstep(-0.4, 0.4, fbm(x, y, 2, 14.0)))
        return mix(grass, soil, smoothstep(0.018, 0.030, path(x, y)))

    ground(stage, lambda x, y: -0.03 + 0.006 * fbm(x, y, 6, 10.0), floor)
    ear, plump = wheat_ear(), np.array([0.020, 0.031, 0.020])
    spacing, step = 0.036, 0.019
    lines = np.arange(-1.2, 1.2, spacing)
    along = np.arange(-1.2, 1.2, step)
    for index, (turn, tone) in enumerate(zip(rows, tones)):
        u, v = np.meshgrid(along, lines)
        u = (u + rng.uniform(-0.4, 0.4, u.shape) * step).ravel()
        v = (v + rng.uniform(-0.17, 0.17, v.shape) * spacing).ravel()
        v = v + 0.035 * np.sin(u * 3.1 + index) + 0.012 * np.sin(u * 7.0 + index * 2)
        x = u * math.cos(turn) - v * math.sin(turn)
        y = u * math.sin(turn) + v * math.cos(turn)
        keep = (hex_distance(x, y) < 0.882) & (path(x, y) > 0.030) & (parcel(x, y) == index)
        wind = fbm(x, y, 40, 2.3, 3)
        for px, py, gust in zip(x[keep], y[keep], wind[keep]):
            shade = 0.93 + 0.55 * gust + rng.uniform(-0.09, 0.09)
            heading = turn + 0.5 * gust + rng.uniform(-0.35, 0.35)
            at = (px, py, 0.02 + 0.02 * gust + rng.uniform(-0.004, 0.004))
            tint = tone / rgb("#e0a12c") * shade
            stage.add(ear.placed(at, heading, plump * rng.uniform(0.9, 1.15), lean=-0.25, tint=tint))
    for x, y, turn in [(0.17, -0.60, 0.5), (-0.60, 0.34, 1.9), (0.52, 0.36, 0.2)]:
        stage.add(hay_bale(rng).placed((x, y, 0.02), turn, 0.062))


def hay_bale(rng):
    """A round bale on its side, wound with straw and tied twice."""
    sides, rings = 40, 25
    z = np.linspace(-1.0, 1.0, rings)
    radii = np.where(np.abs(z) > 0.96, 0.90, 1.0) + rng.uniform(-0.03, 0.03, rings)
    points, faces = lathe(np.append(np.insert(radii, 0, 0.02), 0.02), np.append(np.insert(z, 0, -1), 1), sides)
    shade = 0.92 + 0.2 * noise(points[:, 0] * 2, points[:, 2] * 22, 77)
    colour = rgb("#f0cf7c") * shade[:, None]
    colour[np.isclose(np.abs(points[:, 2]), z[17], atol=0.03)] = rgb("#8a5a24")
    points = points[:, [2, 0, 1]] * np.array([1.25, 1.0, 1.0]) + np.array([0, 0, 0.8])
    return Part.new(points, faces, colour, 0.85)


# Pasture --------------------------------------------------------------------------------


def sheep(rng):
    """A sheep facing +X: a woolly body, a dark head with ears and a stub of tail."""
    parts = []
    wool = rgb("#f6f0e2")
    for index in range(90):
        height = 1.0 - (index + 0.5) / 90.0
        around = index * 2.39996
        out = math.sqrt(1.0 - height**2)
        at = (math.cos(around) * out * 0.92, math.sin(around) * out * 0.60, 0.55 + height * 0.55)
        points, faces = lumpy_ball(rng, 2, 0.35, 2.0)
        tone = wool * rng.uniform(0.86, 1.04) * (0.8 + 0.2 * height)
        parts.append(Part.new(points, faces, tone, 0.95).placed(at, scale=rng.uniform(0.14, 0.2)))
    points, faces = ball(3)
    dark = Part.new(points, faces, rgb("#3a312c"), 0.6)
    parts.append(dark.placed((1.10, 0, 0.85), scale=(0.34, 0.21, 0.24)))
    for side in (-1, 1):
        parts.append(dark.placed((0.93, side * 0.26, 0.95), side * 1.1, (0.19, 0.075, 0.06)))
    parts.append(Part.new(points, faces, wool, 0.95).placed((0.90, 0, 1.03), scale=(0.17, 0.19, 0.15)))
    parts.append(Part.new(points, faces, wool, 0.95).placed((-1.0, 0, 0.72), scale=(0.17, 0.1, 0.1)))
    return joined(parts)


def grass_tuft(rng, tone):
    parts = []
    for _ in range(9):
        length = rng.uniform(0.7, 1.2)
        points = [[0, -0.13, 0], [0, 0.13, 0], [length * 0.6, 0.09, 0.75], [length * 0.6, -0.09, 0.75], [length, 0, 0.85]]
        colour = np.outer([1.0, 1.0, 1.3, 1.3, 1.6], tone)
        blade = Part.new(points, [[0, 1, 2], [0, 2, 3], [3, 2, 4]], colour, 0.8)
        parts.append(blade.placed((0, 0, 0), rng.uniform(0, math.tau)))
    return joined(parts)


def fence(stage, rng, corners, gap=0.105):
    """Posts and two rails along the line through `corners`."""
    wood = rgb("#a97c4c")
    for start, end in zip(corners[:-1], corners[1:]):
        start, end = np.array(start), np.array(end)
        length = np.linalg.norm(end - start)
        posts = max(1, round(length / gap))
        turn = math.atan2(end[1] - start[1], end[0] - start[0])
        for index in range(posts + 1):
            at = start + (end - start) * index / posts
            post = box((0.026, 0.026, 0.075), wood * rng.uniform(0.85, 1.1), 0.8)
            stage.add(post.placed((*at, -0.02), turn + rng.uniform(-0.15, 0.15)))
        for offset, height in ((-0.012, 0.028), (0.010, 0.040)):
            for index in range(posts):
                at = start + (end - start) * (index + 0.5) / posts
                side = np.array([-math.sin(turn), math.cos(turn)]) * offset
                rail = box((length / posts * 1.04, 0.013, 0.012), wood * rng.uniform(0.95, 1.3), 0.8)
                stage.add(rail.placed((*(at + side), height), turn + rng.uniform(-0.03, 0.03)))


def pasture(stage, rng):
    def meadow(x, y, _):
        tone = mix(rgb("#6fa83a"), rgb("#9cc455"), smoothstep(-0.45, 0.45, fbm(x, y, 11, 2.4)))
        return mix(tone, rgb("#b9cf68"), 0.5 * smoothstep(0.15, 0.6, fbm(x, y, 12, 6.0)))

    ground(stage, lambda x, y: -0.02 + 0.02 * fbm(x, y, 14, 2.5) + 0.004 * fbm(x, y, 15, 30.0), meadow)
    line = [(-0.765, -0.10), (-0.42, -0.36), (-0.02, -0.47), (0.36, -0.42), (0.765, -0.18)]
    fence(stage, rng, line)
    flock = [(-0.46, 0.34, 0.4), (0.10, 0.60, 2.9), (0.55, 0.22, 4.3), (-0.20, 0.52, 5.4), (0.40, 0.47, 1.0), (-0.57, 0.07, 1.9), (-0.16, -0.68, 0.3)]
    for x, y, turn in flock:
        stage.add(sheep(rng).placed((x, y, -0.01), turn, rng.uniform(0.066, 0.076)))
    clear = lambda x, y: hex_distance(x, y) < 0.87 and all(math.hypot(x - sx, y - sy) > 0.10 for sx, sy, _ in flock)
    tufts = [grass_tuft(rng, rgb(code)) for code in ("#7fb441", "#a3cb58", "#5f9a34", "#8dbd4a")]
    for x, y in spread(rng, 1500, 0.014, clear):
        tuft = tufts[int(rng.integers(4))]
        size = rng.uniform(0.012, 0.021)
        shade = 0.9 + 0.35 * float(fbm(x, y, 11, 2.4)) + rng.uniform(-0.08, 0.08)
        stage.add(tuft.placed((x, y, -0.018), 0, size, tint=shade))
    shrubs = lambda x, y: clear(x, y) and hex_distance(x, y) < 0.82 and hex_distance(x, y) > 0.62 and y < -0.45
    bushes(stage, rng, 9, shrubs, ("#4d8a35", "#5b9638"), (0.045, 0.07))
    points, faces = ball(1)
    for x, y in spread(rng, 60, 0.03, lambda x, y: clear(x, y) and fbm(x, y, 31, 3.0) > 0.12):
        tone = rgb("#fff6df") if rng.random() < 0.6 else rgb("#f2cf4a")
        stage.add(Part.new(points, faces, tone, 0.7).placed((x, y, 0.006), scale=(0.008, 0.008, 0.005)))


# Brick ----------------------------------------------------------------------------------


def brick_stack(rng, columns, rows, layers):
    """A stack of bricks in crossed layers; one brick is 2 by 1."""
    parts = []
    codes = ("#b9502f", "#c65f38", "#a5432a", "#d27348")
    for layer in range(layers):
        crossed = layer % 2 == 1
        wide, deep = (columns, rows) if not crossed else (rows * 2, columns // 2)
        for i in range(wide):
            for j in range(deep):
                if layer == layers - 1 and rng.random() < 0.22:
                    continue
                at = np.array([(i + 0.5 - wide / 2) * 1.0, (j + 0.5 - deep / 2) * 2.0])
                if crossed:
                    at = np.array([at[1], at[0]])
                tone = rgb(codes[int(rng.integers(4))]) * rng.uniform(0.9, 1.15)
                brick = box((0.90, 1.88, 0.62), tone, 0.8, 0.2)
                turn = (math.pi / 2 if crossed else 0.0) + rng.uniform(-0.03, 0.03)
                parts.append(brick.placed((*at, layer * 0.64), turn))
    return joined(parts)


def brick(stage, rng):
    """A clay pit in terraces around the middle, with stacks of fired bricks."""

    def depth(x, y):
        bowl = np.hypot(x * 0.95, y * 1.05) + 0.17 * fbm(x, y, 51, 1.7, 3)
        return np.clip((bowl - 0.30) / 0.52, 0.0, 1.0) * 5.0

    def terraces(x, y):
        level = depth(x, y)
        step = np.floor(level) + smoothstep(0.80, 0.98, level - np.floor(level))
        rough = 0.006 * fbm(x, y, 53, 11.0) + 0.0025 * fbm(x, y, 54, 45.0, 3)
        return -0.16 + step * 0.031 + rough

    def clay(x, y, _):
        level = depth(x, y)
        bands = np.array([rgb(code) for code in ("#cd7a4d", "#bf6239", "#b0522f", "#c26a41", "#a84c2d", "#b85c36")])
        tone = bands[np.floor(level).astype(int).clip(0, 5)]
        wall = smoothstep(0.78, 0.86, level % 1.0)
        tone = mix(tone, rgb("#7c3220"), 0.75 * wall)
        lip = smoothstep(0.0, 0.03, level % 1.0) * (1 - smoothstep(0.03, 0.16, level % 1.0))
        tone = mix(tone, rgb("#e09a68"), 0.55 * lip * (level > 0.9))
        return tone * (1.0 + 0.20 * fbm(x, y, 55, 7.0))[:, None]

    ground(stage, terraces, clay, 0.9, 760)
    height = lambda x, y: float(terraces(np.array([x]), np.array([y]))[0])
    stacks = [(-0.44, 0.36, 0.5, 6, 3, 4), (0.50, 0.26, -0.35, 4, 2, 5), (0.20, -0.58, 0.15, 6, 3, 4), (-0.50, -0.27, 1.2, 4, 2, 3), (0.12, 0.62, 0.05, 4, 2, 3)]
    for x, y, turn, columns, rows, layers in stacks:
        stage.add(brick_stack(rng, columns, rows, layers).placed((x, y, height(x, y)), turn, 0.036))
    away = lambda x, y: hex_distance(x, y) < 0.85 and all(math.hypot(x - s[0], y - s[1]) > 0.17 for s in stacks)
    for x, y in spread(rng, 26, 0.07, lambda x, y: away(x, y) and math.hypot(x, y) > TOKEN_RADIUS):
        tone = rgb("#c4623a") * rng.uniform(0.85, 1.2)
        brick_part = box((0.034, 0.068, 0.024), tone, 0.8, 0.2)
        stage.add(brick_part.placed((x, y, height(x, y)), rng.uniform(0, 6.28)))
    for x, y in spread(rng, 130, 0.02, away):
        stone_part = rock(rng, rgb("#9c4a2e") * rng.uniform(0.8, 1.3))
        stage.add(stone_part.placed((x, y, height(x, y)), 0, rng.uniform(0.006, 0.015)))


def rock(rng, tone, subdivisions=1):
    points, faces = ball(subdivisions)
    points = points * (1.0 + rng.uniform(-0.28, 0.28, len(points)))[:, None]
    points = points * np.array([1.0, rng.uniform(0.6, 0.95), 0.75])
    turn = rng.uniform(0, math.tau)
    return Part.new(points, faces, tone, 0.8, smooth=False).placed((0, 0, 0.2), turn)


# Stone ----------------------------------------------------------------------------------


def ridge_lines(rng):
    """Crest segments of a mountain ring: peaks, the saddles between them, and spurs.

    Each row holds a start and an end as x, y and height.
    """
    peaks = [(-0.58, 0.36, 0.31), (-0.16, 0.50, 0.17), (0.20, 0.68, 0.30), (0.52, 0.36, 0.22), (0.64, -0.08, 0.31), (0.34, -0.46, 0.19), (0.05, -0.70, 0.28), (-0.38, -0.42, 0.32), (-0.68, -0.10, 0.18)]
    peaks = [np.array(peak) for peak in peaks]
    lines = []
    for peak, following in zip(peaks, peaks[1:] + peaks[:1]):
        saddle = (peak + following) / 2
        saddle[:2] += rng.uniform(-0.06, 0.06, 2)
        saddle[2] = 0.52 * min(peak[2], following[2])
        lines += [(peak, saddle), (saddle, following)]
    for peak in peaks:
        outward = math.atan2(peak[1], peak[0])
        for turn in (-0.9, 0.1, 1.0, math.pi + rng.uniform(-0.4, 0.4)):
            heading = outward + turn + rng.uniform(-0.25, 0.25)
            length = rng.uniform(0.22, 0.32)
            bend = peak + np.array([math.cos(heading) * length * 0.5, math.sin(heading) * length * 0.5, -0.42 * peak[2]])
            heading += rng.uniform(-0.6, 0.6)
            foot = bend + np.array([math.cos(heading) * length * 0.6, math.sin(heading) * length * 0.6, 0.0])
            foot[2] = 0.0
            lines += [(peak, bend), (bend, foot)]
    return np.array(lines)


def ridge_surface(lines, x, y):
    """The mountains' height at points, and which side of its nearest crest each lies on."""
    start, along = lines[:, 0], lines[:, 1] - lines[:, 0]
    dx, dy = x[:, None] - start[:, 0], y[:, None] - start[:, 1]
    share = (dx * along[:, 0] + dy * along[:, 1]) / (along[:, 0] ** 2 + along[:, 1] ** 2)
    share = np.clip(share, 0.0, 1.0)
    away = np.hypot(dx - share * along[:, 0], dy - share * along[:, 1])
    heights = start[:, 2] + share * along[:, 2] - away * 1.25
    crest = heights.argmax(axis=1)
    rows = np.arange(len(x))
    side = along[crest, 0] * dy[rows, crest] - along[crest, 1] * dx[rows, crest]
    return np.maximum(heights[rows, crest], 0.0), np.sign(side)


def stone(stage, rng):
    """A ring of faceted, snowy ridges around a valley of scree."""

    def scree(x, y, _):
        tone = mix(rgb("#6d7680"), rgb("#8f969b"), smoothstep(-0.4, 0.4, fbm(x, y, 66, 8.0)))
        return mix(tone, rgb("#7b8272"), 0.6 * smoothstep(0.0, 0.5, fbm(x, y, 65, 3.0)))

    ground(stage, lambda x, y: -0.03 + 0.012 * fbm(x, y, 64, 14.0), scree, 0.9)
    lines = ridge_lines(rng)
    crests = [start + (end - start) * share for start, end in lines for share in np.linspace(0, 1, 7)]
    crests = np.array(crests)[:, :2]
    between = spread(rng, 2200, 0.027, lambda x, y: np.hypot(*(crests - (x, y)).T).min() > 0.022, 30)
    points = np.concatenate([crests, np.array(between)])
    flat = [Vector(point) for point in points]
    points, _, faces, *_ = delaunay_2d_cdt(flat, [], [], 0, 1e-4)
    points = np.array([point[:] for point in points])
    faces = np.array([face for face in faces if len(face) == 3])
    height, _ = ridge_surface(lines, points[:, 0], points[:, 1])
    height *= 1.0 - 0.95 * smoothstep(0.78, 0.89, hex_distance(points[:, 0], points[:, 1]))
    height += rng.uniform(-0.010, 0.010, len(points)) * (height > 0.02) - 0.045 * (height < 0.012)

    corners = np.column_stack([points, height - 0.02])[faces]
    middle = corners.mean(axis=1)
    _, side = ridge_surface(lines, middle[:, 0], middle[:, 1])
    lit = (side > 0) * 1.0
    level = np.clip(middle[:, 2] / 0.22, 0.0, 1.0)
    rock_tone = mix(rgb("#66707f"), rgb("#aab3be"), lit) * (0.72 + 0.34 * level)[:, None]
    snow_tone = mix(rgb("#cad6e5"), rgb("#f5f8fc"), lit)
    snowy = middle[:, 2] + rng.uniform(-0.022, 0.022, len(faces)) > 0.125
    tones = np.where(snowy[:, None], snow_tone, rock_tone) * rng.uniform(0.93, 1.05, (len(faces), 1))
    corners = corners.reshape(-1, 3)
    order = np.arange(len(corners)).reshape(-1, 3)
    stage.add(Part.new(corners, order, np.repeat(tones, 3, axis=0), 0.8, smooth=False))
    for x, y in spread(rng, 260, 0.024, within(0.885)):
        if ridge_surface(lines, np.array([x]), np.array([y]))[0][0] < 0.02:
            tone = rgb("#8d949c") * rng.uniform(0.7, 1.25)
            stage.add(rock(rng, tone).placed((x, y, -0.025), 0, rng.uniform(0.008, 0.028)))


# Desert ---------------------------------------------------------------------------------


def cactus(rng):
    """A saguaro seen from above: a ribbed column and two raised arms."""
    parts = []
    green = rgb("#5f8a4a")

    def column(radius, tall):
        ribs = 10
        wobble = 1.0 + 0.16 * np.cos(np.arange(ribs * 4) * math.tau / 4)
        points, faces = lathe([radius, radius, radius * 0.8, radius * 0.4, 0.001], [0, tall - radius * 0.7, tall - radius * 0.2, tall, tall + radius * 0.05], ribs * 4, wobble)
        light = np.tile(0.75 + 0.4 * (wobble - 0.84) / 0.32, 5)
        return Part.new(points, faces, green * light[:, None], 0.75)

    parts.append(column(0.42, 2.2))
    for side in (-1, 1):
        points, faces = ball(2)
        parts.append(Part.new(points, faces, green, 0.75).placed((side * 0.6, 0, 1.0), scale=(0.5, 0.2, 0.2)))
        parts.append(column(0.26, 0.8 + 0.2 * side).placed((side * 1.0, 0, 0.9)))
    return joined(parts).placed((0, 0, 0), rng.uniform(0, math.tau))


def desert(stage, rng):
    def wave(x, y):
        across = x * 0.42 + y * 0.91 + 0.16 * fbm(x, y, 71, 1.5, 3)
        return (across * 2.9 + 0.35) % 1.0

    def height(x, y):
        phase = wave(x, y)
        rise = np.where(phase < 0.76, smoothstep(0.0, 0.76, phase), 1.0 - smoothstep(0.76, 1.0, phase))
        strength = 0.55 + 0.45 * smoothstep(-0.3, 0.3, fbm(x, y, 72, 1.8, 2))
        ripple = np.sin((x * 0.75 + y * 0.66 + 0.06 * fbm(x, y, 73, 4.0)) * 150.0)
        edge = 1.0 - smoothstep(0.79, 0.90, hex_distance(x, y))
        return -0.03 + (0.115 * rise * strength + 0.0011 * ripple) * edge + 0.002 * fbm(x, y, 74, 14.0)

    def sand(x, y, _):
        phase = wave(x, y)
        tone = mix(rgb("#cda978"), rgb("#e3c795"), smoothstep(0.1, 0.74, phase))
        lee = smoothstep(0.75, 0.80, phase) * (1.0 - smoothstep(0.90, 1.0, phase))
        tone = mix(tone, rgb("#a67c50"), 0.5 * lee)
        ripple = np.sin((x * 0.75 + y * 0.66 + 0.06 * fbm(x, y, 73, 4.0)) * 150.0)
        return tone * (1.0 + 0.035 * ripple + 0.05 * fbm(x, y, 75, 6.0))[:, None]

    ground(stage, height, sand, 0.95, 900)
    level = lambda x, y: float(height(np.array([x]), np.array([y]))[0])
    plants = [(-0.46, 0.42, 0.075), (0.55, -0.12, 0.085), (-0.30, -0.56, 0.066), (0.30, 0.60, 0.060)]
    for x, y, size in plants:
        stage.add(cactus(rng).placed((x, y, level(x, y) - 0.01), 0, size))
        for _ in range(6):
            angle, away = rng.uniform(0, math.tau), rng.uniform(0.09, 0.15)
            px, py = x + math.cos(angle) * away, y + math.sin(angle) * away
            tone = rgb("#a98a68") * rng.uniform(0.75, 1.2)
            stage.add(rock(rng, tone).placed((px, py, level(px, py)), 0, rng.uniform(0.010, 0.026)))
    for x, y in spread(rng, 45, 0.05, within(0.82)):
        tone = rgb("#b59a78") * rng.uniform(0.75, 1.15)
        stage.add(rock(rng, tone).placed((x, y, level(x, y)), 0, rng.uniform(0.004, 0.011)))


TERRAINS = {
    "forest": forest,
    "wheat": wheat,
    "sheep": pasture,
    "brick": brick,
    "stone": stone,
    "desert": desert,
}
