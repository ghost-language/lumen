# lumen:mouse

Where the mouse is, and its buttons and wheel.

```ghost
import "lumen:canvas";
import "lumen:mouse";

function draw() {
    canvas.circle(mouse.x, mouse.y, mouse.isButtonDown("left") ? 6 : 12);
}
```

The buttons are `"left"`, `"right"`, `"middle"`, and `"x1"` and `"x2"` on the side. For clicks, there are the callbacks
`mousepressed()` and `mousereleased()`.

## Where it is

### `x: number`

How far to the right it is.

### `y: number`

How far down it is.

### `getPosition(): list`

Both, as `[x, y]`.

### `getWorldPosition(): list`

What it points at in the world, as `[x, y]`, with the camera that is set at the time. Ask for it in `draw()`, between `canvas.push()` and `canvas.pop()`.

### `setPosition(x: number, y: number)`

Puts it somewhere else.

## Buttons and wheel

### `isButtonDown(button: string): boolean`

Whether a button is held down.

### `isButtonUp(button: string): boolean`

Whether a button is not held down.

### `wasButtonPressed(button: string): boolean`

Whether a button went down since the last frame.

### `wasButtonReleased(button: string): boolean`

Whether a button came up since the last frame.

### `wheel: number`

How far the wheel was turned since the last frame. It is above zero for up.

### `wheelX: number`

The same to the side, which trackpads have.

## The pointer

### `showCursor()`

Shows the pointer.

### `hideCursor()`

Hides it, for a game that draws its own.

### `isVisible(): boolean`

Whether the pointer is shown.

### `setGrabbed(enabled: boolean)`

Keeps it inside of the window.

### `setRelativeMode(enabled: boolean)`

Holds it where it is, and only says how it is moved, through `mousemoved()`. This is for looking around.
