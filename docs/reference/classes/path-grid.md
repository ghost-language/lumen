# PathGrid

A grid for pathfinding, with solid cells and cells that cost more than others.

```ghost
import { PathGrid } from "lumen:map";

let grid = new PathGrid(20, 15);
for (let row in 0..9) { grid.setSolid(8, row, true); }

let path = grid.findPath(2, 3, 16, 3);
if (path != null) {
    for (let [column, row] in path) { console.log(column, row); }
}
```

Import it from `lumen:map`. Use it for games on a grid, such as strategy games and roguelikes, and for levels that your code generates. To find a path for a character on a `Tilemap`, use `Tilemap.findPath()`, which knows the size of the character and the exact shapes of the tiles.

Columns and rows are numbered from 0.

### `new PathGrid(columns: number | Tilemap, rows?: number)`

Creates a grid in which every cell is open and costs 1. Pass a `Tilemap` instead to get a grid with one cell for each of its tiles, where a cell is solid if the middle of the tile is. The grid is a copy: it doesn't change with the map.

### `findPath(column: number, row: number, toColumn: number, toRow: number, options?: map): list?`

Finds the cheapest way from one cell to another. Returns the cells to go through as `[column, row]`, without the start, or `null` if there is no way. A diagonal step is 1.41 times as long as a straight one. It never cuts the corner of a solid cell.

Options:

- `nearest`: if `true`, goes as near as possible when there is no way.
- `diagonals`: if `false`, only moves horizontally and vertically.
- `canEnter`: a function that gets a `column` and a `row`, and returns whether that cell may be entered. Use it for what depends on who is moving, such as a gate that only opens for one side. It is called at most once for each open cell, and never for the start. A path may still pass a refused cell diagonally, as it would another character. Use `setSolid` for walls.
- `limit`: the most cells to look at before giving up.

```ghost
import { PathGrid } from "lumen:map";

let grid = new PathGrid(20, 15);
let units = [{ column: 4, row: 3 }, { column: 9, row: 3 }];

function pathFor(unit, column, row) {
    let isFree = (column, row) => !units.some((it) => it.column == column and it.row == row);
    return grid.findPath(unit.column, unit.row, column, row, { canEnter: isFree, nearest: true });
}
```

### `isSolid(column: number, row: number): boolean`

Returns whether a cell is solid. Everything outside the grid is solid.

### `setSolid(column: number, row: number, solid: boolean)`

Makes a cell solid, or opens it again.

### `getCost(column: number, row: number): number?`

Returns the cost of a cell, or `null` outside the grid.

### `setCost(column: number, row: number, cost: number)`

Sets what it costs to enter a cell. 1 is normal, 2 is like two cells, and 0.5 is a road. The cost has to be more than 0. Use `setSolid` to close a cell.

### `getColumns(): number`

Returns the number of columns.

### `getRows(): number`

Returns the number of rows.
