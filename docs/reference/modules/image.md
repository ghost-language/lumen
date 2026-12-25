# lumen:image

Pictures, and what is made of them. It has no functions, only classes.

```ghost
import { Image, Sprite, Spritesheet, Animation } from "lumen:image";

let logo = new Image("logo.png");
let hero = new Sprite("hero.sprite");
```

- `Image` is a picture.
- `Sprite` is what the sprite editor makes: a character with animations that have names.
- `Spritesheet` is a picture that is cut into frames of the same size.
- `Animation` goes through some frames of a spritesheet.
