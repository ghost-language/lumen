# Game

The game itself. There is one, called `game`.

```ghost
import { game } from "lumen:scene";

game.title = "My Game";
game.first = "harbor";
```

### `first: string?`

The name of the scene that the game begins with. Set it in `main.gs`.

### `title: string`

The title of the window.

### `scene: Scene?`

The scene that is shown, or `null` before the first one.

### `go(name: string, values: map = {})`

Goes to another scene at the end of this frame. The old one ends with everything in it, and the new one is made from the beginning. `values` are set on the new scene before its `begin()`, as in `game.go("harbor", { from: "cave" })`. Going to the scene that is shown starts it again.

### `add(script)`

Adds a script that runs in every scene, for as long as the game does. Returns the script.
