import { Entity } from "lumen:scene";
import { Cat } from "../cat";
import { purse } from "../../scripts/purse";

export class Chest extends Entity {
    gold = 10;
    // Another chest that has to be open before this one is. On the map it is a link, and here the chest itself.
    after = null;
    isOpen = false;

    touch(other) {
        if (this.isOpen or !(other is Cat)) { return; }
        if (this.after != null and !this.after.isOpen) { return; }
        this.isOpen = true;
        this.sprite.play("open");
        purse.gold += this.gold;
    }
}
