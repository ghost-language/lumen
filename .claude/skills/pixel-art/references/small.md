# Small things, made of letters

People, animals, items and ground of 8 to 32 pixels, in any view. You write the pixels as rows of letters, look, and change them. `scripts/examples/small_things.py` has a slime that hops, a potion and ground, in about 150 lines: begin with a copy of it.

- [How to](#how-to) · [Before the first row](#before-the-first-row) · [Shape](#shape) · [Faces](#faces) · [Moving](#moving) · [Turning to the left](#turning-to-the-left) · [Items](#items) · [Ground and tiles](#ground-and-tiles) · [Which rule gives way](#which-rule-gives-way)

## How to

```python
import sys; sys.path.insert(0, "<this skill>/scripts")
from palette import pic, outlined, grounded
from sprite import write

GEM = pic("""
...33...
..3443..
.344332.
34433221
.332211.
..3211..
...11...
""", side="blue")
gem = outlined(GEM)                                  # one pixel larger on each side
write("gem.sprite", {"idle": [(gem, 100)]})
```

- A letter is a color, a dot is empty. `0` to `4` are the color of a side, from dark to light: `"blue"`, `"red"`, or your own in `SIDES`. Steel is `x y z w v W`, wood and skin `B b K n k l`, sand and earth `S s H h`, leaves `D d e E`, purple `M m p P`, gold `r G g`, glass `C c`, a warm white `f`, the outline `o`.
- `extra={"P": "fff4be"}` gives a letter another color.
- `outlined()` draws the outline, or write it yourself with `o`. By hand you decide about every corner, so do that for things people look at.
- Count the rows and columns, not only by eye: a row that is one too short moves half of the picture. All rows have the same length.
- Draw what moves by itself, such as eyes, arms and feet, as pictures of their own, and lay them on with `alpha_composite`. Then a new pose is a new place, not a new drawing.

## Before the first row

1. **The box.** A thing of a 16 pixel tile game is 12 to 16 wide and high. Leave one or two rows free if it stretches.
2. **The foot.** Everything stands on the same last row, with its outline in it. In a side view that row touches the ground.
3. **Three numbers**: how high is the head or cap, the body, the feet? At this size the head has half or more.
4. **The silhouette**, filled with one letter. Look at it with `preview.py`. Can you tell what it is? Not yet? Then make what is typical of it larger: the cap of a mushroom, the neck of a flask, the ears of a rabbit.

## Shape

- Curves by rows: a round top of 14 pixels goes 6, 10, 12, 14, 14. The steps get smaller towards the side.
- Three or four shades. Light at the top left, dark at the bottom right, in patches that follow the form: on a ball the edges between shades are curves, too. A straight band makes a tube of it.
- The darkest row is at the bottom, above the outline. It gives weight.
- One glint of one to three pixels on what is wet, glass or metal. None on what isn't.

## Faces

They cost the most rounds, and people look there first.

- Eyes two pixels wide and two or three high, two pixels apart. Dark with white in the upper corner looks friendly. Two bars that lean to the middle look angry. A single dark row is closed.
- Leave one clear row between the eyes and anything that moves, such as a brim or a foot. If their outlines touch, both turn into a lump.
- Where it looks is where it goes: move the eyes one or two pixels to that side.
- No mouth at 16 pixels, unless it is what the thing is about.

## Moving

Exaggerate. A change of one pixel is a twitch, two or three are a movement.

- **Squash and stretch** what is soft: low and wide before it jumps and when it lands, tall and narrow on its way. It keeps its volume: two rows lower means two or more columns wider.
- **Idle**: long rests with something small in between. 500 to 700 milliseconds still, 110 for a blink, 220 for a breath.
- **Walk** with feet: together, apart, together, apart the other way. The body is a pixel lower when they are apart. Pull the foot that passes up into the body, so that two feet never become one lump.
- **In the air** nothing changes but the place. The game may move it instead: then don't raise it in the picture, too.
- **Defeated**: one picture that differs in its silhouette, not only in its eyes. Flat and wider than before, or upside down. If it is as wide as the frame already, make all frames wider.
- **An item** that waits floats by one or two pixels, 400 milliseconds each.

Look at it moving: `preview.py out.gif thing.sprite` plays every animation at its own speed.

## Turning to the left

A mirrored picture has its light on the wrong side. For a game where things turn all the time that is easily seen. If the body is the same on both sides, keep it and mirror only what faces somewhere: eyes, feet, weapon. If it isn't, mirror the shape and shade it again. Mirroring everything is fine only when the light comes from straight above.

## Items

- One clear thing, a bit larger than it would be. A potion is as high as a person's head and body.
- Its color says what it does. Keep that for the whole game: red is health, blue is mana.
- It has to stand out from the ground and from enemies, so give it an outline and the strongest colors.

## Ground and tiles

- **No outline around a tile**, or there is a line between each two. An edge where the ground ends may have one.
- **Quieter than what stands on it**: fewer shades, closer to each other, no black. Whoever plays has to see the enemy, not the grass.
- **The edges fit.** Row by row, the last column goes on in the first one. What goes over the right edge comes in at the left.
- **What stands out repeats.** One bright stone in a tile becomes a row of stones. Make three or four versions, one or two with nothing in them, and let the game mix them. Keep marks to two or three pixels in shades next to the ground's own.
- **Grass in a side view**: a light row on top, two to seven rows of green that hang down unevenly, a dark last pixel in each column, and one row of shade on the earth below. Under it goes a tile of plain earth.
- Look at it laid out, never alone: `preview.py out.png ground.sprite --tile`. `check.py ground.sprite --tile` compares the edge between two with what is inside: a number much larger than *inside* is a seam. From top to bottom that is right for grass, which only repeats sideways.

A game made with Lumen takes a PNG with all tiles, side by side, and a `.tiles` file beside it, which Lumen Studio makes when you create a map or a tileset from the image. It has the collision, and *auto tiles*: ground that picks its own edges and corners from its neighbors. Draw the pieces in one of the layouts that `docs/maps.md` in Lumen's repository lists.

## Which rule gives way

At this size the rules of `rules.md` get in each other's way. In this order:

1. The silhouette can be read.
2. The face can be read.
3. The outline is one pixel, with no doubled corners. Inside a neck or between two legs it may be two: there is no room for anything else.
4. Three planes of light.
5. Patches of two or more. Eyes, glints and the ends of a lit edge may be single.

And in a **side view** there is no ground shadow: it would lie inside the ground. The contact is the outline of the feet.
