"""Makes an icon from a large sprite: python3 shrink.py tank.png icon.png 38 41

Each pixel gets the color that most of what it stands for has, so no new color comes in, and all of it gets a new outline. The
outlines inside count for little, or dark seams would eat a picture this small. Up to half the size this works well. For
anything smaller, draw the icon by hand."""

import math
import sys

from PIL import Image

from palette import INK, outlined, rgb


def shrink(im, w, h, seam=0.45):
    """im made to fit into w by h, with its outline"""
    ink = rgb(INK)
    im = im.convert("RGBA")
    p = im.load()
    on = [(x, y) for y in range(im.height) for x in range(im.width) if p[x, y][3] == 255]
    x0, y0 = min(x for x, _ in on), min(y for _, y in on)
    x1, y1 = max(x for x, _ in on) + 1, max(y for _, y in on) + 1
    q = max((x1 - x0) / (w - 2), (y1 - y0) / (h - 2))
    W, H = round((x1 - x0) / q), round((y1 - y0) / q)
    a, b = (x1 - x0) / W, (y1 - y0) / H
    out = Image.new("RGBA", (W, H))
    for v in range(H):
        for u in range(W):
            votes, solid, full = {}, 0, 0
            for y in range(int(y0 + v * b), math.ceil(y0 + (v + 1) * b)):
                for x in range(int(x0 + u * a), math.ceil(x0 + (u + 1) * a)):
                    if not (0 <= x < im.width and 0 <= y < im.height):
                        continue
                    part = max(0, min(x + 1, x0 + (u + 1) * a) - max(x, x0 + u * a))
                    part *= max(0, min(y + 1, y0 + (v + 1) * b) - max(y, y0 + v * b))
                    full += part
                    if p[x, y][3] == 255:
                        c = p[x, y][:3]
                        solid += part
                        votes[c] = votes.get(c, 0) + part * (seam if c == ink else 1)
            if solid > full * 0.5:
                out.putpixel((u, v), max(votes, key=votes.get) + (255,))
    return outlined(out)


if __name__ == "__main__":
    shrink(Image.open(sys.argv[1]), int(sys.argv[3]), int(sys.argv[4])).save(sys.argv[2])
