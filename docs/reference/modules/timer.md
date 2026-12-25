# lumen:timer

The time, in seconds.

```ghost
import "ghost:math";
import "lumen:canvas";
import "lumen:timer";

function draw() {
    canvas.filledCircle(100, 100 + math.sin(timer.time * 3) * 10, 8);
}
```

`update(dt)` already hands over how long the last frame took, so most games need little of this.

### `time: number`

How long the game has been running.

### `delta: number`

How long the last frame took, as `update(dt)` gets it.

### `averageDelta: number`

How long a frame takes on average.

### `fps: number`

How many frames there were in the last second.

### `frame: number`

How many frames there have been.

### `getTime(): number`

The same as `timer.time`.

### `getDelta(): number`

The same as `timer.delta`.

### `getFps(): number`

The same as `timer.fps`.

### `sleep(seconds: number)`

Does nothing for some time. **The whole game stands still**, so to wait for something, count the time in `update(dt)`, or use an `async` function and `os.wait()`.
