"""Bakes the high-poly parts onto a game mesh, writes the maps, and exports the GLB."""

from dataclasses import dataclass
from pathlib import Path

import bpy
import numpy as np
import OpenImageIO as oiio

from shading import show_field

JPEG_QUALITY = 90
NORMAL_JPEG_QUALITY = 94


@dataclass(frozen=True)
class Glow:
    """Light a surface gives off, linear."""

    red: float
    green: float
    blue: float

    def apply(self, surface):
        surface.inputs["Emission Color"].default_value = (self.red, self.green, self.blue, 1.0)
        surface.inputs["Emission Strength"].default_value = 1.0


@dataclass
class Maps:
    """The baked maps as arrays of rows from the bottom up, all linear and 0 to 1."""

    base_colour: np.ndarray
    normal: np.ndarray
    roughness: np.ndarray
    metallic: np.ndarray
    occlusion: np.ndarray
    emission: np.ndarray


@dataclass
class MapImages:
    """The written maps, opened as Blender images."""

    base_colour: bpy.types.Image
    normal: bpy.types.Image
    occlusion_roughness_metallic: bpy.types.Image
    # None when no part gives off light.
    emission: bpy.types.Image | None


@dataclass
class BakeSettings:
    size: int
    # How far outside the game mesh a ray starts looking for the high-poly surface.
    reach: float
    # How far away a surface can be and still darken the occlusion map.
    occlusion_distance: float
    occlusion_samples: int = 96


def prepare_cycles():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.use_denoising = False
    scene.cycles.seed = 0
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for backend in ("OPTIX", "CUDA"):
        try:
            preferences.compute_device_type = backend
        except TypeError:
            continue
        preferences.refresh_devices()
        gpus = [device for device in preferences.devices if device.type == backend]
        if gpus:
            for device in preferences.devices:
                device.use = device.type == backend
            scene.cycles.device = "GPU"
            return


def bake_maps(low, highs, settings):
    """The maps of `low`, read from `highs`. Every other object still casts occlusion."""
    prepare_cycles()
    if bpy.context.scene.world is None:
        bpy.context.scene.world = bpy.data.worlds.new("World")
    bpy.context.scene.world.light_settings.distance = settings.occlusion_distance
    target = _target_node(low, settings.size)
    _select(low, highs)

    def bake(field, kind, samples):
        print(f"Baking {low.name}: {field} ({kind})", flush=True)
        show_field(field)
        bpy.context.scene.cycles.samples = samples
        bpy.ops.object.bake(
            type=kind,
            use_selected_to_active=True,
            cage_extrusion=settings.reach,
            max_ray_distance=settings.reach * 2.0,
            margin=12,
            margin_type="EXTEND",
            use_clear=True,
        )
        pixels = np.empty(settings.size * settings.size * 4, dtype=np.float32)
        target.image.pixels.foreach_get(pixels)
        return pixels.reshape(settings.size, settings.size, 4)[:, :, :3].copy()

    maps = Maps(
        base_colour=bake("base_colour", "EMIT", 16),
        normal=bake("relief", "NORMAL", 32),
        roughness=bake("roughness", "EMIT", 16)[:, :, 0],
        metallic=bake("metallic", "EMIT", 4)[:, :, 0],
        occlusion=bake("relief", "AO", settings.occlusion_samples)[:, :, 0],
        emission=bake("emission", "EMIT", 4),
    )
    low.data.materials.clear()
    return maps


def _target_node(low, size):
    image = bpy.data.images.new("bake", size, size, float_buffer=True, is_data=True)
    material = bpy.data.materials.new("bake")
    node = material.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    material.node_tree.nodes.active = node
    low.data.materials.clear()
    low.data.materials.append(material)
    return node


def _select(low, highs):
    bpy.ops.object.select_all(action="DESELECT")
    for high in highs:
        high.select_set(True)
    low.select_set(True)
    bpy.context.view_layer.objects.active = low


def write_maps(maps, name, folder):
    """Writes the maps as JPEGs in `folder`, with occlusion, roughness and metalness packed
    into R, G and B as glTF packs them."""
    packed = np.stack([maps.occlusion, maps.roughness, maps.metallic], axis=-1)
    return MapImages(
        base_colour=_write(folder / f"{name}_base_colour.jpg", _srgb(maps.base_colour), True),
        normal=_write(
            folder / f"{name}_normal.jpg", maps.normal, False, quality=NORMAL_JPEG_QUALITY
        ),
        occlusion_roughness_metallic=_write(
            folder / f"{name}_occlusion_roughness_metallic.jpg", packed, False
        ),
        emission=_write(folder / f"{name}_emission.jpg", _srgb(maps.emission), True)
        if maps.emission.any()
        else None,
    )


def _srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def _write(path, pixels, colour, quality=JPEG_QUALITY):
    height, width, channels = pixels.shape
    levels = np.clip(np.rint(pixels[::-1] * 255.0), 0, 255).astype(np.uint8)
    spec = oiio.ImageSpec(width, height, channels, oiio.UINT8)
    spec.attribute("compression", f"jpeg:{quality}")
    spec.attribute("jpeg:subsampling", "4:2:0" if colour else "4:4:4")
    output = oiio.ImageOutput.create(str(path))
    if not output or not output.open(str(path), spec) or not output.write_image(levels.copy()):
        raise RuntimeError(f"write {path}: {oiio.geterror()}")
    output.close()
    image = bpy.data.images.load(str(path))
    image.name = path.stem
    image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    return image


def textured_material(name, images, glow=None):
    """A material the glTF exporter turns into metallic-roughness textures.
    It gives off the light in its emission map, or `glow` all over when given."""
    material = bpy.data.materials.new(name)
    tree = material.node_tree
    surface = tree.nodes["Principled BSDF"]

    def sampled(image):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        return node.outputs["Color"]

    tree.links.new(sampled(images.base_colour), surface.inputs["Base Color"])
    relief = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(sampled(images.normal), relief.inputs["Color"])
    tree.links.new(relief.outputs["Normal"], surface.inputs["Normal"])
    split = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(sampled(images.occlusion_roughness_metallic), split.inputs[0])
    tree.links.new(split.outputs["Green"], surface.inputs["Roughness"])
    tree.links.new(split.outputs["Blue"], surface.inputs["Metallic"])
    tree.links.new(split.outputs["Red"], _occlusion_input(tree))
    if glow:
        glow.apply(surface)
    elif images.emission:
        tree.links.new(sampled(images.emission), surface.inputs["Emission Color"])
        surface.inputs["Emission Strength"].default_value = 1.0
    return material


def glowing_glass(name, glow):
    """A plain smooth white material that gives off `glow`."""
    material = bpy.data.materials.new(name)
    surface = material.node_tree.nodes["Principled BSDF"]
    surface.inputs["Base Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    surface.inputs["Roughness"].default_value = 0.2
    glow.apply(surface)
    return material


def _occlusion_input(tree):
    """The input the glTF exporter reads the occlusion texture from."""
    name = "glTF Material Output"
    group = bpy.data.node_groups.get(name)
    if group is None:
        group = bpy.data.node_groups.new(name, "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    node = tree.nodes.new("ShaderNodeGroup")
    node.node_tree = group
    return node.inputs["Occlusion"]


def export(things, path: Path):
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        use_selection=True,
        export_tangents=True,
        export_image_format="AUTO",
        export_yup=True,
        export_animations=False,
    )
