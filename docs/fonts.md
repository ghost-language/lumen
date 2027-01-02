# Fonts

Open a TrueType or OpenType font (`.ttf` or `.otf`) in the *Resources* panel to see how it looks in your game. Text
is drawn by Lumen itself, so what you see is what the game shows.

- **Preview text**: type in the field at the top to try your own words, at the current size and at the sizes
  below. The same text is used for every font.
- **Size**: use the buttons, press - and +, or click a size in the list.
- **Smooth**: turns antialiasing on or off, as `setSmooth()` does in your code.

## Pixel fonts

Pixel fonts are only sharp at certain sizes. Lumen detects them, lists the sizes that keep every pixel sharp and
turns smoothing off. *Pixel size* in the *Details* panel is the smallest one. The size buttons go from one
sharp size to the next.

*Edit as Pixel Font* creates a copy that you can change, one character at a time. See
[Drawing a pixel font](pixel-fonts.md).

In your code, use one of these sizes and turn smoothing off as well:

```ghost
import { Font } from "lumen:font";

let font = new Font("fonts/pixel.ttf", 32);
font.setSmooth(false);
```

## Characters

The list shows every character of the font, grouped by script. Click one, or move through them with the arrow keys,
to see it enlarged with its baseline, its Unicode number and its size in pixels.

- **Copy Character** copies the character, to paste it into your code.
- **Copy as Code** copies the code that loads the font at the current size, such as
  `new Font("fonts/pixel.ttf", 32)`.

The *Details* panel shows who made the font and its license. Check that the license allows you to include the font
in your game.
