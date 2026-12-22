"""The die: a cube two units across with rounded edges, and its maps, a strip of the six faces.

Opposite faces add up to 7, as `catan::dice` reads them, and face N's picture is cell N of the
strip. The pips are dimples in the shared normal map.
"""

from dataclasses import dataclass
from math import pi, tan

import numpy as np

import images
import obj_file

# How far the rounding reaches in from each edge, as a share of the half edge.
ROUNDING = 0.16
ROUNDING_STEPS = 4
CELL = 384
FACES = 6
# Pip sizes and places are shares of a cell.
PIP_RADIUS = 0.088
PIP_RIM = 0.016
PIP_DEPTH = 0.034
NEAR, MIDDLE, FAR = 0.27, 0.5, 0.73


@dataclass(frozen=True)
class Face:
    """A face's value, outward normal, and the axes its picture runs along, in game axes."""

    value: int
    normal: tuple
    across: tuple
    up: tuple


CUBE = [
    Face(1, normal=(0, 1, 0), across=(1, 0, 0), up=(0, 0, -1)),
    Face(6, normal=(0, -1, 0), across=(1, 0, 0), up=(0, 0, 1)),
    Face(2, normal=(1, 0, 0), across=(0, 0, -1), up=(0, 1, 0)),
    Face(5, normal=(-1, 0, 0), across=(0, 0, 1), up=(0, 1, 0)),
    Face(3, normal=(0, 0, 1), across=(1, 0, 0), up=(0, 1, 0)),
    Face(4, normal=(0, 0, -1), across=(-1, 0, 0), up=(0, 1, 0)),
]


@dataclass(frozen=True)
class Finish:
    """The linear colours of one die."""

    name: str
    body: tuple
    vein: tuple
    pip: tuple


FINISHES = [
    Finish(
        "die_ivory",
        body=(0.84, 0.77, 0.62),
        vein=(0.70, 0.58, 0.40),
        pip=(0.016, 0.013, 0.012),
    ),
    Finish(
        "die_red",
        body=(0.40, 0.012, 0.016),
        vein=(0.24, 0.006, 0.012),
        pip=(0.90, 0.84, 0.70),
    ),
]

PIPS = {
    1: [(MIDDLE, MIDDLE)],
    2: [(NEAR, NEAR), (FAR, FAR)],
    3: [(NEAR, NEAR), (MIDDLE, MIDDLE), (FAR, FAR)],
    4: [(NEAR, NEAR), (FAR, NEAR), (NEAR, FAR), (FAR, FAR)],
    5: [(NEAR, NEAR), (FAR, NEAR), (MIDDLE, MIDDLE), (NEAR, FAR), (FAR, FAR)],
    6: [(NEAR, NEAR), (FAR, NEAR), (NEAR, MIDDLE), (FAR, MIDDLE), (NEAR, FAR), (FAR, FAR)],
}


def write(models, textures):
    write_model(models / "die.obj")
    distance = pip_distance()
    noise = marbling()
    images.save(textures / "die_normal.png", images.normals(relief(distance, noise)))
    roughness = 0.27 + 0.10 * noise + 0.20 * inside(distance)
    images.save(textures / "die_roughness.jpg", images.grey(roughness))
    for finish in FINISHES:
        colour = images.encode_srgb(base_colour(finish, distance, noise))
        images.save(textures / f"{finish.name}.jpg", colour)


def write_model(path):
    positions, uvs, normals = (obj_file.Lines(keyword) for keyword in ("v", "vt", "vn"))
    triangles = []
    steps = grid()
    for face in CUBE:
        corners = [
            [face_corner(face, across, down, positions, uvs, normals) for across in steps]
            for down in steps
        ]
        for row in range(len(steps) - 1):
            for column in range(len(steps) - 1):
                a, b = corners[row][column], corners[row + 1][column]
                c, d = corners[row + 1][column + 1], corners[row][column + 1]
                triangles += [f"f {a} {b} {c}", f"f {a} {c} {d}"]
    header = ["# Written by tools/art/pieces/build.py", "o Die"]
    lines = [*header, *positions.lines(), *uvs.lines(), *normals.lines(), *triangles]
    path.write_text("\n".join(lines) + "\n", newline="\n")
    print(f"wrote {path}: {len(triangles)} triangles")


def grid():
    """Places along a face from -1 to 1: the rounding in even angles, one flat span between."""
    flat = 1.0 - ROUNDING
    angles = [pi / 4 * step / ROUNDING_STEPS for step in range(ROUNDING_STEPS + 1)]
    edge = [flat + ROUNDING * tan(angle) for angle in angles]
    return [-at for at in reversed(edge)] + edge


def face_corner(face, across, down, positions, uvs, normals):
    """A point of the cube's face pulled onto the rounded cube, as an OBJ face corner."""
    on_cube = np.array(face.normal) + across * np.array(face.across) - down * np.array(face.up)
    inner = np.clip(on_cube, ROUNDING - 1.0, 1.0 - ROUNDING)
    normal = (on_cube - inner) / np.linalg.norm(on_cube - inner)
    u = (face.value - 1 + (across + 1.0) / 2.0) / FACES
    v = 1.0 - (down + 1.0) / 2.0
    indexes = (
        positions.index(*(inner + normal * ROUNDING)),
        uvs.index(u, v),
        normals.index(*normal),
    )
    return "/".join(str(index) for index in indexes)


def pip_distance():
    """How far each texel is from the nearest pip's centre, in cells, rows running upwards."""
    up, across = (np.mgrid[0:CELL, 0:CELL] + 0.5) / CELL
    down = 1.0 - up
    cells = [
        np.min([np.hypot(across - x, down - y) for x, y in PIPS[value]], axis=0)
        for value in range(1, FACES + 1)
    ]
    return np.hstack(cells)


def inside(distance):
    """1 in a pip, 0 on the body, with a soft edge a texel or so wide."""
    return np.clip((PIP_RADIUS - distance) * CELL + 0.5, 0.0, 1.0)


def marbling():
    """Cloudy swirls from 0 to 1, that differ on every face."""
    random = np.random.default_rng(92)
    total = np.zeros((CELL, CELL * FACES))
    for octave, weight in ((3, 0.5), (6, 0.3), (12, 0.2)):
        lattice = random.random((octave + 1, octave * FACES + 1))
        total += weight * enlarge(lattice, total.shape)
    swirl = 0.5 + 0.5 * np.sin(total * 15.0)
    return swirl * 0.6 + total * 0.4


def enlarge(lattice, shape):
    """`lattice` drawn out over `shape`, eased between its points."""
    rows = np.linspace(0, lattice.shape[0] - 1.001, shape[0])
    columns = np.linspace(0, lattice.shape[1] - 1.001, shape[1])
    row, column = rows.astype(int), columns.astype(int)
    down, across = ease(rows - row)[:, None], ease(columns - column)[None, :]
    upper = lattice[row][:, column] * (1 - across) + lattice[row][:, column + 1] * across
    lower = lattice[row + 1][:, column] * (1 - across) + lattice[row + 1][:, column + 1] * across
    return upper * (1 - down) + lower * down


def ease(at):
    return at * at * (3.0 - 2.0 * at)


def base_colour(finish, distance, noise):
    body, vein, pip = (np.array(colour) for colour in (finish.body, finish.vein, finish.pip))
    veined = body + (vein - body) * (np.clip(noise * 1.6 - 0.75, 0.0, 1.0) * 0.55)[..., None]
    # The paint darkens in the crease round each pip, where light does not reach.
    crease = np.exp(-(((distance - PIP_RADIUS) / 0.012) ** 2)) * 0.45
    mask = inside(distance)[..., None]
    return (veined * (1 - mask) + pip * mask) * (1.0 - crease[..., None])


def relief(distance, noise):
    """Dimples with a rolled rim, over a faint unevenness of the body, in texels."""
    reach = (PIP_RADIUS + PIP_RIM - distance) / (PIP_RADIUS * 0.8)
    return (noise * 0.0006 - PIP_DEPTH * ease(np.clip(reach, 0.0, 1.0))) * CELL
