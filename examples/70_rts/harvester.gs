// The vehicle that a side lives on. It looks for ore, fills up, brings it to a refinery, and
// begins again, without being told.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { TILE } from "./art";
import { Unit } from "./unit";
import { world } from "./world";

// How many credits fit in, and how many it takes and gives in a second.
const LOAD = 500;
const MINING = 70;
const EMPTYING = 250;

export class Harvester extends Unit {
    private cargo = 0;
    private isFull = false;

    constructor(side, cell) { super(side, "harvester", cell); }

    idle(dt) {
        if (this.isFull) { this.deliver(dt); } else { this.mine(dt); }
    }

    private mine(dt) {
        if (world.ore[this.cell] > 0) {
            this.cargo += world.takeOre(this.cell, MINING * dt);
            this.isFull = this.cargo >= LOAD;
            return;
        }
        let ore = world.findOre(this.cell);
        if (ore != null) { this.moveTo(ore); } else { this.isFull = this.cargo > 0; }
    }

    private deliver(dt) {
        let refinery = this.side.nearest("refinery", this.cell);
        if (refinery == null) { return; }
        let cell = refinery.nearestCell(this.cell);
        if (world.steps(this.cell, cell) > 1) {
            this.moveTo(cell);
            return;
        }
        let part = math.min(this.cargo, EMPTYING * dt);
        this.cargo -= part;
        this.side.credits += part;
        this.isFull = this.cargo > 0;
    }

    // It moves often enough by itself.
    makeWay() {}

    drawSelection() {
        super.drawSelection();
        canvas.setColor(color.yellow);
        canvas.filledRectangle(this.x - TILE / 2, this.y + 6, TILE * math.min(1, this.cargo / LOAD), 1);
        canvas.setColor(color.white);
    }
}
