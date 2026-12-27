# lumen:image

Contains the classes for images and sprites.

```ghost
import { Image, Sprite } from "lumen:image";

let logo = new Image("logo.png");
let hero = new Sprite("hero.sprite");
```

- `Image` is a single image.
- `Sprite` is an animated sprite from the sprite editor.
- `Spritesheet` is an image split into frames of the same size.
- `Animation` plays frames of a spritesheet.
