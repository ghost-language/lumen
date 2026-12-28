"""Draws all the examples and compares each picture with how it was. Run it after changing draft.py, rounds.py, parts.py or palette.py.

python3 selftest.py            # says which pictures are different now
python3 selftest.py --keep     # takes them as they are, after you have looked at them"""

import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "examples")]
import buildings as B
import effects as E
import small_things as T
import soldiers as S
import vehicles  # noqa: F401
from parts import EIGHT, KINDS, hull, top, whole


def pictures():
    for side in (0, 1):
        for k in KINDS:
            for d in EIGHT:
                yield f"{k} {d} {side}", whole(k, d, side=side)
        for k in B.BIG:
            yield f"{k} {side}", B.BIG[k](side)
        for d in EIGHT:
            yield f"tower gun {d} {side}", B.gun(d, side)
    for k in KINDS:
        for m in (1, 2, 3):
            yield f"{k} rolls {m}", hull(k, 2, m=m)
        if KINDS[k][1]:
            yield f"{k} turret", top(k, 2)
    for k in B.BIG:
        for n in (0, 1, 2):
            yield f"{k} rises {n}", B.rising(k, n)
        yield f"{k} hurt", B.hurt(k)
    for d in S.FACE:
        for f in range(4):
            yield f"rifle {d} {f}", S.soldier("rifle", d, f)
        yield f"rocket {d}", S.soldier("rocket", d, 0, 1)
    for k, n in dict(blast=8, pop=5, flame=4, smoke=4, dust=4, flash=3).items():
        for i in range(n):
            yield f"{k} {i}", getattr(E, k)(i)
    for m in range(16):
        yield f"sandbags {m}", B.bags(m)
    for side in ("blue", "red"):
        for name, frames in T.slime(side).items():
            for i, (im, _) in enumerate(frames):
                yield f"slime {side} {name} {i}", im
    for i in range(3):
        yield f"ground {i}", T.ground(i)
    yield "potion", T.pic(T.POTION, "red")


if __name__ == "__main__":
    file = os.path.join(HERE, "selftest.json")
    now = {n: hashlib.sha256(repr(im.size).encode() + im.convert("RGBA").tobytes()).hexdigest()[:12] for n, im in pictures()}
    if "--keep" in sys.argv:
        with open(file, "w") as f:
            json.dump(now, f, indent=0)
        print(len(now), "pictures kept")
        sys.exit()
    with open(file) as f:
        was = json.load(f)
    bad = [n for n in now.keys() | was.keys() if now.get(n) != was.get(n)]
    print(f"{len(now) - len(bad)} of {len(now)} pictures are as they were" + (": " + ", ".join(sorted(bad)) if bad else ""))
    sys.exit(bool(bad))
