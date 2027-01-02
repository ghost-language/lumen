import "lumen:color";
import "lumen:canvas";
import "lumen:window";
import "lumen:keyboard";
import { game, Scene } from "lumen:scene";

// A scene without a map.
export class Title extends Scene {
    update(dt) {
        if (keyboard.wasPressed("return")) { game.go("garden"); }
    }

    draw() {
        canvas.setColor(color.white);
        canvas.printf("Press Return to go into the garden", 0, window.height / 2, window.width / 2, "center", 0, 2);
    }
}
