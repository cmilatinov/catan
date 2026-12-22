"""Mesh building for the room: every length is in metres, Z is up."""

import math
import random

import bpy
from mathutils import Matrix, Vector, noise


def standing(x, y, z=0.0, facing=(0.0, 1.0)):
    """The frame of something standing at a point, whose own +Y axis points along `facing`."""
    turn = math.atan2(-facing[0], facing[1])
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z")


def tilted(x, y, z, pitch=0.0, roll=0.0, turn=0.0):
    """A frame moved to a point, then turned: angles are in degrees."""
    return (
        Matrix.Translation((x, y, z))
        @ Matrix.Rotation(math.radians(turn), 4, "Z")
        @ Matrix.Rotation(math.radians(pitch), 4, "X")
        @ Matrix.Rotation(math.radians(roll), 4, "Y")
    )


class Builder:
    """Gathers shapes that share one material into one object.

    Shapes are given in the builder's `frame`. Each one keeps its own vertices, so the
    materials can vary by "random per island", and carries texture coordinates in metres
    whose u runs along its longest side, so wood grain follows each board.
    """

    def __init__(self, name, material, frame=None, seed=1):
        self.name = name
        self.material = material
        self.frame = frame or Matrix.Identity(4)
        self.random = random.Random(f"{name}{seed}")
        self.vertices = []
        self.faces = []
        self.coordinates = []

    def add(self, vertices, faces, coordinates):
        """Adds faces over `vertices`, with one (u, v) pair for each face corner."""
        first = len(self.vertices)
        self.vertices.extend(self.frame @ Vector(vertex) for vertex in vertices)
        self.faces.extend([first + index for index in face] for face in faces)
        self.coordinates.extend(coordinates)

    def box(self, centre, size, frame=None):
        half = Vector(size) * 0.5
        place = Matrix.Translation(centre) @ (frame or Matrix.Identity(4))
        corners = [
            Vector((x * half.x, y * half.y, z * half.z))
            for x in (-1, 1)
            for y in (-1, 1)
            for z in (-1, 1)
        ]
        faces = [
            (0, 1, 3, 2),
            (4, 6, 7, 5),
            (0, 4, 5, 1),
            (2, 3, 7, 6),
            (0, 2, 6, 4),
            (1, 5, 7, 3),
        ]
        shift = Vector((self.random.random() * 50, self.random.random() * 50))
        by_length = sorted(range(3), key=lambda axis: -size[axis])
        coordinates = []
        for index, face in enumerate(faces):
            along, across = [axis for axis in by_length if axis != index // 2]
            for corner in face:
                point = corners[corner]
                coordinates.append((point[along] + shift.x, point[across] + shift.y))
        self.add([place @ corner for corner in corners], faces, coordinates)

    def sheet(self, corners, size=None):
        """A quad; with `size`, (u, v) covers that many metres, else 0 to 1."""
        width, height = size or (1.0, 1.0)
        spans = [(0, 0), (width, 0), (width, height), (0, height)]
        self.add(corners, [(0, 1, 2, 3)], spans)

    def grid(self, columns, rows, point):
        """A surface of `columns` by `rows` cells through `point(u, v)`, u and v in 0 to 1."""
        vertices = [
            point(column / columns, row / rows)
            for row in range(rows + 1)
            for column in range(columns + 1)
        ]
        faces, coordinates = [], []
        for row in range(rows):
            for column in range(columns):
                start = row * (columns + 1) + column
                faces.append((start, start + 1, start + columns + 2, start + columns + 1))
                for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    coordinates.append(((column + u) / columns, (row + v) / rows))
        self.add(vertices, faces, coordinates)

    def lathe(self, centre, outline, segments=32, frame=None):
        """Turns an outline of (radius, height) points round the vertical through `centre`."""
        place = Matrix.Translation(centre) @ (frame or Matrix.Identity(4))
        steps = len(outline) - 1

        def point(u, v):
            radius, height = outline[round(v * steps)]
            angle = u * math.tau
            return place @ Vector((radius * math.cos(angle), radius * math.sin(angle), height))

        self.grid(segments, steps, point)

    def rod(self, start, end, radius, segments=12):
        """A closed round bar from `start` to `end`."""
        start, end = Vector(start), Vector(end)
        axis = end - start
        turn = Vector((0, 0, 1)).rotation_difference(axis).to_matrix().to_4x4()
        outline = [(0.0, 0.0), (radius, 0.0), (radius, axis.length), (0.0, axis.length)]
        self.lathe(start, outline, segments, turn)

    def ball(self, centre, radius, segments=16):
        outline = [
            (radius * math.sin(math.pi * step / 10), -radius * math.cos(math.pi * step / 10))
            for step in range(11)
        ]
        self.lathe(centre, outline, segments)

    def cushion(self, centre, size, roundness=5.0, frame=None, ripple=0.006):
        """A padded box: a higher `roundness` is squarer. `ripple` wrinkles the surface."""
        half = Vector(size) * 0.5
        place = Matrix.Translation(centre) @ (frame or Matrix.Identity(4))
        shift = Vector((self.random.random() * 90, 0, 0))

        def on_side(axis, sign):
            def point(u, v):
                cube = Vector((0, 0, 0))
                cube[axis] = sign
                cube[(axis + 1) % 3] = (u * 2 - 1) * sign
                cube[(axis + 2) % 3] = v * 2 - 1
                length = sum(abs(part) ** roundness for part in cube) ** (1 / roundness)
                unit = cube / length
                body = Vector((unit.x * half.x, unit.y * half.y, unit.z * half.z))
                lift = noise.noise(body * 7 + shift) + 0.5 * noise.noise(body * 17 + shift)
                return place @ (body + unit * lift * ripple)

            return point

        for axis in range(3):
            for sign in (-1, 1):
                self.grid(14, 14, on_side(axis, sign))

    def stone(self, corners, normal, depth, rough=0.012):
        """A rounded stone over a quad of a wall, standing `depth` out along `normal`."""
        corners = [Vector(corner) for corner in corners]
        normal = Vector(normal)
        width = (corners[1] - corners[0]).length
        height = (corners[3] - corners[0]).length
        shift = Vector((self.random.random() * 90, self.random.random() * 90, 0))

        def point(u, v):
            low = corners[0].lerp(corners[1], u)
            high = corners[3].lerp(corners[2], u)
            base = low.lerp(high, v)
            edge = min(u * width, (1 - u) * width, v * height, (1 - v) * height)
            rise = min(edge / 0.035, 1.0)
            rounded = math.sqrt(1 - (1 - rise) ** 2)
            bumps = noise.noise(base * 5 + shift) + 0.45 * noise.noise(base * 15 + shift)
            return base + normal * (rounded * (depth + bumps * rough * 1.6) - 0.004)

        columns = max(8, round(width / 0.018))
        rows = max(8, round(height / 0.018))
        self.grid(columns, rows, point)

    def finish(self, bevel=0.0, smooth=False):
        """Makes the object, rounding edges by `bevel` metres."""
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata(self.vertices, [], self.faces)
        layer = mesh.uv_layers.new(name="metres")
        layer.data.foreach_set("uv", [part for pair in self.coordinates for part in pair])
        mesh.materials.append(self.material)
        mesh.validate()
        thing = bpy.data.objects.new(self.name, mesh)
        bpy.context.collection.objects.link(thing)
        if smooth:
            mesh.shade_smooth()
        if bevel:
            modifier = thing.modifiers.new("bevel", "BEVEL")
            modifier.width = bevel
            modifier.segments = 2
            modifier.limit_method = "ANGLE"
            modifier.harden_normals = True
            mesh.shade_smooth()
        return thing


def leave_lighting_to_lamps(thing):
    """Keeps a glowing object from lighting others, which its own lamp does with far less
    noise."""
    thing.visible_shadow = False
    thing.visible_diffuse = False


def lamp(name, position, watts, colour, radius=0.04):
    """A point light, unseen itself."""
    data = bpy.data.lights.new(name, "POINT")
    data.energy = watts
    data.color = colour
    data.shadow_soft_size = radius
    return place_light(data, Matrix.Translation(position))


def panel_light(name, frame, width, height, watts, colour):
    """A rectangular light, unseen itself, that shines along its frame's -Z axis."""
    data = bpy.data.lights.new(name, "AREA")
    data.shape = "RECTANGLE"
    data.size, data.size_y = width, height
    data.energy = watts
    data.color = colour
    return place_light(data, frame)


def place_light(data, frame):
    thing = bpy.data.objects.new(data.name, data)
    thing.matrix_world = frame
    thing.visible_camera = False
    bpy.context.collection.objects.link(thing)
    return thing
