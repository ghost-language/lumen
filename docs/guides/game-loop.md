# The game loop

The functions that Lumen calls in your game.

Define them in `main.gs`. All of them are optional. For a game with several places and many things in them, see [Scenes and entities](scenes.md).

Lumen calls `load()` once, then `update()` and `draw()` once per frame until the game quits.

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

## Main functions

### `load()`

Called once, before the first frame. An error here stops the game.

### `update(seconds: number)`

Called before each `draw()` with the duration of the last frame, in seconds. Multiply speeds by it so that the game runs at the same speed on every computer. It is limited to 0.25, so that nothing passes through walls after a slow frame.

### `draw()`

Draws a frame. The color, transform and other canvas settings are reset each time, except for the font.

### `quit(): boolean`

Called when the player closes the window. Return `true` to keep the game open, such as to ask about unsaved progress.

## Keyboard

### `keypressed(key: string, isRepeat: boolean)`

Called when a key is pressed. While the key is held, it is called repeatedly with `isRepeat` set to `true`. Use it for menus. For movement, use `keyboard.isDown()` in `update()`.

### `keyreleased(key: string)`

Called when a key is released.

### `textinput(text: string)`

Called when text is typed, between `keyboard.startTextInput()` and `keyboard.stopTextInput()`.

## Mouse

### `mousepressed(x: number, y: number, button: string, clicks: number)`

Called when a mouse button is pressed. `clicks` is 2 for a double-click.

### `mousereleased(x: number, y: number, button: string)`

Called when a mouse button is released.

### `mousemoved(x: number, y: number, byX: number, byY: number)`

Called when the mouse moves, with its position and the distance it moved.

### `wheelmoved(x: number, y: number)`

Called when the wheel is scrolled. A positive `y` is up. Each click of a mouse wheel is 1, and a trackpad gives parts of it.

## Gamepads

### `joystickadded(count: number)`

Called when a gamepad is connected. `count` is the number of connected gamepads.

### `joystickremoved(count: number)`

Called when a gamepad is disconnected. `count` is the number of connected gamepads.

## Window

### `resize(width: number, height: number)`

Called when the window is resized.

### `focus(hasFocus: boolean)`

Called when the window gains or loses focus. Use it to pause the game.

### `reloaded(files: list)`

Called after files were reloaded while the game runs. `files` is a list of their paths. See *Hot reload*.

## Random numbers

`ghost:random` gives different numbers each time the game starts. To get the same ones again, such as for a world that
players can share, set a seed in `load()`:

```ghost
import "ghost:random";

function load() {
    random.seed(1234);
}
```

Without a window, as in tests or when an AI plays the game, the numbers are the same each time.

## Waiting

An `async` function can wait with `await` while the game goes on, such as for a cutscene or for a server.

```ghost
import { wait } from "ghost:timer";
import "lumen:canvas";

let line = "";

async function scene() {
    line = "Who is there?";
    await wait(1500);
    line = "Nobody.";
}

function load() {
    scene();
}

function draw() {
    canvas.print(line, 20, 20);
}
```

`wait()` follows the time of the game, so it also stops while the game does. `fetch()` gets data from the internet, such as a list of high scores.

```ghost
import { fetch } from "ghost:http";

let best = [];

async function getScores() {
    try {
        const answer = await fetch("https://example.com/scores.json");
        best = answer.json();
    } catch (problem) {
        console.log("No scores:", problem.message);
    }
}
```

Never use `await` in `update()` or `draw()`. They are called again in the next frame, whether the last call is done or not.
