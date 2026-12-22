"""The robber: a stout rabbit on a stand, painted by where each part of it lies.

`assets/models/robber.obj` is the shape itself, not made here. The build gives it a UV
layout and writes it back, so building twice gives the same model.
"""

from dataclasses import dataclass
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

import atlas
import images
import obj_file
import paint

SHAPE = Path(__file__).resolve().parents[3] / "assets" / "models" / "robber.obj"
# The regions below are measured in hundredths of the tile radius.
UNIT = 100.0
# The bake is wider than the picture, so shrinking it smooths the edges between colours.
BAKE_SIZE = 2048
SHRINK = 2
# Baked colours have to be positive, so positions are moved this far first.
OFFSET = 1.0
# From the board towards the camera a game starts with, 58 degrees up.
TO_CAMERA = Vector((0.0, -0.53, 0.85))

FUR = (0.53, 0.57, 0.65)
PALE = (0.95, 0.93, 0.89)
EAR = (0.92, 0.64, 0.63)
NOSE = (0.88, 0.45, 0.49)
MOUTH = (0.49, 0.12, 0.18)
PUPIL = (0.09, 0.08, 0.10)
STAND = (0.29, 0.18, 0.11)

STAND_TOP = 8.15


@dataclass
class Oval:
    """An upright oval, seen from the front or, for the cheeks, from the side."""

    across: float
    height: float
    half_width: float
    half_height: float

    def holds(self, across, height):
        x = (across - self.across) / self.half_width
        y = (height - self.height) / self.half_height
        return x * x + y * y < 1.0


@dataclass
class Eye:
    white: Oval
    pupil: Oval


@dataclass
class Girth:
    """The body's half extents at one height, where the hands rest on it."""

    height: float
    half_width: float
    half_depth: float


EYES = [
    Eye(white=Oval(-3.02, 46.17, 1.13, 1.71), pupil=Oval(-2.70, 45.90, 0.56, 0.95)),
    Eye(white=Oval(2.30, 46.17, 1.13, 1.71), pupil=Oval(1.98, 45.90, 0.56, 0.95)),
]
EARS = [Oval(-4.05, 59.85, 1.71, 7.74), Oval(3.06, 59.85, 1.71, 7.74)]
NOSE_TIP = Oval(-0.58, 44.05, 1.22, 0.86)
TEETH = Oval(-0.54, 41.76, 1.04, 1.04)
JAWS = Oval(-0.54, 41.13, 1.98, 1.71)
TONGUE_TOP = 40.6
CHIN = Oval(-0.45, 39.60, 5.67, 4.05)
CHEEK = Oval(5.58, 43.02, 5.58, 2.79)
BELLY = Oval(-0.54, 22.50, 10.08, 16.38)
TAIL = Oval(-0.90, 9.72, 2.70, 2.70)

BODY_ACROSS = -0.54
BODY_FORWARD = -0.68
GIRTHS = [
    Girth(height=18.0, half_width=15.30, half_depth=13.41),
    Girth(height=20.7, half_width=15.21, half_depth=13.46),
    Girth(height=22.5, half_width=14.94, half_depth=13.37),
    Girth(height=24.3, half_width=14.58, half_depth=13.19),
    Girth(height=26.1, half_width=14.04, half_depth=12.74),
    Girth(height=27.9, half_width=13.32, half_depth=11.97),
    Girth(height=29.7, half_width=12.24, half_depth=11.25),
    Girth(height=31.5, half_width=11.25, half_depth=10.53),
]


def build(models, textures, samples):
    """Writes the robber's model and its picture."""
    item = obj_file.read(SHAPE, "robber")
    item.data.shade_smooth()
    atlas.lay_out(item)
    faces = sorted(item.data.polygons, key=nearness)
    obj_file.write(models / "robber.obj", "robber", item.data, faces)
    item.data.materials.append(surface())
    place = atlas.bake_pixels(item, "Position", BAKE_SIZE, 1)[..., :3] - OFFSET
    normal = atlas.bake_pixels(item, "Normal", BAKE_SIZE, 1)[..., :3] * 2.0 - 1.0
    # Shrinking the picture averages this many texels, so each needs fewer samples.
    fewer = max(samples // SHRINK**2, 1)
    shade = atlas.bake_pixels(item, "Shade", BAKE_SIZE, fewer)[..., :1]
    painted = paint_regions(place * UNIT, normal)
    # A plain ground between the islands keeps distant, shrunken views of the picture clean.
    ground = shade[..., 0] == 0.0
    painted[ground], shade[ground] = FUR, 1.0
    colours = images.decode_srgb(painted) * shade
    images.save(textures / "robber_base.jpg", images.encode_srgb(shrunk(colours)))


def nearness(face):
    """How near the usual camera a face is. The see-through robber of the placement highlight
    is drawn in the order of its faces, so those in front have to come last."""
    return TO_CAMERA.dot(face.center)


def surface():
    """A material with one emission shader for each thing the build bakes."""
    made = bpy.data.materials.new("robber")
    made.use_nodes = True
    made.node_tree.nodes.clear()
    graph = paint.Graph(made)
    geometry = graph.add("ShaderNodeNewGeometry")
    moved = graph.add(
        "ShaderNodeVectorMath", {0: geometry.outputs["Position"], 1: [OFFSET] * 3}
    )
    halved = graph.add(
        "ShaderNodeVectorMath",
        {0: geometry.outputs["Normal"], 1: [0.5] * 3, 2: [0.5] * 3},
        operation="MULTIPLY_ADD",
    )
    bakes = {
        "Position": moved.outputs["Vector"],
        "Normal": halved.outputs["Vector"],
        "Shade": paint.crevices(graph),
    }
    paint.add_bakes(graph, bakes)
    return made


def paint_regions(place, normal):
    """The sRGB colour of each texel, from where on the figure it lies. Later parts cover
    earlier ones."""
    across, height = place[..., 0], place[..., 2]
    forward = -place[..., 1]
    face = (forward > 2.2) & (height > 36.0)
    colours = np.empty(place.shape)
    colours[:] = FUR

    def cover(where, colour):
        colours[where] = colour

    cover((forward > 0.0) & BELLY.holds(across, height), PALE)
    cover((forward > 0.9) & CHIN.holds(across, height), PALE)
    beside_nose = (np.abs(across + 0.45) > 3.87) | (height < 44.73)
    cover((forward > 0.63) & CHEEK.holds(forward, height) & beside_nose, PALE)
    for eye in EYES:
        above_cheeks = face & (height > 44.64)
        cover(above_cheeks & eye.white.holds(across, height), PALE)
        cover(above_cheeks & eye.pupil.holds(across, height), PUPIL)
    in_mouth = face & JAWS.holds(across, height)
    cover(in_mouth, MOUTH)
    cover(in_mouth & (height < TONGUE_TOP), NOSE)
    cover((forward > 5.4) & face & TEETH.holds(across, height), PALE)
    cover((forward > 6.3) & face & NOSE_TIP.holds(across, height), NOSE)
    for ear in EARS:
        inside = (height > 52.2) & (normal[..., 1] < -0.25)
        cover(inside & ear.holds(across, height), EAR)
    cover((forward < -11.7) & TAIL.holds(across, height), PALE)
    cover(feet(across, height, forward) | gloves(across, height, forward), PALE)
    cover(height < STAND_TOP, STAND)
    return colours


def feet(across, height, forward):
    stands_out = stand_off(across, height, forward) > 1.0
    return (height < 10.6) & stands_out & ((forward > -1.8) | (np.abs(across) > 8.1))


def gloves(across, height, forward):
    """The hands from the cuff on, where they stand out from the body they rest on."""
    off = stand_off(across, height, forward)
    left = (across < -5.4) & (height > 21.8) & (height < 30.6)
    left &= (forward - height > -19.35) & (off > 1.03)
    right = (across > 10.35) & (height > 17.55) & (height < 27.9)
    right &= (4.2 * forward - 3.0 * height > -76.4) & (off > np.where(height < 21.6, 1.07, 1.04))
    return left | right


def stand_off(across, height, forward):
    """1 on the body, more outside it."""
    heights = [girth.height for girth in GIRTHS]
    half_width = np.interp(height, heights, [girth.half_width for girth in GIRTHS])
    half_depth = np.interp(height, heights, [girth.half_depth for girth in GIRTHS])
    x = (across - BODY_ACROSS) / half_width
    y = (forward - BODY_FORWARD) / half_depth
    return x * x + y * y


def shrunk(colours):
    size = BAKE_SIZE // SHRINK
    return colours.reshape(size, SHRINK, size, SHRINK, 3).mean(axis=(1, 3))
