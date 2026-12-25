// Shows everything in art.gs, to check the numbers.

import "ghost:math";
import "lumen:canvas";
import "lumen:timer";
import "lumen:window";
import { drawPicture, FINISHED, frameOf } from "./art";

const POSES = ["idle", "walk", "shoot", "fall"];
const VEHICLES = ["buggy", "tank", "harvester"];
const BUILDINGS = ["yard", "power", "refinery", "barracks", "factory", "turret", "tower"];

function load() {
    window.setTitle("Parade");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
}

function draw() {
    canvas.clear(99, 199, 77);
    for (let side in 0..1) {
        drawBuildings(side, 72 + side * 176);
        drawUnits(side, 128 + side * 176);
    }
}

function drawBuildings(side, y) {
    let frame = math.min(FINISHED, (timer.time * 1.5).floor() % 10);
    let x = 8;
    for (let kind in BUILDINGS) {
        let half = kind == "yard" or kind == "refinery" or kind == "factory" ? 44 : 28;
        x += half;
        drawPicture(kind, x, y, side, 0, frame);
        x += half;
    }
    drawPicture("gun", x + 24, y, side, timer.time);
    drawPicture("gunner", x + 60, y, side, timer.time);
}

// The hulls turn one way and the turrets the other, so that each is seen at every angle.
function drawUnits(side, y) {
    let time = timer.time;
    let pose = POSES[(time / 2).floor() % POSES.length()];
    for (let turn in 0..7) {
        let angle = turn / 8 * math.tau;
        drawPicture("rifle", 24 + turn * 18, y, side, angle, frameOf(pose, time));
        drawPicture("rocket", 24 + turn * 18, y + 22, side, angle, frameOf(pose, time));
    }
    for (let index, kind in VEHICLES) {
        let x = 200 + index * 46;
        let frame = (time * 10).floor() % 2;
        drawPicture(kind, x, y + 8, side, time, frame);
        if (kind != "harvester") { drawPicture(kind + "Turret", x, y + 8, side, -time); }
    }
    for (let joins in 0..<16) {
        drawPicture("wall", 350 + joins % 8 * 34, y + (joins / 8).floor() * 30, side, 0, joins);
    }
}
