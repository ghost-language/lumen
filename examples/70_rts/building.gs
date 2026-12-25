// Buildings: they fill cells, and the turret among them shoots.

import "ghost:math";
import { drawPicture, drawTile, FINISHED, TILE } from "./art";
import { BUILDINGS } from "./data";
import { Thing } from "./thing";
import { world } from "./world";
import { effects } from "./effects";

// How long it goes up for after it was placed.
const RISING = 1.5;

export class Building extends Thing {
    isBuilding = true;
    cells;
    private age = 0;

    // `cell` is its top left corner.
    constructor(side, kind, readonly cell) {
        super(side, kind, BUILDINGS[kind]);
        let [columns, rows] = this.data.size;
        this.cells = footprint(kind, cell);
        for (let it in this.cells) {
            world.buildings[it] = this;
            side.sees(it, this.data.sight);
        }
        this.x = (world.column(cell) + columns / 2) * TILE;
        this.y = (world.row(cell) + rows / 2) * TILE;
    }

    // The part of it that is nearest to a cell, which is what others walk up to.
    nearestCell(cell) {
        let [columns, rows] = this.data.size;
        let left = world.column(this.cell);
        let top = world.row(this.cell);
        let column = world.column(cell).clamp(left, left + columns - 1);
        let row = world.row(cell).clamp(top, top + rows - 1);
        return world.cell(column, row);
    }

    // For what is there from the start, and doesn't have to be built first.
    finish() { this.age = RISING; }

    update(dt) {
        this.age += dt;
        if (this.age > RISING and this.side.hasPower) { this.fight(dt); }
    }

    die() {
        effects.hear("blast", this);
        for (let cell in this.cells) {
            world.buildings[cell] = null;
            effects.blast(...world.middle(cell));
        }
    }

    draw() {
        let frame = math.min(FINISHED, (this.age / RISING * FINISHED).floor());
        drawPicture(this.kind, this.x, this.y, this.side.index, 0, frame);
        if (this.share < 0.5) {
            drawTile("blast", (this.age * 6).floor(), this.x - TILE / 2, this.y - TILE);
        }
    }

    drawSelection() {
        let [columns, rows] = this.data.size;
        this.drawHealth(columns * TILE, this.y - rows * TILE / 2 - 3);
    }
}

// The cells that a building would cover, or `null` if a part of it would be outside.
export function footprint(kind, cell) {
    let [columns, rows] = BUILDINGS[kind].size;
    let left = world.column(cell);
    let top = world.row(cell);
    if (!world.has(left + columns - 1, top + rows - 1)) { return null; }
    let cells = [];
    for (let row in 0..<rows) {
        for (let column in 0..<columns) { cells.push(world.cell(left + column, top + row)); }
    }
    return cells;
}
