"""Mesh parts and noise shared by the board art scenes. A tile's outer radius is 1."""

import math
from dataclasses import dataclass, field
from functools import lru_cache

import bmesh
import bpy
import numpy as np

ROOT3 = math.sqrt(3.0)


def rgb(code):
    """The linear colour of an sRGB hex code such as "#d8b040"."""
    srgb = np.array([int(code[i : i + 2], 16) / 255.0 for i in (1, 3, 5)])
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def mix(a, b, amount):
    amount = np.asarray(amount)
    if amount.ndim:
        amount = amount[..., None]
    return np.asarray(a) * (1.0 - amount) + np.asarray(b) * amount


def smoothstep(low, high, value):
    t = np.clip((value - low) / (high - low), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


@lru_cache(maxsize=64)
def lattice(seed):
    return np.random.default_rng(seed).random((256, 256)) * math.tau


def noise(x, y, seed):
    """Smooth gradient noise in about [-1, 1]."""
    turns = lattice(seed)
    column, row = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - column, y - row

    def corner(dx, dy):
        angle = turns[(row + dy) % 256, (column + dx) % 256]
        return np.cos(angle) * (fx - dx) + np.sin(angle) * (fy - dy)

    u, v = fx**3 * (fx * (fx * 6 - 15) + 10), fy**3 * (fy * (fy * 6 - 15) + 10)
    low = corner(0, 0) * (1 - u) + corner(1, 0) * u
    high = corner(0, 1) * (1 - u) + corner(1, 1) * u
    return (low * (1 - v) + high * v) * 1.5


def fbm(x, y, seed, scale=1.0, octaves=4, ridged=False):
    x, y = np.asarray(x, float) * scale, np.asarray(y, float) * scale
    total, weight, amplitude = 0.0, 0.0, 1.0
    for octave in range(octaves):
        layer = noise(x + 13.7 * octave, y - 7.3 * octave, seed + octave)
        if ridged:
            layer = 1.0 - 2.0 * np.abs(layer)
        total, weight = total + layer * amplitude, weight + amplitude
        x, y, amplitude = x * 2.03, y * 2.03, amplitude * 0.5
    return total / weight


def hex_distance(x, y):
    """Distance from the centre in apothems: 1 on the edge of a pointy-top hex."""
    x, y = np.abs(x), np.abs(y)
    return np.maximum(x, 0.5 * x + 0.5 * ROOT3 * y) / (0.5 * ROOT3)


@dataclass
class Part:
    """Triangles with a colour and a roughness for each vertex."""

    points: np.ndarray
    faces: np.ndarray
    colour: np.ndarray
    roughness: np.ndarray
    smooth: bool = True

    @classmethod
    def new(cls, points, faces, colour, roughness=0.85, smooth=True):
        points = np.asarray(points, float)
        colour = np.broadcast_to(np.asarray(colour, float), points.shape).copy()
        roughness = np.broadcast_to(np.asarray(roughness, float), len(points)).copy()
        return cls(points, np.asarray(faces, int), colour, roughness, smooth)

    def placed(self, at, turn=0.0, scale=1.0, tilt=0.0, lean=0.0, tint=1.0):
        """A copy scaled, tilted about X, leaned about Y, turned about Z, moved and tinted."""
        points = self.points * np.asarray(scale)
        c, s = math.cos(tilt), math.sin(tilt)
        points = points @ np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
        c, s = math.cos(lean), math.sin(lean)
        points = points @ np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])
        c, s = math.cos(turn), math.sin(turn)
        points = points @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
        colour = np.clip(self.colour * np.asarray(tint), 0.0, 1.0)
        return Part(points + np.asarray(at), self.faces, colour, self.roughness, self.smooth)


def joined(parts):
    offsets = np.cumsum([0] + [len(part.points) for part in parts[:-1]])
    return Part(
        np.concatenate([part.points for part in parts]),
        np.concatenate([part.faces + start for part, start in zip(parts, offsets)]),
        np.concatenate([part.colour for part in parts]),
        np.concatenate([part.roughness for part in parts]),
        parts[0].smooth,
    )


@dataclass
class Stage:
    """The parts of one scene, added to Blender as one smooth and one flat mesh."""

    parts: list = field(default_factory=list)

    def add(self, *parts):
        self.parts.extend(parts)

    def build(self, material):
        for smooth in (True, False):
            chosen = [part for part in self.parts if part.smooth == smooth]
            if chosen:
                add_mesh(joined(chosen), material)


def add_mesh(part, material):
    mesh = bpy.data.meshes.new("part")
    mesh.vertices.add(len(part.points))
    mesh.vertices.foreach_set("co", part.points.ravel())
    mesh.loops.add(part.faces.size)
    mesh.loops.foreach_set("vertex_index", part.faces.ravel())
    mesh.polygons.add(len(part.faces))
    mesh.polygons.foreach_set("loop_start", np.arange(len(part.faces)) * part.faces.shape[1])
    mesh.update(calc_edges=True)
    colours = mesh.color_attributes.new("Surface", "FLOAT_COLOR", "POINT")
    colours.data.foreach_set("color", np.column_stack([part.colour, part.roughness]).ravel())
    if part.smooth:
        mesh.shade_smooth()
    else:
        mesh.shade_flat()
    mesh.materials.append(material)
    bpy.context.collection.objects.link(bpy.data.objects.new("part", mesh))


def triangles(quads):
    quads = np.asarray(quads)
    return np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])


def grid(low, high, columns, rows):
    """A flat grid's X and Y and its triangles."""
    x, y = np.meshgrid(np.linspace(low, high, columns), np.linspace(low, high, rows))
    first = (np.arange(rows - 1)[:, None] * columns + np.arange(columns - 1)).ravel()
    quads = np.column_stack([first, first + 1, first + columns + 1, first + columns])
    return x.ravel(), y.ravel(), triangles(quads)


def lathe(radii, heights, sides, wobble=None):
    """Rings of `radii` at `heights`, open at both ends; `wobble` scales each side's radius."""
    angles = np.arange(sides) * math.tau / sides
    wobble = np.ones(sides) if wobble is None else wobble
    rings = [
        np.column_stack(
            [r * wobble * np.cos(angles), r * wobble * np.sin(angles), np.full(sides, z)]
        )
        for r, z in zip(radii, heights)
    ]
    side, after = np.arange(sides), (np.arange(sides) + 1) % sides
    quads = [
        np.column_stack([side, after, after + sides, side + sides]) + ring * sides
        for ring in range(len(radii) - 1)
    ]
    return np.concatenate(rings), triangles(np.concatenate(quads))


@lru_cache(maxsize=None)
def ball(subdivisions=2):
    shape = bmesh.new()
    bmesh.ops.create_icosphere(shape, subdivisions=subdivisions, radius=1.0)
    points = np.array([vertex.co[:] for vertex in shape.verts])
    faces = np.array([[vertex.index for vertex in face.verts] for face in shape.faces])
    shape.free()
    return points, faces


def lumpy_ball(rng, subdivisions=3, roughness=0.25, scale=1.6):
    points, faces = ball(subdivisions)
    seed = int(rng.integers(1 << 30))
    offset = fbm(points[:, 0] + points[:, 2] * 1.7, points[:, 1] - points[:, 2], seed, scale)
    return points * (1.0 + roughness * offset)[:, None], faces


def box(size, colour, roughness=0.85, bevel=0.12):
    """A box standing on the ground with bevelled top edges."""
    half = np.asarray(size, float) / 2.0
    cut = bevel * half.min()
    outline = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]])
    levels = [(0.0, 0.0), (size[2] - cut, 0.0), (size[2], cut)]
    points = np.concatenate(
        [
            np.column_stack([outline * (half[:2] - inset), np.full(4, z)])
            for z, inset in levels
        ]
    )
    quads = [
        [ring * 4 + i, ring * 4 + (i + 1) % 4, ring * 4 + 4 + (i + 1) % 4, ring * 4 + 4 + i]
        for ring in range(2)
        for i in range(4)
    ]
    quads.append([8, 9, 10, 11])
    return Part.new(points, triangles(quads), colour, roughness, smooth=False)


def spread(rng, count, spacing, inside, attempts=60):
    """Up to `count` points at least `spacing` apart for which `inside(x, y)` holds."""
    points = []
    for _ in range(count * attempts):
        x, y = rng.uniform(-1.0, 1.0, 2)
        if not inside(x, y):
            continue
        if all(math.hypot(x - px, y - py) >= spacing for px, py in points):
            points.append((x, y))
            if len(points) == count:
                break
    return points
