// The ground, what stands on it, and what the player has seen of it.
//
// A cell is one number: 0 is the top left, 1 is right of it, and each row goes on where the
// last one ended. All that is known about the cells is in lists with one entry for each.

import "ghost:math";
import "lumen:filesystem";
import { drawTile, TILE } from "./art";

// The eight ways out of a cell: right, and on clockwise. A unit's `facing` is one of these.
export const WAYS = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];

const ORE_IN_A_CELL = 300;

class World {
    columns = 0;
    rows = 0;
    ground = [];
    ore = [];
    units = [];
    buildings = [];
    seen = [];
    starts = [];

    load(path) {
        let lines = filesystem.readAsset(path).trim().split("\n").map((it) => it.trim());
        this.columns = lines[0].length();
        this.rows = lines.length();
        this.ground = lines.join("").split("");
        this.ore = this.ground.map((it) => it == "o" ? ORE_IN_A_CELL : 0);
        this.units = this.ground.map((it) => null);
        this.buildings = this.ground.map((it) => null);
        this.seen = this.ground.map((it) => false);
        this.starts = ["1", "2"].map((it) => this.ground.indexOf(it));
    }

    get width() { return this.columns * TILE; }
    get height() { return this.rows * TILE; }

    cell(column, row) { return row * this.columns + column; }
    column(cell) { return cell % this.columns; }
    row(cell) { return (cell / this.columns).floor(); }

    has(column, row) {
        return column >= 0 and row >= 0 and column < this.columns and row < this.rows;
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

    draw(camera) {
        camera.eachCell((cell, x, y) => {
            // Always the same for a cell, and with no pattern that anybody would notice.
            let pick = (cell * cell * 31 + cell * 17) % 101;
            if (this.ground[cell] == "#") {
                let below = cell + this.columns;
                let isEdge = below < this.ground.length() and this.ground[below] != "#";
                drawTile(isEdge ? "cliff" : "rock", pick, x, y);
            } else {
                drawTile("sand", pick, x, y);
            }
            if (this.ore[cell] > 0) {
                drawTile("ore", math.min(2, (this.ore[cell] / 101).floor()), x, y);
            }
        });
    }

    // How many steps it is from one cell to another, if nothing is in the way.
    steps(a, b) {
        let across = (this.column(a) - this.column(b)).abs();
        let down = (this.row(a) - this.row(b)).abs();
        return math.max(across, down);
    }

    // Whether something could drive there: no rock, and no building.
    isOpen(cell) { return this.ground[cell] != "#" and this.buildings[cell] == null; }

    isFree(cell) { return this.isOpen(cell) and this.units[cell] == null; }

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
                if (this.has(column, row) and !known.has(beside) and this.ground[beside] != "#") {
                    known[beside] = true;
                    queue.push(beside);
                }
            }
        }
        return found;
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

    // Lifts the shroud in a circle around a cell.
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
