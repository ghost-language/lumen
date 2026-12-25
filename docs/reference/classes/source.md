# Source

A sound or a piece of music: a `.sound` or a `.song` from the editor, or a WAV, OGG or MP3 file.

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

Loads one. `"static"` is for sounds, which can be heard several times at once. `"stream"` is for music, which is read while it plays. A `.song` is always music, so nothing has to be said of it.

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

## Songs

A `.song` isn't a recording. It has notes and instruments, and is played while it is heard, so a game can change it while it plays: let the drums in when somebody is near, or go faster when time runs out. These are only for a `.song`, and what they set stays when it is played again.

```ghost
import { Source } from "lumen:audio";

let music = new Source("overworld.song");

function load() {
    music.setLooping(true);
    music.setTrackVolume("Drums", 0);
    music.play();
}

function fight() {
    music.setTrackVolume("Drums", 1);
    music.goTo("Battle");
}
```

### `setTrackVolume(track: string, volume: number)`

How loud one of its tracks is, from 0 to 1, by the name that the track has in the editor.

### `getTrackVolume(track: string): number`

How loud one of its tracks is.

### `setTempo(tempo: number)`

How many beats there are in a minute, from 20 to 400. The notes are as high as before.

### `getTempo(): number`

How many beats there are in a minute.

### `goTo(mark: string)`

Goes on from a mark that the song has in the editor. If it isn't playing, it begins there.

### `getBeat(): number`

Which beat it is at, with what has passed of it: `2.5` is in the middle of the third. This is for a game that moves with its music.
