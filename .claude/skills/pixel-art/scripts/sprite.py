"""Lumen's `.sprite` files: a ZIP with `sprite.json`, the finished `sheet.png`, and one PNG for each drawing.

python3 sprite.py tank.sprite                # its size, the names of its animations, durations and slices
python3 sprite.py tank.sprite out.png        # all its frames on one sheet
"""

import io
import json
import os
import sys
import zipfile
from collections import Counter

from PIL import Image

COLORS = ["#3e63dd", "#f08a1c", "#2fa75a", "#e5484d", "#8e4ec6", "#12a594", "#d6409f", "#978365"]


def png(im):
    b = io.BytesIO()
    im.save(b, "PNG", optimize=True)
    return b.getvalue()


def read(path):
    """what is in its JSON, and its frames"""
    with zipfile.ZipFile(path) as z:
        about = json.loads(z.read("sprite.json"))
        sheet = Image.open(io.BytesIO(z.read("sheet.png"))).convert("RGBA")
    w, h = about["width"], about["height"]
    n = max(1, sheet.width // w)
    return about, [sheet.crop((i % n * w, i // n * h, i % n * w + w, i // n * h + h)) for i in range(len(about["frames"]))]


def write(path, animations, slices=(), columns=8, shadow=True):
    """animations: {"walk right": [(picture, milliseconds), ...]}, all pictures of one size.
    slices: (name, x, y, width, height), such as the `base` a thing stands on or the `door` something comes out of.
    With `shadow`, what is half see-through goes onto a layer of its own, so that it can be changed in one place"""
    frames = [f for a in animations.values() for f in a]
    w, h = frames[0][0].size
    assert all(im.size == (w, h) for im, _ in frames), "every frame has to have the same size"
    columns = min(columns, len(frames))
    sheet = Image.new("RGBA", (columns * w, -(-len(frames) // columns) * h))
    layers = {"Shadow": [], "Body": []}
    files, known, seen = {}, {}, Counter()
    for f, (im, _) in enumerate(frames):
        im = im.convert("RGBA")
        sheet.paste(im, (f % columns * w, f // columns * h))
        body, below = im.copy(), Image.new("RGBA", im.size)
        for y in range(h):
            for x in range(w):
                p = im.getpixel((x, y))
                if shadow and 0 < p[3] < 255:
                    below.putpixel((x, y), p)
                    body.putpixel((x, y), (0, 0, 0, 0))
                elif p[3] == 255:
                    seen[p[:3]] += 1
        for name, part in (("Shadow", below), ("Body", body)):
            box = part.getbbox()
            if box:
                data = png(part.crop(box))
                file = f"cels/{known.setdefault(data, len(known) + 1)}.png"
                files[file] = data
                layers[name].append({"frame": f, "x": box[0], "y": box[1], "image": file})
    made, at = [], 0
    for i, (name, a) in enumerate(animations.items()):
        made.append({"name": name, "from": at, "to": at + len(a) - 1, "direction": "forward", "color": COLORS[i % 8]})
        at += len(a)
    light = lambda c: c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
    about = {
        "version": 1,
        "width": w,
        "height": h,
        "sheet": "sheet.png",
        "columns": columns,
        "frames": [{"duration": ms} for _, ms in frames],
        "animations": made,
        "slices": [dict(name=n, x=x, y=y, width=a, height=b, color=COLORS[i % 8]) for i, (n, x, y, a, b) in enumerate(slices)],
        "layers": [
            dict(id=i + 1, name=k, type="layer", visible=True, locked=False, opacity=255, blend="normal", linked=False, cels=v)
            for i, (k, v) in enumerate((k, v) for k, v in layers.items() if v)
        ],
        "palette": ["#%02x%02x%02x" % c for c in sorted((c for c, _ in seen.most_common(48)), key=light)],
    }
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in {"sprite.json": json.dumps(about, indent=2), "sheet.png": png(sheet), **files}.items():
            i = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))  # the same pictures always make the same file
            i.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(i, data)


def frames_of(path):
    """the pictures in a file: the frames of a `.sprite` or a GIF, or a PNG as one"""
    if path.endswith(".sprite"):
        return read(path)[1]
    im = Image.open(path)
    out = []
    for i in range(getattr(im, "n_frames", 1)):
        im.seek(i)
        out.append(im.convert("RGBA"))
    return out


if __name__ == "__main__":
    if len(sys.argv) < 3:  # only what is in it: what a new one for the same game has to be like
        about, F = read(sys.argv[1])
        print(f"{F[0].width} by {F[0].height} pixels, {len(F)} frames")
        for a in about["animations"]:
            ms = [f["duration"] for f in about["frames"][a["from"] : a["to"] + 1]]
            print(f"    {a['name']}: {len(ms)} frames, {', '.join(map(str, ms))} ms")
        for s in about.get("slices", ()):
            print(f"    slice {s['name']}: {s['width']} by {s['height']} at {s['x']}, {s['y']}")
        sys.exit()
    F = frames_of(sys.argv[1])
    w, h = F[0].size
    o = Image.new("RGBA", (min(8, len(F)) * w, -(-len(F) // 8) * h))
    for i, im in enumerate(F):
        o.paste(im, (i % 8 * w, i // 8 * h))
    o.save(sys.argv[2])
