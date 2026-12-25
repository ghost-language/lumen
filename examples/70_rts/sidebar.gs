// The right side of the screen: the radar, the money, the power, and what can be made.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { Image } from "lumen:image";
import "lumen:mouse";
import { drawIcon, TILE } from "./art";
import { camera, VIEW } from "./camera";
import { BUILDINGS, dataOf } from "./data";
import { play } from "./news";
import { Target } from "lumen:canvas";
import { world } from "./world";

// What the radar shows: each kind of ground, ore, and the two sides.
const GROUND = {
    ".": color.hex("#63c74d"), ":": color.hex("#e4a672"), "#": color.hex("#3e8948"),
    "^": color.hex("#265c42"), "=": color.hex("#32dce8"), "~": color.hex("#0099db"),
};
const ORE = color.hex("#ffcb52");
const TINTS = [color.hex("#1e4fd5"), color.hex("#e23a43")];
const CLOUD = color.hex("#dcebf2");
const DARK = color.hex("#181425");

// Where the radar is on the screen.
const RADAR = { x: VIEW.width + 3, y: 3, width: 122, height: 91 };

const panel = new Image("resources/panel.png");

// Three columns of buttons: the base, what guards it, and the units.
const COLUMNS = [
    ["power", "refinery", "barracks", "factory"],
    ["turret", "sandbags", "wall", "gate", "tower"],
    ["rifle", "rocket", "buggy", "tank", "harvester"],
];
const LEFT = VIEW.width + 3;
const FIRST = 132;
const WIDTH = 41;
const HEIGHT = 45;

export class Sidebar {
    // One pixel for each cell. A cell is painted once it was seen, and again when its ore is gone.
    private radar = new Target(world.columns, world.rows);
    private painted = {};
    private untilRadar = 0;
    private scale = RADAR.width / world.columns;

    constructor(private side, private pointer) {
        canvas.setTarget(this.radar);
        canvas.clear(CLOUD);
        canvas.setTarget();
    }

    pressed(x, y, button) {
        if (y < RADAR.y + RADAR.height) {
            let cellsAcross = (x - RADAR.x) / this.scale;
            let cellsDown = (y - RADAR.y) / this.scale;
            this.pressedRadar(cellsAcross * TILE, cellsDown * TILE, button);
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
        this.untilRadar = 0.5;
        canvas.setTarget(this.radar);
        for (let cell, isSeen in world.seen) {
            if (!isSeen) { continue; }
            let kind = world.ore[cell] > 0 ? "o" : world.map[cell];
            if (this.painted[cell] == kind) { continue; }
            this.painted[cell] = kind;
            canvas.setColor(kind == "o" ? ORE : GROUND[kind] ?? GROUND["."]);
            canvas.filledRectangle(world.column(cell), world.row(cell), 1, 1);
        }
        canvas.setTarget();
        canvas.setColor(color.white);
    }

    // The radar needs power, like everything else.
    private drawRadar() {
        let { x, y, width, height } = RADAR;
        if (!this.side.hasPower) {
            canvas.setColor(DARK);
            canvas.filledRectangle(x, y, width, height);
            canvas.setColor(color.white);
            canvas.printf("No power", x, y + 36, width, "center");
            return;
        }
        this.radar.draw(x, y, 0, this.scale);
        for (let side in [this.side, this.side.enemy]) {
            canvas.setColor(TINTS[side.index]);
            for (let thing in side.buildings.concat(side.units)) {
                if (!world.seen[thing.cell]) { continue; }
                let [columns, rows] = thing.data.size ?? [1, 1];
                let left = x + world.column(thing.cell) * this.scale;
                let top = y + world.row(thing.cell) * this.scale;
                let width = math.max(2, columns * this.scale);
                canvas.filledRectangle(left, top, width, math.max(2, rows * this.scale));
            }
        }
        canvas.setColor(color.white);
        let small = this.scale / TILE;
        let left = x + (camera.x * small).round() + 0.5;
        let top = y + (camera.y * small).round() + 0.5;
        canvas.rectangle(left, top, VIEW.width * small - 1, VIEW.height * small - 1);
    }

    // What is on the button at a place, or `null`.
    private kindAt(x, y) {
        let column = ((x - LEFT) / WIDTH).floor();
        let row = ((y - FIRST) / HEIGHT).floor();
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
        this.drawRadar();
        panel.draw(VIEW.width, 0);
        canvas.setColor(color.hex("#ffcb52"));
        canvas.printf(this.side.credits.round(), VIEW.width, 98, 118, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) { this.drawButton(kind, LEFT + column * WIDTH, FIRST + row * HEIGHT); }
        }
        this.drawHint();
    }

    // How much of the power is used: green while there is enough.
    private drawPower() {
        let { powerMade: made, powerUsed: used } = this.side;
        let most = math.max(made, used, 1);
        canvas.setColor(this.side.hasPower ? color.hex("#63c74d") : color.hex("#e23a43"));
        canvas.filledRectangle(VIEW.width + 18, 121, (104 * used / most).round(), 4);
        canvas.setColor(color.white);
        canvas.filledRectangle(VIEW.width + 17 + (104 * made / most).round(), 120, 1, 6);
    }

    private drawButton(kind, x, y) {
        let isOffered = this.side.isOffered(kind);
        let line = this.side.lineOf(kind);
        let isNow = line.kind == kind;

        canvas.setColor(255, 255, 255, isOffered ? 1 : 0.25);
        drawIcon(kind, x + 1, y + 2);

        if (isNow and line.isReady) {
            canvas.setColor(24, 20, 37, 0.75);
            canvas.filledRectangle(x + 2, y + 14, 36, 15);
            canvas.setColor(color.hex("#ffcb52"));
            canvas.printf("Place", x, y + 12, 41, "center");
        } else if (isNow) {
            // The shadow goes up as the work gets done.
            canvas.setColor(24, 20, 37, 0.6);
            let left = 1 - line.paid / dataOf(kind).cost;
            canvas.filledRectangle(x + 2, y + 2, 36, (39 * left).round());
        }
        canvas.setColor(color.white);
        let count = line.waiting.filter((it) => it == kind).length() + (isNow ? 1 : 0);
        if (count > 1) { canvas.print(count, x + 4, y); }
    }

    // The name and the price of what the mouse is on, or what is missing for it.
    private drawHint() {
        let kind = mouse.x < VIEW.width ? null : this.kindAt(mouse.x, mouse.y);
        if (kind == null) { return; }
        let { name, cost, needs } = dataOf(kind);
        let missing = needs.find((it) => !this.side.hasBuilding(it));
        let text = missing == null ? `${name}  $${cost}` : `${name}  needs a ${BUILDINGS[missing].name}`;
        let width = canvas.getFont().getWidth(text) + 14;
        canvas.setColor(24, 20, 37, 0.75);
        canvas.filledRectangle(VIEW.width - width - 6, VIEW.height - 26, width, 20);
        canvas.setColor(color.white);
        canvas.print(text, VIEW.width - width + 1, VIEW.height - 26);
    }
}
