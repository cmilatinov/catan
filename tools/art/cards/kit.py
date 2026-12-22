"""Materials, solids and props the card scenes are built from."""

import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

BEVEL_SEGMENTS = 3


def linear(colour):
    """The linear RGBA of a `#rrggbb` colour."""
    channels = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return (*(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels), 1)


class Nodes:
    """A material's node tree, for wiring it up in a few words."""

    def __init__(self, material):
        self.tree = material.node_tree
        self.shader = self.tree.nodes["Principled BSDF"]

    def add(self, kind, inputs=None, **settings):
        node = self.tree.nodes.new(kind)
        for key, value in settings.items():
            setattr(node, key, value)
        for key, value in (inputs or {}).items():
            self.set(node, key, value)
        return node

    def set(self, node, key, value):
        if isinstance(value, bpy.types.NodeSocket):
            self.tree.links.new(value, node.inputs[key])
        else:
            node.inputs[key].default_value = value

    def mix(self, factor, first, second, blend="MIX"):
        node = self.add("ShaderNodeMix", data_type="RGBA", blend_type=blend)
        self.set(node, 0, factor)
        self.set(node, 6, first)
        self.set(node, 7, second)
        return node.outputs[2]

    def math(self, operation, first, second=0.0):
        node = self.add("ShaderNodeMath", operation=operation)
        self.set(node, 0, first)
        self.set(node, 1, second)
        return node.outputs[0]

    def ramp(self, value, start, end):
        node = self.add("ShaderNodeMapRange", interpolation_type="SMOOTHSTEP")
        for key, setting in (("Value", value), ("From Min", start), ("From Max", end)):
            self.set(node, key, setting)
        return node.outputs["Result"]

    def noise(self, scale, detail=4.0, stretch=(1, 1, 1)):
        place = self.add("ShaderNodeTexCoord").outputs["Object"]
        scaled = self.add("ShaderNodeVectorMath", {0: place, 1: stretch}, operation="MULTIPLY")
        texture = self.add("ShaderNodeTexNoise", {"Vector": scaled.outputs[0], "Scale": scale,
                                                  "Detail": detail})
        return texture.outputs["Fac"]

    def bump(self, height, strength, distance):
        node = self.add("ShaderNodeBump", {"Height": height, "Strength": strength,
                                           "Distance": distance})
        self.set(self.shader, "Normal", node.outputs["Normal"])


def material(name, colour, dark=None, roughness=0.7, metallic=0.0, grain=6.0, relief=0.15,
             stretch=(1, 1, 1), variety=0.18):
    """A painted surface mottled from `dark` to `colour`, a shade different per object."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    made = bpy.data.materials.new(name)
    nodes = Nodes(made)
    mottle = nodes.noise(grain, stretch=stretch)
    spread = nodes.ramp(mottle, 0.3, 0.7)
    base = nodes.mix(spread, linear(dark or colour), linear(colour))
    pick = nodes.add("ShaderNodeObjectInfo").outputs["Random"]
    shade = nodes.math("ADD", nodes.math("MULTIPLY", pick, variety), 1 - variety / 2)
    tint = nodes.add("ShaderNodeCombineColor", {0: shade, 1: shade, 2: shade}).outputs[0]
    nodes.set(nodes.shader, "Base Color", nodes.mix(1.0, base, tint, "MULTIPLY"))
    nodes.set(nodes.shader, "Roughness", roughness)
    nodes.set(nodes.shader, "Metallic", metallic)
    if relief:
        nodes.bump(mottle, relief, 0.1)
    return made


def laid(name, light, dark, gap, length, height, on_slope=False):
    """Rows of tiles or flagstones `length` by `height`, dark in the `gap` colour between
    them. They lie on the ground, or with `on_slope` along the faces of a roof."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    made = bpy.data.materials.new(name)
    nodes = Nodes(made)
    place = nodes.add("ShaderNodeTexCoord")
    spot = place.outputs["Object"]
    if on_slope:
        level = nodes.add("ShaderNodeVectorMath", {0: place.outputs["Normal"], 1: (0, 0, 1)},
                          operation="CROSS_PRODUCT").outputs[0]
        level = nodes.add("ShaderNodeVectorMath", {0: level}, operation="NORMALIZE").outputs[0]
        along = nodes.add("ShaderNodeVectorMath", {0: spot, 1: level},
                          operation="DOT_PRODUCT").outputs["Value"]
        up = nodes.add("ShaderNodeSeparateXYZ", {0: spot}).outputs["Z"]
        spot = nodes.add("ShaderNodeCombineXYZ", {0: along, 1: up}).outputs[0]
    rows = nodes.add("ShaderNodeTexBrick", {
        "Vector": spot, "Color1": linear(light), "Color2": linear(dark), "Mortar": linear(gap),
        "Scale": 1.0, "Mortar Size": height * 0.05, "Mortar Smooth": 0.6, "Bias": 0.0,
        "Brick Width": length, "Row Height": height})
    nodes.set(nodes.shader, "Base Color", rows.outputs["Color"])
    nodes.set(nodes.shader, "Roughness", 0.75)
    nodes.bump(nodes.math("SUBTRACT", 1.0, rows.outputs["Fac"]), 0.8, 0.05)
    return made


def wood():
    return material("wood", "#b9783f", "#7d4a22", grain=3, stretch=(0.7, 7, 7), relief=0.3)


def dark_wood():
    return material("dark_wood", "#80502c", "#4d2c16", grain=3, stretch=(0.7, 7, 7), relief=0.3)


def bark():
    return material("bark", "#6d4526", "#3f2615", grain=4, stretch=(1, 5, 5), relief=0.8)


def cut_wood():
    return material("cut_wood", "#eac283", "#d09a58", grain=5)


def iron():
    return material("iron", "#6d737d", "#4a4f58", roughness=0.38, metallic=0.8, relief=0.1)


def gold():
    return material("gold", "#ffc83c", "#f0a51e", roughness=0.3, metallic=0.75, relief=0.03)


def brick():
    return material("brick", "#cf4a2c", "#a93420", grain=9, relief=0.35, variety=0.35)


def ore():
    return material("ore", "#98a4b4", "#66717f", grain=5, relief=0.4, variety=0.25)


def straw():
    return material("straw", "#f4bd38", "#d9931f", roughness=0.6, grain=8, relief=0.0, variety=0.2)


def wool():
    return material("wool", "#fffaf0", "#e9dfcd", grain=5, relief=0.5, variety=0.05)


def grass():
    return material("grass", "#86b83c", "#5c942c", grain=1.2, relief=0.25, roughness=0.9)


def leaves():
    return material("leaves", "#4f9440", "#2f6d33", grain=4, relief=0.7, variety=0.35)


def ink():
    return material("ink", "#2a2126", relief=0.0)


def finish(name, bm, surface, smooth=True, bevel=0.0):
    """Turns `bm` into an object made of `surface`."""
    mesh = bpy.data.meshes.new(name)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(surface)
    if smooth:
        mesh.shade_smooth()
        mesh.set_sharp_from_angle(angle=math.radians(50))
    made = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(made)
    if bevel:
        modifier = made.modifiers.new("bevel", "BEVEL")
        modifier.width = bevel
        modifier.segments = BEVEL_SEGMENTS
        modifier.limit_method = "ANGLE"
        made.modifiers.new("normals", "WEIGHTED_NORMAL")
    return made


def place(made, at=(0, 0, 0), turn=(0, 0, 0)):
    """Moves `made` to `at`, turned by `turn` degrees about x, y and z."""
    made.location = at
    made.rotation_euler = [math.radians(angle) for angle in turn]
    return made


def group(parts, at=(0, 0, 0), turn=(0, 0, 0), size=1.0):
    """Moves `parts` together as one prop."""
    parent = bpy.data.objects.new("group", None)
    bpy.context.collection.objects.link(parent)
    for part in parts:
        part.parent = parent
    parent.scale = (size, size, size)
    return place(parent, at, turn)


def block(size, surface, at=(0, 0, 0), turn=(0, 0, 0), bevel=0.03):
    """A box centred on `at`."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=size, verts=bm.verts)
    return place(finish("block", bm, surface, bevel=bevel), at, turn)


def cylinder(radius, length, surface, at=(0, 0, 0), turn=(0, 0, 0), top=None, sides=32,
             bevel=0.02):
    """A cylinder, or a cone when its `top` radius differs, along its own z axis."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=radius,
                          radius2=radius if top is None else top, depth=length)
    return place(finish("cylinder", bm, surface, bevel=bevel), at, turn)


def ball(radius, surface, at=(0, 0, 0), stretch=(1, 1, 1), turn=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=radius)
    bmesh.ops.scale(bm, vec=stretch, verts=bm.verts)
    return place(finish("ball", bm, surface), at, turn)


def lumpy(radius, surface, seed, at=(0, 0, 0), rough=0.35, frequency=1.4,
          faceted=False):
    """A ball pushed in and out by noise: a rock when `faceted`, else a bush."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=2 if faceted else 4, radius=radius)
    shift = Vector((seed * 7.3, seed * 3.1, seed * 5.7))
    for vertex in bm.verts:
        push = noise.noise(vertex.co / radius * frequency + shift)
        vertex.co *= 1 + push * rough * 2
    return place(finish("lumpy", bm, surface, smooth=not faceted,
                        bevel=radius * 0.05 if faceted else 0), at)


def tube(points, radius, surface, closed=False, sides=12):
    """A round bar swept through `points`."""
    bm = bmesh.new()
    path = [Vector(point) for point in points]
    rings = []
    side = None
    for index, point in enumerate(path):
        if closed:
            along = path[(index + 1) % len(path)] - path[index - 1]
        else:
            along = path[min(index + 1, len(path) - 1)] - path[max(index - 1, 0)]
        along.normalize()
        if side is None:
            side = along.orthogonal()
        side = (side - along * side.dot(along)).normalized()
        other = along.cross(side)
        turns = [math.tau * step / sides for step in range(sides)]
        rings.append([bm.verts.new(point + (side * math.cos(t) + other * math.sin(t)) * radius)
                      for t in turns])
    pairs = list(zip(rings, rings[1:] + rings[:1])) if closed else list(zip(rings, rings[1:]))
    for ring, following in pairs:
        for step in range(sides):
            after = (step + 1) % sides
            bm.faces.new((ring[step], ring[after], following[after], following[step]))
    if not closed:
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
    return finish("tube", bm, surface)


def prism(outline, depth, surface, at=(0, 0, 0), turn=(0, 0, 0), bevel=0.03):
    """An outline in the x-z plane, given depth along y and centred on it."""
    bm = bmesh.new()
    front = [bm.verts.new((x, -depth / 2, z)) for x, z in outline]
    back = [bm.verts.new((x, depth / 2, z)) for x, z in outline]
    bm.faces.new(front)
    bm.faces.new(back[::-1])
    for index in range(len(outline)):
        after = (index + 1) % len(outline)
        bm.faces.new((front[index], back[index], back[after], front[after]))
    return place(finish("prism", bm, surface, bevel=bevel), at, turn)


def star(points, outer, inner):
    """The outline of a star with one point up."""
    corners = []
    for index in range(points * 2):
        reach = outer if index % 2 == 0 else inner
        angle = math.pi * index / points
        corners.append((math.sin(angle) * reach, math.cos(angle) * reach))
    return corners


def log(length, radius):
    """A log along x with pale sawn ends."""
    parts = [cylinder(radius, length, bark(), turn=(0, 90, 0), bevel=0.03)]
    for end in (-1, 1):
        for reach, surface in ((0.82, cut_wood()), (0.45, wood()), (0.33, cut_wood())):
            parts.append(cylinder(radius * reach, 0.02, surface, turn=(0, 90, 0), bevel=0,
                                  at=(end * (length / 2 + (1 - reach) * 0.03), 0, 0)))
    return group(parts)


def template(name, build):
    """The mesh called `name`, made with `build` the first time a scene needs it."""
    if name not in bpy.data.meshes:
        bpy.data.objects.remove(build(name))
    return bpy.data.meshes[name]


def copy_of(mesh):
    made = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(made)
    return made


def straw_mesh(name):
    """One stalk of straw, a unit long from the origin up z."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, segments=6, radius1=0.026, radius2=0.026, depth=1,
                          matrix=Matrix.Translation((0, 0, 0.5)))
    return finish(name, bm, straw())


def ear_mesh(name):
    """A plump wheat ear a unit long, growing from the origin up z."""
    bm = bmesh.new()
    rows, around = 6, 3
    for row in range(rows):
        for step in range(around):
            angle = math.tau * step / around + row * math.pi / around
            out = Vector((math.cos(angle), math.sin(angle), 0))
            centre = out * 0.15 * (1.1 - 0.12 * row) + Vector((0, 0, 0.15 + row * 0.16))
            aim = (out * 0.35 + Vector((0, 0, 1))).to_track_quat("Z", "Y").to_matrix().to_4x4()
            shape = Matrix.Diagonal((0.1, 0.1, 0.19, 1))
            bmesh.ops.create_icosphere(bm, subdivisions=2, radius=1,
                                       matrix=Matrix.Translation(centre) @ aim @ shape)
    return finish(name, bm, material("ears", "#ffcf4d", "#eaa22a", relief=0, roughness=0.55,
                                     variety=0.25))


def aimed(made, start, along, scale):
    """Stands `made` on `start` with its z axis `along`."""
    made.location = start
    made.rotation_euler = along.to_track_quat("Z", "Y").to_euler()
    made.scale = scale
    return made


def sheaf(rng, tie, stalks=70, height=1.5):
    """A sheaf of wheat standing on its cut end, tied at the waist."""
    parts = []
    for _ in range(stalks):
        angle = rng.uniform(0, math.tau)
        reach = math.sqrt(rng.random())
        out = Vector((math.cos(angle), math.sin(angle), 0)) * reach
        foot = out * 0.36
        waist = out * 0.2 + Vector((0, 0, height * 0.45))
        head = out * 0.42 + Vector((0, 0, height * rng.uniform(0.76, 0.96) - reach * 0.1))
        for start, end in ((foot, waist), (waist, head)):
            run = end - start
            parts.append(aimed(copy_of(template("straw", straw_mesh)), start, run,
                               (1, 1, run.length * 1.04)))
        parts.append(aimed(copy_of(template("ear", ear_mesh)), head, head - waist + out * 0.25,
                           (0.38, 0.38, 0.5)))
    band = [(math.cos(a) * 0.235, math.sin(a) * 0.235, height * 0.45)
            for a in (math.tau * i / 32 for i in range(32))]
    parts.append(tube(band, 0.055, tie, closed=True))
    return group(parts)


def sheep(rng):
    """A sheep facing +x, its feet at the origin's height."""
    parts = [ball(0.5, wool(), (0, 0, 0.78), (1.25, 0.9, 0.86))]
    for index in range(70):
        height = 1 - 2 * (index + 0.5) / 70
        ring = math.sqrt(1 - height * height)
        angle = index * 2.39996
        spot = (math.cos(angle) * ring * 0.6, math.sin(angle) * ring * 0.43, 0.78 + height * 0.42)
        parts.append(ball(rng.uniform(0.13, 0.18), wool(), spot))
    face = material("sheep_face", "#4a3a3c", "#392c2f", relief=0.05)
    parts.append(ball(0.2, face, (0.78, 0, 1.02), (1.25, 0.85, 0.95), (0, 28, 0)))
    for offset in (-0.09, 0, 0.09):
        parts.append(ball(0.13, wool(), (0.66, offset, 1.21)))
    for side in (-1, 1):
        parts.append(ball(0.12, face, (0.66, side * 0.24, 1.08), (0.6, 1.3, 0.4),
                          (side * -25, 0, 0)))
        eye = material("eye", "#ffffff", relief=0, roughness=0.2)
        parts.append(ball(0.045, eye, (0.9, side * 0.13, 1.07)))
        parts.append(ball(0.026, ink(), (0.935, side * 0.142, 1.07)))
        for along in (-0.32, 0.32):
            parts.append(cylinder(0.065, 0.5, face, (along, side * 0.2, 0.25)))
    return group(parts)


def tree(rng, height):
    """A round-topped tree standing on the origin."""
    parts = [cylinder(height * 0.07, height * 0.5, bark(), (0, 0, height * 0.22))]
    seeds = rng.sample(range(100), 4)
    crowns = ((0, 0, 0.66, 0.3), (-0.17, -0.06, 0.5, 0.21), (0.18, -0.04, 0.53, 0.22),
              (0.03, -0.14, 0.45, 0.19))
    for seed, (x, y, z, radius) in zip(seeds, crowns):
        parts.append(lumpy(radius * height, leaves(), seed, rough=0.16, frequency=2.2,
                           at=(x * height, y * height, z * height)))
    return group(parts)


def chain(points, link, surface):
    """A chain of links of length `link` through `points`, every other one turned."""
    parts = []
    path = [Vector(point) for point in points]
    for index, (start, end) in enumerate(zip(path, path[1:])):
        loop = []
        for step in range(28):
            angle = math.tau * step / 28
            flat = math.copysign(link * 0.24, math.cos(angle))
            loop.append((flat + math.cos(angle) * link * 0.34, math.sin(angle) * link * 0.34, 0))
        part = tube(loop, link * 0.12, surface, closed=True)
        aim = (end - start).to_track_quat("X", "Z")
        part.rotation_mode = "QUATERNION"
        part.rotation_quaternion = aim @ Matrix.Rotation(
            math.radians(20 + 90 * (index % 2)), 3, "X").to_quaternion()
        part.location = (start + end) / 2
        parts.append(part)
    return parts


def padlock():
    """A brass padlock facing -y, its body centred on the origin."""
    parts = [block((1.3, 0.5, 1.1), gold(), bevel=0.16)]
    for side in (-1, 1):
        parts.append(block((1.36, 0.54, 0.1), gold(), (0, 0, side * 0.36), bevel=0.04))
    bow = [(-0.4, 0, 0.45), (-0.4, 0, 0.85)]
    bow += [(-math.cos(a) * 0.4, 0, 0.85 + math.sin(a) * 0.42)
            for a in (math.pi * i / 16 for i in range(1, 16))]
    bow += [(0.4, 0, 0.85), (0.4, 0, 0.45)]
    parts.append(tube(bow, 0.115, iron(), sides=20))
    parts.append(cylinder(0.13, 0.06, ink(), (0, -0.25, 0.06), (90, 0, 0), bevel=0))
    keyhole = [(-0.05, 0.05), (0.05, 0.05), (0.1, -0.25), (-0.1, -0.25)]
    parts.append(prism(keyhole, 0.06, ink(), (0, -0.25, 0), bevel=0))
    return group(parts)


def seeded(name):
    """A random source of a scene's own, the same on every run."""
    return random.Random(name)
