"""Draws the plan of a vehicle, from the side, the front, the top and the back, and holds its sprite against that plan.

    python3 blueprint.py my_vehicles.py folder           # all vehicles in the file
    python3 blueprint.py my_vehicles.py folder tank      # only this one

blueprint_tank.png   the exact solids on squared paper: one square is one pixel. Look at this before drawing any detail
parts_tank.png       the exact outline of each part over the pixels, and the parts in a color each"""

import math, os, sys
import parts
from solids import solids, hull2, camera
from draft import O, norm
from PIL import Image, ImageDraw, ImageFont
import functools


@functools.lru_cache(None)
def f(n):
    return ImageFont.load_default(n * 2)


PAPER = (19, 45, 92)
GRID = (27, 57, 110)
GRID2 = (37, 72, 132)
LINE = (214, 230, 255)
DIM = (140, 180, 236)
GOLD = (255, 206, 92)
TINTS = [
    (74, 144, 226),
    (86, 196, 240),
    (255, 158, 84),
    (150, 232, 176),
    (255, 214, 92),
    (224, 120, 120),
    (200, 170, 236),
    (170, 182, 204),
    (255, 236, 120),
    (110, 122, 150),
    (150, 240, 240),
    (232, 236, 244),
]
COL = {"track": (96, 110, 140), "tires": (110, 122, 150)}


def tint(names):
    """a color of its own for each part"""
    for n in names:
        if n not in COL:
            COL[n] = TINTS[(len(COL) - 2) % len(TINTS)]


VIEWS = {
    "side": (lambda q: (q[0], -q[2]), lambda q: q[1], (0, 1, 0)),
    "front": (lambda q: (-q[1], -q[2]), lambda q: q[0], (1, 0, 0)),
    "back": (lambda q: (q[1], -q[2]), lambda q: -q[0], (-1, 0, 0)),
    "top": (lambda q: (q[0], q[1]), lambda q: q[2], (0, 0, 1)),
}


def mix(c, t, k):
    return tuple(int(a * k + b * (1 - k)) for a, b in zip(c, t))


def view(D, S, name, ox, oy, s, label):
    P, depth, n0 = VIEWS[name]
    at = lambda q: (ox + P(q)[0] * s, oy + P(q)[1] * s)
    L = []
    box = {}
    for i, (n, pts, fc, *_) in enumerate(S):
        if fc in ("side", "front", "back"):
            if name == "side" and fc in ("front", "back"):  # seen on edge: a thick line on the wall it is on
                e = [at(q) for q in pts]
                L.append((98, i, n, [min(e, key=lambda q: q[1]), max(e, key=lambda q: q[1])], "edge"))
                continue
            if {"side": ("side",), "front": ("front",), "back": ("back",)}[fc] != (name,):
                continue
            if fc == "side" and pts[0][1] < 0:
                continue
            L.append((99 if n == "windshield" else max(map(depth, pts)) + 0.5, i, n, hull2([at(q) for q in pts]), True))
            continue
        if fc == "cut":
            if name == "front" or name == "side" and pts[0][1] > 0:
                L.append((97, i, n, [at(q) for q in pts], True))
            continue
        if fc is None:
            L.append((max(map(depth, pts)), i, n, hull2([at(q) for q in pts]), True))
            continue
        seen = [f_ for m, f_ in fc if sum(a * b for a, b in zip(m, n0)) > 1e-9]
        for f_ in seen:
            L.append((max(map(depth, f_)) - 0.01 * (max(map(depth, f_)) - min(map(depth, f_))), i, n, [at(q) for q in f_], False))
        L.append((max(map(depth, pts)) - 0.001, i, n, hull2([at(q) for q in pts]), None))
    for z, i, n, poly, k in sorted(L, key=lambda q: (q[0], q[1])):
        c = COL[n]
        if k == "edge":
            D.line(poly, fill=LINE, width=16)
            D.line(poly, fill=c, width=10)
        elif len(poly) < 3:
            continue
        if k == "edge":
            pass
        elif k is None:
            D.line(poly + poly[:1], fill=LINE, width=4, joint="curve")
        else:
            D.polygon(poly, fill=mix(c, PAPER, 0.62))
            D.line(poly + poly[:1], fill=LINE if k else mix(LINE, PAPER, 0.6), width=3 if k else 2, joint="curve")
        X = [p[0] for p in poly]
        Y = [p[1] for p in poly]
        b = box.get(n, (9e9, 9e9, -9e9, -9e9))
        box[n] = (min(b[0], *X), min(b[1], *Y), max(b[2], *X), max(b[3], *Y))
    y = max(b[3] for b in box.values()) + (64 if name in ("side", "front") else 26)
    D.text((ox - D.textlength(label, font=f(15)) / 2, y), label, font=f(15), fill=GOLD)
    return box


def dim(D, x0, y0, x1, y1, t):
    D.line((x0, y0, x1, y1), fill=DIM, width=2)
    up = x0 == x1
    for x, y in ((x0, y0), (x1, y1)):
        D.line((x - 8, y, x + 8, y) if up else (x, y - 8, x, y + 8), fill=DIM, width=2)
    w = D.textlength(t, font=f(11))
    X, Y = (x0 + 16, (y0 + y1) / 2 - 14) if up else ((x0 + x1) / 2 - w / 2, y0 + 8)
    D.text((X, Y), t, font=f(11), fill=DIM)


def dash(D, x0, y0, x1, y1):
    n = int(math.hypot(x1 - x0, y1 - y0) / 22)
    for i in range(n):
        a, b = i / n, (i + 0.6) / n
        D.line((x0 + (x1 - x0) * a, y0 + (y1 - y0) * a, x0 + (x1 - x0) * b, y0 + (y1 - y0) * b), fill=GOLD, width=2)


def call(D, box, names, x, right, top, step, order=False):
    """names in a column, with a line to each part"""
    names = [n for n in names if n in box]
    mid = lambda n: ((box[n][0] + box[n][2]) / 2, (box[n][1] + box[n][3]) / 2)
    for i, n in enumerate(sorted(names, key=lambda n: mid(n)[0] if order else mid(n)[1])):
        y = top + i * step
        w = D.textlength(n, font=f(13))
        D.text((x if right else x - w, y), n, font=f(13), fill=mix(COL[n], (255, 255, 255), 0.75))
        X, Y = mid(n)
        if n == "cab" and right:
            X, Y = box[n][2] - 60, box[n][3] - 40
        elif n in ("hull", "track", "cab", "bin", "body", "turret"):
            X = box[n][2] - 14 if right else box[n][0] + 14
        if n in ("headlights", "exhausts", "road wheels", "tires"):  # one of several: point at one, not between them
            X = (
                box[n][2] - (8 if box[n][2] - box[n][0] < 40 else 30 if n != "tires" else 120)
                if right
                else box[n][0] + (40 if n != "tires" else 120)
            )
        x0 = x - 10 if right else x + 10
        D.line((x0, y + 18, x0 + (-30 if right else 30), y + 18), fill=DIM, width=2)
        D.line((x0 + (-30 if right else 30), y + 18, X, Y), fill=DIM, width=2)
        D.ellipse((X - 5, Y - 5, X + 5, Y + 5), fill=LINE)


def paper(w, h, u):
    im = Image.new("RGB", (w, h), PAPER)
    D = ImageDraw.Draw(im)
    for x in range(0, w, u):
        D.line((x, 0, x, h), fill=GRID2 if x // u % 5 == 0 else GRID)
    for y in range(0, h, u):
        D.line((0, y, w, y), fill=GRID2 if y // u % 5 == 0 else GRID)
    return im, D


def blueprint(kind, to):
    S = solids(kind)
    tint(n for n, *_ in S)
    big = lambda i: max(abs(q[i]) for _, p, *_ in S for q in p)
    u = int(min(20, 620 / big(0), 700 / big(2), 360 / big(1)))
    im, D = paper(2500, 2020, u)
    D.text((60, 36), f"{kind.capitalize()} blueprint", font=f(26), fill=LINE)
    D.text(
        (60, 104),
        "One square is one pixel of the sprite. Dashed lines are center lines: what is on one has to sit on it exactly.",
        font=f(13),
        fill=DIM,
    )
    V = [("side", 900, 900, "Side"), ("front", 1940, 900, "Front"), ("top", 900, 1560, "Top"), ("back", 1940, 1900, "Back")]
    B = {}
    for n, x, y, t in V:
        B[n] = view(D, S, n, x, y, u, t)
    z = max(q[2] for _, p, *_ in S for q in p)
    allx = [q[0] for _, p, *_ in S for q in p]
    c = max(abs(q[1]) for _, p, *_ in S for q in p)
    dash(D, 900, 900 - (z + 3) * u, 900, 910)
    dash(D, 900, 1560 - (c + 2) * u, 900, 1560 + (c + 1) * u)
    dash(D, 1940, 900 - (z + 3) * u, 1940, 910)
    dash(D, 1940, 1900 - (z + 3) * u, 1940, 1910)
    dash(D, 900 + (min(allx) - 3) * u, 1560, 900 + (max(allx) + 3) * u, 1560)
    a0, a1 = min(allx), max(allx)
    dim(D, 900 + a0 * u, 925, 900 + a1 * u, 925, f"{a1-a0:g} long")
    dim(D, 1940 - c * u, 925, 1940 + c * u, 925, f"{2*c:g} wide")
    dim(D, 1940 + c * u + 60, 900, 1940 + c * u + 60, 900 - z * u, f"{z:g} high")
    side = B["side"]
    mid = lambda n: (side[n][0] + side[n][2]) / 2
    right = [n for n in side if mid(n) > 930]
    left = [n for n in side if n not in right]
    for n in ("track", "hull", "turret", "body", "ore", "bin", "road wheels", "tires"):
        if n in right:
            right.remove(n)
            left.append(n)
    call(D, side, left, 240, False, 250, 62)
    call(D, side, right, 1360, True, 190, 56, True)
    call(D, B["front"], [n for n in B["front"] if n not in side], 2330, True, 240, 56)
    call(D, B["back"], [n for n in B["back"] if n not in side and n not in B["front"]], 2330, True, 1240, 56)
    im.save(os.path.join(to, f"blueprint_{kind}.png"))


def against(kind, to):
    """above: the sprite with the exact outline of each part over it. Below: each part in one colour of its own"""
    S = solids(kind)
    tint(n for n, *_ in S)
    q = 10
    C = 76
    HD = [(0, "Side"), (2, "Down right"), (4, "Front"), (10, "Up left"), (12, "Back")]
    o = Image.new("RGB", (C * 5 * q // 2, 1000), (26, 31, 46))
    q = q // 2
    D = ImageDraw.Draw(o)
    D.text((30, 20), "Every sprite against the blueprint", font=f(19), fill=(236, 240, 248))
    D.text(
        (30, 74),
        "Above: the exact outline of each part over the pixels. Below: the parts alone, one color each.",
        font=f(12),
        fill=(178, 190, 212),
    )
    X0, Y0 = O[0] - C // 2, O[1] - 60
    shown = []
    for i, (d, t) in enumerate(HD):
        N = {}
        im = parts.whole(kind, d, names=N)
        tint(sorted(set(N.values()) - {"line"}))  # glass is a part of the picture, but not of the plan
        im = im.crop((X0, Y0, X0 + C, Y0 + C))
        im = im.resize((C * q, C * q), 0)
        x, y = i * C * q, 110
        o.paste(im, (x, y), im)
        cam = camera(d)
        at = lambda p: (x + (cam(p)[0] - X0) * q, y + (cam(p)[1] - Y0) * q)
        G = {}
        for n, pts, fc, *_ in S:
            if fc in ("side", "front", "back"):
                A, Cc = norm(d)
                v = {"side": Cc[1] * (1 if pts[0][1] > 0 else -1), "front": A[1], "back": -A[1]}[fc]
                if v < 0.1:
                    continue
                key = (n, len(G))
            else:
                m = sum(q[1] for q in pts) / len(pts)
                key = (n, 0 if abs(m) < 1 else m > 0, round(sum(q[0] for q in pts) / len(pts)) if n == "tires" else 0)
            G.setdefault(key, []).extend(pts)
        for (n, *_), pts in G.items():
            P = hull2([cam(p) for p in pts])
            inside = lambda a, b: all(
                (P[k][0] - P[k - 1][0]) * (b - P[k - 1][1]) - (P[k][1] - P[k - 1][1]) * (a - P[k - 1][0]) >= 0 for k in range(len(P))
            )
            if len(P) < 3 or sum(inside(a + 0.5, b + 0.5) for (a, b), t_ in N.items() if t_ == n) < 6:
                continue  # not seen from here
            P = [(x + (a - X0) * q, y + (b - Y0) * q) for a, b in P]
            D.line(P + P[:1], fill=COL[n], width=2)
        y = 480
        for (a, b), n in N.items():
            p, r = a - X0, b - Y0
            if 0 <= p < C and 0 <= r < C:
                D.rectangle((x + p * q, y + r * q, x + p * q + q - 1, y + r * q + q - 1), fill=COL[n] if n != "line" else (12, 14, 22))
                if n != "line" and n not in shown:
                    shown.append(n)
        D.text((x + C * q / 2 - D.textlength(t, font=f(13)) / 2, 870), t, font=f(13), fill=GOLD)
    names = list(dict.fromkeys([n for n, *_ in S] + shown))
    x = 30
    for n in names:
        D.rectangle((x, 935, x + 22, 957), fill=COL[n])
        D.text((x + 30, 930), n, font=f(11), fill=(236, 240, 248))
        x += 48 + int(D.textlength(n, font=f(11)))
    o.save(os.path.join(to, f"parts_{kind}.png"))


if __name__ == "__main__":
    to = sys.argv[2] if len(sys.argv) > 2 else "."
    os.makedirs(to, exist_ok=True)
    parts.load(sys.argv[1])
    for k in sys.argv[3:] or parts.KINDS:
        blueprint(k, to)
        against(k, to)
