import "lumen:color";
import "lumen:canvas";
import "lumen:window";
import { Scene } from "lumen:scene";
import { Cat } from "../entities/cat";

// Its map is `garden.map`, so everybody who is on that is here already.
export class Garden extends Scene {
    // What is written at the bottom. A sign that the cat stands at says it again in each frame.
    words = "";

    begin() {
        this.camera.zoom = 4;
        this.camera.follow(this.find(Cat));
    }

    update(dt) { this.words = ""; }

    draw() {
        if (this.words == "") { return; }
        canvas.setColor(color.hex("#1a1c2c"));
        canvas.filledRectangle(0, window.height - 64, window.width, 64);
        canvas.setColor(color.white);
        canvas.print(this.words, 20, window.height - 48, 0, 2);
    }
}
