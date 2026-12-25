// Which part of the world is on the screen.

import "ghost:math";
import "lumen:canvas";
import "lumen:keyboard";
import "lumen:mouse";
import "lumen:window";
import { TILE } from "./art";
import { world } from "./world";

// How much of the screen shows the world. The rest is the sidebar.
export const VIEW = { width: 320, height: 216 };

const SPEED = 200;
const EDGE = 3;

class Camera {
    x = 0;
    y = 0;

    // Whether the mouse was ever here. Before that it is at 0, 0, which is an edge.
    hasMouse = false;

    update(dt) {
        let isAtEdge = (it) => this.hasMouse and window.focused and it;
        let across = 0;
        let down = 0;
        if (keyboard.isDown("Left") or isAtEdge(mouse.x < EDGE)) { across -= 1; }
        if (keyboard.isDown("Right") or isAtEdge(mouse.x >= window.width - EDGE)) { across += 1; }
        if (keyboard.isDown("Up") or isAtEdge(mouse.y < EDGE)) { down -= 1; }
        if (keyboard.isDown("Down") or isAtEdge(mouse.y >= window.height - EDGE)) { down += 1; }
        this.moveTo(this.x + across * SPEED * dt, this.y + down * SPEED * dt);
    }

    // Moves the top left corner, but never past the end of the world.
    moveTo(x, y) {
        this.x = math.clamp(x, 0, world.width - VIEW.width);
        this.y = math.clamp(y, 0, world.height - VIEW.height);
    }

    lookAt(x, y) { this.moveTo(x - VIEW.width / 2, y - VIEW.height / 2); }

    // What is in the world at a place on the screen.
    toWorld(x, y) { return [x + this.x, y + this.y]; }

    shows(x, y) {
        let isAcross = x >= this.x and x <= this.x + VIEW.width;
        return isAcross and y >= this.y and y <= this.y + VIEW.height;
    }

    // Between these two, everything is drawn in the world. Whole pixels keep the tiles from
    // having gaps between them.
    begin() {
        canvas.push();
        canvas.translate(-this.x.round(), -this.y.round());
    }

    end() { canvas.pop(); }

    // Calls a function for every cell that is on the screen, with where its corner is.
    eachCell(act) {
        let left = (this.x / TILE).floor();
        let top = (this.y / TILE).floor();
        let right = math.min(world.columns - 1, ((this.x + VIEW.width) / TILE).floor());
        let bottom = math.min(world.rows - 1, ((this.y + VIEW.height) / TILE).floor());
        for (let row in top..bottom) {
            for (let column in left..right) {
                act(world.cell(column, row), column * TILE, row * TILE);
            }
        }
    }
}

export const camera = new Camera();
