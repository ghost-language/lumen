# lumen:window

The window, and the space that a game draws in.

```ghost
import "lumen:window";

function load() {
    window.setTitle("Meadow");
    window.setLogicalSize(320, 180);
    window.setPixelPerfect(true);
}
```

## A space of its own

By default a game draws in the pixels of the window, so a larger window shows more of the world. With a size of its
own, a game always has the same space. Lumen scales it to the window, keeps its proportions, and fills what is left
with black. `window.width` and the mouse are in that space too, so a game doesn't have to know.

### `setLogicalSize(width: number, height: number)`

Gives the game a space of that size, however large the window is.

### `clearLogicalSize()`

Draws in the pixels of the window again.

### `getLogicalSize(): list`

The space that the game draws in, as `[width, height]`.

### `setPixelPerfect(enabled: boolean)`

Scales only by whole numbers, so that every pixel of pixel art has the same size. There may be more black around it.

### `scale: number`

How many pixels of the screen one of the game's covers.

## Size

### `width: number`

How wide the space is that the game draws in.

### `height: number`

How high the space is that the game draws in.

### `setSize(width: number, height: number)`

How large the window is. A 0 keeps what it is.

### `setMode(width: number, height: number, fullscreen?: boolean)`

Its size, and whether it fills the screen, at once.

### `getDimensions(): list`

How large the window really is, as `[width, height]`.

### `getDesktopDimensions(): list`

How large the screen is, as `[width, height]`.

### `setResizable(enabled: boolean)`

Whether somebody can change its size. When they do, `resize()` is called.

### `fullscreen: boolean`

Whether it fills the screen.

### `setFullscreen(enabled: boolean)`

Fills the screen, or stops doing so.

### `toggleFullscreen(): boolean`

Changes from one to the other, and answers whether it fills the screen now.

```ghost
import "lumen:window";

function keypressed(key) {
    if (key == "F11") { window.toggleFullscreen(); }
}
```

## The window itself

### `title: string`

What its title is.

### `setTitle(title: string)`

Gives it another title.

### `setIcon(image: Image)`

Its picture in the taskbar, from an `Image`.

### `setBorderless(enabled: boolean)`

Takes its frame away, or gives it back.

### `focused: boolean`

Whether it is the one that somebody uses.

### `setPosition(x: number, y: number)`

Where on the screen it is.

### `center()`

Puts it in the middle of the screen.

### `maximize()`

Makes it as large as it can be.

### `minimize()`

Puts it away.

### `restore()`

Makes it what it was before.

### `setVsync(enabled: boolean)`

Whether each frame waits for the screen, which is what keeps it from tearing. It does unless you say otherwise.

### `fps: number`

How many frames there were in the last second.
