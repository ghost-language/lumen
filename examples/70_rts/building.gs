// Buildings: they fill cells, some have a door that units come out of, and some shoot.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { drawPicture, FINISHED, TILE } from "./art";
import { camera } from "./camera";
import { BUILDINGS } from "./data";
import { Thing } from "./thing";
import { WAYS, world } from "./world";
import "ghost:random";
import { effects } from "./effects";
import { ground } from "./ground";

// How long it goes up for after it was placed.
const RISING = 1.5;

export class Building extends Thing {
    isBuilding = true;
    cells;
    private age = 0;

    // The cell in front of its door, and the unit that is inside.
    exit = null;
    guest = null;
    private isLeaving = false;

    // How far its door or gate is open, from 0 to 1, and for how long it still has to be.
    private open = 0;
    private untilShut = 0;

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
        this.exit = exitOf(kind, cell);
    }

    get isFence() { return this.data.isFence ?? false; }

    get isShut() { return this.kind == "gate" and this.open < 1; }

    // Whether a unit gets through: everybody of its own side through a gate, and soldiers over
    // sandbags.
    lets(unit) {
        if (this.kind == "gate") { return unit.side == this.side; }
        return this.kind == "sandbags" and unit.isSoldier;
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
        if (this.age > RISING and (this.side.hasPower or this.data.power == 0)) { this.fight(dt); }
        if (this.kind == "gate" and this.hasVisitor()) { this.opens(); }
        this.untilShut -= dt;
        this.open = math.clamp(this.open + (this.untilShut > 0 ? 3 : -3) * dt, 0, 1);
        this.watchGuest();
    }

    // Whether one of its own side is beside a gate or in it.
    private hasVisitor() {
        let isOurs = (cell) => world.units[cell]?.side == this.side;
        let isBeside = WAYS.some(([across, down]) => isOurs(this.cell + world.cell(across, down)));
        return isBeside or isOurs(this.cell);
    }

    die() {
        effects.hear("blast", this);
        if (this.guest != null) { this.guest.home = null; }
        for (let cell in this.cells) {
            world.buildings[cell] = null;
            let [x, y] = world.middle(cell);
            if (this.isFence) {
                effects.blast(x, y, true);
            } else if (random.integer(1, 5) < 4) {
                // Not all of it at once, nor in a neat row.
                x += random.integer(-6, 6);
                y += random.integer(-12, 4);
                effects.blast(x, y, false, random.random(0, 0.6));
                ground.scorch(x, y);
            }
        }
    }

    // Opens its door or gate for a moment, and answers whether it is all the way open by now.
    opens() {
        this.untilShut = 0.4;
        return this.open >= 1;
    }

    // Where the door is on the ground, and a place behind it where a vehicle is out of sight.
    private get doorway() { return [world.middle(this.exit)[0], this.y + this.data.door.y]; }
    get inside() {
        let [x, y] = this.doorway;
        return [x, y - 8];
    }

    // Lets a unit out: through the door, and then into the cell in front of it.
    release(unit) {
        let [x, y] = this.doorway;
        this.guest = unit;
        this.isLeaving = true;
        unit.home = this;
        unit.lane = [[x, y + 14]];
        unit.x = x;
        unit.y = y - 8;
    }

    // Forgets the unit once it is out of the door, or no more.
    private watchGuest() {
        if (this.guest == null) { return; }
        if (this.guest.isDead or (this.isLeaving and this.guest.y > this.y + this.data.door.y + 12)) {
            this.guest.home = null;
            this.guest = null;
        }
    }

    // Which frame it is. Fences look at who is beside them.
    private get frame() {
        if (!this.isFence) { return math.min(FINISHED, (this.age / RISING * FINISHED).floor()); }
        let joins = [[1, 0], [0, 1], [-1, 0], [0, -1]].map(([across, down]) => {
            let other = world.buildings[this.cell + world.cell(across, down)];
            let isLow = other?.kind == "sandbags";
            return other != null and other.isFence and isLow == (this.kind == "sandbags");
        });
        if (this.kind == "gate") {
            let isUpright = (joins[1] or joins[3]) and !(joins[0] or joins[2]);
            return (this.open * 3).floor() + (isUpright ? 4 : 0);
        }
        let [right, below, left, above] = joins;
        return (right ? 1 : 0) + (below ? 2 : 0) + (left ? 4 : 0) + (above ? 8 : 0);
    }

    draw() {
        let side = this.side.index;
        let hasDoor = this.data.door != null and this.age >= RISING;
        if (hasDoor) { this.drawInside(); }
        drawPicture(this.kind, this.x, this.y, side, 0, this.frame);
        // What is out of the door already is in front of the building.
        if (hasDoor and this.guest != null) {
            camera.onlyBelow(this.y + this.data.door.y);
            this.guest.drawSelf();
            camera.onlyBelow(0);
        }
        if (this.data.turret != null and this.age >= RISING) { this.drawTurret(); }
        if (this.share < 0.5 and !this.isFence) { effects.smoke(this, 20); }
    }

    // The picture of the building has a hole where its door is. Behind that is the dark, then
    // whoever comes out, and then the shutter, which slides up.
    private drawInside() {
        let { width, height } = this.data.door;
        let [x, y] = this.doorway;
        canvas.setColor(38, 28, 44);
        canvas.filledRectangle(x - width / 2, y - height, width, height);
        canvas.setColor(color.white);
        if (this.guest != null) { this.guest.drawSelf(); }
        let isNarrow = width < 16;
        let up = (this.open * height).round();
        if (isNarrow) {
            drawPicture("shutter", x + 10, y + 5 - up, 0, 0, 1);
        } else {
            drawPicture("shutter", x, y - up);
        }
    }

    drawSelection() {
        let [columns, rows] = this.data.size;
        this.drawHealth(columns * TILE - 4, this.y - rows * TILE / 2 - (this.isFence ? 14 : 30));
    }

    // Lets a unit in that stands in front of it.
    admit(unit) {
        this.guest = unit;
        this.isLeaving = false;
        unit.home = this;
        unit.lane = [this.inside];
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

// The cell in front of the door that a building would have, or `null` if it has none.
export function exitOf(kind, cell) {
    let { door, size } = BUILDINGS[kind];
    return door == null ? null : cell + world.cell(door.column, size[1]);
}
