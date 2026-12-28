// Two armies of sixty that meet in the middle of the map of `examples/70_rts`, with the code and the
// pictures of that game. `cargo bench -p lumen` runs it in that folder.
import "ghost:random";
import "lumen:canvas";
import "lumen:window";
import { camera } from "../../examples/70_rts/camera";
import { effects } from "../../examples/70_rts/effects";
import { ground } from "../../examples/70_rts/ground";
import { Side } from "../../examples/70_rts/side";
import { paths } from "../../examples/70_rts/unit";
import { world } from "../../examples/70_rts/world";

const SOLDIERS = ["rifle", "rifle", "rocket"];

let sides = [];

function load() {
    random.seed(7);
    window.setLogicalSize(640, 360);
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    let row = (world.rows / 2).floor();
    let middle = (world.columns / 2).floor();
    for (let index, side in sides) {
        side.enemy = sides[1 - index];
        let [base] = world.startOf(["blue", "red"][index]);
        side.addBuilding("yard", base).finish();
        let near = world.cell(middle + [-10, 10][index], row);
        for (let i in 0..<15) {
            // A tank needs more room, so it chooses first.
            let isRoom = (it) => world.canPark(it, { isSoldier: false });
            side.addUnit("tank", world.freeCells(near, 200).find(isRoom));
            for (let kind in SOLDIERS) { side.addUnit(kind, world.freeCells(near, 1)[0]); }
        }
    }
    for (let side in sides) {
        for (let unit in side.units) { unit.moveTo(side.enemy.units[0].cell, true); }
    }
    let [x, y] = world.middle(world.cell(middle, row));
    camera.lookAt(x, y);
}

function update(dt) {
    paths.left = 2;
    camera.update(dt);
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    ground.update();
    for (let side in sides) { side.bury(); }
}

function draw() {
    camera.begin();
    world.map.drawSorted(things());
    camera.end();
}

function things() {
    let all = [{ y: -1, draw: drawGround }, { y: world.height * 2, draw: () => effects.drawHigh() }];
    for (let side in sides) {
        for (let it in side.buildings.concat(side.units)) {
            if (camera.shows(it.x, it.y, 90)) { all.push({ y: it.front, draw: () => it.draw() }); }
        }
    }

    return all;
}

function drawGround() {
    ground.draw();
    effects.drawLow();
}
