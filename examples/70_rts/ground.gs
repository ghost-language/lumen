// What the ground looks like. It is put together from the tiles once, into one large picture.
// After that a frame only has to draw that picture, however much there is on it.

import { Target } from "lumen:canvas";
import "lumen:canvas";
import "lumen:color";
import { Image } from "lumen:image";
import { drawPicture, TILE } from "./art";
import { world } from "./world";

const CLOUD = { at: [0, 320], size: [16, 16], before: [0, 0] };
const SHADOW = { at: [0, 336], size: [16, 16], before: [0, -6] };

const tiles = new Image("resources/ground.png");

// The tiles of one kind of ground stand in a row, one for each way that corners can be missing.
// `size` is that of a tile with all that hangs around it, such as a cliff, and `before` is how
// much of that is on its left and above it.
const LAND = { at: [0, 0], size: [48, 96], before: [16, 16] };
const HILL = { at: [0, 96], size: [48, 96], before: [16, 32] };
const PATH = { at: [0, 192], size: [16, 16], before: [0, 0] };
const WATER = { at: [0, 224], size: [16, 16], before: [0, 0] };

const TREES = [
    [0, 272, 32, 34], [32, 272, 32, 34], [128, 272, 28, 43], [96, 272, 32, 34], [184, 272, 28, 43],
];

class Ground {
    private picture = null;
    private tracks = [];

    paint() {
        this.picture = new Target(world.width, world.height);
        this.tracks = [];
        canvas.setTarget(this.picture);
        for (let y in 0..world.height / 64) {
            for (let x in 0..world.width / 64) { tiles.clip(320, 192, 64, 64).draw(x * 64, y * 64); }
        }
        this.paintAll(LAND, (cell) => world.map[cell] != "~");
        for (let cell in 0..<world.map.length()) { this.paintGrass(cell); }
        this.paintAll(PATH, (cell) => world.map[cell] == ":");
        this.paintAll(WATER, (cell) => world.map[cell] == "=");
        this.paintAll(HILL, (cell) => world.map[cell] == "#");
        canvas.setTarget();
    }

    private paintAll(kind, isThere) {
        for (let row in 0..world.rows) {
            for (let column in 0..world.columns) { this.drawCorner(kind, column, row, isThere); }
        }
    }

    // Draws the tile that lies where four cells meet: half a cell further left and up than the
    // cell itself. Which tile that is depends on which of the four are of this kind.
    private drawCorner(kind, column, row, isThere) {
        let missing = 0;
        if (!isThere(world.inside(column - 1, row - 1))) { missing += 1; }
        if (!isThere(world.inside(column, row - 1))) { missing += 2; }
        if (!isThere(world.inside(column - 1, row))) { missing += 4; }
        if (!isThere(world.inside(column, row))) { missing += 8; }
        if (missing == 15) { return; }
        let { at, size, before } = kind;
        let x = column * TILE - TILE / 2 - before[0];
        let y = row * TILE - TILE / 2 - before[1];
        tiles.clip(at[0] + missing * size[0], at[1], size[0], size[1]).draw(x, y);
    }

    // Tufts and flowers. What a cell gets is always the same, but nobody sees a pattern.
    private paintGrass(cell) {
        let column = world.column(cell);
        let row = world.row(cell);
        let pick = (column * column * 31 + row * row * 17 + column * row * 7) % 101;
        if (!".o^".contains(world.map[cell]) or !world.isAlike(cell)) { return; }
        let x = column * TILE;
        let y = row * TILE;
        tiles.clip((column + row) % 2 * TILE, 240, TILE, TILE).draw(x, y);
        if (pick < 16) { tiles.clip((2 + pick % 6) * TILE, 240, TILE, TILE).draw(x, y); }
        if (pick > 40 and pick < 52) { tiles.clip((pick - 41) * TILE, 256, TILE, TILE).draw(x, y); }
    }

    // What drives over the grass wears it down, and what explodes burns it.
    mark(x, y, width, height) { this.tracks.push([x, y, width, height]); }
    scorch(x, y) { this.tracks.push([x, y]); }

    // All of it goes into the picture at once, as changing the target takes time.
    update() {
        if (this.tracks.isEmpty()) { return; }
        canvas.setTarget(this.picture);
        for (let [x, y, width, height] in this.tracks) {
            if (width == null) {
                canvas.setColor(color.white);
                drawPicture("scorch", x, y, 0, 0, (x + y).round() % 2);
            } else {
                canvas.setColor(74, 47, 53, 0.06);
                canvas.filledRectangle(x - width / 2, y - height / 2, width, height);
            }
        }
        canvas.setColor(color.white);
        canvas.setTarget();
        this.tracks = [];
    }

    draw() { this.picture.draw(0, 0); }

    // What nobody has seen yet is under clouds.
    drawClouds(camera) {
        for (let kind in [SHADOW, CLOUD]) {
            camera.eachCorner((column, row) => {
                this.drawCorner(kind, column, row, (cell) => !world.seen[cell]);
            });
        }
    }
}

export const ground = new Ground();

// A tree on a cell. It is drawn with the units, so that they can be behind it.
export class Tree {
    x;
    y;
    private picture;

    constructor(cell) {
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        this.picture = TREES[(cell * 7 + world.row(cell) * 3) % TREES.length()];
    }

    draw() {
        let [left, top, width, height] = this.picture;
        tiles.clip(left, top, width, height).draw(this.x - width / 2, this.y + 9 - height);
    }
}
