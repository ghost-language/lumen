import "lumen:color";
import "lumen:canvas";
import { Script } from "lumen:scene";

// What there is once in the whole game, whichever scene is shown.
class Purse extends Script {
    gold = 0;

    draw() {
        if (this.scene?.map == null) { return; }
        canvas.setColor(color.white);
        canvas.print(`Gold: ${this.gold}`, 20, 16, 0, 2);
    }
}

export const purse = new Purse();
