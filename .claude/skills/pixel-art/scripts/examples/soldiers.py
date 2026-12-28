"""Soldiers, 13 pixels wide and 16 high, in eight directions. Five are drawn and three are mirrored.

The faces, legs and steps in BODY are from "Small 8-direction Characters" by AxulArt, https://axulart.itch.io/small-8-direction-characters,
under CC BY 4.0, https://creativecommons.org/licenses/by/4.0/. They were changed: other colors, and a helmet, uniform, arms and
weapons of our own. Whoever uses these pictures has to give that credit, too. Draw a body of your own if you can't.

`python3 soldiers.py out.png` draws them."""

import os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from PIL import Image
from palette import SIDES, side_name, rgb as H

BODY = {  # from the face down, 11 rows: facing up, up right, right, down right and down
    "stand": """
..obhhhhhhhbo... ..ombhhhhhhbbo.. ..obhhhhhhhbhho. ..obhhhbbhhhbo.. ..obbbbbbbbbo...
.okdbbmmmbbdko.. ..odmmbbbbbbo... ..odbbbbbbbhho.. ..odbbbhhhboo... .okdhhhhhhhdko..
.okrdddddddrko.. ..oddddddssdo... ..orddssdsoso... ..orssdsossoo... .okrsosssosrko..
..orrrrrrrrro... ..oddrrrrssro... ..orrrssrsoso... ..orssrsossso... ..orsosssosro...
...odrrrrrdo.... ...oddrrrrko.... ...orrrkrkso.... ...odkrkssso.... ...oksssssko....
...oombbbmoo.... ...oobbbbqoo.... ....oqbbbvo..... ...oodmbvvoo.... ...oobvvvboo....
..ohbhhhhhbho... ..orohhhbhbo.... ....ohhqhWo..... ...obhbhWWoro... ..ohbhWWWhbho...
.oskohhhhhokso.. ..orobhhhokso... ....oskohWo..... ..oskohhWWoro... .oskohWWWhokso..
.ossodooodosso.. ...oodoodosso... ....ossoppo..... ..ossodoodoo.... .ossodooodosso..
..ooopdodpooo... ....oppodpoo.... .....oodpo...... ...oodpodppo.... ..ooopdodpooo...
...ovWWoWWvo.... .......ovWWo.... ......ovWWo..... ....ovWWo....... ...oWWvovWWo....""",
    "step 1": """
..ohhhhhhhhho... ..ohhhhhhhhhbo.. ..ohhhhhhhhWbho. ..ohhhhhhWvhho.. ..ohhhWWWhhho...
..obhhhhhhhbo... ..ombhhhhhhbbo.. ..obhhhhhhhbhho. ..obhhhbbhhhbo.. ..obbbbbbbbbo...
.okdbbmmmbbdko.. ..odmmbbbbbbo... ..odbbbbbbbhho.. ..odbbbhhhboo... .okdhhhhhhhdko..
.okrdddddddrko.. ..oddddddssdo... ..orddssdsoso... ..orssdsossoo... .okrsosssosrko..
..orrrrrrrrro... ..oddrrrrssro... ..orrrssrsoso... ..orssrsossso... ..orsosssosro...
...odrrrrrdo.... ..ooddrrrrkoo... ...orrrkrkso.... ...odkrkssso.... ...oksssssko....
...oombbbmoo.... .orombbbbmmkso.. ....ombomvo..... ...ombbmovo..... ...oobvvvboo....
..osshhhhhoo.... .orobhhhhbosso.. ....omskoWo..... ....ohoskooo.... ..oksoWWWhoro...
..oskdooodo..... ..ooooobhoooo... ...odossoWoo.... ...odoossoWWo... ..ossooooWWoo...
...oododWWo..... ....oWWoodo..... ..ovpooooodpo... ...oddoooWvvo... ...ooddoWvvo....
.....oovWWo..... ....oWWpo....... ...ovvooodpo.... ........ovvo.... ....oppovvoo....""",
    "step 2": """
..ohhhhhhhhho... ..ohhhhhhhhhbo.. ..ohhhhhhhhWbho. ..ohhhhhhWvhho.. ..ohhhWWWhhho...
..obhhhhhhhbo... ..ombhhhhhhbbo.. ..obhhhhhhhbhho. ..obhhhbbhhhbo.. ..obbbbbbbbbo...
.okdbbmmmbbdko.. ..odmmbbbbbbo... ..odbbbbbbbhho.. ..odbbbhhhboo... .okdhhhhhhhdko..
.okrdddddddrko.. ..oddddddssdo... ..orddssdsoso... ..orssdsossoo... .okrsosssosrko..
..orrrrrrrrro... ..oddrrrrssro... ..orrrssrsoso... ..orssrsossso... ..orsosssosro...
...odrrrrrdo.... ..ooddrrrrkoo... ...orrrkrkso.... ..oodkrksssoo... ...oksssssko....
...oodpppdoo.... ...odpodppdo.... ....odpppdo..... .oWvddppppdodo.. ...oodpppdoo....
...oovvvvvWWo... ....oovWovodo... ...oWvovvvoo.... .oWWopvooopodo.. ..odovvvvoWvo...
....odooodvWo... ...oooWWooddo... ...oWWovvpoo.... ..oooopoWWooo... ..ooWWooooWWo...
....oWWdodoo.... ...oWWoooddo.... ..odooodpovWo... ....odoWvvo..... ...ovvWoddoo....
....oWWvoo...... ...oWWpo........ ...oddoopWWo.... .....oovvo...... ...oovvoppo.....""",
}
C = dict(
    o="181425",
    s="ead4aa",
    k="c58a63",
    J="d1b392",
    j="a9795c",
    T="8a5040",
    B="5c3a3f",
    b="3e2731",
    x="262b44",
    y="3a4466",
    z="5a6988",
    w="8b9bb4",
    v="c0cbdc",
    g="ffcb52",
    G="ef9734",
    n="b86f50",
    e="181425",
    H="5c3a3f",
    h="8a5040",
)
C["s"] = "f0c9a0"
COL = {"N": 0, "NE": 1, "E": 2, "SE": 3, "S": 4}
FRAMES = ["stand", "step 1", "stand", "step 2"]  # a walk: a stand between two steps
HELMET = {
    "S": ["....ooooooo", "...o3444333o", "..o344333333o"[:13], "..o333333333o", "..o223333322o", ".o11111111111o"],
    "E": ["....ooooooo", "...o3444333o", "..o344333333o"[:13], "..o333333333o", "..o223333322o", "..o11111111111o"],
}
HELMET = {k: [r[:13] if i in (2, 3, 4) else r for i, r in enumerate(v)] for k, v in HELMET.items()}
PIXELS = {k: [row.split() for row in v.strip().split("\n")] for k, v in BODY.items()}
FIRST = 11


def at(B, d, x, y):
    return B[y - FIRST][COL[d]][x] if 0 <= y - FIRST < len(B) else "."


def base(d, f):
    B = PIXELS[FRAMES[f]]
    bob = 0 if f in (0, 2) else 1
    g = {}  # the body is a pixel lower while it steps
    for y in range(24):
        for x in range(16):
            c = at(B, d, x, y)
            r = y - bob  # r: the row as if it were standing
            if c == ".":
                continue
            if 12 <= r <= 15:
                if r == 12:  # the shadow of the rim, on whatever the row below shows
                    q = at(B, d, x, y + 1)
                    c = q if q != "." and 2 < x < 12 else c
                    c = {"s": "k", "o": "k", "r": "d"}.get(c, c) if 2 < x < 12 else c
                g[x, y] = {"d": "H", "r": "h", "q": "H", "b": "h", "m": "H"}.get(c, c)
            elif r >= 19 or r >= 18 and f in (1, 3) and c in "Wvdp":
                if c in "skrhbmq":
                    continue  # his hands and sleeves; ours hold a weapon
                g[x, y] = {"W": "B", "v": "B", "p": "J", "d": "j"}.get(c, c)
    for r, row in enumerate(HELMET["E" if d == "E" else "S"]):
        for x, c in enumerate(row):
            if c != ".":
                g[x, r + 6 + bob] = c
    return g, bob


# torso, arms and rifle, drawn by hand: (row, first column, pixels). u/U is the jacket, dark and light
TORSO = {
    "S": [(16, 4, "ouuuuuo"), (17, 3, "oUUUUUUUo"), (18, 3, "oUUUUUUUo")],
    "SE": [(16, 4, "ouuuuuo"), (17, 3, "oUUUUUUo"), (18, 3, "oUUUUUUo")],
    "E": [(16, 4, "ouuuuo"), (17, 4, "oUUUUo"), (18, 4, "oUUUUo")],
    "NE": [(16, 4, "ouuuuuo"), (17, 3, "oUUUUUUUo"), (18, 3, "oUUUUUUUo")],
    "N": [(16, 4, "ouuuuuo"), (17, 3, "oUUUUUUUo"), (18, 3, "oUUUUUUUo")],
}
RIFLE = {
    "S": [(17, 2, "Uu"), (17, 10, "uswww"), (18, 2, "Uu"), (18, 6, "xxxxx"), (19, 2, "nnns")],
    "SE": [(16, 2, "u"), (17, 1, "nnnsxxx"), (18, 7, "xxxsww"), (19, 12, "ww")],
    "E": [(17, 3, "nnnsxxxxsww"), (17, 14, "w"), (18, 4, "uuu")],
    "NE": [(17, 2, "Uu"), (18, 2, "su"), (17, 10, "uxs"), (16, 12, "ww"), (15, 14, "ww")],
    "N": [(17, 2, "Uu"), (18, 2, "su"), (17, 10, "uU"), (18, 10, "us")],
}
AIM = {
    "S": [(17, 10, "uU"), (16, 3, "nn"), (17, 2, "Uxx"), (18, 2, "sxx"), (19, 3, "wws"), (20, 3, "ww"), (21, 3, "ww")],
    "SE": [(15, 3, "nn"), (16, 4, "nnxx"), (17, 6, "sxxs"), (18, 9, "xww"), (19, 11, "ww")],
    "E": [(16, 3, "nnnsxxxxswww"), (17, 6, "uuu")],
    "NE": [(17, 2, "Uu"), (18, 2, "su"), (17, 10, "us"), (16, 11, "xx"), (15, 12, "xx"), (14, 13, "ww"), (13, 14, "ww")],
    "N": [
        (17, 2, "Uu"),
        (18, 2, "su"),
        (17, 10, "uU"),
        (17, 12, "s"),
        (16, 13, "xx"),
        (15, 13, "xx"),
        (14, 14, "w"),
        (13, 14, "w"),
        (12, 14, "w"),
    ],
}
TUBE = {
    "S": [(17, 2, "Uu"), (18, 2, "su"), (17, 10, "uU"), (18, 10, "us"), (13, 0, ".vv."), (14, 0, "vxxv"), (15, 0, "wxxw"), (16, 0, ".zz.")],
    "SE": [
        (17, 3, "u"),
        (12, 0, "gg"),
        (13, 0, "GGvv"),
        (14, 2, "wwvv"),
        (15, 4, "wwvv"),
        (16, 6, "wwvv"),
        (17, 6, "s.wwxx"),
        (18, 10, "xx"),
    ],
    "E": [(15, -1, "ggvvvvyvvvvvxx"), (16, -1, "GGwwwwywwwwwxx"), (17, 6, "us"), (17, 9, "s")],
    "NE": [
        (17, 2, "Uu"),
        (18, 2, "su"),
        (17, 6, "gg"),
        (18, 6, "GG"),
        (16, 8, "vv"),
        (17, 8, "ww"),
        (15, 10, "vv"),
        (16, 10, "wws"),
        (14, 12, "vv"),
        (15, 12, "ww"),
        (13, 14, "xx"),
        (14, 14, "xx"),
    ],
    "N": [
        (17, 2, "Uu"),
        (18, 2, "su"),
        (17, 10, "uU"),
        (18, 10, "us"),
        (13, 11, ".gg."),
        (14, 11, "gxxg"),
        (15, 11, "GxxG"),
        (16, 11, ".GG."),
    ],
}
OUT = (24, 20, 37, 255)


def soldier(kind="rifle", d="S", f=0, side=0, pose="carry", coat="team", shot=0):
    flip = "W" in d
    d = d.replace("W", "E")
    im = Image.new("RGBA", (24, 24))
    X = lambda x: 4 + x
    if pose == "aim":
        f = 0
    g, bob = base(d, f)
    head = {k for k in g if k[1] - bob <= 15}
    legs = {k: c for k, c in g.items() if k not in head}

    def lay(rows, over=True):
        for r, x, s in rows:
            for i, c in enumerate(s):
                if c != "." and (over or (x + i, r + bob) not in g):
                    g[x + i, r + bob] = c

    lay(TORSO[d])
    hd = {k: g[k] for k in head}
    W = (TUBE if kind == "rocket" else AIM if pose == "aim" else RIFLE)[d]
    if shot:
        v = {"S": (0, -1), "SE": (-1, -1), "E": (-1, 0), "NE": (-1, 1), "N": (0, 1)}[d]
        W = [(r + v[1], x + v[0], s) for r, x, s in W]
    behind = d in ("NE", "N") and kind == "rifle"
    if kind != "none":
        lay(W)
    if behind:
        g.update(hd)
    if kind == "rocket":  # a band tells the two apart
        for (x, y), c in list(g.items()):
            if y - bob == 11 and c == "1":
                g[x, y] = "G"
    for k, c in [(k, c) for k, c in g.items() if c == "o"]:  # outline that has lost what it was around
        if not any(g.get((k[0] + a, k[1] + b), "o") != "o" for a in (-1, 0, 1) for b in (-1, 0, 1)):
            del g[k]
    t = SIDES[side_name(side)].split()
    U, u = (t[3], t[1]) if coat == "team" else (C["J"], C["j"])
    col = lambda c: t[int(c)] if c.isdigit() else U if c == "U" else u if c == "u" else C[c]
    fill = {k for k, c in g.items() if c != "o"}
    for (x, y), c in g.items():
        if 0 <= X(x) < 24 and 0 <= y < 24:
            im.putpixel((X(x), y), H(col(c)) + (255,))
    for x, y in fill:
        for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            q = (x + a, y + b)
            if q not in g and 0 <= X(q[0]) < 24 and 0 <= q[1] < 24:
                im.putpixel((X(q[0]), q[1]), OUT)
    for y, a, b in ((21, 3, 11), (22, 4, 10)):
        for x in range(a, b + 1):
            if not im.getpixel((X(x), y))[3]:
                im.putpixel((X(x), y), (24, 20, 37, 96))
    return im.transpose(0) if flip else im


DOWN = """
..oooooo...........
.o311111oo..oo.....
o3331khhhooosso....
o4331kssssuUUuoooo.
o4431ksoosuUUUJJBBo
o4431kssssuUUUooooo
o3331kssssuUUUJJBBo
o3331ksoosuUUUoooo.
o2331kssssuUUuo....
.o211khhhooosso....
..oooooo..ooo......
"""


def fallen(kind="rifle", side=0, coat="team"):
    t = SIDES[side_name(side)].split()
    o = Image.new("RGBA", (24, 24))
    U, u = (t[3], t[1]) if coat == "team" else (C["J"], C["j"])
    for y, r in enumerate(DOWN.strip("\n").split("\n")):
        for x, c in enumerate(r):
            if c == ".":
                continue
            if kind == "rocket" and x == 4 and c == "1":
                c = "G"
            for k in (1, 2):
                if 11 + y + k < 24 and not o.getpixel((2 + x, min(23, 11 + y + k)))[3]:
                    o.putpixel((2 + x, 11 + y + k), (24, 20, 37, 96))
            o.putpixel((2 + x, 11 + y), H(t[int(c)] if c.isdigit() else U if c == "U" else u if c == "u" else C[c]) + (255,))
    return o


FACE = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"]
if __name__ == "__main__":
    rows = [
        [soldier("rifle", d, 0) for d in FACE],
        [soldier("rifle", d, 1) for d in FACE],
        [soldier("rifle", d, 3) for d in FACE],
        [soldier("rifle", d, 0, 0, "aim") for d in FACE],
        [soldier("rocket", d, 0, 1) for d in FACE],
        [fallen("rifle", 0), fallen("rocket", 1)],
    ]
    o = Image.new("RGBA", (24 * 8, 24 * len(rows)), (99, 199, 77, 255))
    for r, q in enumerate(rows):
        for i, m in enumerate(q):
            o.alpha_composite(m, (i * 24, r * 24))
    o.resize((o.width * 6, o.height * 6), 0).convert("RGB").save(sys.argv[1] if len(sys.argv) > 1 else "soldiers.png")
