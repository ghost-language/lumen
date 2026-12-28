"""Colors by letter, and pictures from rows of letters.

A letter stands for the same color in every script here, so a picture in text can be read and changed.
0 to 4 are the color of the side, from its dark wall to its lit edge. `Q` is a hole that ends up empty."""

from PIL import Image

INK = "181425"  # every outline
SIDES = {
    # dark wall, wall, lit wall, top, lit edge
    "blue": "124e89 1e6dd5 0099db 32b8e8 9deff5",
    "red": "8c2433 c42c36 e23a43 eb646b f9b0a4",
}
BASE = {
    "Q": "ff00ff",
    # steel, stone, rubber and tracks: darker is bluer
    "o": INK,
    "x": "262b44",
    "y": "3a4466",
    "z": "5a6988",
    "w": "8b9bb4",
    "v": "c0cbdc",
    "W": "ffffff",
    # wood, leather and skin
    "B": "3a2430",
    "b": "5a3737",
    "K": "8a5040",
    "n": "9e624c",
    "k": "c58a63",
    "l": "ead4aa",
    # sand, paving and cloth
    "S": "b87552",
    "s": "e4a672",
    "H": "a57a5c",
    "h": "d1b392",
    # gold and ore: from yellow to red
    "g": "ffcb52",
    "G": "ef9734",
    "r": "be4a2f",
    # leaves and grass: darker is bluer, lighter is yellower
    "D": "265c42",
    "d": "3e8948",
    "e": "63c74d",
    "E": "a8e061",
    # purple
    "M": "4b2a63",
    "m": "7d3f98",
    "p": "a85cc4",
    "P": "dc9cea",
    # nearly white, for spots, teeth and cloth
    "f": "fff0d0",
    # glass
    "c": "32dce8",
    "C": "0083c4",
}
SHADOW = (24, 20, 37, 90)  # what a thing throws on the ground


def rgb(code):
    return tuple(int(code[i : i + 2], 16) for i in (0, 2, 4))


def side_name(side):
    return side if isinstance(side, str) else list(SIDES)[side]


def pal(side=0):
    """every letter with its color, for a side: its number or its name"""
    ramp = SIDES[side_name(side)].split()
    return {**{k: rgb(v) for k, v in BASE.items()}, **{str(i): rgb(c) for i, c in enumerate(ramp)}}


def pic(rows, side=0, flip=False, extra=None):
    """a picture from rows of letters, where a dot is empty. `extra` has more letters: {"P": "fff4be"}"""
    if isinstance(rows, str):
        rows = rows.strip("\n").split("\n") if "\n" in rows else rows.split("|")
    colors = {**pal(side), **{k: rgb(v) for k, v in (extra or {}).items()}}
    im = Image.new("RGBA", (max(map(len, rows)), len(rows)))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c not in ". ":
                im.putpixel((x, y), colors[c] + (255,))
    return im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if flip else im


def outlined(im, ink=INK):
    """the same picture, one pixel larger on each side, with an outline around all that is solid"""
    out = Image.new("RGBA", (im.width + 2, im.height + 2))
    out.paste(im, (1, 1))
    p = out.load()
    on = {(x, y) for y in range(out.height) for x in range(out.width) if p[x, y][3] == 255}
    for x, y in on:
        for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if (x + a, y + b) not in on:
                p[x + a, y + b] = rgb(ink) + (255,)
    return out


def grounded(im, rows=2):
    """the same picture with its shadow: two rows straight below what is solid"""
    out = Image.new("RGBA", (im.width, im.height + rows))
    out.paste(im, (0, 0))
    p = out.load()
    for x in range(im.width):
        for y in range(im.height):
            if p[x, y][3] == 255:
                for k in range(1, rows + 1):
                    if p[x, y + k][3] == 0:
                        p[x, y + k] = SHADOW
    return out
