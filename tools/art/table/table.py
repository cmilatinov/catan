"""The table: a mitred hardwood rim with a moulded edge round a felt inset, an arched apron,
and turned legs. Blender's Z is the game's height, and its -Y the game's +Z."""

from dataclasses import dataclass
from math import pi

import numpy as np

import materials
from bake import BakeSettings, bake_maps, textured_material, write_maps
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

# The felt's sheet, whose top is at height 0. The rim covers its outer RIM_OVERLAP.
FELT_HALF_LENGTH = 11.3
FELT_HALF_DEPTH = 9.3
RIM_OVERLAP = 0.1
INNER_HALF_LENGTH = FELT_HALF_LENGTH - RIM_OVERLAP
INNER_HALF_DEPTH = FELT_HALF_DEPTH - RIM_OVERLAP

RIM_UNDERSIDE = -0.92
APRON_OUT = 0.72
APRON_DEPTH = 1.95
APRON_ARCH = 0.6
APRON_THICKNESS = 0.5
LEG_HALF_BLOCK = 0.68
LEG_OUT = 0.12
FLOOR = -20.65

TEXTURE_SIZE = 2048
# Texels per world unit on the rim and apron, and on the legs.
RIM_DENSITY = 135.0
APRON_DENSITY = 82.0
# Texels kept clear round each part.
MARGIN = 10


@dataclass
class Strip:
    """A part's rectangle of the wood texture, in texels from its bottom left corner."""

    left: float
    bottom: float

    def u(self, texels):
        return (self.left + texels) / TEXTURE_SIZE

    def v(self, texels):
        return (self.bottom + texels) / TEXTURE_SIZE


@dataclass(frozen=True)
class Log:
    """Where in its log a part was cut: `along` keeps parts apart, `across` and `up` place it
    from the pith, and `tilt` runs the grain out of its face, which draws cathedrals."""

    along: float
    across: float
    up: float
    tilt: float

    def grain(self, along, across, up):
        return np.stack(
            [along + self.along, across + self.across, up + self.up + along * self.tilt], axis=-1
        )


def rim_outline(steps):
    """The rim's cross-section from its foot on the felt, over the top and round the moulded
    edge to the underside. `out` is measured from the rim's inner face."""
    return (
        Outline(At(0.0, -0.06), steps)
        .line(At(0.0, 0.09))
        .curve(At(0.02, 0.15), At(0.07, 0.15))
        .line(At(0.09, 0.15))
        .curve(At(0.11, 0.36), At(0.29, 0.37))
        .line(At(0.30, 0.41))
        .curve(At(0.72, 0.445), At(1.14, 0.41))
        .line(At(1.15, 0.36))
        .curve(At(1.33, 0.36), At(1.41, 0.20))
        .curve(At(1.47, 0.07), At(1.62, 0.05))
        .line(At(1.63, 0.0))
        .curve(At(1.80, -0.04), At(1.80, -0.20))
        .curve(At(1.80, -0.36), At(1.63, -0.40))
        .line(At(1.62, -0.45))
        .curve(At(1.30, -0.50), At(1.22, -0.86))
        .line(At(1.20, RIM_UNDERSIDE))
        .line(At(0.60, RIM_UNDERSIDE))
        .points
    )


@dataclass
class Rail:
    """One side of the rim, along X with the felt towards -Y, mitred at both ends."""

    inner_half_length: float
    offset: float
    log: Log

    def high(self, name, material):
        points = resampled(softened(rim_outline(24), 0.022, 3), 0.009)
        out = np.array([point.out for point in points])
        up = np.array([point.up for point in points])
        normal_out, normal_up = -np.gradient(up), np.gradient(out)
        length = np.hypot(normal_out, normal_up)
        # Stations crowd at the mitres, where the edges are eased.
        ends = 1.0 - np.geomspace(1e-4, 0.05, 28)
        share = np.concatenate([-ends, np.linspace(-0.95, 0.95, 240)[1:-1], ends[::-1]])
        along = share[None, :] * (self.inner_half_length + out[:, None])
        mitre = (1.0 - np.abs(share))[None, :] * (self.inner_half_length + out[:, None]) * 0.7071
        eased = 0.012 * np.clip(1.0 - mitre / 0.02, 0.0, 1.0) ** 2
        sunk_out = out[:, None] - normal_out[:, None] / length[:, None] * eased
        sunk_up = up[:, None] - normal_up[:, None] / length[:, None] * eased
        wide = np.broadcast_to
        shape = along.shape
        return Grid(
            x=along,
            y=self.offset + sunk_out,
            z=sunk_up,
            attributes={
                "grain": self.log.grain(along, wide(out[:, None], shape), wide(up[:, None], shape)),
                "rail": np.stack([along, wide(out[:, None], shape), mitre], axis=-1),
                "edge": wide(edge_wear(points, 0.05)[:, None], shape),
            },
        ).build(name, material)

    def low_half(self, name, strip, side):
        """The half towards +X for `side` 1 or -X for -1."""
        points = softened(rim_outline(7), 0.02, 1)
        out = np.array([point.out for point in points])
        up = np.array([point.up for point in points])
        end = self.inner_half_length + out
        along = np.stack([np.zeros_like(end), end], axis=-1) * side
        texels = along * RIM_DENSITY
        if side < 0:
            along, texels = along[:, ::-1], texels[:, ::-1] + end.max() * RIM_DENSITY
        rows = _rim_texels(points)[:, None]
        return Grid(
            x=along,
            y=self.offset + np.broadcast_to(out[:, None], along.shape),
            z=np.broadcast_to(up[:, None], along.shape),
            uv_u=strip.u(texels),
            uv_v=strip.v(np.broadcast_to(rows, along.shape)),
        ).build(name)


def _rim_texels(points):
    """How far up its strip each point of the rim's outline is: full density on what shows
    from above, less under the edge."""
    steps = np.diff(travelled(points))
    up = np.array([point.up for point in points])
    weight = np.interp(up[1:], [-0.45, -0.38, -0.05, 0.05], [0.2, 0.5, 0.6, 1.0])
    return np.concatenate([[0.0], np.cumsum(steps * weight)]) * RIM_DENSITY


def rim_strip_height():
    return _rim_texels(softened(rim_outline(7), 0.02, 1))[-1]


@dataclass
class Apron:
    """A board under the rim between two legs, along X and facing +Y, with an arched lower
    edge and a bead run along it."""

    half_length: float
    face: float
    log: Log

    def _grid(self, steps, columns, spacing):
        along = np.linspace(-self.half_length, self.half_length, columns)
        lower = Outline(At(0.0, 0.32), steps).line(At(0.0, 0.17)).line(At(-0.035, 0.15))
        lower.line(At(-0.035, 0.13)).curve(At(0.075, 0.13), At(0.075, 0.065))
        lower.curve(At(0.075, 0.0), At(-0.02, 0.0)).line(At(-APRON_THICKNESS, 0.0))
        points = softened(lower.points, 0.012, 2)
        if spacing:
            points = resampled(points, spacing)
        share = np.abs(along) / self.half_length
        arch = APRON_ARCH * np.clip(1.0 - (share / 0.86) ** 2, 0.0, 1.0) ** 1.3
        bottom = -APRON_DEPTH + arch
        out = np.array([0.0] * 2 + [point.out for point in points])
        height = np.array([point.up for point in points])
        lower_part = bottom[None, :] + height[:, None]
        top = np.zeros((1, columns))
        middle = lower_part[:1] * 0.5
        up = np.concatenate([top, middle, lower_part]) + RIM_UNDERSIDE + 0.04
        wear = np.concatenate([[0.0, 0.0], edge_wear(points, 0.04) if spacing else height * 0.0])
        return along, out, up, wear, points

    def high(self, name, material):
        along, out, up, wear, _ = self._grid(16, 700, 0.008)
        shape = up.shape
        along = np.broadcast_to(along, shape)
        out = np.broadcast_to(out[:, None], shape)
        return Grid(
            x=along,
            y=self.face + out,
            z=up,
            attributes={
                "grain": self.log.grain(along, up, out),
                "edge": np.broadcast_to(wear[:, None], shape),
            },
        ).build(name, material)

    def low(self, name, strip):
        along, out, up, _, points = self._grid(3, 41, None)
        shape = up.shape
        # Rows go down the face by height, then round the bead by distance travelled.
        drop = (RIM_UNDERSIDE + 0.04 - up).copy()
        turned = travelled(points)
        past = turned - (points[0].up - np.array([point.up for point in points]))
        drop[2:] += np.minimum(past, 0.32)[:, None]
        along = np.broadcast_to(along, shape)
        return Grid(
            x=along,
            y=self.face + np.broadcast_to(out[:, None], shape),
            z=up,
            uv_u=strip.u((along + self.half_length) * APRON_DENSITY),
            uv_v=strip.v((APRON_DEPTH + 0.33 - drop) * APRON_DENSITY),
        ).build(name)

    def low_back(self, name, strip):
        """The face towards the middle of the table, which shares the front's texture."""
        along, _, up, _, _ = self._grid(1, 41, None)
        up = up[[0, -1]]
        along = np.broadcast_to(along, up.shape)
        return Grid(
            x=along,
            y=np.full(along.shape, self.face - APRON_THICKNESS),
            z=up,
            flip=True,
            uv_u=strip.u((along + self.half_length) * APRON_DENSITY),
            uv_v=strip.v((APRON_DEPTH + 0.33 - RIM_UNDERSIDE - 0.04 + up) * APRON_DENSITY),
        ).build(name)


def leg_outline(steps):
    """The turned part's radius and height from under the square block to the floor."""
    return (
        Outline(At(0.70, -3.12), steps)
        .curve(At(0.66, -3.36), At(0.50, -3.40))
        .line(At(0.50, -3.48))
        .curve(At(0.36, -3.66), At(0.50, -3.86))
        .line(At(0.52, -3.90))
        .curve(At(0.76, -3.94), At(0.76, -4.10))
        .curve(At(0.76, -4.26), At(0.52, -4.30))
        .line(At(0.46, -4.36))
        .curve(At(0.40, -4.75), At(0.56, -5.40))
        .curve(At(0.80, -6.55), At(0.62, -8.6))
        .curve(At(0.44, -12.0), At(0.37, -17.3))
        .line(At(0.42, -17.36))
        .curve(At(0.60, -17.40), At(0.60, -17.55))
        .curve(At(0.60, -17.70), At(0.42, -17.74))
        .line(At(0.38, -17.80))
        .curve(At(0.28, -18.25), At(0.44, -18.75))
        .curve(At(0.74, -19.25), At(0.62, -19.95))
        .curve(At(0.52, -20.4), At(0.42, FLOOR))
        .points
    )


@dataclass
class Leg:
    """A leg on the Z axis: a square block the aprons meet, turned below it."""

    log: Log

    def _rings(self, points, block_rows, segments):
        """Radius by ring and angle. Block rings are rounded squares, the rest circles."""
        angle = np.linspace(-0.75 * pi, 1.25 * pi, segments + 1)
        square = LEG_HALF_BLOCK / np.maximum(np.abs(np.cos(angle)), np.abs(np.sin(angle)))
        square = np.minimum(square, LEG_HALF_BLOCK * 1.36)
        block_up = np.linspace(RIM_UNDERSIDE + 0.04, -2.94, block_rows)
        shoulder_up = np.array([-2.98, -3.04, -3.08, -3.11])
        blend = np.array([0.985, 0.90, 0.70, 0.35])
        turned_radius = np.array([point.out for point in points])
        shoulder = square * blend[:, None] + turned_radius[0] * (1.0 - blend[:, None])
        radius = np.concatenate(
            [
                np.broadcast_to(square, (block_rows, segments + 1)),
                shoulder,
                np.broadcast_to(turned_radius[:, None], (len(points), segments + 1)),
            ]
        )
        up = np.concatenate([block_up, shoulder_up, [point.up for point in points]])
        return radius, np.broadcast_to(up[:, None], radius.shape), angle

    def high(self, name, material):
        points = resampled(softened(leg_outline(24), 0.02, 3), 0.02)
        radius, up, angle = self._rings(points, 60, 256)
        x, y = radius * np.cos(angle), radius * np.sin(angle)
        wear = np.zeros(radius.shape)
        wear[-len(points) :] = edge_wear(points, 0.08)[:, None]
        corner = np.clip(1.0 - np.abs(np.abs(np.cos(2 * angle)) * 6.0), 0.0, 1.0)
        wear[: -len(points)] = corner
        return Grid(
            x=x,
            y=y,
            z=up,
            flip=True,
            attributes={"grain": self.log.grain(up, x, y), "edge": wear},
        ).build(name, material)

    def low(self, name, strip, width, height):
        """The leg on a strip `width` by `height` texels, its length up the texture."""
        points = softened(leg_outline(3), 0.02, 1)
        radius, up, angle = self._rings(points, 2, 24)
        around = np.broadcast_to((angle - angle[0]) / (2 * pi), radius.shape)
        length = np.concatenate([[0.0], np.cumsum(np.hypot(np.diff(up[:, 0]), np.diff(radius[:, 0])))])
        rows = (1.0 - length / length[-1])[:, None]
        return Grid(
            x=radius * np.cos(angle),
            y=radius * np.sin(angle),
            z=up,
            flip=True,
            uv_u=strip.u(around * width),
            uv_v=strip.v(np.broadcast_to(rows, radius.shape) * height),
        ).build(name)


@dataclass
class Sheet:
    """A flat sheet facing up at height 0."""

    half_length: float
    half_depth: float

    def high(self, name, material):
        """The cloth, dipping where it is tucked under the rim."""

        def stations(half, inner):
            edge = np.linspace(inner - 0.5, half, 60)
            return np.concatenate([-edge[::-1], np.linspace(-inner + 0.5, inner - 0.5, 60)[1:-1], edge])

        x, y = np.meshgrid(
            stations(self.half_length, INNER_HALF_LENGTH), stations(self.half_depth, INNER_HALF_DEPTH)
        )
        inside = np.minimum(INNER_HALF_LENGTH - np.abs(x), INNER_HALF_DEPTH - np.abs(y))
        dip = -0.03 * np.exp(-np.maximum(inside, 0.0) / 0.07)
        return Grid(
            x=x, y=y, z=dip, attributes={"cloth": np.stack([x, y, inside], axis=-1)}
        ).build(name, material)

    def low(self, name):
        share = np.array([0.0, 1.0])
        u, v = np.meshgrid(share, share)
        return Grid(
            x=(u * 2.0 - 1.0) * self.half_length,
            y=(v * 2.0 - 1.0) * self.half_depth,
            z=np.zeros_like(u),
            uv_u=u,
            uv_v=v,
        ).build(name)


def turn(thing, angle):
    thing.rotation_euler.z += angle
    return thing


def placed_leg(thing, east, north):
    thing.location.x = east * (INNER_HALF_LENGTH + LEG_OUT)
    thing.location.y = north * (INNER_HALF_DEPTH + LEG_OUT)
    return thing


def build(folder):
    """Bakes the table, writing its maps to `folder`, and returns its objects."""
    long_rail = Rail(INNER_HALF_LENGTH, INNER_HALF_DEPTH, Log(10.0, -0.55, 2.6, 0.035))
    short_rail = Rail(INNER_HALF_DEPTH, INNER_HALF_LENGTH, Log(63.0, -1.05, 2.1, -0.045))
    apron_reach = LEG_OUT - LEG_HALF_BLOCK + 0.02
    long_apron = Apron(
        INNER_HALF_LENGTH + apron_reach, INNER_HALF_DEPTH + APRON_OUT, Log(121.0, 0.9, 2.3, 0.03)
    )
    short_apron = Apron(
        INNER_HALF_DEPTH + apron_reach, INNER_HALF_LENGTH + APRON_OUT, Log(170.0, 2.2, 1.9, 0.05)
    )
    leg = Leg(Log(230.0, 1.2, 1.5, 0.02))
    sheet = Sheet(FELT_HALF_LENGTH, FELT_HALF_DEPTH)

    rim_wood = materials.wood("rim_wood", materials.Inlay())
    plain_wood = materials.wood("plain_wood")
    highs = [
        long_rail.high("long_rail", rim_wood),
        turn(short_rail.high("short_rail", rim_wood), -pi / 2),
        long_apron.high("long_apron", plain_wood),
        turn(short_apron.high("short_apron", plain_wood), -pi / 2),
        placed_leg(leg.high("leg", plain_wood), 1, 1),
    ]
    cloth = sheet.high("cloth", materials.felt("cloth"))
    # The opposite rails and aprons, so the far corners occlude as they do on the table.
    for thing in highs[:4]:
        turn(duplicate(thing), pi)

    lows = _low_parts(long_rail, short_rail, long_apron, short_apron, leg)
    wood_low = joined("baked_wood", lows.baked)
    felt_low = sheet.low("table_felt")
    wood_maps = bake_maps(wood_low, highs, BakeSettings(TEXTURE_SIZE, 0.06, 1.5))
    felt_maps = bake_maps(felt_low, [cloth], BakeSettings(TEXTURE_SIZE, 0.06, 1.5))
    wood_material = textured_material("table_wood", write_maps(wood_maps, "table_wood", folder))
    felt_material = textured_material("table_felt", write_maps(felt_maps, "table_felt", folder))

    wood_low = joined("table_wood", [wood_low, *lows.repeated])
    wood_low.data.materials.clear()
    wood_low.data.materials.append(wood_material)
    felt_low.data.materials.append(felt_material)
    return [wood_low, felt_low]


@dataclass
class LowParts:
    """The game mesh's parts: those baked, and the repeats that share their texture."""

    baked: list
    repeated: list


def _low_parts(long_rail, short_rail, long_apron, short_apron, leg):
    rim_height = rim_strip_height()
    rim_step = rim_height + MARGIN * 2
    rim_strips = [Strip(MARGIN, MARGIN + rim_step * row) for row in range(4)]
    rims_top = rim_strips[-1].bottom + rim_height + MARGIN
    apron_height = (APRON_DEPTH + 0.33) * APRON_DENSITY
    long_strip = Strip(MARGIN, rims_top + MARGIN)
    short_strip = Strip(MARGIN, long_strip.bottom + apron_height + MARGIN * 2)
    assert short_strip.bottom + apron_height + MARGIN <= TEXTURE_SIZE, "the strips fit"
    leg_left = (INNER_HALF_LENGTH + 1.8) * RIM_DENSITY + MARGIN * 3
    leg_strip = Strip(leg_left, MARGIN)

    long_rails = [
        long_rail.low_half("rail", rim_strips[0], 1),
        long_rail.low_half("rail", rim_strips[1], -1),
    ]
    short_rails = [
        short_rail.low_half("rail", rim_strips[2], 1),
        short_rail.low_half("rail", rim_strips[3], -1),
    ]
    sides = [
        *long_rails,
        *(turn(rail, -pi / 2) for rail in short_rails),
        long_apron.low("apron", long_strip),
        turn(short_apron.low("apron", short_strip), -pi / 2),
    ]
    backs = [
        long_apron.low_back("apron", long_strip),
        turn(short_apron.low_back("apron", short_strip), -pi / 2),
    ]
    one_leg = leg.low("leg", leg_strip, TEXTURE_SIZE - MARGIN - leg_left, rims_top - MARGIN * 2)
    others = [
        placed_leg(turn(duplicate(one_leg), pi / 2), -1, 1),
        placed_leg(turn(duplicate(one_leg), pi), -1, -1),
        placed_leg(turn(duplicate(one_leg), -pi / 2), 1, -1),
    ]
    return LowParts(
        baked=[*sides, placed_leg(one_leg, 1, 1)],
        repeated=[
            *(turn(duplicate(side), pi) for side in (*sides, *backs)),
            *backs,
            *others,
        ],
    )
