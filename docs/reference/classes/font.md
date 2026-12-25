# Font

What text is written with, in one size.

```ghost
import "lumen:canvas";
import { Font } from "lumen:font";

let title = new Font("fonts/title.ttf", 48);

function draw() {
    let words = "Meadow";
    title.print(words, (canvas.width - title.getWidth(words)) / 2, 60);
}
```

It comes from `lumen:font`. Text is drawn in the color of the canvas.

## Writing

### `new Font(path: string, size?: number)`

Loads a TrueType or OpenType font in a size. With only a size, it is the font that comes with Lumen.

### `print(text, x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Writes text, with its top left corner at `x` and `y`.

### `printf(text, x: number, y: number, limit: number, align = "left", rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Writes text that starts a new line where it would become wider than `limit`. `align` is `"left"`, `"center"` or `"right"`.

### `setLineHeight(height: number)`

How far lines are from each other, in pixels. A font begins with what suits it.

### `getLineHeight(): number`

How far lines are from each other, in pixels.

### `setSmooth(enabled: boolean)`

Whether its edges are soft. Turn it off for a font that is made of pixels.

### `isSmooth(): boolean`

Whether its edges are soft.

## Measuring

### `getWidth(text): number`

How wide a text would be.

### `getWrap(text, limit: number): list`

How a text would be put into lines, as `[width, lines]`: how wide the widest is, and all of them.

### `getHeight(): number`

How high a line is.

### `getAscent(): number`

How far letters go up from the line that they stand on.

### `getDescent(): number`

How far letters go down from the line that they stand on.

### `getBaseline(): number`

How far down from the top the line is that letters stand on.

### `getSize(): number`

Its size.
