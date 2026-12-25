# Color

A color, as those in `lumen:color` are. It never changes: what makes another one of it answers that.

```ghost
import "lumen:color";

let healthy = color.green;
let hurt = color.red;

function colorOf(health) {
    return hurt.lerp(healthy, health / 100);
}
```

### `getRed(): number`

How much red is in it, from 0 to 255.

### `getGreen(): number`

How much green is in it, from 0 to 255.

### `getBlue(): number`

How much blue is in it, from 0 to 255.

### `getAlpha(): number`

How much it covers, from 0 to 255 like the others. `withAlpha()` takes 0 to 1.

### `withAlpha(alpha: number): Color`

The same color, covering more or less.

### `lerp(to: Color, share: number): Color`

A color between this one and another. 0 is this one, and 1 is the other.

### `toHex(): string`

How it is written on the web, with its alpha at the end, such as `#ff8800ff`.
