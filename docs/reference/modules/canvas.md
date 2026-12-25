# lumen:canvas

Everything a game draws, and how: shapes, text, colors, and where on the screen it goes.

```ghost
import "lumen:canvas";
import "lumen:color";

function draw() {
    canvas.setColor(color.orange);
    canvas.filledCircle(100, 80, 24);
    canvas.setColor(color.white);
    canvas.print("Hello!", 70, 120);
}
```

Positions are counted from the top left, `x` to the right and `y` down. Everything here is meant for `draw()`.
Before each frame, the color, the line width, the blend mode, the scissor and the transform are what they were at
the start, so a frame never depends on the one before it. Only the font stays.

The classes `Target`, `Quad` and `Shader` come from here too.

## Shapes

### `rectangle(x: number, y: number, width: number, height: number)`

The outline of a rectangle, with its top left corner at `x` and `y`.

### `filledRectangle(x: number, y: number, width: number, height: number)`

A filled rectangle.

```ghost
import "lumen:canvas";
import "lumen:color";

function drawHealth(health, most) {
    canvas.setColor(color.darkGray);
    canvas.filledRectangle(10, 10, 100, 8);
    canvas.setColor(color.red);
    canvas.filledRectangle(10, 10, 100 * health / most, 8);
}
```

### `circle(x: number, y: number, radius: number, corners?: number)`

The outline of a circle around `x` and `y`. It has as many corners as it needs to look round, unless you say how many: 6 makes a hexagon.

### `filledCircle(x: number, y: number, radius: number, corners?: number)`

A filled circle.

### `ellipse(x: number, y: number, radiusX: number, radiusY: number, corners?: number)`

The outline of an ellipse, with one radius across and one down.

### `filledEllipse(x: number, y: number, radiusX: number, radiusY: number, corners?: number)`

A filled ellipse. Flat ones make good shadows.

### `arc(x: number, y: number, radius: number, start: number, end: number, corners?: number)`

The outline of a slice of a circle, from one angle to another. Angles are in radians: 0 is to the right, and they go on clockwise.

### `filledArc(x: number, y: number, radius: number, start: number, end: number, corners?: number)`

A filled slice of a circle.

```ghost
import "ghost:math";
import "lumen:canvas";

// How much of a wait is over, as a clock.
function drawWait(share) {
    canvas.filledArc(40, 40, 16, -math.pi / 2, -math.pi / 2 + share * math.tau);
}
```

### `polygon(...points: number)`

The outline of any shape, from the `x` and `y` of each corner. There have to be at least three. One list of numbers works too.

### `filledPolygon(...points: number)`

A filled shape, from the `x` and `y` of each corner.

```ghost
import "lumen:canvas";

function draw() {
    canvas.filledPolygon(50, 20, 80, 70, 20, 70);
}
```

### `line(...points: number)`

A line through two points or more, from the `x` and `y` of each. One list of numbers works too.

### `point(...points: number)`

One or more points, from the `x` and `y` of each. `canvas.setPointSize()` says how large they are.

## Text

### `print(text, x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Writes text, with its top left corner at `x` and `y`. Anything can be given, as it is turned into text.

### `printf(text, x: number, y: number, limit: number, align = "left", rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Writes text that starts a new line where it would become wider than `limit`. `align` is `"left"`, `"center"` or `"right"`.

```ghost
import "lumen:canvas";
import "lumen:window";

function draw() {
    canvas.printf("Press Space to start", 0, 80, window.width, "center");
}
```

### `setFont(font: Font)`

Writes with another font from now on. This is the one thing that lasts beyond a frame, so it can be done in `load()`.

### `getFont(): Font`

The font that text is written with.

### `resetFont()`

Goes back to the font that every game starts with.

## Colors and lines

### `setColor(red: Color | number, green?: number, blue?: number, alpha: number = 1)`

The color to draw with: one `Color`, or red, green and blue from 0 to 255. Images and text are tinted with it, so set it back to `color.white` for those.

```ghost
import "lumen:canvas";
import "lumen:color";

function draw() {
    canvas.setColor(color.hex("#ffcc00"));
    canvas.filledCircle(40, 40, 20);
    canvas.setColor(255, 255, 255, 0.5);
    canvas.filledCircle(60, 40, 20);
}
```

### `getColor(): Color`

The color that is drawn with.

### `setBackgroundColor(red: Color | number, green?: number, blue?: number, alpha: number = 1)`

The color each frame begins with. It stays until it is changed, so once in `load()` is enough.

### `clear(red?: Color | number, green?: number, blue?: number, alpha: number = 1)`

Fills everything with a color, or with that of the background. The window is cleared for you before each frame. A `Target` isn't.

### `setLineWidth(width: number)`

How wide lines and outlines are, in pixels.

### `getLineWidth(): number`

How wide lines and outlines are.

### `setPointSize(size: number)`

How large the points of `canvas.point()` are, in pixels.

### `setBlendMode(mode: string)`

How what is drawn mixes with what is there: `"alpha"` covers it, `"add"` makes it brighter, which is right for light and fire, `"multiply"` makes it darker, and `"none"` replaces it.

## Moving, turning and scaling

Each of these changes where everything after it is drawn, and they add up: a scale of 2 after a scale of 3 is a scale of 6. Between `canvas.push()` and `canvas.pop()` they only last until the second one. This is how a camera works:

```ghost
import "lumen:canvas";

let camera = { x: 0, y: 0 };

function draw() {
    canvas.push();
    canvas.scale(3);
    canvas.translate(-camera.x, -camera.y);
    // The world is drawn here.
    canvas.pop();

    canvas.print("Score", 20, 20); // stays where it is
}
```

### `push(what = "transform")`

Remembers where drawing goes, until `canvas.pop()`. With `"all"` it remembers the color, the widths, the blend mode and the scissor too.

### `pop()`

Goes back to what the last `canvas.push()` remembered.

### `translate(x: number, y: number)`

Moves everything that is drawn after it.

### `scale(x: number, y: number = x)`

Makes everything after it larger or smaller. A scale below zero mirrors it.

### `rotate(angle: number)`

Turns everything after it around the origin, in radians. Move the origin there first with `canvas.translate()`.

### `shear(x: number, y: number)`

Slants everything after it.

### `origin()`

Forgets every transform, so that 0, 0 is the top left corner of the screen again.

### `toScreen(x: number, y: number): list`

Where on the screen a point would be drawn now, as `[x, y]`.

### `toWorld(x: number, y: number): list`

Which point is at a place on the screen, as `[x, y]`: what is under a click while there is a camera.

### `getVisible(): list`

The part of the world that can be seen, as `[x, y, width, height]`. Loops over a large world need only go through that.

```ghost
import "ghost:math";
import "lumen:canvas";

function drawGrid(size) {
    let [left, top, width, height] = canvas.getVisible();
    for (let x in math.floor(left / size)..math.ceil((left + width) / size)) {
        canvas.line(x * size, top, x * size, top + height);
    }
}
```

## Where it is drawn

### `width: number`

How wide the window is, or the `Target` that is drawn on.

### `height: number`

How high the window is, or the `Target` that is drawn on.

### `setTarget(target: Target? = null)`

Draws on a `Target` instead of the window. Without one, drawing goes to the window again. A target has no transform of its own until you give it one.

### `setShader(shader: Shader? = null)`

Draws with a `Shader`, or without one again.

### `setScissor(x: number, y: number, width: number, height: number)`

Draws only inside of a rectangle, such as a list that scrolls. It goes through the transform like all that is drawn, so inside of a camera it is a place in the world.

### `clearScissor()`

Draws everywhere again.

### `screenshot(path: string): string`

Saves a picture of the window as a PNG in the folder of the game's saves, and answers where it is.
