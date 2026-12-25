# lumen:lumen

The engine itself.

```ghost
import "lumen:lumen";

function keypressed(key) {
    if (key == "Escape") { lumen.quit(); }
}
```

### `quit()`

Ends the game after this frame.

### `setTargetFps(frames: number)`

How many frames a second to draw at most. 0 is as many as possible.

### `getTargetFps(): number`

How many frames a second are drawn at most.

### `version: string`

Which Lumen this is.
