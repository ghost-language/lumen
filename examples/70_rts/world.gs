// The map, what stands on it, and what the player has seen of it.
//
// A cell is one number: 0 is the top left, 1 is right of it, and each row goes on where the
// last one ended. All that is known about the cells is in lists with one entry for each.

import "lumen:filesystem";
import { TILE } from "./art";
import "ghost:math";

// The eight ways out of a cell: right, and on clockwise.
export const WAYS = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];

// Nobody gets through a hill, water, the sea or trees.
const BLOCKED = "#=~^";

const ORE_IN_A_CELL = 300;

class World {
    columns = 0;
    rows = 0;
    map = [];
    isBlocked = [];
    ore = [];
    units = [];
    buildings = [];
    seen = [];
    starts = [];

    load(path) {
        let lines = filesystem.readAsset(path).trim().split("\n").map((it) => it.trim());
        this.columns = lines[0].length();
        this.rows = lines.length();
        this.map = lines.join("").split("");
        this.isBlocked = this.map.map((it) => BLOCKED.contains(it));
        this.ore = this.map.map((it) => it == "o" ? ORE_IN_A_CELL : 0);
        this.units = this.map.map((it) => null);
        this.buildings = this.map.map((it) => null);
        this.seen = this.map.map((it) => false);
        this.starts = ["1", "2"].map((it) => this.map.indexOf(it));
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

    // Whether there is no sea beside a cell.
    isAlike(cell) {
        return WAYS.every(([across, down]) => {
            return this.map[this.inside(this.column(cell) + across, this.row(cell) + down)] != "~";
        });
    }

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

    isFree(cell, unit = null) { return this.units[cell] == null and this.isOpen(cell, unit); }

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

    // A place for each unit, as near to a cell as there is room. Vehicles are wider than a cell,
    // so nobody else may stop beside them.
    placesFor(units, near) {
        let cells = this.freeCells(near, units.length() * 6 + 6);
        let taken = {};
        return units.map((unit) => {
            let isVehicle = unit.data.armor == "vehicle";
            let around = (cell) => {
                return isVehicle ? WAYS.map(([across, down]) => cell + this.cell(across, down)) : [];
            };
            let place = cells.find((it) => {
                return !taken.has(it) and !around(it).some((beside) => taken[beside] == "unit");
            });
            if (place == null) { return near; }
            for (let it in around(place)) { taken[it] = taken[it] ?? "room"; }
            taken[place] = "unit";
            return place;
        });
    }

    // The nearest cell with ore that nobody else is on, or `null`.
    findOre(start) {
        let best = null;
        let least = math.infinity;
        for (let cell, ore in this.ore) {
            if (ore > 0 and (cell == start or this.isFree(cell))) {
                let steps = this.steps(start, cell);
                if (steps < least) {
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
        this.ore[cell] -= taken;
        return taken;
    }

    // Lifts the clouds in a circle around a cell.
    reveal(cell, sight) {
        for (let down in -sight..sight) {
            for (let across in -sight..sight) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let isNear = across * across + down * down <= sight * sight + 1;
                if (isNear and this.has(column, row)) { this.seen[this.cell(column, row)] = true; }
            }
        }
    }
}

export const world = new World();
