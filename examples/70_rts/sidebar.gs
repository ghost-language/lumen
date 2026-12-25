// The right side of the screen: the radar, the money, the power, and what can be made.

import "ghost:math";
import canvas, { Target } from "lumen:canvas";
import "lumen:color";
import "lumen:mouse";
import { drawPicture, FINISHED, TILE } from "./art";
import { camera, VIEW } from "./camera";
import { BUILDINGS, dataOf, UNITS } from "./data";
import { play } from "./news";
import { world } from "./world";

// What the radar shows: the ground, and the two sides.
const SAND = color.hex("#c9a672");
const ROCK = color.hex("#6f503c");
const ORE = color.hex("#78c85c");
const TINTS = [color.hex("#4aa0ff"), color.hex("#ff4a3c")];

const PANEL = color.hex("#3a3440");
const BUTTON = color.hex("#5c5463");
const EDGE = color.hex("#7d7484");

// Two columns of buttons: buildings on the left, units on the right.
const COLUMNS = [
    ["power", "refinery", "barracks", "factory", "turret"],
    ["rifle", "rocket", "buggy", "tank", "harvester"],
];
const FIRST = 68;
const WIDTH = 30;
const HEIGHT = 28;

export class Sidebar {
    private radar = new Target(64, 48);
    private untilRadar = 0;

    constructor(private side, private pointer) {}

    pressed(x, y, button) {
        if (y < this.radar.getHeight()) {
            this.pressedRadar((x - VIEW.width) * TILE, y * TILE, button);
            return;
        }
        let kind = this.kindAt(x, y);
        if (kind != null and this.side.isOffered(kind)) { this.pressedButton(kind, button); }
    }

    // The left button looks at a place, and the right one sends somebody there.
    private pressedRadar(x, y, button) {
        if (button == "right") { this.pointer.command(x, y); } else { camera.lookAt(x, y); }
    }

    update(dt) {
        this.untilRadar -= dt;
        if (this.untilRadar > 0) { return; }
        this.untilRadar = 0.25;
        canvas.setTarget(this.radar);
        canvas.clear(color.black);
        for (let cell, isSeen in world.seen) {
            if (isSeen) {
                canvas.setColor(this.tintOf(cell));
                canvas.filledRectangle(world.column(cell), world.row(cell), 1, 1);
            }
        }
        canvas.setTarget();
        canvas.setColor(color.white);
    }

    private tintOf(cell) {
        let thing = world.units[cell] ?? world.buildings[cell];
        if (thing != null) { return TINTS[thing.side.index]; }
        if (world.ore[cell] > 0) { return ORE; }
        return world.ground[cell] == "#" ? ROCK : SAND;
    }

    // The radar needs power, like everything else.
    private drawRadar() {
        canvas.setColor(color.black);
        canvas.filledRectangle(VIEW.width, 0, 64, 48);
        canvas.setColor(color.white);
        if (!this.side.hasPower) {
            canvas.printf("No power", VIEW.width, 15, 64, "center");
            return;
        }
        this.radar.draw(VIEW.width, 0);
        let left = VIEW.width + (camera.x / TILE).round();
        let top = (camera.y / TILE).round();
        canvas.rectangle(left + 0.5, top + 0.5, VIEW.width / TILE - 1, VIEW.height / TILE - 1);
    }

    // What is on the button at a place, or `null`.
    private kindAt(x, y) {
        let column = ((x - VIEW.width - 1) / (WIDTH + 1)).floor();
        let row = ((y - FIRST) / (HEIGHT + 1)).floor();
        return row < 0 ? null : COLUMNS[column]?.[row];
    }

    private pressedButton(kind, button) {
        play("click");
        let line = this.side.lineOf(kind);
        if (button == "right") {
            this.side.cancel(kind);
            this.pointer.placing = null;
        } else if (line.isReady and line.kind == kind) {
            this.pointer.placing = kind;
        } else {
            this.side.order(kind);
        }
    }

    draw() {
        canvas.setColor(PANEL);
        canvas.filledRectangle(VIEW.width, 0, 64, VIEW.height);
        this.drawRadar();
        canvas.setColor(color.yellow);
        canvas.printf(`$${this.side.credits.round()}`, VIEW.width, 46, 62, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) {
                let x = VIEW.width + 1 + column * (WIDTH + 1);
                this.drawButton(kind, x, FIRST + row * (HEIGHT + 1));
            }
        }
        this.drawHint();
    }

    // How much of the power is used: green while there is enough.
    private drawPower() {
        let { powerMade: made, powerUsed: used } = this.side;
        let most = math.max(made, used, 1);
        canvas.setColor(color.black);
        canvas.filledRectangle(VIEW.width + 1, 63, 61, 3);
        canvas.setColor(this.side.hasPower ? color.green : color.red);
        canvas.filledRectangle(VIEW.width + 1, 63, 61 * used / most, 3);
        canvas.setColor(color.white);
        canvas.filledRectangle(VIEW.width + 61 * made / most, 62, 1, 5);
    }

    private drawButton(kind, x, y) {
        let isOffered = this.side.isOffered(kind);
        let line = this.side.lineOf(kind);
        let isNow = line.kind == kind;

        canvas.setColor(isOffered ? EDGE : PANEL);
        canvas.filledRectangle(x, y, WIDTH, HEIGHT);
        canvas.setColor(BUTTON);
        canvas.filledRectangle(x + 1, y + 1, WIDTH - 2, HEIGHT - 2);

        // Units are small, so they are shown at twice their size.
        let isUnit = UNITS.has(kind);
        canvas.push();
        canvas.translate(x + WIDTH / 2, y + HEIGHT / 2);
        canvas.scale(isUnit ? 2 : 1);
        canvas.setColor(255, 255, 255, isOffered ? 1 : 0.25);
        drawPicture(kind, 0, 0, this.side.index, 0, isUnit ? 0 : FINISHED);
        canvas.pop();

        if (isNow and line.isReady) {
            canvas.setColor(0, 0, 0, 0.7);
            canvas.filledRectangle(x + 1, y + 8, WIDTH - 2, 13);
            canvas.setColor(color.yellow);
            canvas.printf("Ready", x, y + 4, WIDTH + 1, "center");
        } else if (isNow) {
            // The shadow goes up as the work gets done.
            canvas.setColor(0, 0, 0, 0.6);
            canvas.filledRectangle(x + 1, y + 1, WIDTH - 2, (HEIGHT - 2) * (1 - line.paid / dataOf(kind).cost));
        }
        canvas.setColor(color.white);
        let count = line.waiting.filter((it) => it == kind).length() + (isNow ? 1 : 0);
        if (count > 1) { canvas.print(count, x + 3, y - 2); }
    }

    // The name and the price of what the mouse is on, or what is missing for it.
    private drawHint() {
        let kind = mouse.x < VIEW.width ? null : this.kindAt(mouse.x, mouse.y);
        if (kind == null) { return; }
        let { name, cost, needs } = dataOf(kind);
        let missing = needs.find((it) => !this.side.hasBuilding(it));
        let text = missing == null ? `${name}  $${cost}` : `${name}  needs a ${BUILDINGS[missing].name}`;
        let width = canvas.getFont().getWidth(text) + 8;
        canvas.setColor(0, 0, 0, 0.7);
        canvas.filledRectangle(VIEW.width - width, VIEW.height - 18, width, 18);
        canvas.setColor(color.white);
        canvas.print(text, VIEW.width - width + 4, VIEW.height - 18);
    }
}
