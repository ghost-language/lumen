# Tilemap

A map from the map editor: its tiles, what is in the way, and the things on it.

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

It comes from `lumen:map`. Water and other tiles that move do so by themselves, and only what can be seen is drawn.

A **layer** is given by its name, or by its number from 0. Columns, rows and tiles are counted from 0 too.

### `new Tilemap(path: string)`

Loads a `.map`.

## Drawing it

### `draw(x: number = 0, y: number = 0)`

Draws all of its layers.

### `drawSorted(things: list)`

Draws the map together with what the game has on it, so that somebody in front of a tree covers it, and somebody behind it is covered. Each thing is a map with `y`, where its feet are, and `draw`, a function that draws it.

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

Which tiles stand up, as trees and houses do, is said in the map editor, on the page *Depth* of a tile sheet.

### `drawLayer(layer: string | number, x: number = 0, y: number = 0)`

Draws one layer.

### `drawBelow(layer: string | number, x: number = 0, y: number = 0)`

Draws all layers below one, without that one. With people between two layers, a tree covers them even when they are in front of it, so a game with trees and houses uses `drawSorted`.

### `drawAbove(layer: string | number, x: number = 0, y: number = 0)`

Draws all layers above one, without that one.

## Walking on it

### `move(x: number, y: number, width: number, height: number, byX: number, byY: number): map`

How far a box can go. It stops at what is in the way, slides along walls, and goes up and down slopes. The answer has the `x` and `y` that it comes to, and `left`, `right`, `above` and `below`, which say where it was stopped: with `below`, somebody stands on the ground.

### `isSolid(x: number, y: number, width: number = 0, height: number = 0): boolean`

Whether something is in the way at a point, or anywhere in a box. Everything outside of the map is.

### `hasFlag(name: string, x: number, y: number, width: number = 0, height: number = 0): boolean`

Whether a tile there has a flag, such as `"water"` or `"ladder"`. Tiles get them in the map editor, and what they mean is up to the game.

### `getFlags(layer: string | number, column: number, row: number): list`

The names of all flags that one tile has.

## The things on it

### `getObject(name: string): map?`

One object by its name, such as where the player starts, or `null`. It has `name`, `kind`, `x`, `y`, `width`, `height`, and `values` with what was written beside it in the editor.

### `getObjects(kind?: string): list`

All objects, or those of one kind.

```ghost
import { Tilemap } from "lumen:map";

let village = new Tilemap("village.map");

for (let door in village.getObjects("door")) {
    console.log(door.values.to);
}
```

## Its tiles

### `toTile(x: number, y: number): list`

Which column and row a place is in, as `[column, row]`.

### `getTile(layer: string | number, column: number, row: number): number?`

Which tile is there, or `null` if there is none.

### `setTile(layer: string | number, column: number, row: number, tile: number?)`

Puts another tile there, or takes it away with `null`. That is only so for this `Tilemap`, and the file stays as it is.

### `getValues(layer: string | number, column: number, row: number): map`

What was written about the tile in the editor.

## Its layers and its size

### `getLayers(): list`

The names of its layers, from the lowest.

### `isVisible(layer: string | number): boolean`

Whether a layer is drawn.

### `setVisible(layer: string | number, enabled: boolean)`

Shows or hides a layer, such as the roof of a house that somebody goes into.

### `getWidth(): number`

How wide it is, in pixels.

### `getHeight(): number`

How high it is, in pixels.

### `getDimensions(): list`

Both, as `[width, height]`.

### `getColumns(): number`

How many tiles are beside each other.

### `getRows(): number`

How many rows of tiles there are.

### `getTileWidth(): number`

How wide a tile is, in pixels.

### `getTileHeight(): number`

How high a tile is, in pixels.
