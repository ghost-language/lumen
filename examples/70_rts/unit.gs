// Soldiers and vehicles: how they get around, and what they do on their own.

import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { drawPicture, frameOf, TILE } from "./art";
import { UNITS } from "./data";
import { Thing, turned } from "./thing";
import { WAYS, world } from "./world";
import { effects } from "./effects";
import { ground } from "./ground";
import { findPath } from "./path";

// How many paths may still be looked for in this frame. Of thirty tanks that are sent off
// together, the last leaves ten frames after the first, and nobody notices.
export const paths = { left: 0 };

export class Unit extends Thing {
    // Where it is going, or `null`, and the cells on the way there with the next one last.
    goal = null;
    private path = null;

    // Whether it stops to fight whoever it meets on its way.
    isHunting = false;

    // Places to go through before it goes to the middle of its cell, such as a door.
    lane = [];
    // The building that it is still inside of, and whether it drives backwards.
    home = null;
    isBacking = false;

    private wait = 0;
    private tries = 0;

    isBuilding = false;
    isFence = false;

    // The cell that it is on, or on its way into. Nobody else can have that one.
    cell;

    private time = random.random(0, 5);
    private pose = "idle";
    // How far it has gone, which moves the tracks and leaves some behind.
    driven = 0;

    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        world.units[cell] = this;
        side.sees(cell, this.data.sight);
    }

    get isSoldier() { return this.data.armor == "soldier"; }

    nearestCell(cell) { return this.cell; }

    update(dt) {
        this.time += dt;
        this.wait -= dt;
        // Nobody goes through a door that isn't open.
        if (this.home != null and !this.home.opens()) { return; }
        let isMoving = this.move(dt);
        this.pose = isMoving ? "walk" : "idle";
        // A turret can shoot on the way. Everybody else has to stand still for it.
        if (isMoving and (this.data.turret == null or this.home != null)) { return; }

        if (this.target != null) { this.chase(); }
        let foe = this.fight(dt);
        if (isMoving) { return; }
        let isStaying = this.goal == null or foe == this.target or (this.isHunting and !this.isCrowded());
        if (foe != null and isStaying) {
            this.pose = "shoot";
            return;
        }
        if (this.wait > 0) { return; }
        if (this.goal != null) { this.advance(); } else { this.idle(dt); }
    }

    get isPassing() { return this.goal != null; }

    // Whether another vehicle is right behind it. It then drives on a bit, to give it room.
    private isCrowded() {
        if (this.isSoldier) { return false; }
        return WAYS.some(([across, down]) => {
            let other = world.units[this.cell + world.cell(across, down)];
            if (other == null or other.isSoldier or other.side != this.side) { return false; }
            return world.steps(other.cell, this.goal) > world.steps(this.cell, this.goal);
        });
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

    // Goes on to the next place in its lane or to the middle of its cell, and answers whether
    // it is not there yet.
    move(dt) {
        let [x, y] = this.lane.first() ?? world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        // Whoever goes on from here cuts the corner.
        let isPassing = this.lane.isEmpty() and this.path != null and !this.path.isEmpty();
        if (distance <= (isPassing ? TILE * 0.4 : 0.5)) {
            if (this.lane.isEmpty()) { return false; }
            this.lane.shift();
            return true;
        }
        this.driveTo(x, y, distance, dt);
        return true;
    }

    private driveTo(x, y, distance, dt) {
        let wanted = math.angle(this.x, this.y, x, y);
        let front = this.isBacking ? wanted + math.pi : wanted;
        let before = this.angle;
        // The last bit is too short to turn for.
        if (distance > 3) { this.angle = turned(this.angle, front, this.data.turn * dt); }
        // A turret stays on the vehicle, and turns along with it.
        this.aim += this.angle - before;

        // It only gets ahead as far as it points there, so it slows down in a curve, and turns on
        // the spot for what is behind it.
        let ahead = distance > 3 ? math.max(0, math.cos(front - this.angle)) : 1;
        let step = math.min(distance, this.data.speed * ahead * ahead * dt);
        let heading = distance > 3 ? this.angle + (this.isBacking ? math.pi : 0) : wanted;
        this.x += math.cos(heading) * step;
        this.y += math.sin(heading) * step;
        this.leaveTracks(step + (this.angle - before).abs() * 6);
    }

    private leaveTracks(step) {
        let before = (this.driven / 5).floor();
        this.driven += step;
        if (this.isSoldier or (this.driven / 5).floor() == before) { return; }
        let side = this.angle + math.pi / 2;
        for (let by in [-5, 5]) {
            ground.mark(this.x + math.cos(side) * by, this.y + math.sin(side) * by * 0.8, 3, 3);
        }
        if (random.integer(1, 3) == 1) {
            effects.puff("dust", this.x - math.cos(this.angle) * 9, this.y - math.sin(this.angle) * 7);
        }
    }

    // Those who are still inside are drawn by the building, behind its door.
    draw() {
        if (this.home == null) { this.drawSelf(); }
    }

    die() {
        world.units[this.cell] = null;
        if (this.isSoldier) {
            effects.fall(this);
        } else {
            effects.blast(this.x, this.y);
            ground.scorch(this.x, this.y);
            effects.hear("blast", this);
        }
    }

    drawSelf() {
        let frame = this.isSoldier ? frameOf(this.pose, this.time) : (this.driven / 2).floor() % 2;
        drawPicture(this.kind, this.x, this.y, this.side.index, this.angle, frame);
        if (this.data.turret != null) { this.drawTurret(); }
        if (!this.isSoldier and this.share < 0.4) { effects.smoke(this, 5); }
    }

    // Four corners around it, and its health above.
    drawSelection() {
        let half = this.isSoldier ? 7 : 12;
        let middle = this.y - (this.isSoldier ? 3 : 2);
        let left = this.x.round() - half;
        let top = middle.round() - half;
        canvas.setColor(color.white);
        for (let [x, y] in [[0, 0], [1, 0], [0, 1], [1, 1]]) {
            let edge = [left + x * (half * 2 - 1), top + y * (half * 2 - 1)];
            canvas.filledRectangle(edge[0] - x * 3, edge[1], 4, 1);
            canvas.filledRectangle(edge[0], edge[1] - y * 3, 1, 4);
        }
        this.drawHealth(this.isSoldier ? 12 : 22, top - 5);
    }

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

    // What it does with nothing else to do. Harvesters have something.
    idle(dt) {}

    // Takes the next cell on the way, if nobody is on it.
    private advance() {
        if (this.path == null) {
            if (paths.left <= 0) { return; }
            paths.left--;
            this.path = findPath(this, this.goal, this.tries > 0);
        }
        if (this.path.isEmpty()) {
            this.arrive();
            return;
        }

        let next = this.path.last();
        let other = world.units[next];
        if (!world.isOpen(next, this)) {
            // Somebody built something there, so it needs another path.
            this.path = null;
        } else if (other != null) {
            this.waitFor(other);
        } else if (world.buildings[next]?.isShut ?? false) {
            this.wait = 0.1;
        } else {
            this.path.pop();
            this.tries = 0;
            this.enter(next);
        }
    }

    private enter(next) {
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

    // Sandbags stop half of what is shot at a soldier behind them.
    hurt(damage) {
        let isCovered = this.isSoldier and world.buildings[this.cell]?.kind == "sandbags";
        super.hurt(isCovered ? damage / 2 : damage);
    }
}
