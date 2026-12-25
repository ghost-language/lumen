# Source

A sound or a piece of music, from a WAV, OGG or MP3 file.

```ghost
import { Source } from "lumen:audio";

let step = new Source("step.wav");
let music = new Source("music.ogg", "stream");

function load() {
    music.setLooping(true);
    music.fadeIn(2);
}
```

It comes from `lumen:audio`.

## Playing

### `new Source(path: string, kind = "static")`

Loads one. `"static"` is for sounds, which can be heard several times at once. `"stream"` is for music, which is read while it plays.

### `play()`

Plays it from the beginning.

### `stop()`

Stops it.

### `pause()`

Holds it where it is.

### `resume()`

Goes on after a pause.

### `isPlaying(): boolean`

Whether it can be heard.

### `isPaused(): boolean`

Whether it was paused.

### `setLooping(enabled: boolean)`

Whether it begins again at its end.

### `isLooping(): boolean`

Whether it begins again at its end.

### `clone(): Source`

Another one of the same sound, with its own volume. Only for `"static"` ones.

## How it sounds

### `setVolume(volume: number)`

How loud it is, from 0 to 1.

### `getVolume(): number`

How loud it is.

### `fadeIn(seconds: number)`

Plays it, and gets louder over some time.

### `fadeOut(seconds: number)`

Gets quieter over some time, and stops.

### `setPanning(left: number, right: number)`

How loud each side is, from 0 to 1. Only for `"static"` ones.

### `setPosition(angle: number, distance: number)`

Where it comes from: an angle in degrees, with 0 ahead and 90 to the right, and a distance from 0 to 1. Only for `"static"` ones.

### `clearEffects()`

Is heard from both sides alike again.
