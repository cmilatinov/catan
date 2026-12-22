"""Renders the room as an equirectangular picture and writes it as Radiance HDR."""

import math
import os
import tempfile

import bpy
import numpy

# How much brighter than its watts the room is written, so it suits a game at 0 EV.
EXPOSURE = 10.0


def set_up_camera(eye):
    """A panoramic camera at `eye` whose centre column looks along +Y, to the fire."""
    data = bpy.data.cameras.new("eye")
    data.type = "PANO"
    data.panorama_type = "EQUIRECTANGULAR"
    data.clip_start = 0.01
    camera = bpy.data.objects.new("eye", data)
    camera.location = eye
    camera.rotation_euler = (math.radians(90), 0, 0)
    bpy.context.collection.objects.link(camera)
    bpy.context.scene.camera = camera


def set_up_cycles(width, samples):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.resolution_x = width
    scene.render.resolution_y = width // 2
    scene.render.resolution_percentage = 100
    cycles = scene.cycles
    cycles.film_exposure = EXPOSURE
    cycles.device = "GPU" if use_gpu() else "CPU"
    cycles.seed = 0
    cycles.samples = samples
    # Adaptive sampling stops early in the dark corners and leaves speckle there.
    cycles.use_adaptive_sampling = False
    cycles.max_bounces = 7
    cycles.diffuse_bounces = 5
    cycles.glossy_bounces = 3
    cycles.transparent_max_bounces = 12
    cycles.caustics_reflective = False
    cycles.caustics_refractive = False
    cycles.sample_clamp_indirect = 1.0
    cycles.use_denoising = True
    cycles.denoiser = "OPENIMAGEDENOISE"
    cycles.denoising_input_passes = "RGB_ALBEDO_NORMAL"
    cycles.denoising_prefilter = "ACCURATE"


def use_gpu():
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL"):
        try:
            preferences.compute_device_type = kind
        except TypeError:
            continue
        preferences.refresh_devices()
        cards = [device for device in preferences.devices if device.type == kind]
        for device in preferences.devices:
            device.use = device in cards
        if cards:
            return True
    return False


def render():
    """Renders the scene and returns its light, as `read_hdr` does."""
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "room.exr")
        settings = bpy.context.scene.render
        settings.image_settings.file_format = "OPEN_EXR"
        settings.image_settings.color_depth = "32"
        settings.filepath = path
        bpy.ops.render.render(write_still=True)
        return read_hdr(path)


def read_hdr(path):
    """A picture's light, linear, as (height, width, 3) with row 0 at the bottom."""
    image = bpy.data.images.load(path)
    width, height = image.size
    values = numpy.empty(width * height * image.channels, numpy.float32)
    image.pixels.foreach_get(values)
    bpy.data.images.remove(image)
    return values.reshape(height, width, -1)[..., :3].copy()


def softened(pixels, degrees):
    """Blurs by a Gaussian whose deviation is `degrees` everywhere on the sphere."""
    height, width, _ = pixels.shape
    deviation = degrees * width / 360.0
    if deviation < 0.05:
        return pixels
    reach = math.ceil(deviation * 3)
    offsets = numpy.arange(-reach, reach + 1)
    weights = numpy.exp(-0.5 * (offsets / deviation) ** 2)
    weights /= weights.sum()
    padded = numpy.pad(pixels, ((reach, reach), (0, 0), (0, 0)), "edge")
    down = sum(w * padded[reach + o : reach + o + height] for o, w in zip(offsets, weights))
    return sum(w * numpy.roll(down, int(o), axis=1) for o, w in zip(offsets, weights))


def turned(pixels, degrees):
    """Turns the picture so its centre column shows what lay `degrees` to the right."""
    return numpy.roll(pixels, -round(pixels.shape[1] * degrees / 360.0), axis=1)


def write_hdr(pixels, path):
    """Writes the light as it is. `Image.save` would store it sRGB encoded, which squeezes
    the fire and the walls together; `save_render` keeps it linear."""
    height, width, _ = pixels.shape
    image = bpy.data.images.new("panorama", width, height, alpha=False, float_buffer=True)
    image.colorspace_settings.name = "Linear Rec.709"
    opaque = numpy.ones((height, width, 4), numpy.float32)
    opaque[..., :3] = numpy.maximum(pixels, 0.0)
    image.pixels.foreach_set(opaque.ravel())
    bpy.context.scene.render.image_settings.file_format = "HDR"
    image.save_render(path)
