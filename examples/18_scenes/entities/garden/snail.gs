import { Entity } from "lumen:scene";
import { Cat } from "../cat";
import { Patrol } from "../../scripts/patrol";
import { purse } from "../../scripts/purse";

// Takes the gold of a cat that gets in its way. Each snail of the map can have other values than these.
export class Snail extends Entity {
    // How fast it is, in pixels a second, and how far it goes before it turns.
    speed = 8;
    distance = 48;
    isAsleep = false;

    private patrol = null;

    begin() {
        if (!this.isAsleep) { this.patrol = this.add(new Patrol(this.speed, this.distance)); }
    }

    touch(other) {
        if (other is Cat and !this.isAsleep) { purse.gold = 0; }
    }

    draw() {
        let { sprite } = this;
        sprite.draw(
            this.x.round(), this.y.round(), 0, this.patrol?.way ?? 1, 1, sprite.getWidth() / 2, sprite.getHeight(),
        );
    }
}
