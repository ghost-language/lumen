# lumen:map

Contains the classes `Tilemap`, for maps from the map editor, and `PathGrid`, for pathfinding on a grid.

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

function draw() {
    village.draw();
}
```
