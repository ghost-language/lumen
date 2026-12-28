"""The template and the drafting tool. Nothing here is placed by eye.

Camera     looks down 30 degrees: the ground is half as deep as it is wide.
Headings   0, 26.57, 45, 63.43, 90 and so on: the ones whose edges run exactly 1:4, 1:2 and 1:1.
Module     9 units. Along the four kinds of edge it is 9,0  8,2  6,3  4,4 pixels, so repeated parts keep one rhythm.
Planes     a shape is a stack of slices between flat planes. In each heading every plane moves to the nearest
           place (at most half a pixel) where its edge starts on a whole pixel. Parallel edges then step together.
Light      is fixed to the world, above and to the left, and not to the vehicle."""

import contextlib, math, numpy as np
from palette import pal
from PIL import Image

M = 9
K = 0.5
r2 = math.sqrt(0.5)
r5 = math.sqrt(0.2)
RING = [(1, 0), (2 * r5, r5), (r2, r2), (r5, 2 * r5), (0, 1)]
RING += [(-x, y) for x, y in RING[3::-1]]
RING += [(-x, -y) for x, y in RING[1:-1]]


def norm(d):
    x, y = RING[d % 16]
    p, q = RING[(d + 4) % 16]
    return (x, y * K), (p, q * K)


def heading(d):
    x, y = RING[d % 16]
    return math.degrees(math.atan2(y, x)) % 360


STEP = [(9, 0), (8, 2), (6, 3), (4, 4), (0, 4.5)]  # one module along an edge


def step(d):  # the module along the length of something that heads for d
    d %= 16
    sx, sy = [(1, 1), (-1, 1), (-1, -1), (1, -1)][d // 4]
    k = d % 4
    if d // 4 in (1, 3):
        k = 4 - k
    x, y = STEP[k]
    return x * sx, y * sy


STEP_X = lambda d: abs(step(d)[0])  # how many pixels wide a module is along that wall
rnd = lambda v: math.copysign(math.floor(abs(v) + 0.5), v)


def snap(d, n, D):
    """the nearest offset of a plane whose edge meets the pixel grid"""
    A, C = norm(d)
    e = (-n[1], n[0])
    E = (e[0] * A[0] + e[1] * C[0], e[0] * A[1] + e[1] * C[1])
    q = n[0] ** 2 + n[1] ** 2

    def at(D):
        a, c = n[0] * D / q, n[1] * D / q
        x, y = a * A[0] + c * C[0], a * A[1] + c * C[1]
        return x if abs(E[0]) < 1e-9 else y - x * E[1] / E[0]

    b = at(D)
    g = at(D + 1) - b
    return D + (rnd(b) - b) / g


CLEAN = [
    math.atan2(y, x) for x, y in ((1, 0), (4, 1), (2, 1), (1, 1), (1, 2), (0, 1), (-1, 2), (-1, 1), (-2, 1), (-4, 1))
]  # the slopes that a line of pixels can hold: every step is as long


def screen(d, a, c):
    A, C = norm(d)
    return a * A[0] + c * C[0], a * A[1] + c * C[1]


def ground(d, x, y):
    A, C = norm(d)
    t = A[0] * C[1] - A[1] * C[0]
    return (x * C[1] - y * C[0]) / t, (A[0] * y - A[1] * x) / t


def off_clean(x, y):
    """how far the end of a line is from the nearest slope that is clean"""
    n = math.hypot(x, y)
    return 0 if n < 1.5 else min(abs(n * math.sin(math.atan2(y, x) - t)) for t in CLEAN)


def corners(P):
    """the corners of a slice at one height. P: (normal along, normal across, offset), in the order around it"""
    out = []
    for (a, b, p), (e, f, q) in zip(P, P[1:] + P[:1]):
        t = a * f - b * e
        out.append(((p * f - b * q) / t, (a * q - p * e) / t) if abs(t) > 1e-9 else None)
    return out


def fit(d, parts):
    """every plane of a shape for one heading. A corner is cut along the nearest clean slope, through the middle of where it was cut;
    where two leaning plates meet, the upper edges move by up to a pixel and a half until that edge is clean, too"""
    if RING[d % 16][0] < -1e-9:  # the left headings are the right ones turned over
        turned = [(z0, z1, [(na, -nc, p, q) for na, nc, p, q in planes], b) for z0, z1, planes, b in parts]
        return [[(na, -nc, p, q) for na, nc, p, q in F] for F in fit((8 - d) % 16, turned)]
    done = {}
    out = []
    for z0, z1, planes, body in parts:
        order = sorted(range(len(planes)), key=lambda i: math.atan2(planes[i][1], planes[i][0]))
        N = []
        D = [[], []]
        for i in order:
            na, nc, p, q = planes[i]
            N.append((na, nc))
            D[0].append(p)
            D[1].append(q)
        real = [corners([(a, b, o) for (a, b), o in zip(N, D[k])]) for k in (0, 1)]
        new = []
        F = [[], []]
        for i, (na, nc) in enumerate(N):
            if na and nc:
                x, y = screen(d, -nc, na)
                t = math.atan2(y, x)
                s = min((c + k * math.pi for c in CLEAN for k in (-1, 0, 1)), key=lambda c: abs(c - t))
                e = ground(d, math.cos(s), math.sin(s))
                m = (e[1], -e[0])
                w = math.hypot(*m)
                m = (m[0] / w, m[1] / w)
                if m[0] * na + m[1] * nc < 0:
                    m = (-m[0], -m[1])
            else:
                m = (na, nc)
            new.append(m)
            for k in (0, 1):
                u, v = real[k][i - 1], real[k][i]
                if m == (na, nc) or not u or not v:
                    o = D[k][i] * (math.hypot(*m) / math.hypot(na, nc) if m != (na, nc) else 1)
                else:
                    o = m[0] * (u[0] + v[0]) / 2 + m[1] * (u[1] + v[1]) / 2
                key = (na, nc, round(D[k][i], 3), z1 if k else z0)
                F[k].append(done[key] if k == 0 and key in done else snap(d, m, o))
        if body and any(abs(p - q) > 0.01 for p, q in zip(*D)):  # leaning plates: look at the edges between them
            low = corners([(*m, o) for m, o in zip(new, F[0])])
            unit = []
            for m, o in zip(new, F[1]):
                A = snap(d, m, o + 1e-3)
                g = next((abs(snap(d, m, o + k * 0.25) - A) for k in range(1, 12) if abs(snap(d, m, o + k * 0.25) - A) > 1e-6), 1)
                unit.append(g)
            faces = lambda m: screen(d, *m)[1] > -0.05  # only edges beside a plate that we see

            def cost(T):
                top = corners([(*m, o) for m, o in zip(new, T)])
                c = 0
                for i, (u, v) in enumerate(zip(low, top)):
                    if not u or not v:
                        c += 9
                        continue
                    if faces(new[i]) or faces(new[(i + 1) % len(new)]):
                        x, y = screen(d, v[0] - u[0], v[1] - u[1])
                        c += off_clean(x, y - (z1 - z0))
                for i, m in enumerate(new):  # no side may turn around
                    u, v = top[i - 1], top[i]
                    if u and v and (v[0] - u[0]) * -m[1] + (v[1] - u[1]) * m[0] < -0.01:
                        c += 9
                return c + 0.25 * sum(abs(a - b) / g for a, b, g in zip(T, F[1], unit))

            T = list(F[1])
            best = cost(T)
            moved = True
            while moved:
                moved = False
                for i in range(len(T)):
                    for j in range(i, len(T)):
                        for a in (-1, 0, 1):
                            for b in (-1, 0, 1):
                                U = list(T)
                                U[i] += a * unit[i]
                                if j != i:
                                    U[j] += b * unit[j]
                                if any(abs(x - y) > 1.6 * g for x, y, g in zip(U, F[1], unit)):
                                    continue
                                k = cost(U)
                                if k < best - 1e-6:
                                    best, T, moved = k, U, True
            F[1] = T
        for (na, nc), q, o in zip(N, D[1], F[1]):
            done[(na, nc, round(q, 3), z1)] = o
        res = [None] * len(planes)
        for n, i in enumerate(order):
            res[i] = (*new[n], F[0][n], F[1][n])
        out.append(res)
    return out


import functools

_fit = functools.lru_cache(None)(lambda d, parts: fit(d, parts))
MAT = {
    "team": "43210",
    "steel": "Wvwzy",
    "dark": "zyyxx",
    "rubber": "zyyxx",
    "gold": "lgGGr",
    "ore": "lGGGr",
    "glass": "WccCC",
}  # edge, top, then walls from lit to unlit
LEANS = (1 / 3, 0.5, 1, 2, 3)  # how far a plate may lean for each pixel up


class Shape:
    def __init__(s):
        s.p = []
        s.dec = []
        s.solid = []
        s.name = {}
        s.cur = "?"
        s.lp = []
        s.ls = []
        s.ld = []
        s.geo = []

    def on(s, name):
        s.cur = name
        return s  # the part that everything after this belongs to

    def slice(s, z0, z1, planes, mat, skin=None, top=None, own=False, rim=True, name=None):
        """planes: (normal along, normal across, offset at z0, offset at z1)"""
        for na, nc, p, q in planes:
            if p != q:
                assert any(
                    abs(abs(p - q) / (z1 - z0) - k) < 1e-6 for k in LEANS
                ), f"a plate leans {abs(p-q)/(z1-z0):.2f} to 1, which is not in the template"
        s.lp.append(s.cur)
        s.geo.append((s.cur, "slice", z0, z1, planes, MAT[mat]))
        s.p.append((z0, z1, planes, mat, skin, top, own, rim))
        s.name[name] = len(s.p) - 1
        return s

    def round(s, pos, make, surface, own=False):
        """a round part: where it begins, a function that draws it for a heading, and one that knows how high it is at a place"""
        s.ls.append(s.cur)
        s.solid.append((pos, make, surface, own))
        return s

    def decal(s, a, c, z, art, wall, on=None, slant=False, vec=None):
        s.ld.append(s.cur)
        s.dec.append((a, c, z, art, wall, on, slant))
        return s


def box(a0, a1, c0, c1, cut=0, back=0, to=(0, 0, 0, 0), round_=1):
    """a block with its corners cut at 45 degrees. `to` is how far front, back and the two sides lean in towards the top, and round_ how much more the corners do"""
    f, b, l, r = to
    P = [(1, 0, a1, a1 - f), (-1, 0, -a0, -a0 - b), (0, 1, c1, c1 - r), (0, -1, -c0, -c0 - l)]
    if cut:
        P += [(1, 1, a1 + c1 - cut, a1 + c1 - cut - round_ * max(f, r)), (1, -1, a1 - c0 - cut, a1 - c0 - cut - round_ * max(f, l))]
    if back:
        P += [
            (-1, 1, -a0 + c1 - back, -a0 + c1 - back - round_ * max(b, r)),
            (-1, -1, -a0 - c0 - back, -a0 - c0 - back - round_ * max(b, l)),
        ]
    return P


DIGIT = [
    r.split("|")
    for r in (
        "WWW|W.W|W.W|W.W|WWW",
        ".W.|WW.|.W.|.W.|WWW",
        "WWW|..W|WWW|W..|WWW",
        "WWW|..W|WWW|..W|WWW",
        "W.W|W.W|WWW|..W|..W",
        "WWW|W..|WWW|..W|WWW",
        "WWW|W..|WWW|W.W|WWW",
        "WWW|..W|.W.|.W.|.W.",
        "WWW|W.W|WWW|W.W|WWW",
        "WWW|W.W|WWW|..W|WWW",
    )
]
W, H, O = 112, 112, (56, 78)  # the size of the picture, and where the middle of the ground is in it


@contextlib.contextmanager
def canvas(w, h, o):
    """draws on a picture of another size: `with canvas(144,144,(72,96)): im=draw(...)`"""
    global W, H, O
    keep = W, H, O
    W, H, O = w, h, o
    try:
        yield
    finally:
        W, H, O = keep


def cast(sh, d):
    """what is seen at each pixel: solved exactly, there is no sampling along the way"""
    A, C = norm(d)
    det = A[0] * C[1] - A[1] * C[0]
    xs = np.arange(W) + 0.5 - O[0]
    ys = np.arange(H) + 0.5 - O[1]
    X, Y = np.meshgrid(xs, ys)
    a0 = (X * C[1] - Y * C[0]) / det
    c0 = (A[0] * Y - A[1] * X) / det
    ga, gc = -C[0] / det, A[0] / det  # a = a0+ga*z, c = c0+gc*z
    best = np.full((H, W), -1.0)
    who = np.full((H, W), -1)
    face = np.full((H, W), -1)
    eps = 1e-6
    fitted = _fit(d % 16, tuple((q[0], q[1], tuple(q[2]), q[3] != "dark") for q in sh.p))
    for i, (z0, z1, _p, *_) in enumerate(sh.p):
        planes = fitted[i]
        lo = np.full((H, W), float(z0))
        hi = np.full((H, W), float(z1))
        f = np.full((H, W), -1)
        ok = np.ones((H, W), bool)
        for j, (na, nc, D0, D1) in enumerate(planes):
            m = (D1 - D0) / (z1 - z0)
            g = na * ga + nc * gc - m
            h = D0 - m * z0 - (na * a0 + nc * c0) - eps  # g*z <= h
            if abs(g) < 1e-9:
                ok &= h >= 0
                continue
            q = h / g
            if g > 0:
                t = q < hi
                hi = np.where(t, q, hi)
                f = np.where(t, j, f)
            else:
                lo = np.maximum(lo, q)
        see = ok & (hi > lo + 1e-9) & (hi > best + 1e-9)
        best = np.where(see, hi, best)
        who = np.where(see, i, who)
        face = np.where(see, f, face)
    return best, who, face, a0 + ga * best, c0 + gc * best


def shade(d, na, nc, lean):
    x, y = RING[d % 16]
    p, q = RING[(d + 4) % 16]
    n = math.hypot(na, nc)
    wx, wy = (na * x + nc * p) / n, (na * y + nc * q) / n
    t = -wx * 0.8 + wy * 0.6
    k = 2 if t > 0.95 else 3 if t > -0.3 else 4  # walls that look left are lit, those that look right are not
    return max(1, k - 1) if lean else k


def draw(sh, d, side=0, shadow=True, flat=False, names=None):
    z, who, face, a, c = cast(sh, d)
    A, C = norm(d)
    g = {}
    full = who >= 0
    near = sum(np.roll(full, k, ax).astype(int) for k, ax in ((1, 0), (-1, 0), (1, 1), (-1, 1)))
    who[full & (near < 2)] = -1
    drawn = {}
    for n, ((pa, pc, pz), make, surface, own) in enumerate([] if flat else sh.solid):
        X0 = pa * A[0] + pc * C[0]
        part = make(d)
        odd = d % 4 == 0 and min(q[0] for q in part) + max(q[0] for q in part) == 0  # its middle is the middle of a pixel
        X0 = O[0] + int(0 if abs(X0) < 1e-6 else math.floor(X0) if odd else rnd(X0))
        Y0 = math.floor(O[1] + pa * A[1] + pc * C[1] - pz + 0.5)
        for (x, y), t in part.items():
            x += X0
            y += Y0
            if not (0 <= x < W and 0 <= y < H):
                continue
            q = surface(d, x + 0.5 - O[0], y + 0.5 - O[1])
            if q > z[y, x] - 0.6:
                z[y, x] = q
                who[y, x] = 1000 + n
                face[y, x] = 0
                drawn[x, y] = t
    drawn = {q: t for q, t in drawn.items() if who[q[1], q[0]] >= 1000}
    see = lambda x, y: (who[y, x], face[y, x]) if 0 <= x < W and 0 <= y < H and who[y, x] >= 0 else None
    for y in range(H):
        for x in range(W):
            i = who[y, x]
            if i < 0:
                continue
            if i >= 1000:
                g[x, y] = drawn[x, y]
                continue
            z0, z1, planes, mat, skin, top, own, rim = sh.p[i]
            j = face[y, x]
            R = MAT[mat]
            if j < 0:
                t = R[1]
                s = top(a[y, x], c[y, x], x - O[0]) if top and not flat else None
                t = s or t
            else:
                na, nc, D0, D1 = planes[j]
                t = R[shade(d, na, nc, D0 - D1 > 0.01)]
                kind = "front" if na > 0 and nc == 0 else "back" if na < 0 and nc == 0 else "side" if na == 0 else "cut"
                u, w = (a[y, x] * A[0], STEP_X(d)) if kind == "side" else (c[y, x] * C[0], STEP_X(d + 4))
                s = skin(a[y, x], c[y, x], math.floor(z[y, x] + 1e-6), kind, math.floor(u + 1e-6), w) if skin and not flat else None
                t = s or t
            if t == "stripe":
                w = C[0] * 6
                t = (
                    ("G" if math.floor(c[y, x] * C[0] / rnd(abs(w))) % 2 else "x")
                    if abs(w) > 2
                    else ("G" if math.floor(c[y, x] * K / 3) % 2 else "x")
                )
                if t == "G" and j < 0:
                    t = "g"
            g[x, y] = t
    if names is not None:
        for x, y in g:
            names[x, y] = "windshield" if g[x, y] == "win" else sh.ls[who[y, x] - 1000] if who[y, x] >= 1000 else sh.lp[who[y, x]]
    win = {q for q, t in g.items() if t == "win"}
    for x, y in win:
        front = (
            (1 if A[0] > 0 else -1, 0) if A[1] < 0.1 else None
        )  # from the side, the front edge of the glass is the outline itself where nothing is in front of it
        edge = any((x + p, y + q) not in win and ((p, q) != front or (x + p, y + q) in g) for p, q in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        g[x, y] = "o" if edge else "c" if (x + y) % 9 in (0, 1, 2, 5) else "C"
    if not flat:
        e = {}
        for x, y in g:
            i, j = see(x, y)
            if i >= 1000:
                continue
            own = sh.p[i][6]
            for p, q in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = see(x + p, y + q)
                o_ = 0 if not n else sh.solid[n[0] - 1000][3] if n[0] >= 1000 else sh.p[n[0]][6]
                if n and n[0] != i and o_ and not own and o_ != own:
                    e[x, y] = "o"
            if (x, y) in e or not sh.p[i][7]:
                continue
            if (
                j >= 0
                and g[x, y] == MAT[sh.p[i][3]][shade(d, *sh.p[i][2][j][:2], sh.p[i][2][j][2] - sh.p[i][2][j][3] > 0.01)]
                and sh.p[i][3] == "team"
            ):
                me = shade(d, *sh.p[i][2][j][:2], False)
                for p in ((1, -1) if d % 4 else ()):  # an edge shines only where both walls are turned to us
                    n = see(x + p, y)
                    if n and n[1] >= 0 and n[0] == i and n[1] != j and shade(d, *sh.p[i][2][n[1]][:2], False) > me:
                        e[x, y] = MAT["team"][max(0, shade(d, *sh.p[i][2][j][:2], sh.p[i][2][j][2] - sh.p[i][2][j][3] > 0.01) - 1)]
            n = see(x, y + 1)
            if j < 0 and (n is None or n[0] == i and n[1] >= 0 or n[0] != i and z[y + 1, x] < z[y, x] - 2):
                e[x, y] = MAT[sh.p[i][3]][0]
        g.update(e)
    for part_, (ad, cd, zd, art, wall, on, slant) in ([] if flat else zip(sh.ld, sh.dec)):
        v = {"front": A, "back": (-A[0], -A[1]), "side": (C[0] * (1 if cd > 0 else -1), C[1] * (1 if cd > 0 else -1)), "top": (0, K)}[wall]
        if v[1] < 0.2:
            continue
        if callable(art):  # a round shape: its middle goes to the middle
            g2 = art(d)
            x, y = ad(d, v) if callable(ad) else (ad * A[0] + cd * C[0] + O[0], ad * A[1] + cd * C[1] - zd + O[1])
            xs_ = [q[0] for q in g2]
            ys_ = [q[1] for q in g2]
            x0 = math.floor(x - (max(xs_) + min(xs_) + 1) / 2 + 0.5)
            y0 = math.floor(y - (max(ys_) + min(ys_) + 1) / 2 + 0.5)
            for (p, q), ch in g2.items():
                s = see(x0 + p, y0 + q)
                if s and (on is None or s[0] in on):
                    g[x0 + p, y0 + q] = ch
                    if names is not None:
                        names[x0 + p, y0 + q] = part_
            continue
        i = on if on is not None else None
        rows = art[round(math.degrees(math.acos(min(1, v[1] / K))) / 25.0)] if isinstance(art, list) else art
        if not rows:
            continue
        if rows.isdigit():  # numbers stand upright, four pixels apart, and step along the wall
            if v[1] / K < 0.6:
                continue
            x, y = ad * A[0] + cd * C[0] + O[0], ad * A[1] + cd * C[1] - zd + O[1]
            s = round(-4 * v[0] * K / (v[1] / K))
            n = len(rows)
            x0 = math.floor(x - (4 * n - 1) / 2 + 0.5)
            y0 = math.floor(y - 2.5 - (n - 1) * s / 2 + 0.5)
            for q, ch in enumerate(rows):
                for j, r in enumerate(DIGIT[int(ch)]):
                    for p, b in enumerate(r):
                        if b != ".":
                            g[x0 + q * 4 + p, y0 + q * s + j] = "W"
                            if names is not None:
                                names[x0 + q * 4 + p, y0 + q * s + j] = part_
            continue
        rows = rows.split("|")
        if slant and v[0] > 0:
            rows = [r[::-1] for r in rows]
        if callable(ad):
            x, y = ad(d, v)
        else:
            x, y = ad * A[0] + cd * C[0] + O[0], ad * A[1] + cd * C[1] - zd + O[1]
        x0 = math.floor(x - len(rows[0]) / 2 + 0.5)
        y0 = math.floor(y - len(rows) / 2 + 0.5)
        for q, r in enumerate(rows):
            for p, ch in enumerate(r):
                s = see(x0 + p, y0 + q)
                if ch != "." and s and (i is None or s[0] in i):
                    g[x0 + p, y0 + q] = ch
                    if names is not None:
                        names[x0 + p, y0 + q] = part_
    return finish(g, side, shadow)


def finish(g, side, shadow=True):
    P = pal(side)
    im = Image.new("RGBA", (W, H))
    ring = {(x + p, y + q) for x, y in g for p, q in ((1, 0), (-1, 0), (0, 1), (0, -1)) if (x + p, y + q) not in g}
    for (x, y), t in list(g.items()) + [(q, "o") for q in ring]:
        if 0 <= x < W and 0 <= y < H:
            im.putpixel((x, y), P[t] + (255,))
    if shadow:
        full = set(g) | ring
        for x, y in full:
            for k in (1, 2):
                if (x, y + k) not in full and 0 <= x < W and 0 <= y + k < H:
                    im.putpixel((x, y + k), (24, 20, 37, 90))
    return im


def on_rod(axis, a, c, z, L, r, V):
    """how high the surface of a lying cylinder is at a place of the screen"""

    def f(d, X, Y):
        A, C = norm(d)
        det = A[0] * C[1] - A[1] * C[0]
        a0 = (X * C[1] - Y * C[0]) / det
        c0 = (A[0] * Y - A[1] * X) / det
        ga, gc = -C[0] / det, A[0] / det
        lo, hi = sorted((0, -L if axis[0] == "-" else L))
        u0, gu, um, w0, gw, wm = (c0, gc, c, a0, ga, a) if axis[-1] == "a" else (a0, ga, a, c0, gc, c)
        P = gu * gu + 1 / V / V
        Q = (u0 - um) * gu - z / V / V
        R = (u0 - um) ** 2 + z * z / V / V - r * r
        D = Q * Q - P * R
        t = (-Q + math.sqrt(max(0, D))) / P
        w = w0 + gw * t
        if abs(gw) > 1e-6:
            if w > wm + hi:
                t = (wm + hi - w0) / gw
            if w < wm + lo:
                t = (wm + lo - w0) / gw
        return t

    return f


def every(d, n, c, z, gap=1):
    """n places along the side, one module apart: the first is rounded, and the rest follow by whole steps"""
    A, C = norm(d)
    X, Y = step(d)
    X *= gap
    Y *= gap
    x = O[0] + c * C[0] - (n - 1) / 2 * X
    y = O[1] + c * C[1] - z - (n - 1) / 2 * Y
    x, y = math.floor(x + 0.5), math.floor(y + 0.5)
    return [(x + i * X, y + i * Y) for i in range(n)]


def grid(d, a, c, z, i, j):
    """a place on the ground grid around a,c: whole modules, so it keeps the same rhythm in every row"""
    A, C = norm(d)
    X, Y = step(d)
    U, V = step(d + 4)
    x = math.floor(O[0] + a * A[0] + c * C[0] + 0.5)
    y = math.floor(O[1] + a * A[1] + c * C[1] - z + 0.5)
    return x + rnd(i * X) + rnd(j * U), y + rnd(i * Y) + rnd(j * V)
