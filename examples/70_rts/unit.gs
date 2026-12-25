// Soldiers and vehicles: how they get around, and what they do on their own.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { drawPicture, frameOf, TILE } from "./art";
import { UNITS } from "./data";
import { Thing } from "./thing";
import { WAYS, world } from "./world";
import { findPath } from "./path";
import { effects } from "./effects";

// How many paths may still be looked for in this frame. Of thirty tanks that are sent off
// together, the last leaves ten frames after the first, and nobody notices.
export const paths = { left: 0 };

export class Unit extends Thing {
    // Whether it stops to fight whoever it meets on its way.
    isHunting = false;

    // Where it is going, or `null`, and the cells on the way there with the next one last.
    goal = null;
    private path = null;

    private wait = 0;
    private tries = 0;

    isBuilding = false;
    cell;
    facing = 2;
    private time = 0;
    private pose = "idle";

    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        world.units[cell] = this;
        side.sees(cell, this.data.sight);
    }

    nearestCell(cell) { return this.cell; }

    moveTo(goal, isHunting = false) {
        this.goal = goal;
        this.target = null;
        this.isHunting = isHunting;
        this.path = null;
        this.tries = 0;
        this.wait = 0;
    }

    attack(target) {
        this.moveTo(target.nearestCell(this.cell));
        this.target = target;
    }

    update(dt) {
        this.time += dt;
        this.wait -= dt;
        if (this.isBetweenCells(dt)) { return; }

        if (this.target != null) { this.chase(); }
        let foe = this.fight(dt);
        if (foe != null and (this.goal == null or this.isHunting or foe == this.target)) {
            this.turnTo(foe);
            this.pose = "shoot";
            return;
        }
        this.pose = "idle";
        if (this.wait > 0) { return; }
        if (this.goal != null) { this.advance(); } else { this.idle(dt); }
    }

    // Goes after its target when that has moved, and stops once it is gone.
    private chase() {
        if (this.target.isDead) {
            this.moveTo(null);
            return;
        }
        let cell = this.target.nearestCell(this.cell);
        if (this.goal == null or world.steps(cell, this.goal) > 1) {
            this.goal = cell;
            this.path = null;
        }
    }

    private turnTo(other) {
        let angle = math.angle(this.x, this.y, other.x, other.y);
        this.facing = ((angle / (math.pi / 4)).round() + 8) % 8;
    }

    die() {
        world.units[this.cell] = null;
        if (this.data.armor == "soldier") {
            effects.fall(this);
        } else {
            effects.blast(this.x, this.y);
            effects.hear("blast", this);
        }
    }

    // What it does with nothing else to do. Harvesters have something.
    idle(dt) {}

    // Goes on to the middle of its cell, and answers whether it is not there yet.
    private isBetweenCells(dt) {
        let [x, y] = world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.data.speed * dt;
        if (distance <= step) {
            this.x = x;
            this.y = y;
            return false;
        }
        this.x += (x - this.x) / distance * step;
        this.y += (y - this.y) / distance * step;
        return true;
    }

    // Takes the next cell on the way, if nobody is on it.
    private advance() {
        if (this.path == null) {
            if (paths.left <= 0) { return; }
            paths.left--;
            this.path = findPath(this.cell, this.goal, this.tries > 0);
        }
        if (this.path.isEmpty()) {
            this.arrive();
            return;
        }

        let next = this.path.last();
        let other = world.units[next];
        if (!world.isOpen(next)) {
            // Somebody built something there, so it needs another path.
            this.path = null;
        } else if (other != null) {
            this.waitFor(other);
        } else {
            this.path.pop();
            this.tries = 0;
            this.enter(next);
        }
    }

    private enter(next) {
        let across = world.column(next) - world.column(this.cell);
        let down = world.row(next) - world.row(this.cell);
        this.facing = WAYS.indexOf([across, down]);
        this.pose = "walk";
        world.units[this.cell] = null;
        world.units[next] = this;
        this.cell = next;
        this.side.sees(next, this.data.sight);
    }

    private arrive() {
        this.goal = null;
        this.path = null;
        this.wait = 0.5;
    }

    // Somebody is in the way. First they are asked to move, then a way around them is looked
    // for, and after some tries this is near enough.
    private waitFor(other) {
        if (other.side == this.side) { other.makeWay(); }
        this.tries++;
        if (this.tries > 6 or (this.tries > 1 and this.path.length() == 1)) {
            this.arrive();
            return;
        }
        this.path = null;
        this.wait = 0.25;
    }

    makeWay() {
        if (this.goal != null) { return; }
        let cells = world.freeCells(this.cell, 1);
        if (!cells.isEmpty()) { this.moveTo(cells[0]); }
    }

    draw() {
        let frame = frameOf(this.kind, this.pose, this.time);
        drawPicture(this.kind, this.x, this.y, this.side.index, this.facing, frame);
    }

    drawSelection() {
        canvas.setColor(color.white);
        canvas.rectangle(this.x - 5, this.y - 5, 10, 10);
        this.drawHealth(TILE, this.y - 8);
    }
}
