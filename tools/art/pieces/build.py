"""Builds the playing pieces: models under assets/models and maps under assets/textures.

    blender --background --factory-startup --python-exit-code 1 \
        --python tools/art/pieces/build.py -- [--samples N] [--output DIR]

Models are built Z up with the front towards -Y, as Blender shows them, in units of one tile
radius, and written Y up with the front towards -Z, as the board's camera sees them. The
settlement, city and road share one set of maps, which the game tints.
"""

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import atlas  # noqa: E402
import board_shapes  # noqa: E402
import dice  # noqa: E402
import figures  # noqa: E402
import houses  # noqa: E402
import obj_file  # noqa: E402
import robber  # noqa: E402
import scene  # noqa: E402
import sea  # noqa: E402


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", type=int, default=96, help="Cycles samples per bake")
    parser.add_argument(
        "--output", type=Path, default=HERE.parents[2] / "assets", help="the assets folder"
    )
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    return parser.parse_args(given)


def main():
    options = arguments()
    models = options.output / "models"
    textures = options.output / "textures"
    scene.reset()
    pieces = {
        "settlement": houses.settlement(),
        "city": houses.city(),
        "road": figures.road(),
    }
    whole = atlas.unwrap(pieces)
    atlas.write_models(models, whole, pieces)
    atlas.bake(textures, whole, options.samples)
    shapes = {"tile": board_shapes.tile(), "token": board_shapes.token(), "sea": sea.sea()}
    for name, mesh in shapes.items():
        obj_file.write(models / f"{name}.obj", name, mesh)
    robber.build(models, textures, options.samples)
    dice.write(models, textures)


main()
