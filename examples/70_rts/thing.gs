// What units and buildings have in common: they belong to a side, can be hurt, and may
// have a weapon.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { effects } from "./effects";
import { world } from "./world";

export class Thing {
    // What it was told to attack, and what it shoots at.
    target = null;
    private foe = null;
    private untilLook = 0;
    private untilShot = 0;

    x = 0;
    y = 0;
    health = 0;
    isDead = false;

    constructor(readonly side, readonly kind, readonly data) {
        this.health = data.health;
    }

    get share() { return this.health / this.data.health; }

    drawHealth(width, top) {
        let left = this.x - width / 2;
        canvas.setColor(color.black);
        canvas.filledRectangle(left - 1, top - 1, width + 2, 3);
        canvas.setColor(this.share > 0.5 ? color.green : this.share > 0.25 ? color.yellow : color.red);
        canvas.filledRectangle(left, top, math.max(1, width * this.share), 1);
        canvas.setColor(color.white);
    }

    hurt(damage) {
        if (this.isDead) { return; }
        this.health -= damage;
        this.side.wasHurt(this);
        if (this.health <= 0) {
            this.isDead = true;
            this.die();
        }
    }

    // How far it is to another, in cells.
    private reach(other) {
        let near = other.nearestCell(this.cell);
        let across = world.column(this.cell) - world.column(near);
        let down = world.row(this.cell) - world.row(near);
        return math.hypot(across, down);
    }

    private canHit(other) { return !other.isDead and this.reach(other) <= this.data.weapon.range; }

    // Shoots at somebody in range, and answers who that is. It is `null` if nobody is.
    fight(dt) {
        this.untilShot -= dt;
        this.untilLook -= dt;
        if (this.data.weapon == null) { return null; }

        if (this.target != null and this.canHit(this.target)) {
            this.foe = this.target;
        } else if (this.untilLook <= 0) {
            // Looking around takes time, so nobody does it in every frame.
            this.untilLook = 0.25;
            this.foe = this.nearestEnemy();
        }
        if (this.foe == null or !this.canHit(this.foe)) { return null; }

        if (this.untilShot <= 0) {
            this.untilShot = this.data.weapon.reload;
            effects.fire(this, this.foe);
        }
        return this.foe;
    }

    // Whoever moves goes first, as buildings don't run away.
    private nearestEnemy() {
        let { units, buildings } = this.side.enemy;
        return this.nearestOf(units) ?? this.nearestOf(buildings);
    }

    private nearestOf(things) {
        let best = null;
        let least = this.data.weapon.range;
        for (let other in things) {
            let reach = this.reach(other);
            if (!other.isDead and reach <= least) {
                best = other;
                least = reach;
            }
        }
        return best;
    }
}
