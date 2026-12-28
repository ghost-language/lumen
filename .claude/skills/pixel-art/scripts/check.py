"""Finds in finished pixels what the eye overlooks.

    python3 check.py potion.png tank.sprite              # pictures and sprites: only the pixels
    python3 check.py my_vehicles.py                      # vehicles: the pixels, and each part against its place
    python3 check.py tank.sprite --mark found.png        # a picture with everything that was found
    python3 check.py grass.sprite --tile                 # does it fit beside itself?

With --mark, what is found is pink (lone), yellow (uneven), light blue (corners) and red (open).

lone      a pixel with none of its color around it, corners counted. Each one needs a reason: a glint, the end of a line
uneven    a step of a line that is longer or shorter than those on both sides of it. A corner is none. Curves change their steps,
          too, so compare two versions of a drawing, and don't expect 0
corners   where the outline turns with a doubled pixel, which looks like a dent
open      a solid pixel at the edge that is not outline. Fine for light and smoke, a hole in anything else
mirror    seen from the front and the back, every part has to be its own mirror image
seam      with --tile: how many pixels change across the edge between two of it, and how many between two rows inside, at most
crumbs    a part of which only a few pixels, or a thin line, are seen: show it properly or not at all"""

import argparse
import os
import sys
from concurrent.futures import ProcessPoolExecutor

from PIL import Image

from palette import INK, rgb
from sprite import frames_of

AROUND = ((1, 0), (-1, 0), (0, 1), (0, -1))
SMALL = {"headlights", "exhausts", "beacon", "road wheels", "grille", "number", "side windows"}  # small on purpose, or in several pieces


def solid(im):
    p = im.load()
    return {(x, y): p[x, y][:3] for y in range(im.height) for x in range(im.width) if p[x, y][3] == 255}


def lone(g):
    return {(x, y) for (x, y), c in g.items() if not any((a or b) and g.get((x + a, y + b)) == c for a in (-1, 0, 1) for b in (-1, 0, 1))}


def corners(g, ink):
    bad = set()
    for (x, y), c in g.items():
        if c != ink:
            continue
        for a in (-1, 1):
            for b in (-1, 1):
                sides = g.get((x + a, y)) == ink and g.get((x, y + b)) == ink
                outside = (x - a, y) not in g and (x, y - b) not in g
                if sides and outside and g.get((x + a, y + b), ink) != ink:
                    bad.add((x, y))
    return bad


def opened(g, ink):
    return {(x, y) for (x, y), c in g.items() if c != ink and any((x + a, y + b) not in g for a, b in AROUND)}


def lines(g, w, h):
    """every border between two colors, as its height at each column, and then the same for the picture on its side"""
    for turn in (0, 1):
        at = (lambda x, y: g.get((x, y))) if not turn else (lambda x, y: g.get((y, x)))
        W, H = (h, w) if turn else (w, h)
        found = {}
        for x in range(W):
            for y in range(1, H):
                a, b = at(x, y - 1), at(x, y)
                if a != b:
                    found.setdefault((a, b), {}).setdefault(x, []).append(y)
        for L in found.values():
            used = set()
            for x in sorted(L):
                for y in L[x]:
                    if (x, y) in used:
                        continue
                    e, X = [y], x
                    used.add((x, y))
                    while X + 1 in L:
                        near = [q for q in L[X + 1] if abs(q - e[-1]) <= 1 and (X + 1, q) not in used]
                        if not near:
                            break
                        X += 1
                        e.append(min(near, key=lambda q: abs(q - e[-1])))
                        used.add((X, e[-1]))
                    yield turn, x, e


def steps(edge):
    out = []
    for y in edge:
        if out and out[-1][0] == y:
            out[-1][1] += 1
        else:
            out.append([y, 1])
    return out


def uneven(g, w, h):
    """how many steps wobble, and where"""
    bad, where = 0, set()
    for turn, x0, edge in lines(g, w, h):
        r, at, start = steps(edge), 0, []
        for _, n in r:
            start.append(at)
            at += n
        k = 0
        while k < len(r):
            j, s = k + 1, 0
            while j < len(r) and (s == 0 or r[j][0] - r[j - 1][0] == s):
                s = r[j][0] - r[j - 1][0]
                j += 1
            groups = []  # stretches of steps that are as long as each other
            for i, (_, n) in enumerate(r[k:j]):
                if groups and groups[-1][0] == n:
                    groups[-1][1] += 1
                else:
                    groups.append([n, 1, i])
            for n, many, i in groups[1:-1]:  # a corner joins two stretches; a wobble is a step alone between others
                if many == 1:
                    bad += 1
                    for u in range(n):
                        x, y = x0 + start[k + i] + u, r[k + i][0]
                        where.add((y, x) if turn else (x, y))
            k = max(j - 1, k + 1)
    return bad, where


def measure(im, ink=rgb(INK), tile=False):
    im = im.convert("RGBA")
    w, h = im.size
    if tile:  # look at one in the middle of others
        big, dx, dy = Image.new("RGBA", (w * 3, h * 3)), w, h
        for i in range(9):
            big.paste(im, (i % 3 * w, i // 3 * h))
    else:  # a line along the edge of the picture is a line, too
        big, dx, dy = Image.new("RGBA", (w + 2, h + 2)), 1, 1
        big.paste(im, (1, 1))
    g = solid(big)
    here = lambda s: {(x - dx, y - dy) for x, y in s if dx <= x < dx + w and dy <= y < dy + h}
    n, where = uneven(g, *big.size)
    n, where = n // 9 if tile else n, here(where)
    found = dict(lone=here(lone(g)), corners=here(corners(g, ink)), open=set() if tile else here(opened(g, ink)))
    g = solid(im)
    soft = (
        {p[3] for p in im.get_flattened_data() if 0 < p[3] < 255}
        if hasattr(im, "get_flattened_data")
        else {p[3] for p in im.getdata() if 0 < p[3] < 255}
    )
    return dict(
        solid=len(g),
        uneven=n,
        colors=len(set(g.values())),
        soft=len(soft),
        **{k: len(v) for k, v in found.items()},
        marks=dict(uneven=where, **found),
    )


def seam(im):
    """how many pixels change across the edge between two of it, and between two rows inside, at most: for both directions"""
    im = im.convert("RGBA")
    out = []
    for turned in (im, im.transpose(Image.Transpose.ROTATE_90)):
        p, w, h = turned.load(), *turned.size
        change = lambda a, b: sum(p[a, y] != p[b, y] for y in range(h))
        out.append((change(w - 1, 0), max(change(x, x + 1) for x in range(w - 1))))
    return out


def report(name, M):
    n = len(M)
    total = max(1, sum(m["solid"] for m in M))
    print(
        f"{name:22} {n:3} pictures   lone {sum(m['lone'] for m in M) / total:6.1%}   uneven {sum(m['uneven'] for m in M) / n:5.1f}   corners {sum(m['corners'] for m in M) / n:5.1f}"
        f"   open {sum(m['open'] for m in M) / n:5.1f}   colors {max(m['colors'] for m in M):3}   half see-through tones {max(m['soft'] for m in M)}"
    )


def pieces(s):
    s, out = set(s), []
    while s:
        q, X, Y = [s.pop()], [], []
        while q:
            x, y = q.pop()
            X.append(x)
            Y.append(y)
            for a, b in AROUND:
                if (x + a, y + b) in s:
                    s.remove((x + a, y + b))
                    q.append((x + a, y + b))
        out.append((len(X), max(X) - min(X) + 1, max(Y) - min(Y) + 1))
    return sorted(out, reverse=True)


def look(job):
    """one vehicle in one heading: its pixels, what is not mirrored, and what is only a crumb"""
    path, kind, d = job
    import draft
    import parts

    if kind not in parts.KINDS:
        parts.load(path)
    names, P = {}, {}
    im = parts.whole(kind, d, names=names)
    for q, n in names.items():
        P.setdefault(n, set()).add(q)
    off = {n: len(s ^ {(2 * draft.O[0] - 1 - x, y) for x, y in s}) for n, s in P.items()} if d % 8 == 4 else {}
    P.pop("line", None)
    crumbs = {}
    for n, s in P.items():
        least = 3 if n in SMALL else 8
        found = pieces(s)
        few = sum(q[0] for q in found if q[0] < least or min(q[1:]) < 2)
        if few and few >= 0.12 * len(s) and d in (0, 2, 4, 10, 12):  # a few pixels beside a large piece belong to it
            crumbs[n] = [(few, len(s))]
    return kind, d, measure(im), {n: v for n, v in off.items() if v}, crumbs


def vehicles(path):
    import parts

    parts.load(path)
    jobs = [(path, k, d) for k in parts.KINDS for d in parts.EIGHT]
    with ProcessPoolExecutor(min(4, os.cpu_count() or 1)) as ex:
        R = list(ex.map(look, jobs))
    boards = []
    for k in parts.KINDS:
        mine = [r for r in R if r[0] == k]
        boards.append(marked([parts.whole(k, d) for d in parts.EIGHT], [r[2] for r in mine]))
        report(k, [r[2] for r in mine])
        for _, d, _, off, crumbs in mine:
            for n, v in off.items():
                print(f"    mirror: {n}, {v} pixels off, seen from the {'front' if d == 4 else 'back'}")
        for n in sorted({n for r in mine for n in r[4]}):
            seen = [f"{parts.NAMES[r[1] // 2]} {r[4][n][0][0]} of {r[4][n][0][1]} px" for r in mine if n in r[4]]
            print(f"    crumbs: {n}: " + ", ".join(seen))
    return boards


MARKS = dict(uneven=(255, 214, 0, 255), corners=(0, 229, 255, 255), open=(255, 40, 40, 255), lone=(255, 0, 255, 255))


def marked(F, M, k=6):
    w, h = F[0].size
    o = Image.new("RGB", (w * min(8, len(F)), h * -(-len(F) // 8)), (99, 199, 77))
    for i, (im, m) in enumerate(zip(F, M)):
        im = im.convert("RGBA").copy()
        for kind, color in MARKS.items():
            for q in m["marks"][kind]:
                im.putpixel(q, color)
        o.paste(im, (i % 8 * w, i // 8 * h), im)
    return o.resize((o.width * k, o.height * k), Image.Resampling.NEAREST)


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("what", nargs="+")
    a.add_argument("--mark", help="where to save a picture of what was found")
    a.add_argument("--ink", default=INK, help="the color of the outline, if it is another")
    a.add_argument("--tile", action="store_true", help="it is ground that is laid beside itself")
    a = a.parse_args()
    seen = []
    for path in a.what:
        if path.endswith(".py"):
            seen += vehicles(path)
            continue
        F = frames_of(path)
        M = [measure(im, rgb(a.ink.lstrip("#")), a.tile) for im in F]
        report(os.path.basename(path), M)
        bad = lambda i: M[i]["lone"] * 2 + M[i]["uneven"] + M[i]["corners"] + M[i]["open"]
        if len(M) > 2:
            print("    most in the pictures " + ", ".join(str(i + 1) for i in sorted(range(len(M)), key=lambda i: -bad(i))[:3] if bad(i)))
        for i, im in enumerate(F if a.tile else ()):
            (x, x_), (y, y_) = seam(im)
            print(f"    seam: picture {i + 1}: left to right {x}, inside up to {x_}. Top to bottom {y}, inside up to {y_}")
        seen.append(marked(F, M))
    if a.mark and seen:
        o, y = Image.new("RGB", (max(im.width for im in seen), sum(im.height + 8 for im in seen))), 0
        for im in seen:
            o.paste(im, (0, y))
            y += im.height + 8
        o.save(a.mark)
