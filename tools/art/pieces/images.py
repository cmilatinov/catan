"""Turns arrays of values into image files. Rows run upwards, as Blender keeps them."""

import bpy
import numpy as np


def encode_srgb(linear):
    low = linear * 12.92
    high = 1.055 * np.maximum(linear, 1e-9) ** (1 / 2.4) - 0.055
    return np.where(linear <= 0.0031308, low, high)


def decode_srgb(encoded):
    low = encoded / 12.92
    high = ((encoded + 0.055) / 1.055) ** 2.4
    return np.where(encoded <= 0.04045, low, high)


def grey(values):
    return np.repeat(values[..., None], 3, axis=2)


def normals(height):
    """The normal map of a relief whose `height` is in texels."""
    up, across = np.gradient(height)
    normal = np.dstack([-across, -up, np.ones_like(height)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    return normal * 0.5 + 0.5


def save(path, pixels):
    """Writes `pixels`, encoded as they are to be stored, by the format `path` names."""
    height, width, _ = pixels.shape
    image = bpy.data.images.new(path.stem, width, height)
    image.colorspace_settings.name = "Non-Color"
    opaque = np.dstack([np.clip(pixels, 0.0, 1.0), np.ones((height, width))])
    image.pixels.foreach_set(opaque.astype(np.float32).ravel())
    image.filepath_raw = str(path)
    image.file_format = "JPEG" if path.suffix == ".jpg" else "PNG"
    image.save(quality=93)
    print(f"wrote {path}")
