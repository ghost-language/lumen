"""Round shapes for the template. A circle has one size, and the camera decides what becomes of it:
on a wall     it gets narrower as the wall turns away, and slants along with the wall: exactly 1:4, 1:2 or 1:1
on the floor  it is half as deep as it is wide, in every heading the same
Of all the pixel circles within half a pixel of the exact one, `ellipse` takes the one whose steps grow and shrink evenly.
Every circle is the same upside down, and circles inside each other share their middle.
A cylinder is one circle moved along the steps of its axis, so its edges and its bands of light are straight lines of the template."""

import math, functools
from draft import RING, K, norm, step, rnd

LIGHT = (-0.52, 0.30, 0.80)  # from the upper left, and fixed to the world
VT = math.sqrt(0.75)  # a height as the camera sees it: with this a tube is as thick in every heading
import os, json, hashlib, inspect, tempfile


def kept(f):
    """keeps the answers of a search between runs, until the search itself changes"""
    name = os.path.join(
        tempfile.gettempdir(),
        "pixel-art-rounds",
        f.__name__ + hashlib.sha1((inspect.getsource(f) + inspect.getsource(bumps)).encode()).hexdigest()[:12],
    )
    os.makedirs(name, exist_ok=True)

    @functools.lru_cache(None)
    def g(*a):
        p = os.path.join(name, hashlib.sha1(repr(a).encode()).hexdigest()[:20])
        if os.path.exists(p):
            m, par = json.load(open(p))
            return frozenset(map(tuple, m)), par and tuple(par)
        v = f(*a)
        t = f"{p}.{os.getpid()}"
        with open(t, "w") as q:
            json.dump([sorted(v[0]), v[1]], q)
        os.replace(t, p)
        return v

    return g


def runs_of(v):
    out = []
    for q in v:
        if out and out[-1][0] == q:
            out[-1][1] += 1
        else:
            out.append([q, 1])
    return [n for _, n in out]


def bumps(m):
    """how often the steps along the outline get longer, shorter and longer again"""
    bad = 0
    for t in (0, 1):
        L = {}
        for p in m:
            L.setdefault(p[t], []).append(p[1 - t])
        for f in (min, max):
            e = [f(L[k]) for k in sorted(L)]
            top = (min if f is min else max)(e)
            i = e.index(top)
            j = len(e) - 1 - e[::-1].index(top)
            for side in (e[: i + 1], e[j:][::-1]):  # from the end to the crown, the steps have to get longer
                r = [abs(b - a) for a, b in zip(side, side[1:])]
                w = runs_of(side)[:-1]
                bad += sum(max(0, b - a) for a, b in zip(r, r[1:])) + sum(max(0, a - b) for a, b in zip(w, w[1:]) if max(r or [0]) <= 1)
    return bad


@kept
def ellipse(ux, uy, V, r, par=None, room=None):
    """the pixels of a circle whose sideways direction is ux,uy on the screen. par: whether width and height are odd, for circles around the same middle. room: the size it may not exceed, so that a ring around it stays"""
    w, h = 2 * r * abs(ux), 2 * r * math.hypot(uy, V)

    def size(v, p):
        if p is None:
            return max(1, int(rnd(v)))
        n = int(rnd((v - p) / 2)) * 2 + p
        return max(n, 1 if p else 2)

    if ux * uy < 0:
        m, p = ellipse(abs(ux), abs(uy), V, r, par, room)
        return (frozenset((p[0] - 1 - x, y) for x, y in m), p) if m else (m, p)
    cap = lambda v, i: v if room is None else min(v, room[i])
    if w < 0.8:
        Wd = 1
        Hd = cap(size(h, None if par is None else par[1]), 1)
        return frozenset((0, j - Hd // 2) for j in range(Hd)), (1, Hd % 2)
    Wd, Hd = cap(size(w, None if par is None else par[0]), 0), cap(size(h, None if par is None else par[1]), 1)
    if min(Wd, Hd) < 1:
        return frozenset(), par
    s = uy / ux
    cx, cy = Wd % 2 / 2, Hd % 2 / 2
    best = None
    for i in range(-9, 10):
        for j in range(-9, 10):
            a = Wd / 2 + i * 0.05
            b = r * V + (Hd - h) / 2 + j * 0.05
            if a <= 0 or b <= 0:
                continue
            m = {
                (x, y)
                for x in range(-Wd, Wd + 1)
                for y in range(-Hd, Hd + 1)
                if ((x + 0.5 - cx) / a) ** 2 + ((y + 0.5 - cy - s * (x + 0.5 - cx)) / b) ** 2 <= 1
            }
            if not m:
                continue
            X = [x for x, _ in m]
            Y = [y for _, y in m]
            W1, H1 = max(X) - min(X) + 1, max(Y) - min(Y) + 1
            tip = 0
            if min(Wd, Hd) > 4:
                tip = sum([X.count(min(X)) < 2, Y.count(min(Y)) < 2])
            area = math.pi * r * r * V * abs(ux) * (Wd * Hd) / (w * h)
            wide = [max(x for x, y in m if y == q) - min(x for x, y in m if y == q) + 1 for q in sorted(set(Y))]
            k = (
                3 * (abs(W1 - Wd) + abs(H1 - Hd))
                + bumps(m)
                + (tip if min(Wd, Hd) > 6 else 0)
                + 12 * abs(len(m) - area) / area
                + (abs(i) + abs(j)) * 0.02,
                abs(i) + abs(j),
            )
            if best is None or k < best[0]:
                best = (k, m)
    return frozenset(best[1]), (Wd % 2, Hd % 2)


def across(axis, d):
    """the sideways direction of the circle at the end of a cylinder along a or c: on the screen, and in the world"""
    k = 4 if axis == "a" else 0
    return norm(d + k)[0], RING[(d + k) % 16]


def path(d, L):
    """the way along an axis that heads for d, in whole steps"""
    X, Y = step(d)
    sx = (X > 0) - (X < 0)
    sy = (Y > 0) - (Y < 0)
    x, y = RING[d % 16]
    k = d % 8
    k = min(k, 8 - k)
    ev = [0, 4, 2, 1, 0][k]
    n = int(rnd(abs(L) * (abs(x) if k < 4 else K)))
    if L < 0:
        sx, sy = -sx, -sy
    if k == 4:
        return [(0, i * sy) for i in range(n + 1)]
    return [(i * sx, (i // ev if ev else 0) * sy) for i in range(n + 1)]


def span(m):
    X = [q[0] for q in m]
    Y = [q[1] for q in m]
    return max(X) - min(X) + 1, max(Y) - min(Y) + 1


def disc(d, axis, rings, V=1):
    """circles inside each other on a wall. rings: (radius, colours from lit to unlit)"""
    u, world = across(axis, d)
    g = {}
    par = room = None
    for r, cols in rings:
        m, q = ellipse(round(u[0], 4), round(u[1], 4), V, r, par, room)
        par = par or q
        cx, cy = par[0] / 2, par[1] / 2
        if not m:
            break
        w, h_ = span(m)
        room = (w - 2, h_ - 2)
        if r == rings[0][0] and len(rings) > 1 and min(room) < 1:
            cols = rings[1][1]  # too narrow for an outline of its own
        for x, y in m:
            X, Y = x + 0.5 - cx, y + 0.5 - cy
            g[x, y] = paint(cols, X, Y, u, r)
    return g


def band(h, s, n):
    """which of n tones a cylinder has at s, from its upper (0) to its lower (1) edge, or left to right when it points at us.
    A narrow light, a wide middle and a shade: the same three bands in every heading, a little wider light where it faces the lamp"""
    ax, ay = RING[h % 16]
    lean = 0 if abs(ax) < 0.1 or abs(ay) < 0.1 else (0.05 if ax * ay > 0 else -0.05)  # an upper edge that looks to the left or to the right
    cut = [0.24 + lean, 0.6 + lean, 0.86 + lean][-(n - 1) :] if n > 3 else [0.3 + lean, 0.7 + lean][: n - 1]
    return sum(s > c for c in cut)


def paint(c, X, Y, u, r):
    if len(c) == 1:
        return c
    b = -X / (max(0.3, abs(u[0])) * r) * 0.55 - Y / r * 0.85
    return c[0] if b > 0.35 else c[-1] if b < -0.45 or len(c) == 2 and b <= 0 else c[len(c) // 2] if len(c) > 2 else c[0]


THICK = [1, math.sqrt(17) / 4, math.sqrt(5) / 2, math.sqrt(2), 1]  # what one unit square to the axis measures straight down


@kept
def end(ux, uy, V, r, ev, dn, par, T):
    """the round end of a cylinder that is T pixels thick, measured straight down: the evenest circle that is exactly as thick"""
    w, h = 2 * r * abs(ux), 2 * r * math.hypot(uy, V)
    best = None
    if ux < 0:
        ux, uy = -ux, -uy  # the same circle, seen from its other side
    if w < 0.8:
        return frozenset((0, q - T // 2) for q in range(T)), (1, T % 2)
    s = uy / ux
    off = lambda x, y: y - (x // ev if ev else 0) * dn if ev is not None else x
    for pw, ph in ([par] if par else [(p, q) for p in (0, 1) for q in (0, 1)]):
        cx, cy = pw / 2, ph / 2
        for i in range(-12, 13):
            for j in range(-12, 13):
                a, b = w / 2 + i * 0.08, r * V + j * 0.08
                if a <= 0.3 or b <= 0.3:
                    continue
                m = frozenset(
                    (x, y)
                    for x in range(-int(w) - 2, int(w) + 3)
                    for y in range(-int(h) - 2, int(h) + 3)
                    if ((x + 0.5 - cx) / a) ** 2 + ((y + 0.5 - cy - s * (x + 0.5 - cx)) / b) ** 2 <= 1
                )
                if not m:
                    continue
                t = [
                    max(L) - min(L) + 1
                    for L in (
                        [off(x + k, y + ((k // ev) * dn if ev else 0)) for x, y in m] if ev is not None else [x for x, _ in m]
                        for k in range(ev or 1)
                    )
                ]
                X_ = [x for x, _ in m]
                k = (
                    8 * abs(len(m) / (math.pi * r * r * V * abs(ux)) - 1)
                    + 2 * abs(max(X_) - min(X_) + 1 - w)
                    + 3 * max(abs(q - T) for q in t)
                    + (sum(t) / len(t) - T) ** 2
                    + bumps(m)
                    + (abs(i) + abs(j)) * 0.08
                )
                if best is None or k < best[0]:
                    best = (k, m, (pw, ph))
    return best[1], best[2]


def rod(d, axis, parts, **kw):
    """a cylinder, see `lie`. One that heads left is the exact mirror image of the one that heads right, apart from its light"""
    h = (d + {"a": 0, "c": 4, "-a": 8, "-c": -4}[axis]) % 16
    if 4 < h < 12:
        return {(-1 - x, y): t for (x, y), t in lie((8 - h) % 16, parts, flip=h, **kw).items()}
    return lie(h, parts, flip=h, **kw)


def lie(h, parts, V=VT, cap=None, both=False, tread=None, seam=None, flip=0):
    """a cylinder along a or c, from the first part to the last. parts: (from, to, radius, colours). cap: rings for the end that faces us.
    It is as thick in every heading, square to its axis, and its edges and bands of light are the steps of the template"""
    u = norm(h + 4)[0]
    u = u if u[0] >= 0 else (-u[0], -u[1])
    left = flip != h
    a0, b0 = parts[0][0], parts[-1][1]
    way = path(h, b0 - a0)
    n = len(way) - 1
    ux, uy = round(u[0], 4), round(u[1], 4)
    at = lambda v: int(rnd((v - a0) / (b0 - a0) * n))
    down = way[-1][1] >= 0
    k = h % 8
    k = min(k, 8 - k)
    ev = [0, 4, 2, 1, None][k]
    sx = 1 if way[-1][0] > 0 else -1
    dn = (1 if way[-1][1] > 0 else -1) * sx
    line = lambda x: (x // ev if ev else 0) * dn  # the axis: all edges follow it
    way = [(x, line(x)) if k != 4 else (x, y) for x, y in way]
    off = (lambda x, y: x) if k == 4 else (lambda x, y: y - line(x))
    g = {}
    todo = []
    par = None
    thick = [max(1, int(rnd(2 * q[2] * (THICK[k] if V < 1 else 1)))) if V < 1 else None for q in parts]
    if V < 1:
        odd = thick[max(range(len(parts)), key=lambda i: parts[i][2])] % 2
        thick = [t if t % 2 == odd else t + (1 if 2 * q[2] * THICK[k] >= t else -1) for t, q in zip(thick, parts)]
    T_ = thick
    for i, (a, b, r, cols) in sorted(enumerate(parts), key=lambda q: -q[1][2]):
        m, q = end(ux, uy, V, r, ev, dn, par, thick[i]) if V < 1 and k != 4 else ellipse(ux, uy, V, r, par)
        par = par or q
        T = thick[i]
        i0, i1 = at(a), max(at(a) + 1, at(b))
        i1 = min(i1 + (i == len(parts) - 1 and k != 0), len(way))
        N = {}
        for t in range(max(i1 - i0, 4)):
            X = way[0][0] + t * sx if k != 4 else 0
            for x, y in m:
                o = off(x + X, y + (line(X) if k != 4 else 0))
                N[o] = N.get(o, 0) + 1
        lo, hi = min(N), max(N)
        if T:
            lo = max(
                range(lo - T, hi + 1), key=lambda L: (sum(N.get(L + q, 0) for q in range(T)), -abs(L + T / 2 - (min(N) + max(N) + 1) / 2))
            )
            hi = lo + T - 1
        todo += [(t, m, seam if seam and i and t == i0 else cols, lo, hi, t == (i1 - 1 if down else i0), i) for t in range(i0, i1)]
    todo.sort(key=lambda q: q[0] if down else -q[0])
    cx, cy = par[0] / 2, par[1] / 2
    v = RING[flip % 16]
    face = (1 if down else -1) * (v[0] * LIGHT[0] + v[1] * LIGHT[1])
    ends = k != 0
    for t, m, cols, lo, hi, near, i in todo:
        px, py = way[t]
        S = {(x + px, y + py) for x, y in m}
        if (
            k != 4 and thick[i] and any(q[6] == i and q[0] == t - 1 for q in todo) and any(q[6] == i and q[0] == t + 1 for q in todo)
        ):  # whole from edge to edge, and cut square to the axis
            sa = dn / ev if ev else 0
            e = uy - sa * ux
            tx = parts[i][2] * ux * e / math.hypot(e, V)
            for o in range(lo, hi + 1):
                X = px + int(rnd(tx * (2 * (o - lo) + 1 - T_[i]) / T_[i]))
                S.add((X, line(X) + o))
        for X, Y in S:
            o = off(X, Y)
            if thick[i] and not lo <= o <= hi:
                continue
            q = (o - lo + 0.5) / (hi - lo + 1)
            g[X, Y] = cols[band(flip, q, len(cols))] if tread is None else "z" if (o - lo + tread) // 2 % 2 else "x" if q > 0.7 else "y"
        if near and ends:  # the flat end that looks at us
            for X, Y in S:
                if (X, Y) in g and (not thick[i] or lo <= off(X, Y) <= hi):
                    g[X, Y] = cols[min(1 if face > 0.1 else 2, len(cols) - 1)]
    if cap and ends and (down or both):
        t, m, _, lo, hi, _, i = todo[-1]
        px, py = way[t]
        room = None
        for rr, c in cap:
            mm = m if rr is None else ellipse(ux, uy, V, rr, par, room)[0]
            if not mm:
                break
            w, h_ = span(mm)
            room = (w - 2, h_ - 2)
            for x, y in mm:
                if not thick[i] or lo <= off(x + px, y + py) <= hi:
                    g[x + px, y + py] = paint(c, (x + 0.5 - cx) * (-1 if left else 1), y + 0.5 - cy, u, rr or parts[i][2])
    for _ in range(3):  # no point of a single pixel at a corner
        for q in [q for q in g if sum((q[0] + a, q[1] + b) in g for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))) < 2]:
            g.pop(q)
    return g


def post(r, h, cols, rings=()):
    """an upright cylinder: the same in every heading. Its top lies at height 0"""
    m, par = ellipse(1.0, 0.0, K, r)
    cx = par[0] / 2
    g = {}
    low = {}
    for x, y in m:
        low[x] = max(low.get(x, -99), y)
    for x, y in low.items():
        p = (x + 0.5 - cx) / r
        n = math.sqrt(max(0, 1 - p * p))
        b = p * LIGHT[0] * 1.4 + n * 0.5
        for j in range(h):
            g[x, y + 1 + j] = cols[2] if b > 0.62 else cols[3] if b > -0.1 else cols[4]
    for x, y in m:
        g[x, y] = cols[1]
    for x in low:
        if (x, low[x]) in m:
            g[x, low[x]] = cols[0]  # the rim nearest to us catches the light
    for rr, c in rings:
        for x, y in ellipse(1.0, 0.0, K, rr, par)[0]:
            g[x, y] = c
    return g
