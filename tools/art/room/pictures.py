"""Pictures the room needs, painted with numpy from fixed seeds: the fire, the rug, the
winter night outside and the painting over the mantel. Row 0 is the bottom row."""

import bpy
import numpy


def to_image(name, pixels):
    """A linear Blender image of (height, width, 3) `pixels`."""
    height, width, _ = pixels.shape
    image = bpy.data.images.new(name, width, height, alpha=False, float_buffer=True)
    image.colorspace_settings.name = "Linear Rec.709"
    opaque = numpy.ones((height, width, 4), numpy.float32)
    opaque[..., :3] = pixels
    image.pixels.foreach_set(opaque.ravel())
    image.pack()
    return image


def smoothstep(low, high, value):
    share = numpy.clip((value - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


def mixed(first, second, share):
    share = share[..., None] if numpy.ndim(share) == 2 else share
    return first * (1.0 - share) + numpy.asarray(second) * share


def cloud(random, height, width, falloff, stretch=1.0):
    """Smooth random relief in 0 to 1, repeating at the edges; a higher `falloff` is
    smoother, and `stretch` draws it out sideways."""
    rows = numpy.fft.fftfreq(height)[:, None] * height
    columns = numpy.fft.rfftfreq(width)[None, :] * width * stretch
    distance = numpy.sqrt(rows**2 + columns**2)
    distance[0, 0] = 1.0
    spectrum = numpy.fft.rfft2(random.standard_normal((height, width))) * distance**-falloff
    spectrum[0, 0] = 0.0
    relief = numpy.fft.irfft2(spectrum, (height, width))
    return numpy.clip(0.5 + relief / (relief.std() * 5.0), 0.0, 1.0)


def flames(seed, tongues, tall, width=512, height=640):
    """The light of a sheet of flames: a deep red rim, an orange body and a yellow core.
    `tall` is the reach of the highest tongue, as a share of the picture."""
    random = numpy.random.default_rng(seed)
    y, x = numpy.mgrid[0:height, 0:width] / height
    y, x = y / tall, x * height / width
    sway = cloud(random, height, width, 2.0, stretch=0.6) - 0.5
    lick = cloud(random, height, width, 1.8, stretch=0.35) - 0.5
    x = x + sway * 0.42 * y + lick * (0.03 + 0.17 * y)
    dark = numpy.ones((height, width))
    for centre in numpy.linspace(0.16, 0.84, tongues) + random.normal(0, 0.025, tongues):
        middling = 1.0 - (abs(centre - 0.5) / 0.5) ** 1.6
        reach = (0.25 + 0.75 * middling) * random.uniform(0.55, 1.0)
        dark *= 1.0 - tongue(x - centre, y / reach, random.uniform(0.05, 0.095))
    streaks = cloud(random, height, width, 1.4, stretch=0.16)
    heat = (1.0 - dark) * (0.45 + 0.9 * streaks) * smoothstep(-0.02, 0.05, y)
    heat = numpy.clip(heat, 0.0, 1.0) * smoothstep(0.0, 0.08, numpy.minimum(x, 1 - x))
    glow = numpy.stack([heat**1.3, 0.42 * heat**2.0, 0.07 * heat**3.2], axis=-1)
    return glow.astype(numpy.float32)


def tongue(x, y, half_width):
    """One flame's heat: full low down in its middle, drawn to a point at `y` = 1."""
    up = numpy.clip(y, 0.0, 1.0)
    width = half_width * (0.75 + 1.3 * up) * (1.0 - up) ** 0.85 + 1e-4
    body = numpy.clip(1.0 - (x / width) ** 2, 0.0, 1.0)
    return 0.93 * body**0.8 * (1.0 - 0.55 * up) * (y < 1.0)


RUG_WINE = numpy.array([0.075, 0.014, 0.012])
RUG_NAVY = numpy.array([0.014, 0.022, 0.042])
RUG_GOLD = numpy.array([0.135, 0.080, 0.034])


def rug(width, height, seed=5):
    """A hand-knotted rug: a navy border between gold lines round a wine-red field with a
    repeating leaf lattice and a medallion."""
    random = numpy.random.default_rng(seed)
    scale = 520
    rows, columns = int(height * scale), int(width * scale)
    y, x = numpy.mgrid[0:rows, 0:columns] / scale
    x, y = numpy.abs(x - width / 2), numpy.abs(y - height / 2)
    edge = numpy.minimum(width / 2 - x, height / 2 - y)

    pixels = numpy.ones((rows, columns, 3)) * RUG_WINE
    pixels = mixed(pixels, RUG_NAVY * 1.6, 0.45 * leaf_lattice(x, y, 0.16))
    pixels = mixed(pixels, RUG_GOLD, 0.22 * lattice_stems(x, y, 0.32))
    pixels = medallion(pixels, x, y, min(1.0, height / 2.6))
    border = smoothstep(0.35, 0.345, edge)
    band = mixed(
        numpy.ones_like(pixels) * RUG_NAVY, RUG_WINE * 1.5, 0.55 * leaf_lattice(x, y, 0.12)
    )
    band = mixed(band, RUG_GOLD, 0.4 * rosettes(x, y, edge, height))
    pixels = mixed(pixels, band, border)
    for centre, half in ((0.35, 0.009), (0.32, 0.004), (0.085, 0.009), (0.05, 0.004)):
        pixels = mixed(
            pixels, RUG_GOLD, 0.8 * smoothstep(half + 0.002, half, numpy.abs(edge - centre))
        )
    pixels = mixed(pixels, RUG_WINE * 0.55, smoothstep(0.028, 0.024, edge))

    wear = cloud(random, rows, columns, 1.6)
    dye = cloud(random, rows, columns, 1.2, stretch=0.04)
    knots = random.uniform(0.82, 1.12, (rows, columns))
    pixels *= ((0.55 + 0.9 * wear) * (0.75 + 0.5 * dye) * knots)[..., None]
    return pixels.astype(numpy.float32)


def leaf_lattice(x, y, size):
    """Four-petalled leaves on a grid turned by 45 degrees."""
    first = (x + y) / size
    second = (x - y) / size
    first, second = first - numpy.round(first), second - numpy.round(second)
    angle = numpy.arctan2(second, first)
    reach = 0.10 + 0.24 * numpy.abs(numpy.cos(2 * angle)) ** 0.6
    return smoothstep(reach + 0.02, reach - 0.02, numpy.hypot(first, second))


def lattice_stems(x, y, size):
    first, second = (x + y) / size, (x - y) / size
    line = numpy.minimum(
        numpy.abs(first - numpy.floor(first) - 0.5), numpy.abs(second - numpy.floor(second) - 0.5)
    )
    return smoothstep(0.022, 0.010, line)


def rosettes(x, y, edge, height):
    along = numpy.where(edge == height / 2 - y, x, y) / 0.17
    along = along - numpy.round(along)
    distance = numpy.hypot(along * 0.17, edge - 0.2)
    ring = smoothstep(0.010, 0.005, numpy.abs(distance - 0.042))
    return numpy.maximum(ring, smoothstep(0.024, 0.018, distance))


def medallion(pixels, x, y, size):
    x, y = x / size, y / size
    angle = numpy.arctan2(y, x)
    distance = numpy.hypot(x / 1.25, y)
    lobes = 1.0 + 0.09 * numpy.cos(angle * 12)
    for radius, colour in (
        (0.62, RUG_GOLD), (0.608, RUG_NAVY), (0.40, RUG_GOLD), (0.391, RUG_WINE * 1.5)
    ):
        pixels = mixed(pixels, colour, smoothstep(radius * lobes + 0.004, radius * lobes, distance))
    petals = numpy.abs(numpy.cos(angle * 6)) * 0.13 + 0.12
    pixels = mixed(pixels, RUG_NAVY, smoothstep(petals + 0.01, petals, distance))
    return mixed(pixels, RUG_GOLD, 0.8 * smoothstep(0.075, 0.07, distance))


def winter_night(width=1600, height=800, seed=11, warm=False):
    """Snowy hills and firs under a night sky; `warm` paints it at dusk, for a canvas."""
    random = numpy.random.default_rng(seed)
    y, x = numpy.mgrid[0:height, 0:width] / height
    high, low = ((0.20, 0.16, 0.20), (0.62, 0.34, 0.17)) if warm else (
        (0.008, 0.016, 0.045), (0.05, 0.09, 0.17)
    )
    pixels = mixed(
        numpy.ones((height, width, 3)) * numpy.array(low), high, smoothstep(0.35, 0.95, y)
    )
    haze = cloud(random, height, width, 1.7, stretch=0.3)
    pixels *= (0.7 + 0.6 * haze)[..., None]
    snow = numpy.array((0.34, 0.27, 0.27) if warm else (0.13, 0.20, 0.33))
    for layer, base in enumerate((0.47, 0.40, 0.30, 0.18)):
        ridge = base + 0.05 * ridge_line(random, x[0], 2.2 + layer)
        near = 1.0 - 0.17 * (3 - layer)
        ground = snow * (0.55 + 0.45 * near)
        shade = 0.72 + 0.5 * cloud(random, height, width, 1.9, stretch=0.4)
        pixels = mixed(pixels, ground * shade[..., None], smoothstep(-0.004, 0.004, ridge - y))
        firs(pixels, random, ridge, layer, near, snow)
    if not warm:
        snowfall(pixels, random)
    return pixels.astype(numpy.float32)


def ridge_line(random, across, waves):
    phases = random.uniform(0, 6.28, 3)
    return sum(
        numpy.sin(across * waves * factor + phase) / factor for factor, phase in zip((1, 2.3, 4.7), phases)
    )


def firs(pixels, random, ridge, layer, near, snow):
    """Plants firs along a ridge, with snow lying on their upper sides."""
    height, width, _ = pixels.shape
    size = (0.07, 0.12, 0.24, 0.42)[layer]
    count = (90, 46, 20, 7)[layer]
    dark = snow * (0.34 - 0.07 * layer)
    for centre in random.uniform(0, width, count):
        tall = size * random.uniform(0.6, 1.25)
        foot = ridge[int(centre)] - 0.01
        half = int(tall * 0.26 * height)
        left, right = max(int(centre) - half, 0), min(int(centre) + half, width)
        bottom, top = max(int(foot * height), 0), min(int((foot + tall) * height), height)
        if right - left < 3 or top - bottom < 3:
            continue
        up, side = numpy.mgrid[bottom:top, left:right].astype(float)
        up = (up / height - foot) / tall
        side = (side - centre) / height / tall
        rough = numpy.sin(side * 210 + centre) * numpy.sin(side * 90 + up * 40)
        tier = up * 9 + numpy.abs(side) * 5 + 0.3 * rough
        within = tier - numpy.floor(tier)
        reach = (1 - up) * 0.23 * (1.25 - 0.55 * within) + 0.004
        body = smoothstep(reach, reach * 0.8, numpy.abs(side)) * (up > 0.05)
        settled = smoothstep(0.35, 0.05, within) * random.uniform(0.5, 1.0, up.shape)
        colour = mixed(numpy.ones((*up.shape, 3)) * dark, snow * (0.6 + 0.4 * near), settled * 0.4)
        pixels[bottom:top, left:right] = mixed(pixels[bottom:top, left:right], colour, body)


def snowfall(pixels, random):
    height, width, _ = pixels.shape
    for _ in range(900):
        radius = random.uniform(0.8, 3.2)
        row, column = random.uniform(5, height - 6), random.uniform(5, width - 6)
        reach = int(radius) + 2
        up, side = numpy.mgrid[-reach : reach + 1, -reach : reach + 1]
        rows, columns = up + int(row), side + int(column)
        inside = (rows >= 0) & (rows < height) & (columns >= 0) & (columns < width)
        flake = 0.30 * numpy.exp(-(up**2 + side**2) / radius**2)
        pixels[rows[inside], columns[inside]] += flake[inside][:, None] * numpy.array((0.6, 0.75, 1.0))
