"""The table's hardwood and felt, and the lamp's enamel and brass."""

from dataclasses import dataclass

from shading import Colour, Shader, Surface

ROOT_HALF = 0.70710678

HEARTWOOD = Colour(0.60, 0.385, 0.235)
LATEWOOD = Colour(0.37, 0.21, 0.12)
PORE = Colour(0.17, 0.09, 0.05)
GRIME = Colour(0.10, 0.055, 0.032)
MAPLE = Colour(0.80, 0.62, 0.40)
MAPLE_FIGURE = Colour(0.68, 0.48, 0.28)

ENAMEL_GLOW = Colour(0.33, 0.44, 0.29)

FELT = Colour(0.18, 0.425, 0.24)
FELT_DEEP = Colour(0.13, 0.33, 0.185)
FELT_BRUSHED = Colour(0.205, 0.46, 0.265)


@dataclass(frozen=True)
class Inlay:
    """The maple set into the rim: a line round the felt, and a bow-tie key across each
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
    says where on the rim a point is: along the rail, out from the felt, and from the mitre."""
    shader = Shader(name)
    grain = shader.point("grain")
    edge = shader.number("edge")

    rings = _growth_rings(shader, grain)
    fibre = shader.noise(grain.x * 0.9, grain.y * 34.0, grain.z * 34.0, detail=3.0)
    pores = _pores(shader, grain, rings)
    figure = shader.noise(grain.x * 0.35, grain.y * 1.4, grain.z * 1.4, detail=2.0)

    colour = shader.mix(rings * 0.72 + (fibre - 0.5) * 0.9, HEARTWOOD, LATEWOOD)
    colour = shader.scaled(colour, 0.62 + figure * 0.76)
    colour = shader.mix(pores * 0.5, colour, PORE)
    # Long shallow hollows left by a hand plane, wide enough to catch the lamp from afar.
    planed = shader.noise(grain.x * 0.22, grain.y * 4.5, grain.z * 4.5, detail=1.0)
    planed = planed * (1.0 - edge.abs())
    height = rings * 0.019 + fibre * 0.014 + planed * 0.12 - pores * 0.018
    roughness = 0.42 + fibre * 0.12 + pores * 0.3 - rings * 0.05

    if inlay:
        colour, roughness, height = _inlaid(shader, inlay, colour, roughness, height)

    scuffs = shader.noise(grain.x * 0.9, grain.y * 2.0, grain.z * 2.0, detail=3.0)
    worn = edge.smoothstep(0.25, 0.9) * scuffs.smoothstep(0.30, 0.70)
    dirty = (edge * -1.0).smoothstep(0.15, 0.9)
    colour = shader.mix(worn * 0.34, colour, Colour(0.62, 0.42, 0.26))
    colour = shader.mix(dirty * 0.75, colour, GRIME)
    dents = shader.noise(grain.x * 2.3, grain.y * 3.1, grain.z * 3.1, detail=1.0)
    height = height - dents.smoothstep(0.72, 0.85) * 0.006
    roughness = roughness - worn * 0.10 + dirty * 0.25
    return shader.finish(Surface(colour, roughness.max(0.2).min(0.95), height))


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


def _inlaid(shader, inlay, colour, roughness, height):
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
    colour = shader.mix(maple, colour, pale)
    colour = shader.mix((seam * 0.8).max(joint * 0.7), colour, GRIME)
    roughness = roughness * (1.0 - maple) + maple * 0.40
    height = height * (1.0 - maple * 0.7) - seam * 0.010 - joint * 0.012
    return colour, roughness, height


def felt(name):
    """A plain-woven wool cloth, brushed so its nap lies in soft streaks. `cloth` is the
    position on the table, and its Z the distance in from the rim."""
    shader = Shader(name)
    cloth = shader.point("cloth")
    thread = 0.07
    pull_x = shader.noise(cloth.x * 0.7, cloth.y * 0.7, 1.0, detail=3.0) - 0.5
    pull_y = shader.noise(cloth.x * 0.7, cloth.y * 0.7, 8.0, detail=3.0) - 0.5
    warp = (cloth.x + pull_x * 0.12) * (3.14159265 / thread)
    weft = (cloth.y + pull_y * 0.12) * (3.14159265 / thread)
    over = warp.sin() * weft.sin()
    warp_top = warp.sin().abs().sqrt() * (0.55 + over * 0.45)
    weft_top = weft.sin().abs().sqrt() * (0.55 - over * 0.45)
    weave = warp_top.max(weft_top)
    slubs = shader.noise(cloth.x * 9.0, cloth.y * 9.0, 4.0, detail=2.0)
    fuzz = shader.noise(cloth.x * 26.0, cloth.y * 26.0, 2.0, detail=3.0, roughness=0.7)
    nap = shader.noise(cloth.x * 0.30, cloth.y * 0.22, 6.0, detail=4.0)
    height = weave * 0.0125 + fuzz * 0.010 + slubs * 0.006

    colour = shader.mix(nap.smoothstep(0.25, 0.75), FELT, FELT_BRUSHED)
    lit = weave * 0.40 + fuzz * 0.45 + slubs * 0.15
    colour = shader.mix((1.0 - lit.smoothstep(0.25, 0.70)) * 0.45, colour, FELT_DEEP)
    dust = cloth.z.below(0.02, 0.22)
    colour = shader.scaled(colour, 1.0 - dust * 0.2)
    roughness = 0.93 - nap * 0.10
    return shader.finish(Surface(colour, roughness, height))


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

    colour = shader.mix(pooled, Colour(0.10, 0.25, 0.17), Colour(0.19, 0.37, 0.26))
    colour = shader.mix((edge * -1.0).smoothstep(0.1, 0.9) * 0.6, colour, Colour(0.05, 0.11, 0.08))
    colour = shader.mix(chipped, colour, Colour(0.17, 0.15, 0.14))
    roughness = 0.24 + pooled * 0.14 + chipped * 0.4
    height = peel * 0.006 + spun * 0.006 - chipped * 0.010
    # The bulb shows faintly through the enamel, as through a cased-glass shade: most beside
    # the bulb, fading towards the rolled rim and the collar.
    beside_bulb = turned.z.smoothstep(-0.75, 0.15) * turned.z.below(0.35, 1.0)
    glow = shader.scaled(ENAMEL_GLOW, (0.12 + beside_bulb * 0.88) * (1.0 - chipped))
    return shader.finish(Surface(colour, roughness, height, emission=glow))


def cream(name):
    """The shade's cream lining, spun in rings and a little smoked near the bulb holder."""
    shader = Shader(name)
    turned = shader.point("turned")
    spun = _turned_noise(shader, turned, 0.6, 22.0)
    smoke = turned.z.smoothstep(0.7, 1.35)
    colour = shader.mix(smoke * 0.55, Colour(0.93, 0.89, 0.80), Colour(0.62, 0.50, 0.36))
    return shader.finish(Surface(colour, 0.50 + spun * 0.15, spun * 0.012))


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

    colour = shader.mix(tarnish, Colour(0.89, 0.74, 0.45), Colour(0.42, 0.28, 0.13))
    colour = shader.mix(edge.max(0.0) * 0.6, colour, Colour(0.97, 0.86, 0.60))
    roughness = 0.26 + rings * 0.12 + tarnish * 0.30
    height = rings * 0.003 + knurled * ridges * 0.012
    return shader.finish(Surface(colour, roughness, height, metallic=1.0 - tarnish * 0.5))


def cloth_cord(name):
    """Brown braided cotton."""
    shader = Shader(name)
    turned = shader.point("turned")
    braid = (turned.x * 6.0).sin() * 0.5 + 0.5
    colour = shader.mix(braid, Colour(0.16, 0.11, 0.08), Colour(0.27, 0.19, 0.13))
    return shader.finish(Surface(colour, 0.9, braid * 0.004))
