# Drawing with solids

You write down a thing in numbers, and the engine draws it in each heading so that its edges run along clean slopes and begin on whole pixels. Use it for vehicles, buildings, machines, ships, crates: whatever has flat plates, boxes and tubes.

- [Where things are](#where-things-are) · [A small vehicle, whole](#a-small-vehicle-whole) · [Slices](#slices) · [Round parts](#round-parts) · [Things on walls](#things-on-walls) · [Colors by letter](#colors-by-letter) · [Buildings](#buildings) · [When it looks wrong](#when-it-looks-wrong) · [Which file does what](#which-file-does-what)

## Where things are

`a` runs along the length, the front is positive. `c` runs across, `z` is up. The middle of the ground under it is 0,0,0, and one unit is one pixel seen from the side. A heading is a number from 0 to 15 around the compass. `EIGHT` has the clean ones: 0 right, 2 down right, 4 down, 6 down left, 8 left, 10 up left, 12 up, 14 up right.

A tank is 45 long, 36 wide and 29 high, a soldier 16 high. Repeat things every 9 units (`M`).

## A small vehicle, whole

```python
import sys; sys.path.insert(0, "<this skill>/scripts")
from parts import *

def truck(m=0):                                                   # m is the step of the tires, 0 to 3
    s = Shape()
    tires(s, (-13, 13), 8, 13, 5, m)                              # wheels at 13 and -13, from 8 to 13 across, with the radius 5
    s.on("bed").slice(5, 12, box(-20, 6, -10, 10), "steel")       # from z 5 to z 12
    s.on("cab").slice(5, 13, box(6, 20, -10, 10, cut=3), "team", own=1, rim=False)
    glass = lambda a, c, z, kind, x, w: "win" if kind == "front" and 14 <= z < 18 and abs(c) < 8 else None
    s.slice(13, 19, box(6, 20, -10, 10, cut=3, to=(6, 0, 0, 0)), "team", own=1, skin=glass)
    for q in (-1, 1):
        lamp(s, 19, q * 6.5, 9)                                   # a lamp is an odd number of pixels wide, so it needs the half
    return s

vehicle("truck", truck)
```

Save it as a file, and then:

1. `blueprint.py truck.py out` and look at `blueprint_truck.png`. Is everything where it belongs?
2. `model.py truck.py model.html`, or `preview.py --steps`. Is it a good shape?
3. `preview.py out.png truck.py`, and look at all eight. Then `check.py truck.py`.
4. Change the numbers, and go back to 1.

With a turret: `vehicle("tank", hull, turret, gun, height, mount)`. `turret` is a function that answers a `Shape` around its own middle, `gun` is `dict(parts=[(from, to, radius, colors), ...], cap=[...])`, `height` is how high the gun lies, and `mount` is how far in front of the middle of the hull it turns. `whole(name, heading, turned)` draws all of it, `hull()` and `top()` one of them.

**To hand it over**, `export("tank", "resources/blue/tank.sprite", "blue")` writes what the game of `examples/70_rts` reads: `drive right`, `drive down-right` and so on with the four steps of the tires, `turret right` and so on, all in one size, and a slice `base` around the middle of the ground. Call it once for each side. The game turns the turret by itself, so it has to know its `mount`, too: in `data.gs`, for each unit.

`examples/vehicles.py` has three finished ones. Begin with the one that is most like yours.

## Slices

`s.slice(z0, z1, planes, material)` is a plate between two heights. `box(a0, a1, c0, c1)` makes the planes:

- `cut` and `back` cut the corners at the front and at the back at 45°.
- `to=(front, back, left, right)` is how far each side leans in towards the top. A plate may lean ⅓, ½, 1, 2 or 3 for each unit up, and the engine refuses others, since their edges can't be clean. So 4 high and leaning 4 is fine, 4 high and leaning 3 isn't.

And `slice` takes:

- `own=1` for a part with an outline of its own against others. Parts with the same number have none between them.
- `rim=False` for no lit edge on top: use it where another slice of the same part goes on above.
- `skin=lambda a, c, z, kind, x, w` paints walls: `kind` is `front`, `back`, `side` or `cut`, `x` the pixel along the wall and `w` how many pixels a module is there: 9 where you look straight at the wall, fewer where it is turned, and 0 on the front and the back seen from the side. `z` is a whole number, `a` and `c` aren't, so ask for a thin line with a range: `3 < abs(c) < 4.2`. Answer a letter, or `None` for the shade it has. `"win"` is glass with bands and a frame. Seams: `"0" if kind == "side" and x % w == 0`.
- `top=lambda a, c, x` does the same for the top.

Materials are `team`, `steel`, `dark`, `rubber`, `gold`, `ore` and `glass`. Each is five letters: edge, top, and walls from lit to unlit. `MAT["wood"] = "lhknK"` adds one.

`s.on("name")` says which part everything after it belongs to. Give each part its name: the blueprint, the colors of the check and `mirror` all go by it.

## Round parts

- `lying(s, axis, a, c, z, L, r)`: a tube along the length (`"a"`, or `"-a"` to the back) or across (`"c"`, `"-c"`). `cols` are its bands from light to dark, `cap` the rings on its end: `[(None, "o"), (1.7, "lGG")]` is a dark ring with a lamp in it.
- `standing(s, a, c, z, h, r)`: a drum whose top is at z.
- `tires`, `belts`, `lid`, `lamp`, `exhaust`: made of these, and the same on everything. The step `m` moves the tread. Seen from the side only the rim of a tire changes, which is enough at the speed of a game.

How wide a circle gets: a radius of 2 gives 4 pixels, 2.4 gives 5, 3 gives 6, 3.5 gives 7, 4 gives 8, 4.5 gives 9, 5.5 gives 11. Take an even one on an even plate and an odd one on an odd plate, or it can't be in the middle.

A drum of `standing` is drawn in front of whatever hangs over it, because it answers its own top as its height everywhere. A turntable under something large belongs to the hull, not to the turret.

Circles of any size are searched for once: the pixels whose steps are most even. That takes a moment the first time, and is kept in the folder for temporary files.

## Things on walls

- `spot(s, name, a, c, z, wall, radii, art, on)`: a round flat thing. `round_("c", (4.5, "o"), (3.7, "vwz"))` makes the art, for a side wall. Use `"a"` for the front and the back.
- `flat(s, name, a, c, z, wall, w, h, art, on)`: art is digits, such as `"07"`, rows of letters such as `"xzx|xzx"`, or a list of such pictures, from straight on to further and further turned.
- `on` says which slices it may lie on, so that it never hangs over an edge: `last(s, 2)` are the last two.

## Colors by letter

`0` to `4`: the side, from dark wall to lit edge. `o` outline. `x y z w v W`: from dark steel to white. `B b K n k l`: from dark leather to skin. `S s H h`: sand and paving. `r G g`: ore, from red to yellow. `C c`: glass. All are in `BASE` in `palette.py`. For another game, change them there: everything follows.

## Buildings

They have one heading, `FRONT`, and a picture of their own size: `with draft.canvas(w, h, (x, y)): draw(shape, FRONT, side)`. `examples/buildings.py` has walls with windows (`dress`), doors (`portal`), stacks, fans, tanks and crates, and also what is under construction (`rising`), damaged (`hurt`) or a gate that sinks.

## When it looks wrong

- **One heading is lumpy.** A leaning plate meets a corner that is cut. Make both lean the same, or change the cut by one.
- **A part is a crumb** (`check.py` says so): from some side only a few pixels of it show. If they look like dirt, let it stand out by two more, or take it away. If it is only hidden behind something else, leave it: the finished tanks have some, too.
- **It is beside the center line** (`mirror`). Its width is odd and the thing under it even, or the other way around. For a pair, such as lamps, move both by half a unit: 6.5 instead of 6.
- **Something has to tilt**, such as a launcher, a crane or a ramp. Make it of two slices. The front leans out and the back leans in below, and the other way around above, both by 3 or by ⅓: then it points up at 1 in 3, and its edges are level or at 45° on the diagonals. Its top is a wall to the engine, of the kind `back`, so color it with `skin`, lit edge included.
- **A flat strip shows on a ridge** where two slices meet, on the diagonals only. Give the upper one a `top=` in the same colors.
- **It looks like a stack of boxes.** Give the body two slices, an upright one and a leaning one. Cut its corners, and make what is typical of it larger: the turret, the wheels, the load.
- **It looks flat.** The top and the wall have the same shade, or the edge between them isn't lit.
- **It doesn't fit in the picture.** `W, H, O` in `draft.py` say 112 by 112. Draw larger things in `draft.canvas()`.

## Which file does what

| File | What it has |
| --- | --- |
| `palette.py` | Colors by letter, `pic()` for rows of letters, `outlined()`, `grounded()` |
| `draft.py` | The template: headings, slices, shading, lit edges, outline, shadow |
| `rounds.py` | Even circles, tubes and drums |
| `parts.py` | Wheels, tracks, lamps and hatches, and how a vehicle is put together |
| `solids.py`, `blueprint.py`, `model.py` | The same numbers as a plan and as a 3D model |
| `preview.py`, `check.py` | Looking and checking |
| `sprite.py`, `shrink.py` | `.sprite` files, icons |
| `selftest.py` | Draws all examples and compares them with how they were. Run it after changing the engine |
