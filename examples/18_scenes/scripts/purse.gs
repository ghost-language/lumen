import "lumen:color";
import "lumen:canvas";
import "lumen:filesystem";
import "ghost:csv";
import { Script } from "lumen:scene";

// What a cat is called that has so much. The one with the least gold is the first.
const ranks = csv.decode(filesystem.readAsset("data/ranks.csv"));

// What there is once in the whole game, whichever scene is shown.
class Purse extends Script {
    gold = 0;

    get rank() { return ranks.filter((it) => it.gold.toNumber() <= this.gold).last(); }

    draw() {
        if (this.scene?.map == null) { return; }
        canvas.setColor(color.white);
        canvas.print(`Gold: ${this.gold}  ${this.rank.title}`, 20, 16, 0, 2);
    }
}

export const purse = new Purse();
