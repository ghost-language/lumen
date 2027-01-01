# Pathfinding

Let characters find their own way around walls, water and each other.

There are two ways to do it:

- **On a map from the map editor**, `Tilemap.findPath()` finds a way for a character of any size, in pixels.
- **On a grid**, `PathGrid` finds a way from cell to cell, for strategy games, roguelikes and generated levels.

The example `17_pathfinding` shows the first one: click to walk, with others who walk around by themselves.

Both are for games seen from above. They don't know about jumping, and ignore one-way platforms.

## Walk to where the player clicks

`findPath` takes the same box as `move`, and the position to go to. It returns the positions to walk to, one after the
other:

```ghost
import "ghost:math";
import "lumen:canvas";
import { Tilemap } from "lumen:map";

const SPEED = 60;

let village = new Tilemap("village.map");
// The feet of the hero, as only they collide.
let hero = { x: 100, y: 100, width: 12, height: 8 };
let path = [];

function mousepressed(x, y) {
    let { width, height } = hero;
    path = village.findPath(hero.x, hero.y, width, height, x - width / 2, y - height / 2, { nearest: true });
}

function update(dt) {
    if (path.isEmpty()) { return; }
    let { x, y } = path[0];
    let distance = math.distance(hero.x, hero.y, x, y);
    if (distance < 0.5) {
        path.shift();
        return;
    }
    let step = math.min(distance, SPEED * dt) / distance;
    let moved = village.move(hero.x, hero.y, hero.width, hero.height, (x - hero.x) * step, (y - hero.y) * step);
    hero.x = moved.x;
    hero.y = moved.y;
}

function draw() {
    village.draw();
    canvas.filledRectangle(hero.x, hero.y, hero.width, hero.height);
}
```

`village.move` can follow every path that `findPath` returns. Characters walk straight across open ground, not from tile
to tile.

With a camera, convert the position of the click first, as the map isn't drawn where it was
([Cameras and large worlds](cameras.md)).

Without `nearest`, the result is `null` if there is no way. With it, a click on a wall or a lake leads to the nearest
place that can be reached.

## Roads and water

Give tiles a flag in the tileset editor, and say what walking over them costs. 1 is normal:

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

function pathHome(guard) {
    let home = village.getObject("barracks");
    return village.findPath(guard.x, guard.y, 12, 8, home.x, home.y, {
        costs: { road: 0.5, water: 4 },
    });
}
```

The guard now follows roads, even if they are a little longer, and only wades through water when the bridge is far away.
Costs only affect the path, not the speed. Use `hasFlag` to also move slower in water.

## Other characters and doors

The map doesn't know about your characters. Tell `findPath` with `canEnter`, which is called with a tile and returns
whether it is free:

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");
let others = [];

function pathTo(hero, x, y) {
    let taken = new Set(others.map((it) => `${village.toTile(it.x, it.y)}`));
    return village.findPath(hero.x, hero.y, 12, 8, x, y, {
        nearest: true,
        canEnter: (column, row) => !taken.contains(`${[column, row]}`),
    });
}
```

With `nearest`, you can also walk *to* somebody: their tile is taken, so the path ends next to them.

Changes made with `setTile` and `setAutoTile` are seen immediately. If players build walls, the next path goes around
them.

## On a grid

A `PathGrid` has solid cells, and cells that cost more than others:

```ghost
import { PathGrid, Tilemap } from "lumen:map";

let island = new Tilemap("island.map");
// One cell for each tile, with everything solid on the map.
let grid = new PathGrid(island);

function build(tower) {
    grid.setSolid(tower.column, tower.row, true);
}

function pathFor(tank, column, row) {
    return grid.findPath(tank.column, tank.row, column, row, { nearest: true });
}
```

Use `setCost` to keep tanks away from walls, or enemies away from the range of your towers. If different units can go to
different places, make a grid for each kind, as the example `70_rts` does for soldiers and vehicles.

## Performance

A path across a large map takes a fraction of a millisecond on a grid, and up to a few milliseconds on a map. That is
fast enough to do when something happens, such as a click, but not for every character in every frame:

- Keep the path, and look for a new one only if the goal moves or something is in the way.
- If many characters leave at once, let only a few of them look for a path in each frame.
- The slowest search is one without a result, as it looks everywhere. Set a `limit` if that happens often.
