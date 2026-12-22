"""Reads and writes triangle meshes as OBJ."""

from scene import add_mesh


class Lines:
    """One kind of OBJ entry, numbered from 1, each distinct value written once."""

    def __init__(self, keyword):
        self.keyword = keyword
        self.numbers = {}

    def index(self, *values):
        text = " ".join(f"{value + 0.0:.6f}" for value in values).replace("-0.000000", "0.000000")
        return self.numbers.setdefault(text, len(self.numbers) + 1)

    def lines(self):
        return [f"{self.keyword} {text}" for text in self.numbers]


def read(path, name):
    """The shape in `path` as an object, turned back from how `write` turns it."""
    vertices, faces = [], []
    for line in path.read_text().splitlines():
        keyword, *values = line.split() or [""]
        if keyword == "v":
            across, up, away = map(float, values)
            vertices.append((across, away, up))
        elif keyword == "f":
            corners = [int(corner.split("/")[0]) - 1 for corner in values]
            faces.append(tuple(reversed(corners)))
    return add_mesh(name, vertices, faces)


def write(path, name, mesh, faces=None, shift=0.0):
    """Writes `faces` of `mesh`, all of them by default, moved back by `shift` along X.

    Up becomes Y and away from the viewer becomes Z, which mirrors the axes, so each
    triangle's corners are written in reverse."""
    positions, uvs, normals = Lines("v"), Lines("vt"), Lines("vn")
    triangles = []
    for face in mesh.polygons if faces is None else faces:
        corners = []
        for loop in reversed(face.loop_indices):
            at = mesh.vertices[mesh.loops[loop].vertex_index].co
            normal = mesh.corner_normals[loop].vector
            uv = mesh.uv_layers.active.data[loop].uv
            position_index = positions.index(at.x - shift, at.z, at.y)
            uv_index = uvs.index(uv.x, uv.y)
            normal_index = normals.index(normal.x, normal.z, normal.y)
            corners.append(f"{position_index}/{uv_index}/{normal_index}")
        triangles.append("f " + " ".join(corners))
    header = ["# Written by tools/art/pieces/build.py", f"o {name}"]
    lines = [*header, *positions.lines(), *uvs.lines(), *normals.lines(), *triangles]
    path.write_text("\n".join(lines) + "\n", newline="\n")
    print(f"wrote {path}")
