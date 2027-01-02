# Script

Something that an entity, a scene or the game does, in a class of its own. Use one for what several of them share, and for what the whole game needs, such as a clock. Scripts are in the folder `scripts`.

```ghost
import { Entity, Script } from "lumen:scene";

class Spin extends Script {
    speed = 90;

    update(dt) { this.owner.angle += this.speed * dt; }
}

class Coin extends Entity {
    angle = 0;

    begin() { this.add(new Spin()); }
}
```

What it is added to says how long it lasts: as long as that entity or that scene, or with `game.add()` the whole time.

Add a script with `add()`. Each can only be added once, so make another one with `new` for the next entity.

### `owner`

The entity or the scene that it was added to, or `game`.

### `scene: Scene?`

The scene of its owner. For a script of the game it is the scene that is shown.

### `remove()`

Removes it from its owner at the end of this frame.

### `begin()`

Called once, after its owner has begun.

### `update(dt)`

Called every frame after the `update(dt)` of its owner. Scripts of the game are updated before the scene.

### `touch(other)`

Called every frame for each entity that its owner touches, if that is an entity.

### `draw()`

Called every frame after the `draw()` of its owner. It begins in white, whatever its owner has set. Scripts of the game draw over the scene.

### `end()`

Called when it was removed, or its owner ends.
