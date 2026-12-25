# Animation

Some frames of a `Spritesheet`, one after the other.

```ghost
import { Animation, Spritesheet } from "lumen:image";

let sheet = new Spritesheet("people.png", 16, 24);
let walk = new Animation(sheet, [4, 5, 6, 7], 0.16);

function update(dt) {
    walk.update(dt);
}

function draw() {
    walk.draw(100, 100);
}
```

It comes from `lumen:image`. If you draw in Lumen's sprite editor, use a `Sprite` instead: it knows its animations.

## Showing it

### `new Animation(sheet: Spritesheet, frames: list, seconds: number, mode = "loop")`

Goes through some frames, each for some seconds. With `"loop"` it begins again, with `"pingpong"` it goes back and forth, and with `"once"` it stops at the last one.

### `update(seconds?: number)`

Lets time go on. Without a number it is what the last frame took.

### `draw(x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws the frame it is at. Angles are in radians, and a scale below zero mirrors it. The origin is the point of it that is at `x` and `y`, and that it turns around.

## Playing

### `play()`

Goes on from where it is.

### `pause()`

Stays at the frame it is at.

### `resume()`

Goes on after a pause.

### `stop()`

Goes back to the beginning and stays there.

### `reset()`

Begins again.

### `seek(seconds: number)`

Goes to a time in it.

### `clone(): Animation`

Another one, with a time of its own. Two people who walk need one each.

### `getDuration(): number`

How long each frame is shown, in seconds.

### `setDuration(seconds: number)`

Shows each frame for another time.

### `getSpeed(): number`

How fast it plays, with 1 as usual.

### `setSpeed(speed: number)`

Plays faster or slower. Below zero it goes backwards.

### `getMode(): string`

What it does at the end: `"loop"`, `"pingpong"` or `"once"`.

### `setMode(mode: string)`

Changes what it does at the end.

## Asking

### `isPlaying(): boolean`

Whether it moves.

### `isPaused(): boolean`

Whether it was paused or stopped.

### `isFinished(): boolean`

Whether it plays `"once"` and is at its end.

### `getFrame(): number`

Which frame of the sheet is shown.

### `getFrameCount(): number`

How many frames it goes through.

### `getElapsed(): number`

How long it has played, in seconds.

### `getLength(): number`

How long all of it is, in seconds.

### `getSheet(): Spritesheet`

The sheet that its frames are from.
