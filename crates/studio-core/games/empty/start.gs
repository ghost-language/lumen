import "lumen:canvas";
import "lumen:color";
import { Scene } from "lumen:scene";

// The scene that the game begins with, as `main.gs` says.
export class Start extends Scene {
    // Called once, when everything is there.
    begin() {
    }

    // Called in every frame. `dt` is how many seconds have passed since the last one.
    update(dt) {
    }

    // Called in every frame, after all updates.
    draw() {
        canvas.setColor(color.white);
        canvas.print("Hello!", 20, 20);
    }
}
