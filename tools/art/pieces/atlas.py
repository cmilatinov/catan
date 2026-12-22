"""Unwraps the pieces into one shared UV layout and bakes their maps."""

import bmesh
import bpy
import numpy as np

import images
import obj_file
from scene import check_size, join

SIZE = 1024
# The pieces stand apart while baking, so none darkens or wears another.
SPACING = 1.5
MARGIN = 12


def unwrap(pieces):
    """The pieces joined side by side, each face tagged with its piece, sharing one layout."""
    for index, (name, item) in enumerate(pieces.items()):
        drop_underside(item.data)
        check_size(name, item.data)
        for vertex in item.data.vertices:
            vertex.co.x += index * SPACING
        tag = item.data.attributes.new("piece", "INT", "FACE")
        for entry in tag.data:
            entry.value = index
    whole = join(list(pieces.values()))
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=1.25, island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(
        rotate=True, margin_method="FRACTION", margin=0.008, shape_method="CONCAVE"
    )
    bpy.ops.object.mode_set(mode="OBJECT")
    return whole


def drop_underside(mesh):
    """Removes the faces standing on the board, which nobody sees."""
    normals = [tuple(corner.vector) for corner in mesh.corner_normals]
    kept = [
        loop
        for face in mesh.polygons
        if not stands_on_board(mesh, face.vertices)
        for loop in face.loop_indices
    ]
    shape = bmesh.new()
    shape.from_mesh(mesh)
    under = [face for face in shape.faces if all(abs(v.co.z) < 1e-5 for v in face.verts)]
    bmesh.ops.delete(shape, geom=under, context="FACES")
    shape.to_mesh(mesh)
    shape.free()
    mesh.normals_split_custom_set([normals[loop] for loop in kept])


def stands_on_board(mesh, vertices):
    return all(abs(mesh.vertices[vertex].co.z) < 1e-5 for vertex in vertices)


def write_models(folder, whole, names):
    tags = whole.data.attributes["piece"].data
    for index, name in enumerate(names):
        faces = [face for face in whole.data.polygons if tags[face.index].value == index]
        obj_file.write(folder / f"{name}.obj", name, whole.data, faces, index * SPACING)


def bake(folder, whole, samples):
    """Bakes the shared base colour, roughness and normal maps of `whole`."""
    cycles = bpy.context.scene.cycles
    bpy.context.scene.render.engine = "CYCLES"
    cycles.device = "CPU"
    cycles.samples = samples
    cycles.seed = 0
    tone = bake_values(whole, "Tone")
    images.save(folder / "pieces_base.jpg", images.grey(images.encode_srgb(tone)))
    roughness = bake_values(whole, "Roughness")
    images.save(folder / "pieces_roughness.jpg", images.grey(roughness))
    height = bake_values(whole, "Height") * texels_per_unit(whole.data)
    images.save(folder / "pieces_normal.jpg", images.normals(height))


def bake_values(whole, shader):
    """The values the materials' `shader` node gives over the layout, rows running upwards."""
    image = bpy.data.images.new(shader, SIZE, SIZE, float_buffer=True)
    image.colorspace_settings.name = "Non-Color"
    for material in whole.data.materials:
        nodes = material.node_tree.nodes
        material.node_tree.links.new(nodes[shader].outputs[0], nodes["Output"].inputs["Surface"])
        nodes["Target"].image = image
        nodes.active = nodes["Target"]
    bpy.ops.object.bake(type="EMIT", margin=MARGIN, use_clear=True)
    pixels = np.empty(SIZE * SIZE * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    values = pixels.reshape(SIZE, SIZE, 4)[..., 0]
    painted = values > 0.0
    # A plain ground between the islands keeps distant, shrunken views of the map clean.
    return np.where(painted, values, np.median(values[painted]))


def texels_per_unit(mesh):
    """How many texels one unit of the surface spans; the layout keeps it even."""
    uv = mesh.uv_layers.active.data
    flat = 0.0
    for face in mesh.polygons:
        a, b, c = (uv[loop].uv for loop in face.loop_indices)
        flat += abs((b - a).cross(c - a)) * 0.5
    return SIZE * (flat / sum(face.area for face in mesh.polygons)) ** 0.5
