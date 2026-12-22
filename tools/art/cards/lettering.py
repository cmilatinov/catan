"""The block capitals of the knight card's title, drawn from polygons.

Each letter is measured in the knight card's pixels: 75 tall, with 24 pixel stems and
narrow cuts between them. Like the knight's, the N leans the other way.
"""

from dataclasses import dataclass, field

import numpy as np

CAP_HEIGHT = 75
LETTER_GAP = 9
LINE_STEP = 88
SUPERSAMPLE = 4


@dataclass
class Letter:
    """The polygon a letter fills and the polygons cut out of it."""

    width: int
    outline: list
    cuts: list = field(default_factory=list)


def box(left, top, right, bottom):
    return [(left, top), (right, top), (right, bottom), (left, bottom)]


def block(width=60):
    return box(0, 0, width, CAP_HEIGHT)


LETTERS = {
    "A": Letter(
        62,
        [(12, 0), (50, 0), (62, 14), (62, 75), (0, 75), (0, 14)],
        [box(25, 21, 37, 36), box(25, 53, 37, 75)],
    ),
    "B": Letter(
        61,
        [(0, 0), (50, 0), (60, 10), (60, 30), (54, 37), (61, 44), (61, 65), (51, 75), (0, 75)],
        [box(24, 19, 37, 28), box(24, 47, 37, 56)],
    ),
    "C": Letter(58, block(58), [box(24, 22, 35, 53), box(35, 32, 58, 43)]),
    "D": Letter(
        61,
        [(0, 0), (46, 0), (61, 16), (61, 59), (46, 75), (0, 75)],
        [box(24, 22, 37, 53)],
    ),
    "E": Letter(54, block(54), [box(24, 21, 54, 27), box(24, 48, 54, 54)]),
    "F": Letter(54, block(54), [box(24, 22, 54, 29), box(24, 51, 54, 75)]),
    "G": Letter(61, block(61), [box(24, 22, 37, 53), box(37, 25, 61, 34)]),
    "I": Letter(24, block(24)),
    "L": Letter(51, block(51), [box(24, 0, 51, 51)]),
    "M": Letter(
        82,
        block(82),
        [[(25, 0), (57, 0), (41, 24)], [(24, 34), (34, 50), (34, 75), (24, 75)],
         [(58, 34), (58, 75), (48, 75), (48, 50)]],
    ),
    "N": Letter(
        61,
        block(61),
        [[(23, 0), (37, 0), (37, 6), (23, 20)], [(37, 44), (37, 75), (23, 75), (23, 59)]],
    ),
    "O": Letter(61, block(61), [box(24, 22, 37, 53)]),
    "P": Letter(59, block(59), [box(24, 20, 36, 32), box(24, 53, 59, 75)]),
    "R": Letter(
        61,
        [(0, 0), (59, 0), (59, 40), (52, 47), (61, 75), (0, 75)],
        [box(24, 19, 36, 30), [(24, 51), (29, 51), (36, 75), (24, 75)]],
    ),
    "T": Letter(54, block(54), [box(0, 24, 15, 75), box(39, 24, 54, 75)]),
    "U": Letter(61, block(61), [box(24, 0, 37, 52)]),
    "V": Letter(
        64,
        [(0, 0), (64, 0), (64, 28), (46, 75), (18, 75), (0, 28)],
        [[(25, 0), (39, 0), (39, 24), (32, 44), (25, 24)]],
    ),
    "Y": Letter(
        62,
        [(0, 0), (62, 0), (62, 30), (43, 51), (43, 75), (19, 75), (19, 51), (0, 30)],
        [[(25, 0), (37, 0), (37, 20), (31, 28), (25, 20)]],
    ),
}
WORD_SPACE = 26


def inside(polygon, across, down):
    """Which of the points at `across`, `down` lie in `polygon`, by the even-odd rule."""
    result = np.zeros(across.shape, bool)
    for (x0, y0), (x1, y1) in zip(polygon, polygon[1:] + polygon[:1]):
        if y0 == y1:
            continue
        spans = (down >= min(y0, y1)) & (down < max(y0, y1))
        crossing = x0 + (down - y0) * (x1 - x0) / (y1 - y0)
        result ^= spans & (across < crossing)
    return result


def line_width(line):
    widths = [WORD_SPACE if c == " " else LETTERS[c].width + LETTER_GAP for c in line]
    return sum(widths) - LETTER_GAP


def coverage(lines, width, height, centre, top):
    """How much of each pixel of a `width` by `height` picture `lines` ink."""
    ink = np.zeros((height * SUPERSAMPLE, width * SUPERSAMPLE), bool)
    rows, columns = np.mgrid[0 : ink.shape[0], 0 : ink.shape[1]]
    across, down = (columns + 0.5) / SUPERSAMPLE, (rows + 0.5) / SUPERSAMPLE
    for number, line in enumerate(lines):
        left = round(centre - line_width(line) / 2)
        line_top = top + number * LINE_STEP
        for character in line:
            if character == " ":
                left += WORD_SPACE
                continue
            letter = LETTERS[character]
            window = np.s_[
                line_top * SUPERSAMPLE : (line_top + CAP_HEIGHT) * SUPERSAMPLE,
                left * SUPERSAMPLE : (left + letter.width) * SUPERSAMPLE,
            ]
            x, y = across[window] - left, down[window] - line_top
            filled = inside(letter.outline, x, y)
            for cut in letter.cuts:
                filled &= ~inside(cut, x, y)
            ink[window] |= filled
            left += letter.width + LETTER_GAP
    blocks = ink.reshape(height, SUPERSAMPLE, width, SUPERSAMPLE)
    return blocks.mean((1, 3))
