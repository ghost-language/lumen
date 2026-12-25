// Shows a picture with a grid over it. Draw a box around a part, and where that is gets
// copied. Turn the wheel to zoom, use the arrow keys to move, and Tab for the next picture.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:mouse";
import "lumen:system";
import "lumen:window";
import { Image } from "lumen:image";

const PICTURES = ["atlas", "ground", "panel"].map((it) => new Image(`resources/${it}.png`));
const CELL = 4;

let shown = 0;
let zoom = 3;
let left = 20;
let top = 50;
let start = [0, 0];

function load() {
    window.setTitle("Atlas");
    window.setMode(1280, 720);
    window.setResizable(true);
}

// The cell of the grid under the mouse, as a column and a row.
function cellUnderMouse() {
    return [((mouse.x - left) / zoom / CELL).floor(), ((mouse.y - top) / zoom / CELL).floor()];
}

function update(dt) {
    let step = 800 * dt;
    if (keyboard.isDown("Left")) { left += step; }
    if (keyboard.isDown("Right")) { left -= step; }
    if (keyboard.isDown("Up")) { top += step; }
    if (keyboard.isDown("Down")) { top -= step; }
    if (!mouse.isButtonDown("left")) { start = cellUnderMouse(); }
}

// The box from where the button went down to where the mouse is, in pixels of the picture.
function box() {
    let [column, row] = cellUnderMouse();
    let x = math.min(column, start[0]) * CELL;
    let y = math.min(row, start[1]) * CELL;
    let width = ((column - start[0]).abs() + 1) * CELL;
    let height = ((row - start[1]).abs() + 1) * CELL;
    return [x, y, width, height];
}

function describe() {
    let [x, y, width, height] = box();
    return `at: [${x}, ${y}], size: [${width}, ${height}]`;
}

function mousereleased(x, y, button) { system.setClipboardText(describe()); }

function wheelmoved(x, y) { zoom = math.clamp(zoom + math.sign(y), 1, 12); }

function keypressed(key, isRepeat) {
    if (key == "Tab") { shown = (shown + 1) % PICTURES.length(); }
}

function draw() {
    canvas.clear(90, 105, 136);
    canvas.push();
    canvas.translate(left, top);
    canvas.scale(zoom);
    let picture = PICTURES[shown];
    picture.draw(0, 0);

    let [width, height] = picture.getDimensions();
    canvas.setLineWidth(1 / zoom);
    canvas.setColor(24, 20, 37, 0.15);
    for (let x in 0..(width / CELL).floor()) { canvas.line(x * CELL, 0, x * CELL, height); }
    for (let y in 0..(height / CELL).floor()) { canvas.line(0, y * CELL, width, y * CELL); }
    canvas.setColor(color.white);
    canvas.rectangle(...box());
    canvas.pop();

    canvas.setColor(24, 20, 37, 0.8);
    canvas.filledRectangle(0, 0, window.width, 30);
    canvas.setColor(color.white);
    canvas.print(describe(), 12, 5);
}
