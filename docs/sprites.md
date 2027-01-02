# Sprites

Open a PNG or a `.sprite`, or press ⇧⌘N to create a sprite. On Windows and Linux, use Ctrl instead of ⌘
and Alt instead of ⌥.

Tool options are above the canvas, colors on the left, tools on the right, and layers and frames at the
bottom. Every command is also in the command palette (⌘K) and in the menu above the canvas.

## Tools

| Shortcut | Tool | |
|---|---|---|
| B | Pencil | Hold Shift to draw a line from the last point, and ⌘ to snap its angle. *Pixel-Perfect* removes corners from thin lines, and *Stabilizer* smooths shaky strokes. |
| S | Spray | |
| E | Eraser | |
| I | Eyedropper | Hold Alt to use it with any drawing tool. |
| G | Fill | Set the tolerance, and whether to fill contiguous pixels and sample all layers. |
| ⇧G | Gradient | Linear or radial, smooth or dithered |
| L, ⇧L | Line, curve | Hold Shift to snap the angle. |
| U, ⇧U | Rectangle, ellipse | Hold Shift for a square or circle, ⌘ to draw from the center and Space to move it while drawing. |
| D, ⇧D | Contour, polygon | A closed freehand or straight-edged shape, filled or outlined |
| T | Text | Click and type. You can move the text until you confirm it. Uses Silver, which is included with Lumen, or a font in the game's folder. |
| R, J | Blur, jumble | |
| ⇧C | Slice | Drag to create a named area. |
| M, ⇧S | Rectangular and elliptical marquee | Hold Shift to add, Alt to subtract and both to intersect. |
| Q, ⇧Q | Lasso, polygonal lasso | |
| W | Magic wand | |
| V | Move | Drag corners to scale and outside them to rotate. Hold Shift to keep proportions and Alt to scale from the center. |
| H, Z | Hand, zoom | Hold Space, or drag with the middle button, to pan with any tool. See [Zoom and pan](files.md#zoom-and-pan). |

The left button draws with the foreground color and the right button with the background color. Press X to swap
them, and `[` and `]` to change the brush size.

**Inks** set how a color is applied. *Paint* draws over existing pixels, *Replace* also replaces them with transparency,
*Lock alpha* draws only on existing pixels, *Behind* draws below them, and *Shade* steps through the colors
selected in the palette.

**Custom brushes**: select an area and press ⇧B to draw with it.

## Colors

Click a palette color to set the foreground color, and right-click to set the background color. Shift-click to
select several. The palette menu has built-in palettes, sorts colors, creates a palette from the sprite, converts the
sprite to the palette, and opens and saves palette files such as those from Lospec.

*Adjust Colors…* (⌘U) changes hue, saturation, brightness and contrast, *Replace Color…* (⇧R) swaps one color for
another, and *Outline…* (⇧O) adds an outline. The canvas shows a preview. They apply to the selection, the selected
cels or the layer.

## Layers, frames and animations

In the timeline, rows are layers and columns are frames. Drag to select several cels or frames. Drag a cel to
move it, or hold ⌘ to copy it. Right-click a layer, a frame or a cel for more. Double-click a layer to rename it. Layers have a blend mode and
opacity, and can be hidden, locked and grouped.

| Shortcut | |
|---|---|
| ⌥N, ⌥B, ⌥M | New frame, new empty frame, or new linked frame, whose cels stay the same |
| ⌥C | Delete frames |
| `,` and `.` | Previous or next frame |
| ⌃G | Go to Frame |
| Enter | Play or stop the animation |
| F2 | New animation from the selected frames |
| F3 | Onion skin, with previous frames in red and next frames in blue |
| F7 | Show or hide the preview |
| ⇧⌘J | Show or hide the timeline |

**Go to Frame** finds a frame in a long animation. Type its number: the canvas and the timeline follow as you type.
Press Enter to stay there, or Escape to go back.

⇧M turns on horizontal symmetry, ⇧T tiled mode and ⌘' the pixel grid. C changes the canvas size.

## Slices

A slice is a named rectangle that a game can read, such as where a sword hits or where a hat goes. It is the same in
every frame. Drag with the Slice tool to create one. Click a slice to select it, drag its edges to resize it,
and edit its name and position above the canvas. Press ⌫ to delete it.

```ghost
let hand = hero.getSlice("hand");
sword.draw(x + hand.x, y + hand.y);
```

## Reference image

*Reference Image…* places an image below the sprite to trace. Drag it to move it, and set its scale and
opacity. It is saved in the `.sprite`, and never exported.

## Tilesets

A tileset has its image inside. Click *Draw* above it to use all of these tools on it, which then stay inside the tile you
draw on. See [Maps and tiles](maps.md).

## Edit in another app

*File → Edit Image in Another App* opens what you see in the image editor of your choice, such as Aseprite or Photoshop. Save it
there, and it's updated in Lumen Studio, as one step that you can undo. Keep Lumen Studio open meanwhile, as it doesn't look for
older changes when it starts. It works for:

- **A PNG of the game**, which opens as it is.
- **A sprite or a tileset.** The other app gets the current layer in the current frame as a PNG. It has to stay the same size,
  unless there is only one layer and one frame.
- **Particles** with an image inside.

Images open in your system's default app for PNG files. To use another one, choose *Image editor* under *Settings →
General*.

## Saving

Press ⌘S. A `.sprite` has everything a game needs, so there is no other file. A PNG stays a PNG until you add layers or
frames. It is then saved as a `.sprite`, which also updates the PNG, as your game may use it. Turn that on or off for any
sprite with *Export PNG* in the *Details* panel.

With several frames, the PNG is a sprite sheet with equal cells:

```ghost
let hero = new Spritesheet("resources/hero.png", 32, 32);
```

A game can also load the `.sprite`, and play its animations by name:

```ghost
import { Sprite } from "lumen:image";

let cat = new Sprite("resources/cat.sprite");
cat.play("walk");
```

Unsaved changes are backed up every few seconds and restored after a crash. If a sprite changes in another
app, it reloads. If you also have unsaved changes, you choose which version to keep.

## The `.sprite` format

A `.sprite` is a ZIP file:

```
hero.sprite
  sprite.json      size, layers, frames, animations and palette
  sheet.png        all frames, flattened, in a grid
  cels/1.png       the pixels of one layer in one frame, trimmed
  cels/2.png
  editor/reference.png  the reference image, if there is one
```

If a sprite has only one layer and one frame, its pixels are in `sheet.png` alone. Images with up to 256 colors are saved
with a palette, which makes them small and loses nothing. A sprite without its `cels` still opens, as one layer.

```json
{
  "version": 1,
  "width": 32,
  "height": 32,
  "sheet": "sheet.png",
  "columns": 2,
  "export": "hero.png",
  "frames": [{ "duration": 240 }, { "duration": 90 }],
  "animations": [
    { "name": "hop", "from": 0, "to": 1, "direction": "forward", "color": "#3e63dd" }
  ],
  "layers": [
    {
      "id": 1,
      "name": "body",
      "type": "layer",
      "visible": true,
      "locked": false,
      "opacity": 255,
      "blend": "normal",
      "linked": false,
      "cels": [{ "frame": 0, "x": 6, "y": 11, "image": "cels/1.png" }]
    }
  ],
  "palette": ["#1a1c2c", "#5d275d"]
}
```

Frames count from 0, durations are in milliseconds, and layers are listed from bottom to top. Cels with the same
picture are linked. `slices` has the `name`, `x`, `y`, `width` and `height` of each slice, and `reference` describes the
reference image. `export` is only there if a PNG is saved next to the sprite. Fields from newer versions are kept when the file is saved.
