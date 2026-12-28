"""The parts that vehicles are made of, and how a vehicle is put together from them.

A vehicle is a function that answers a `Shape`, written in numbers: `a` is along its length, `c` across it, and `z` up. The middle
of the ground under it is 0,0,0. `vehicle()` gives it a name, and then `whole(name, heading)` draws it. A heading is a number from
0 to 15 around the compass, and `EIGHT` has the ones that are clean: 0 right, 2 down right, 4 down, and so on.

examples/vehicles.py has a tank, a buggy and a harvester that are made with this."""

import importlib.util, os, sys
from draft import *
from draft import every, grid, on_rod
import draft
from rounds import disc, rod, post

EIGHT = range(0, 16, 2)  # the headings that are drawn: 0, 45, 90 ... degrees on the ground
NAMES = ["right", "down-right", "down", "down-left", "left", "up-left", "up", "up-right"]


# ---------------------------------------------------------------- patterns: drawn once, and used everywhere
def round_(axis, *rings):
    f = lambda d: disc(d, axis, rings)
    f.rings = rings
    return f


WHEEL = round_("c", (4.5, "o"), (3.7, "vwz"), (2.3, "zy"), (0.7, "o"))  # a dark ring, a light disc, a dark dot
LAMP = round_("a", (2.6, "o"), (1.5, "lGG"))  # the smallest circle that still has a ring
SPARE = round_("a", (4, "o"), (3, "zyy"), (2, "vwz"))
GRILLE = [
    "zxzzxz|zxzzxz|zxzzxz",
    "xzx..|xzxzx|xzxzx|...zx",
    "xz..|xzxz|xzxz|..xz",
    "x..|xz.|xzx|.zx|..x",
]  # straight on, and then turned further and further


# ---------------------------------------------------------------- parts
def lying(s, axis, a, c, z, L, r, parts=None, cols="Wvwz", V=0.8660254, own=False, **kw):
    """a cylinder that lies: along the length ('a', '-a') or across ('c', '-c'), L long, with the radius r.
    parts: (from, to, radius, colors from lit to unlit), for one that changes its thickness. cap: the rings on the end that faces us"""
    parts = parts or [(0, L, r, cols)]
    s.geo.append((s.cur, "rod", axis, a, c, z, parts, V, kw.get("cap", ())))
    s.round((a, c, z), lambda d: rod(d, axis, parts, V=V, **kw), on_rod(axis, a, c, z, L, r, V), own)


def standing(s, a, c, z, h, r, cols="43210", rings=(), own=False):
    """a cylinder that stands: its top is at z, and it is h high"""
    s.geo.append((s.cur, "post", a, c, z - h, z, r, cols))
    s.round((a, c, z), lambda d: post(r, h, cols, rings), lambda d, X, Y: z + 0.5, own)


def lid(s, a, z, r=6, h=3, name="hatch"):
    """a closed hatch: a plain round lid with a bright rim. A groove in it would be half a pixel wide"""
    s.on(name)
    standing(s, a, 0, z + h, h, r, own=6)


def lamp(s, a, c, z, name="headlights"):
    """a headlight that stands out from the front, so that it is seen past a corner, too"""
    s.on(name)
    lying(s, "a", a - 2, c, z, 3, 2.6, cols="4321", cap=[(None, "o"), (1.7, "lGG")], both=True, own=7)


def exhaust(s, a, c, z, name="exhausts"):
    """a pipe that looks out at the back"""
    s.on(name)
    lying(s, "a", a, c, z, 3, 2, cols="vwz", cap=[(None, "wz"), (1.4, "o")], both=True, own=5)


def colors_of(art, n):
    """one color for each ring, for the model"""
    R = getattr(art, "rings", None)
    return "".join(c[len(c) // 2] for _, c in R)[:n].ljust(n, "z") if R else "z" * n


def spot(s, name, a, c, z, wall, rings, art=None, on=None, **kw):
    """a flat round thing on a wall ('side', 'front' or 'back'). rings: its radii, for the blueprint"""
    s.on(name)
    s.geo.append((name, "disc", a, c, z, wall, rings, colors_of(art, len(rings))))
    s.decal(a, c, z, art, wall, on=on, **kw)


def flat(s, name, a, c, z, wall, w, h, art, on=None, **kw):
    """a flat four-sided thing on a wall, w long and h high. Digits as art are a number, which steps along the wall"""
    s.on(name)
    s.geo.append((name, "flat", a, c, z, wall, w, h, art[0] if isinstance(art, list) else art))
    s.decal(a, c, z, art, wall, on=on, **kw)


def belts(s, L, c1, m, n):
    """a pair of tracks one module wide, from -L to L, with their outside at c1. n wheels one module apart, and m is the step of the belt, 0 to 3"""
    tick = lambda a, c, z, k, x, w: (
        "z" if z < 1 and (x + m) // 2 % 2 else "z" if k in ("front", "back", "cut") and (z + m) // 2 % 2 else "x" if k == "side" else None
    )
    ids = []
    for q in (-1, 1):
        c = (c1 - M, c1) if q > 0 else (-c1, -c1 + M)
        s.on("track")
        for z0, z1, p, r in ((0, 3, L - 3, L), (3, 6, L, L), (6, 9, L, L - 3)):
            s.slice(z0, z1, [(1, 0, p, r), (-1, 0, p, r), (0, 1, c[1], c[1]), (0, -1, -c[0], -c[0])], "dark", skin=tick, rim=False)
            ids.append(len(s.p) - 1)
        s.on("road wheels")
        s.geo += [
            ("road wheels", "disc", (i - (n - 1) / 2) * M, q * c1, 4.5, "side", (4.5, 3.7, 2.3, 0.7), colors_of(WHEEL, 4)) for i in range(n)
        ]
        for i in range(n):
            s.decal((lambda i, q: lambda d, v: every(d, n, q * c1, 4.5)[i])(i, q), q * c1, 4.5, WHEEL, "side", on=ids)


def tires(s, at, c0, c1, r, m=0, rim=4, name="tires"):
    """wheels with tires on both sides, at each place along the length, from c0 to c1 across"""
    s.on(name)
    for a in at:
        for q in (-1, 1):
            lying(
                s,
                "c" if q > 0 else "-c",
                a,
                q * c0,
                r,
                c1 - c0,
                r,
                cols="yxx",
                V=1,
                tread=m,
                cap=[(None, "x"), (rim, "vwz"), (0.7, "o")],
                both=True,
                own=4,
            )


def last(s, n=1):
    """the numbers of the last n slices: what a decal may lie on"""
    return {len(s.p) - 1 - i for i in range(n)}


# ---------------------------------------------------------------- vehicles
KINDS = {}
GUNS = {}
MOUNT = {}


def vehicle(name, hull, turret=None, gun=None, height=0, mount=0, guns=("barrel", "muzzle")):
    """makes a vehicle known. hull: a function of the step of its wheels, 0 to 3. turret: a function without a parameter, or None.
    gun: its tubes, as for `lying`, at this height. mount: where on the hull the turret turns. guns: what its tubes are called"""
    KINDS[name] = (hull, turret, gun, height, None)
    MOUNT[name] = mount
    GUNS[name] = guns


def tubes(spec, d, side, z, names=None, called=()):
    """a gun alone: tubes along the length, which start in the middle of what they turn on"""
    if d % 16 == 12:
        spec = dict(spec, seam=None)  # from behind only the top of the muzzle shows: no line across it
    A, _ = norm(d)
    a = spec["parts"][0][0]
    O = draft.O
    X, Y = O[0] + int(rnd(a * A[0]) if abs(A[0]) > 1e-6 else 0), math.floor(O[1] + a * A[1] - z + 0.5)
    if names is not None:
        n = len(spec["parts"])
        mark = dict(spec, parts=[(p, q, r, "01"[i] * 4) for i, (p, q, r, _) in enumerate(spec["parts"])])
        mark["cap"] = [(None, "01"[n - 1] * 4)]
        names.update({(x + X, y + Y): called[int(t)] for (x, y), t in rod(d, "a", **mark).items() if t in "01"})
    return finish({(x + X, y + Y): t for (x, y), t in rod(d, "a", **spec).items()}, side, False)


def hull(kind, d, side=0, m=0, names=None):
    return draw(KINDS[kind][0](m), d, side, names=names)


def over(im, layer, names, part):
    """lays one picture on another, and its parts on the other's parts"""
    im.alpha_composite(layer)
    if names is None:
        return
    p = layer.load()
    for y in range(layer.height):
        for x in range(layer.width):
            if p[x, y][3] == 255:
                names[x, y] = part.get((x, y), "line")


def top(kind, d, side=0, names=None):
    """the turret with its gun, in the middle of a picture of its own, with its shadow on the hull"""
    _, T, spec, z, _ = KINDS[kind]
    sh = T()
    a, b_ = ({}, {}) if names is not None else (None, None)
    t = draw(sh, d, side, shadow=False, names=a)
    A, C = norm(d)
    im = Image.new("RGBA", t.size)
    b = t.load()
    for y in range(t.height - 2):
        for x in range(t.width):
            if b[x, y][3] and not b[x, y + 1][3]:
                for k in (1, 2):
                    im.putpixel((x, y + k), (24, 20, 37, 110))
    L = [(t, a)] + ([(tubes(spec, d, side, z, b_, GUNS[kind]), b_)] if spec else [])
    for l, n in (L[::-1] if A[1] < -1e-6 else L):
        over(im, l, names, n)
    return im


def whole(kind, d, dt=0, side=0, m=0, names=None):
    """the vehicle with its turret on it. dt: how far the turret is turned against the hull. names: a map that gets the part each pixel belongs to"""
    im = hull(kind, d, side, m, names)
    if KINDS[kind][1]:
        A, _ = norm(d)
        part = None if names is None else {}
        t = top(kind, (d + dt) % 16, side, part)
        x, y = [int(rnd(MOUNT[kind] * q)) if abs(q) > 1e-6 else 0 for q in A]
        o = Image.new("RGBA", im.size)
        o.paste(t, (x, y))
        over(im, o, names, {(p + x, q + y): n for (p, q), n in (part or {}).items()})
    return im


def planes(kind, d, side=0):
    """step 3 alone: one flat shade for each plane, before anything is drawn on it"""
    im = draw(KINDS[kind][0](0), d, side, flat=True)
    if KINDS[kind][1]:
        t = draw(KINDS[kind][1](), d, side, shadow=False, flat=True)
        A, _ = norm(d)
        o = Image.new("RGBA", im.size)
        o.paste(t, tuple(int(rnd(MOUNT[kind] * q)) for q in A))
        im.alpha_composite(o)
    return im


def export(kind, path, side=0, ms=80, base=(48, 32)):
    """writes a `.sprite` as the vehicles of examples/70_rts have it: `drive right` and so on with the four steps of the wheels, and
    `turret right` and so on if it has one. All frames are as small as they can be, with the middle of the ground at one place.
    base: how wide and high the ground under it is, for the slice that the game stands it on. Answers that place in the frame"""
    from sprite import write

    A = {f"drive {NAMES[d // 2]}": [(hull(kind, d, side, m), ms) for m in range(4)] for d in EIGHT}
    if KINDS[kind][1]:
        A |= {f"turret {NAMES[d // 2]}": [(top(kind, d, side), 100)] for d in EIGHT}
    B = [im.getbbox() for a in A.values() for im, _ in a]
    x, y = O
    half = max(x - min(b[0] for b in B), max(b[2] for b in B) - x) + 1
    y0, y1 = min(b[1] for b in B) - 1, max(b[3] for b in B) + 1
    A = {n: [(im.crop((x - half, y0, x + half, y1)), t) for im, t in a] for n, a in A.items()}
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    write(path, A, [("base", half - base[0] // 2, y - y0 - base[1] // 2, *base)])
    return half, y - y0


def load(path):
    """runs a file with drawings, so that what it makes known is known here"""
    path = os.path.abspath(path)
    sys.path.insert(0, os.path.dirname(path))
    spec = importlib.util.spec_from_file_location(os.path.splitext(os.path.basename(path))[0], path)
    m = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = m
    spec.loader.exec_module(m)
    return m
