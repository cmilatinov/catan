"""Renders the board's tile, number token and port art, with matching maps.

blender --background --factory-startup --python-exit-code 1 --python tools/art/board/render.py -- \
    [--only tiles/forest,tokens,ports] [--samples 64] [--scale 1.0] [--out assets]

Every picture is a 3D scene rendered from straight above under an even white sky, so the
colour holds only soft shading without a direction and the maps line up with it.
"""

import argparse
import sys
import zlib
from pathlib import Path

import bpy
import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import markers  # noqa: E402
import terrains  # noqa: E402
from shapes import Stage  # noqa: E402

REPOSITORY = Path(__file__).resolve().parents[3]
TILE_PIXELS = 1536
# `assets/models/tile.obj` maps a radius of 1 to this much of the picture, and x = 0 to CENTRE_U.
TILE_UV_SCALE = 0.49523
TILE_CENTRE_U = 0.499136


def main():
    options = arguments()
    wanted = options.only.split(",") if options.only else None
    for name, picture in pictures().items():
        if wanted is None or any(name.startswith(entry) for entry in wanted):
            picture(options, options.out / name)
    if wanted is None or "ports" in wanted:
        markers.write_port_model(options.out / "models" / "port.obj")


def arguments():
    parser = argparse.ArgumentParser(prog="render.py")
    parser.add_argument("--only", help="comma separated names or groups, such as tiles/forest")
    parser.add_argument("--samples", type=int, default=64)
    parser.add_argument("--scale", type=float, default=1.0, help="scales every picture's size")
    parser.add_argument("--out", type=Path, default=REPOSITORY / "assets")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])


def pictures():
    result = {}
    for terrain, scene in terrains.TERRAINS.items():
        result[f"tiles/{terrain}"] = tile_picture(terrain, scene)
    for number in markers.TOKEN_NUMBERS:
        result[f"tokens/{number:02}"] = marker_picture(markers.token(number))
    for port in markers.PORTS:
        result[f"ports/{port.name}"] = marker_picture(markers.port(port))
    return result


def tile_picture(terrain, scene):
    def draw(options, target):
        def fill(stage):
            terrains.frame(stage)
            scene(stage, np.random.default_rng(zlib.crc32(terrain.encode())))

        view = markers.View(
            width=1.0 / TILE_UV_SCALE,
            aspect=1.0,
            pixels=TILE_PIXELS,
            centre_x=(0.5 - TILE_CENTRE_U) / TILE_UV_SCALE,
        )
        render(options, target, view, fill, relief=0.55)

    return draw


def marker_picture(marker):
    return lambda options, target: render(options, target, marker.view, marker.fill, relief=1.0)


def render(options, target, view, fill, relief):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    material = surface_material()
    stage = Stage()
    fill(stage)
    stage.build(material)
    set_up(options, view)
    layers = render_layers(target)
    target.parent.mkdir(parents=True, exist_ok=True)
    save(f"{target}_color.jpg", to_srgb(layers["Combined"]), 93)
    normal = layers["Normal"] * np.array([relief, relief, 1.0])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True).clip(1e-6)
    save(f"{target}_normal.jpg", normal * 0.5 + 0.5, 95)
    roughness = halved(layers["Roughness"])
    # Green is roughness and blue metallic, as in glTF. Nothing on the board is metal.
    packed = np.zeros_like(roughness)
    packed[..., 1] = roughness[..., 0]
    save(f"{target}_roughness.jpg", packed, 90)


def surface_material():
    """Colour and roughness from the mesh's vertices, with fine grain in both and a bump."""
    material = bpy.data.materials.new("surface")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    surface = nodes.new("ShaderNodeVertexColor")
    surface.layer_name = "Surface"
    place = nodes.new("ShaderNodeNewGeometry")
    grain = nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 55.0
    grain.inputs["Detail"].default_value = 5.0
    links.new(place.outputs["Position"], grain.inputs["Vector"])
    gain = nodes.new("ShaderNodeMapRange")
    gain.inputs["To Min"].default_value = 0.84
    gain.inputs["To Max"].default_value = 1.16
    links.new(grain.outputs["Fac"], gain.inputs["Value"])
    tone = nodes.new("ShaderNodeVectorMath")
    tone.operation = "SCALE"
    links.new(surface.outputs["Color"], tone.inputs["Vector"])
    links.new(gain.outputs["Result"], tone.inputs["Scale"])
    links.new(tone.outputs["Vector"], shader.inputs["Base Color"])
    rough = nodes.new("ShaderNodeMath")
    rough.operation = "MULTIPLY"
    rough.use_clamp = True
    links.new(surface.outputs["Alpha"], rough.inputs[0])
    links.new(gain.outputs["Result"], rough.inputs[1])
    # The colour must not hold reflections, so the shader stays matte and roughness goes out
    # through its own pass.
    shader.inputs["Roughness"].default_value = 1.0
    shader.inputs["Specular IOR Level"].default_value = 0.0
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.35
    bump.inputs["Distance"].default_value = 0.004
    links.new(grain.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    output = nodes.new("ShaderNodeOutputAOV")
    output.aov_name = "Roughness"
    links.new(rough.outputs["Value"], output.inputs["Color"])
    return material


def set_up(options, view):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    use_gpu(scene)
    scene.cycles.samples = options.samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 1
    scene.cycles.max_bounces = 4
    scene.render.film_transparent = False
    scene.view_settings.view_transform = "Raw"
    width = round(view.pixels * options.scale)
    scene.render.resolution_x = width
    scene.render.resolution_y = round(width / view.aspect)
    scene.render.resolution_percentage = 100

    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (1, 1, 1, 1)

    camera = bpy.data.cameras.new("camera")
    camera.type = "ORTHO"
    # Blender's scale spans the longer side.
    camera.ortho_scale = view.width * max(1.0, 1.0 / view.aspect)
    eye = bpy.data.objects.new("camera", camera)
    eye.location = (view.centre_x, view.centre_y, 5.0)
    scene.collection.objects.link(eye)
    scene.camera = eye

    layer = bpy.context.view_layer
    layer.use_pass_normal = True
    pass_ = layer.aovs.add()
    pass_.name = "Roughness"
    pass_.type = "COLOR"


def use_gpu(scene):
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            preferences.compute_device_type = kind
        except TypeError:
            continue
        preferences.get_devices()
        chosen = [device for device in preferences.devices if device.type == kind]
        if chosen:
            for device in preferences.devices:
                device.use = device.type == kind
            scene.cycles.device = "GPU"
            return


def render_layers(target):
    """Renders the scene and returns its passes, top row first."""
    scene = bpy.context.scene
    path = Path(bpy.app.tempdir) / f"{target.name}.exr"
    scene.render.image_settings.media_type = "MULTI_LAYER_IMAGE"
    scene.render.image_settings.file_format = "OPEN_EXR_MULTILAYER"
    scene.render.image_settings.color_depth = "32"
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    return read_layers(path)


def read_layers(path):
    import OpenImageIO as oiio

    source = oiio.ImageInput.open(str(path))
    passes = {}
    part = 0
    while source.seek_subimage(part, 0):
        spec = source.spec()
        pixels = source.read_image(part, 0, 0, spec.nchannels, "float")
        for index, channel in enumerate(spec.channelnames):
            *_, name, letter = channel.split(".")
            passes.setdefault(name, {})[letter] = pixels[..., index]
        part += 1
    source.close()

    def stacked(name, letters):
        return np.dstack([passes[name][letter] for letter in letters])

    return {
        "Combined": stacked("Combined", "RGB"),
        "Normal": stacked("Normal", "XYZ"),
        "Roughness": stacked("Roughness", "RGB"),
    }


def to_srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def halved(image):
    rows, columns = image.shape[0] // 2 * 2, image.shape[1] // 2 * 2
    image = image[:rows, :columns]
    return (image[::2, ::2] + image[1::2, ::2] + image[::2, 1::2] + image[1::2, 1::2]) / 4


def save(path, image, quality):
    import OpenImageIO as oiio

    pixels = np.ascontiguousarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8))
    spec = oiio.ImageSpec(pixels.shape[1], pixels.shape[0], 3, "uint8")
    spec.attribute("Compression", f"jpeg:{quality}")
    spec.attribute("jpeg:subsampling", "4:4:4")
    output = oiio.ImageOutput.create(str(path))
    if not output or not output.open(str(path), spec) or not output.write_image(pixels):
        raise RuntimeError(f"could not write {path}")
    output.close()


if __name__ == "__main__":
    main()
