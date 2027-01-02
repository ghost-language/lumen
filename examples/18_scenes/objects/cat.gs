import "lumen:keyboard";
import { Object } from "lumen:scene";

// The one that is moved with the arrows. It looks like `cat.sprite`, as that has its name.
export class Cat extends Object {
    speed = 70;
    // Only its feet are stopped by what is in the way.
    width = 14;
    height = 5;

    update(dt) {
        let across = (keyboard.isDown("right") ? 1 : 0) - (keyboard.isDown("left") ? 1 : 0);
        let down = (keyboard.isDown("down") ? 1 : 0) - (keyboard.isDown("up") ? 1 : 0);
        this.move(across * this.speed * dt, down * this.speed * dt);
    }
}
