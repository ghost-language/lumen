// Where every picture is in the atlas. Another atlas needs other numbers here, and
// nothing else in the game changes.

import { Image } from "lumen:image";

const atlas = new Image("resources/atlas.png");

export const TILE = 8;

// How far it is from a picture of the first side to the same one of the second.
const OTHER_SIDE = [0, 96];

// Which direction each row of soldiers shows. 0 is right, and they go on clockwise in
// eighths of a turn, so these are right, down, left and up.
const DIRECTIONS = [0, 2, 4, 6];

// Buildings have two frames of being built, and then the one of the finished building.
export const FINISHED = 2;

// Single tiles, with all that can take turns. What is there more than once is seen more often.
const TILES = {
    sand: [[0, 0], [0, 0], [0, 0], [8, 0], [16, 0], [24, 0]],
    ore: [[32, 0], [40, 0], [48, 0]],
    rock: [[56, 0], [64, 0]],
    cliff: [[72, 0], [80, 0]],
    blast: [[0, 8], [8, 8], [16, 8], [24, 8]],
    bullet: [[32, 8]],
    rocket: [[40, 8]],
};

// Which frames a soldier goes through.
const SOLDIER = { idle: [0], walk: [1, 0, 2, 0], shoot: [3], fall: [4, 5] };

// Units and buildings: where the first frame is, how large it is, and how far it is from
// there to the next frame and to the next direction.
const PICTURES = {
    rifle: { at: [0, 16], size: [8, 8], frame: [8, 0], turn: [0, 8], poses: SOLDIER },
    rocket: { at: [48, 16], size: [8, 8], frame: [8, 0], turn: [0, 8], poses: SOLDIER },
    buggy: { at: [0, 48], size: [8, 8], frame: [0, 0], turn: [8, 0] },
    tank: { at: [32, 48], size: [8, 8], frame: [0, 0], turn: [8, 0] },
    harvester: { at: [64, 48], size: [8, 8], frame: [0, 0], turn: [8, 0] },

    yard: { at: [0, 56], size: [24, 24], frame: [24, 0] },
    power: { at: [72, 56], size: [16, 16], frame: [16, 0] },
    refinery: { at: [0, 80], size: [24, 16], frame: [24, 0] },
    barracks: { at: [72, 80], size: [16, 16], frame: [16, 0] },
    factory: { at: [0, 96], size: [24, 16], frame: [24, 0] },
    turret: { at: [96, 48], size: [8, 8], frame: [8, 0] },
};

export function drawTile(name, pick, x, y) {
    let spots = TILES[name];
    let [left, top] = spots[pick % spots.length()];
    atlas.clip(left, top, TILE).draw(x, y);
}

// Draws a unit or a building with its middle at `x` and `y`.
export function drawPicture(name, x, y, side = 0, facing = 0, frame = 0) {
    let picture = PICTURES[name];
    let corner = picture.at + picture.frame * frame + (picture.other ?? OTHER_SIDE) * side;
    if (picture.turn != null) {
        corner = corner + picture.turn * rowOf(facing, picture.directions ?? DIRECTIONS);
    }
    let [width, height] = picture.size;
    atlas.clip(corner[0], corner[1], width, height).draw(x - width / 2, y - height / 2);
}

// A sheet with four directions has none for the diagonals, which take the one before.
function rowOf(facing, directions) {
    let row = directions.indexOf(facing);
    return row >= 0 ? row : directions.indexOf(facing - 1);
}

// The frame of a pose at a time, such as the second step of a walk.
export function frameOf(name, pose, time) {
    let frames = PICTURES[name].poses?.[pose];
    if (frames == null) { return 0; }
    return frames[(time * 8).floor() % frames.length()];
}
