"""The scene on each development card. The camera looks along +y from the front."""

import math

import bmesh
import bpy
from mathutils import Vector

import kit


def lawn(height_at, left=-9, right=9, front=-7, back=22, step=0.08):
    """Ground whose height at x, y is `height_at(x, y)`."""
    bm = bmesh.new()
    columns, rows = int((right - left) / step), int((back - front) / step)
    grid = [[bm.verts.new((x, y, height_at(x, y)))
             for x in (left + step * c for c in range(columns + 1))]
            for y in (front + step * r for r in range(rows + 1))]
    for row in range(rows):
        for column in range(columns):
            bm.faces.new((grid[row][column], grid[row][column + 1],
                          grid[row + 1][column + 1], grid[row + 1][column]))
    return kit.finish("lawn", bm, kit.grass())


def tufts(rng, height_at, count, area):
    """Short blades of grass scattered over the ground."""
    blade = kit.material("blade", "#9ccb4a", "#6da434", relief=0)
    bm = bmesh.new()
    left, right, front, back = area
    for _ in range(count):
        x, y = rng.uniform(left, right), rng.uniform(front, back)
        for _ in range(5):
            lean = Vector((rng.uniform(-0.12, 0.12), rng.uniform(-0.12, 0.12),
                           rng.uniform(0.14, 0.26)))
            foot = Vector((x + lean.x * 0.5, y + lean.y * 0.5, height_at(x, y) - 0.02))
            side = Vector((0.022, 0, 0))
            bm.faces.new([bm.verts.new(p) for p in (foot - side, foot + side, foot + lean)])
    return kit.finish("tufts", bm, blade)


def bell(x, y, at_x, at_y, wide, deep, height):
    """A smooth hill's height above the plain at x, y."""
    return height * math.exp(-(((x - at_x) / wide) ** 2) - ((y - at_y) / deep) ** 2)


# Year of plenty -----------------------------------------------------------------------

def wheel(radius):
    """A spoked cart wheel in the x-z plane."""
    rim = [(math.cos(a) * radius, 0, math.sin(a) * radius)
           for a in (math.tau * i / 48 for i in range(48))]
    parts = [kit.tube(rim, 0.1, kit.dark_wood(), closed=True),
             kit.cylinder(0.2, 0.36, kit.dark_wood(), turn=(90, 0, 0)),
             kit.cylinder(0.1, 0.42, kit.iron(), turn=(90, 0, 0))]
    for index in range(8):
        angle = index * 45 + 22.5
        parts.append(kit.block((radius, 0.09, 0.12), kit.wood(), turn=(0, angle, 0), at=(
            math.cos(math.radians(angle)) * radius / 2, 0,
            -math.sin(math.radians(angle)) * radius / 2)))
    return kit.group(parts)


def cart():
    """A two-wheeled cart, long along x, its floor at height 1."""
    parts = [kit.block((3.7, 1.9, 0.14), kit.wood(), (0, 0, 1.0))]
    for side in (-1, 1):
        for row in range(3):
            parts.append(kit.block((3.7, 0.1, 0.27), kit.wood(),
                                   (0, side * 0.95, 1.2 + row * 0.3), bevel=0.04))
            parts.append(kit.block((0.1, 1.9, 0.27), kit.wood(),
                                   (side * 1.85, 0, 1.2 + row * 0.3), bevel=0.04))
        for along in (-1.7, -0.6, 0.6, 1.7):
            parts.append(kit.block((0.16, 0.12, 1.15), kit.dark_wood(),
                                   (along, side * 1.03, 1.45), bevel=0.03))
        parts.append(kit.place(wheel(0.88), (-0.1, side * 1.3, 0.9)))
        parts.append(kit.block((2.3, 0.14, 0.14), kit.dark_wood(), (2.7, side * 0.6, 0.86),
                               (0, 9, 0)))
    parts.append(kit.cylinder(0.08, 2.8, kit.iron(), (-0.1, 0, 0.9), (90, 0, 0)))
    parts.append(kit.block((0.14, 0.14, 0.75), kit.dark_wood(), (2.6, 0, 0.42)))
    parts.append(kit.block((0.14, 1.3, 0.14), kit.dark_wood(), (2.6, 0, 0.8)))
    return parts


def year_of_plenty():
    rng = kit.seeded("year of plenty")

    def ground(x, y):
        return bell(x, y, -7, 12, 7, 5, 2.4) + bell(x, y, 7, 13, 6, 5, 2.9)

    lawn(ground)
    tufts(rng, ground, 800, (-6, 6, -6, 7))
    parts = cart()
    tie = kit.material("tie", "#c8402f", "#a33124")
    for x, y, lean, turn in ((-1.35, 0.35, -14, 6), (-0.75, 0.5, -4, 10), (-1.3, -0.4, -16, -8),
                             (-0.65, -0.25, -3, -6)):
        parts.append(kit.place(kit.sheaf(rng, tie), (x, y, 1.45), (-turn, lean, 0)))
        parts[-1].scale = (1.35, 1.35, 1.35)
    animal = kit.sheep(rng)
    parts.append(kit.place(animal, (0.62, 0.15, 1.35), (0, 0, -40)))
    animal.scale = (1.55, 1.55, 1.55)
    for row, count in enumerate((3, 2)):
        for index in range(count):
            parts.append(kit.block((0.34, 0.62, 0.24), kit.brick(),
                                   (1.05 + index * 0.37 + row * 0.18, -0.6, 1.98 + row * 0.25),
                                   (0, 0, rng.uniform(-6, 6)), bevel=0.03))
    kit.group(parts, (-0.35, 0, 0), (0, 0, -24))
    for index, (x, z) in enumerate(((0, 0.3), (0.62, 0.3), (0.31, 0.83))):
        kit.place(kit.log(1.9, 0.3), (-1.85 + x, -2.9, z), (0, 0, 72))
    for index, (x, y, z, radius) in enumerate(((1.35, -2.9, 0.35, 0.5), (2.1, -2.6, 0.32, 0.46),
                                               (1.75, -3.35, 0.24, 0.36), (1.75, -2.75, 0.85, 0.4))):
        kit.lumpy(radius, kit.ore(), index + 20, (x, y, z), faceted=True, rough=0.3)
    for row, count in enumerate((3, 2, 1)):
        for index in range(count):
            kit.block((0.62, 0.34, 0.27), kit.brick(),
                      (-0.55 + index * 0.65 + row * 0.33, -3.3, 0.15 + row * 0.28),
                      (0, 0, rng.uniform(-5, 5)), bevel=0.035)


# Monopoly -----------------------------------------------------------------------------

def awning(width, drop, depth, stripes, at):
    """A striped canopy sloping down to the front, with a scalloped edge."""
    colours = (kit.material("awning_violet", "#8a35c0", "#6f27a0", relief=0.05, variety=0),
               kit.material("awning_cream", "#fff3d6", "#f0dfb8", relief=0.05, variety=0))
    stripe = width / stripes
    parts = []
    slope = math.hypot(drop, depth)
    tilt = math.degrees(math.atan2(drop, depth))
    for index in range(stripes):
        x = (index + 0.5) * stripe - width / 2
        parts.append(kit.block((stripe * 0.995, slope, 0.08), colours[index % 2],
                               (x, 0, 0), (tilt, 0, 0), bevel=0.02))
        scallop = [(-stripe / 2, 0.1), (stripe / 2, 0.1), (stripe / 2, -0.28)]
        scallop += [(math.cos(a) * stripe / 2, -0.28 - math.sin(a) * stripe * 0.42)
                    for a in (math.pi * i / 12 for i in range(1, 12))]
        scallop.append((-stripe / 2, -0.28))
        parts.append(kit.prism(scallop, 0.07, colours[index % 2],
                               (x, -depth / 2, -drop / 2), bevel=0.02))
    return kit.group(parts, at)


def monopoly():
    rng = kit.seeded("monopoly")
    paving = kit.laid("paving", "#c3aed6", "#b7a1cc", "#9a84b2", 1.5, 1.1)
    kit.block((30, 30, 0.2), paving, (0, 8, -0.1))
    for side in (-1, 1):
        kit.block((0.24, 0.24, 4.6), kit.dark_wood(), (side * 2.72, -0.9, 2.3))
        kit.block((0.24, 0.24, 5.2), kit.dark_wood(), (side * 2.72, 1.6, 2.6))
    kit.block((5.7, 0.14, 4), kit.dark_wood(), (0, 1.75, 2.0))
    awning(6.3, 1.0, 2.9, 7, (0, 0.1, 5.15))
    for index in range(7):
        kit.block((0.8, 0.14, 1.62), kit.wood(), ((index - 3) * 0.82, -1.15, 0.86), bevel=0.04)
    kit.block((6.2, 1.0, 0.2), kit.wood(), (0, -0.95, 1.75), bevel=0.06)
    kit.block((6.0, 0.14, 0.22), kit.dark_wood(), (0, -1.25, 0.2))
    tie = kit.material("tie", "#c8402f", "#a33124")
    heap = [(-1.65, 0.6, 1.0, -4), (-0.95, 0.7, 1.25, -3), (0, 0.75, 1.4, 0), (0.95, 0.7, 1.25, 4),
            (1.65, 0.6, 1.0, 4), (-1.4, 0, 0.75, -6), (-0.5, 0, 0.95, -3), (0.5, 0, 0.95, 3),
            (1.4, 0, 0.75, 6)]
    for x, y, z, lean in heap:
        bundle = kit.place(kit.sheaf(rng, tie, stalks=85), (x, y, z), (4, lean, rng.uniform(0, 90)))
        bundle.scale = (1.5, 1.5, 1.5)
    for side in (-1, 1):
        sag = [(side * (2.95 - 2.3 * t), -1.62, 1.72 - 0.95 * t + 0.55 * t * t - 0.35 * t)
               for t in (i / 9 for i in range(10))]
        kit.chain(sag, 0.36, kit.iron())
        kit.cylinder(0.14, 0.2, kit.iron(), (side * 2.95, -1.5, 1.72), (90, 0, 0))
    lock = kit.place(kit.padlock(), (0, -1.75, 0.68))
    lock.scale = (1.25, 1.25, 1.25)


# Victory point ------------------------------------------------------------------------

def gable(width, height, length, surface, at, turn=(0, 0, 0)):
    """A roof ridge running along y."""
    return kit.prism([(-width / 2, 0), (width / 2, 0), (0, height)], length, surface, at, turn)


def arch(width, height, depth, surface, at):
    """A round-headed opening standing on `at`."""
    outline = [(-width / 2, 0), (width / 2, 0)]
    outline += [(math.cos(a) * width / 2, height - width / 2 + math.sin(a) * width / 2)
                for a in (math.pi * i / 16 for i in range(17))]
    return kit.prism(outline, depth, surface, at, bevel=0)


def window(width, height, at):
    stone = kit.material("trim", "#e6cf9f", "#cfae74", relief=0.1)
    glass = kit.material("glass", "#3d6f9e", "#284c78", roughness=0.2, relief=0)
    return [arch(width + 0.18, height + 0.12, 0.12, stone, at),
            arch(width, height, 0.16, glass, (at[0], at[1], at[2] + 0.03)),
            kit.block((width + 0.34, 0.24, 0.1), stone, (at[0], at[1], at[2] - 0.02))]


def banner(width, length, at):
    """A long swallow-tailed banner with a gold star, facing -y."""
    cloth = kit.material("banner", "#2464c8", "#1a4da6", relief=0.05, variety=0)
    outline = [(-width / 2, 0), (width / 2, 0), (width / 2, -length), (0, -length + width * 0.4),
               (-width / 2, -length)]
    trim = [(x * 1.14, z - (0.07 if z else -0.02)) for x, z in outline]
    return [kit.prism(trim, 0.05, kit.gold(), (at[0], at[1] + 0.03, at[2])),
            kit.prism(outline, 0.08, cloth, at),
            kit.prism(kit.star(5, width * 0.4, width * 0.17), 0.08, kit.gold(),
                      (at[0], at[1] - 0.06, at[2] - length * 0.4), bevel=0.02),
            kit.cylinder(0.07, width * 1.45, kit.gold(), (at[0], at[1], at[2] + 0.04), (0, 90, 0))]


def tiled():
    return kit.laid("tiles", "#e0572f", "#c4421f", "#8a2a12", 0.34, 0.24, on_slope=True)


def hall():
    wall = kit.material("wall", "#fff3dc", "#ead6b2", grain=2.5, relief=0.12, variety=0.06)
    trim = kit.material("trim", "#e6cf9f", "#cfae74", relief=0.1)
    parts = [kit.block((5.6, 2.6, 2.5), wall, (0, 0.6, 1.65)),
             kit.block((5.9, 2.9, 0.45), trim, (0, 0.6, 0.22)),
             kit.block((5.85, 2.85, 0.18), trim, (0, 0.6, 2.9)),
             kit.place(gable(3.2, 1.35, 6.1, tiled(), (0, 0, 0)), (0, 0.6, 2.95), (0, 0, 90))]
    for x in (-2.15, -1.35, 1.35, 2.15):
        parts += window(0.42, 1.05, (x, -0.72, 1.35))
    parts += [kit.block((1.9, 1.9, 5.3), wall, (0, -0.3, 2.75)),
              kit.block((2.15, 2.15, 0.45), trim, (0, -0.3, 0.22)),
              kit.block((2.15, 2.15, 0.2), trim, (0, -0.3, 3.75)),
              kit.block((2.25, 2.25, 0.24), trim, (0, -0.3, 5.4)),
              kit.cylinder(1.66, 1.9, tiled(), (0, -0.3, 6.45), (0, 0, 45), top=0.03, sides=4,
                           bevel=0.03),
              kit.cylinder(0.05, 1.0, kit.gold(), (0, -0.3, 7.85)),
              kit.ball(0.13, kit.gold(), (0, -0.3, 7.45))]
    flag = [(0, 0), (0.95, -0.27), (0, -0.54)]
    parts.append(kit.prism(flag, 0.05, kit.material("banner", "#2464c8", "#1a4da6"),
                           (0.03, -0.3, 8.32)))
    parts += [kit.cylinder(0.62, 0.12, kit.gold(), (0, -1.27, 4.6), (90, 0, 0)),
              kit.cylinder(0.52, 0.16, kit.material("dial", "#fffdf4", relief=0),
                           (0, -1.29, 4.6), (90, 0, 0)),
              kit.block((0.09, 0.05, 0.42), kit.ink(), (0, -1.4, 4.78), bevel=0.01),
              kit.block((0.32, 0.05, 0.09), kit.ink(), (0.13, -1.4, 4.6), bevel=0.01)]
    parts += banner(0.95, 1.95, (0, -1.36, 3.62))
    parts += [arch(1.1, 1.42, 0.14, trim, (0, -1.27, 0.3)),
              arch(0.84, 1.26, 0.2, kit.dark_wood(), (0, -1.29, 0.3))]
    for index in range(3):
        parts.append(kit.block((2.6 - index * 0.35, 1.5 - index * 0.38, 0.14), trim,
                               (0, -1.5, 0.07 + index * 0.14)))
    return kit.group(parts, (0, 0, 0), (0, 0, 20))


def victory_point():
    rng = kit.seeded("victory point")

    def ground(x, y):
        return min(bell(x, y, 0, 0.3, 5.2, 4.8, 1.5) - 0.9, 0) + bell(x, y, -7, 13, 6, 5, 2.0) \
            + bell(x, y, 7, 12, 5, 5, 2.4)

    lawn(ground)
    tufts(rng, ground, 800, (-6, 6, -6, 6))
    hall()
    for x, y, height in ((-3.6, 0.2, 2.4), (3.9, 1.6, 2.6), (-3.0, 3.6, 2.8), (3.0, -1.9, 1.2),
                         (-2.6, -2.2, 1.2)):
        kit.place(kit.tree(rng, height), (x, y, ground(x, y) - 0.05))
