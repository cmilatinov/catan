"""Every material of the room, made once and shared."""

import materials
import pictures


class RugSize:
    def __init__(self, width, depth):
        self.width = width
        self.depth = depth


RUG = RugSize(3.7, 3.0)
HEARTH_RUG = RugSize(2.3, 1.45)


def carpet(name, size):
    woven = pictures.to_image(name, pictures.rug(size.width, size.depth))
    return materials.painted(name, woven, relief=0.9)


class Palette:
    def __init__(self):
        self.oak = materials.wood("oak", (0.060, 0.026, 0.011), (0.185, 0.092, 0.042))
        self.panel = materials.wood(
            "panel", (0.040, 0.016, 0.007), (0.115, 0.050, 0.021), 0.38, 0.22
        )
        self.beam = materials.wood("beam", (0.026, 0.013, 0.007), (0.085, 0.045, 0.024), 0.7, 0.3)
        self.floor = materials.wood(
            "floor", (0.050, 0.022, 0.010), (0.110, 0.054, 0.025), 0.55, 0.32
        )
        self.stone = materials.stone()
        self.mortar = materials.mortar()
        self.firebrick = materials.firebrick()
        self.plaster = materials.plaster((0.060, 0.078, 0.060))
        self.ceiling = materials.plaster((0.21, 0.165, 0.115))
        self.leather = materials.leather("leather", (0.070, 0.024, 0.010), (0.20, 0.078, 0.030))
        self.wool = materials.cloth("wool", (0.20, 0.155, 0.10), 160.0)
        self.tartan = materials.cloth("tartan", (0.15, 0.022, 0.017), 200.0)
        self.curtain = materials.cloth("curtain", (0.105, 0.020, 0.016))
        self.brass = materials.metal("brass", (0.62, 0.40, 0.17), 0.32)
        self.iron = materials.metal("iron", (0.035, 0.032, 0.030), 0.55)
        self.glaze = materials.plain("glaze", (0.035, 0.075, 0.085), 0.18)
        self.cream = materials.plain("cream", (0.45, 0.36, 0.24), 0.55)
        self.paper = materials.plain("paper", (0.42, 0.35, 0.24), 0.8)
        self.leaf = materials.plain("leaf", (0.022, 0.060, 0.018), 0.42)
        self.soil = materials.plain("soil", (0.02, 0.013, 0.009), 0.95)
        # Snow on the window bars, lit by the night behind it and not by the lamps.
        self.snow = materials.glowing("snow", (0.50, 0.60, 0.78), 0.12)
        self.bark = materials.cloth("bark", (0.055, 0.032, 0.018), 60.0, 0.0)
        self.cut_wood = materials.wood("cut wood", (0.16, 0.09, 0.045), (0.36, 0.22, 0.12), 0.8)
        self.wax = materials.plain("wax", (0.62, 0.52, 0.36), 0.4)
        self.candle_flame = materials.glowing("candle flame", (1.0, 0.55, 0.20), 1.2)
        self.shade = materials.lampshade(0.04)
        self.embers = materials.embers()
        self.books = materials.assorted("books", BOOK_COLORS)
        self.boxes = materials.assorted("boxes", BOX_COLORS, 0.5)
        self.labels = materials.assorted("labels", LABEL_COLORS, 0.5)
        self.rug = carpet("rug", RUG)
        self.hearth_rug = carpet("hearth rug", HEARTH_RUG)
        dusk = pictures.to_image("dusk", pictures.winter_night(900, 600, 4, warm=True) * 0.5)
        self.canvas = materials.painted("canvas", dusk, 0.6)
        night = pictures.to_image("night", pictures.winter_night())
        self.night = materials.luminous("night", night, 0.12)


BOOK_COLORS = [
    (0.10, 0.018, 0.014),
    (0.022, 0.045, 0.030),
    (0.020, 0.030, 0.060),
    (0.14, 0.075, 0.030),
    (0.055, 0.026, 0.014),
    (0.20, 0.15, 0.085),
    (0.035, 0.030, 0.028),
    (0.12, 0.042, 0.014),
    (0.030, 0.055, 0.058),
    (0.075, 0.012, 0.022),
    (0.16, 0.105, 0.040),
    (0.045, 0.050, 0.026),
]
BOX_COLORS = [
    (0.14, 0.030, 0.020),
    (0.025, 0.060, 0.090),
    (0.17, 0.110, 0.035),
    (0.035, 0.080, 0.045),
    (0.085, 0.035, 0.060),
    (0.20, 0.070, 0.022),
    (0.050, 0.045, 0.042),
    (0.22, 0.175, 0.105),
]
LABEL_COLORS = [
    (0.36, 0.28, 0.16),
    (0.28, 0.16, 0.05),
    (0.09, 0.14, 0.16),
    (0.30, 0.09, 0.04),
]
