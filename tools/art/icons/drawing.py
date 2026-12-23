"""Draws a shape as a white icon on clear, so the HUD can tint it."""

from pathlib import Path

import bpy
import numpy as np

ICONS = Path(__file__).resolve().parents[3] / "assets" / "icons"
SIDE = 48
SAMPLES = 8


def steps(length):
    return (np.arange(length * SAMPLES) + 0.5) / SAMPLES - length / 2


def save(name, shape, width=SIDE):
    """Writes `shape`, which says whether each point is inside it. Points count from the middle,
    x to the right and y down."""
    x, y = np.meshgrid(steps(width), steps(SIDE))
    coverage = shape(x, y).astype(np.float32)
    coverage = coverage.reshape(SIDE, SAMPLES, width, SAMPLES).mean(axis=(1, 3))
    pixels = np.ones((SIDE, width, 4), dtype=np.float32)
    pixels[..., 3] = coverage[::-1]
    image = bpy.data.images.new(name, width, SIDE, alpha=True)
    image.alpha_mode = "STRAIGHT"
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = str(ICONS / f"{name}.png")
    image.file_format = "PNG"
    image.save()
