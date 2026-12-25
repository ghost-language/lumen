// What the mouse does in the world: selecting, giving orders, and placing buildings.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:mouse";
import { drawPicture, FINISHED, TILE } from "./art";
import { camera, VIEW } from "./camera";
import { effects } from "./effects";
import { play } from "./news";
import { world } from "./world";
import { footprint } from "./building";
import { BUILDINGS } from "./data";

export class Pointer {
    // The building that is about to be placed, or `null`.
    placing = null;

    selected = [];
    private groups = {};

    // Where in the world the button went down, while a box is drawn.
    private start = null;

    constructor(private side) {}

    pressed(x, y, button, clicks) {
        if (this.placing != null) {
            if (button == "right") { this.placing = null; } else { this.build(x, y); }
        } else if (button == "right") {
            this.command(x, y);
        } else if (clicks == 2) {
            this.selectAlike(x, y);
        } else {
            this.start = [x, y];
        }
    }

    // The cell for the top left corner of a building with the mouse at its middle.
    private corner(x, y) {
        let [columns, rows] = BUILDINGS[this.placing].size;
        return world.cellAt(x - (columns - 1) * TILE / 2, y - (rows - 1) * TILE / 2);
    }

    private build(x, y) {
        let cell = this.corner(x, y);
        let { isReady } = this.side.lines.building;
        if (!isReady or cell == null or !this.side.canPlace(this.placing, cell)) { return; }
        this.side.place(this.placing, cell);
        play("click");
        // Nobody wants just one piece of a wall, so the next one is ordered already.
        if (BUILDINGS[this.placing].isFence ?? false) {
            this.side.order(this.placing);
        } else {
            this.placing = null;
        }
    }

    // The building under the mouse, on cells that are green if it can stand there.
    private drawPlacing() {
        let cell = this.corner(...camera.toWorld(mouse.x, mouse.y));
        let cells = cell == null ? null : footprint(this.placing, cell);
        if (cells == null) { return; }
        let canPlace = this.side.canPlace(this.placing, cell);
        if (canPlace) { cells = cells.concat(this.side.gapsTo(this.placing, cell)); }
        for (let it in cells) {
            let [x, y] = world.middle(it);
            // Yellow is good ground that is too far away.
            let tint = canPlace ? color.green : this.side.canBuildOn(it) ? color.yellow : color.red;
            canvas.setColor(tint.withAlpha(0.45));
            canvas.filledRectangle(x - TILE / 2, y - TILE / 2, TILE, TILE);
        }
        let [columns, rows] = BUILDINGS[this.placing].size;
        let x = (world.column(cell) + columns / 2) * TILE;
        let y = (world.row(cell) + rows / 2) * TILE;
        canvas.setColor(255, 255, 255, 0.6);
        let isFence = BUILDINGS[this.placing].isFence ?? false;
        drawPicture(this.placing, x, y, this.side.index, 0, isFence ? 0 : FINISHED);
        canvas.setColor(color.white);
    }

    // Sends whoever is selected to a place, or to attack who is there.
    command(x, y) {
        let cell = world.cellAt(x, y);
        if (this.selected.isEmpty() or cell == null) { return; }
        play("click");
        let enemy = this.enemyAt(x, y);
        if (enemy != null) {
            let armed = this.selected.filter((it) => it.data.weapon != null);
            for (let unit in armed) { unit.attack(enemy); }
            effects.mark(enemy.x, enemy.y, color.red);
            return;
        }
        let isHunting = keyboard.isDown("A");
        this.send(cell, isHunting);
        effects.mark(x, y, isHunting ? color.red : color.green);
    }

    private enemyAt(x, y) {
        let cell = world.cellAt(x, y);
        if (!world.seen[cell]) { return null; }
        let unit = this.unitAt(x, y, this.side.enemy);
        if (unit != null) { return unit; }
        let building = world.buildings[cell];
        return building?.side == this.side.enemy ? building : null;
    }

    // Everybody gets a place of their own. Whoever is nearest gets the first one, and vehicles
    // choose before soldiers, who can stand in between.
    private send(cell, isHunting) {
        let steps = (it) => world.steps(it.cell, cell) + (it.isSoldier ? 1000 : 0);
        let units = this.selected.sort((a, b) => steps(a) - steps(b));
        for (let index, place in world.placesFor(units, cell)) { units[index].moveTo(place, isHunting); }
    }

    released(button) {
        if (button != "left" or this.start == null) { return; }
        let [left, top, width, height] = this.box();
        this.start = null;
        if (width < 4 and height < 4) {
            let unit = this.unitAt(left, top, this.side);
            this.selected = unit == null ? [] : [unit];
            return;
        }
        let inside = this.side.units.filter((it) => {
            return it.x >= left and it.x <= left + width and it.y >= top and it.y <= top + height;
        });
        // A box around an army leaves the harvesters to their work.
        let armed = inside.filter((it) => it.data.weapon != null);
        this.selected = armed.isEmpty() ? inside : armed;
    }

    // The box that is drawn with the mouse, as `[x, y, width, height]`.
    private box() {
        let [x, y] = camera.toWorld(math.min(mouse.x, VIEW.width), mouse.y);
        let [startX, startY] = this.start;
        return [math.min(x, startX), math.min(y, startY), (x - startX).abs(), (y - startY).abs()];
    }

    // All of the same kind that are on the screen.
    private selectAlike(x, y) {
        let unit = this.unitAt(x, y, this.side);
        if (unit == null) { return; }
        this.selected = this.side.units.filter((it) => it.kind == unit.kind and camera.shows(it.x, it.y));
    }

    // Ctrl and a number remember what is selected, and the number alone selects it again.
    group(key) {
        if (keyboard.isDown("Left Ctrl", "Right Ctrl", "Left GUI", "Right GUI")) {
            this.groups[key] = this.selected;
        } else if (this.groups.has(key)) {
            this.selected = this.groups[key].filter((it) => !it.isDead);
        }
    }

    private unitAt(x, y, side) {
        let distance = (it) => math.distance(it.x, it.y, x, y);
        let near = side.units.filter((it) => distance(it) < TILE * 0.8);
        return near.sort((a, b) => distance(a) - distance(b)).first();
    }

    update() { this.selected = this.selected.filter((it) => !it.isDead); }

    // This is drawn in the world.
    draw() {
        for (let unit in this.selected) { unit.drawSelection(); }
        if (mouse.x < VIEW.width) {
            let cell = world.cellAt(...camera.toWorld(mouse.x, mouse.y));
            if (cell != null and world.seen[cell]) { world.buildings[cell]?.drawSelection(); }
        }
        if (this.start != null) {
            canvas.setColor(color.white);
            canvas.rectangle(...this.box());
        }
        if (this.placing != null and mouse.x < VIEW.width) { this.drawPlacing(); }
    }
}
