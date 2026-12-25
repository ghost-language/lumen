// Shows everything in art.gs, to check the numbers.

import "lumen:canvas";
import "lumen:timer";
import "lumen:window";
import { drawPicture, FINISHED, frameOf } from "./art";

const UNITS = ["rifle", "rocket", "buggy", "tank", "harvester"];
const BUILDINGS = ["yard", "power", "refinery", "barracks", "factory", "turret"];
const POSES = ["idle", "walk", "shoot", "fall"];

function load() {
    window.setTitle("Parade");
    window.setLogicalSize(384, 216);
    window.setPixelPerfect(true);
    window.setMode(1152, 648);
}

function draw() {
    canvas.clear(222, 184, 128);
    let pose = POSES[timer.time.floor() % POSES.length()];
    for (let side in 0..1) {
        for (let index, kind in UNITS) {
            for (let facing in 0..7) {
                let frame = frameOf(kind, pose, timer.time);
                drawPicture(kind, 20 + facing * 16, 20 + (index + side * 6) * 14, side, facing, frame);
            }
        }
        for (let index, kind in BUILDINGS) {
            let frame = timer.time.floor() % (FINISHED + 1);
            drawPicture(kind, 170 + index * 36, 40 + side * 90, side, 0, frame);
        }
    }
}
