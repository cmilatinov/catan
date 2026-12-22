"""The pendant lamp over the table: an enamelled steel shade, cream inside, on brass
fittings and a cloth cord. The bulb is at the origin, where the scene puts the light."""

from dataclasses import dataclass
from math import pi

import numpy as np

import materials
from bake import BakeSettings, Glow, bake_maps, glowing_glass, textured_material, write_maps
from meshes import (
    Grid,
    Outline,
    OutlinePoint as At,
    duplicate,
    edge_wear,
    joined,
    resampled,
    softened,
    travelled,
)

SHADE_TEXTURE = 1024
FITTINGS_TEXTURE = 512
BULB_RADIUS = 0.42

# The bulb's light, and the lit lining's.
WARM_GLOW = Glow(1.0, 0.8, 0.55)


@dataclass(frozen=True)
class Band:
    """The part of a texture's height a lathed piece covers, from 0 to 1."""

    bottom: float
    top: float


@dataclass
class Lathe:
    """An outline swept round the lamp's axis. An outline that climbs faces out."""

    name: str
    outline: callable
    band: Band
    segments: int = 48
    # How finely the high-poly version follows the outline.
    detail: float = 0.008

    def high(self, material):
        points = resampled(softened(self.outline(20), 0.012, 3), self.detail)
        # Lathed outlines face right, so their wear is that of the outline run backwards.
        wear = edge_wear(points[::-1], self.detail * 5.0)[::-1]
        wear = np.broadcast_to(wear[:, None], (len(points), 257))
        return self._swept(points, 256, {"edge": wear}).build(f"{self.name}_high", material)

    def low(self):
        grid = self._swept(softened(self.outline(4), 0.012, 1), self.segments, {})
        length = travelled(grid.outline)
        rows = self.band.bottom + (self.band.top - self.band.bottom) * length / length[-1]
        shape = grid.x.shape
        grid.uv_u = np.broadcast_to(np.linspace(0.0, 1.0, shape[1]), shape)
        grid.uv_v = np.broadcast_to(rows[:, None], shape)
        return grid.build(self.name)

    def _swept(self, points, segments, attributes):
        around = np.linspace(0.0, 2.0 * pi, segments + 1)
        out = np.array([point.out for point in points])[:, None]
        up = np.broadcast_to(
            np.array([point.up for point in points])[:, None], (len(points), segments + 1)
        )
        along = np.broadcast_to(travelled(points)[:, None], up.shape)
        turned = np.stack([np.broadcast_to(around, up.shape), along, up], axis=-1)
        return SweptGrid(
            x=out * np.cos(around),
            y=out * np.sin(around),
            z=up,
            attributes={**attributes, "turned": turned},
            outline=points,
        )


@dataclass
class SweptGrid(Grid):
    outline: list = None


def shade_outside(steps):
    """From the rolled rim up the flared dome to the collar."""
    return (
        Outline(At(2.34, -0.655), steps)
        .curve(At(2.46, -0.66), At(2.46, -0.58))
        .curve(At(2.46, -0.50), At(2.37, -0.50))
        .line(At(2.345, -0.47))
        .curve(At(2.20, 0.02), At(1.90, 0.42))
        .curve(At(1.50, 0.92), At(1.06, 1.13))
        .line(At(1.04, 1.18))
        .curve(At(0.98, 1.23), At(0.90, 1.22))
        .line(At(0.86, 1.25))
        .curve(At(0.70, 1.36), At(0.56, 1.42))
        .line(At(0.42, 1.44))
        .points
    )


def shade_inside(steps):
    """From the collar down the inside to the rolled rim."""
    return (
        Outline(At(0.18, 1.34), steps)
        .line(At(0.50, 1.33))
        .curve(At(0.98, 1.12), At(1.42, 0.80))
        .curve(At(1.95, 0.35), At(2.27, -0.45))
        .line(At(2.34, -0.655))
        .points
    )


def cap(steps):
    """The brass cap: a beaded foot, a drum, a dome, and the loop's stem."""
    return (
        Outline(At(0.60, 1.38), steps)
        .curve(At(0.71, 1.40), At(0.71, 1.46))
        .curve(At(0.71, 1.53), At(0.60, 1.53))
        .line(At(0.54, 1.55))
        .line(At(0.54, 1.86))
        .curve(At(0.62, 1.88), At(0.62, 1.93))
        .curve(At(0.62, 1.98), At(0.54, 1.99))
        .curve(At(0.44, 2.18), At(0.22, 2.22))
        .line(At(0.20, 2.27))
        .curve(At(0.29, 2.29), At(0.29, 2.36))
        .curve(At(0.29, 2.43), At(0.19, 2.45))
        .line(At(0.15, 2.60))
        .curve(At(0.09, 2.68), At(0.055, 2.70))
        .points
    )


def socket(steps):
    """The bulb holder inside the shade."""
    return (
        Outline(At(0.10, 0.27), steps)
        .line(At(0.20, 0.27))
        .curve(At(0.27, 0.31), At(0.20, 0.36))
        .line(At(0.20, 0.86))
        .curve(At(0.33, 0.92), At(0.33, 1.02))
        .line(At(0.33, 1.36))
        .points
    )


def cord(_steps):
    """The cloth cord, up out of sight."""
    return [At(0.055, 2.68), At(0.055, 40.0)]


def bulb(steps):
    angles = np.linspace(-0.5 * pi, 0.5 * pi, 4 * steps + 1)
    return [
        At(float(BULB_RADIUS * np.cos(angle)), float(BULB_RADIUS * np.sin(angle)))
        for angle in angles
    ]


def build(folder):
    """Bakes the lamp, writing its maps to `folder`, and returns its objects."""
    outside = Lathe("lamp_shade", shade_outside, Band(0.02, 0.56), segments=64)
    inside = Lathe("lamp_shade_inside", shade_inside, Band(0.60, 0.98), segments=64)
    drum = Lathe("cap", cap, Band(0.03, 0.62))
    holder = Lathe("socket", socket, Band(0.66, 0.90), segments=24)
    flex = Lathe("cord", cord, Band(0.94, 0.98), segments=10, detail=0.5)

    enamel = materials.enamel("enamel_high")
    brass = materials.brass("brass_high")
    shade_highs = [outside.high(enamel), inside.high(materials.cream("cream_high"))]
    fittings_highs = [drum.high(brass), holder.high(brass)]
    cord_high = flex.high(materials.cloth_cord("cord_high"))

    shade, lining = outside.low(), inside.low()
    fittings = joined("lamp_fittings", [drum.low(), holder.low(), flex.low()])
    both = joined("shade_bake", [duplicate(shade), duplicate(lining)])
    shade_maps = bake_maps(both, shade_highs, BakeSettings(SHADE_TEXTURE, 0.02, 0.6))
    fittings_maps = bake_maps(
        fittings, [*fittings_highs, cord_high], BakeSettings(FITTINGS_TEXTURE, 0.03, 0.4)
    )
    shade_images = write_maps(shade_maps, "lamp_shade", folder)
    brass_images = write_maps(fittings_maps, "lamp_fittings", folder)

    glass = Lathe("lamp_bulb", bulb, Band(0.0, 1.0), segments=24).low()
    for thing, material in (
        (shade, textured_material("lamp_enamel", shade_images)),
        (lining, textured_material("lamp_shade_inside", shade_images, WARM_GLOW)),
        (fittings, textured_material("lamp_brass", brass_images)),
        (glass, glowing_glass("lamp_bulb", WARM_GLOW)),
    ):
        thing.data.materials.clear()
        thing.data.materials.append(material)
    return [shade, lining, fittings, glass]
