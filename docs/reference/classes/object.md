# Object

Somebody or something in a scene: a player, an enemy, a door. Its class is in `objects`, in a file with the same name: `Orc` is in `orc.gs`, and `IronGate` in `iron-gate.gs`. Give an object on a map the name of such a class as its kind, and Lumen makes one there. An object without a kind is only a place with a name: see `getObject()` of a `Tilemap`.

```ghost
import { Object } from "lumen:scene";

export class Orc extends Object {
    health = 22;

    update(dt) { this.move(20 * dt, 0); }

    touch(other) { this.health -= 1; }
}
```

Its public fields are its values. Each object on a map can have other ones, which are set before `begin()`. If a value is a link to another object, the field holds that object. Values can't be set for private fields.

Lumen makes those that are on a map. Make others with `new`, and add them with `scene.add()`.

### `sprite: string?`

Static. The sprite it looks like, as in `static sprite = "stone-door";`. Without it that is the sprite with the name of the class, or of the class it extends.

### `name: string`

The name of the object on the map, or an empty string.

### `x: number`

Where it stands: the middle of its lower side.

### `y: number`

Where it stands: its lower side. Objects with a smaller `y` are behind the others.

### `width: number`

How much room it takes. Walls stop this, and others touch it. It is the size of the object on the map, or what the class says, or the size of the sprite.

### `height: number`

The same, over the place where it stands. For somebody seen from above, set both to the size of the feet.

### `scene: Scene?`

The scene it is in, or `null` if it was not added yet.

### `isRemoved: boolean`

Whether it was removed from its scene.

### `move(across: number, down: number): map`

Moves it, and stops it at what is solid on the map. Multiply with `dt`, as these are pixels. Returns `x` and `y`, and `left`, `right`, `above` and `below`, which tell where it was blocked, as `move()` of a `Tilemap` does.

### `add(script)`

Adds a script to this object, and returns it.

### `remove()`

Removes it from the scene at the end of this frame.

### `begin()`

Called once, when its values are set and everybody else on the map is there.

### `update(dt)`

Called every frame. `dt` is the time since the last frame, in seconds. The animation of its sprite goes on by itself.

### `touch(other)`

Called every frame for each object that it touches.

### `draw()`

Draws it, inside the scene. Without a method of your own this is its sprite. Drawing begins in white, and a color, transform or shader that you set here is only for this object.

### `end()`

Called when it was removed, or the scene ends.
