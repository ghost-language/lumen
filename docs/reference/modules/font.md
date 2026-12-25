# lumen:font

Fonts to write with. The class `Font` loads one from a file.

```ghost
import "lumen:canvas";
import font, { Font } from "lumen:font";

let title = new Font("fonts/title.ttf", 48);
let small = font.system(12);

function draw() {
    title.print("Game over", 40, 40);
    small.print("Press R to try again", 40, 100);
}
```

### `system(size?: number): Font`

The font that comes with Lumen, in a size. Without one it is the font that every game starts with.
