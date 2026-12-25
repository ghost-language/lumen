# Changing a game while it runs

A game that runs in the editor, or with `lumen --watch`, has what you save at once, with the player where they were.

**What you changed runs again, and everything else keeps what it has.**

```ghost
let score = 0;
const GRAVITY = 900;

class Player {
    speed = 100;
    fall(dt) { this.speed += GRAVITY * dt; }
}
```

| You change | What happens |
| --- | --- |
| a function or a method | it does the new thing from the next frame on, for every instance |
| `const GRAVITY = 900` to `700` | gravity is 700, and so is every `const` worked out from it |
| `speed = 100` to `150` | every `Player` that is there has a speed of 150 |
| anything else in the file | `score` stays what it was |
| a picture or a sound | everything that uses it has the new one |
| any other file | `reloaded(files)` is called, so that the game can read it again |

`reloaded(files)` is called each time, with the paths of what was saved. It is the place to
read a map again, or to make something new out of a value that was changed:

```ghost
import "ghost:json";
import "lumen:filesystem";

let town = json.decode(filesystem.readAsset("town.json"));

function reloaded(files) {
    if (files.contains("town.json")) {
        town = json.decode(filesystem.readAsset("town.json"));
    }
}
```

A file with a mistake is reported in the console and the game goes on without it. If the
error window is up, saving a file that puts it right carries on. A game that never got
through `load()` starts again.

Calls and loops that stand outside of any function are not run again: they set the game up,
and doing that twice would be wrong. The console says which new ones wait for the next start.
A function that was made inside another one, and that something keeps, does the old thing
until it is made again.
