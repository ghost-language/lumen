// Shots, explosions, and all else that is only there for a moment.

import "lumen:canvas";
import "lumen:color";
import "ghost:math";
import { drawPicture, drawTile, frameOf, TILE } from "./art";
import { camera } from "./camera";
import { play } from "./news";

class Shot {
    private x;
    private y;
    private weapon;

    constructor(shooter, private target) {
        this.x = shooter.x;
        this.y = shooter.y;
        this.weapon = shooter.data.weapon;
    }

    // Answers whether it still flies.
    update(dt) {
        let { x, y } = this.target;
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.weapon.speed * dt;
        if (distance <= step + 2) {
            let armor = this.target.isBuilding ? "building" : this.target.data.armor;
            this.target.hurt(this.weapon.damage * this.weapon.versus[armor]);
            if (this.weapon.damage > 10) { effects.blast(x, y); }
            return false;
        }
        this.x += (x - this.x) / distance * step;
        this.y += (y - this.y) / distance * step;
        return true;
    }

    draw() { drawTile(this.weapon.shot, 0, this.x - TILE / 2, this.y - TILE / 2); }
}

class Effects {
    private shots = [];

    private shows = [];

    clear() {
        this.shows = [];
        this.shots = [];
    }

    fire(shooter, target) {
        this.shots.push(new Shot(shooter, target));
        this.hear("shot", shooter);
    }

    // Only what happens on the screen is heard.
    hear(sound, thing) {
        if (camera.shows(thing.x, thing.y)) { play(sound); }
    }

    blast(x, y) {
        let left = x - TILE / 2;
        let top = y - TILE / 2;
        this.show(0.35, (share) => drawTile("blast", (share * 3.99).floor(), left, top));
    }

    // A soldier who falls, and lies there for a while.
    fall(unit) {
        let { kind, x, y, facing } = unit;
        let side = unit.side.index;
        this.show(4, (share) => {
            let frame = frameOf(kind, "fall", share < 0.05 ? 0 : 0.125);
            drawPicture(kind, x, y, side, facing, frame);
        });
    }

    // Shows something for some seconds: `draw` gets how much of the time is over, from 0 to 1.
    show(seconds, draw) { this.shows.push({ seconds, draw, age: 0 }); }

    // A square that closes in on where somebody was sent.
    mark(x, y, tint) {
        this.show(0.4, (share) => {
            let size = 7 - 4 * share;
            canvas.setColor(tint);
            canvas.rectangle(x - size, y - size, size * 2, size * 2);
            canvas.setColor(color.white);
        });
    }

    update(dt) {
        this.shots = this.shots.filter((it) => it.update(dt));
        for (let show in this.shows) { show.age += dt / show.seconds; }
        this.shows = this.shows.filter((it) => it.age < 1);
    }

    draw() {
        for (let show in this.shows) { show.draw(show.age); }
        for (let shot in this.shots) { shot.draw(); }
    }
}

export const effects = new Effects();
