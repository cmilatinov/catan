"""Models, bakes and exports the table and the lamp. See `README.md`, "Table and lamp models".

    blender --background --factory-startup --python-exit-code 1 --python tools/art/table/build.py
"""

import sys
import tempfile
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import bake  # noqa: E402
import lamp  # noqa: E402
import table  # noqa: E402

MODELS = HERE.parents[2] / "assets" / "models"
PARTS = {"table": table, "lamp": lamp}


def main(names):
    """Builds the named models, or both. `--maps <folder>` keeps the maps for a look."""
    folder = None
    if "--maps" in names:
        at = names.index("--maps")
        folder = Path(names[at + 1])
        folder.mkdir(parents=True, exist_ok=True)
        names = names[:at] + names[at + 2 :]
    with tempfile.TemporaryDirectory() as scratch:
        for name in names or PARTS:
            bpy.ops.wm.read_factory_settings(use_empty=True)
            things = PARTS[name].build(folder or Path(scratch))
            bake.export(things, MODELS / f"{name}.glb")


main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
