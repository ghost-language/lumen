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
import { drawPicture } from "./art";
import { camera, VIEW } from "./camera";
import { ground, Tree } from "./ground";
import { world } from "./world";
import { Pointer } from "./pointer";
import { Side } from "./side";
import { effects } from "./effects";
import { drawNews, tell, updateNews } from "./news";
import { paths } from "./unit";
import { Sidebar } from "./sidebar";
import { Commander } from "./commander";

let commander;

let sidebar;

let sides = [];
let pointer;

let trees = [];

function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
    begin();
}

function begin() {
    world.load("resources/level.txt");
    ground.paint();
    plantTrees();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let index, side in sides) {
        let start = world.starts[index];
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(start + world.columns * 6, 3)) { side.addUnit("rifle", cell); }
    }
    commander = new Commander(sides[1]);
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(...world.middle(world.starts[0]));
    tell("Build a power plant");
}

function plantTrees() {
    trees = [];
    for (let cell, it in world.map) {
        if (it == "^") { trees.push(new Tree(cell)); }
    }
}

function isOver() { return sides.some((it) => it.isBeaten); }

function update(dt) {
    updateNews(dt);
    camera.update(dt);
    if (!isOver()) {
        paths.left = 2;
        for (let side in sides) { side.update(dt); }
        commander.update(dt);
    }
    effects.update(dt);
    ground.update();
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update(dt);
}

function draw() {
    camera.begin();
    ground.draw();
    drawOre();
    effects.drawLow();
    drawThings();
    effects.drawHigh();
    ground.drawClouds(camera);
    pointer.draw();
    camera.end();

    sidebar.draw();
    drawNews();
    if (isOver()) { drawEnd(); }
}

function drawEnd() {
    canvas.setColor(24, 20, 37, 0.75);
    canvas.filledRectangle(0, 140, VIEW.width, 64);
    canvas.setColor(color.white);
    let words = sides[0].isBeaten ? "Your base is gone" : "Mission accomplished";
    canvas.printf(words, 0, 152, VIEW.width, "center");
    canvas.printf("Press R to play again", 0, 172, VIEW.width, "center");
}

function drawOre() {
    camera.eachCorner((column, row) => {
        let cell = world.inside(column, row);
        let ore = world.ore[cell];
        if (ore > 0) { drawPicture("ore", ...world.middle(cell), 0, 0, (ore / 101).floor()); }
    });
}

// Whatever is further down is nearer, so it is drawn later and hides what is behind it.
function drawThings() {
    let things = trees;
    for (let side in sides) { things = things.concat(side.buildings).concat(side.units); }
    let shown = things.filter((it) => camera.shows(it.x, it.y, 50));
    for (let thing in shown.sort((a, b) => a.y - b.y)) { thing.draw(); }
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
