// The map, what stands on it, and what the player has seen of it.
//
// A cell is one number: 0 is the top left, 1 is right of it, and each row goes on where the
// last one ended. All that is known about the cells is in lists with one entry for each.

import "ghost:math";
import { PathGrid, Tilemap } from "lumen:map";
import { TILE } from "./art";

// Which layers of the map show what kind of ground there is, with the top one first.
const GROUNDS = ["Trees", "Trees 2", "Hills", "Lakes", "Paths", "Land"];

// How much ore there is in a small heap. A middling one has twice, and a large one three times that.
const HEAP = 100;

// The eight ways out of a cell: right, and on clockwise.
export const WAYS = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];

// How much further a cell is for a vehicle, for each blocked one around it.
const NARROW = 0.6;

class World {
    // What the player has seen, and the cells that look different on the radar now.
    seen = [];
    changed = [];

    ore = [];

    isBlocked = [];
    units = [];
    buildings = [];

    // How many of the cells around each are blocked. Vehicles keep away from those.
    narrow = [];

    // What Lumen looks for a path on. They differ in how much room there has to be.
    private soldierGrid = null;
    private vehicleGrid = null;

    columns = 0;
    rows = 0;
    // The map from the map editor. What changes in the game changes in it, too.
    map = null;

    load(path) {
        this.map = new Tilemap(path);
        this.map.setVisible("Fog", true);
        this.columns = this.map.getColumns();
        this.rows = this.map.getRows();
        let cells = 0..<this.columns * this.rows;
        this.isBlocked = cells.map((it) => this.map.isSolid(...this.middle(it)));
        this.ore = cells.map((it) => this.map.getValues("Ore", this.column(it), this.row(it))?.amount ?? 0);
        this.units = cells.map((it) => null);
        this.buildings = cells.map((it) => null);
        this.narrow = cells.map((it) => 0);
        this.soldierGrid = new PathGrid(this.map);
        this.vehicleGrid = new PathGrid(this.map);
        for (let cell, it in this.isBlocked) {
            if (it) { this.close(cell, true); }
        }
        this.seen = cells.map((it) => false);
        this.changed = [];
    }

    // Closes a cell for everybody, or opens it again.
    private close(cell, isClosed) {
        let [column, row] = [this.column(cell), this.row(cell)];
        this.soldierGrid.setSolid(column, row, isClosed);
        // There has to be room for all of a vehicle, which is three cells wide.
        for (let it in math.max(column - 1, 0)..math.min(column + 1, this.columns - 1)) {
            let hasWall = (-1..1).some((across) => this.soldierGrid.isSolid(it + across, row));
            this.vehicleGrid.setSolid(it, row, hasWall);
        }
        for (let [across, down] in WAYS) {
            let beside = this.inside(column + across, row + down);
            this.narrow[beside] += isClosed ? 1 : -1;
            let cost = 1 + math.min(this.narrow[beside], 3) * NARROW;
            this.vehicleGrid.setCost(this.column(beside), this.row(beside), cost);
        }
    }

    // A vehicle that has too little room already, as a wall was built there, gets out like a soldier.
    gridFor(unit) {
        return unit.isSoldier or !this.fits(unit.cell, unit) ? this.soldierGrid : this.vehicleGrid;
    }

    // Where a side begins: the cell for its first building, and the one where its soldiers wait.
    startOf(name) {
        let base = this.map.getObjects("base").find((it) => it.values.side == name);
        let rally = this.map.getObject(base.values.rally);
        return [this.cellAt(base.x, base.y), this.cellAt(rally.x, rally.y)];
    }

    get width() { return this.columns * TILE; }
    get height() { return this.rows * TILE; }

    cell(column, row) { return row * this.columns + column; }
    column(cell) { return cell % this.columns; }
    row(cell) { return (cell / this.columns).floor(); }

    has(column, row) {
        return column >= 0 and row >= 0 and column < this.columns and row < this.rows;
    }

    // The cell there, or the nearest one if that is outside.
    inside(column, row) {
        return this.cell(column.clamp(0, this.columns - 1), row.clamp(0, this.rows - 1));
    }

    // The cell at a place in the world, or `null` outside of it.
    cellAt(x, y) {
        let column = (x / TILE).floor();
        let row = (y / TILE).floor();
        return this.has(column, row) ? this.cell(column, row) : null;
    }

    middle(cell) {
        return [(this.column(cell) + 0.5) * TILE, (this.row(cell) + 0.5) * TILE];
    }

    // Whether there is a road at a place. The tiles of one have that flag.
    isRoad(x, y) { return this.map.hasFlag("road", x, y); }

    // How many steps it is from one cell to another, if nothing is in the way.
    steps(a, b) {
        let across = (this.column(a) - this.column(b)).abs();
        let down = (this.row(a) - this.row(b)).abs();
        return math.max(across, down);
    }

    // Whether a unit could go there. Some buildings let some units through.
    isOpen(cell, unit = null) {
        if (this.isBlocked[cell]) { return false; }
        let building = this.buildings[cell];
        return building == null or (unit != null and building.lets(unit));
    }

    // Whether there is room for all of a unit. A soldier needs one cell, and a vehicle also those
    // beside it, or it would drive with a track inside of a wall.
    fits(cell, unit) {
        if (unit.isSoldier) { return this.isOpen(cell, unit); }
        let column = this.column(cell);
        if (column == 0 or column == this.columns - 1) { return false; }
        return this.isOpen(cell, unit) and this.isOpen(cell - 1, unit) and this.isOpen(cell + 1, unit);
    }

    // Whether a unit may stay there. A barrel is longer than its tank, so one that is parked beside
    // a wall would have it stuck in there.
    canPark(cell, unit) {
        if (!this.fits(cell, unit)) { return false; }
        return unit.isSoldier or (this.isOpen(cell - 2, unit) and this.isOpen(cell + 2, unit));
    }

    // Whether nobody stands there, not even with a part of a vehicle.
    isFree(cell) {
        let isWide = (it) => it != null and !it.isSoldier;
        if (isWide(this.units[cell - 1]) or isWide(this.units[cell + 1])) { return false; }
        return this.units[cell] == null and this.isOpen(cell);
    }

    // Whether two units would touch if they were in these cells. A vehicle is three cells wide
    // and two deep.
    touches(unit, cell, other, there) {
        let across = (this.column(cell) - this.column(there)).abs();
        let down = (this.row(cell) - this.row(there)).abs();
        if (unit.isSoldier and other.isSoldier) { return cell == there; }
        if (unit.isSoldier or other.isSoldier) { return across < 2 and down < 1; }
        return across < 3 and down < 2;
    }

    // Who is in the way of a unit that wants to go to a cell, or `null`. Whoever touches it
    // already is not in the way as long as they don't get any closer.
    blocker(unit, cell) {
        for (let down in -1..1) {
            for (let across in -2..2) {
                let there = this.inside(this.column(cell) + across, this.row(cell) + down);
                let other = this.units[there];
                if (other == null or there == unit.cell or !this.touches(unit, cell, other, there)) { continue; }
                if (there == cell or this.steps(there, cell) < this.steps(there, unit.cell)) { return other; }
            }
        }
        return null;
    }

    // The nearest cells to one that are free, going around whatever is in the way.
    freeCells(start, count) {
        let found = [];
        let queue = [start];
        let known = {};
        known[start] = true;
        let next = 0;
        while (next < queue.length() and found.length() < count) {
            let cell = queue[next];
            next++;
            if (this.isFree(cell)) { found.push(cell); }
            for (let [across, down] in WAYS) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let beside = this.cell(column, row);
                if (this.has(column, row) and !known.has(beside) and !this.isBlocked[beside]) {
                    known[beside] = true;
                    queue.push(beside);
                }
            }
        }
        return found;
    }

    // A place for each unit, as near to a cell as there is room, so that none of them touch.
    placesFor(units, near) {
        let cells = this.freeCells(near, units.length() * 9 + 9);
        let taken = [];
        return units.map((unit) => {
            let place = cells.find((it) => {
                return this.canPark(it, unit) and !taken.some(([other, there]) => this.touches(unit, it, other, there));
            });
            taken.push([unit, place ?? near]);
            return place ?? near;
        });
    }

    // Puts a building on its cells, or takes it away from there. A gate is no obstacle.
    fill(cells, building) {
        for (let cell in cells) {
            let gone = this.buildings[cell];
            if (gone != null and !gone.isGate) { this.close(cell, false); }
            if (building != null and !building.isGate) { this.close(cell, true); }
            this.buildings[cell] = building;
        }
    }

    // The nearest cell with ore where nobody else is, or `null`.
    findOre(unit) {
        let best = null;
        let least = math.infinity;
        for (let cell, ore in this.ore) {
            if (ore > 0 and this.fits(cell, unit)) {
                let steps = this.steps(unit.cell, cell);
                if (steps < least and this.blocker(unit, cell) == null) {
                    best = cell;
                    least = steps;
                }
            }
        }
        return best;
    }

    // Takes up to so much ore out of a cell, and answers how much there was.
    takeOre(cell, wanted) {
        let taken = math.min(wanted, this.ore[cell]);
        let before = (this.ore[cell] / HEAP).ceil();
        this.ore[cell] -= taken;
        let left = (this.ore[cell] / HEAP).ceil();
        if (left < before) {
            // The next smaller heap is two tiles further left, as there are two of each size.
            let at = ["Ore", this.column(cell), this.row(cell)];
            this.map.setTile(...at, left == 0 ? null : this.map.getTile(...at) - 2);
            if (left == 0 and this.seen[cell]) { this.changed.push(cell); }
        }
        return taken;
    }

    // Lifts the fog in a circle around a cell.
    reveal(cell, sight) {
        for (let down in -sight..sight) {
            for (let across in -sight..sight) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let isNear = across * across + down * down <= sight * sight + 1;
                if (!isNear or !this.has(column, row)) { continue; }
                let there = this.cell(column, row);
                if (this.seen[there]) { continue; }
                this.seen[there] = true;
                this.changed.push(there);
                this.map.setAutoTile("Fog", column, row, null);
            }
        }
    }

    // What kind of ground is in a cell, as the name of its topmost layer.
    groundAt(cell) {
        let hasTile = (layer) => this.map.getTile(layer, this.column(cell), this.row(cell)) != null;
        return GROUNDS.find(hasTile) ?? "Sea";
    }
}

export const world = new World();
