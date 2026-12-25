// One of the two sides: its money, its power, what it has and what it is making. The player
// and the computer have one each, and the rules are the same for both.

import { Unit } from "./unit";
import { Building, exitOf, footprint } from "./building";
import "ghost:math";
import { BUILDINGS, BUILD_SPEED, dataOf, UNITS } from "./data";
import { tell } from "./news";
import { world } from "./world";
import { Harvester } from "./harvester";

// How far apart two pieces of a wall can be for the gap between them to be filled.
const GAP = 6;

// How far from its other buildings a side can build.
const NEARBY = 5;

// Something that is being made, and what is waiting for its turn after it.
class Line {
    kind = null;
    paid = 0;
    isReady = false;
    waiting = [];

    next() {
        this.kind = this.waiting.shift();
        this.paid = 0;
        this.isReady = false;
    }
}

export class Side {
    private untilAlarm = 0;

    credits = 3000;
    lines = { building: new Line(), soldier: new Line(), vehicle: new Line() };

    buildings = [];

    units = [];
    enemy = null;

    constructor(readonly index, readonly isPlayer) {}

    // Only for the player are there clouds to lift.
    sees(cell, sight) {
        if (this.isPlayer) { world.reveal(cell, sight); }
    }

    addUnit(kind, cell) {
        let unit = kind == "harvester" ? new Harvester(this, cell) : new Unit(this, kind, cell);
        this.units.push(unit);
        return unit;
    }

    // The nearest building of a kind, or `null`.
    nearest(kind, cell) {
        let steps = (it) => world.steps(cell, it.nearestCell(cell));
        return this.buildings.filter((it) => it.kind == kind).sort((a, b) => steps(a) - steps(b)).first();
    }

    addBuilding(kind, cell) {
        let building = new Building(this, kind, cell);
        this.buildings.push(building);
        // A refinery comes with somebody to work for it.
        if (kind == "refinery") {
            let cells = world.freeCells(building.exit, 1);
            if (!cells.isEmpty()) { this.addUnit("harvester", cells[0]); }
        }
        return building;
    }

    update(dt) {
        this.untilAlarm -= dt;
        for (let _, line in this.lines) { this.work(line, dt); }
        for (let building in this.buildings) { building.update(dt); }
        for (let unit in this.units) { unit.update(dt); }
    }

    hasBuilding(kind) { return this.buildings.some((it) => it.kind == kind); }

    get powerMade() { return this.buildings.reduce((sum, it) => sum + math.max(0, it.data.power), 0); }

    get powerUsed() { return this.buildings.reduce((sum, it) => sum - math.min(0, it.data.power), 0); }

    get hasPower() { return this.powerMade >= this.powerUsed; }

    lineOf(kind) {
        return BUILDINGS.has(kind) ? this.lines.building : this.lines[UNITS[kind].armor];
    }

    isOffered(kind) { return dataOf(kind).needs.every((it) => this.hasBuilding(it)); }

    order(kind) {
        let line = this.lineOf(kind);
        if (!this.isOffered(kind)) { return; }
        // One building at a time, but as many units in a row as somebody likes.
        if (line.kind != null and BUILDINGS.has(kind)) { return; }
        line.waiting.push(kind);
        if (line.kind == null) { line.next(); }
    }

    // Takes back the last order of a kind. What was paid for it already comes back.
    cancel(kind) {
        let line = this.lineOf(kind);
        let last = line.waiting.reverse().indexOf(kind);
        if (last >= 0) {
            line.waiting.removeAt(line.waiting.length() - 1 - last);
        } else if (line.kind == kind) {
            this.credits += line.paid;
            line.next();
        }
    }

    private work(line, dt) {
        if (line.kind == null or line.isReady) { return; }
        let { name, cost, isFence } = dataOf(line.kind);
        // Without enough power everything takes twice as long. Without money it stands still.
        let part = BUILD_SPEED * dt * (this.hasPower ? 1 : 0.5);
        part = math.min(part, cost - line.paid, this.credits);
        this.credits -= part;
        line.paid += part;
        // Adding up many small parts comes out a tiny bit below the cost.
        if (line.paid < cost - 0.001) { return; }

        if (BUILDINGS.has(line.kind)) {
            line.isReady = true;
            if (isFence == null) { this.say("Construction complete", "ready"); }
        } else if (this.deliver(line.kind)) {
            this.say(`${name} ready`, "ready");
            line.next();
        }
    }

    say(text, sound) {
        if (this.isPlayer) { tell(text, sound); }
    }

    // Finds a door for a new unit to come out of. Answers whether there was one.
    private deliver(kind) {
        let home = this.buildings.find((it) => {
            return it.kind == UNITS[kind].needs[0] and it.guest == null and world.isFree(it.exit);
        });
        if (home == null) {
            this.clearExits(UNITS[kind].needs[0]);
            return false;
        }
        let unit = this.addUnit(kind, home.exit);
        home.release(unit);
        // It goes a bit further, so that there is room for the next one.
        let near = world.inside(world.column(home.exit), world.row(home.exit) + 3);
        let [place] = world.placesFor([unit], near);
        unit.moveTo(place);
        return true;
    }

    private clearExits(kind) {
        for (let building in this.buildings) {
            if (building.kind == kind) { world.units[building.exit]?.makeWay(); }
        }
    }

    canBuildOn(cell) {
        return world.isFree(cell) and world.ore[cell] == 0 and (world.seen[cell] or !this.isPlayer);
    }

    // Whether a building can stand there: on free ground, near another one of this side, and
    // with nothing in front of a door.
    canPlace(kind, cell) {
        let cells = footprint(kind, cell);
        if (cells == null or !cells.every((it) => this.canBuildOn(it))) { return false; }
        let exit = exitOf(kind, cell);
        if (exit != null and !world.isOpen(exit)) { return false; }
        if (this.buildings.some((it) => it.exit != null and cells.contains(it.exit))) { return false; }
        return this.buildings.some((it) => world.steps(it.nearestCell(cell), cell) <= NEARBY);
    }

    place(kind, cell) {
        for (let it in this.gapsTo(kind, cell)) {
            let { cost } = BUILDINGS[kind];
            if (this.credits < cost) { break; }
            this.credits -= cost;
            this.addBuilding(kind, it);
        }
        this.addBuilding(kind, cell);
        this.lines.building.next();
    }

    // A wall goes on by itself to the next piece of the same kind in a straight line.
    gapsTo(kind, cell) {
        let cells = [];
        if (kind != "wall" and kind != "sandbags") { return cells; }
        for (let [across, down] in [[1, 0], [0, 1], [-1, 0], [0, -1]]) {
            let gap = [];
            for (let step in 1..GAP) {
                let column = world.column(cell) + across * step;
                let row = world.row(cell) + down * step;
                if (!world.has(column, row)) { break; }
                let next = world.cell(column, row);
                let other = world.buildings[next];
                if (other?.kind == kind and other.side == this) {
                    cells = cells.concat(gap);
                    break;
                }
                if (!this.canPlace(kind, next)) { break; }
                gap.push(next);
            }
        }
        return cells;
    }

    wasHurt(thing) {
        if (this.untilAlarm > 0 or !(thing.isBuilding or thing.kind == "harvester")) { return; }
        this.untilAlarm = 15;
        this.say(thing.isBuilding ? "Our base is under attack" : "Harvester under attack", "alarm");
    }

    // Lets go of what was destroyed.
    bury() {
        this.units = this.units.filter((it) => !it.isDead);
        this.buildings = this.buildings.filter((it) => !it.isDead);
    }

    count(kind) { return this.buildings.concat(this.units).filter((it) => it.kind == kind).length(); }

    // Walls alone are no base.
    get isBeaten() { return this.buildings.every((it) => it.isFence); }
}
