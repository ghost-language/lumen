# Spritesheet

A picture that is cut into frames of the same size, which are counted from 0, row by row.

```ghost
import { Spritesheet } from "lumen:image";

let icons = new Spritesheet("icons.png", 16);
let people = new Spritesheet("people.png", 16, 24);

function draw() {
    people.draw(4, 100, 100);
}
```

It comes from `lumen:image`.

### `new Spritesheet(image: string | Image, width: number, height: number = width)`

Cuts up a picture, from a path or an `Image`, into frames of a size.

### `draw(frame: number, x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws one frame. Angles are in radians, and a scale below zero mirrors it. The origin is the point of it that is at `x` and `y`, and that it turns around.

### `getQuad(frame: number): Quad`

Where a frame is in the picture, as a `Quad`.

### `getImage(): Image`

The whole picture.

### `getCount(): number`

How many frames there are.

### `getColumns(): number`

How many are beside each other.

### `getRows(): number`

How many rows there are.

### `getFrameWidth(): number`

How wide a frame is.

### `getFrameHeight(): number`

How high a frame is.

### `getFrameDimensions(): list`

Both, as `[width, height]`.
