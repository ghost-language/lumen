# Drawing a pixel font

Choose *New Font* in the *File → New* menu, or from the + button in the *Resources* panel. A font can start as a copy of the
font that comes with Lumen, or blank at 8 or 16 pixels. It is saved as a `.font` file, which your game loads directly:

```ghost
import { Font } from "lumen:font";

let font = new Font("fonts/hero.font");

function draw() {
    font.print("Press start", 20, 20);
}
```

Without a size, the text is as large as you drew it. To keep every pixel sharp at larger sizes, use a multiple of the
font's height: a font with an ascent of 6 and a descent of 2 is sharp at 8, 16, 24 and so on.

If a game is running, it shows your changes as soon as you save.

## Drawing characters

Type a character to go to it, click it in the list, or use the arrow keys. Characters you haven't drawn yet are dimmed,
and appear behind the grid as a guide.

- **Pencil**: click or drag to draw. Start on a filled pixel to erase instead. The right mouse button always erases.
- **Line** and **Rectangle**: drag from one end to the other.
- **Move**: drag to move the pixels. Shift and the arrow keys do the same, one pixel at a time.
- **Flip Horizontal** and **Flip Vertical** mirror the character.
- **Copy** and **Paste** copy the pixels from one character to another, for example from `e` to `é`.
- **Clear Pixels** empties the character. *Delete Character*, in the *Editor* menu, removes it from the font.

The blue line is the baseline. Most letters stand on it, and letters such as `g` and `p` go below it.

To see accented letters, Greek, Cyrillic, arrows and more, choose them in the *Show* menu above the list.

## Width and spacing

- **Width**: drag the handle above the grid, or change the number. Drawing past the edge makes the character wider, and
  *Fit Width to Pixels* removes the empty columns on both sides.
- **Letter spacing** is the space after every character, and **Line spacing** the space between lines.
- **Ascent** and **Descent** are the number of rows above and below the baseline.
- **Kerning** changes the space between two characters, such as `T` and `o`. Go to the first character, then type the
  second one next to *Add pair*. To start over, click the trash can next to *Kerning*, or choose *Delete All Kerning* in the
  *Editor* menu: this deletes the pairs of every character in the font, not only those you see. You can undo it.

The text at the top shows the font as your game draws it. Type your own words in the toolbar.

## Other fonts

If a TrueType or OpenType font is made of pixels, *Edit as Pixel Font* on [its page](fonts.md) creates an editable copy
beside it. Check that its license allows changes.

*Export as TrueType* writes a `.ttf` with the same name beside the font, for use in other apps.
