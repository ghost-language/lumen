# Particles

A `.particles` file is an effect made of many small shapes or images, such as fire, smoke, rain or an explosion. Create
one with *New Particles…* in the command palette (⌘K). On Windows and Linux, use Ctrl instead of ⌘.

The effect plays while you edit it, drawn the way a game draws it. The buttons at the top replace it with a template, such as
*Fire* or *Snow*. ⌘Z goes back to what you had.

## The preview

Drag the circle to move the emitter, which shows how the effect looks when it follows something. Drag anywhere else to
pan. Zooming works [as everywhere](files.md#zoom-and-pan). The button at the top right changes the background.

If *Rate* is 0, the effect is a single burst, and the preview repeats it.

## Over lifetime

The panel below the preview shows how a particle changes from the moment it appears to the moment it disappears. The curve is its
size, and the gradient below is its color and opacity.

- **Double-click** the curve or the gradient to add a point.
- **Drag a point** to move it.
- **Click a color** to change it.
- **Right-click a point** to delete it.

The fields above the curve have the exact values of the selected point.

## Images and sprites

Choose an image or a sprite under *Image*. Particles then show it instead of a shape. An image is copied into the
`.particles` file, which is then complete on its own. A sprite stays a file of its own, so you can go on drawing it. If a sprite has more
than one frame, *Playback* sets how particles go through them:

| Playback | |
|---|---|
| Loop | Plays the animation over and over |
| Once Over Lifetime | Plays it once, from the first frame to the last, however long the particle lives |
| Random Frame | Each particle keeps one frame, chosen at random |

*Random Frame* is useful for variety: draw a few leaves, coins or bits of debris as the frames of one sprite.

The colors of the gradient tint the image. White shows it as it is.

## Sub-emitters

With a sub-emitter, another effect appears wherever a particle ends. This is how a firework works: the rocket is one effect, and its
sparks are another.

1. Create an effect for the sparks. Its *Burst* is how many appear each time. Its *Rate* isn't used.
2. Create an effect for the rocket, and choose the sparks under *Sub-emitter*.

The preview plays both. The pencil beside the list opens the sub-emitter to edit it, and the rocket's preview updates when you save it.
In a game, load only the rocket. A sub-emitter can have a sub-emitter of its own.

## Settings

| Setting | |
|---|---|
| Blend mode | *Add* makes overlapping particles brighter, for fire and light. *Normal* suits smoke, snow and images. |
| Size variation | How much smaller than the curve a particle can be |
| Rate | New particles per second |
| Burst | How many particles `emit()` creates |
| Lifetime | How long particles live. Each gets a time between the two. |
| Area | The size of the area where particles appear |
| Limit | The most particles at a time |
| Sub-emitter | Another effect that appears where each particle ends |
| Direction and spread | Where particles go. Drag the dial, and hold ⇧ to snap to 15°. |
| Speed | How fast they start, in pixels per second |
| Gravity | Pulls particles to the right (X) and down (Y). Negative values pull left and up. |
| Drag | Slows particles down |
| Turbulence | How strongly swirling air pushes particles around. It makes smoke, fire and magic look natural. |
| Swirl size | How large the swirls are. Small ones scatter particles, and large ones carry them along together. |
| Trail | How long the path behind each particle stays visible, and how wide it is compared with the particle |
| Angle and spin | How particles are rotated at the start, and how fast they turn |

Drag a number left or right to change it.

## Keyboard shortcuts

| Shortcut | |
|---|---|
| Space | Play or pause |
| R | Restart |
| B | Emit a burst |
| Delete | Delete the selected point |

## In a game

```ghost
import canvas, { Particles } from "lumen:canvas";

let fire = new Particles("resources/fire.particles");
let explosion = new Particles("resources/explosion.particles");

function load() {
    fire.setPosition(400, 300);
}

function mousepressed(x, y) {
    explosion.setPosition(x, y);
    explosion.emit();
}

function update(dt) {
    fire.update(dt);
    explosion.update(dt);
}

function draw() {
    fire.draw();
    explosion.draw();
}
```

Save the effect while the game runs, and the game shows the change right away. To change single settings in code, pass them as well:
`new Particles("resources/fire.particles", { rate: 20 })`. See the reference for `Particles`.

## The file format

The file is JSON. It has the names of the reference, and leaves out what has its default. Angles are in radians.

```json
{
  "format": "lumen-particles",
  "version": 1,
  "shape": "glow",
  "rate": 140,
  "sizes": [[0, 20], [0.3, 26], [1, 4]],
  "colors": ["#ffd97a80", "#d2301a50", "#40101000"],
  "blendMode": "add"
}
```
