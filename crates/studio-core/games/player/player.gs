import "lumen:keyboard";
import { Object } from "lumen:scene";

// Looks like `player.sprite`, as that has its name.
export class Player extends Object {
    speed = 120;

    // `dt` is how many seconds have passed since the last frame.
    update(dt) {
        let across = (keyboard.isDown("right") ? 1 : 0) - (keyboard.isDown("left") ? 1 : 0);
        let down = (keyboard.isDown("down") ? 1 : 0) - (keyboard.isDown("up") ? 1 : 0);
        this.move(across * this.speed * dt, down * this.speed * dt);
    }
}
