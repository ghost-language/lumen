# Quad

A part of a picture, for `drawQuad()` of an `Image`.

```ghost
import { Quad } from "lumen:canvas";
import { Image } from "lumen:image";

let tiles = new Image("tiles.png");
let grass = new Quad(16, 0, 16, 16);

function draw() {
    tiles.drawQuad(grass, 100, 100);
}
```

It comes from `lumen:canvas`. For frames of the same size, a `Spritesheet` is less work.

### `new Quad(x: number, y: number, width: number, height: number)`

Says which part, in pixels of the picture.

### `setViewport(x: number, y: number, width: number, height: number)`

Makes it another part.

### `getX(): number`

Where it begins, from the left.

### `getY(): number`

Where it begins, from the top.

### `getWidth(): number`

How wide it is.

### `getHeight(): number`

How high it is.
