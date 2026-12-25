# lumen:keyboard

Which keys are down.

```ghost
import "lumen:keyboard";

let x = 100;

function update(dt) {
    if (keyboard.isDown("Left", "A")) { x -= 120 * dt; }
    if (keyboard.isDown("Right", "D")) { x += 120 * dt; }
}
```

A key is named for what is printed on it: `"A"`, `"Space"`, `"Left"`, `"Return"`, `"Escape"`, `"F1"`. Capitals don't
matter. Each function takes as many keys as you like and is true for any of them, so arrows and letters can do the
same. A name that no key has is an error, with the one that was probably meant.

For menus and for typing, the callbacks `keypressed()` and `textinput()` are better: they are called once for each press.

## Asking

### `isDown(...keys: string): boolean`

Whether a key is held down.

### `isUp(...keys: string): boolean`

Whether a key is not held down.

### `wasPressed(...keys: string): boolean`

Whether a key went down since the last frame: once for each press, for jumping and shooting.

### `wasReleased(...keys: string): boolean`

Whether a key came up since the last frame.

## Typing

### `startTextInput()`

From now on `textinput()` is called with what is typed, which is right in any language. On a tablet the keyboard appears.

### `stopTextInput()`

Ends typing.

### `isTextInputActive(): boolean`

Whether somebody can type now.
