"""Renders the faces of the year of plenty, monopoly and victory point
cards to `assets/card_<name>.png`, on the knight card's frame.

    blender --background --factory-startup --python-exit-code 1 \
        --python tools/art/cards/cards.py -- [--samples N] [--out DIR] [card ...]
"""

import argparse
import math
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).parent))
import kit  # noqa: E402
import lettering  # noqa: E402
import scenes  # noqa: E402

# The knight card, in the pixels of its square picture.
CARD_SIZE = 1024
CARD_LEFT, CARD_RIGHT, CARD_TOP, CARD_BOTTOM = 86, 938, 15, 1009
CORNER_RADIUS = 20
FRAME_COLOUR = "#f2e4ab"
FIELD_LEFT, FIELD_RIGHT, FIELD_TOP, FIELD_BOTTOM = 132, 893, 60, 964
FIELD_WIDTH = FIELD_RIGHT - FIELD_LEFT
FIELD_HEIGHT = FIELD_BOTTOM - FIELD_TOP
TITLE_TOP = 26

# Rendered at twice its size, then averaged down.
OVERSIZE = 2
RAYS = 14


@dataclass
class Card:
    """A face: its file, the lines of its name, its scene and how it is shown."""

    file: str
    title: list
    build: Callable
    sky: str
    ray: str
    camera: tuple
    target: tuple
    lens: float


CARDS = [
    Card("year_of_plenty", ["YEAR OF", "PLENTY"], scenes.year_of_plenty, "#35b5b0", "#58c6bd",
         (0, -15.5, 5.6), (0.05, 0, 2.4), 80),
    Card("monopoly", ["MONOPOLY"], scenes.monopoly, "#a866d6", "#b981e2",
         (0, -16.5, 4.6), (0, 0, 3.1), 79),
    Card("victory_point", ["VICTORY", "POINT"], scenes.victory_point, "#f6c02c", "#fbd35a",
         (0, -19, 3.6), (0, 0, 4.95), 61),
]


def options():
    given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(prog="cards.py")
    parser.add_argument("cards", nargs="*", help="files to render, all when none is named")
    parser.add_argument("--samples", type=int, default=128)
    parser.add_argument("--out", type=Path, default=Path(__file__).parents[3] / "assets")
    return parser.parse_args(given)


def use_gpu(scene):
    """Renders on the graphics card when Cycles finds one."""
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for backend in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
        try:
            preferences.compute_device_type = backend
        except TypeError:
            continue
        preferences.refresh_devices()
        found = [device for device in preferences.devices if device.type == backend]
        if found:
            for device in preferences.devices:
                device.use = device.type == backend
            scene.cycles.device = "GPU"
            return


def lamp(name, colour, energy, softness, turn):
    light = bpy.data.lights.new(name, "SUN")
    light.color = kit.linear(colour)[:3]
    light.energy = energy
    light.angle = math.radians(softness)
    made = bpy.data.objects.new(name, light)
    bpy.context.collection.objects.link(made)
    kit.place(made, turn=turn)


def stage(card, samples):
    """An empty scene with the light and camera all the cards share."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    use_gpu(scene)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.render.film_transparent = True
    scene.render.resolution_x = FIELD_WIDTH * OVERSIZE
    scene.render.resolution_y = FIELD_HEIGHT * OVERSIZE
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    world = bpy.data.worlds.new("sky")
    scene.world = world
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = kit.linear("#b9cdf0")
    background.inputs["Strength"].default_value = 0.55
    lamp("key", "#ffedd0", 3.5, 4, (48, 0, -38))
    lamp("rim", "#ffffff", 1.4, 8, (-62, 0, 28))
    camera = bpy.data.cameras.new("camera")
    camera.lens = card.lens
    camera.sensor_fit = "HORIZONTAL"
    eye = bpy.data.objects.new("camera", camera)
    scene.collection.objects.link(eye)
    eye.location = card.camera
    eye.rotation_euler = (Vector(card.target) - eye.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = eye
    return scene


def pixels(image):
    width, height = image.size
    values = np.empty(width * height * 4, np.float32)
    image.pixels.foreach_get(values)
    return values.reshape(height, width, 4)[::-1]


def render(card, samples):
    """The card's scene as display colours over nothing, premultiplied."""
    scene = stage(card, samples)
    card.build()
    with tempfile.TemporaryDirectory() as folder:
        scene.render.filepath = str(Path(folder) / "scene.png")
        scene.render.image_settings.file_format = "PNG"
        scene.render.image_settings.color_mode = "RGBA"
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(scene.render.filepath)
        image.colorspace_settings.name = "Non-Color"
        picture = pixels(image).copy()
        bpy.data.images.remove(image)
    picture[..., :3] *= picture[..., 3:]
    blocks = picture.reshape(FIELD_HEIGHT, OVERSIZE, FIELD_WIDTH, OVERSIZE, 4)
    return blocks.mean((1, 3))


def display(colour):
    return np.array([int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)], np.float32)


def backdrop(card):
    """The card's flat poster sky with paler rays fanning out from behind the scene."""
    rows, columns = np.mgrid[0:FIELD_HEIGHT, 0:FIELD_WIDTH]
    across = (columns + 0.5) / FIELD_WIDTH - 0.5
    down = ((rows + 0.5) / FIELD_HEIGHT - 0.62) * FIELD_HEIGHT / FIELD_WIDTH
    phase = np.arctan2(across, -down) / math.tau * RAYS
    from_edge = 0.25 - np.abs(phase - np.round(phase))
    pixel_turn = RAYS / (math.tau * FIELD_WIDTH * np.maximum(np.hypot(across, down), 0.01))
    rays = np.clip(from_edge / pixel_turn + 0.5, 0, 1)[..., None]
    return display(card.sky) * (1 - rays) + display(card.ray) * rays


def frame():
    """The card's blank frame. Pixels outside it are clear but keep its colour."""
    rows, columns = np.mgrid[0:CARD_SIZE, 0:CARD_SIZE] + 0.5
    middle_x, middle_y = (CARD_LEFT + CARD_RIGHT) / 2, (CARD_TOP + CARD_BOTTOM) / 2
    x = np.abs(columns - middle_x) - ((CARD_RIGHT - CARD_LEFT) / 2 - CORNER_RADIUS)
    y = np.abs(rows - middle_y) - ((CARD_BOTTOM - CARD_TOP) / 2 - CORNER_RADIUS)
    outside = np.hypot(np.maximum(x, 0), np.maximum(y, 0)) + np.minimum(np.maximum(x, y), 0)
    face = np.empty((CARD_SIZE, CARD_SIZE, 4), np.float32)
    face[..., :3] = display(FRAME_COLOUR)
    face[..., 3] = np.clip(CORNER_RADIUS - outside + 0.5, 0, 1)
    return face


def save(face, path):
    image = bpy.data.images.new("card", CARD_SIZE, CARD_SIZE, alpha=True)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    image.pixels.foreach_set(face[::-1].astype(np.float32).ravel())
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()


def make(card, samples, out):
    picture = render(card, samples)
    field = picture[..., :3] + backdrop(card) * (1 - picture[..., 3:])
    ink = lettering.coverage(card.title, FIELD_WIDTH, FIELD_HEIGHT, FIELD_WIDTH / 2, TITLE_TOP)
    face = frame()
    face[FIELD_TOP:FIELD_BOTTOM, FIELD_LEFT:FIELD_RIGHT, :3] = field * (1 - ink[..., None])
    path = out / f"card_{card.file}.png"
    save(face, path)
    print(f"wrote {path}")


def main():
    chosen = options()
    unknown = set(chosen.cards) - {card.file for card in CARDS}
    if unknown:
        raise SystemExit(f"no such card: {', '.join(sorted(unknown))}")
    for card in CARDS:
        if not chosen.cards or card.file in chosen.cards:
            make(card, chosen.samples, chosen.out)


main()
