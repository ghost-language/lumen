# lumen:joystick

Gamepads. They are counted from 1, and one that isn't there has nothing pressed, so there is nothing to check first.

```ghost
import "lumen:joystick";

let x = 100;

function update(dt) {
    x += joystick.getAxis(1, "leftx") * 120 * dt;
    if (joystick.wasPressed(1, "a")) { joystick.vibrate(1, 0.5); }
}
```

Buttons are named as on an Xbox controller, whichever it is: `"a"`, `"b"`, `"x"`, `"y"`, `"start"`, `"back"`,
`"guide"`, `"leftshoulder"`, `"rightshoulder"`, `"leftstick"`, `"rightstick"`, `"dpup"`, `"dpdown"`, `"dpleft"` and
`"dpright"`.

### `isDown(pad: number, button: string): boolean`

Whether a button is held down.

### `isUp(pad: number, button: string): boolean`

Whether a button is not held down.

### `wasPressed(pad: number, button: string): boolean`

Whether a button went down since the last frame.

### `wasReleased(pad: number, button: string): boolean`

Whether a button came up since the last frame.

### `getAxis(pad: number, axis: string, ignored: number = 0.15): number`

How far a stick is pushed, from -1 to 1: `"leftx"`, `"lefty"`, `"rightx"` or `"righty"`. `"triggerleft"` and `"triggerright"` go from 0 to 1. Less than `ignored` is 0, as sticks never rest quite in the middle.

### `vibrate(pad: number, strong: number, weak: number = strong, seconds: number = 0.2)`

Shakes it. It has a strong motor and a weak one, and each goes from 0 to 1.

### `count: number`

How many there are.

### `isConnected(pad: number): boolean`

Whether there is one with that number.

### `getName(pad: number): string?`

What it calls itself, or `null` if there is none.
