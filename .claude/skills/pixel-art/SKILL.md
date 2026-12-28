---
name: pixel-art
description: Draw game-ready pixel art by measuring and checking instead of eyeballing - sprites, characters, vehicles, buildings, items, icons, effects and tiles, with animations and clean turns through eight directions. Has the rules, a drawing engine, blueprints, 3D guides, checks and export to Lumen `.sprite` files and PNG. Use this skill whenever somebody asks for a sprite, pixel art, a sprite sheet, an 8-direction or isometric-looking unit, a palette, or a tile or icon for a game, and also when existing pixel art looks blurry, noisy, flat, jittery, wobbly, lumpy, misaligned or out of scale, even if they never say "pixel art".
---

# Pixel art

At this size a single pixel changes a shape, so judging by eye goes wrong in ways that nobody can name: a barrel half a pixel off its center line looks "somehow off" from every side. So **measure first, draw second, and let programs look for what the eye misses.** Then look at the picture, because no program knows whether it is any good.

Three things decide everything else:

- **Every pixel has a job**: it is shape, edge, shadow or detail. If you can't say which, take it out.
- **Shape before detail.** A detail never rescues a weak shape. Don't begin a step before the one before it is right.
- **Good looks set the numbers.** Measuring is for keeping a good shape in all directions, not for making it simpler. If the exact version looks worse than the one before, go back and measure that one.

## Before you draw

Settle these and write them down. Look into the game first: its art, its tile size and its README often answer all of them. Ask only for what is left.

1. **Camera.** From the side, from the front, straight down, or from above at an angle? One camera for the whole game.
2. **Size of a person** in pixels. Everything else is measured by that.
3. **Directions and frames.** What turns, what turns by itself, what moves?
4. **Palette.** Use the one the game has. If it has none, begin with `scripts/palette.py`.
5. **What it stands on**, light or dark: that is where it has to be readable.

If the art is to stand beside art that exists, measure that art (`check.py` counts its colors) and follow it, also where it breaks a rule from here.

## Pick the way to draw

| What | How |
| --- | --- |
| Vehicles, and whatever is made of hard parts and turns | The engine: solids from numbers, drawn in eight headings. Read `references/engine.md` |
| Buildings, walls, gates, towers | The same engine, one heading. `scripts/examples/buildings.py` shows how |
| People, animals, plants, items, ground, and everything in a side view | Rows of letters: a letter for each pixel, so you see the shape in the text and can change one pixel. Read `references/small.md`, and begin with `scripts/examples/small_things.py`. `soldiers.py` beside it has people in eight directions |
| Explosions, smoke, fire, dust | Round puffs that are computed for each frame. `scripts/examples/effects.py` |
| Icons | Half the size or more: `shrink.py`, and then correct by hand. Smaller: draw it anew |

The engine's camera looks down at 30°. **The rules hold for every view; the engine's numbers only for that one.** For a side-scroller or a flat top-down game, use rows of letters, and leave out the ground shadow in a side view.

## The four steps

1. **Measure.** Side, front, top and back, with a center line. Give each part its place in numbers. For the engine: `blueprint.py`. For a person or an item: how high is the head, the body, the legs? Where is the middle?
2. **Model.** Only the largest simple solids, or a filled silhouette. Can you tell what it is? For the engine: `model.py` makes a page with a 3D model that can be turned.
3. **Planes.** One flat shade for each side that looks another way: tops light, sides darker. No outline, no detail. For the engine: `preview.py --steps`.
4. **Definition.** Outline, lit edges, contact lines, shadow, and a few details that somebody would look for.

**Show the picture after each step that changes how it looks**, and look at it yourself before you do. Keep the version before, and put both side by side: the newest isn't always the best. Shape is cheap to change at step 2 and expensive at step 4, and the person you draw for sees things that no check finds. With several things to draw, finish one, agree on it, and only then do the others in its manner.

## The rules, in short

`references/rules.md` has all of them with their reasons and numbers. Read its first half, up to *Patterns*, before you draw anything for the first time in a session, and then the part about what you draw.

- **Lines** are level, upright, 1:1, 2:1 or 3:1. Every step is as long as the last. Steps of a curve grow and shrink in order.
- **Outline**: one pixel of near black, around the whole thing and around a part that turns by itself. No doubled corners.
- **Light** comes from above and the left: tops lightest, walls that look left lit, walls that look right darkest. Never shade from the outline inwards, which makes everything a pillow.
- **Color**: four shades or fewer for a material, five for the color of the side. Darker shades are also bluer, warmer ones redder. White only for a glint.
- **Clusters**: patches of two pixels or more. A single pixel needs a reason. No anti-aliasing, no dithering.
- **Round things** are computed, not guessed.
- **One size for all.** A larger thing gets more plain surface, never larger pixels or a thicker outline.
- **Draw a pattern once and use it everywhere**: wheel, hatch, window, lamp, grille.
- **Clean isn't empty.** Between noisy and flat is *defined*: few details, but each one crisp.

## Look, then check

Run these from anywhere. They need Python 3.10 or later with Pillow and numpy (`pip install pillow numpy`).

```bash
S=<this folder>/scripts
python3 $S/preview.py out.png thing.png tank.sprite my_vehicles.py   # large, real size on four grounds, shape alone, beside a soldier
python3 $S/preview.py out.gif tank.sprite                            # every animation at its own speed: does anything jump?
python3 $S/preview.py out.png ground.sprite --tile                   # ground, laid beside itself
python3 $S/check.py thing.png my_vehicles.py --mark found.png        # single pixels, uneven steps, corners, center lines
python3 $S/blueprint.py my_vehicles.py folder                        # the plan, and the parts held against it
python3 $S/model.py my_vehicles.py model.html                        # a 3D model beside the sprite
```

What good numbers look like: single pixels under 1% for vehicles and buildings, and up to 4% for people and items of 16 pixels. No open outline, but for light and smoke. No line from `mirror`. *Uneven* never gets to 0, since round things have uneven steps: compare it with the version before. A number is a hint where to look. If the picture is right and the number isn't, keep the picture, and know why.

Then go through this list, with the picture open:

- [ ] Can you tell what it is when it is one flat color?
- [ ] Is it clear at its real size, on every ground it can stand on?
- [ ] Is each part on its center line, from the front and from the side?
- [ ] Turned through all directions: does nothing jump, wobble or change its size?
- [ ] Are all slopes even, and is the outline one pixel everywhere?
- [ ] Tops light, sides dark, edges lit?
- [ ] Can you name the job of each group of pixels?
- [ ] Next to a person, a wall and a tree: does it belong to the same world?

Write down what you see that is wrong, correct it, and look again. The first version is never the last.

## Hand it over

`sprite.py` writes Lumen's `.sprite`, which opens in Lumen Studio and loads with `new Sprite(path)`:

```python
from sprite import write
write("resources/blue/tank.sprite", {"drive right": [(im, 80), (im2, 80)], "drive down-right": [...]}, slices=[("base", 40, 60, 48, 24)])
```

For something new in a game that has sprites already, look at one of them first: `python3 $S/sprite.py old.sprite` prints its size, the names of its animations, durations and slices. Use the same, letter for letter, since the game asks for them by name. A vehicle made with the engine is written by `export()`, see `engine.md`. In a new game, names say what is seen: `walk right`, `aim down-left`. All frames have one size and one middle, or the thing jumps in the game. Shadows go onto a layer of their own. If the tools of `lumen mcp` are there, use `view_file` on the result and `check_game` on the game. For other engines, save PNG sheets without smoothing, and say how large a frame is.

Keep the script that drew it, if the project has a place for that: the next unit begins as a copy of this one.

## Pages to read

- `references/rules.md`: all rules, with numbers and reasons. Before drawing.
- `references/small.md`: creatures, items and ground made of letters, faces, movement, side views. Before drawing any of these.
- `references/engine.md`: how to draw with solids, step by step, with a whole small vehicle. Before using the engine.
- `references/lessons.md`: what was tried and thrown away, and what people said about it. Before you try something clever, and when somebody says "it looks off".
- `references/credits.md`: whose work may be used and how. Before taking pixels from anywhere.
