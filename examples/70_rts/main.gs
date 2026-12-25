// A real-time strategy game in the manner of the classics: mine ore, build a base, and
// destroy the other one. docs/tutorials/rts.md says how it is made, step by step.
//
//   select   left button, or draw a box     all of a kind      double click
//   send     right button                   fight on the way   hold A
//   groups   Ctrl and a number, then the number alone
//   look     arrow keys, the edges of the screen, or the radar
//   again    R, once it is over             full screen        F11

import "lumen:canvas";
import "lumen:color";
import "lumen:window";
import { camera, VIEW } from "./camera";
import { world } from "./world";
import { Pointer } from "./pointer";
import { Side } from "./side";
import { effects } from "./effects";
import { drawNews, tell, updateNews } from "./news";
import { paths } from "./unit";
import { Sidebar } from "./sidebar";
import { TILE } from "./art";
import { Commander } from "./commander";

let commander;

let sidebar;

let sides = [];
let pointer;

function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(384, 216);
    window.setPixelPerfect(true);
    window.setMode(1152, 648);
    window.setResizable(true);
    begin();
}

function begin() {
    world.load("resources/level.txt");
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let index, side in sides) {
        let start = world.starts[index];
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(start + world.columns * 4, 3)) { side.addUnit("rifle", cell); }
    }
    commander = new Commander(sides[1]);
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(...world.middle(world.starts[0]));
    tell("Build a power plant");
}

function isOver() { return sides.some((it) => it.isBeaten); }

function update(dt) {
    updateNews(dt);
    camera.update(dt);
    if (!isOver()) {
        paths.left = 3;
        for (let side in sides) { side.update(dt); }
        commander.update(dt);
    }
    effects.update(dt);
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update(dt);
}

function draw() {
    camera.begin();
    world.draw(camera);
    for (let side in sides) {
        for (let building in side.buildings) { building.draw(); }
    }
    for (let side in sides) {
        for (let unit in side.units) { unit.draw(); }
    }
    effects.draw();
    drawShroud();
    pointer.draw();
    camera.end();

    sidebar.draw();
    drawNews();
    if (isOver()) { drawEnd(); }
}

function drawEnd() {
    canvas.setColor(0, 0, 0, 0.6);
    canvas.filledRectangle(0, 80, VIEW.width, 50);
    canvas.setColor(color.white);
    let words = sides[0].isBeaten ? "Your base is gone" : "Mission accomplished";
    canvas.printf(words, 0, 86, VIEW.width, "center");
    canvas.printf("Press R to play again", 0, 104, VIEW.width, "center");
}

// What nobody has seen yet is black, with a shadow that reaches into the cells beside it.
function drawShroud() {
    canvas.setColor(0, 0, 0, 0.35);
    camera.eachCell((cell, x, y) => {
        if (!world.seen[cell]) { canvas.filledRectangle(x - 3, y - 3, TILE + 6, TILE + 6); }
    });
    canvas.setColor(color.black);
    camera.eachCell((cell, x, y) => {
        if (!world.seen[cell]) { canvas.filledRectangle(x, y, TILE, TILE); }
    });
    canvas.setColor(color.white);
}

function mousemoved(x, y, byX, byY) { camera.hasMouse = true; }

function mousepressed(x, y, button, clicks) {
    if (isOver()) { return; }
    if (x < VIEW.width) {
        pointer.pressed(...camera.toWorld(x, y), button, clicks);
    } else {
        sidebar.pressed(x, y, button);
    }
}

function mousereleased(x, y, button) { pointer.released(button); }

function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if (key == "R" and isOver()) { begin(); }
    if (key == "Escape") {
        pointer.placing = null;
        pointer.selected = [];
    }
    if ("123456789".contains(key)) { pointer.group(key); }
}
