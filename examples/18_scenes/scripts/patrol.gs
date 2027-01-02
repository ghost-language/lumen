import { Script } from "lumen:scene";

// Has an entity go to and fro. Any kind of them can have one.
export class Patrol extends Script {
    way = 1;

    private start = 0;

    constructor(readonly speed, readonly distance) { super(); }

    begin() { this.start = this.owner.x; }

    update(dt) {
        let { owner } = this;
        owner.x += this.way * this.speed * dt;
        if (owner.x > this.start + this.distance) { this.way = -1; }
        if (owner.x < this.start) { this.way = 1; }
    }
}
