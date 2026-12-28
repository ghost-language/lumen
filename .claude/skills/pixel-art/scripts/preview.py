"""Puts pictures where you can judge them: large, at their real size on four grounds, as a flat shape, and beside a soldier.

python3 preview.py out.png tank.sprite potion.png            # pictures and sprites
python3 preview.py out.png my_vehicles.py                    # every vehicle in it, in its eight headings
python3 preview.py out.png my_vehicles.py --steps            # its planes, and then the finished picture
python3 preview.py out.png grass.sprite --tile               # laid beside itself, all its pictures mixed
python3 preview.py out.gif hero.sprite                       # all its animations, each at its own speed
python3 preview.py out.gif my_vehicles.py                    # turning on the spot
"""

import argparse
import os
import random
import sys

from PIL import Image, ImageDraw, ImageFont

from palette import INK, rgb
from sprite import frames_of, read

GRASS, DIRT, SKY, NIGHT = (99, 199, 77), (228, 166, 114), (139, 199, 230), (38, 43, 68)
PAPER, TEXT = (52, 58, 84), (222, 228, 240)


def large(im, k):
    return im.resize((im.width * k, im.height * k), Image.Resampling.NEAREST)


def on(ground, im, k=1):
    o = Image.new("RGBA", im.size, ground + (255,))
    o.alpha_composite(im)
    return large(o, k)


def shape(im):
    """only the outline of it, filled: can you still tell what it is?"""
    o = Image.new("RGBA", im.size, (255, 255, 255, 255))
    o.paste(rgb(INK) + (255,), (0, 0), im.getchannel("A").point(lambda a: 255 if a == 255 else 0))
    return o


def tidy(F):
    """the same window onto every frame, as small as it can be"""
    B = [b for b in (im.getbbox() for im in F) if b]
    box = (min(b[0] for b in B) - 2, min(b[1] for b in B) - 2, max(b[2] for b in B) + 2, max(b[3] for b in B) + 2)
    return [im.crop(box) for im in F]


def ground_for(F):
    """grass, unless the picture is as green as that itself"""
    return SKY if any(GRASS + (255,) in {c for _, c in im.getcolors(1 << 24) or ()} for im in F) else GRASS


def soldier():
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "examples"))
    import soldiers

    return soldiers.soldier("rifle", "S")


def label(d, at, text, room, size=18):
    font = ImageFont.load_default(size)
    while text and d.textlength(text, font=font) > room:
        text = text[:-1]
    d.text(at, text, font=font, fill=TEXT)


def block(name, animations, zoom, width, man):
    """animations: (name, frames, milliseconds)"""
    F = tidy([im for _, f, _ in animations for im in f])
    names = {}
    for a, f, _ in animations:
        names[sum(len(q) for _, q, _ in animations[: len(names)])] = a
    w, h = F[0].size
    k = zoom or max(2, min(12, 176 // max(w, h)))
    n = max(1, min(len(F), (width - 16) // (w * k + 8)))
    cell = h * k + (30 if len(animations) > 1 else 8)
    top = 34 + -(-len(F) // n) * cell
    real = F + ([man.crop(man.getbbox())] if man else [])
    strip = max(im.height for im in real) * 2 + 12
    o = Image.new("RGB", (width, top + 2 * strip + h * 2 + 30), PAPER)
    d = ImageDraw.Draw(o)
    label(d, (12, 8), f"{name}   {w - 4} x {h - 4}, {k} times as large. Below: real size, twice that, and the shape alone", width)
    ground = ground_for(F)
    for i, im in enumerate(F):
        x, y = 8 + i % n * (w * k + 8), 34 + i // n * cell
        if len(animations) > 1:
            if i in names:
                label(d, (x + 2, y + 1), names[i], w * k, 15)
            y += 22
        o.paste(on(ground, im, k), (x, y))
    half = (width - 24) // 2
    for i, g in enumerate((GRASS, SKY, DIRT, NIGHT)):
        x0, y0 = 8 + i % 2 * (half + 8), top + i // 2 * strip
        d.rectangle((x0, y0, x0 + half - 1, y0 + strip - 5), fill=g)
        x = x0 + 6
        for size in (1, 2):
            room = x0 + (half * 2 // 5 if size == 1 else half)
            for im in real:
                if x + im.width * size < room:
                    im = large(im, size)
                    o.paste(im, (x, y0 + strip - 10 - im.height), im)
                    x += im.width + 4
            x = max(x + 10, x0 + half * 2 // 5)
    x = 8
    for im in F:
        if x + w * 2 < width:
            o.paste(large(shape(im), 2), (x, top + 2 * strip + 6))
            x += w * 2 + 8
    return o


def stacked(parts, width):
    out, y = Image.new("RGB", (width, sum(o.height for o in parts)), PAPER), 0
    for o in parts:
        out.paste(o, (0, y))
        y += o.height
    return out


def laid(name, animations, zoom, width):
    """ground beside itself: only the first picture, which shows what repeats, and then all of them mixed"""
    F = [im for _, f, _ in animations for im in f]
    w, h = F[0].size
    k = zoom or 3
    nx, ny = (width // 2 - 12) // (w * k), max(4, 288 // (h * k))
    o = Image.new("RGB", (width, ny * h * k + 44), PAPER)
    label(ImageDraw.Draw(o), (12, 8), f"{name}   the first picture alone, and then {len(F)} mixed", width)
    dice = random.Random(3)
    for half in (0, 1):
        g = Image.new("RGBA", (nx * w, ny * h), SKY + (255,))
        for y in range(ny):
            for x in range(nx):
                g.alpha_composite(dice.choice(F) if half else F[0], (x * w, y * h))
        o.paste(large(g, k), (8 + half * width // 2, 36))
    return o


def moving(things, path, zoom=4):
    """everything beside each other, each at its own speed"""
    rows = []
    for name, animations in things:
        F = tidy([im for _, f, _ in animations for im in f])
        for _, f, ms in animations:
            rows.append((F[: len(f)], ms))
            F = F[len(f) :]
    n = max(1, min(len(rows), 1200 // (zoom * max(F[0].width for F, _ in rows))))
    W, H = max(F[0].width for F, _ in rows), max(F[0].height for F, _ in rows)
    end = max(1600, max(sum(ms) for _, ms in rows))
    times = {0}
    for _, ms in rows:
        t = i = 0
        while t < end:
            t += max(20, ms[i % len(ms)])
            i += 1
            times.add(min(t, end))
    times, out = sorted(times), []
    for t in times[:-1]:
        o = Image.new("RGBA", (W * n, H * -(-len(rows) // n)), GRASS + (255,))
        for i, (F, ms) in enumerate(rows):
            left, j = t % sum(ms), 0
            while left >= ms[j]:
                left -= ms[j]
                j += 1
            o.alpha_composite(F[j], (i % n * W, i // n * H + H - F[j].height))
        out.append(large(o.convert("RGB"), zoom).quantize(128, dither=Image.Dither.NONE))
    out[0].save(path, save_all=True, append_images=out[1:], duration=[b - a for a, b in zip(times, times[1:])], loop=0)


def things_of(paths, steps=False, side=0):
    out = []
    for path in paths:
        name = os.path.basename(path)
        if path.endswith(".py"):
            import parts

            parts.load(path)
            for k in parts.KINDS:
                if steps:
                    out.append(
                        (
                            f"{k}: planes, then definition",
                            [("", [f(k, d) for d in (0, 2, 4, 10) for f in (parts.planes, parts.whole)], [260] * 8)],
                        )
                    )
                else:
                    out.append((k, [("", [parts.whole(k, d, side=side) for d in parts.EIGHT], [260] * 8)]))
            if not parts.KINDS:
                sys.exit(f"{name} makes no vehicle known with `vehicle()`. Give the pictures or sprites that it saves instead")
        elif path.endswith(".sprite"):
            about, F = read(path)
            ms = [f["duration"] for f in about["frames"]]
            A = [(a["name"], F[a["from"] : a["to"] + 1], ms[a["from"] : a["to"] + 1]) for a in about["animations"]]
            out.append((name, A or [("", F, ms)]))
        else:
            F = frames_of(path)
            out.append((name, [("", F, [120] * len(F))]))
    return out


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("out")
    a.add_argument("what", nargs="+")
    a.add_argument("--zoom", type=int, help="how many times as large")
    a.add_argument("--steps", action="store_true", help="the planes of a vehicle beside the finished picture")
    a.add_argument("--tile", action="store_true", help="it is ground: lay it beside itself")
    a.add_argument("--side", type=int, default=0, help="0 blue, 1 red")
    a.add_argument("--no-soldier", action="store_true", help="for art of a game with another size")
    a = a.parse_args()
    T = things_of(a.what, a.steps, a.side)
    if a.out.endswith(".gif"):
        moving(T, a.out, a.zoom or 4)
    elif a.tile:
        stacked([laid(*t, a.zoom, 1600) for t in T], 1600).save(a.out)
    else:
        man = None if a.no_soldier else soldier()
        stacked([block(*t, a.zoom, 1600, man) for t in T], 1600).save(a.out)
