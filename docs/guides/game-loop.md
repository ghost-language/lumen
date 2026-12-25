# The game loop

What Lumen calls in a game, and when. All of it is optional: write the functions that your game needs, in `main.gs`.

Lumen calls `load()` once, and then `update()` and `draw()` for every frame, until the game is over.

```ghost
import "lumen:canvas";

let x = 0;

function load() {
    canvas.setBackgroundColor(30, 30, 46);
}

function update(dt) {
    x += 90 * dt;
}

function draw() {
    canvas.filledRectangle(x, 100, 32, 32);
}
```

## Every game

### `load()`

Called once, before the first frame. If it fails, the game can't go on.

### `update(seconds: number)`

Called before every `draw()`, with how many seconds the last frame took. Multiply everything that moves by it, so that it is as fast on every computer. It is never more than a quarter of a second, so nothing jumps through a wall after a hiccup.

### `draw()`

Draws a frame. The color, the transform and everything else but the font are what they were at the start each time.

### `quit(): boolean`

Called when the window is closed. Answer `true` to stay, to ask whether to save for example.

## Keys

### `keypressed(key: string, isRepeat: boolean)`

A key went down. While it is held it is called again and again, with `isRepeat` as `true`. This is for menus. For walking, ask `keyboard.isDown()` in `update()`.

### `keyreleased(key: string)`

A key came up.

### `textinput(text: string)`

Something was typed. It is only called between `keyboard.startTextInput()` and `keyboard.stopTextInput()`.

## Mouse

### `mousepressed(x: number, y: number, button: string, clicks: number)`

A button went down. `clicks` is 2 for a double click.

### `mousereleased(x: number, y: number, button: string)`

A button came up.

### `mousemoved(x: number, y: number, byX: number, byY: number)`

The mouse was moved, to a place and by how much.

### `wheelmoved(x: number, y: number)`

The wheel was turned. `y` is above zero for up.

## Gamepads

### `joystickadded(count: number)`

A gamepad was plugged in. `count` is how many there are now.

### `joystickremoved(count: number)`

A gamepad was taken away.

## The window

### `resize(width: number, height: number)`

The window has another size.

### `focus(hasFocus: boolean)`

Somebody went to another window, or came back. It is a good time to pause.

### `reloaded(files: list)`

Files were saved while the game runs, and it uses them now. `files` has their paths. See *Changing a game while it runs*.
