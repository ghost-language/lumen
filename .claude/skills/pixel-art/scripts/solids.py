"""Every part of a vehicle as an exact solid, from the same numbers that the sprite is drawn with."""

import math
import parts
from draft import corners, norm, O


def ring3(f, n=48):
    return [f(2 * math.pi * i / n) for i in range(n)]


def solids(kind):
    """(part, [points (a,c,z)], faces, colors, whether it turns with the turret, what is painted on it) for each piece"""
    out = []
    hull, tur, spec, z, _ = parts.KINDS[kind]
    shapes = [(hull(0), 0, 0)]
    if tur:
        t = tur()
        n = spec["parts"] if spec else []
        names = parts.GUNS[kind]
        for i, (p, q, r, c) in enumerate(n):
            t.geo.append((names[i], "rod", "a", 0, 0, z, [(p, q, r, c)], 0.8660254, spec.get("cap", ()) if i == len(n) - 1 else ()))
        shapes.append((t, parts.MOUNT[kind], 1))
    for sh, off, turns in shapes:
        for g in sh.geo:
            n, k = g[:2]
            colors, extra = "43210", None
            if k == "slice":
                z0, z1, pl, colors = g[2:]
                P = sorted(pl, key=lambda q: math.atan2(q[1], q[0]))
                lo = corners([(a, b, p) for a, b, p, _ in P])
                hi = corners([(a, b, q) for a, b, _, q in P])
                pts = [(a, c, z0) for a, c in lo] + [(a, c, z1) for a, c in hi]
                m = len(P)
                faces = [((P[i][0], P[i][1], 0), [pts[(i - 1) % m], pts[i], pts[m + i], pts[m + (i - 1) % m]]) for i in range(m)] + [
                    ((0, 0, 1), pts[m:])
                ]
                pieces = [(pts, faces)]
            elif k == "rod":
                ax, a, c, zz, tube, V, extra = g[2:]
                sg = -1 if ax[0] == "-" else 1
                pieces = []
                for p, q, r, colors in tube:
                    f = lambda t, l: (
                        (a + sg * l, c + r * math.cos(t), zz + r * V * math.sin(t))
                        if ax[-1] == "a"
                        else (a + r * math.cos(t), c + sg * l, zz + r * V * math.sin(t))
                    )
                    pieces.append((ring3(lambda t: f(t, p)) + ring3(lambda t: f(t, q)), None))
            elif k == "post":
                a, c, z0, z1, r, colors = g[2:]
                pieces = [
                    (
                        ring3(lambda t: (a + r * math.cos(t), c + r * math.sin(t), z0))
                        + ring3(lambda t: (a + r * math.cos(t), c + r * math.sin(t), z1)),
                        None,
                    )
                ]
            elif k == "disc":
                a, c, zz, wall, rs, colors = g[2:]
                pieces = [
                    (
                        ring3(
                            lambda t: (
                                (a + r * math.cos(t), c, zz + r * math.sin(t))
                                if wall == "side"
                                else (a, c + r * math.cos(t), zz + r * math.sin(t))
                            )
                        ),
                        wall,
                    )
                    for r in rs
                ]
            elif k == "pane":
                colors = "WccCC"
                z0, z1, w, a0, a1, e, r = g[2:]
                b = e - w
                pieces = (
                    [([(a0, -w, z0), (a0, w, z0), (a1, w, z1), (a1, -w, z1)], "front")]
                    + [([(a0, q * w, z0), (a0 - b, q * e, z0), (a1 - b, q * e, z1), (a1, q * w, z1)], "cut") for q in (-1, 1)]
                    + [([(r, q * e, z0), (a0 - b, q * e, z0), (a1 - b, q * e, z1), (r, q * e, z1)], "side") for q in (-1, 1)]
                )
            elif k == "flat":
                a, c, zz, wall, w, h, extra = g[2:]
                pieces = [
                    (
                        [
                            (a + x * w / 2, c, zz + y * h / 2) if wall == "side" else (a, c + x * w / 2, zz + y * h / 2)
                            for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))
                        ],
                        wall,
                    )
                ]
            for i, (pts, fc) in enumerate(pieces):
                s = lambda q: (q[0] + off, q[1], q[2])
                fc = [(nn, [s(q) for q in f]) for nn, f in fc] if isinstance(fc, list) else fc
                out.append(
                    (
                        n,
                        [s(q) for q in pts],
                        fc,
                        colors[i] * 5 if k == "disc" else colors.ljust(5, colors[-1]),
                        turns,
                        extra if k != "rod" or i == len(pieces) - 1 else (),
                    )
                )
    return out


def hull2(P):
    P = sorted(set((round(x, 4), round(y, 4)) for x, y in P))

    def half(P):
        h = []
        for p in P:
            while len(h) > 1 and (h[-1][0] - h[-2][0]) * (p[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (p[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(p)
        return h[:-1]

    return half(P) + half(P[::-1])


def camera(d):
    A, C = norm(d)
    return lambda q: (O[0] + q[0] * A[0] + q[1] * C[0], O[1] + q[0] * A[1] + q[1] * C[1] - q[2])
