// The computer. It looks at its side once a second, and does what a player could do: it
// orders, places and sends. It gets nothing for free.

import "ghost:math";
import "ghost:random";
import { BUILDINGS } from "./data";
import { world } from "./world";

// What it builds, in this order. Whatever is destroyed is built again.
const PLAN = [
    "power", "refinery", "barracks", "tower", "factory", "power", "turret", "refinery", "tower",
    "power", "turret", "tower", "turret",
];

export class Commander {
    private untilThought = 0;

    // How long it is until the next attack, and how many have to be there for it.
    private untilWave = 180;
    private wave = 6;

    constructor(private side) {}

    update(dt) {
        this.untilThought -= dt;
        this.untilWave -= dt;
        if (this.untilThought > 0 or this.side.isBeaten or this.side.enemy.isBeaten) { return; }
        this.untilThought = 1;
        this.build();
        this.train();
        this.attack();
    }

    private build() {
        let line = this.side.lines.building;
        if (line.isReady) {
            let cell = this.findPlace(line.kind);
            if (cell != null) { this.side.place(line.kind, cell); }
        } else if (line.kind == null) {
            let kind = this.nextInPlan();
            if (kind != null) { this.side.order(kind); }
        }
    }

    // The first building of the plan that it doesn't have.
    private nextInPlan() {
        let left = {};
        for (let kind in PLAN) {
            left[kind] = (left[kind] ?? this.side.count(kind)) - 1;
            if (left[kind] < 0 and this.side.isOffered(kind)) { return kind; }
        }
        return null;
    }

    // A place near one of its buildings, with room to drive around it. If it finds none this
    // time, it tries again in a second.
    private findPlace(kind) {
        let { buildings } = this.side;
        for (let _ in 1..60) {
            let near = buildings[random.integer(0, buildings.length() - 1)];
            let column = world.column(near.cell) + random.integer(-8, 9);
            let row = world.row(near.cell) + random.integer(-8, 9);
            if (!this.hasRoom(kind, column, row)) { continue; }
            let cell = world.cell(column, row);
            if (this.side.canPlace(kind, cell)) { return cell; }
        }
        return null;
    }

    private hasRoom(kind, column, row) {
        let [columns, rows] = BUILDINGS[kind].size;
        for (let y in row - 2..row + rows + 1) {
            for (let x in column - 2..column + columns + 1) {
                if (!world.has(x, y) or !world.isOpen(world.cell(x, y))) { return false; }
            }
        }
        return true;
    }

    private train() {
        let { soldier, vehicle } = this.side.lines;
        if (vehicle.kind == null) {
            let isPoor = this.side.count("harvester") < 2;
            this.side.order(isPoor ? "harvester" : random.integer(1, 3) == 1 ? "buggy" : "tank");
        }
        // The buildings should not have to wait for the soldiers.
        if (soldier.kind == null and this.side.credits > 400) {
            this.side.order(random.integer(1, 3) == 1 ? "rocket" : "rifle");
        }
    }

    // Once it is time and enough of them stand around, they go. The next wave is a larger one.
    private attack() {
        let idle = this.side.units.filter((it) => {
            return it.data.weapon != null and it.goal == null and it.foe == null;
        });
        let home = idle.filter((it) => !it.isHunting);
        // Whoever can't afford a full wave goes with what there is after another minute.
        let isEnough = home.length() >= this.wave or this.untilWave < -60;
        if (this.untilWave <= 0 and isEnough and !home.isEmpty()) {
            this.untilWave = 60;
            this.wave = math.min(this.wave + 2, 24);
            for (let unit in home) { this.hunt(unit); }
        }
        // Those who are out already look for the next building.
        for (let unit in idle) {
            if (unit.isHunting) { this.hunt(unit); }
        }
    }

    private hunt(unit) {
        let steps = (it) => world.steps(unit.cell, it.nearestCell(unit.cell));
        let buildings = this.side.enemy.buildings.filter((it) => !it.isFence);
        let nearest = buildings.sort((a, b) => steps(a) - steps(b)).first();
        if (nearest != null) { unit.moveTo(nearest.nearestCell(unit.cell), true); }
    }
}
