# Target

A picture that a game draws itself, to use it as often as it likes.

```ghost
import canvas, { Target } from "lumen:canvas";

let stars = new Target(320, 180);

function load() {
    canvas.setTarget(stars);
    for (let count in 1..100) {
        canvas.point(count * 37 % 320, count * 53 % 180);
    }
    canvas.setTarget();
}

function draw() {
    stars.draw(0, 0);
}
```

It comes from `lumen:canvas`. What is slow to draw is drawn once, and a whole frame in one can go through a `Shader`.

### `new Target(width: number, height: number)`

An empty one of a size.

### `draw(x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws it as an image is drawn. Angles are in radians, and a scale below zero mirrors it. The origin is the point of it that is at `x` and `y`, and that it turns around.

### `getWidth(): number`

How wide it is.

### `getHeight(): number`

How high it is.

### `getDimensions(): list`

Both, as `[width, height]`.
