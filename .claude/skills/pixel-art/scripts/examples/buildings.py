"""The base, from the same template as the vehicles: one camera, one light, the same ramps and the same soft edges.
Everything here stands still and looks down the screen, which is heading 4.

The grid. A cell is 16 pixels, and so 32 units deep. A building is drawn around the middle of the cells it covers (SIZE), never
reaches past them on the ground, and has its door in the middle of a cell. Its pad is made of the same cells, so buildings that
stand beside each other always line up."""

import math, os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import draft
from draft import box
from parts import lying as _lying, norm, rnd, tubes, standing as upright
from rounds import post
import palette
from palette import pal
from PIL import Image

FRONT = 4
CELL = 16
SIZE = dict(
    yard=(6, 3),
    power=(4, 3),
    refinery=(6, 3),
    barracks=(4, 3),
    factory=(6, 3),
    turret=(2, 2),
    tower=(1, 1),
    wall=(1, 1),
    sandbags=(1, 1),
    gate=(3, 1),
)
DOORS = dict(
    factory=(-8, 21, 33), refinery=(-24, 18, 33), barracks=(-8, 7, 20)
)  # its middle, half its width and its height. A tank is 18 and 29, a soldier 5 and 16
CUT = None  # while a building goes up, everything above this height is not there yet


class Shape(draft.Shape):
    def slice(s, z0, z1, planes, mat, skin=None, top=None, own=False, rim=True, name=None):
        if CUT is not None:
            if z0 >= CUT:
                return s
            if z1 > CUT:  # an open shell: the edge of its wall around the dark
                t = (CUT - z0) / (z1 - z0)
                planes = [(a, c, p, p + (q - p) * t) for a, c, p, q in planes]
                z1 = CUT
                mat = "steel"
                rim = True
                edge = [(a, c, q - 3 * math.hypot(a, c)) for a, c, _, q in planes]
                top = lambda a, c, x: "x" if all(m * a + n * c <= q for m, n, q in edge) else "w"
        s.lp.append(s.cur)
        s.geo.append((s.cur, "slice", z0, z1, planes))
        for na, nc, p, q in planes:
            if p != q and CUT is None:
                assert any(
                    abs(abs(p - q) / (z1 - z0) - k) < 1e-6 for k in draft.LEANS
                ), f"a plate leans {abs(p-q)/(z1-z0):.2f} to 1, which is not in the template"
        s.p.append((z0, z1, planes, mat, skin, top, own, rim))
        s.name[name] = len(s.p) - 1
        return s


def lying(s, axis, a, c, z, *r, **k):
    if CUT is None or z < CUT:
        _lying(s, axis, a, c, z, *r, **k)


def standing(s, a, c, z, h, r, cols="43210", rings=(), own=False):
    """an upright cylinder that is as deep as it is wide, so that a high one behind never covers a low one in front"""
    if CUT is not None:
        if z - h >= CUT:
            return
        if z > CUT:
            h -= z - CUT
            z = CUT
            rings = [(r - 2, "x")]
            cols = "Wvwzy"

    def surface(d, X, Y):  # everything here looks down the screen: x is -c, and depth is a
        u = r * r - (X + c) ** 2
        return min(z + 0.5, (a + math.sqrt(max(0, u))) / 2 - Y + 0.6)

    s.geo.append((s.cur, "post", a, c, z - h, z, r))
    s.round((a, c, z), lambda d: post(r, h, cols, rings), surface, own)


def paint(s, side, w, h, o, shadow=True):
    with draft.canvas(w, h, o):
        im = draft.draw(s, FRONT, side, shadow=shadow)
    p = im.load()
    for y in range(h):  # what is behind a door is drawn by the game
        for x in range(w):
            if p[x, y][:3] == (255, 0, 255):
                p[x, y] = (0, 0, 0, 0)
    return im


hazard = lambda x, z: "G" if ((x + z) // 4) % 2 else "x"


def across(a0, a1, x0, x1, to=(0, 0, 0), **k):
    return box(a0, a1, -x1, -x0, to=(to[0], to[1], to[2], to[2]), **k)  # x is measured on the screen, to: front, back, sides


# ---------------------------------------------------------------- walls
TALL, CAP = 12, 14  # a soldier is 16 pixels tall and looks over it


def panel(a, c, z, k, _x, _w):
    """one panel for each cell: a seam with a lit edge, a bolt in each corner, a dark foot and the stripe of the side"""
    if k != "front":
        return None
    x = math.floor(-c) % 16
    if z < 2:
        return "x"
    if z in (9, 8):
        return "23"[9 - z]
    if x == 0:
        return "x"
    if x == 1:
        return "w"
    if z == 7:
        return "y"
    if x in (3, 14) and z in (3, 6):
        return "v" if z == 6 else "w"
    return "y" if z == 2 else None


def arms(s, mask, L=40):
    """the wall itself. 1 right, 2 down, 4 left, 8 up"""
    c0 = -L if mask & 1 else -4
    c1 = L if mask & 4 else 4

    def lid(a, c, x):
        return "w" if math.floor(-c) % 16 == 0 else None  # the seams go over the top

    def lid2(a, c, x):  # up and down there is no face to see, so the stripe is in the lid
        y = math.floor(a / 2) % 16
        return (
            "w"
            if y == 8
            else "3" if y == 12 and abs(c) < 1 else "2" if y in (13, 14, 1, 2, 3) and abs(c) < 1 else "1" if y == 4 and abs(c) < 1 else None
        )

    for part, t in ([(box(-4, 4, c0, c1), lid)] if mask & 5 or not mask & 10 else []) + (
        [(box(-2 * L if mask & 8 else -4, 2 * L if mask & 2 else 4, -4, 4), lid2)] if mask & 10 else []
    ):
        s.slice(0, TALL, part, "steel", skin=panel, rim=False)
        s.slice(TALL, CAP, [(na, nc, p, p - 1 if abs(p) < L else p) for na, nc, p, _ in part], "steel", top=t)


def wall(mask, side=0):
    """a straight piece has no post. The others have one with a lamp"""
    s = Shape()
    has = mask not in (5, 10)
    if mask:
        arms(s, mask)
    if has:

        def skin(a, c, z, k, _x, _w):
            x = math.floor(-c)
            if z < 2:
                return "x"
            if z == 15:
                return "y"
            if k == "front" and -2 <= x < 2 and 9 <= z < 14:
                return "o" if x in (-2, 1) or z in (9, 13) else "l" if z == 12 else "g"
            if k == "front" and x in (-4, 3) and z in (4,):
                return "w"
            return "y" if z == 2 else None

        s.slice(0, 16, box(-7, 7, -6, 6, cut=2, back=2), "steel", own=1, rim=False, skin=skin)
        s.slice(16, 18, box(-7, 7, -6, 6, cut=2, back=2, to=(2, 2, 1, 1)), "team", own=1)
    im = paint(s, side, 64, 72, (32, 44))
    p = im.load()
    for y in range(72):  # only what belongs to this cell: the neighbours draw the rest
        for x in range(64):
            if (mask & 1 and x >= 40) or (mask & 4 and x < 24) or (mask & 2 and y >= 52) or (mask & 8 and y < 36 - CAP):
                p[x, y] = (0, 0, 0, 0)
    return im  # the middle of the cell is at 32,44


def gate(sideways, f=0, side=0, n=3):
    """three cells wide, because a tank is 36 pixels wide. It sinks into the ground in four steps"""
    v = [13, 8, 3, 0][f]
    e = 8 * n
    s = Shape()
    Z = lambda c: (math.floor(-c) + 64)

    def ground(a, c, x):
        u = Z(c) if sideways else math.floor(a / 2) + 64
        m = abs(a) / 2 if sideways else abs(c)
        return "o" if m < 1 else "x" if m < 3 else "z" if (u // 4) % 2 else "y"

    s.slice(-1, 0, box(-10, 10, -e - 2, e + 2) if sideways else box(-2 * e - 9, 2 * e + 9, -6, 6), "dark", top=ground, rim=False)
    if v:
        b = box(-3, 3, -e - 2, e + 2) if sideways else box(-2 * e - 9, 2 * e + 9, -3, 3)
        s.slice(
            0,
            v,
            b,
            "steel",
            own=2,
            rim=False,
            skin=lambda a, c, z, k, x, w: (
                hazard(Z(c), z - v)
                if v - 6 <= z < v - 1
                else "x" if z == v - 7 or z < 1 else "w" if Z(c) % 8 == 0 else "y" if Z(c) % 8 == 7 else None
            ),
        )
        s.slice(
            v,
            v + 1,
            b,
            "gold",
            own=2,
            top=None if sideways else lambda a, c, x: "g" if (math.floor(a / 2) + 64) // 4 % 2 else "x",
            rim=sideways,
        )
    return paint(s, side, 112, 112, (56, 64))


BAG = ["1233321", "2444331", "2333321", "1222110"]  # one sandbag, from its dark seam to its lit top


def bags(mask):
    """a low wall of sandbags: two layers, each half a bag further. mask as for `arms`"""
    C = [palette.rgb(c) for c in "8a5040 c58a63 d1b392 ead4aa ead4aa".split()]
    g = {}
    L = set()
    if mask & 5 or not mask:
        lo = -16 if mask & 4 else (4 if mask & 10 else 0)
        hi = 32 if mask & 1 else (12 if mask & 10 else 16)
        L |= {(11, 0, x) for x in range(-12, 32, 8) if lo <= x - 3 and x + 4 <= hi} | {
            (11, 1, x) for x in range(-16, 33, 8) if lo <= x - 3 and x + 4 <= hi
        }
    if mask & 10:
        for y in range(-13 if mask & 8 else 7, 33 if mask & 2 else 12, 4):
            L |= {(y, 1, 8)} if (y // 4) % 2 else {(y, 1, 8), (y + 1, 0, 8)}
    has = lambda i, j: 0 <= j < 4 and 0 <= i < 7 and not (j in (0, 3) and i in (0, 6))
    for y, l, x in sorted(L):
        for j in range(-1, 5):
            for i in range(-1, 8):
                if has(i, j) or any(has(i + p, j + q) for p, q in ((0, 1), (1, 0), (0, -1), (-1, 0))):
                    g[16 + x - 3 + i, 34 + y - 3 - l * 4 + j] = C[int(BAG[j][i])] if has(i, j) else palette.rgb(palette.INK)
    im = Image.new("RGBA", (48, 66))
    for (x, y), c in g.items():
        for k in (2, 1):
            if (x, y + k) not in g and 0 <= x < 48 and y + k < 66:
                im.putpixel((x, y + k), palette.SHADOW)
    for (x, y), c in g.items():
        if 0 <= x < 48 and 0 <= y < 66:
            im.putpixel((x, y), c + (255,))
    p = im.load()
    for y in range(66):  # only what belongs to this cell
        for x in range(48):
            if mask & 1 and x >= 32 or mask & 4 and x < 16 or mask & 2 and y >= 50 or mask & 8 and y < 25:
                p[x, y] = (0, 0, 0, 0)
    return im.crop((8, 12, 40, 56))  # the middle of the cell is at 16,30


# ---------------------------------------------------------------- what buildings are made of
def dress(top, plinth=6, band=0, windows=(), seams=(), more=None, vents=(), lamps=(), bolts=True):
    """a wall with all that repeats: a dark foot, a plinth with a lit edge, a band in the side's color, the shade under the roof.
    windows: (left, sill, width, height), vents the same. Everything is in whole pixels"""

    def skin(a, c, z, k, _x, _w):
        if k in ("side", "back"):
            return None
        x = math.floor(-c)
        lit = k == "cut" and c > 0
        if k == "front":
            t = more(x, z) if more else None
            if t:
                return t
            for l, q in lamps:
                if z == q + 1 and l - 1 <= x <= l + 2:
                    return "o"
                if z in (q, q - 1) and x in (l, l + 1):
                    return "l" if z == q else "g"
        if z < 1:
            return "x"
        if z < plinth:
            return "z" if lit else "y"
        if z == plinth and plinth:
            return "v" if lit else "w"
        if z == top - 1:
            return "z" if lit else "y"
        if band and band <= z < band + 2:
            return ("2" if z == band + 1 else "3") if not lit else ("1" if z == band + 1 else "2")
        if k != "front":
            return None
        for l, b, w, h in windows:
            if l - 1 <= x <= l + w and b - 1 <= z <= b + h:
                if z == b - 1:
                    return "W"
                return (
                    "x"
                    if x in (l - 1, l + w) or z == b + h or (w > 12 and x - l == w // 2)
                    else "c" if (x + z) % 9 in (0, 1, 2, 5) else "C"
                )
        for l, b, w, h in vents:
            if l - 1 <= x <= l + w and b - 1 <= z <= b + h:
                return "y" if x in (l - 1, l + w) or z in (b - 1, b + h) else "x" if (z - b) % 2 == 0 else "z"
        if x in seams:
            return "y"
        if x - 1 in seams:
            return "w"
        if bolts and (x - 3 in seams or x + 2 in seams) and z in (plinth + 3, (band or top) - 3):
            return "w"
        return None

    return skin


def portal(s, name, a, shut=0, roof=3, own=1, stripes=True):
    """a gate in a frame that stands out from the wall. shut: with its door in it, or else a hole that the game looks through"""
    mid, w, h = DOORS[name] if isinstance(name, str) else name

    def skin(aa, c, z, k, _x, _w):
        if k != "front":
            return "x" if z < 1 else "y" if z == h + 6 else None
        x = math.floor(-c) - mid
        q = x if x >= 0 else -x - 1
        if q < w and z < h:
            if not shut:
                return "Q"
            return "o" if z == 0 or q >= w - 1 else ["x", "z", "w", "w", "z"][(h - z) % 5]
        if q < w + 1 and z < h + 1:
            return "o"
        if stripes and h + 1 <= z < h + 6:
            return hazard(q, z)
        if z < 1:
            return "x"
        if q == w + 2 and z in (5, h - 6):
            return "w"  # the bolts of its hinges
        return None

    e = w + 5
    t = h + (7 if stripes else 3)
    s.slice(0, t, across(a, a + 6, mid - e, mid + e, cut=3), "steel", own=own, rim=False, skin=skin)
    s.slice(t, t + roof, across(a - 6, a + 6, mid - e, mid + e, cut=3, to=(roof, 0, roof)), "team", own=own)


def drum(s, a, x, cols, z=9, r=4):
    standing(s, a, -x, z, z, r, cols=cols, rings=[(1.2, "x")], own=8)


def crate(s, a, x, w=8, h=6, own=9):
    """a wooden crate: a frame around two boards"""
    s.slice(
        0,
        h,
        across(a - w / 2, a + w / 2, x - w // 2, x + w // 2),
        "gold",
        own=own,
        rim=False,
        skin=lambda aa, c, z, k, _, _w: (lambda i: "K" if i in (0, w - 1) or z in (0, h - 1) or z == h // 2 else "k")(
            math.floor(-c) - (x - w // 2)
        ),
    )
    s.slice(
        h,
        h + 1,
        across(a - w / 2, a + w / 2, x - w // 2, x + w // 2),
        "gold",
        own=own,
        rim=False,
        skin=lambda *_: "l",
        top=lambda aa, c, _: "h" if (math.floor(aa) // 2) % 2 else "l",
    )


def stack(s, a, x, z0, z1, r=5):
    standing(s, a, -x, z1 - 6, z1 - 6 - z0, r, cols="Wvwzy", own=3)
    standing(s, a, -x, z1 - 4, 2, r, cols="43210")
    standing(s, a, -x, z1, 4, r, cols="Wvwzy", rings=[(r * 0.6, "x")])


def fan(s, a, x, z, r=8):
    standing(s, a, -x, z, 4, r, cols="Wvwzy", rings=[(r * 0.75, "x"), (r * 0.56, "z"), (1.5, "w")], own=2)


def box_on_roof(s, a, x, z, w=10, d=12, h=4):
    """an air conditioner: a low box with a grille on top"""
    s.slice(
        z,
        z + h,
        across(a - d / 2, a + d / 2, x - w // 2, x + w // 2),
        "steel",
        own=4,
        rim=True,
        skin=lambda aa, c, zz, k, _, _w: "y" if zz == z else None,
        top=lambda aa, c, _: (
            "y" if abs(math.floor(-c) + 0.5 - x) < w / 2 - 1 and math.floor(aa / 2) % 2 and abs(aa - a) < d / 2 - 1 else None
        ),
    )


# ---------------------------------------------------------------- the buildings
def factory(side=0, shut=False):
    s = Shape()
    mid = DOORS["factory"][0]
    s.slice(
        0,
        36,
        across(-40, 38, -46, 46, cut=5, back=5),
        "steel",
        rim=False,
        skin=dress(36, 8, 30, windows=[(23, 15, 15, 8)], vents=[(24, 3, 13, 3)], seams=(20, -36), lamps=[(29, 27), (-40, 27)]),
    )
    roof = lambda a, c, x: "2" if abs(c) > 26 and math.floor(abs(c) - 27) % 9 == 0 and abs(c) < 44 else None
    s.slice(36, 42, across(-40, 38, -46, 46, cut=5, back=5, to=(12, 3, 3)), "team", rim=False)
    s.slice(42, 44, across(-37, 26, -43, 43, cut=5, back=5, to=(4, 1, 1)), "team", top=roof)
    portal(s, "factory", 38, shut)
    for x in (-20, 4):
        fan(s, 0, x, 48)
    stack(s, -30, -34, 43, 62)
    stack(s, -30, -20, 43, 56)
    box_on_roof(s, 2, 28, 44)
    drum(s, 42, -42, "lgGGr", r=3.5)
    crate(s, 41, 27, 10, 8)
    crate(s, 42, 37, 8, 6)
    return paint(s, side, 144, 144, (72, 96))


def barracks(side=0, shut=False):
    """a round roofed hut. Its door is for people: they are 16 high"""
    s = Shape()
    A0, A1 = -46, 36
    M = 8
    P = [(0, 8, 23, 23), (8, 18, 23, 18), (18, 24, 18, 12), (24, 27, 12, 6)]
    P = [(z0, z1, [(1, 0, A1, A1), (-1, 0, -A0, -A0), (0, 1, p + M, q + M), (0, -1, p - M, q - M)]) for z0, z1, p, q in P]
    rib = lambda a, c, z, k, x, w: "3" if k == "side" and math.floor(a / 2) % 8 == 0 else None
    for z0, z1, q in P:
        s.slice(z0, z1, q, "team", rim=z1 == 27, skin=rib, top=lambda a, c, x: "2" if math.floor(a / 2) % 8 == 0 else None)
    W = lambda x, z: (
        lambda q: (
            ("W" if z == 9 else "x" if q in (12, 18) or z == 16 else "c" if (x + z) % 9 in (0, 1, 2, 5) else "C")
            if 9 <= z <= 16 and 12 <= q <= 18
            else "w" if q in (20,) and z in (6,) else None
        )
    )(x + M if x + M >= 0 else -x - M - 1)
    for z0, z1, p, q in [(0, 8, 21, 21), (8, 17, 21, 16.5), (17, 22, 16.5, 11.5), (22, 24, 11.5, 7.5)]:
        s.slice(
            z0,
            z1,
            [(1, 0, A1 + 2, A1 + 2), (-1, 0, -A1, -A1), (0, 1, p + M, q + M), (0, -1, p - M, q - M)],
            "steel",
            own=1,
            rim=False,
            skin=dress(99, 4, 0, more=W, bolts=False),
        )
    portal(s, "barracks", A1 + 2, shut, roof=2, stripes=False, own=4)
    standing(s, 30, -27, 48, 48, 1.5, cols="Wvwzy", own=5)
    crate(s, 38, 21, 8, 6)
    im = paint(s, side, 112, 128, (56, 88))
    if CUT is None:
        C = pal(side)
        p = im.load()
        for y, r in enumerate(
            (
                ".....oooooooo",
                "ooooo2222221o",
                "o3332222221.o".replace(".", "1"),
                "o3333322221oo".replace("oo", "1o"),
                "o3344333221.o".replace(".", "1"),
                "oooo33322221o",
                "...oooooooooo",
            )
        ):  # the flag: one wave in the cloth. It hangs over the roof, so that it stays above its own cells
            for x, t in enumerate(r):
                if t != ".":
                    p[71 + x, 56 + y] = C[t] + (255,)
    return im


def power(side=0, shut=False):
    s = Shape()
    sign = [
        ".oooooooooo.",
        "oggggggggggo",
        "ogggggooggGo",
        "oggggoogggGo",
        "ogggoooooGGo",
        "oggggggoogGo",
        "ogggggoogGGo",
        "ogggggogGGGo",
        "oGGGGGGGGGGo",
        ".oooooooooo.",
    ]

    def more(x, z):
        i, j = x + 6, 19 - z
        return sign[j][i] if 0 <= i < 12 and 0 <= j < 10 and sign[j][i] != "." else None

    s.slice(
        0,
        26,
        across(-42, 44, -30, 30, cut=5, back=5),
        "steel",
        rim=False,
        skin=dress(26, 6, 21, vents=[(-23, 10, 12, 7), (11, 10, 12, 7)], more=more),
    )
    s.slice(
        26,
        30,
        across(-42, 40, -30, 30, cut=5, back=5, to=(8, 2, 2)),
        "team",
        own=0,
        top=lambda a, c, x: "2" if abs(c) < 1 and a > 14 else None,
    )
    for x in (-14, 14):  # two cooling towers, narrower at the waist
        standing(s, -8, -x, 40, 12, 13, cols="Wvwzy", own=2)
        standing(s, -8, -x, 56, 16, 11, cols="Wvwzy", own=0)
        standing(s, -8, -x, 60, 4, 12, cols="43210", rings=[(9, "o"), (8, "x")], own=2)
    return paint(s, side, 112, 144, (56, 96))


def refinery(side=0, shut=False):
    """the harvester drives in on the left, and what it brings is kept in the tanks on the right"""
    s = Shape()
    mid = DOORS["refinery"][0]
    s.slice(0, 34, across(-42, 38, -47, -1, cut=5, back=5), "steel", rim=False, skin=dress(34, 8, 28))
    s.slice(34, 40, across(-42, 38, -47, -1, cut=5, back=5, to=(12, 3, 3)), "team", rim=False)
    s.slice(
        40, 42, across(-39, 26, -44, -4, cut=5, back=5, to=(4, 1, 1)), "team", top=lambda a, c, x: "2" if math.floor(-c) % 12 == 0 else None
    )
    portal(s, "refinery", 38, shut)
    fan(s, 0, -32, 46)
    stack(s, -28, -12, 41, 60)
    for a, x, z, own in ((-22, 18, 46, 2), (20, 33, 24, 5)):
        standing(s, a, -x, z - 8, z - 8, 14, cols="Wvwzy", own=own)
        standing(s, a, -x, z - 4, 4, 14, cols="43210")
        standing(s, a, -x, z, 4, 14, cols="Wvwzy")
        standing(s, a, -x, z + 4, 4, 11, cols="lgGGr", rings=[(4, "r")], own=own + 1)
    lying(s, "-c", 28, -6, 14, 30, 2.5, cols="Wvwz", own=9)
    drum(s, 40, 9, "lgGGr", r=3.5)
    drum(s, 42, 17, "lgGGr", z=7, r=3.5)
    return paint(s, side, 144, 144, (72, 96))


def yard(side=0, shut=True):
    """where a base begins: a hall, a house with windows all around to see everything, and a crane"""
    s = Shape()
    X = -20
    s.slice(
        0,
        26,
        across(-46, 36, -46, 44, cut=5, back=5),
        "steel",
        rim=False,
        skin=dress(26, 7, 21, windows=[(16, 10, 14, 7)], vents=[], seams=(6, 34), lamps=[(9, 17), (38, 17)]),
    )
    s.slice(
        26,
        32,
        across(-46, 36, -46, 44, cut=5, back=5, to=(6, 3, 3)),
        "team",
        top=lambda a, c, x: "2" if math.floor(-c) % 12 == 0 and -40 < -c < 40 else None,
    )
    portal(s, (X, 15, 18), 36, 1)
    cabin = lambda a, c, z, k, x, w: "win" if 40 <= z < 47 and k != "back" else "y" if z == 32 else "3" if z == 36 else None
    s.slice(32, 49, across(-36, 4, -38, -2, cut=5, back=5), "steel", own=3, rim=False, skin=cabin)
    s.slice(49, 53, across(-36, 4, -38, -2, cut=5, back=5, to=(4, 2, 2)), "team", own=3)
    box_on_roof(s, -16, -20, 53, 10, 10, 3)
    lattice = lambda a, c, z, k, _, _w: (
        lambda i: "G" if i in (0, 7) or z % 8 == 0 else "r" if (z + i) % 8 == 0 or (z - i) % 8 == 0 else "x"
    )(math.floor(-c) - 8)
    s.slice(32, 72, across(-20, -10, 8, 16), "gold", own=6, rim=False, skin=lattice)
    s.slice(66, 72, across(-22, -8, 0, 8), "steel", own=8, rim=False)
    s.slice(
        72,
        76,
        across(-20, -10, 0, 44),
        "gold",
        own=7,
        rim=False,
        skin=lambda a, c, z, k, _, _w: "r" if z == 72 else "x" if (math.floor(-c) + z) % 6 == 0 else "G",
    )
    s.slice(76, 77, across(-20, -10, 0, 44), "gold", own=7)
    if CUT is None:
        s.slice(58, 72, across(-16, -14, 36, 37), "dark", own=0, rim=False)
        s.slice(
            50,
            58,
            across(-20, -10, 31, 42),
            "gold",
            own=9,
            rim=False,
            skin=lambda a, c, z, k, _, _w: "K" if math.floor(-c) in (31, 41) or z in (50, 57, 54) else "k",
        )
    crate(s, 42, 24, 8, 6)
    crate(s, 41, 34, 10, 8)
    return paint(s, side, 144, 160, (72, 112))


BIG = dict(yard=yard, power=power, refinery=refinery, barracks=barracks, factory=factory)


def foot(side=0):
    """what the gun stands on: a low round slab with a step"""
    b = Shape()
    b.slice(
        0,
        6,
        box(-16, 16, -16, 16, cut=9, back=9),
        "steel",
        rim=False,
        skin=lambda a, c, z, k, x, w: "x" if z < 1 else "y" if z == 5 else "3" if z == 3 and k == "front" and abs(c) < 6 else None,
    )
    b.slice(6, 8, box(-16, 16, -16, 16, cut=9, back=9, to=(2, 2, 2, 2)), "steel")
    return paint(b, side, 112, 112, (56, 78))


def gun(d, side=0):
    """the turret on it, like the tank's but with two barrels"""
    t = draft.Shape()
    t.slice(8, 15, box(-13, 11, -11, 11, cut=6, back=6), "team", own=1, rim=False)
    t.slice(15, 19, box(-13, 11, -11, 11, cut=6, back=6, to=(4, 4, 4, 4)), "team", own=1)
    upright(t, -3, 0, 21, 2, 4, own=6)
    A, C = norm(d)
    G = []
    for q in (-5, 5):
        spec = dict(parts=[(9, 20, 2, "Wvwz"), (20, 24, 3, "vwwz")], cap=[(None, "W"), (1.8, "o")], seam=None)
        r = tubes(spec, d, side, 12)
        l = Image.new("RGBA", r.size)
        l.paste(r, (int(rnd(q * C[0])), int(rnd(q * C[1]))))
        G.append((q * C[1], l))
    G = [l for _, l in sorted(G, key=lambda g: g[0])]
    T = draft.draw(t, d, side, shadow=False)
    im = Image.new("RGBA", T.size)
    for l in (G + [T] if A[1] < -1e-6 else [T] + G):
        im.alpha_composite(l)
    return im


def tower(d=None, side=0, kind="rifle", shot=0):
    """a guard tower, twice as high as the one who stands in it. Without a direction nobody is there yet"""
    import soldiers

    def body(front):
        s = Shape()

        def ladder(x, z):
            q = x if x >= 0 else -x - 1
            return ("v" if q == 3 else "w" if z % 4 == 1 else "x") if q < 4 and z < 28 else "w" if q == 5 and z in (5, 14, 23) else None

        s.slice(0, 28, across(-8, 8, -8, 8, cut=2, back=2), "steel", rim=False, skin=dress(28, 0, 0, more=ladder))
        s.slice(
            28,
            31,
            across(-13, 13, -12, 12, cut=3, back=3),
            "steel",
            own=1,
            rim=False,
            skin=lambda a, c, z, k, x, w: "y" if z == 28 else None,
            top=lambda *_: "z",
        )
        L = [across(-13, -9, -12, 12), across(-9, 9, -12, -9), across(-9, 9, 9, 12)] if not front else [across(9, 13, -12, 12, cut=2)]
        for q in L:
            s.slice(31, 34, q, "steel", own=2, rim=False, skin=lambda a, c, z, k, x, w: "3" if z == 32 and k == "front" else None)
            s.slice(34, 35, q, "team", own=2, top=lambda *_: "1")
        return s

    im = paint(body(False), side, 64, 96, (32, 76))
    both = paint(body(True), side, 64, 96, (32, 76))
    y = 76 - 31
    lip = both.crop((0, y, 64, 96))
    if d:
        man = soldiers.soldier(kind, d, 0, side, "aim", shot=shot)
        p = man.load()
        for v in range(24):
            for u in range(24):
                if p[u, v][3] != 255:
                    p[u, v] = (0, 0, 0, 0)
        im.alpha_composite(man, (32 - 12, 76 - 31 - 19))
    im.alpha_composite(lip, (0, y))
    return im


# ---------------------------------------------------------------- pads, and buildings that go up or are hit
def pad():
    """nine cells: the corners, the edges and the middle of the ground that a building stands on. Slabs, one for each cell"""
    im = Image.new("RGBA", (48, 48))
    C = pal(0)
    L, M_, D = C["s"], C["S"], C["n"]
    lit = (240, 190, 146)
    for y in range(48):
        for x in range(48):
            i, j = min(x, 47 - x), min(y, 47 - y)
            if i + j < 2:
                continue
            c = L
            if x % 16 == 15 or y % 16 == 15:
                c = M_  # the joints between the slabs lie on the grid
            elif x % 16 == 0 or y % 16 == 0:
                c = lit
            if y >= 46 or y == 45 and i < 2:
                c = D
            elif i == 0 or j == 0 or i + j == 2:
                c = M_
            im.putpixel((x, y), c + (255,))
    return im


def rising(name, part, side=0):
    """a building that is a third or two thirds up, with a scaffold in front of it"""
    global CUT
    top = {"yard": 44, "power": 40, "refinery": 36, "barracks": 26, "factory": 40}[name]
    CUT = [3, round(top * 0.36), round(top * 0.72)][part]
    try:
        im = BIG[name](side, True)
    finally:
        CUT = None
    C = pal(side)
    p = im.load()
    w, h = SIZE[name]
    ox, oy = im.width // 2, {"yard": 112, "barracks": 88}.get(name, 96)
    x0, x1 = ox - w * 8 + 3, ox + w * 8 - 4
    y1 = oy + h * 8 - 2
    up = [10, round(top * 0.36) + 8, round(top * 0.72) + 8][part]

    def line(x, y, c):
        if 0 <= x < im.width and 0 <= y < im.height:
            p[x, y] = C[c] + (255,)

    def pole(x, b, t):
        for y in range(b - t, b + 1):
            for q, c in ((-1, "o"), (0, "l"), (1, "K"), (2, "o")):
                line(x + q, y, c)
        for q in (0, 1):
            line(x + q, b - t - 1, "o")
            line(x + q, b + 1, "o")

    def plank(a, b, y):
        for x in range(a, b + 1):
            line(x, y - 1, "o")
            line(x, y, "l" if (x - a) % 12 else "K")
            line(x, y + 1, "k" if (x - a) % 12 else "K")
            line(x, y + 2, "o")

    n = 4 if w == 6 else 3
    X = [x0 + round((x1 - x0 - 1) * i / (n - 1)) for i in range(n)]
    if part:
        for k in range(12, up - 4, 14):
            plank(x0 - 1, x1 + 1, y1 - k)
    for x in X:
        pole(x, y1, up)
    return im


HOLES = [
    ["..ooooo...", "oo4zxxxoo.", "o3xxxxxxxo", "oxxoxxxoxo", "oxoo3xoo1o", ".oo.ooo.oo"],
    [".oooo...", "o4xxxoo.", "oxxxxxxo", "oxxoxx1o", ".oo.ooo."],
    ["..oo..", "ooxxo.", "oxxxxo", ".oxxo.", "..oo.."],
]
CRACK = ["o.....", ".oo...", "..o...", "..ooo.", "....o.", "....oo"]
HITS = dict(
    yard=[(0, 14, -12), (1, -34, -39), (2, 34, 16), (1, 33, -4), (3, 8, 8)],
    power=[(0, -26, -12), (1, 8, -14), (2, 20, 10), (3, -20, 2), (2, -19, -34)],
    refinery=[(0, -26, -30), (1, -42, -12), (2, 34, 6), (2, 14, -24), (3, 24, 2)],
    barracks=[(0, -16, -22), (1, -2, -8), (2, -26, -2), (3, 10, 14)],
    factory=[(0, -12, -38), (1, 32, -16), (1, -42, -22), (2, 14, -10), (3, 36, 2)],
)


def hurt(name, side=0):
    """the same building once it is badly hit: holes with torn edges, cracks, and soot around them"""
    im = BIG[name](side)
    C = pal(side)
    p = im.load()
    ox, oy = im.width // 2, {"yard": 112, "barracks": 88}.get(name, 96)
    for k, x, y in HITS[name]:
        art = CRACK if k == 3 else HOLES[k]
        w = max(map(len, art))
        if k != 3:
            for v in range(-3, len(art) + 3):  # soot: a ring of the wall's own colours, one step darker
                for u in range(-3, w + 3):
                    a, b = ox + x + u, oy + y + v
                    e = ((u - w / 2 + 0.5) / (w / 2 + 2.5)) ** 2 + ((v - len(art) / 2 + 0.5) / (len(art) / 2 + 2.5)) ** 2
                    if e <= 1 and p[a, b][3] == 255 and p[a, b][:3] != C["o"]:
                        p[a, b] = tuple(int(q * 0.72 + r * 0.28) for q, r in zip(p[a, b][:3], C["x"])) + (255,)
        for v, r in enumerate(art):
            for u, t in enumerate(r):
                if t != "." and p[ox + x + u, oy + y + v][3] == 255:
                    p[ox + x + u, oy + y + v] = C[t] + (255,)
    return im


def shutter():
    """the door of the factory, which slides up behind the frame"""
    _, w, h = DOORS["factory"]
    im = Image.new("RGBA", (2 * w, h))
    C = pal(0)
    for y in range(h):
        for x in range(2 * w):
            im.putpixel(
                (x, y),
                C[
                    (
                        "o"
                        if y == h - 1 or x in (0, 2 * w - 1)
                        else "G" if y >= h - 4 and (x // 4) % 2 else "x" if y >= h - 4 else ["x", "z", "w", "w", "z"][y % 5]
                    )
                ]
                + (255,),
            )
    return im


OY = {"yard": 112, "barracks": 88}  # where the middle of the ground is from the top of its picture


def on_pad(name, im):
    """a building on its slabs"""
    n, m = SIZE[name]
    P = pad()
    o = Image.new("RGBA", im.size)
    x0, y0 = im.width // 2 - n * 8, OY.get(name, 96) - m * 8
    for j in range(m):
        for i in range(n):
            a = 0 if i == 0 else 2 if i == n - 1 else 1
            b = 0 if j == 0 else 2 if j == m - 1 else 1
            o.alpha_composite(P.crop((a * 16, b * 16, a * 16 + 16, b * 16 + 16)), (x0 + i * 16, y0 + j * 16))
    o.alpha_composite(im)
    return o


if __name__ == "__main__":
    o = Image.new("RGBA", (5 * 116, 5 * 124), (99, 199, 77, 255))
    for k, n in enumerate(BIG):
        for r, im in enumerate([rising(n, 0), rising(n, 1), rising(n, 2), BIG[n](0, True), hurt(n)]):
            c = on_pad(n, im)
            y = OY.get(n, 96) + 27
            o.alpha_composite(c.crop((c.width // 2 - 58, max(0, y - 122), c.width // 2 + 58, y)), (k * 116, r * 124 + 1))
    o.resize((o.width * 3, o.height * 3), 0).convert("RGB").save(sys.argv[1] if len(sys.argv) > 1 else "buildings.png")
