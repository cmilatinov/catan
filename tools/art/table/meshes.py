"""Mesh helpers: outlines drawn from lines and curves, and grids of points joined into quads."""

from dataclasses import dataclass, field

import bpy
import numpy as np


@dataclass(frozen=True)
class OutlinePoint:
    """A point of a cross-section: how far out it is, and how high."""

    out: float
    up: float

    def towards(self, other, share):
        return OutlinePoint(
            self.out + (other.out - self.out) * share, self.up + (other.up - self.up) * share
        )

    def distance(self, other):
        return float(np.hypot(other.out - self.out, other.up - self.up))


class Outline:
    """A cross-section drawn point by point. `steps` is how many pieces each curve takes."""

    def __init__(self, start, steps):
        self.points = [start]
        self.steps = steps

    def line(self, end):
        self.points.append(end)
        return self

    def curve(self, control, end):
        """A quadratic curve that leaves towards `control` and arrives from it."""
        start = self.points[-1]
        for step in range(1, self.steps + 1):
            share = step / self.steps
            self.points.append(
                start.towards(control, share).towards(control.towards(end, share), share)
            )
        return self


def softened(points, radius, passes):
    """The outline with its corners cut back by at most `radius`, once per pass."""
    for _ in range(passes):
        cut = [points[0]]
        for before, corner, after in zip(points, points[1:], points[2:]):
            for neighbour in (before, after):
                reach = min(radius, corner.distance(neighbour) * 0.3)
                cut.append(corner.towards(neighbour, reach / max(corner.distance(neighbour), 1e-9)))
        cut.append(points[-1])
        points = cut
        radius *= 0.5
    return points


def resampled(points, spacing):
    """The outline with points every `spacing` along it, keeping its shape."""
    out = np.array([point.out for point in points])
    up = np.array([point.up for point in points])
    along = travelled(points)
    count = max(2, int(np.ceil(along[-1] / spacing)) + 1)
    at = np.linspace(0.0, along[-1], count)
    return [
        OutlinePoint(float(o), float(u))
        for o, u in zip(np.interp(at, along, out), np.interp(at, along, up))
    ]


def travelled(points):
    """The distance along the outline to each point."""
    steps = [first.distance(second) for first, second in zip(points, points[1:])]
    return np.concatenate([[0.0], np.cumsum(steps)])


def edge_wear(points, reach):
    """How much each point of an evenly spaced outline sticks out: near 1 on a corner that
    turns outwards within `reach`, near -1 in a groove, 0 on the flat. The surface faces the
    side to the left of the outline's direction, with `out` to the right and `up` up."""
    out = np.array([point.out for point in points])
    up = np.array([point.up for point in points])
    spacing = max(float(np.mean(np.diff(travelled(points)))), 1e-9)
    offset = max(1, int(round(reach / spacing)))
    kernel = np.hanning(2 * offset + 3)[1:-1]
    kernel /= kernel.sum()

    def smooth(values):
        return np.convolve(np.pad(values, offset, mode="edge"), kernel, mode="valid")

    normal_out, normal_up = -np.gradient(up), np.gradient(out)
    length = np.maximum(np.hypot(normal_out, normal_up), 1e-9)
    raised = (out - smooth(out)) * normal_out / length + (up - smooth(up)) * normal_up / length
    return np.clip(raised / (0.12 * reach), -1.0, 1.0)


@dataclass
class Grid:
    """Rows of points joined into quads. `x`, `y`, `z` hold one row per outline point and one
    column per station along the part; `uv_u` and `uv_v` are texture coordinates, and
    `attributes` are named per-point arrays for the shaders, vectors with a last axis of 3."""

    x: np.ndarray
    y: np.ndarray
    z: np.ndarray
    uv_u: np.ndarray = None
    uv_v: np.ndarray = None
    attributes: dict = field(default_factory=dict)
    flip: bool = False

    def build(self, name, material=None):
        rows, columns = self.x.shape
        vertices = np.stack([self.x, self.y, self.z], axis=-1).reshape(-1, 3)
        index = np.arange(rows * columns).reshape(rows, columns)
        corners = (index[:-1, :-1], index[:-1, 1:], index[1:, 1:], index[1:, :-1])
        faces = np.stack(corners[::-1] if self.flip else corners, axis=-1).reshape(-1, 4)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(vertices, [], faces)
        self._add_uvs(mesh, faces)
        self._add_attributes(mesh)
        mesh.shade_smooth()
        if material:
            mesh.materials.append(material)
        thing = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(thing)
        return thing

    def _add_uvs(self, mesh, faces):
        if self.uv_u is None:
            return
        layer = mesh.uv_layers.new(name="UVMap")
        uv = np.stack([self.uv_u, self.uv_v], axis=-1).reshape(-1, 2)
        layer.uv.foreach_set("vector", uv[faces.reshape(-1)].reshape(-1).astype(np.float32))

    def _add_attributes(self, mesh):
        for name, values in self.attributes.items():
            vector = values.ndim == 3
            layer = mesh.attributes.new(name, "FLOAT_VECTOR" if vector else "FLOAT", "POINT")
            layer.data.foreach_set(
                "vector" if vector else "value", values.reshape(-1).astype(np.float32)
            )


def joined(name, things):
    """One object holding every object of `things`, which it replaces, with the transforms
    applied."""
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.data = thing.data.copy()
        thing.data.transform(thing.matrix_world)
        thing.matrix_world.identity()
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    whole.name = name
    whole.data.name = name
    return whole


def duplicate(thing):
    copy = thing.copy()
    copy.data = thing.data.copy()
    bpy.context.scene.collection.objects.link(copy)
    return copy
