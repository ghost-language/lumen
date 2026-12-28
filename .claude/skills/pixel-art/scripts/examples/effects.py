"""What moves and is gone again: fire, smoke, dust, shots, ore and scorch marks. Made of round puffs with three shades and the
same light from the upper left as everything else, and never blurred or see-through (but for what lies on the ground)."""

import math, os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from PIL import Image
from palette import pal

C = pal(0)
C.update(P=(255, 244, 190), R=(158, 40, 53), F=(228, 59, 68), u=(218, 226, 236))
INK = C["o"] + (255,)
RAMP = dict(
    white="PPg",
    yellow="Pgg",
    gold="PgG",
    orange="gGr",
    red="GrR",
    dark="zyx",
    smoke="vwz",
    pale="uvw",
    dust=[(240, 205, 160), (228, 166, 114), (184, 117, 82)],
)


def puff(im, x, y, r, ramp, line=None):
    """one ball: light above on the left, its own colour, and shade below on the right"""
    L, M, D = [C[q] if isinstance(q, str) else q for q in RAMP[ramp]]
    p = im.load()
    R = r + 1 if line else r
    for v in range(int(y - R) - 1, int(y + R) + 2):
        for u in range(int(x - R) - 1, int(x + R) + 2):
            if not (0 <= u < im.width and 0 <= v < im.height):
                continue
            dx, dy = u + 0.5 - x, v + 0.5 - y
            q = math.hypot(dx, dy)
            if q <= r:
                t = (dx * 0.6 + dy * 0.8) / r
                p[u, v] = (L if t < -0.3 and q < r * 0.93 else D if t > 0.42 else M) + (255,)
            elif line and q <= R and p[u, v][3] == 0:
                p[u, v] = line + (255,)


def rim(im, c):
    """an outline around all of it together, so that puffs that touch become one cloud"""
    p = im.load()
    w, h = im.size
    on = {(x, y) for y in range(h) for x in range(w) if p[x, y][3]}
    for x, y in on:
        for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if (x + a, y + b) not in on and 0 <= x + a < w and 0 <= y + b < h:
                p[x + a, y + b] = c + (255,)
    return im


# where the puffs of a blast go: the direction, how far, how large. Set by hand so that no two sit on top of each other
SPOTS = [
    (-90, 0.95, 1.0),
    (-28, 0.9, 0.85),
    (-150, 0.92, 0.9),
    (28, 0.8, 0.75),
    (155, 0.82, 0.8),
    (90, 0.55, 0.8),
    (-60, 0.35, 0.95),
    (-125, 0.4, 1.0),
]


def cloud(n, mid, out, size, ramps, rise=0, line=None):
    im = Image.new("RGBA", (n, n))
    x0, y0 = mid
    for k, (a, far, big) in sorted(enumerate(SPOTS), key=lambda q: math.sin(math.radians(q[1][0])) * q[1][1]):
        r = size * big
        ramp = ramps[k % len(ramps)]
        if r >= 0.9 and ramp:
            puff(
                im,
                round(x0 + math.cos(math.radians(a)) * out * far),
                round(y0 - rise + math.sin(math.radians(a)) * out * far * 0.72),
                r,
                ramp,
            )
    return rim(im, line) if line else im


def sparks(im, mid, far, c, n=8, turn=0, long=2):
    p = im.load()
    for k in range(n):
        a = math.tau * (k + turn) / n
        for q in range(long):
            x, y = round(mid[0] + math.cos(a) * (far + q) - 0.5), round(mid[1] + math.sin(a) * (far + q) * 0.75 - 0.5)
            if 0 <= x < im.width and 0 <= y < im.height:
                p[x, y] = C[c] + (255,)
    return im


def blast(f):
    """a tank blows up: a flash, a ball of fire, and smoke that rises. 56x56, on the ground at (28,40)"""
    m = (28, 38)
    fire = (116, 35, 45)
    ink = C["o"]
    if f == 0:
        im = Image.new("RGBA", (56, 56))
        puff(im, 28, 34, 8, "white")
        return sparks(rim(im, C["G"]), (28, 34), 11, "g", 8, 0, 3)
    if f == 1:
        im = cloud(56, m, 9, 8, ["yellow", "white"], 4, C["r"])
        puff(im, 28, 33, 6, "white")
        return sparks(im, (28, 34), 20, "g", 8, 0.5, 3)
    if f == 2:
        im = cloud(56, m, 14, 8.5, ["orange", "gold", "orange", "gold"], 6, fire)
        puff(im, 27, 34, 6.5, "yellow")
        return sparks(im, (28, 34), 25, "G", 8, 0, 2)
    if f == 3:
        im = cloud(56, m, 16, 8, ["red", "orange", "dark", "orange"], 8, fire)
        puff(im, 28, 34, 5, "gold")
        return im
    if f == 4:
        im = cloud(56, m, 17, 7.5, ["dark", "red", "dark", "smoke"], 11, ink)
        puff(im, 30, 35, 3.5, "orange")
        return im
    if f == 5:
        return cloud(56, m, 18, 6.5, ["smoke", "dark", "smoke", "smoke"], 14, ink)
    if f == 6:
        return cloud(56, m, 19, 4.6, ["smoke"], 17, ink)
    return cloud(56, m, 20, 2.6, ["pale"], 19, C["z"])


def pop(f):
    """a shell hits. 28x28, middle at (14,16)"""
    if f == 0:
        im = Image.new("RGBA", (28, 28))
        puff(im, 14, 15, 4, "white")
        return sparks(rim(im, C["G"]), (14, 15), 6, "g", 8, 0, 2)
    if f == 1:
        im = cloud(28, (14, 16), 6, 4.2, ["gold", "orange"], 1, C["r"])
        puff(im, 14, 14, 3, "white")
        return sparks(im, (14, 15), 11, "g", 8, 0.5, 2)
    if f == 2:
        return cloud(28, (14, 16), 7.5, 3.8, ["red", "orange", "dark", "orange"], 3, (116, 35, 45))
    if f == 3:
        return cloud(28, (14, 16), 8, 3.2, ["smoke", "dark"], 5, C["o"])
    return cloud(28, (14, 16), 8.5, 1.7, ["pale"], 6, C["z"])


FLAMES = [
    """
.....r......
....rGr.....
....rGGr....
..r.rGGGr...
.rGrGGgGGr..
.rGGGggGGr..
rGGGgggGGGr.
rGGggPggGGr.
rGGgPPPgGGr.
.rGgPPPgGr..
..rGgPgGr...
...rrrrr....""",
    """
......r.....
.....rGr....
....rGGr.r..
....rGGrrGr.
..rrGGGGGGr.
.rGGGgggGGr.
.rGGggggGGr.
rGGggPggGGr.
rGGgPPPgGGr.
.rGgPPPgGr..
..rGgPgGr...
...rrrrr....""",
    """
....r.......
...rGr......
...rGGr..r..
....rGGrrGr.
.r.rGGGGGGr.
rGrGGggGGGr.
rGGGgggGGr..
rGGgggggGGr.
rGGgPPPgGGr.
.rGgPPPgGr..
..rGgPgGr...
...rrrrr....""",
    """
.....r......
..r.rGr.....
.rGrrGGr....
.rGGrGGr....
.rGGGGGGr...
..rGggGGGr..
.rGGgggGGGr.
rGGggPggGGr.
rGGgPPPgGGr.
.rGgPPPgGr..
..rGgPgGr...
...rrrrr....""",
]


def art(rows):
    rows = rows.strip("\n").split("\n")
    im = Image.new("RGBA", (max(map(len, rows)), len(rows)))
    for y, r in enumerate(rows):
        for x, c in enumerate(r):
            if c != ".":
                im.putpixel((x, y), C[c] + (255,))
    return im


def flame(f):
    return art(FLAMES[f])


def smoke(f):
    """dark where it begins and pale where it ends. 16x16"""
    im = Image.new("RGBA", (16, 16))
    [
        puff(im, *q)
        for q in [
            [(8, 9, 2.6, "dark")],
            [(7, 9, 3.6, "dark"), (11, 7, 2.6, "dark")],
            [(5, 9, 3.2, "smoke"), (10, 7, 3.6, "smoke")],
            [(4, 9, 2.0, "pale"), (11, 6, 2.4, "pale")],
        ][f]
    ]
    return rim(im, C["o"] if f < 2 else C["z"])


def dust(f):
    im = Image.new("RGBA", (12, 12))
    [
        puff(im, *q)
        for q in [
            [(6, 8, 1.6, "dust")],
            [(5, 8, 2.4, "dust"), (8, 7, 1.8, "dust")],
            [(4, 7, 1.9, "dust"), (8, 6, 2.1, "dust")],
            [(3, 6, 1.2, "dust"), (9, 5, 1.2, "dust")],
        ][f]
    ]
    return im


def rod(a, parts, line=True, n=16):
    """something long that flies: parts are (from, to, half as thick, colours from its upper edge down). Pixels are taken along one
    straight line, so that it is as thick at every angle"""
    im = Image.new("RGBA", (n, n))
    p = im.load()
    ca, sa = math.cos(a), math.sin(a)
    m = n / 2
    steep = abs(sa) > abs(ca)
    for q0, q1, r, cols in parts:
        k = max(abs(ca), abs(sa))
        lo, hi = round(q0 * k), round(q1 * k)
        s = 1 if (sa if steep else ca) > 0 else -1
        for i in range(lo, hi):
            j = i * (ca / sa if steep else sa / ca) * 1
            for w in range(-r, r):
                along = i * s if s > 0 else -i - 1
                u, v = (m + j * s + w, m + along) if steep else (m + along, m + j * s + w)
                u, v = math.floor(u + 1e-6), math.floor(v + 1e-6)
                if 0 <= u < n and 0 <= v < n:
                    p[u, v] = C[cols[min(len(cols) - 1, (w + r) * len(cols) // (2 * r))]] + (255,)
    return rim(im, C["o"]) if line else im


TURNS = 16


def missile(d):
    a = d * math.tau / TURNS
    im = rod(a, [(-4, 3, 1, "Wv"), (3, 5, 1, "rr")])
    t = rod(a, [(-8, -5, 1, "gG")], False)
    t.alpha_composite(im)
    return t


def tracer(d):
    a = d * math.tau / TURNS
    im = Image.new("RGBA", (16, 16))
    p = im.load()
    ca, sa = math.cos(a), math.sin(a)
    k = max(abs(ca), abs(sa))
    for i in range(-4, 4):
        p[7 + round(i * ca / k), 7 + round(i * sa / k)] = (C["P"] if i > 1 else C["g"] if i > -2 else C["G"]) + (255,)
    return im


def shell():
    return art(".ooo.\noPggo\noggGo\noGGro\n.ooo.")


def flash(f):
    return [
        art("""
.....g.....
...........
....gPg....
...gPPPg...
g..PPPPP..g
...gPPPg...
....gPg....
...........
.....g....."""),
        art("""
.....G.....
.....g.....
..g.gPg.g..
...gPPPg...
GggPPPPPggG
...gPPPg...
..g.gPg.g..
.....g.....
.....G....."""),
        art("""
...........
..G.....G..
.....g.....
....gPg....
...gPgPg...
....gPg....
.....g.....
..G.....G..
..........."""),
    ][f]


# crystals: pointed, with a light face on the left and a dark one on the right, that grow out of one spot
HEAPS = [
    """
......oo..
.....oPGo.
.oo..oPGo.
oPGo.oPGro
oPGrooPGro
.oPGroPGro
.oPGrogGro
..oooooooo""",
    """
....oo....
...oPGo...
...oPGo.o.
..oPPGrooo
..oPPGroGo
..oPgGoPGo
..oggGogro
...oooooo.""",
    """
.....oo........
....oPGo.......
....oPGo...oo..
...oPPGGo.oPGo.
...oPPGGooPGro.
.oooPgGGooPGro.
oPGoPgGGoPGro..
oPGoPgGroPGro..
.oPGogGroPGro..
.oggGgGrogGro..
..ooooooooooo..""",
    """
........oo.....
.......oPGo....
..oo...oPGo....
.oPGo.oPPGGo...
.oPGrooPPGGo...
.oPGrooPgGGooo.
..oPGroPgGGoPGo
..oPGroPgGroPGo
..oPGroggGoPGo.
..oggGogGroGro.
...ooooooooooo.""",
    """
.......oo.........
......oPGo........
..oo..oPGo...oo...
.oPGo.oPGo..oPGo..
.oPGooPPGGo.oPGro.
.oPGroPPGGooPGro..
..oPGoPgGGooPGro..
..oPGoPgGGoPGro.oo
oo.oPGoPgGGoPGooPo
oPooPGoPgGroPGoPGo
oPGoggoggGroGroPGo
.oPGogGogGrogroGo.
.ogGrgGrGGrgrogro.
..oooooooooooooo..""",
    """
..........oo......
.........oPGo.....
....oo...oPGo.....
...oPGo..oPGGo.oo.
...oPGo.oPPGGooPGo
..oPPGGooPPGGooPGo
..oPPGGooPgGGoPGro
o.oPgGGooPgGroPGro
PooPgGGrogGGroGro.
PGooPgGroggGrogro.
oPGoggGroggGoGroPo
.oGrogGrogGrogroGo
.ogrogGrGGrogrogro
..oooooooooooooo..""",
]


def ore(n):
    """crystals of gold: two, three, and a heap of five, each in two ways, so that a field of them doesn't look like a pattern"""
    o = Image.new("RGBA", (20, 20))
    p = o.load()
    m = art(HEAPS[n])
    o.alpha_composite(m, ((20 - m.width) // 2, 19 - m.height))
    on = {(x, y) for y in range(20) for x in range(20) if p[x, y][3] == 255}
    for x, y in on:
        if y + 1 < 20 and (x, y + 1) not in on:
            p[x, y + 1] = C["o"] + (80,)
    return o


def scorch(n):
    """what a blast leaves: a burnt middle, a ring that is only singed, and short rays. Three flat tones, no speckles"""
    im = Image.new("RGBA", (40, 24))
    p = im.load()
    for y in range(24):
        for x in range(40):
            dx, dy = x + 0.5 - 20, (y + 0.5 - 12) * 1.8
            q = math.hypot(dx, dy)
            a = math.atan2(dy, dx)
            e = 1 + 0.16 * math.cos(7 * a + n * 1.3) + 0.07 * math.cos(3 * a + n * 2)
            v = 150 if q < 8 * e else 95 if q < 12 * e else 45 if q < 16 * e else 0
            if v:
                p[x, y] = (42, 28, 44, v)
    return im


if __name__ == "__main__":
    G = (99, 199, 77, 255)
    o = Image.new("RGBA", (8 * 56, 56 + 28 + 24 + 20 + 20 + 24), G)
    for f in range(8):
        o.alpha_composite(blast(f), (f * 56, 0))
    for f in range(5):
        o.alpha_composite(pop(f), (f * 30, 56))
    for f in range(4):
        o.alpha_composite(flame(f), (160 + f * 16, 64))
        o.alpha_composite(smoke(f), (230 + f * 18, 64))
        o.alpha_composite(dust(f), (310 + f * 14, 66))
    for f in range(3):
        o.alpha_composite(flash(f), (375 + f * 16, 66))
    for d in range(16):
        o.alpha_composite(missile(d), (d * 20, 88))
        o.alpha_composite(tracer(d), (d * 20, 108))
    o.alpha_composite(shell(), (340, 92))
    for n in range(6):
        o.alpha_composite(ore(n), (n * 22, 128))
    for n in range(10):
        o.alpha_composite(ore(4 + (n // 5 + n % 5) % 2), (230 + n % 5 * 16, 122 + n // 5 * 16))
    for n in range(2):
        o.alpha_composite(scorch(n), (140 + n * 44, 130))
    o.resize((o.width * 4, o.height * 4), 0).convert("RGB").save(sys.argv[1] if len(sys.argv) > 1 else "effects.png")
