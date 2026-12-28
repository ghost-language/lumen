"""Makes a page with a simple 3D model of each vehicle, to turn and to look at before anything is drawn on it.

    python3 model.py my_vehicles.py model.html           # open it in a browser: it needs nothing else

It is made from the same numbers as the blueprint. Beside the model stand the model shrunk to pixels, where no pixel is placed by
hand, and the drawn sprite. The second has to be clearer than the first, and must not have another shape."""

import base64, io, json, os, sys
from concurrent.futures import ProcessPoolExecutor
import parts
from solids import solids
from draft import DIGIT
from palette import BASE, SIDES
from PIL import Image


def model(kind):
    """flat pieces: [part, five colors or one, turns with the turret, how far it lies on top, corners, a point inside]"""
    out = []
    for n, pts, fc, colors, turns, extra in solids(kind):
        mid = [round(sum(q[i] for q in pts) / len(pts), 2) for i in range(3)]

        def add(col, f, up=0, mid=mid):
            out.append([n, col if len(set(col)) > 1 else col[0], turns, up, [[round(v, 3) for v in q] for q in f], mid])

        if isinstance(fc, list):
            for _, f in fc:
                add(colors, f)
        elif fc is None:
            m = len(pts) // 2
            A, B = pts[:m:4], pts[m::4]
            k = len(A)  # twelve sides are enough
            for i in range(k):
                add(colors, [A[i], A[(i + 1) % k], B[(i + 1) % k], B[i]])
            add(colors, A)
            add(colors, B)
            full = max(sum((a - b) ** 2 for a, b in zip(q, [sum(p[i] for p in A) / k for i in range(3)])) ** 0.5 for q in A)
            for up, (r, c) in enumerate(extra or ()):
                for R in (A, B):
                    o = [sum(q[i] for q in R) / k for i in range(3)]
                    s = min(1, r / full) if r else 0.98
                    add(c[len(c) // 2], [[o[i] + (q[i] - o[i]) * s for i in range(3)] for q in R], up + 1)
        else:
            s = {"side": (0, 1 if mid[1] > 0 else -1), "front": (1, 0), "back": (-1, 0), "cut": (1, 1 if mid[1] > 0 else -1)}[fc]
            inside = [mid[0] - s[0] * 9, mid[1] - s[1] * 9, mid[2]]
            if isinstance(extra, str) and extra:  # a flat picture on a wall: each of its pixels is a square
                rows = [".".join(q) for q in zip(*(DIGIT[int(g)] for g in extra))] if extra.isdigit() else extra.split("|")
                u = 1 if fc == "side" else 0
                at = 0 if fc == "side" else 1
                lo, hi = min(q[at] for q in pts), max(q[at] for q in pts)
                z0, z1 = min(q[2] for q in pts), max(q[2] for q in pts)
                w = (hi - lo) / max(map(len, rows))
                hh = (z1 - z0) / len(rows)
                turn = (fc == "side" and mid[1] < 0) or fc == "front"
                for y, row in enumerate(rows):
                    for x, t in enumerate(row):
                        if t in ". ":
                            continue
                        a, b = (hi - x * w - w, hi - x * w) if turn else (lo + x * w, lo + x * w + w)
                        z = z1 - y * hh
                        f = [(a, z - hh), (b, z - hh), (b, z), (a, z)]
                        add(t, [(p, mid[1], q) if at == 0 else (mid[0], p, q) for p, q in f], 1, inside)
            else:
                add(colors, pts[::4] if len(pts) > 12 else pts, 1 + sum(o[0] == n and o[5] == inside for o in out), inside)
    return out


def one(job):
    path, *a = job
    if a[0] not in parts.KINDS:
        parts.load(path)
    return parts.whole(*a).crop((8, 8, 104, 104))


if __name__ == "__main__":
    path, to = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "model.html"
    parts.load(path)
    data = {}
    with ProcessPoolExecutor(min(4, os.cpu_count() or 1)) as P:
        for kind in parts.KINDS:
            T = range(0, 16, 2) if parts.KINDS[kind][1] else (0,)
            im = Image.new("RGBA", (96 * 8, 96 * len(T)))
            for i, m in enumerate(P.map(one, [(path, kind, d, t) for t in T for d in parts.EIGHT])):
                im.paste(m, (i % 8 * 96, i // 8 * 96))
            b = io.BytesIO()
            im.save(b, "PNG", optimize=True)
            data[kind] = dict(
                model=model(kind),
                mount=parts.MOUNT.get(kind, 0),
                turret=len(T) > 1,
                sheet="data:image/png;base64," + base64.b64encode(b.getvalue()).decode(),
            )
    colors = {**BASE, **{str(i): c for i, c in enumerate(SIDES["blue"].split())}}
    page = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "model.html")).read()
    open(to, "w").write(
        page.replace("/*DATA*/", "const DATA=" + json.dumps(data, separators=(",", ":")) + ",COLORS=" + json.dumps(colors) + ";")
    )
