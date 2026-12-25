// The vehicle that a side lives on. It looks for ore, fills up, brings it to a refinery, and
// begins again, without being told.

import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { effects } from "./effects";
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
        if (this.home != null) {
            this.empty(dt);
        } else if (this.isFull) {
            this.deliver();
        } else {
            this.mine(dt);
        }
    }

    private mine(dt) {
        if (world.ore[this.cell] > 0) {
            this.cargo += world.takeOre(this.cell, MINING * dt);
            this.isFull = this.cargo >= LOAD;
            this.driven += 12 * dt;
            if (random.integer(1, 12) == 1) {
                effects.puff("dust", this.x + math.cos(this.angle) * 11, this.y + math.sin(this.angle) * 8);
            }
            return;
        }
        let ore = world.findOre(this.cell);
        if (ore != null) { this.moveTo(ore); } else { this.isFull = this.cargo > 0; }
    }

    // Drives to the door of a refinery, and in if nobody is.
    private deliver() {
        let refinery = this.side.nearest("refinery", this.cell);
        if (refinery == null) { return; }
        if (this.cell != refinery.exit) {
            this.moveTo(refinery.exit);
        } else if (refinery.guest == null) {
            refinery.admit(this);
        }
    }

    private empty(dt) {
        let part = math.min(this.cargo, EMPTYING * dt);
        this.cargo -= part;
        this.side.credits += part;
        if (this.cargo > 0) { return; }
        // It leaves backwards, as there is no room to turn.
        this.isFull = false;
        this.isBacking = true;
        this.home.release(this);
    }

    // It waits inside with nowhere to go, which is not the middle of its cell.
    move(dt) {
        if (this.home != null and this.lane.isEmpty() and !this.isBacking) { return false; }
        let isMoving = super.move(dt);
        if (!isMoving) { this.isBacking = false; }
        return isMoving;
    }

    // It moves often enough by itself.
    makeWay() {}

    drawSelection() {
        super.drawSelection();
        canvas.setColor(color.yellow);
        let width = (22 * math.min(1, this.cargo / LOAD)).round();
        canvas.filledRectangle(this.x.round() - 11, this.y.round() + 13, width, 2);
        canvas.setColor(color.white);
    }
}
