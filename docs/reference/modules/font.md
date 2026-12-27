# lumen:font

Contains the default font, and the class `Font` for loading others.

```ghost
import font, { Font } from "lumen:font";

let title = new Font("fonts/title.ttf", 48);
let small = font.system(12);

function draw() {
    title.print("Game over", 40, 40);
    small.print("Press R to try again", 40, 100);
}
```

### `system(size?: number): Font`

Returns the font that comes with Lumen at the given size, or at its default size.
