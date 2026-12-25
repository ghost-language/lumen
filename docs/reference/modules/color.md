# lumen:color

Colors: some that have a name, and ways to make any other.

```ghost
import "lumen:color";

const SKY = color.hex("#87ceeb");
const SHADOW = color.black.withAlpha(0.3);
```

Red, green and blue go from 0 to 255, and alpha, which is how much something covers, from 0 to 1. What these answer is
a `Color`.

## Making one

### `rgb(red: number, green: number, blue: number, alpha: number = 1): Color`

A color from its red, green and blue.

### `rgba(red: number, green: number, blue: number, alpha: number = 1): Color`

The same as `color.rgb()`, for those who are used to that name.

### `hex(text: string): Color`

A color as it is written on the web: `#f80`, `#ff8800`, or `#ff880080` with an alpha.

### `hsl(hue: number, saturation: number, lightness: number, alpha: number = 1): Color`

A color from its hue in degrees, and how strong and how light it is, from 0 to 1. Counting the hue up makes a rainbow.

```ghost
import "lumen:canvas";
import "lumen:color";

function draw() {
    for (let step in 0..<36) {
        canvas.setColor(color.hsl(step * 10, 0.8, 0.6));
        canvas.filledRectangle(step * 8, 0, 8, 40);
    }
}
```

## Those with a name

### `black: Color`

Black.

### `white: Color`

White. Images are drawn as they are with it.

### `transparent: Color`

No color at all.

### `red: Color`

A red that is easy on the eyes, `#e03c3c`.

### `green: Color`

`#48b860`.

### `blue: Color`

`#4080e0`.

### `yellow: Color`

`#f0c848`.

### `orange: Color`

`#e88838`.

### `purple: Color`

`#9660d0`.

### `cyan: Color`

`#48c8d0`.

### `magenta: Color`

`#d858a8`.

### `brown: Color`

`#805838`.

### `gray: Color`

`#808080`.

### `lightGray: Color`

`#c0c0c0`.

### `darkGray: Color`

`#404040`.
