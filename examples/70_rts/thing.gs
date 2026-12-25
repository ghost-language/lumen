// What units and buildings have in common: they belong to a side, can be hurt, and may
// have a weapon.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { drawPicture } from "./art";
import { effects } from "./effects";
import { world } from "./world";

// Turns an angle towards another one, the short way around, by no more than `most`.
export function turned(angle, wanted, most) {
    let by = wanted - angle;
    by -= (by / math.tau).round() * math.tau;
    return angle + by.clamp(-most, most);
}

export class Thing {
    // What it was told to attack, and what it shoots at.
    target = null;
    foe = null;
    private untilLook = 0;
    private untilShot = 0;

    x = 0;
    y = 0;
    health = 0;
    isDead = false;

    // Which way it points, and which way its weapon does.
    angle = math.pi / 2;
    aim = math.pi / 2;

    // How far the barrel is pushed back by a shot. It comes forward again.
    private recoil = 0;

    constructor(readonly side, readonly kind, readonly data) {
        this.health = data.health;
    }

    get share() { return this.health / this.data.health; }

    // Whoever has no turret turns all of itself.
    aimAt(angle, dt) {
        this.aim = turned(this.aim, angle, this.data.weapon.turn * dt);
        if (this.data.turret == null) { this.angle = this.aim; }
    }

    drawTurret() {
        let x = this.x - math.cos(this.aim) * this.recoil;
        let y = this.y - math.sin(this.aim) * this.recoil;
        drawPicture(this.data.turret, x, y, this.side.index, this.aim);
    }

    drawHealth(width, top) {
        let left = (this.x - width / 2).round();
        canvas.setColor(24, 20, 37);
        canvas.filledRectangle(left - 1, top.round() - 1, width + 2, 4);
        canvas.setColor(this.share > 0.5 ? color.green : this.share > 0.25 ? color.yellow : color.red);
        canvas.filledRectangle(left, top.round(), math.max(1, (width * this.share).round()), 2);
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

    // Aims at somebody in range and shoots, and answers who that is. It is `null` if nobody is.
    fight(dt) {
        if (this.data.weapon == null) { return null; }
        this.untilShot -= dt;
        this.untilLook -= dt;
        this.recoil = math.max(0, this.recoil - 12 * dt);

        if (this.target != null and this.canHit(this.target)) {
            this.foe = this.target;
        } else if (this.untilLook <= 0) {
            // Looking around takes time, so nobody does it in every frame.
            this.untilLook = 0.25;
            this.foe = this.nearestEnemy();
        }
        if (this.foe != null and !this.canHit(this.foe)) { this.foe = null; }
        if (this.foe == null) {
            this.aimAt(this.angle, dt);
            return null;
        }

        let wanted = math.angle(this.x, this.y, this.foe.x, this.foe.y);
        this.aimAt(wanted, dt);
        if (this.untilShot <= 0 and math.cos(wanted - this.aim) > 0.99) {
            this.untilShot = this.data.weapon.reload;
            this.recoil = 2;
            effects.fire(this, this.foe);
        }
        return this.foe;
    }

    // Whoever moves goes first, then what shoots, and fences only when nothing else is there.
    private nearestEnemy() {
        let { units, buildings } = this.side.enemy;
        return this.nearestOf(units)
            ?? this.nearestOf(buildings.filter((it) => it.data.weapon != null))
            ?? this.nearestOf(buildings.filter((it) => !it.isFence))
            ?? (this.isPassing ? null : this.nearestOf(buildings));
    }

    // Whether it is on its way to somewhere, and shouldn't stop for every fence.
    get isPassing() { return false; }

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
