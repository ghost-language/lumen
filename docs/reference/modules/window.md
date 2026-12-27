# lumen:window

Controls the window and the resolution of the game.

```ghost
import "lumen:window";

function load() {
    window.setTitle("Meadow");
    window.setLogicalSize(320, 180);
    window.setPixelPerfect(true);
}
```

## Resolution

By default, a game draws at the resolution of the window, so a larger window shows more of the world. With a logical size,
the resolution stays the same: Lumen scales the game to fit the window, keeps its aspect ratio and adds black bars.
`window.width` and the mouse position use the logical size too.

### `setLogicalSize(width: number, height: number)`

Sets a fixed resolution for the game, independent of the size of the window.

### `clearLogicalSize()`

Uses the resolution of the window again.

### `getLogicalSize(): list`

Returns the resolution of the game as `[width, height]`.

### `setPixelPerfect(enabled: boolean)`

Scales the game by whole numbers only, so that all pixels in pixel art have the same size. The black bars may be larger.

### `scale: number`

The number of screen pixels for each pixel of the game.

## Size

### `width: number`

The width of the game's drawing area.

### `height: number`

The height of the game's drawing area.

### `setSize(width: number, height: number)`

Sets the size of the window. A 0 keeps the current width or height.

### `setMode(width: number, height: number, fullscreen?: boolean)`

Sets the size of the window and whether it is fullscreen.

### `getDimensions(): list`

Returns the actual size of the window as `[width, height]`.

### `getDesktopDimensions(): list`

Returns the size of the screen as `[width, height]`.

### `setResizable(enabled: boolean)`

Sets whether the player can resize the window. `resize()` is called when they do.

### `fullscreen: boolean`

Whether the window is fullscreen.

### `setFullscreen(enabled: boolean)`

Turns fullscreen on or off. On a Mac, the menu bar and the Dock don't come out while it is on, so a game can scroll at
the edges of the screen.

### `toggleFullscreen(): boolean`

Switches between fullscreen and a window. Returns whether the window is now fullscreen.

```ghost
import "lumen:window";

function keypressed(key) {
    if (key == "F11") { window.toggleFullscreen(); }
}
```

## Window

### `title: string`

The title of the window.

### `setTitle(title: string)`

Sets the title of the window.

### `setIcon(image: Image)`

Sets the icon of the window from an `Image`.

### `setBorderless(enabled: boolean)`

Hides or shows the title bar and border of the window.

### `focused: boolean`

Whether the window has focus.

### `setPosition(x: number, y: number)`

Moves the window on the screen.

### `center()`

Centers the window on the screen.

### `maximize()`

Maximizes the window.

### `minimize()`

Minimizes the window.

### `restore()`

Restores the window after it was maximized or minimized.

### `setVsync(enabled: boolean)`

Turns vertical sync on or off. It is on by default and prevents tearing.

### `fps: number`

The number of frames in the last second.
