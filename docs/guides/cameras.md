# Cameras and large worlds

How to move, turn and scale what is drawn, and what makes drawing fast.

## Coordinates

The origin is the top-left of the window, x to the right and y down. Every
coordinate passed to the canvas goes through the transform on top of the
transform stack, which is how cameras and zoom work.

```ghost
import "lumen:canvas";
import { Sprite } from "lumen:image";
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");
let hero = new Sprite("hero.sprite");
let place = { x: 200, y: 120 };

function draw() {
    canvas.push();                 // remember where drawing goes
    canvas.translate(canvas.width / 2, canvas.height / 2);
    canvas.scale(3);               // every pixel is three
    canvas.translate(-place.x, -place.y);

    village.draw();                // in the world
    hero.draw(place.x, place.y);

    canvas.pop();                  // on the screen again
    canvas.print("Score", 20, 20); // stays where it is
}
```

This camera follows the hero, who is always in the middle: read from the last `translate` to the first, the hero is
moved to 0, 0, then everything is made larger, and then it is moved to the middle of the window.

Transforms **compose**: `canvas.scale(2)` after `canvas.scale(3)` gives 6x, it
does not replace the 3x. `canvas.push("all")` also saves the color, line width,
point size, blend mode, and scissor, and `canvas.pop()` restores them.

`canvas.toWorld(x, y)` and `mouse.getWorldPosition()` map a screen position back
through the current transform, which is how a game finds what the player clicked
on while a camera is active.

`canvas.getVisible()` goes the other way and reports `[x, y, width, height]`:
the region of the current coordinate space that is on screen. A game with a
world larger than the window uses it to loop over only the part of the world the
player can see, without having to redo the camera's arithmetic itself.

```ghost
import "ghost:math";
import "lumen:canvas";

function visibleColumns(tileSize, columns) {
    let [left, _, width] = canvas.getVisible();
    let first = math.max(0, math.floor(left / tileSize));
    let last = math.min(columns - 1, math.ceil((left + width) / tileSize));
    return [first, last];
}
```

A `Tilemap` does so by itself.

## What makes drawing fast

Sprites are not handed to the GPU one at a time. Consecutive draws that share a
texture, blend mode, shader, and scissor box are collected into a single call, and any
sprite whose transformed corners fall entirely off screen is dropped before it
gets that far. A tilemap drawing a few thousand tiles from one tileset costs one
call, not a few thousand.

Two things are worth knowing, because both are visible from Ghost:

**A primitive between two sprites ends the batch.** Batching only ever merges
draws with the ones immediately before them, because reordering them would put
sprites through each other. Drawing a rectangle between every two sprites is
therefore correct but slow. Drawing the sprites together and the primitives
together is the same picture for a fraction of the calls.

**Changing texture ends it too**, but less often than it seems. Lumen packs small
images into one large texture, so sprites from several files usually still draw
together. Large images, and images with `setFilter("linear")`, have a texture of
their own.

Neither is something a game has to manage, and neither changes what is drawn —
they are the two things that decide whether a frame is one call or a thousand.

As a measure, moving and drawing 10,000 sprites from Ghost takes about 2 ms of each
frame on one core of a server, out of the 16 ms that 60 frames a second allow.

Loading the same file twice hands back the same image rather than uploading a
second copy of it, and `clip()` reuses the view it made for a region last time,
so a spritesheet costs one texture and a fixed set of views however many times a
frame reaches for them.
