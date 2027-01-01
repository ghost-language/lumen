# Tilemap

A map from the map editor, with its tiles, collisions and objects.

```ghost
import "lumen:canvas";
import "lumen:keyboard";
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");
let { x, y } = village.getObject("start");

function update(dt) {
    let across = 0;
    if (keyboard.isDown("Left")) { across = -60 * dt; }
    if (keyboard.isDown("Right")) { across = 60 * dt; }
    let moved = village.move(x, y, 12, 10, across, 0);
    x = moved.x;
    y = moved.y;
}

function draw() {
    village.draw();
    canvas.filledRectangle(x, y, 12, 10);
}
```

Import it from `lumen:map`. Animated tiles play automatically, and only the visible part of the map is drawn. Layers with parallax scroll at their own speed when the canvas is translated.

Pass a **layer** by its name or its number. Layers, columns, rows and tiles are numbered from 0.

### `new Tilemap(path: string)`

Loads a `.map`.

## Drawing

### `draw(x: number = 0, y: number = 0)`

Draws all layers.

### `drawSorted(things: list)`

Draws the map together with the game's characters and objects, sorted by depth. A character in front of a tree is drawn over it, and a character behind it is hidden by it. Each item is a map with `y`, the position of its feet, and `draw`, a function that draws it.

```ghost
import { Tilemap } from "lumen:map";
import { Sprite } from "lumen:image";

let village = new Tilemap("village.map");
let hero = new Sprite("hero.sprite");
let x = 100;
let y = 100;

function draw() {
    village.drawSorted([
        { "y": y + hero.getHeight(), "draw": () => hero.draw(x, y) },
    ]);
}
```

Mark tall objects such as trees and houses on the *Depth* tab of the tileset editor.

### `drawLayer(layer: string | number, x: number = 0, y: number = 0)`

Draws one layer.

### `drawBelow(layer: string | number, x: number = 0, y: number = 0)`

Draws all layers below the given one, not including it. This is enough for simple maps. If characters can walk both in front of and behind trees or houses, use `drawSorted`.

### `drawAbove(layer: string | number, x: number = 0, y: number = 0)`

Draws all layers above the given one, not including it.

## Collisions

### `move(x: number, y: number, width: number, height: number, byX: number, byY: number): map`

Moves a box and stops it at solid tiles. The box slides along walls and follows slopes. Returns the new `x` and `y`, and `left`, `right`, `above` and `below`, which tell where it was blocked: if `below` is true, the box is standing on the ground.

### `findPath(x: number, y: number, width: number, height: number, toX: number, toY: number, options?: map): list?`

Finds the shortest way for a box around everything solid. Returns the positions to move to, one after the other, each with `x` and `y`, or `null` if there is no way. The start isn't one of them, so the list is empty if the box is already there. Pass the same box as to `move`, which can follow every path.

Options:

- `nearest`: if `true`, goes as near as possible when there is no way, for example when the player clicks on a wall.
- `diagonals`: if `false`, only moves horizontally and vertically.
- `costs`: how slow tiles with a flag are, such as `{ water: 4, road: 0.5 }`. 1 is normal, and a path takes a detour where it is cheaper. If tiles lie on top of each other, the topmost with one of the flags counts.
- `canEnter`: a function that gets a `column` and a `row`, and returns whether the box may enter that tile. Use it for what the map doesn't know, such as other characters and locked doors. It is called at most once for each tile, and never for the tiles the box is on.
- `limit`: the most places to look at before giving up.

```ghost
import "ghost:math";
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");
let hero = { x: 100, y: 100 };
let path = [];

function mousepressed(x, y) {
    path = village.findPath(hero.x, hero.y, 12, 10, x - 6, y - 5, { nearest: true });
}

function update(dt) {
    if (path.isEmpty()) { return; }
    let { x, y } = path[0];
    let distance = math.distance(hero.x, hero.y, x, y);
    let step = math.min(distance, 60 * dt);
    if (distance < 0.5) {
        path.shift();
    } else {
        let moved = village.move(hero.x, hero.y, 12, 10, (x - hero.x) / distance * step, (y - hero.y) / distance * step);
        hero.x = moved.x;
        hero.y = moved.y;
    }
}
```

See [Pathfinding](../../guides/pathfinding.md) for more. For a game on a grid, such as a strategy game, use `PathGrid`.

### `isSolid(x: number, y: number, width: number = 0, height: number = 0): boolean`

Returns whether a point, or any part of a box, is solid. Everything outside the map is solid.

### `hasFlag(name: string, x: number, y: number, width: number = 0, height: number = 0): boolean`

Returns whether a tile at a point, or in a box, has a flag such as `"water"` or `"ladder"`. Flags are set in the tileset editor, and the game decides what they mean.

### `getFlags(layer: string | number, column: number, row: number): list`

Returns the names of all flags on a tile.

## Objects

### `getObject(name: string): map?`

Returns an object by its name, such as the player's starting point, or `null` if there is none. An object has `name`, `kind`, `x`, `y`, `width`, `height`, `points` with the `x` and `y` of each corner, and `values` with the values that were added in the editor. A value that links to another object contains its name.

### `getObjects(kind?: string): list`

Returns all objects, or those of one kind.

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

for (let door in village.getObjects("door")) {
    console.log(door.values.to);
}
```

### `getObjectsAt(x: number, y: number, width: number = 0, height: number = 0): list`

Returns all objects that contain a point or touch a box.

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

function isInShop(hero) {
    return village.getObjectsAt(hero.x, hero.y).some((it) => it.kind == "shop");
}
```

## Tiles

### `toTile(x: number, y: number): list`

Converts a position to a tile, as `[column, row]`.

### `getTile(layer: string | number, column: number, row: number): number?`

Returns the tile at a position, or `null` if it is empty.

### `setTile(layer: string | number, column: number, row: number, tile: number?)`

Changes a tile, or removes it with `null`. This only affects this `Tilemap`, not the file.

### `getAutoTile(layer: string | number, column: number, row: number): string?`

Returns the name of the auto tile at a position, or `null` if the tile there isn't part of one.

### `setAutoTile(layer: string | number, column: number, row: number, name: string?)`

Places an auto tile, or removes what is there with `null`. It picks the tile that fits its surroundings, and so do the
tiles around it, like in the map editor. Use it for whatever changes while the game runs, such as walls that players
build. This only affects this `Tilemap`, not the file.

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

function mousepressed(x, y, button) {
    let [column, row] = village.toTile(x, y);
    village.setAutoTile("Walls", column, row, button == "left" ? "Wall" : null);
}
```

### `getValues(layer: string | number, column: number, row: number): map?`

Returns the values that were added to the tile in the editor, or `null` if there is no tile.

## Layers and size

### `getLayers(): list`

Returns the names of all layers, from bottom to top.

### `isVisible(layer: string | number): boolean`

Returns whether a layer is visible.

### `setVisible(layer: string | number, enabled: boolean)`

Shows or hides a layer, such as the roof of a house when the player goes inside.

### `getWidth(): number`

Returns the width of the map, in pixels.

### `getHeight(): number`

Returns the height of the map, in pixels.

### `getDimensions(): list`

Returns the size of the map as `[width, height]`, in pixels.

### `getColumns(): number`

Returns the number of columns.

### `getRows(): number`

Returns the number of rows.

### `getTileWidth(): number`

Returns the width of a tile, in pixels.

### `getTileHeight(): number`

Returns the height of a tile, in pixels.
