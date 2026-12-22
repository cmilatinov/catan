"""Scene set-up and the mesh helpers the models share."""

import bpy

MAX_TRIANGLES = 3000


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def add_mesh(name, vertices, faces, material=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.validate()
    if material is not None:
        mesh.materials.append(material)
    item = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(item)
    return item


def add_modifier(item, kind, **settings):
    modifier = item.modifiers.new(kind.title(), kind)
    for name, value in settings.items():
        setattr(modifier, name, value)


def apply_modifiers(item):
    """Bakes the modifiers of `item` into its mesh."""
    evaluated = item.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = bpy.data.meshes.new_from_object(evaluated)
    item.modifiers.clear()
    item.data = mesh


def soften(item, width, segments=2):
    """Rounds the sharp edges, then smooths the result."""
    add_modifier(
        item,
        "BEVEL",
        width=width,
        segments=segments,
        limit_method="ANGLE",
        angle_limit=0.5,
        use_clamp_overlap=True,
    )
    smooth(item)


def smooth(item):
    """Cuts the mesh into triangles, and shades the flats flat and what joins them smooth."""
    item.data.shade_smooth()
    add_modifier(item, "TRIANGULATE", keep_custom_normals=True)
    add_modifier(item, "WEIGHTED_NORMAL", weight=100, keep_sharp=True)
    apply_modifiers(item)


def join(items):
    """One object from `items`, keeping their materials and normals."""
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[0]
    if len(items) > 1:
        bpy.ops.object.join()
    return items[0]


def check_size(name, mesh):
    triangles = len(mesh.polygons)
    assert triangles <= MAX_TRIANGLES, f"{name} has {triangles} triangles"
    print(f"{name}: {triangles} triangles")


def remove(item):
    bpy.data.objects.remove(item, do_unlink=True)
