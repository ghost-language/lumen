# lumen:mouse

Reads the position, buttons and wheel of the mouse.

```ghost
import "lumen:canvas";
import "lumen:mouse";

function draw() {
    canvas.circle(mouse.x, mouse.y, mouse.isButtonDown("left") ? 6 : 12);
}
```

The buttons are `"left"`, `"right"`, `"middle"`, `"x1"` and `"x2"`. To respond to clicks, you can also use the callbacks
`mousepressed()` and `mousereleased()`.

## Position

### `x: number`

The horizontal position of the pointer.

### `y: number`

The vertical position of the pointer.

### `getPosition(): list`

Returns the position as `[x, y]`.

### `getWorldPosition(): list`

Returns the position in the world as `[x, y]`, using the current transform. Call it in `draw()`, between `canvas.push()` and `canvas.pop()`.

### `setPosition(x: number, y: number)`

Moves the pointer.

## Buttons and wheel

### `isButtonDown(button: string): boolean`

Returns whether a button is held down.

### `isButtonUp(button: string): boolean`

Returns whether a button is not held down.

### `wasButtonPressed(button: string): boolean`

Returns whether a button was pressed since the last frame.

### `wasButtonReleased(button: string): boolean`

Returns whether a button was released since the last frame.

### `wheel: number`

How far the wheel was scrolled since the last frame. Positive is up. Each click of a mouse wheel is 1, and a trackpad gives parts of it.

### `wheelX: number`

How far the wheel was scrolled sideways since the last frame, such as on a trackpad.

## Pointer

### `showCursor()`

Shows the pointer.

### `hideCursor()`

Hides the pointer, such as when the game draws its own.

### `isVisible(): boolean`

Returns whether the pointer is visible.

### `setGrabbed(enabled: boolean)`

Keeps the pointer inside the window. A Mac can't do that, so there it does nothing.

### `setRelativeMode(enabled: boolean)`

Locks the pointer and only reports its movement through `mousemoved()`. Use it for first-person controls.
