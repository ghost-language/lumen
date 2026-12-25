// Shots, explosions, and all else that is only there for a moment.

import "lumen:canvas";
import "lumen:color";
import { drawPicture, frameOf } from "./art";
import { camera } from "./camera";
import "ghost:math";
import "ghost:random";
import { play } from "./news";

class Shot {
    x;
    y;
    private angle;
    private weapon;

    constructor(shooter, private target) {
        let { x, y, aim } = shooter;
        this.weapon = shooter.data.weapon;
        this.angle = aim;
        this.x = x + math.cos(aim) * this.weapon.barrel;
        this.y = y + math.sin(aim) * this.weapon.barrel * 0.8 - this.weapon.up;
    }

    // Answers whether it still flies.
    update(dt) {
        let x = this.target.x;
        let y = this.target.y - 3;
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.weapon.speed * dt;
        if (distance <= step + 4) {
            let armor = this.target.isBuilding ? "building" : this.target.data.armor;
            this.target.hurt(this.weapon.damage * this.weapon.versus[armor]);
            if (this.weapon.damage > 10) { effects.blast(x, y, true); } else { effects.puff("dust", x, y); }
            return false;
        }
        this.angle = math.angle(this.x, this.y, x, y);
        this.x += math.cos(this.angle) * step;
        this.y += math.sin(this.angle) * step;
        if (this.weapon.shot == "missile") { effects.puff("smoke", this.x, this.y); }
        return true;
    }

    draw() { drawPicture(this.weapon.shot, this.x, this.y, 0, this.angle); }
}

class Effects {
    private shots = [];

    // What lies on the ground, and what is above everything.
    private low = [];
    private high = [];

    clear() {
        this.shots = [];
        this.low = [];
        this.high = [];
    }

    fire(shooter, target) {
        let shot = new Shot(shooter, target);
        this.shots.push(shot);
        let { x, y } = shot;
        this.show(0.09, (share) => drawPicture("flash", x, y, 0, 0, (share * 2.99).floor()));
        this.hear("shot", shooter);
    }

    // Only what happens on the screen is heard.
    hear(sound, thing) {
        if (camera.shows(thing.x, thing.y)) { play(sound); }
    }

    blast(x, y, isSmall = false, delay = 0) {
        this.show(isSmall ? 0.3 : 0.7, (share) => {
            if (isSmall) {
                canvas.push();
                canvas.translate(x, y);
                canvas.scale(0.5);
                drawPicture("fire", 0, 0, 0, 0, 1 + (share * 5.99).floor());
                canvas.pop();
            } else {
                drawPicture("fire", x, y, 0, 0, (share * 7.99).floor());
            }
        }, delay);
    }

    // Something that is badly damaged smokes.
    smoke(thing, up) {
        if (random.integer(1, 7) == 1) {
            let x = thing.x + random.integer(-4, 4);
            let y = thing.y - up;
            this.show(0.9, (share) => {
                drawPicture("smoke", x + share * 5, y - share * 18, 0, 0, (share * 3.99).floor());
            });
        }
    }

    // A soldier who falls, and lies there for a while.
    fall(unit) {
        let { kind, x, y, angle } = unit;
        let side = unit.side.index;
        let draw = (share) => {
            canvas.setColor(255, 255, 255, math.min(1, (1 - share) * 4));
            drawPicture(kind, x, y, side, angle, frameOf("fall", share * 5, false));
            canvas.setColor(color.white);
        };
        this.low.push({ seconds: 5, draw, age: 0 });
    }

    // Shows something for some seconds: `draw` gets how much of the time is over, from 0 to 1.
    // An age below zero is one that is still to come.
    show(seconds, draw, delay = 0) { this.high.push({ seconds, draw, age: -delay / seconds }); }

    // A small cloud that rises and is gone.
    puff(kind, x, y) {
        if (!camera.shows(x, y, 10)) { return; }
        this.show(0.45, (share) => drawPicture(kind, x, y - share * 5, 0, 0, (share * 3.99).floor()));
    }

    // A ring that closes in on where somebody was sent.
    mark(x, y, tint) {
        this.show(0.4, (share) => {
            let size = 12 - 8 * share;
            canvas.setColor(tint);
            canvas.ellipse(x, y, size, size * 0.7);
            canvas.setColor(color.white);
        });
    }

    update(dt) {
        this.shots = this.shots.filter((it) => it.update(dt));
        let goOn = (shows) => {
            for (let show in shows) { show.age += dt / show.seconds; }
            return shows.filter((it) => it.age < 1);
        };
        this.low = goOn(this.low);
        this.high = goOn(this.high);
    }

    drawLow() {
        for (let show in this.low) { show.draw(show.age); }
    }

    drawHigh() {
        for (let shot in this.shots) { shot.draw(); }
        for (let show in this.high) {
            if (show.age >= 0) { show.draw(show.age); }
        }
    }
}

export const effects = new Effects();
