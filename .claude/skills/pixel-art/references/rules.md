# The rules

They come from drawing a whole strategy game: three vehicles, five buildings, two kinds of soldiers, walls, icons and explosions, in two colors. The numbers are the ones that worked there. Take the ones that fit your game, and choose others once, for everything, where they don't.

- [Order](#order) · [Step four](#step-four-always-has-these-four) · [Camera](#one-camera-for-everything) · [Lines](#lines) · [Light](#light) · [Round things](#round-things) · [Color](#color) · [Clusters](#clusters) · [Patterns](#patterns) · [People](#people) · [Size](#one-size-for-everything) · [Vehicles](#vehicles) · [Buildings](#buildings) · [Effects](#effects) · [Motion](#motion)

## Order

| Step | What is there | Don't go on until |
| --- | --- | --- |
| 1 Measure | Side, front, top and back with a center line. Every part has a place in numbers | everything in the middle is on the line, exactly |
| 2 Model | Simple solids of those measures | it is a good shape from all sides, as a flat silhouette too |
| 3 Planes | One flat shade for each top, side and front | you see its form without a line |
| 4 Definition | Outline, lit edges, wheels, a few details | each detail has a reason |

## Step four always has these four

1. **Outline.** One pixel of near black (`181425`) around the sprite, and around a part that turns by itself, such as a turret. Black with a bit of blue sits better among colors than pure black.
2. **Lit edge.** One row of the lightest shade where a top ends and a side of two or more pixels begins.
3. **Contact line.** One row of shade at the foot of a part that stands on another. Without it, the part floats.
4. **Ground shadow.** Two rows straight below, half see-through. Never a long one to the side: it would have to turn when the thing doesn't, and it lands on neighbors.

## One camera for everything

It looks down at 30°, so a length that runs away from you is drawn half as long, because sin 30° is 0.5.

| Heading | On the ground | On the screen | 100 long is drawn |
| --- | --- | --- | --- |
| Right | 0° | level | 100 |
| Down right | 45° | 2 across, 1 down (26.565°) | 79 |
| Down | 90° | upright | 50 |

The other five are these, mirrored. **Eight headings are clean.** The ones between them need slopes such as 1 in 6, which are lumpy whatever you do.

- **Even on even, odd on odd.** A part on the center line is as many pixels wide as the thing under it, give or take two. Otherwise half a pixel is left over, and it sits beside the line.
- **One module.** Wheels, seams and vents repeat every 8 or 9 pixels, so they land on whole pixels in each heading: 9,0 then 6,3 then 0,4.5.
- **Test it with a program.** Center lines, steps and single pixels are easy to count and hard to see.

## Lines

- Slopes whose steps are all equally long: level, 3:1, 2:1, 1:1, 1:2, upright. Vehicles need only level, 2:1 and upright.
- A curve's steps get shorter and then longer, in order: 5 3 2 1 1 2 3 5. Not 5 2 3 1.
- No doubled corners: where a line turns, the pixels touch at their corners. An L is a dent.
- No anti-aliasing and no dithering. At this size both look like dirt, and the outline already separates it from the ground.

## Light

Three clearly different shades, one for each way a plane can look, and you see the form at once.

- **Tops** are lightest. **Walls that look left** are lit, **walls that look right** are darkest. The **edge** between a top and a wall is lightest of all.
- The light belongs to the world, not to the thing. When it turns, its shades change places.
- Three forms: a **box** has a shade for each plane. A **tube** has bands along its length, light on top. A **ball** has one light patch, above and to the left, and a dark rim below.
- **No pillow shading**, with dark all around and light in the middle. That is what makes things look like cushions.

## Round things

A wheel is a circle from the side, an ellipse at 45° and a bar from the front. Drawn by feel, wheels wobble when the thing turns.

- **A disc on a wall** gets as narrow as the wall does. Its height never changes.
- **A disc that lies flat**, such as a hatch, is always the same ellipse, twice as wide as high.
- **A tube** keeps its thickness in all headings. Only its length changes. Its ends are cut square to it.
- **The bright spot** is in the same place on all wheels, so nothing flickers while it drives.
- Rings inside each other share one middle, so all are odd or all even.

`disc()`, `rod()` and `post()` in `scripts/rounds.py` do this.

## Color

- **The side's color has five shades**: dark wall, wall, lit wall, top, lit edge.
  Blue `124e89 1e6dd5 0099db 32b8e8 9deff5`. Red `8c2433 c42c36 e23a43 eb646b f9b0a4`.
- **Everything else has four or fewer.** Two neighbors have to be different at real size, or one of them is wasted.
- **Shift the hue, not only the brightness.** Steel gets bluer as it gets darker, ore goes from yellow to red. Mixing black into a color makes mud.

| Material | Dark to light |
| --- | --- |
| Steel, concrete | `3a4466 5a6988 8b9bb4 c0cbdc` |
| Tracks, rubber: always the darkest | `181425 262b44 3a4466 5a6988` |
| Wood, skin, sand | `8a5040 c58a63 d1b392 ead4aa` |
| Ore, gold, hazard stripes | `be4a2f ef9734 ffcb52 ead4aa` |
| Glass | `0083c4 32dce8` |
| Leaves, grass | `265c42 3e8948 63c74d a8e061` |
| Purple | `4b2a63 7d3f98 a85cc4 dc9cea` |

- **White** is for one lit edge or a glint, nothing else.
- **The color of the side covers the largest part**, so you know from far away whose it is. Steel, glass and tracks are the same for all sides.

## Clusters

A cluster is a patch of one color. They are what you draw with, not pixels.

- Two pixels or more in a patch. A single one needs a reason: a glint, the end of a line, an eye.
- Two patches that nearly have the same color should be one.
- Clean isn't empty. *Noisy* has pixels without a job. *Flat* has a shape without planes or edges. *Defined* is between them: few details, all crisp.

Single pixels as a share of the sprite, before we counted them and after: tank 10.4% to 0.4%, buggy 21.5% to 0.8%, harvester 10.9% to 0.9%. That is most of the difference between "blurry" and "crisp".

## Patterns

Draw each once, and use it everywhere. The same wheel on everything makes a set of drawings one world.

- **Track**: links two pixels wide over a dark row. Two rows at the end that faces you.
- **Wheel**: dark ring, light disc, dark dot. True circles.
- **Hatch**: a plain round lid with a bright rim. No groove: it would be half a pixel wide.
- **Grille**: light and dark rows in turn, four at most.
- **Window**: one light row on top, then flat blue, or a few slanted bands on large glass.
- **Headlight**: the smallest circle that still has a ring.

Put detail where people look: the turret, the front, the load. Leave the rest plain.

## People

This is about soldiers seen from above at an angle. Creatures, faces and side views are in `small.md`.

13 pixels wide and 16 tall, in eight directions: five are drawn and three mirrored.

- The head is more than half of the height. That is where you see who it is and where they look.
- The rim of a helmet throws one row of shade on the face. From behind there is hair or the back of the helmet.
- The uniform has the color of the side. Skin, boots and weapon are the same for all.
- A walk is a stand, a step, a stand, the other step. The body is one pixel lower in each step. Nothing else has to move.
- The weapon points where the person looks, and is the only thing that stands out from the outline. Firing is two more frames: aim, and the same with the weapon pushed back by one pixel.

## One size for everything

A person is the measure. The hull of a tank is 46 long, about three and a half people wide. Larger things get more plain surface, not larger pixels: an outline is one pixel on all of them.

**Leave out what doesn't help.** A driver who looks out of a tank is a face and a hat at this size, and only covers the turret. Without one, you see at once where the gun points.

## Vehicles

- Hull and turret are two sprites, so the turret can aim by itself through the same eight headings. Both have the same middle. The turret throws its two rows of shadow on the hull.
- Tracks and wheels have four frames, each one pixel further, over links of two pixels. Then they begin again without a jump.
- **Give it character by its proportions**: a big turret on a short hull, a thick barrel with a heavy muzzle, large wheels with bright hubs, no plain box. Take one thing that is typical, and make it larger than it is.
- The front has to be plain from every side: the gun, the lamps, the windshield. A thing that is the same at both ends can't be steered.

## Buildings

- The same camera and shades. They never turn, so there are two large planes: a light roof and a darker front. What stands on the roof has a third.
- **You know each by its outline.** One tall thing says what it is, even as a flat shape: cooling towers, a round roof with a flag, tanks, chimneys, a crane.
- **A door fits what comes out.** A soldier is 13 wide and a tank 36, so the barracks' door is 14 and the factory's 42.
- **The roof has the side's color**, because it is the largest plane.
- **Break up a plain wall quietly**: a plinth, a seam at each cell, a vent, bolts, all in the wall's own shades.
- **Whole cells** of 16 pixels, such as 6 by 3. Only the foot has to fit. What is above stands over the cells behind.
- **Going up**: the ground, then bare walls, then the building behind a scaffold. **Damaged**: holes, cracks and soot in the wall's own darker shades. **A gate** sinks into the ground in four frames.

## Effects

- An explosion begins as a small white ball, is largest in the third frame, and then falls apart into smoke. Its colors go from white to yellow, orange, red and gray. Eight frames for a building, five for a shell.
- No outline on light. Smoke and dust have none either: they aren't things.
- Round puffs with even edges, not scattered pixels. A few sparks may be single.

## Motion

- All frames have one size and one middle.
- Few frames, each clearly different. Two poses that read are better than six that blur.
- How long a frame stands, in milliseconds: wheels 80, a walk 125, a large explosion 94, a small one 70, a muzzle flash 30, smoke 225, a flame 125.
- Look at it as an animation, not as a row: `preview.py out.gif thing.sprite` plays each at its own speed.

These rules also draw on what others teach: the tutorials on [Lospec](https://lospec.com/pixel-art-tutorials), *Creating Pixel Art* by cure, Derek Yu's pixel art tutorial, and Sam Keddy on outlines. We differ from most of them in one thing: outlines are near black everywhere, and not colored, because units have to stand out on any ground.
