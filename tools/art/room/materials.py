"""The room's materials, all procedural or painted by `pictures`."""

import bpy


class Nodes:
    """A material's node tree. `add` makes a node and fills its inputs, by socket name or
    index, from values or from other nodes' outputs."""

    def __init__(self, name):
        self.material = bpy.data.materials.new(name)
        self.material.use_nodes = True
        self.tree = self.material.node_tree
        self.tree.nodes.clear()

    def add(self, kind, inputs=None, **settings):
        node = self.tree.nodes.new(f"ShaderNode{kind}")
        for key, value in settings.items():
            setattr(node, key, value)
        for key, value in (inputs or {}).items():
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[key])
            else:
                node.inputs[key].default_value = value
        return node

    def math(self, operation, first, second=0.0):
        return self.add("Math", {0: first, 1: second}, operation=operation).outputs[0]

    def scaled(self, vector, scale):
        return self.add("Mapping", {"Vector": vector, "Scale": scale}).outputs[0]

    def noise(self, vector, scale, detail=5.0, distortion=0.0):
        inputs = {"Vector": vector, "Scale": scale, "Detail": detail, "Distortion": distortion}
        return self.add("TexNoise", inputs).outputs["Fac"]

    def ramp(self, value, stops, interpolation="LINEAR"):
        node = self.add("ValToRGB", {0: value})
        ramp = node.color_ramp
        ramp.interpolation = interpolation
        while len(ramp.elements) < len(stops):
            ramp.elements.new(1.0)
        for element, (position, colour) in zip(ramp.elements, stops):
            element.position = position
            element.color = (*colour, 1.0)
        return node.outputs[0]

    def tinted(self, colour, brightness):
        """`colour` times the number `brightness`."""
        inputs = {"Color": colour, "Value": brightness}
        return self.add("HueSaturation", inputs).outputs[0]

    def range(self, value, low, high):
        inputs = {"Value": value, "To Min": low, "To Max": high}
        return self.add("MapRange", inputs).outputs[0]

    def bump(self, height, strength, distance):
        inputs = {"Height": height, "Strength": strength, "Distance": distance}
        return self.add("Bump", inputs).outputs[0]

    def metres(self):
        return self.add("TexCoord").outputs["UV"]

    def position(self):
        return self.add("NewGeometry").outputs["Position"]

    def island(self):
        return self.add("NewGeometry").outputs["Random Per Island"]

    def surface(self, shader):
        self.add("OutputMaterial", {"Surface": shader.outputs[0]})
        return self.material

    def principled(self, **inputs):
        named = {key.replace("_", " "): value for key, value in inputs.items()}
        return self.surface(self.add("BsdfPrincipled", named))


def wood(name, dark, light, roughness=0.42, spread=0.45):
    """Boards with grain along their length; `spread` is how much they differ in tone."""
    nodes = Nodes(name)
    island = nodes.island()
    grain_space = nodes.scaled(nodes.metres(), (1.1, 13.0, 1.0))
    figure = nodes.noise(grain_space, 1.6, 8.0, 1.4)
    pores = nodes.noise(nodes.scaled(nodes.metres(), (5.0, 170.0, 1.0)), 1.0, 3.0)
    colour = nodes.ramp(figure, [(0.3, dark), (0.72, light)])
    tone = nodes.range(island, 1.0 - spread, 1.0 + spread * 0.5)
    worn = nodes.math("MULTIPLY", tone, nodes.range(pores, 0.72, 1.18))
    return nodes.principled(
        Base_Color=nodes.tinted(colour, worn),
        Roughness=nodes.range(figure, roughness + 0.12, roughness - 0.08),
        Normal=nodes.bump(pores, 0.25, 0.002),
    )


def stone():
    nodes = Nodes("stone")
    position = nodes.position()
    body = [
        (0.0, (0.115, 0.095, 0.078)),
        (0.3, (0.20, 0.17, 0.14)),
        (0.55, (0.16, 0.15, 0.142)),
        (0.8, (0.27, 0.215, 0.16)),
        (1.0, (0.13, 0.12, 0.115)),
    ]
    mottle = nodes.noise(position, 9.0, 8.0, 0.4)
    grit = nodes.noise(position, 70.0, 5.0)
    colour = nodes.ramp(nodes.island(), body)
    return nodes.principled(
        Base_Color=nodes.tinted(colour, nodes.range(mottle, 0.55, 1.4)),
        Roughness=0.86,
        Normal=nodes.bump(nodes.math("ADD", mottle, nodes.math("MULTIPLY", grit, 0.35)), 0.6, 0.01),
    )


def mortar():
    nodes = Nodes("mortar")
    grit = nodes.noise(nodes.position(), 60.0, 6.0)
    colour = nodes.ramp(grit, [(0.3, (0.05, 0.042, 0.036)), (0.7, (0.10, 0.085, 0.07))])
    return nodes.principled(Base_Color=colour, Roughness=0.95, Normal=nodes.bump(grit, 0.8, 0.008))


def firebrick():
    """The firebox lining, sooty towards the top."""
    nodes = Nodes("firebrick")
    bricks = nodes.add(
        "TexBrick",
        {
            "Vector": nodes.metres(),
            "Color1": (0.075, 0.030, 0.019, 1),
            "Color2": (0.045, 0.021, 0.015, 1),
            "Mortar": (0.025, 0.020, 0.017, 1),
            "Scale": 1.0,
            "Mortar Size": 0.006,
            "Brick Width": 0.22,
            "Row Height": 0.075,
        },
    )
    height = nodes.add("SeparateXYZ", {0: nodes.position()}).outputs[2]
    soot = nodes.add(
        "MapRange", {
            "Value": height, "From Min": 0.35, "From Max": 1.0, "To Min": 1.0, "To Max": 0.2
        }
    ).outputs[0]
    stained = nodes.math(
        "MULTIPLY", soot, nodes.range(nodes.noise(nodes.position(), 7.0), 0.5, 1.4)
    )
    return nodes.principled(
        Base_Color=nodes.tinted(bricks.outputs["Color"], stained),
        Roughness=0.9,
        Normal=nodes.bump(nodes.math("SUBTRACT", 1.0, bricks.outputs["Fac"]), 0.6, 0.006),
    )


def plaster(colour):
    nodes = Nodes("plaster")
    patches = nodes.noise(nodes.position(), 3.0, 9.0)
    trowel = nodes.noise(nodes.position(), 28.0, 4.0)
    return nodes.principled(
        Base_Color=nodes.tinted((*colour, 1.0), nodes.range(patches, 0.72, 1.25)),
        Roughness=0.8,
        Normal=nodes.bump(trowel, 0.18, 0.004),
    )


def cloth(name, colour, weave=420.0, sheen=0.35):
    nodes = Nodes(name)
    threads = nodes.noise(nodes.position(), weave, 2.0)
    folds = nodes.noise(nodes.position(), 6.0, 4.0)
    return nodes.principled(
        Base_Color=nodes.tinted((*colour, 1.0), nodes.range(folds, 0.7, 1.25)),
        Roughness=0.9,
        Sheen_Weight=sheen,
        Normal=nodes.bump(threads, 0.4, 0.002),
    )


def leather(name, dark, light):
    nodes = Nodes(name)
    wear = nodes.noise(nodes.position(), 6.0, 6.0, 0.6)
    creases = nodes.add("TexVoronoi", {"Vector": nodes.position(), "Scale": 190.0}).outputs[0]
    return nodes.principled(
        Base_Color=nodes.ramp(wear, [(0.3, dark), (0.75, light)]),
        Roughness=nodes.range(wear, 0.52, 0.34),
        Normal=nodes.bump(creases, 0.22, 0.0015),
    )


def metal(name, colour, roughness):
    nodes = Nodes(name)
    return nodes.principled(Base_Color=(*colour, 1.0), Metallic=1.0, Roughness=roughness)


def plain(name, colour, roughness=0.6):
    nodes = Nodes(name)
    return nodes.principled(Base_Color=(*colour, 1.0), Roughness=roughness)


def assorted(name, colours, roughness=0.62):
    """Each shape takes one of `colours`: book spines, boxes."""
    nodes = Nodes(name)
    share = 1.0 / len(colours)
    stops = [(index * share, colour) for index, colour in enumerate(colours)]
    colour = nodes.ramp(nodes.island(), stops, "CONSTANT")
    rub = nodes.noise(nodes.position(), 38.0, 5.0)
    return nodes.principled(
        Base_Color=nodes.tinted(colour, nodes.range(rub, 0.7, 1.2)),
        Roughness=roughness,
        Normal=nodes.bump(rub, 0.15, 0.002),
    )


def lampshade(glow):
    """Linen lit from inside: it lets the bulb's light through and glows by `glow`."""
    nodes = Nodes("lampshade")
    weave = nodes.noise(nodes.position(), 260.0, 2.0)
    linen = nodes.tinted((0.075, 0.049, 0.028, 1), nodes.range(weave, 0.85, 1.1))
    through = nodes.add("BsdfTranslucent", {"Color": linen})
    front = nodes.add("BsdfDiffuse", {"Color": linen})
    body = nodes.add("MixShader", {0: 0.6, 1: front.outputs[0], 2: through.outputs[0]})
    light = nodes.add("Emission", {"Color": (1.0, 0.5, 0.18, 1), "Strength": glow})
    return nodes.surface(nodes.add("AddShader", {0: body.outputs[0], 1: light.outputs[0]}))


def glowing(name, colour, strength):
    nodes = Nodes(name)
    return nodes.surface(nodes.add("Emission", {"Color": (*colour, 1), "Strength": strength}))


def embers():
    """Charred wood that glows in its cracks, most of all low down."""
    nodes = Nodes("embers")
    position = nodes.position()
    cracks = nodes.add(
        "TexVoronoi", {"Vector": position, "Scale": 13.0}, feature="DISTANCE_TO_EDGE"
    ).outputs[0]
    patches = nodes.noise(position, 11.0, 4.0)
    heat = nodes.math("MULTIPLY", nodes.range(cracks, 0.9, -11.0), nodes.range(patches, -1.6, 2.6))
    height = nodes.add("SeparateXYZ", {0: position}).outputs[2]
    low = nodes.add(
        "MapRange", {
            "Value": height, "From Min": 0.22, "From Max": 0.46, "To Min": 1.0, "To Max": 0.12
        }
    ).outputs[0]
    strength = nodes.math("MULTIPLY", nodes.math("MAXIMUM", heat, 0.0), low)
    return nodes.principled(
        Base_Color=(0.018, 0.013, 0.011, 1),
        Roughness=0.9,
        Emission_Color=(1.0, 0.17, 0.018, 1),
        Emission_Strength=nodes.math("MULTIPLY", strength, 0.7),
        Normal=nodes.bump(nodes.noise(position, 45.0), 0.9, 0.01),
    )


def painted(name, image, roughness=0.9, relief=0.0):
    """A picture spread over the shape."""
    nodes = Nodes(name)
    texture = nodes.add("TexImage", {"Vector": nodes.metres()}, image=image)
    pile = nodes.noise(nodes.position(), 330.0, 3.0)
    return nodes.principled(
        Base_Color=texture.outputs[0],
        Roughness=roughness,
        Sheen_Weight=relief * 0.4,
        Normal=nodes.bump(pile, relief, 0.004),
    )


def luminous(name, image, strength):
    """A picture that gives its own light: the night outside."""
    nodes = Nodes(name)
    texture = nodes.add("TexImage", {"Vector": nodes.metres()}, image=image)
    return nodes.surface(nodes.add("Emission", {"Color": texture.outputs[0], "Strength": strength}))


def flame(name, image):
    """Light added over what is behind it, as real flames are."""
    nodes = Nodes(name)
    texture = nodes.add("TexImage", {"Vector": nodes.metres()}, image=image, extension="CLIP")
    light = nodes.add("Emission", {"Color": texture.outputs[0], "Strength": 1.0})
    clear = nodes.add("BsdfTransparent")
    return nodes.surface(nodes.add("AddShader", {0: light.outputs[0], 1: clear.outputs[0]}))
