# Image

A picture: a PNG, a JPEG, a GIF or a `.sprite`.

```ghost
import { Image } from "lumen:image";

let tree = new Image("tree.png");

function draw() {
    tree.draw(40, 60);
    tree.draw(120, 60, 0, -1, 1); // mirrored
}
```

It comes from `lumen:image`. Making the same one twice costs nothing, as the file is only loaded once.

### `new Image(path: string)`

Loads a picture from the game's folder.

### `draw(x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws it with its top left corner at `x` and `y`. Angles are in radians, and a scale below zero mirrors it. The origin is the point of it that is at `x` and `y`, and that it turns around.

### `drawQuad(quad: Quad, x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws the part of it that a `Quad` says.

### `clip(x: number, y: number, width: number, height: number = width): Image`

A part of it, as an image of its own. It uses the same pixels, so it costs nothing.

### `getWidth(): number`

How wide it is.

### `getHeight(): number`

How high it is.

### `getDimensions(): list`

Both, as `[width, height]`.

### `getPixel(x: number, y: number): Color`

The color at one place in it, which has to be inside of it. A level can be a small picture, with a color for each thing.

### `setFilter(filter: string)`

How it looks when it is larger than it is: `"nearest"` keeps the pixels sharp, as it does from the start, and `"linear"` blurs them.
