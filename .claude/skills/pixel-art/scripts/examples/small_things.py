"""Things made of letters: a slime that hops, a potion, and ground that repeats. All are 16 by 16, seen from the side.

    python3 small_things.py folder       # slime.sprite, potion.sprite, ground.sprite

This is the file to begin from for people, animals, items and tiles. 0 to 4 are the color of a side, from dark to light, so one
drawing gives a blue slime and a red one."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from PIL import Image

from palette import pic
from sprite import write

# ---- a slime: one lump, two eyes, and all of its character in how it is squeezed ----
REST = """
................
................
................
................
................
.....oooooo.....
...oo443332oo...
..o4443333322o..
..o4433333322o..
.o333333333222o.
.o333333333222o.
.o333333333221o.
.o332222222211o.
.o322222221110o.
..o1111111100o..
...oooooooooo...
"""
LOW = """
................
................
................
................
................
................
................
................
....oooooooo....
..oo44333332oo..
.o444333333322o.
o43333333333222o
o33333333333221o
o33322222222211o
o11111111111000o
.oooooooooooooo.
"""
TALL = """
................
................
.....oooooo.....
....o443332o....
...o44333322o...
...o43333322o...
..o4333333322o..
..o3333333322o..
..o3333333332o..
..o3333333222o..
..o3333332221o..
..o3332222211o..
...o32222111o...
...o11111100o...
....oooooooo....
................
"""
EYES = pic("WW..WW|Wo..Wo|oo..oo")  # laid on afterwards, so that the slime can look to both sides
SHUT = pic("......|......|oo..oo")


def raised(im, by):
    """the same picture, higher: nothing else changes in the air"""
    o = Image.new("RGBA", im.size)
    o.paste(im, (0, -by))
    return o


def slime(side):
    def body(rows, x, y, eyes=EYES, look=1):
        """x, y: where the eyes are when it looks to the right. To the left only they are turned: the light stays where it is"""
        im = pic(rows, side)
        if look < 0:
            eyes, x = eyes.transpose(Image.Transpose.FLIP_LEFT_RIGHT), 16 - x - eyes.width
        im.alpha_composite(eyes, (x, y))
        return im

    def hop(look):
        low, tall, rest = body(LOW, 7, 11, look=look), body(TALL, 6, 6, look=look), body(REST, 6, 8, look=look)
        return [(low, 140), (tall, 60), (raised(tall, 2), 90), (raised(rest, 3), 90), (tall, 60), (low, 90), (rest, 120)]

    rest = body(REST, 5, 8)
    idle = [(rest, 700), (body(REST, 5, 8, SHUT), 110), (rest, 500), (body(LOW, 5, 11), 220)]
    return {"idle": idle, "hop right": hop(1), "hop left": hop(-1)}


# ---- a potion: glass, what is in it, one glint ----
POTION = """
................
......oooo......
.....oknnbo.....
.....oknnbo.....
.....oooooo.....
......ovwo......
......ovwo......
.....oovwoo.....
....o444332o....
...o44333322o...
..oW333333221o..
..oW333333221o..
..o3333332221o..
...o33322211o...
....oooooooo....
................
"""

# ---- ground: no outline around a tile, or there is a line between each two ----
HANGS = ["6554456765445667", "6544567654455676", "6556765445677656"]  # how far the grass hangs down. All begin and end alike
MARKS = [[(3, 10, "KK")], [(10, 12, "KKK"), (10, 11, "ss")], []]  # few of them, and one without any, since marks show what repeats


def ground(n):
    im = pic(["S" * 16] * 16)
    letters = {}
    for x, deep in enumerate(HANGS[n]):
        for y in range(int(deep)):
            letters[x, y] = "E" if y == 0 else "D" if y == int(deep) - 1 else "d" if y == int(deep) - 2 else "e"
        letters[x, int(deep)] = "K"  # the shade that the grass throws
    for x, y, row in MARKS[n]:
        letters.update({(x + i, y): c for i, c in enumerate(row)})
    for (x, y), c in letters.items():
        im.putpixel((x, y), pic([c]).getpixel((0, 0)))
    return im


if __name__ == "__main__":
    to = sys.argv[1] if len(sys.argv) > 1 else "."
    write(os.path.join(to, "slime.sprite"), slime("blue"), [("base", 2, 12, 12, 4)])
    potion = pic(POTION, "red")
    write(os.path.join(to, "potion.sprite"), {"float": [(potion, 400), (raised(potion, 1), 400)]})
    write(os.path.join(to, "ground.sprite"), {f"grass {i + 1}": [(ground(i), 100)] for i in range(3)})
