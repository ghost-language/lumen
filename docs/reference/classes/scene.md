# Scene

A place in the game, such as a level, a house or the title. `scenes/harbor.map` and the class `Harbor` in `scenes/harbor.gs` are one scene, and either of them can be left out.

```ghost
import "lumen:canvas";
import { Scene } from "lumen:scene";

export class Harbor extends Scene {
    begin() { this.camera.follow(this.find("Player")); }

    draw() { canvas.print("Harbor", 20, 20); }
}
```

Lumen makes a scene when the game goes there: at first the one that `game.first` names, and then with `game.go()`.

### `name: string`

The name that the game went to.

### `map: Tilemap?`

The map, or `null` if the scene has none.

### `camera: Camera`

Which part of the scene is seen.

### `entities: list`

Everybody in the scene: those on the map, in the order that they have there, and then those that were added.

### `find(what)`

Returns the first entity with a name, as in `find("Player")`, or of a class, as in `find(Player)`. Returns `null` if there is none.

### `add(what)`

Adds an entity or a script, and returns it. Its `begin()` runs before the next frame is drawn, so what you set right after this is known there:

```ghost
import { Entity, Scene } from "lumen:scene";

class Orc extends Entity {}

class Harbor extends Scene {
    begin() {
        let orc = this.add(new Orc());
        orc.x = 120;
        orc.y = 80;
    }
}
```

### `begin()`

Called once, when the map and everybody on it are there and have begun.

### `update(dt)`

Called every frame, before the entities are updated. `dt` is the time since the last frame, in seconds.

### `draw()`

Called every frame after the map and the entities. It draws over them, and the camera doesn't move it: 0, 0 is the corner of the window.

### `end()`

Called when the game goes to another scene.
