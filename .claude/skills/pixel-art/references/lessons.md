# What we learned the hard way

From making the art of [the strategy game in Lumen's examples](https://github.com/ghost-language/lumen/tree/main/examples/70_rts). Its owner looked at every round and said what was wrong. Each row here happened.

## What was said, and what it was

| Somebody says | What it was | What helped |
| --- | --- | --- |
| "Round 2 lost a lot of definition and is just blurry, flat and inconsistent" | "Three or four flat shades" was taken for the whole rule, and everything was smoothed. Highlights, panel lines and edges went with the noise | Go back to the version that was liked. Correct only the pixels that are wrong, and sharpen the detail that is there |
| "A lot of your art feels noisy. Pixels should be placed with purpose" | The pictures came out of a small 3D renderer, so nobody decided where a pixel goes | Block, planes, definition, detail. Count the single pixels |
| "Something is off about their dimensions, angles are inconsistent" | Each direction had been corrected by itself to get clean lines. So the camera looked down at 43°, 48° or 30°, and things were 13% larger on the diagonals | One camera and one set of numbers for all directions |
| "Still off, there's jitter. Don't eyeball it, create tooling" | Shapes were sampled, and then a pass "cleaned" pixels by looking at their neighbors | A template with exact slopes, flat planes locked to it, and a checker that reads the finished pixels |
| "Circles and cylinders are off between angles" | Wheels only got narrower as they turned, but a circle on a slanted wall slants too. The hatch was an octagon that turned | Give a radius, and compute the circle for each heading |
| "The in-between angles look the roughest" | At 26.57° and 63.43° the cut corners fall on slopes of 1:6 and 3:2, which have no even steps | Eight headings, and no others |
| "This part is a jumbled mess. I'm not sure what it's supposed to be" | A drum and a sleeve around the barrel: two curved parts in the same blue, side by side | One part with one clear job. If you can't name it, nobody can |
| "The alignment of parts is off" | A barrel 5 pixels wide on a body of 36. It can't be in the middle | Blueprints, even on even, and a check that each part is its own mirror image |
| "The front window is missing from the side view" | It had been hidden, because it came out as a dark slit | Correct the shape, so that it can be seen: glass that wraps around the corner |
| "Shapes don't look right. The previous versions looked better" | See below | See below |

When you hear one of these, don't add detail. Go back to the step where it went wrong, which is nearly always the shape or the planes.

## Good looks set the numbers, not the other way around

The blueprints made everything line up, and made it worse: to get there, sloped sides became straight, the turret a tall block and the barrel short. What had been liked, a **"bubbly" feel**, was gone. The way out was to go back to the shapes of an earlier version and to measure *those*.

So a plan is for finding out why something good is a bit off. It is no reason to make a shape simpler. When you measure, compare with the version that was liked, side by side, and ask which is better.

What "bubbly" is, from the examples that were sent: a **big turret on a short hull**, a thick barrel with a heavy muzzle, tapered bodies with cut corners and no plain box, tracks that curve up at both ends, large wheels with bright hubs, and one light line along every bend. It is about proportions. It isn't soft shading, and it isn't round blobs.

## What was tried and thrown away

- **32 directions, then 16.** Smoother in theory. But each heading between the eight clean ones is rougher than its neighbors, and that is what you notice while it turns.
- **Rendering a model and shrinking it.** The shapes are right and every edge is mush. A model is good for looking at: it showed a missing headlight and a turret without a shaded side.
- **Cleaning up by program afterwards.** Nudging pixels by their neighbors makes jitter. Draw it right, and let programs only find what is wrong.
- **Light that turns with the vehicle.** The same wall changed its brightness.
- **People looking out of vehicles.** They were in the way of the turret.
- **Posts on every piece of a wall.** Only where walls meet: a long wall is then one calm line.
- **Art packs from elsewhere.** Nothing had the right view, size and manner at once.

## How to work with somebody on it

- **Show pictures early and often**: large, at real size, and in the game. Describe less.
- **Keep every version, and put them side by side with letters.** "C for the tank, E for the harvester" is easy to say, and "something is off" is hard to act on. The newest isn't always the best.
- **One thing first.** Agree on the vehicles, then draw the buildings in their manner.
- **Ask for examples of what they like**, and say what you take from them: proportions, how many shades, where the light is. To learn from one, you may copy it pixel by pixel for yourself. That copy stays out of the game, the repository and this skill.
- **When the same thing is wrong for the second time, build a tool for it.** Circles, center lines and single pixels each went back and forth until a program did them.
