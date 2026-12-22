"""Builds the room round the game table and renders the sky the table scene uses.

    blender --background --factory-startup --python-exit-code 1 --python tools/art/room/room.py

writes assets/sky/fireplace_room.hdr. After `--` it takes:

    --out PATH      another file to write
    --width N       the picture's width in pixels, 8192 unless given
    --samples N     how many samples a pixel takes, 512 unless given

Everything is modelled here in metres and nothing is read from disk, so a rerun gives the
same room. The table itself is in the game, not here: one unit of the table scene is
4 centimetres, which makes its table 1.0 m by 0.84 m and 0.83 m high.
"""

import argparse
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

import bpy  # noqa: E402
from mathutils import Matrix  # noqa: E402

import fireplace  # noqa: E402
import furniture  # noqa: E402
import joinery  # noqa: E402
import panorama  # noqa: E402
from palette import HEARTH_RUG, RUG, Palette  # noqa: E402
from shapes import Builder, panel_light, standing  # noqa: E402

SKY = os.path.join(HERE, "..", "..", "..", "assets", "sky", "fireplace_room.hdr")

# The game's camera stands 0.5 m to 2 m behind the table's centre, where this picture is
# taken, so all that lies past the table is about 1.4 m farther here than a snug room has it.
HALF_WIDTH = 5.7
FIRE_WALL = 6.1
BACK_WALL = -5.6
CEILING = 2.78

TABLE_LENGTH = 1.00
TABLE_DEPTH = 0.84
TABLE_HEIGHT = 0.83
# Between the default camera, 1.6 m over the floor, and the zoomed-out one at 2.1 m to 2.9 m.
EYE_HEIGHT = 1.9

# The widest texture Calyx loads. At 1920 x 1080 the game shows about one pixel of it per
# screen pixel.
WIDTH = 8192
# Where the fire stands in the game: degrees from the scene's +Z axis towards +X. The table
# scene turns its table and camera by the same angle, so they face the fire.
FIRE_BEARING = 30.0


def main():
    options = parse()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    build_room()
    panorama.set_up_camera((0.0, 0.0, EYE_HEIGHT))
    panorama.set_up_cycles(options.width, options.samples)
    pixels = panorama.render()
    # The picture's centre column shows the fire. A Calyx sky's faces the scene's +X axis,
    # 90 degrees from +Z.
    panorama.write_hdr(panorama.turned(pixels, 90.0 - FIRE_BEARING), options.out)


def parse():
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(prog="room.py")
    parser.add_argument("--out", default=SKY)
    parser.add_argument("--width", type=int, default=WIDTH)
    parser.add_argument("--samples", type=int, default=512)
    options = parser.parse_args(given)
    options.out = os.path.abspath(options.out)
    return options


def build_room():
    palette = Palette()
    shell(palette)
    fire_end(palette)
    window_side(palette)
    games_side(palette)
    back(palette)
    furniture.rug(palette, palette.rug, standing(0, 0), RUG)
    furniture.rug(palette, palette.hearth_rug, standing(0, 3.95), HEARTH_RUG)
    table_shadow(palette)
    soft_light()


def shell(palette):
    joinery.floor(palette, HALF_WIDTH, BACK_WALL, FIRE_WALL)
    joinery.ceiling(palette, HALF_WIDTH, BACK_WALL, FIRE_WALL, CEILING)
    length = FIRE_WALL - BACK_WALL
    width = HALF_WIDTH * 2
    walls = [
        joinery.Wall(standing(HALF_WIDTH, FIRE_WALL, facing=(0, -1)), width),
        joinery.Wall(standing(-HALF_WIDTH, BACK_WALL, facing=(0, 1)), width, (HALF_WIDTH,)),
        joinery.Wall(standing(HALF_WIDTH, BACK_WALL, facing=(-1, 0)), length, (1.4, 4.3, 7.3)),
        joinery.Wall(standing(-HALF_WIDTH, FIRE_WALL, facing=(1, 0)), length),
    ]
    for stretch in walls:
        joinery.wall(palette, stretch, CEILING)


def fire_end(palette):
    fireplace.build(palette, standing(0, FIRE_WALL, facing=(0, -1)), CEILING)
    for side, games in ((-1, (1, 2)), (1, (0, 3))):
        frame = standing(side * 2.62, FIRE_WALL, facing=(0, -1))
        furniture.bookcase(palette, frame, 2.3, 2.36, games, seed=30 + side)
        furniture.sconce(palette, standing(side * 4.45, FIRE_WALL, 1.62, (0, -1)))
    furniture.armchair(palette, standing(-2.05, 4.05, facing=(0.88, 0.10)), palette.tartan)
    furniture.armchair(palette, standing(2.10, 4.10, facing=(-0.90, 0.02)), palette.wool)
    furniture.side_table(palette, standing(2.45, 3.35))
    furniture.floor_lamp(palette, standing(-2.75, 4.75))
    furniture.plant(palette, standing(5.1, 5.45), seed=3)


def window_side(palette):
    furniture.desk(palette, standing(HALF_WIDTH, 0.2, facing=(-1, 0)))
    furniture.sconce(palette, standing(HALF_WIDTH, 3.2, 1.62, (-1, 0)))


def games_side(palette):
    furniture.bookcase(
        palette, standing(-HALF_WIDTH, 0.8, facing=(1, 0)), 2.7, 2.1, (0, 1, 2, 4), seed=7
    )
    furniture.dartboard(palette, standing(-HALF_WIDTH, -1.75, 1.68, (1, 0)))
    fireplace.painting(palette, standing(-HALF_WIDTH, 4.3, 1.72, (1, 0)), 0.95, 0.7)
    for y in (-2.75, 3.0):
        furniture.sconce(palette, standing(-HALF_WIDTH, y, 1.62, (1, 0)))


def back(palette):
    furniture.sideboard(palette, standing(-2.7, BACK_WALL, facing=(0, 1)))
    furniture.bookcase(palette, standing(2.9, BACK_WALL, facing=(0, 1)), 2.4, 2.1, (0, 2), seed=12)
    furniture.plant(palette, standing(-4.9, -4.9), seed=8)


def table_shadow(palette):
    """The table and its hanging lamp stand here in the game: unseen, they still shade the
    rug and throw a pool of light on it."""
    table = Builder("table", palette.oak)
    table.box((0, 0, TABLE_HEIGHT - 0.03), (TABLE_LENGTH, TABLE_DEPTH, 0.06))
    unseen = table.finish()
    unseen.visible_camera = False
    unseen.visible_glossy = False
    above = Matrix.Translation((0, 0, TABLE_HEIGHT + 0.48))
    panel_light("hanging lamp", above, 0.25, 0.25, 4.0, furniture.LAMPLIGHT)


def soft_light():
    """A faint, less orange light from all over the ceiling, so the shadows keep some
    detail and color."""
    panel_light("soft light", Matrix.Translation((0, 0, 2.45)), 9.0, 9.0, 28.0, (1.0, 0.82, 0.66))


main()
