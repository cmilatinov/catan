"""The settlement and the city, in units of one tile radius."""

from dataclasses import dataclass, replace
from math import hypot

import paint
from scene import add_mesh, add_modifier, apply_modifiers, join, remove, soften

EDGE = 0.007
# The settlement's edges are rounder, as on a moulded piece.
SOFT_EDGE = 0.012
RECESS_DEPTH = 0.028
# How far the shingle courses stand off the slope at their lower edge, which slants back as
# far: a square step would be a dark line too thin to draw cleanly from the game's camera.
COURSE_LIP = 0.013
ROOF_THICKNESS = 0.026
RIDGE_WIDTH = 0.034
# Which faces of `box` are its floor, its front and back, and its left and right.
FLOOR = (0,)
FRONT_ENDS = (2, 3)
SIDE_ENDS = (4, 5)


@dataclass(frozen=True)
class Box:
    """An upright box by its centre in plan, its foot, and its size."""

    x: float
    y: float
    foot: float
    width: float
    depth: float
    height: float


@dataclass(frozen=True)
class House:
    """A gabled house: `width` is across the ridge, `length` along it."""

    x: float
    y: float
    width: float
    length: float
    eaves: float
    ridge: float
    # The axis the ridge runs along.
    ridge_axis: str
    side_overhang: float
    gable_overhang: float
    courses: int

    def place(self, across, along, height):
        """A point given across and along the ridge, in the model's axes."""
        if self.ridge_axis == "Y":
            return (self.x + across, self.y + along, height)
        return (self.x + along, self.y - across, height)

    def roof_paint(self):
        return paint.ROOF_ALONG_Y if self.ridge_axis == "Y" else paint.ROOF_ALONG_X


@dataclass(frozen=True)
class Opening:
    """A door or window cut into a wall that faces `facing`, seen from outside."""

    facing: str
    # The wall's distance from the model's origin along the facing axis.
    wall: float
    # The opening's centre along the wall, its foot, and its size.
    centre: float
    foot: float
    width: float
    height: float

    def box(self, depth, grow=0.0):
        """A box straddling the wall, reaching `depth` into it and out of it."""
        across, through = self.width + grow * 2, depth * 2
        side = self.facing in ("+X", "-X")
        return Box(
            x=self.wall if side else self.centre,
            y=self.centre if side else self.wall,
            foot=self.foot,
            width=through if side else across,
            depth=across if side else through,
            height=self.height,
        )


def settlement():
    """A plain moulded house: walls, a smooth roof, one chimney and one door."""
    house = House(
        x=0.0,
        y=0.0,
        width=0.262,
        length=0.32,
        eaves=0.175,
        ridge=0.392,
        ridge_axis="Y",
        side_overhang=0.040,
        gable_overhang=0.030,
        courses=1,
    )
    door = Opening("-Y", wall=-0.16, centre=0.0, foot=0.0, width=0.090, height=0.130)
    stack = Box(x=0.080, y=0.010, foot=0.20, width=0.104, depth=0.112, height=0.262)
    chimney_block = box("chimney", stack, paint.PLAIN_CHIMNEY)
    soften(chimney_block, SOFT_EDGE, segments=3)
    return join(
        [
            walls(house, [door], paint.PLAIN_WALL, SOFT_EDGE),
            roof(house, paint.PLAIN_ROOF, SOFT_EDGE),
            chimney_block,
        ]
    )


def city():
    tower = House(
        x=-0.125,
        y=0.0,
        width=0.20,
        length=0.27,
        eaves=0.375,
        ridge=0.555,
        ridge_axis="Y",
        side_overhang=0.032,
        gable_overhang=0.030,
        courses=3,
    )
    hall = House(
        x=0.115,
        y=0.0,
        width=0.235,
        length=0.30,
        eaves=0.172,
        ridge=0.318,
        ridge_axis="X",
        side_overhang=0.036,
        gable_overhang=0.030,
        courses=3,
    )
    tower_front, hall_front = -0.135, -0.1175
    tower_openings = [
        Opening("-Y", tower_front, centre=-0.125, foot=0.022, width=0.078, height=0.125),
        Opening("-Y", tower_front, centre=-0.166, foot=0.225, width=0.044, height=0.078),
        Opening("-Y", tower_front, centre=-0.084, foot=0.225, width=0.044, height=0.078),
        Opening("-Y", tower_front, centre=-0.125, foot=0.392, width=0.046, height=0.046),
        Opening("-X", -0.225, centre=-0.06, foot=0.225, width=0.05, height=0.078),
        Opening("-X", -0.225, centre=0.06, foot=0.225, width=0.05, height=0.078),
        Opening("+Y", 0.135, centre=-0.125, foot=0.225, width=0.06, height=0.078),
    ]
    hall_openings = [
        Opening(facing, wall, centre=centre, foot=0.046, width=0.060, height=0.078)
        for facing, wall in (("-Y", hall_front), ("+Y", -hall_front))
        for centre in (0.075, 0.180)
    ]
    hall_openings.append(
        Opening("+X", 0.265, centre=0.0, foot=0.060, width=0.06, height=0.076)
    )
    parts = [
        *gabled(tower, tower_openings),
        *gabled(hall, hall_openings),
        plinth(tower),
        plinth(hall),
        *chimney(Box(x=0.175, y=0.020, foot=0.18, width=0.086, depth=0.090, height=0.235)),
    ]
    return join(parts)


def gabled(house, openings):
    """The walls with `openings` cut in, their sills, and the roof over them."""
    sills = [sill(opening) for opening in openings if opening.foot > 0.04]
    return [
        walls(house, openings, paint.WALL, EDGE * 0.8, segments=1),
        roof(house, house.roof_paint(), EDGE * 0.7),
        ridge_cap(house),
        *sills,
    ]


def walls(house, openings, coat, edge, segments=2):
    half = house.width * 0.5
    # The gable tucks under the roof, which is thicker than this gap.
    peak = house.ridge - ROOF_THICKNESS * 0.8
    eaves = house.eaves - ROOF_THICKNESS * 0.2
    profile = [(-half, 0.0), (half, 0.0), (half, eaves), (0.0, peak), (-half, eaves)]
    body = extrude("walls", house, profile, house.length, coat)
    cutters = [cutter(opening, coat) for opening in openings]
    body.data.materials.append(paint.material(paint.RECESS))
    for cut in cutters:
        add_modifier(
            body,
            "BOOLEAN",
            operation="DIFFERENCE",
            solver="EXACT",
            material_mode="TRANSFER",
            object=cut,
        )
    apply_modifiers(body)
    for cut in cutters:
        remove(cut)
    soften(body, edge, segments)
    return body


def cutter(opening, coat):
    """The box an opening is cut with. Only the wall it leaves at the back is dark: the
    sides stay the wall's tone, so they catch the light."""
    ends = SIDE_ENDS if opening.facing in ("+X", "-X") else FRONT_ENDS
    return box("opening", opening.box(RECESS_DEPTH), coat, dark=ends)


def roof(house, coat, edge):
    """Both slopes as one solid: overlapping courses of shingles, or smooth with one course."""
    lip = COURSE_LIP if house.courses > 1 else 0.0
    run = house.width * 0.5 + house.side_overhang
    pitch = (house.ridge - house.eaves) / (house.width * 0.5)
    drop = run * pitch
    length = hypot(run, drop)
    down = (run / length, -drop / length)
    out = (drop / length, run / length)

    def on_slope(distance, offset):
        across = down[0] * distance + out[0] * offset
        return (across, house.ridge + down[1] * distance + out[1] * offset)

    slope = []
    for course in range(house.courses):
        start = length * course / house.courses
        end = length * (course + 1) / house.courses
        if course > 0:
            slope.append(on_slope(start + COURSE_LIP, 0.0))
        slope.append(on_slope(end, lip))
    slope.append(on_slope(length, -ROOF_THICKNESS))
    under_ridge = (0.0, house.ridge - ROOF_THICKNESS / out[1])
    mirrored = [(-across, height) for across, height in reversed(slope)]
    profile = [(0.0, house.ridge), *slope, under_ridge, *mirrored]
    made = extrude(
        "roof",
        house,
        list(reversed(profile)),
        house.length + house.gable_overhang * 2,
        coat,
    )
    soften(made, edge)
    return made


def ridge_cap(house):
    half, top, foot = RIDGE_WIDTH * 0.5, house.ridge + 0.016, house.ridge - 0.026
    profile = [(-half, foot), (half, foot), (half, top - 0.012), (0.0, top), (-half, top - 0.012)]
    length = house.length + house.gable_overhang * 2 + 0.006
    coat = replace(house.roof_paint(), name=f"cap_{house.ridge_axis}", tone=0.95)
    made = extrude("ridge", house, profile, length, coat)
    soften(made, EDGE * 0.7)
    return made


def plinth(house):
    along, across = house.length + 0.030, house.width + 0.030
    ridge_on_y = house.ridge_axis == "Y"
    made = box(
        "plinth",
        Box(
            x=house.x,
            y=house.y,
            foot=0.0,
            width=across if ridge_on_y else along,
            depth=along if ridge_on_y else across,
            height=0.022,
        ),
        paint.TRIM,
    )
    soften(made, EDGE, segments=1)
    return made


def sill(opening):
    ledge = replace(opening, foot=opening.foot - 0.013, height=0.015)
    made = box("sill", ledge.box(0.013, grow=0.009), paint.TRIM)
    soften(made, 0.004, segments=1)
    return made


def chimney(stack):
    """A square stack with a proud cap and a dark flue."""
    top = stack.foot + stack.height
    cap = replace(
        stack, foot=top - 0.036, height=0.036, width=stack.width + 0.026, depth=stack.depth + 0.026
    )
    flue = replace(
        stack, foot=top - 0.022, height=0.05, width=stack.width - 0.024, depth=stack.depth - 0.024
    )
    shaft = box("chimney", replace(stack, height=stack.height - 0.030), paint.CHIMNEY)
    soften(shaft, EDGE)
    rim = box("cap", cap, paint.CHIMNEY)
    rim.data.materials.append(paint.material(paint.RECESS))
    hole = box("flue", flue, paint.CHIMNEY, dark=FLOOR)
    add_modifier(
        rim,
        "BOOLEAN",
        operation="DIFFERENCE",
        solver="EXACT",
        material_mode="TRANSFER",
        object=hole,
    )
    apply_modifiers(rim)
    remove(hole)
    soften(rim, EDGE * 0.8, segments=1)
    return [shaft, rim]


def extrude(name, house, profile, length, coat):
    """`profile`, counter-clockwise seen from the front, drawn out along the ridge."""
    count = len(profile)
    near = [house.place(across, -length * 0.5, height) for across, height in profile]
    far = [house.place(across, length * 0.5, height) for across, height in profile]
    faces = [tuple(range(count)), tuple(reversed(range(count, count * 2)))]
    for index in range(count):
        after = (index + 1) % count
        faces.append((index, index + count, after + count, after))
    return add_mesh(name, near + far, faces, paint.material(coat))


def box(name, shape, coat, dark=()):
    """An upright box. The faces numbered in `dark` are painted as the back of a recess."""
    left, right = shape.x - shape.width * 0.5, shape.x + shape.width * 0.5
    front, back = shape.y - shape.depth * 0.5, shape.y + shape.depth * 0.5
    low, high = shape.foot, shape.foot + shape.height
    vertices = [(x, y, z) for z in (low, high) for y in (front, back) for x in (left, right)]
    faces = [
        (0, 2, 3, 1),
        (4, 5, 7, 6),
        (0, 1, 5, 4),
        (2, 6, 7, 3),
        (0, 4, 6, 2),
        (1, 3, 7, 5),
    ]
    made = add_mesh(name, vertices, faces, paint.material(coat))
    if dark:
        made.data.materials.append(paint.material(paint.RECESS))
    for face in dark:
        made.data.polygons[face].material_index = 1
    return made
