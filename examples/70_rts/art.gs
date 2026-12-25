// Where every picture is in the atlas. Another atlas needs other numbers here, and
// nothing else in the game changes.

import "ghost:math";
import { Image } from "lumen:image";

const atlas = new Image("resources/atlas.png");

// How wide and high a cell of the map is.
export const TILE = 16;

// How far it is from a picture of the first side to the same one of the second.
const OTHER_SIDE = 720;

// Buildings have three frames of being built, and then the one of the finished building.
export const FINISHED = 3;

// `at` is where the first picture is, and `middle` the place in it that stands on the ground at
// the `x` and `y` of a unit. `frame` is how far it is to the next frame, `turn` how far to the
// next direction, and `turns` how many directions there are, beginning at the right and going
// on clockwise.
const PICTURES = {
    tank: { at: [0, 0], size: [36, 36], middle: [18, 22], frame: [0, 36], turn: [36, 0], turns: 32 },
    tankTurret: { at: [0, 72], size: [36, 36], middle: [18, 22], turn: [36, 0], turns: 32 },
    buggy: { at: [0, 108], size: [36, 36], middle: [18, 22], frame: [0, 36], turn: [36, 0], turns: 32 },
    buggyTurret: { at: [0, 180], size: [36, 36], middle: [18, 22], turn: [36, 0], turns: 32 },
    harvester: { at: [0, 216], size: [36, 36], middle: [18, 22], frame: [0, 36], turn: [36, 0], turns: 32 },
    gun: { at: [0, 288], size: [36, 36], middle: [18, 22], turn: [36, 0], turns: 32 },
    gunner: { at: [0, 660], size: [32, 60], middle: [16, 46], turn: [32, 0], turns: 32 },
    rifle: { at: [0, 324], size: [18, 18], middle: [9, 13], frame: [18, 0], turn: [0, 18], turns: 8 },
    rocket: { at: [198, 324], size: [18, 18], middle: [9, 13], frame: [18, 0], turn: [0, 18], turns: 8 },

    yard: { at: [396, 324], size: [72, 100], middle: [36, 67], frame: [72, 0] },
    power: { at: [684, 324], size: [56, 84], middle: [28, 59], frame: [56, 0] },
    barracks: { at: [908, 324], size: [56, 84], middle: [28, 59], frame: [56, 0] },
    refinery: { at: [0, 468], size: [88, 84], middle: [44, 59], frame: [88, 0] },
    factory: { at: [352, 468], size: [88, 84], middle: [44, 59], frame: [88, 0] },
    turret: { at: [704, 468], size: [36, 36], middle: [18, 22], frame: [36, 0] },
    tower: { at: [256, 596], size: [40, 60], middle: [20, 46], frame: [40, 0] },
    // Walls and sandbags have a frame for each way that others can be beside them.
    wall: { at: [0, 552], size: [32, 44], middle: [16, 30], frame: [32, 0] },
    sandbags: { at: [512, 552], size: [32, 44], middle: [16, 30], frame: [32, 0] },
    // Four frames of opening across, and four of opening up and down.
    gate: { at: [0, 596], size: [32, 44], middle: [16, 30], frame: [32, 0] },
    // What slides up in a door: a wide one for vehicles, and a narrow one for soldiers.
    shutter: { at: [860, 468], size: [30, 17], middle: [15, 17], frame: [32, 0] },

    ore: { at: [896, 1440], size: [20, 20], middle: [10, 13], frame: [20, 0] },
    scorch: { at: [960, 1440], size: [32, 24], middle: [16, 12], frame: [32, 0] },
    fire: { at: [0, 1440], size: [40, 40], middle: [20, 28], frame: [40, 0] },
    smoke: { at: [320, 1440], size: [12, 12], middle: [6, 8], frame: [12, 0] },
    dust: { at: [320, 1452], size: [12, 12], middle: [6, 8], frame: [12, 0] },
    flash: { at: [320, 1464], size: [12, 12], middle: [6, 6], frame: [12, 0] },
    missile: { at: [384, 1440], size: [16, 16], middle: [8, 8], turn: [16, 0], turns: 32 },
    shell: { at: [384, 1456], size: [16, 16], middle: [8, 8], turn: [16, 0], turns: 32 },
    bullet: { at: [384, 1472], size: [16, 16], middle: [8, 8], turn: [16, 0], turns: 32 },
};

// The frames that a soldier goes through, and how many of them there are in a second.
const POSES = {
    idle: { frames: [0, 0, 0, 1], speed: 2 },
    walk: { frames: [2, 3, 4, 5], speed: 9 },
    shoot: { frames: [6, 7], speed: 8 },
    fall: { frames: [8, 9, 10], speed: 8 },
};

// The pictures on the buttons, in this order.
const ICONS = [
    "power", "refinery", "barracks", "factory", "turret", "sandbags", "wall", "gate", "tower",
    "rifle", "rocket", "buggy", "tank", "harvester",
];

// Draws a picture so that its middle is at `x` and `y`. The angle is in radians: 0 is right,
// and a quarter of a turn further is down.
export function drawPicture(name, x, y, side = 0, angle = 0, frame = 0) {
    let { at, size, middle, frame: next, turn, turns } = PICTURES[name];
    let [left, top] = at;
    if (frame > 0) {
        left += next[0] * frame;
        top += next[1] * frame;
    }
    if (turns != null) {
        let row = (angle / math.tau * turns).round() % turns;
        if (row < 0) { row += turns; }
        left += turn[0] * row;
        top += turn[1] * row;
    }
    let picture = atlas.clip(left, top + side * OTHER_SIDE, size[0], size[1]);
    picture.draw(x.round() - middle[0], y.round() - middle[1]);
}

export function drawIcon(kind, x, y) { atlas.clip(ICONS.indexOf(kind) * 37, 1488, 37, 37).draw(x, y); }

// The frame of a pose at a time. One that doesn't repeat stays at its last.
export function frameOf(pose, time, repeats = true) {
    let { frames, speed } = POSES[pose];
    let step = (time * speed).floor();
    return frames[repeats ? step % frames.length() : math.min(step, frames.length() - 1)];
}
