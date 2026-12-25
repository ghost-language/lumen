# Sprite

A character or a thing with animations, made in the sprite editor.

```ghost
import { Sprite } from "lumen:image";
import "lumen:keyboard";

let hero = new Sprite("hero.sprite");
let x = 100;

function update(dt) {
    if (keyboard.isDown("Right")) {
        x += 80 * dt;
        hero.play("walk");
    } else {
        hero.play("idle");
    }
    hero.update(dt);
}

function draw() {
    hero.draw(x, 100);
}
```

It comes from `lumen:image`. It begins with the first animation of the file, or goes through all of its frames if there
is none. Everybody on the screen needs one of their own, as each has its own time. The picture is loaded only once.

## Showing it

### `new Sprite(path: string)`

Loads a `.sprite`. A picture works too, as a sprite with one frame.

### `update(seconds?: number)`

Lets time go on. Without a number it is what the last frame took.

### `draw(x: number, y: number, rotation: number = 0, scaleX: number = 1, scaleY: number = scaleX, originX: number = 0, originY: number = 0)`

Draws the frame it is at. Angles are in radians, and a scale below zero mirrors it. The origin is the point of it that is at `x` and `y`, and that it turns around.

## Playing

### `play(name?: string, mode?: string)`

Plays an animation. **It can be called in every frame**: one that plays already just goes on. With `"once"` it stops at its last frame, and with `"loop"` it never does. Without a name it goes on after a pause.

### `pause()`

Stays at the frame it is at.

### `resume()`

Goes on after a pause.

### `stop()`

Goes back to the beginning and stays there.

### `reset()`

Begins again.

### `seek(seconds: number)`

Goes to a time in the animation.

### `getSpeed(): number`

How fast it plays, with 1 as it was drawn.

### `setSpeed(speed: number)`

Plays faster or slower: 2 is twice as fast.

### `clone(): Sprite`

Another one, at the same time in the same animation.

## Asking

### `isPlaying(): boolean`

Whether it moves.

### `isPaused(): boolean`

Whether it was paused or stopped.

### `isFinished(): boolean`

Whether an animation that plays `"once"` is at its end.

### `getAnimation(): string?`

The name of the animation that plays, or `null` if the file has none.

### `getAnimations(): list`

The names of all of them.

### `getFrame(): number`

Which frame of the file is shown, from 0.

### `getFrameCount(): number`

How many frames the file has.

### `getElapsed(): number`

How long the animation has played, in seconds.

### `getLength(): number`

How long the animation is, in seconds.

### `getWidth(): number`

How wide it is.

### `getHeight(): number`

How high it is.

### `getDimensions(): list`

Both, as `[width, height]`.

### `getSheet(): Spritesheet`

All of its frames, as a `Spritesheet`.
