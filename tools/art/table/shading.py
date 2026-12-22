"""Procedural materials for the high-poly parts, written as arithmetic on shader sockets.

A `Value` wraps one socket of a node tree, so a shader reads as a formula instead of a list
of nodes and links. Every material here ends in a `Surface`, and `bake.py` bakes its fields
one at a time.
"""

from dataclasses import dataclass

import bpy


@dataclass
class Value:
    """A number or vector computed by a node tree."""

    tree: bpy.types.NodeTree
    socket: object

    def _math(self, operation, *others):
        node = self.tree.nodes.new("ShaderNodeMath")
        node.operation = operation
        for index, value in enumerate((self, *others)):
            connect(self.tree, value, node.inputs[index])
        return Value(self.tree, node.outputs[0])

    def __add__(self, other):
        return self._math("ADD", other)

    __radd__ = __add__

    def __sub__(self, other):
        return self._math("SUBTRACT", other)

    def __rsub__(self, other):
        return (self * -1.0) + other

    def __mul__(self, other):
        return self._math("MULTIPLY", other)

    __rmul__ = __mul__

    def __truediv__(self, other):
        return self._math("DIVIDE", other)

    def abs(self):
        return self._math("ABSOLUTE")

    def sqrt(self):
        return self._math("SQRT")

    def fract(self):
        return self._math("FRACT")

    def sin(self):
        return self._math("SINE")

    def max(self, other):
        return self._math("MAXIMUM", other)

    def min(self, other):
        return self._math("MINIMUM", other)

    def smoothstep(self, low, high):
        """0 below `low`, 1 above `high`, smooth between."""
        node = self.tree.nodes.new("ShaderNodeMapRange")
        node.interpolation_type = "SMOOTHSTEP"
        connect(self.tree, self, node.inputs["Value"])
        node.inputs["From Min"].default_value = low
        node.inputs["From Max"].default_value = high
        return Value(self.tree, node.outputs["Result"])

    def below(self, high, soft):
        """1 below `high`, 0 above `high + soft`."""
        return 1.0 - self.smoothstep(high, high + soft)


def connect(tree, value, socket):
    if isinstance(value, Value):
        tree.links.new(value.socket, socket)
    else:
        socket.default_value = value


@dataclass
class Point:
    """Three values: a position in some space."""

    x: Value
    y: Value
    z: Value


@dataclass
class Surface:
    """What a bake can read off a material: linear colours, and a height in world units."""

    base_colour: Value
    roughness: Value
    height: Value
    metallic: Value | float = 0.0
    emission: Value | float = 0.0


@dataclass(frozen=True)
class Colour:
    """A colour in sRGB, as a colour picker shows it."""

    red: float
    green: float
    blue: float

    def linear(self):
        def decode(level):
            return level / 12.92 if level <= 0.04045 else ((level + 0.055) / 1.055) ** 2.4

        return (decode(self.red), decode(self.green), decode(self.blue), 1.0)


class Shader:
    """Builds one material's node tree."""

    def __init__(self, name):
        self.material = bpy.data.materials.new(name)
        self.tree = self.material.node_tree
        self.tree.nodes.clear()

    def attribute(self, name):
        node = self.tree.nodes.new("ShaderNodeAttribute")
        node.attribute_name = name
        return node

    def point(self, name):
        split = self.tree.nodes.new("ShaderNodeSeparateXYZ")
        self.tree.links.new(self.attribute(name).outputs["Vector"], split.inputs[0])
        return Point(*(Value(self.tree, split.outputs[axis]) for axis in ("X", "Y", "Z")))

    def number(self, name):
        return Value(self.tree, self.attribute(name).outputs["Fac"])

    def noise(self, x, y, z, detail=2.0, roughness=0.5):
        """Fractal noise at a point, about 0 to 1 with its middle at 0.5."""
        join = self.tree.nodes.new("ShaderNodeCombineXYZ")
        for value, socket in zip((x, y, z), join.inputs):
            connect(self.tree, value, socket)
        node = self.tree.nodes.new("ShaderNodeTexNoise")
        self.tree.links.new(join.outputs[0], node.inputs["Vector"])
        node.inputs["Scale"].default_value = 1.0
        node.inputs["Detail"].default_value = detail
        node.inputs["Roughness"].default_value = roughness
        return Value(self.tree, node.outputs[0])

    def mix(self, amount, first, second):
        """`first` where `amount` is 0, `second` where it is 1. Takes colours."""
        node = self.tree.nodes.new("ShaderNodeMix")
        node.data_type = "RGBA"
        node.clamp_factor = True
        connect(self.tree, amount, node.inputs[0])
        for colour, socket in ((first, node.inputs[6]), (second, node.inputs[7])):
            connect(self.tree, colour.linear() if isinstance(colour, Colour) else colour, socket)
        return Value(self.tree, node.outputs[2])

    def scaled(self, colour, by):
        """The colour with every channel multiplied by the number `by`."""
        node = self.tree.nodes.new("ShaderNodeVectorMath")
        node.operation = "SCALE"
        level = colour.linear()[:3] if isinstance(colour, Colour) else colour
        connect(self.tree, level, node.inputs[0])
        connect(self.tree, by, node.inputs["Scale"])
        return Value(self.tree, node.outputs[0])

    def finish(self, surface):
        """Connects `surface`, leaving one emitter per field for the bakes to choose from."""
        tree = self.tree
        bump = tree.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 1.0
        bump.inputs["Distance"].default_value = 1.0
        connect(tree, surface.height, bump.inputs["Height"])
        lit = tree.nodes.new("ShaderNodeBsdfDiffuse")
        tree.links.new(bump.outputs[0], lit.inputs["Normal"])
        self._output("relief", lit)
        for name in ("base_colour", "roughness", "metallic", "emission"):
            value = getattr(surface, name)
            emitter = tree.nodes.new("ShaderNodeEmission")
            level = value if isinstance(value, Value) else (value, value, value, 1.0)
            connect(tree, level, emitter.inputs["Color"])
            self._output(name, emitter)
        return self.material

    def _output(self, name, shader):
        node = self.tree.nodes.new("ShaderNodeOutputMaterial")
        node.name = name
        self.tree.links.new(shader.outputs[0], node.inputs["Surface"])


def show_field(field):
    """Makes every material built here output `field`: `relief` or a `Surface` field."""
    for material in bpy.data.materials:
        node = material.node_tree.nodes.get(field) if material.node_tree else None
        if node:
            material.node_tree.nodes.active = node
            node.is_active_output = True
