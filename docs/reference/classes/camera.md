# Camera

Which part of a scene is seen. Each scene has one as `camera`.

```ghost
import { Scene } from "lumen:scene";

class Harbor extends Scene {
    begin() {
        this.camera.zoom = 4;
        this.camera.follow(this.find("Player"));
    }
}
```

### `x: number`

The left edge of what is seen.

### `y: number`

The top of what is seen.

### `zoom: number`

How large everything is drawn. 2 is twice the size.

### `width: number`

How much of the scene is seen across.

### `height: number`

How much of the scene is seen down.

### `follow(target)`

Keeps an object in the middle, or anything else with an `x` and a `y`. It stops at the edges of the map. Pass `null` to stop following.

### `lookAt(x: number, y: number)`

Shows a place in the middle, as far as the edges of the map allow.

### `toWorld(x: number, y: number): list`

Returns where in the scene a place in the window is, as `[x, y]`. Use it with `mouse.getPosition()`.

### `toScreen(x: number, y: number): list`

Returns where in the window a place of the scene is.
