"""Three vehicles: a tank whose turret turns by itself, a buggy with a gun, and a harvester with a blade. `python3 vehicles.py out.png` draws them."""

import os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from parts import *


def tank(m=0):
    s = Shape()
    belts(s, 22.5, 18, m, 4)
    s.on("hull")
    s.slice(
        8,
        12,
        box(-22.5, 22.5, -18, 18),
        "team",
        rim=False,
        skin=lambda a, c, z, k, x, w: "0" if z == 8 and k != "front" or k == "side" and abs(a) < 17 and (x + w // 2) % w == 0 else None,
    )
    s.slice(12, 16, box(-22.5, 22.5, -18, 18, to=(8, 2, 2, 2)), "team")
    h = last(s, 2)
    for q in (-1, 1):
        spot(s, "headlights", 22.5, q * 14.5, 10, "front", (2.6, 1.5), LAMP, h)
        exhaust(s, -25.5, q * 9, 10)
    return s


def tankT():
    s = Shape().on("turret")
    s.slice(16, 22, box(-17, 14, -14, 14, cut=7, back=7), "team", rim=False)
    s.slice(22, 26, box(-17, 14, -14, 14, cut=7, back=7, to=(4, 4, 4, 4)), "team")
    h = {0, 1}
    s.on("gun shield").slice(17, 21, box(8, 17, -6, 6), "team", own=1, rim=False).slice(
        21, 23, box(8, 17, -6, 6, to=(2, 0, 2, 2)), "team", own=1
    )
    lid(s, -5, 26)
    for q in (-1, 1):
        flat(s, "number", -1, q * 14, 19, "side", 7, 5, "07", h)
    return s


def buggy(m=0):
    s = Shape()
    tires(s, (-11.2, 11.2), 9, 14.5, 6.5, m)
    s.on("body").slice(
        5,
        11,
        box(-18, 18, -9, 9, cut=4.5, back=4.5),
        "team",
        rim=False,
        skin=lambda a, c, z, k, x, w: "w" if z == 6 and k != "side" else "y" if z == 5 else None,
    )
    s.slice(11, 13, box(-18, 18, -9, 9, cut=4.5, back=4.5, to=(2, 2, 2, 2)), "team")
    h = last(s, 2)
    pane = lambda a, c, z, k, x, w: "win" if 13 <= z < 18 and k != "back" and a > -5 else None
    s.on("cab").slice(12, 19, box(-14, 10, -9, 9, cut=3, back=3, to=(7, 0, 0, 0)), "team", own=1, rim=False, skin=pane)
    s.geo.append(("windshield", "pane", 13, 18, 6, 9, 4, 9, -5))
    s.slice(19, 21, box(-14, 3, -9, 9, cut=3, back=3, to=(2, 2, 2, 2)), "team", own=1)
    for q in (-1, 1):
        lamp(s, 17, q * 5.5, 9.5)
    flat(s, "grille", 18, 0, 9, "front", 6, 3, GRILLE, h, slant=True)
    spot(s, "spare wheel", -18, 0, 10.5, "back", (4, 3, 2), SPARE, h)
    return s


def buggyT():
    s = Shape().on("turret")
    standing(s, 0, 0, 26, 5, 5, own=6)
    return s


def harvester(m=0):
    s = Shape()
    belts(s, 24.75, 18, m, 5)
    s.on("bin").slice(
        9,
        21,
        box(-27, 4.5, -16, 16, back=3),
        "steel",
        rim=False,
        skin=lambda a, c, z, k, x, w: "y" if z in (9, 19) else "y" if k != "cut" and x % w == w // 2 else None,
    )
    s.slice(
        21,
        23,
        box(-27, 4.5, -16, 16, back=3),
        "steel",
        top=lambda a, c, x: "r" if -24.5 < a and abs(c) < 13.5 else None,
        skin=lambda a, c, z, k, x, w: "v",
    )
    s.on("ore").slice(23, 27, box(-23, 3, -12.5, 12.5, cut=4, back=4, to=(4, 4, 4, 4)), "ore", rim=False)
    glass = lambda a, c, z, k, x, w: (
        "win" if k != "back" and a > 9.5 and 17 <= z < 25 else None
    )  # one piece of glass, around the front corners and onto the sides
    s.on("cab").slice(9, 16, box(4.5, 22.5, -13.5, 13.5, cut=4.5), "team", own=1, rim=False)
    s.slice(16, 26, box(4.5, 22.5, -13.5, 13.5, cut=4.5, to=(5, 0, 0, 0)), "team", own=1, rim=False, skin=glass)
    s.geo.append(("windshield", "pane", 17, 25, 9, 22, 18, 13.5, 9.5))
    s.slice(26, 29, box(4.5, 17.5, -13.5, 13.5, cut=4.5, to=(3, 3, 3, 3)), "team", own=1)
    cab = {len(s.p) - 3, len(s.p) - 2}
    s.on("chassis").slice(3, 9, box(-22, 23, -10, 10), "dark", rim=False)
    s.on("blade").slice(
        0, 7, box(23, 28.5, -18, 18), "gold", own=3, skin=lambda a, c, z, k, x, w: "stripe", top=lambda a, c, x: "stripe", rim=False
    )
    s.on("ore")
    for i, j in ((-1, -1), (1, -1), (0, 0), (-1, 1), (1, 1)):
        s.decal((lambda i, j: lambda d, v: grid(d, -10.5, 0, 26, i, j * 0.9))(i, j), 0, 26, "..gg..|.glgG.|ggggGr|.GrrG.", "top")
    for q in (-1, 1):
        spot(s, "headlights", 22.5, q * 7.5, 12, "front", (2.6, 1.5), LAMP, cab)
        exhaust(s, -30, q * 9, 14)
    s.on("beacon")
    standing(s, 10, 0, 31, 2, 3, cols="lgGrr", own=5)
    return s


CANNON = dict(parts=[(17, 26, 3, "Wvwz"), (26, 31, 4, "vwwz")], cap=[(None, "W"), (2.9, "o")], seam="o")
GUN = dict(parts=[(5, 16, 1, "Wvv")])
vehicle("tank", tank, tankT, CANNON, 20)
vehicle("buggy", buggy, buggyT, GUN, 23.5, mount=-5, guns=("machine gun",))
vehicle("harvester", harvester)
if __name__ == "__main__":
    o = Image.new("RGBA", (80 * 8, 80 * len(KINDS)), (99, 199, 77, 255))
    for r, k in enumerate(KINDS):
        for i, d in enumerate(EIGHT):
            o.alpha_composite(whole(k, d).crop((16, 20, 96, 100)), (i * 80, r * 80))
    o.resize((o.width * 3, o.height * 3), 0).convert("RGB").save(sys.argv[1] if len(sys.argv) > 1 else "vehicles.png")
