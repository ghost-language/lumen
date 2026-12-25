# lumen:audio

Sounds and music, one by one and all together.

```ghost
import audio, { Source } from "lumen:audio";

let jump = new Source("jump.wav");
let music = new Source("music.ogg", "stream");

function load() {
    music.setLooping(true);
    music.play();
    audio.setVolume(0.8);
}

function keypressed(key) {
    if (key == "Space") { jump.play(); }
}
```

A sound is a `Source`, made from a `.sound` or a `.song` of the editor, or from a WAV, OGG or MP3 file. Up to 32 of them are heard at once.

### `play(source: Source)`

Plays a sound, just as its own `play()` does.

### `stop(source?: Source)`

Stops one sound, or all of them.

### `pause()`

Holds everything that plays, as a pause menu does.

### `resume()`

Lets everything go on after `audio.pause()`.

### `setVolume(volume: number)`

How loud everything is, from 0 to 1. This is the one to put in a game's settings.

### `getVolume(): number`

How loud everything is.
