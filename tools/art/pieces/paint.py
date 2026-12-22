"""The painted wood the pieces are baked from: one procedural material per painted part.

The maps carry no hue. The base colour is how light the paint is, and the game multiplies it
by the player's colour, so the roof, the walls and the recesses differ only in tone.
"""

from dataclasses import dataclass

import bpy

EDGE_RADIUS = 0.011
CREVICE_REACH = 0.07
WORN_TONE = 1.0


@dataclass(frozen=True)
class Paint:
    """The look of one part."""

    name: str
    tone: float
    roughness: float
    # The model axis the wood's grain runs along.
    grain: str
    relief: float = 1.0
    wear: float = 1.0
    # How strongly the paint's tone varies with the brush and the grain.
    variation: float = 1.0


WALL = Paint("wall", tone=0.82, roughness=0.50, grain="Z")
ROOF_ALONG_Y = Paint("roof_y", tone=0.60, roughness=0.44, grain="Y")
ROOF_ALONG_X = Paint("roof_x", tone=0.60, roughness=0.44, grain="X")
TRIM = Paint("trim", tone=0.95, roughness=0.46, grain="X")
CHIMNEY = Paint("chimney", tone=1.0, roughness=0.50, grain="Z")
RECESS = Paint("recess", tone=0.17, roughness=0.62, grain="Z", wear=0.0)
ROAD = Paint("road", tone=0.78, roughness=0.46, grain="X")
PLAIN_WALL = Paint(
    "plain_wall", tone=0.84, roughness=0.46, grain="Z", relief=0.2, wear=0.5, variation=0.25
)
PLAIN_ROOF = Paint(
    "plain_roof", tone=0.60, roughness=0.42, grain="Y", relief=0.2, wear=0.5, variation=0.25
)
PLAIN_CHIMNEY = Paint(
    "plain_chimney", tone=1.0, roughness=0.46, grain="Z", relief=0.2, wear=0.0, variation=0.25
)

GRAIN_STRETCH = 0.07


class Graph:
    """A thin wrapper that adds nodes to a material and links them by value."""

    def __init__(self, material):
        self.nodes = material.node_tree.nodes
        self.links = material.node_tree.links

    def add(self, kind, inputs=None, **settings):
        node = self.nodes.new(kind)
        for name, value in settings.items():
            setattr(node, name, value)
        for name, value in (inputs or {}).items():
            self.connect(value, node.inputs[name])
        return node

    def connect(self, value, socket):
        if isinstance(value, bpy.types.NodeSocket):
            self.links.new(value, socket)
        else:
            socket.default_value = value

    def math(self, operation, first, second=0.0):
        node = self.add("ShaderNodeMath", operation=operation)
        self.connect(first, node.inputs[0])
        self.connect(second, node.inputs[1])
        return node.outputs[0]

    def span(self, value, low, high, to_low=0.0, to_high=1.0):
        """`value` remapped from low..high to to_low..to_high, eased and clamped."""
        inputs = {
            "Value": value,
            "From Min": low,
            "From Max": high,
            "To Min": to_low,
            "To Max": to_high,
        }
        node = self.add("ShaderNodeMapRange", inputs, interpolation_type="SMOOTHSTEP")
        return node.outputs["Result"]

    def mix(self, amount, first, second):
        """`first` where `amount` is 0, `second` where it is 1."""
        kept = self.math("MULTIPLY", first, self.math("SUBTRACT", 1.0, amount))
        return self.math("ADD", kept, self.math("MULTIPLY", second, amount))

    def noise(self, vector, scale, detail=4.0, roughness=0.55):
        inputs = {
            "Vector": vector,
            "Scale": scale,
            "Detail": detail,
            "Roughness": roughness,
        }
        return self.add("ShaderNodeTexNoise", inputs).outputs["Fac"]


@dataclass
class Surface:
    """What a painted part looks like, as the sockets the bakes read."""

    tone: object
    roughness: object
    height: object


def material(paint):
    """The Blender material for `paint`, made once."""
    if paint.name in bpy.data.materials:
        return bpy.data.materials[paint.name]
    made = bpy.data.materials.new(paint.name)
    made.use_nodes = True
    made.node_tree.nodes.clear()
    graph = Graph(made)
    surface = painted_wood(graph, paint)
    bakes = {
        "Tone": surface.tone,
        "Roughness": surface.roughness,
        "Height": graph.math("MULTIPLY", surface.height, 0.0034 * paint.relief),
    }
    add_bakes(graph, bakes)
    return made


def add_bakes(graph, bakes):
    """Adds the nodes a bake uses: one shader for each value of `bakes`, by its name."""
    for name, value in bakes.items():
        graph.add("ShaderNodeEmission", {"Color": value}, name=name)
    graph.add("ShaderNodeOutputMaterial", name="Output")
    graph.add("ShaderNodeTexImage", name="Target")


def painted_wood(graph, paint):
    position = graph.add("ShaderNodeNewGeometry").outputs["Position"]
    fibres = graph.noise(along_grain(graph, position, paint.grain), 95.0)
    strokes = graph.noise(along_grain(graph, position, paint.grain), 34.0, detail=2.0)
    blotches = graph.noise(position, 13.0, detail=3.0)
    pores = graph.span(fibres, 0.60, 0.72)
    worn = graph.math("MULTIPLY", worn_edges(graph, blotches), paint.wear)

    def vary(shade):
        return 1.0 + (shade - 1.0) * paint.variation

    brushed = graph.span(strokes, 0.3, 0.7, vary(0.90), vary(1.06))
    tone = graph.math("MULTIPLY", paint.tone, brushed)
    tone = graph.math("MULTIPLY", tone, graph.span(blotches, 0.3, 0.7, vary(0.93), vary(1.04)))
    tone = graph.math("MULTIPLY", tone, graph.span(pores, 0.0, 1.0, vary(1.0), vary(0.86)))
    tone = graph.math("MULTIPLY", tone, crevices(graph))
    tone = graph.mix(graph.math("MULTIPLY", worn, 0.75), tone, WORN_TONE)

    roughness = graph.math("ADD", paint.roughness, graph.span(strokes, 0.3, 0.7, -0.05, 0.06))
    roughness = graph.math("ADD", roughness, graph.math("MULTIPLY", pores, 0.12))
    roughness = graph.math("ADD", roughness, graph.math("MULTIPLY", worn, 0.10))

    height = graph.math("ADD", strokes, graph.math("MULTIPLY", fibres, 0.45))
    height = graph.math("SUBTRACT", height, graph.math("MULTIPLY", pores, 0.30))
    height = graph.math("ADD", height, graph.math("MULTIPLY", blotches, 0.5))
    return Surface(tone=tone, roughness=roughness, height=height)


def along_grain(graph, position, axis):
    """`position` squeezed along the grain, so noise over it draws out into fibres."""
    scale = [GRAIN_STRETCH if name == axis else 1.0 for name in "XYZ"]
    return graph.add(
        "ShaderNodeMapping", {"Vector": position, "Scale": scale}
    ).outputs["Vector"]


def worn_edges(graph, blotches):
    """1 on the edges hands rub, broken up by `blotches`."""
    rounded = graph.add("ShaderNodeBevel", {"Radius": EDGE_RADIUS}, samples=8).outputs[0]
    flat = graph.add("ShaderNodeNewGeometry").outputs["True Normal"]
    turned = graph.add(
        "ShaderNodeVectorMath", {0: rounded, 1: flat}, operation="DOT_PRODUCT"
    ).outputs["Value"]
    bend = graph.span(turned, 0.99, 0.86)
    outward = graph.span(occlusion(graph, 0.03), 0.55, 0.85)
    broken = graph.span(blotches, 0.32, 0.55, 0.25, 1.0)
    return graph.math("MULTIPLY", graph.math("MULTIPLY", bend, outward), broken)


def crevices(graph):
    """Darkens the paint where parts meet, so the shapes read from afar."""
    return graph.span(occlusion(graph, CREVICE_REACH), 0.15, 0.85, 0.55, 1.0)


def occlusion(graph, reach):
    node = graph.add("ShaderNodeAmbientOcclusion", {"Distance": reach}, samples=16)
    return node.outputs["AO"]
