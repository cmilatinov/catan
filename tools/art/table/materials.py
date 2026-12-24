"""The table's hardwood and sea, and the lamp's enamel and brass."""

from dataclasses import dataclass

from shading import Color, Shader, Surface

ROOT_HALF = 0.70710678

HEARTWOOD = Color(0.60, 0.385, 0.235)
LATEWOOD = Color(0.37, 0.21, 0.12)
PORE = Color(0.17, 0.09, 0.05)
GRIME = Color(0.10, 0.055, 0.032)
MAPLE = Color(0.80, 0.62, 0.40)
MAPLE_FIGURE = Color(0.68, 0.48, 0.28)

ENAMEL_GLOW = Color(0.33, 0.44, 0.29)

DEEP_WATER = Color(0.012, 0.230, 0.370)
OPEN_WATER = Color(0.020, 0.330, 0.465)
WAVE_CREST = Color(0.090, 0.480, 0.590)
SHALLOWS = Color(0.130, 0.540, 0.590)
FOAM = Color(0.800, 0.890, 0.870)
WET_SAND = Color(0.450, 0.380, 0.270)


@dataclass(frozen=True)
class Inlay:
    """The maple set into the rim: a line round the sea, and a bow-tie key across each
    mitre. Distances are in world units, `out` from the rim's inner face."""

    line_out: float = 0.47
    line_half_width: float = 0.028
    key_out: float = 0.76
    key_half_length: float = 0.33
    key_half_waist: float = 0.055
    key_flare: float = 0.32


def wood(name, inlay=None):
    """Oiled hardwood cut from a solid log: `grain` is each point's place in the log, X along
    the trunk and Y and Z across it from the pith, so end grain shows wherever a part is cut
    across. `edge` is how far a point sticks out, for wear and grime. With an `inlay`, `rail`
    says where on the rim a point is: along the rail, out from the sea, and from the mitre."""
    shader = Shader(name)
    grain = shader.point("grain")
    edge = shader.number("edge")

    rings = _growth_rings(shader, grain)
    fibre = shader.noise(grain.x * 0.9, grain.y * 34.0, grain.z * 34.0, detail=3.0)
    pores = _pores(shader, grain, rings)
    figure = shader.noise(grain.x * 0.35, grain.y * 1.4, grain.z * 1.4, detail=2.0)

    color = shader.mix(rings * 0.72 + (fibre - 0.5) * 0.9, HEARTWOOD, LATEWOOD)
    color = shader.scaled(color, 0.62 + figure * 0.76)
    color = shader.mix(pores * 0.5, color, PORE)
    # Long shallow hollows left by a hand plane, wide enough to catch the lamp from afar.
    planed = shader.noise(grain.x * 0.22, grain.y * 4.5, grain.z * 4.5, detail=1.0)
    planed = planed * (1.0 - edge.abs())
    height = rings * 0.019 + fibre * 0.014 + planed * 0.12 - pores * 0.018
    roughness = 0.42 + fibre * 0.12 + pores * 0.3 - rings * 0.05

    if inlay:
        color, roughness, height = _inlaid(shader, inlay, color, roughness, height)

    scuffs = shader.noise(grain.x * 0.9, grain.y * 2.0, grain.z * 2.0, detail=3.0)
    worn = edge.smoothstep(0.25, 0.9) * scuffs.smoothstep(0.30, 0.70)
    dirty = (edge * -1.0).smoothstep(0.15, 0.9)
    color = shader.mix(worn * 0.34, color, Color(0.62, 0.42, 0.26))
    color = shader.mix(dirty * 0.75, color, GRIME)
    dents = shader.noise(grain.x * 2.3, grain.y * 3.1, grain.z * 3.1, detail=1.0)
    height = height - dents.smoothstep(0.72, 0.85) * 0.006
    roughness = roughness - worn * 0.10 + dirty * 0.25
    return shader.finish(Surface(color, roughness.max(0.2).min(0.95), height))


def _growth_rings(shader, grain):
    """1 in the dark latewood at the end of each year's ring, 0 in the pale wood."""
    drift = shader.noise(grain.x * 0.11, grain.y * 0.5, grain.z * 0.5, detail=2.0) - 0.5
    waver = shader.noise(grain.x * 0.5, grain.y * 2.2, grain.z * 2.2, detail=2.0) - 0.5
    across = grain.y + drift * 1.5
    height = grain.z + drift * 1.1
    radius = (across * across + height * height).sqrt() + waver * 0.10
    years = radius / 0.115
    uneven = shader.noise(years * 0.45, 3.7, 9.1, detail=1.0) * 2.4
    season = (years + uneven).fract()
    return season.smoothstep(0.30, 0.86) * season.below(0.90, 0.10)


def _pores(shader, grain, rings):
    """1 in the open pores: short dark slits along the grain, denser in the pale wood."""
    slits = shader.noise(grain.x * 1.2, grain.y * 48.0, grain.z * 48.0, detail=1.0)
    patches = shader.noise(grain.x * 0.4, grain.y * 3.0, grain.z * 3.0, detail=1.0)
    return (slits + (patches - 0.5) * 0.12 - rings * 0.07).smoothstep(0.62, 0.70)


def _inlaid(shader, inlay, color, roughness, height):
    rail = shader.point("rail")
    mitre = rail.z
    from_line = (rail.y - inlay.line_out).abs() - inlay.line_half_width
    # Beside the mitre: along it from the key's middle, on the side of this rail.
    beside = (rail.y - mitre * ROOT_HALF - inlay.key_out) / ROOT_HALF
    from_waist = beside.abs() - inlay.key_half_waist - mitre * inlay.key_flare
    from_key = from_waist.max(mitre - inlay.key_half_length)
    outside = from_line.min(from_key)

    maple = outside.below(-0.003, 0.006)
    seam = outside.abs().below(0.006, 0.008)
    figure = shader.noise(rail.x * 3.0, rail.y * 45.0, 1.5, detail=2.0)
    pale = shader.mix(figure.smoothstep(0.35, 0.75), MAPLE, MAPLE_FIGURE)
    joint = mitre.below(0.004, 0.006)
    color = shader.mix(maple, color, pale)
    color = shader.mix((seam * 0.8).max(joint * 0.7), color, GRIME)
    roughness = roughness * (1.0 - maple) + maple * 0.40
    height = height * (1.0 - maple * 0.7) - seam * 0.010 - joint * 0.012
    return color, roughness, height


def sea(name):
    """The sea seen from above, with waves that run before one wind. `sea` is the position on
    the table, and its Z the distance in from the rim. `shore` is the distance from the island,
    where the water turns shallow and breaks into foam."""
    shader = Shader(name)
    sea, shore = shader.point("sea"), shader.number("shore")
    bend = shader.noise(sea.x * 0.25, sea.y * 0.25, 1.0, detail=1.0) - 0.5
    along = sea.x * 0.95 + sea.y * 0.31 + bend * 0.8
    across = sea.y * 0.95 - sea.x * 0.31 + bend * 1.4

    swell = shader.noise(along * 0.5, across * 1.1, 3.0, detail=2.0)
    waves = shader.noise(along * 1.9, across * 3.9, 5.0, detail=4.0, roughness=0.55)
    ripples = shader.noise(along * 6.5, across * 11.5, 7.0, detail=3.0)
    gusts = shader.noise(sea.x * 0.30, sea.y * 0.38, 9.0, detail=3.0).smoothstep(0.30, 0.70)
    depth = shader.noise(sea.x * 0.17, sea.y * 0.21, 11.0, detail=4.0).smoothstep(0.32, 0.68)
    strength = 0.5 + gusts * 0.5

    # The depth lines wander, so the shallows do not trace the tiles' corners.
    wander = shader.noise(sea.x * 1.1, sea.y * 1.1, 13.0, detail=3.0) - 0.5
    reach = shore + wander * 0.7
    shallow = reach.below(0.0, 1.5)
    lace = shader.noise(sea.x * 6.0, sea.y * 6.0, 15.0, detail=4.0, roughness=0.6)
    surf = (shore + (lace - 0.5) * 0.42).below(0.02, 0.09)
    trail = 1.0 - ((reach - 0.42).abs() + (lace - 0.5).abs() * 0.5).smoothstep(0.01, 0.09)
    # The outer line of foam comes and goes along the coast.
    broken = shader.noise(sea.x * 0.9, sea.y * 0.9, 17.0, detail=2.0).smoothstep(0.40, 0.62)
    foam = surf.max(trail * broken * 0.4)

    height = swell * 0.08 + waves * strength * 0.052 + ripples * strength * 0.016
    crest = (waves * 0.60 + ripples * 0.28 + swell * 0.12).smoothstep(0.48, 0.63)
    color = shader.mix(depth, DEEP_WATER, OPEN_WATER)
    color = shader.mix(shallow * 0.75, color, SHALLOWS)
    color = shader.mix(crest * strength * 0.6, color, WAVE_CREST)
    color = shader.mix(foam * 0.8, color, FOAM)
    color = shader.mix(shore.below(0.0, 0.01), color, WET_SAND)
    color = shader.scaled(color, 1.0 - sea.z.below(0.0, 0.35) * 0.3)
    roughness = 0.46 + gusts * 0.06 + foam * 0.3
    return shader.finish(Surface(color, roughness, height + foam * 0.004))


def _turned_noise(shader, turned, around, along, detail=2.0):
    """Noise over a lathed surface that closes on itself: `around` and `along` set how fast it
    changes round the axis and up the outline."""
    east, north = (turned.x + 1.5707963).sin(), turned.x.sin()
    return shader.noise(east * around, north * around, turned.y * along, detail=detail)


def enamel(name):
    """Deep green vitreous enamel: a slight orange peel over spun steel, chipped at the rim."""
    shader = Shader(name)
    turned, edge = shader.point("turned"), shader.number("edge")
    peel = _turned_noise(shader, turned, 34.0, 15.0)
    spun = _turned_noise(shader, turned, 0.6, 26.0)
    pooled = _turned_noise(shader, turned, 2.0, 1.2, detail=3.0)
    chips = _turned_noise(shader, turned, 9.0, 5.0, detail=4.0)
    chipped = (chips + edge.max(0.0) * 0.16).smoothstep(0.735, 0.755)

    color = shader.mix(pooled, Color(0.10, 0.25, 0.17), Color(0.19, 0.37, 0.26))
    color = shader.mix((edge * -1.0).smoothstep(0.1, 0.9) * 0.6, color, Color(0.05, 0.11, 0.08))
    color = shader.mix(chipped, color, Color(0.17, 0.15, 0.14))
    roughness = 0.24 + pooled * 0.14 + chipped * 0.4
    height = peel * 0.006 + spun * 0.006 - chipped * 0.010
    # The bulb shows faintly through the enamel, as through a cased-glass shade: most beside
    # the bulb, fading towards the rolled rim and the collar.
    beside_bulb = turned.z.smoothstep(-0.75, 0.15) * turned.z.below(0.35, 1.0)
    glow = shader.scaled(ENAMEL_GLOW, (0.12 + beside_bulb * 0.88) * (1.0 - chipped))
    return shader.finish(Surface(color, roughness, height, emission=glow))


def cream(name):
    """The shade's cream lining, spun in rings and a little smoked near the bulb holder."""
    shader = Shader(name)
    turned = shader.point("turned")
    spun = _turned_noise(shader, turned, 0.6, 22.0)
    smoke = turned.z.smoothstep(0.7, 1.35)
    color = shader.mix(smoke * 0.55, Color(0.93, 0.89, 0.80), Color(0.62, 0.50, 0.36))
    return shader.finish(Surface(color, 0.50 + spun * 0.15, spun * 0.012))


def brass(name):
    """Aged brass turned on a lathe: fine tool rings, bright edges, brown in the grooves, and
    a knurled band round the drum of the cap."""
    shader = Shader(name)
    turned, edge = shader.point("turned"), shader.number("edge")
    rings = _turned_noise(shader, turned, 0.5, 70.0)
    aged = _turned_noise(shader, turned, 2.4, 2.4, detail=4.0)
    tarnish = (aged.smoothstep(0.40, 0.72) * 0.5 + (edge * -1.0).max(0.0) * 0.8).min(1.0)
    knurled = turned.z.smoothstep(1.60, 1.61) * turned.z.below(1.80, 0.01)
    ridges = (turned.x * 36.0 + turned.z * 60.0).sin() * (turned.x * 36.0 - turned.z * 60.0).sin()

    color = shader.mix(tarnish, Color(0.89, 0.74, 0.45), Color(0.42, 0.28, 0.13))
    color = shader.mix(edge.max(0.0) * 0.6, color, Color(0.97, 0.86, 0.60))
    roughness = 0.26 + rings * 0.12 + tarnish * 0.30
    height = rings * 0.003 + knurled * ridges * 0.012
    return shader.finish(Surface(color, roughness, height, metallic=1.0 - tarnish * 0.5))


def cloth_cord(name):
    """Brown braided cotton."""
    shader = Shader(name)
    turned = shader.point("turned")
    braid = (turned.x * 6.0).sin() * 0.5 + 0.5
    color = shader.mix(braid, Color(0.16, 0.11, 0.08), Color(0.27, 0.19, 0.13))
    return shader.finish(Surface(color, 0.9, braid * 0.004))
