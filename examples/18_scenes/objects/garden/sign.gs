import { Object } from "lumen:scene";
import { Cat } from "../cat";

// Something to read, for a part of the map that is drawn with tiles. It has no sprite, and is as large as its box there.
export class Sign extends Object {
    text = "";

    touch(other) {
        if (other is Cat) { this.scene.words = this.text; }
    }
}
