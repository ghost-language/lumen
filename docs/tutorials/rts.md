# Make a real-time strategy game

Build a base, mine ore, raise an army, and flatten whoever lives on the other side of the map. This tutorial makes a
small game in the manner of *Command & Conquer*, from an empty folder to a program that you can hand to a friend.

![The finished game](rts/finished.png)

You will write:

- a map that is a text file, and a camera that moves over it
- soldiers and vehicles that you select with a box and send with a click, and that find their way
- a sidebar with construction, power, money and production
- harvesters that work on their own
- weapons, armor, turrets and explosions
- the black shroud over what nobody has seen, and a radar
- an opponent that builds a base and attacks, by the same rules as you

It comes to about 2,000 lines of Ghost. Every chapter ends with something that runs. You should know the basics of the
language: if you don't, read [Your first game](../guides/first-game.md) and Ghost's
[tour](https://github.com/ghost-language/ghost/blob/HEAD/docs/tour.md) first.

| | |
| --- | --- |
| [1. The pictures](#1-the-pictures) | [7. Ore](#7-ore) |
| [2. The ground and the camera](#2-the-ground-and-the-camera) | [8. Shooting](#8-shooting) |
| [3. Soldiers](#3-soldiers) | [9. The shroud and the radar](#9-the-shroud-and-the-radar) |
| [4. Finding the way](#4-finding-the-way) | [10. The other side](#10-the-other-side) |
| [5. Buildings](#5-buildings) | [11. Winning and losing](#11-winning-and-losing) |
| [6. The sidebar](#6-the-sidebar) | [12. Hand it to somebody](#12-hand-it-to-somebody) |

### How to follow along

Make a folder called `rts`, and copy the folder
[`resources`](https://github.com/ghost-language/lumen/tree/HEAD/examples/70_rts/resources) of the finished game into it.
It has a map, five sounds, and pictures to begin with. Everything else you write yourself.

Above each piece of code is the file it belongs to, and where in it:

- **is new**: make the file.
- **with the imports**: put it beside the other imports. If there is a line for that module already, this one takes its
  place.
- **below the imports**: put it right after them.
- **at the top of**, **at the end of**: put it inside of that class, before or after everything else.
- **in place of**: this replaces the function or method of that name, with the comment above it.

If you lose your place, the finished game is in
[`examples/70_rts`](https://github.com/ghost-language/lumen/tree/HEAD/examples/70_rts).

## 1. The pictures

The game is made for the [RTS Micro Asset](https://iknowkingrabbit.itch.io/rts-micro-asset) by Aleksandr Makarov, who is
IKnowKingRabbit on itch.io. It is a pack of pixel art on a grid of 8 by 8: soldiers and vehicles, the buildings of each
faction with the stages of their construction, and ground of sand and swamp.

Download it there, and **read the license on the page**. You can use the pictures in your game, but you can't pass on
the pack itself. That is why it isn't in Lumen's repository, and why it shouldn't be in a public one of yours: add
`resources/atlas.png` to your `.gitignore` once it is the real one. Name the artist in your credits.

The `resources/atlas.png` that you copied is a stand-in on the same grid, drawn for this tutorial. All pictures that you
see here are made with it. You can follow the whole tutorial with it and change to the pack at any time, because only
one file of the game knows where the pictures are.

### A tool to look at it

An atlas is one picture with all the others in it. To draw the tank, the game has to know where in the atlas the tank
is, in pixels. Nobody wants to count those, so the first program is a tool that does.

**`viewer.gs`** is new:

```ghost
// Shows the atlas with a grid over it. Draw a box around a picture, and where it is gets copied.
// Turn the wheel to zoom, and use the arrow keys to move.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:mouse";
import "lumen:system";
import "lumen:window";
import { Image } from "lumen:image";

const CELL = 8;

let atlas = new Image("resources/atlas.png");
let zoom = 4;
let left = 20;
let top = 50;
let start = [0, 0];

function load() {
    window.setTitle("Atlas");
    window.setMode(1152, 648);
    window.setResizable(true);
}

// The cell of the grid under the mouse, as a column and a row.
function cellUnderMouse() {
    return [((mouse.x - left) / zoom / CELL).floor(), ((mouse.y - top) / zoom / CELL).floor()];
}

function update(dt) {
    let step = 600 * dt;
    if (keyboard.isDown("Left")) { left += step; }
    if (keyboard.isDown("Right")) { left -= step; }
    if (keyboard.isDown("Up")) { top += step; }
    if (keyboard.isDown("Down")) { top -= step; }
    if (!mouse.isButtonDown("left")) { start = cellUnderMouse(); }
}

// The box from where the button went down to where the mouse is, in pixels of the atlas.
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

function draw() {
    canvas.clear(70, 74, 84);
    canvas.push();
    canvas.translate(left, top);
    canvas.scale(zoom);
    atlas.draw(0, 0);

    let [width, height] = atlas.getDimensions();
    canvas.setLineWidth(1 / zoom);
    canvas.setColor(0, 0, 0, 0.25);
    for (let x in 0..width / CELL) { canvas.line(x * CELL, 0, x * CELL, height); }
    for (let y in 0..height / CELL) { canvas.line(0, y * CELL, width, y * CELL); }
    canvas.setColor(color.white);
    canvas.rectangle(...box());
    canvas.pop();

    canvas.setColor(0, 0, 0, 0.7);
    canvas.filledRectangle(0, 0, window.width, 30);
    canvas.setColor(color.white);
    canvas.print(describe(), 12, 5);
}
```

A file with another name than `main.gs` can be run by naming it:

```bash
lumen viewer.gs
```

![The atlas in the viewer](rts/viewer.png)

Draw a box around the tank. The line at the top says where it is, and the same text is on the clipboard now, ready to be
pasted.

### Where everything is

Now the one file that knows the atlas. It has a table, and three functions that use it.

**`art.gs`** is new:

```ghost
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
```

Frames of an animation are always the same distance from each other, so a picture needs only its first frame and that
distance. The sum in `drawPicture` works on whole lists: `[0, 16] + [8, 0] * 2` is `[16, 16]`, which is two frames to
the right.

`clip()` cuts a part out of the atlas. It costs nothing, as Lumen keeps every part that it has cut out before.

### Check it

A parade shows every picture at once, in every direction and for both sides. If something is cut off or in the wrong
place, you see it here and not in the middle of a battle.

**`parade.gs`** is new:

```ghost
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
```

![Every picture, for both sides](rts/parade.png)

### Changing to the pack

Do this now or whenever you like. Leave `lumen --watch parade.gs` running while you do, so that each number shows as
soon as you save it.

1. The pack has an atlas with all of its elements. Copy it over `resources/atlas.png`, and look at it with the viewer.
2. Go through `PICTURES` from the top. Draw a box around the first frame of a picture in the viewer, and paste that over
   its `at` and `size`.
3. `frame` is how far it is to the next frame, and `turn` how far to the next direction. If the frames of a soldier are
   below each other and the directions beside each other, it is `frame: [0, 8], turn: [8, 0]`.
4. `SOLDIER` says which frames belong to which pose, counted from 0.
5. `OTHER_SIDE` is how far it is from one faction to the next. Where that differs for one picture, give that one an
   `other: [x, y]`.
6. `DIRECTIONS` says which way each step of `turn` looks. Where that differs for a vehicle, give it its own, such as
   `directions: [0, 1, 2, 3, 4, 5, 6, 7]` for one that was drawn in eight directions.
7. `FINISHED` is how many frames of construction there are before the finished building.
8. `TILES` last. For what the pack doesn't have, keep the stand-in in a second file and load that beside the first.

Pictures don't have to be as large as the ones here. A tank of 12 by 12 is drawn around the same middle, and everything
works as before.

## 2. The ground and the camera

### A map is a text file

Open `resources/level.txt`. Each character is a **cell** of 8 by 8 pixels: `.` is sand, `#` is rock, `o` is ore, and `1`
and `2` are where the two sides begin. This is its lower left corner:

```
#.............oooooo...........#....
#.............ooooo.................
#..............ooooo................
#...............oooo...........#....
#....1............oo..........##..oo
#..........................#####..oo
#..........................######...
```

It is 64 cells wide and 48 high, and you can change it in any editor.

The class `World` holds all that is known about the cells. **A cell is one number.** 0 is the top left, 1 is right of
it, and each row goes on where the last one ended. That may look odd at first, but it pays off everywhere: a list has
one entry for each cell, a unit is in one cell, and a path is a list of numbers.

**`world.gs`** is new:

```ghost
// The ground, what stands on it, and what the player has seen of it.
//
// A cell is one number: 0 is the top left, 1 is right of it, and each row goes on where the
// last one ended. All that is known about the cells is in lists with one entry for each.

import "ghost:math";
import "lumen:filesystem";
import { drawTile, TILE } from "./art";

const ORE_IN_A_CELL = 300;

class World {
    columns = 0;
    rows = 0;
    ground = [];
    ore = [];
    units = [];
    buildings = [];
    seen = [];
    starts = [];

    load(path) {
        let lines = filesystem.readAsset(path).trim().split("\n").map((it) => it.trim());
        this.columns = lines[0].length();
        this.rows = lines.length();
        this.ground = lines.join("").split("");
        this.ore = this.ground.map((it) => it == "o" ? ORE_IN_A_CELL : 0);
        this.units = this.ground.map((it) => null);
        this.buildings = this.ground.map((it) => null);
        this.seen = this.ground.map((it) => false);
        this.starts = ["1", "2"].map((it) => this.ground.indexOf(it));
    }

    get width() { return this.columns * TILE; }
    get height() { return this.rows * TILE; }

    cell(column, row) { return row * this.columns + column; }
    column(cell) { return cell % this.columns; }
    row(cell) { return (cell / this.columns).floor(); }

    has(column, row) {
        return column >= 0 and row >= 0 and column < this.columns and row < this.rows;
    }

    // The cell at a place in the world, or `null` outside of it.
    cellAt(x, y) {
        let column = (x / TILE).floor();
        let row = (y / TILE).floor();
        return this.has(column, row) ? this.cell(column, row) : null;
    }

    middle(cell) {
        return [(this.column(cell) + 0.5) * TILE, (this.row(cell) + 0.5) * TILE];
    }

    draw(camera) {
        camera.eachCell((cell, x, y) => {
            // Always the same for a cell, and with no pattern that anybody would notice.
            let pick = (cell * cell * 31 + cell * 17) % 101;
            if (this.ground[cell] == "#") {
                let below = cell + this.columns;
                let isEdge = below < this.ground.length() and this.ground[below] != "#";
                drawTile(isEdge ? "cliff" : "rock", pick, x, y);
            } else {
                drawTile("sand", pick, x, y);
            }
            if (this.ore[cell] > 0) {
                drawTile("ore", math.min(2, (this.ore[cell] / 101).floor()), x, y);
            }
        });
    }
}

export const world = new World();
```

`units`, `buildings` and `seen` are empty for now. Later they say who is on a cell, what is built there, and whether the
player has seen it.

Rock with something else below it is drawn as a cliff. That one rule makes a flat map look as if it had height.

The last line makes the only `World` there is. Each file that says `import { world } from "./world";` gets that same
one.

### The camera

The world is 512 pixels wide, and the screen shows 320 of them. The camera knows which.

**`camera.gs`** is new:

```ghost
// Which part of the world is on the screen.

import "ghost:math";
import "lumen:canvas";
import "lumen:keyboard";
import "lumen:mouse";
import "lumen:window";
import { TILE } from "./art";
import { world } from "./world";

// How much of the screen shows the world. The rest is the sidebar.
export const VIEW = { width: 320, height: 216 };

const SPEED = 200;
const EDGE = 3;

class Camera {
    x = 0;
    y = 0;

    // Whether the mouse was ever here. Before that it is at 0, 0, which is an edge.
    hasMouse = false;

    update(dt) {
        let isAtEdge = (it) => this.hasMouse and window.focused and it;
        let across = 0;
        let down = 0;
        if (keyboard.isDown("Left") or isAtEdge(mouse.x < EDGE)) { across -= 1; }
        if (keyboard.isDown("Right") or isAtEdge(mouse.x >= window.width - EDGE)) { across += 1; }
        if (keyboard.isDown("Up") or isAtEdge(mouse.y < EDGE)) { down -= 1; }
        if (keyboard.isDown("Down") or isAtEdge(mouse.y >= window.height - EDGE)) { down += 1; }
        this.moveTo(this.x + across * SPEED * dt, this.y + down * SPEED * dt);
    }

    // Moves the top left corner, but never past the end of the world.
    moveTo(x, y) {
        this.x = math.clamp(x, 0, world.width - VIEW.width);
        this.y = math.clamp(y, 0, world.height - VIEW.height);
    }

    lookAt(x, y) { this.moveTo(x - VIEW.width / 2, y - VIEW.height / 2); }

    // What is in the world at a place on the screen.
    toWorld(x, y) { return [x + this.x, y + this.y]; }

    shows(x, y) {
        let isAcross = x >= this.x and x <= this.x + VIEW.width;
        return isAcross and y >= this.y and y <= this.y + VIEW.height;
    }

    // Between these two, everything is drawn in the world. Whole pixels keep the tiles from
    // having gaps between them.
    begin() {
        canvas.push();
        canvas.translate(-this.x.round(), -this.y.round());
    }

    end() { canvas.pop(); }

    // Calls a function for every cell that is on the screen, with where its corner is.
    eachCell(act) {
        let left = (this.x / TILE).floor();
        let top = (this.y / TILE).floor();
        let right = math.min(world.columns - 1, ((this.x + VIEW.width) / TILE).floor());
        let bottom = math.min(world.rows - 1, ((this.y + VIEW.height) / TILE).floor());
        for (let row in top..bottom) {
            for (let column in left..right) {
                act(world.cell(column, row), column * TILE, row * TILE);
            }
        }
    }
}

export const camera = new Camera();
```

### The game itself

**`main.gs`** is new:

```ghost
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
    camera.lookAt(...world.middle(world.starts[0]));
}

function update(dt) {
    camera.update(dt);
}

function draw() {
    camera.begin();
    world.draw(camera);
    camera.end();
}

function mousemoved(x, y, byX, byY) { camera.hasMouse = true; }

function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
}
```

`setLogicalSize` gives the game a space of 384 by 216, however large the window is. That is a fifth of a screen of 1920
by 1080, so every pixel of the art becomes a square of 5 by 5 there. `setPixelPerfect` allows only whole numbers like
that one.

```bash
lumen --watch .
```

![The map](rts/2.png)

Move around with the arrow keys or the edges of the window. `--watch` keeps the game running while you write, and gives
it each file as you save it. What `begin()` sets up is only done at the start, so begin the program again after each
chapter.

**Try it:** draw your initials in rock into `level.txt`. Keep every line equally long.

## 3. Soldiers

### What everything costs and can do

A strategy game is mostly a table of numbers. All of them go in one file, so that you can balance the game without
looking for anything. The later chapters need more of it than this one, but it is less work to write it once.

**`data.gs`** is new:

```ghost
// What everything costs, needs and can do. To change the balance, change this file.

// `versus` is how much of the damage gets through to each sort of armor.
const RIFLE = {
    range: 4, damage: 6, reload: 0.6, shot: "bullet", speed: 170,
    versus: { soldier: 1, vehicle: 0.3, building: 0.3 },
};
const ROCKET = {
    range: 5.5, damage: 24, reload: 1.8, shot: "rocket", speed: 90,
    versus: { soldier: 0.3, vehicle: 1, building: 0.8 },
};
const MACHINE_GUN = {
    range: 4, damage: 7, reload: 0.35, shot: "bullet", speed: 190,
    versus: { soldier: 1, vehicle: 0.4, building: 0.25 },
};
const CANNON = {
    range: 5, damage: 28, reload: 1.5, shot: "bullet", speed: 150,
    versus: { soldier: 0.4, vehicle: 1, building: 1 },
};

// `power` is what a building makes, or takes if it is below zero. `size`, `sight` and
// `range` are in cells.
export const BUILDINGS = {
    yard: {
        name: "Construction Yard", size: [3, 3], cost: 0, health: 1200, power: 20, sight: 7,
    },
    power: {
        name: "Power Plant", size: [2, 2], cost: 300, health: 400, power: 100, sight: 4,
        needs: ["yard"],
    },
    refinery: {
        name: "Refinery", size: [3, 2], cost: 1200, health: 700, power: -40, sight: 5,
        needs: ["yard", "power"],
    },
    barracks: {
        name: "Barracks", size: [2, 2], cost: 300, health: 500, power: -20, sight: 5,
        needs: ["yard", "power"],
    },
    factory: {
        name: "War Factory", size: [3, 2], cost: 1000, health: 800, power: -40, sight: 5,
        needs: ["yard", "refinery"],
    },
    turret: {
        name: "Gun Turret", size: [1, 1], cost: 400, health: 400, power: -20, sight: 7,
        needs: ["yard", "barracks"], weapon: CANNON,
    },
};

// `speed` is in pixels a second, and `needs` is the building that a unit comes out of.
export const UNITS = {
    rifle: {
        name: "Rifleman", needs: ["barracks"], cost: 100, health: 50, speed: 14, sight: 5,
        armor: "soldier", weapon: RIFLE,
    },
    rocket: {
        name: "Rocket Soldier", needs: ["barracks"], cost: 250, health: 45, speed: 12, sight: 6,
        armor: "soldier", weapon: ROCKET,
    },
    buggy: {
        name: "Buggy", needs: ["factory"], cost: 400, health: 120, speed: 34, sight: 7,
        armor: "vehicle", weapon: MACHINE_GUN,
    },
    tank: {
        name: "Tank", needs: ["factory"], cost: 700, health: 300, speed: 20, sight: 6,
        armor: "vehicle", weapon: CANNON,
    },
    harvester: {
        name: "Harvester", needs: ["factory"], cost: 900, health: 400, speed: 20, sight: 4,
        armor: "vehicle",
    },
};

export function dataOf(kind) { return BUILDINGS[kind] ?? UNITS[kind]; }

// How many credits of work are done in a second.
export const BUILD_SPEED = 80;
```

Look at `versus`. A rocket does its full damage to a tank and less than a third to a soldier, so rocket soldiers beat
tanks, tanks beat buildings, and riflemen beat rocket soldiers. Those few numbers are the reason to build more than one
kind of unit.

### A thing, and a unit

Units and buildings have much in common: they belong to a side, they have health, and later both can shoot. That goes
into a class of its own.

**`thing.gs`** is new:

```ghost
// What units and buildings have in common: they belong to a side, can be hurt, and may
// have a weapon.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";

export class Thing {
    x = 0;
    y = 0;
    health = 0;
    isDead = false;

    constructor(readonly side, readonly kind, readonly data) {
        this.health = data.health;
    }

    get share() { return this.health / this.data.health; }

    drawHealth(width, top) {
        let left = this.x - width / 2;
        canvas.setColor(color.black);
        canvas.filledRectangle(left - 1, top - 1, width + 2, 3);
        canvas.setColor(this.share > 0.5 ? color.green : this.share > 0.25 ? color.yellow : color.red);
        canvas.filledRectangle(left, top, math.max(1, width * this.share), 1);
        canvas.setColor(color.white);
    }
}
```

**`unit.gs`** is new:

```ghost
// Soldiers and vehicles: how they get around, and what they do on their own.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { drawPicture, frameOf, TILE } from "./art";
import { UNITS } from "./data";
import { Thing } from "./thing";
import { world } from "./world";

export class Unit extends Thing {
    isBuilding = false;
    cell;
    facing = 2;
    private time = 0;
    private pose = "idle";

    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        world.units[cell] = this;
        side.sees(cell, this.data.sight);
    }

    nearestCell(cell) { return this.cell; }

    update(dt) { this.time += dt; }

    draw() {
        let frame = frameOf(this.kind, this.pose, this.time);
        drawPicture(this.kind, this.x, this.y, this.side.index, this.facing, frame);
    }

    drawSelection() {
        canvas.setColor(color.white);
        canvas.rectangle(this.x - 5, this.y - 5, 10, 10);
        this.drawHealth(TILE, this.y - 8);
    }
}
```

Each unit writes itself into `world.units` at its cell. **There is never more than one unit on a cell.** Everything that
follows rests on that rule. `nearestCell` will make sense once there are buildings, which have more cells than one.

### Two sides

**`side.gs`** is new:

```ghost
// One of the two sides: its money, its power, what it has and what it is making. The player
// and the computer have one each, and the rules are the same for both.

import { Unit } from "./unit";

export class Side {
    units = [];
    enemy = null;

    constructor(readonly index, readonly isPlayer) {}

    // Chapter 9 lets the player see something here.
    sees(cell, sight) {}

    addUnit(kind, cell) {
        let unit = new Unit(this, kind, cell);
        this.units.push(unit);
        return unit;
    }

    update(dt) {
        for (let unit in this.units) { unit.update(dt); }
    }
}
```

### Selecting

A click selects one unit, a box all that are in it, and a double click every unit of that kind on the screen. Ctrl with
a number remembers a group.

**`pointer.gs`** is new:

```ghost
// What the mouse does in the world: selecting, giving orders, and placing buildings.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:mouse";
import { TILE } from "./art";
import { camera, VIEW } from "./camera";

export class Pointer {
    selected = [];
    private groups = {};

    // Where in the world the button went down, while a box is drawn.
    private start = null;

    constructor(private side) {}

    pressed(x, y, button, clicks) {
        if (button != "left") { return; }
        if (clicks == 2) { this.selectAlike(x, y); } else { this.start = [x, y]; }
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

    // This is drawn in the world.
    draw() {
        for (let unit in this.selected) { unit.drawSelection(); }
        if (this.start != null) {
            canvas.setColor(color.white);
            canvas.rectangle(...this.box());
        }
    }
}
```

`start` is a place in the world and not on the screen, so a box stays where it began when the camera moves.

### Put them on the map

**`main.gs`**, with the imports:

```ghost
import { Pointer } from "./pointer";
import { Side } from "./side";
```

**`main.gs`**, below the imports:

```ghost
let sides = [];
let pointer;
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/level.txt");
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let step in 0..<5) { sides[0].addUnit("rifle", world.starts[0] + step * 2); }
    sides[0].addUnit("tank", world.starts[0] + world.columns * 3);
    pointer = new Pointer(sides[0]);
    camera.lookAt(...world.middle(world.starts[0]));
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    camera.update(dt);
    for (let side in sides) { side.update(dt); }
}
```

**`main.gs`**, in place of `draw`:

```ghost
function draw() {
    camera.begin();
    world.draw(camera);
    for (let side in sides) {
        for (let unit in side.units) { unit.draw(); }
    }
    pointer.draw();
    camera.end();
}
```

**`main.gs`**, in place of `keypressed`:

```ghost
function mousepressed(x, y, button, clicks) {
    if (x < VIEW.width) { pointer.pressed(...camera.toWorld(x, y), button, clicks); }
}

function mousereleased(x, y, button) { pointer.released(button); }

function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

![Five riflemen and a tank, selected with a box](rts/3.png)

## 4. Finding the way

Three things have to happen for a unit to get somewhere: it needs a path around the rocks, it has to walk along it, and
it must not walk into anybody.

### What the map knows about getting around

**`world.gs`**, below the imports:

```ghost
// The eight ways out of a cell: right, and on clockwise. A unit's `facing` is one of these.
export const WAYS = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];
```

**`world.gs`**, at the end of `World`:

```ghost
    // How many steps it is from one cell to another, if nothing is in the way.
    steps(a, b) {
        let across = (this.column(a) - this.column(b)).abs();
        let down = (this.row(a) - this.row(b)).abs();
        return math.max(across, down);
    }

    // Whether something could drive there: no rock, and no building.
    isOpen(cell) { return this.ground[cell] != "#" and this.buildings[cell] == null; }

    isFree(cell) { return this.isOpen(cell) and this.units[cell] == null; }

    // The nearest cells to one that are free, going around whatever is in the way.
    freeCells(start, count) {
        let found = [];
        let queue = [start];
        let known = {};
        known[start] = true;
        let next = 0;
        while (next < queue.length() and found.length() < count) {
            let cell = queue[next];
            next++;
            if (this.isFree(cell)) { found.push(cell); }
            for (let [across, down] in WAYS) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let beside = this.cell(column, row);
                if (this.has(column, row) and !known.has(beside) and this.ground[beside] != "#") {
                    known[beside] = true;
                    queue.push(beside);
                }
            }
        }
        return found;
    }
```

`freeCells` spreads out from a cell like spilled water, and collects what is free. It is used for everything that has to
go *near* some place: twenty soldiers that are sent to one spot, a tank that rolls out of the factory, a harvester that
comes with its refinery.

### The path

The classic way to find a path is called **A\***. It keeps a pile of cells to look at. Each time it takes the most
promising one, which is that with the shortest way so far *plus* a guess of how far it still is. Its neighbors go on the
pile, and so on until the goal comes up.

Taking the best out of a pile has to be quick. A *heap* is a list that is only sorted as much as it needs to be for
that.

**`path.gs`** is new:

```ghost
// The way from one cell to another: A*, which looks at the most promising cell first.

import "ghost:math";
import { WAYS, world } from "./world";

const DIAGONAL = 1.4;

// After looking at this many cells it gives up. The longest way on this map takes 700.
const ENOUGH = 800;

// The cells that are still to be looked at. The one with the lowest score is always first:
// the two below entry `n` are at `2n + 1` and `2n + 2`, and neither is lower than it.
class Heap {
    private cells = [];
    private scores = [];

    isEmpty() { return this.cells.isEmpty(); }

    push(cell, score) {
        let { cells, scores } = this;
        let at = cells.length();
        cells.push(cell);
        scores.push(score);
        while (at > 0) {
            let above = ((at - 1) / 2).floor();
            if (scores[above] <= score) { break; }
            cells[at] = cells[above];
            scores[at] = scores[above];
            at = above;
        }
        cells[at] = cell;
        scores[at] = score;
    }

    pop() {
        let { cells, scores } = this;
        let first = cells[0];
        let cell = cells.pop();
        let score = scores.pop();
        let count = cells.length();
        if (count == 0) { return first; }
        let at = 0;
        while (at * 2 + 1 < count) {
            let below = at * 2 + 1;
            if (below + 1 < count and scores[below + 1] < scores[below]) { below++; }
            if (scores[below] >= score) { break; }
            cells[at] = cells[below];
            scores[at] = scores[below];
            at = below;
        }
        cells[at] = cell;
        scores[at] = score;
        return first;
    }
}

// How long the way would be with nothing on it. It is never more than the real one.
function guess(cell, goal) {
    let across = (world.column(cell) - world.column(goal)).abs();
    let down = (world.row(cell) - world.row(goal)).abs();
    return math.max(across, down) + (DIAGONAL - 1) * math.min(across, down);
}

// The cells to go through, with the next one last, so that `pop()` takes it. If there is no
// way, it leads as near as possible. With `avoidsUnits` it goes around everybody.
export function findPath(start, goal, avoidsUnits = false) {
    let costs = {};
    let before = {};
    let isDone = {};
    let looked = 0;
    let open = new Heap();
    let nearest = start;
    let least = guess(start, goal);
    costs[start] = 0;
    open.push(start, least);

    while (!open.isEmpty() and looked < ENOUGH) {
        let cell = open.pop();
        if (cell == goal) {
            nearest = goal;
            break;
        }
        if (isDone.has(cell)) { continue; }
        isDone[cell] = true;
        looked++;

        let left = guess(cell, goal);
        if (left < least) {
            nearest = cell;
            least = left;
        }

        for (let [across, down] in WAYS) {
            let column = world.column(cell) + across;
            let row = world.row(cell) + down;
            if (!world.has(column, row)) { continue; }
            let beside = world.cell(column, row);
            if (beside != goal) {
                if (!world.isOpen(beside)) { continue; }
                if (avoidsUnits and world.units[beside] != null) { continue; }
            }
            let isDiagonal = across != 0 and down != 0;
            // Nobody squeezes through between two corners.
            if (isDiagonal and !(world.isOpen(cell + across) and world.isOpen(beside - across))) { continue; }
            let cost = costs[cell] + (isDiagonal ? DIAGONAL : 1);
            if (cost < (costs[beside] ?? math.infinity)) {
                costs[beside] = cost;
                before[beside] = cell;
                open.push(beside, cost + guess(beside, goal));
            }
        }
    }

    let path = [];
    let cell = nearest;
    while (cell != start) {
        path.push(cell);
        cell = before[cell];
    }
    // The goal may be a rock or a building. Then the way ends beside it.
    if (!path.isEmpty() and !world.isOpen(path[0])) { path.removeAt(0); }
    return path;
}
```

Two details matter for how the game feels:

- **An impossible order still does something.** If somebody clicks into the middle of a mountain, the path leads to the
  nearest cell that can be reached. `ENOUGH` is for that case: without it, the search would look at every cell of the
  map before it found out that there is no way.
- **The goal itself may be blocked.** "Go to the refinery" means going up to it, so buildings need no special treatment
  later.

### Walking it

Here the rule of one unit on a cell pays off. A unit that sets out for the next cell takes that cell *at once*, long
before it gets there. No two units ever head for the same one, so nobody has to be pushed apart.

**`unit.gs`**, with the imports:

```ghost
import { findPath } from "./path";
import { WAYS, world } from "./world";
```

**`unit.gs`**, below the imports:

```ghost
// How many paths may still be looked for in this frame. Of thirty tanks that are sent off
// together, the last leaves ten frames after the first, and nobody notices.
export const paths = { left: 0 };
```

**`unit.gs`**, at the top of `Unit`:

```ghost
    // Where it is going, or `null`, and the cells on the way there with the next one last.
    goal = null;
    private path = null;

    private wait = 0;
    private tries = 0;
```

**`unit.gs`**, in place of `update` in `Unit`:

```ghost
    moveTo(goal) {
        this.goal = goal;
        this.path = null;
        this.tries = 0;
        this.wait = 0;
    }

    update(dt) {
        this.time += dt;
        this.wait -= dt;
        if (this.isBetweenCells(dt)) { return; }
        this.pose = "idle";
        if (this.wait > 0) { return; }
        if (this.goal != null) { this.advance(); } else { this.idle(dt); }
    }

    // What it does with nothing else to do. Harvesters have something.
    idle(dt) {}

    // Goes on to the middle of its cell, and answers whether it is not there yet.
    private isBetweenCells(dt) {
        let [x, y] = world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.data.speed * dt;
        if (distance <= step) {
            this.x = x;
            this.y = y;
            return false;
        }
        this.x += (x - this.x) / distance * step;
        this.y += (y - this.y) / distance * step;
        return true;
    }

    // Takes the next cell on the way, if nobody is on it.
    private advance() {
        if (this.path == null) {
            if (paths.left <= 0) { return; }
            paths.left--;
            this.path = findPath(this.cell, this.goal, this.tries > 0);
        }
        if (this.path.isEmpty()) {
            this.arrive();
            return;
        }

        let next = this.path.last();
        let other = world.units[next];
        if (!world.isOpen(next)) {
            // Somebody built something there, so it needs another path.
            this.path = null;
        } else if (other != null) {
            this.waitFor(other);
        } else {
            this.path.pop();
            this.tries = 0;
            this.enter(next);
        }
    }

    private enter(next) {
        let across = world.column(next) - world.column(this.cell);
        let down = world.row(next) - world.row(this.cell);
        this.facing = WAYS.indexOf([across, down]);
        this.pose = "walk";
        world.units[this.cell] = null;
        world.units[next] = this;
        this.cell = next;
        this.side.sees(next, this.data.sight);
    }

    private arrive() {
        this.goal = null;
        this.path = null;
        this.wait = 0.5;
    }

    // Somebody is in the way. First they are asked to move, then a way around them is looked
    // for, and after some tries this is near enough.
    private waitFor(other) {
        if (other.side == this.side) { other.makeWay(); }
        this.tries++;
        if (this.tries > 6 or (this.tries > 1 and this.path.length() == 1)) {
            this.arrive();
            return;
        }
        this.path = null;
        this.wait = 0.25;
    }

    makeWay() {
        if (this.goal != null) { return; }
        let cells = world.freeCells(this.cell, 1);
        if (!cells.isEmpty()) { this.moveTo(cells[0]); }
    }
```

`waitFor` is what keeps a crowd from getting stuck. Most of the time the other one is walking too and is gone a moment
later. If they stand there with nothing to do, they step aside. If that doesn't help, the next path goes around
everybody.

### Giving the order

An order needs an answer, or people click again. Two things answer here: a small square that closes in on the place, and
a sound. Both have a file of their own, which later has explosions and news.

**`effects.gs`** is new:

```ghost
// Shots, explosions, and all else that is only there for a moment.

import "lumen:canvas";
import "lumen:color";

class Effects {
    private shows = [];

    clear() { this.shows = []; }

    // Shows something for some seconds: `draw` gets how much of the time is over, from 0 to 1.
    show(seconds, draw) { this.shows.push({ seconds, draw, age: 0 }); }

    // A square that closes in on where somebody was sent.
    mark(x, y, tint) {
        this.show(0.4, (share) => {
            let size = 7 - 4 * share;
            canvas.setColor(tint);
            canvas.rectangle(x - size, y - size, size * 2, size * 2);
            canvas.setColor(color.white);
        });
    }

    update(dt) {
        for (let show in this.shows) { show.age += dt / show.seconds; }
        this.shows = this.shows.filter((it) => it.age < 1);
    }

    draw() {
        for (let show in this.shows) { show.draw(show.age); }
    }
}

export const effects = new Effects();
```

An effect is a length of time and a function that draws it. A new one is four lines, wherever it is needed.

**`news.gs`** is new:

```ghost
// What the player is told, one line at a time, and what they hear.

import "lumen:canvas";
import { Source } from "lumen:audio";

const SOUNDS = {
    click: new Source("resources/click.wav"),
    shot: new Source("resources/shot.wav"),
    blast: new Source("resources/blast.wav"),
    ready: new Source("resources/ready.wav"),
    alarm: new Source("resources/alarm.wav"),
};

let news = { text: "", left: 0 };

export function play(name) { SOUNDS[name].play(); }

export function tell(text, sound = null) {
    news = { text, left: 3 };
    if (sound != null) { play(sound); }
}

export function updateNews(dt) { news.left -= dt; }

export function drawNews() {
    if (news.left > 0) { canvas.print(news.text, 6, 2); }
}
```

**`pointer.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { play } from "./news";
import { world } from "./world";
```

**`pointer.gs`**, in place of `pressed` in `Pointer`:

```ghost
    pressed(x, y, button, clicks) {
        if (button == "right") {
            this.command(x, y);
        } else if (clicks == 2) {
            this.selectAlike(x, y);
        } else {
            this.start = [x, y];
        }
    }

    // Sends whoever is selected to a place.
    command(x, y) {
        let cell = world.cellAt(x, y);
        if (this.selected.isEmpty() or cell == null) { return; }
        play("click");
        this.send(cell);
        effects.mark(x, y, color.green);
    }

    // Everybody gets a cell of their own, and the nearest one there is.
    private send(cell) {
        let cells = world.freeCells(cell, this.selected.length());
        for (let unit in this.selected) {
            let steps = (it) => world.steps(unit.cell, it);
            let nearest = cells.sort((a, b) => steps(a) - steps(b)).first();
            if (nearest == null) { return; }
            cells.removeAt(cells.indexOf(nearest));
            unit.moveTo(nearest);
        }
    }
```

**`main.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { drawNews, tell, updateNews } from "./news";
import { paths } from "./unit";
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/level.txt");
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let step in 0..<5) { sides[0].addUnit("rifle", world.starts[0] + step * 2); }
    sides[0].addUnit("tank", world.starts[0] + world.columns * 3);
    pointer = new Pointer(sides[0]);
    camera.lookAt(...world.middle(world.starts[0]));
    tell("Welcome, commander");
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 3;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
}
```

**`main.gs`**, in place of `draw`:

```ghost
function draw() {
    camera.begin();
    world.draw(camera);
    for (let side in sides) {
        for (let unit in side.units) { unit.draw(); }
    }
    effects.draw();
    pointer.draw();
    camera.end();
    drawNews();
}
```

![On their way around the rocks](rts/4.png)

Select everybody and click with the right button on the other side of a mountain. They find their way, and end up side
by side.

**Try it:** let `draw` in `Unit` draw a small dot at every cell of `this.path`. Seeing the paths is the best way to
understand what goes on.

## 5. Buildings

A building fills several cells, and it is in `world.buildings` at each of them. `world.isOpen` looks there already, so
units go around buildings from the moment there are any.

**`building.gs`** is new:

```ghost
// Buildings: they fill cells, and the turret among them shoots.

import "ghost:math";
import { drawPicture, FINISHED, TILE } from "./art";
import { BUILDINGS } from "./data";
import { Thing } from "./thing";
import { world } from "./world";

// How long it goes up for after it was placed.
const RISING = 1.5;

export class Building extends Thing {
    isBuilding = true;
    cells;
    private age = 0;

    // `cell` is its top left corner.
    constructor(side, kind, readonly cell) {
        super(side, kind, BUILDINGS[kind]);
        let [columns, rows] = this.data.size;
        this.cells = footprint(kind, cell);
        for (let it in this.cells) {
            world.buildings[it] = this;
            side.sees(it, this.data.sight);
        }
        this.x = (world.column(cell) + columns / 2) * TILE;
        this.y = (world.row(cell) + rows / 2) * TILE;
    }

    // The part of it that is nearest to a cell, which is what others walk up to.
    nearestCell(cell) {
        let [columns, rows] = this.data.size;
        let left = world.column(this.cell);
        let top = world.row(this.cell);
        let column = world.column(cell).clamp(left, left + columns - 1);
        let row = world.row(cell).clamp(top, top + rows - 1);
        return world.cell(column, row);
    }

    // For what is there from the start, and doesn't have to be built first.
    finish() { this.age = RISING; }

    update(dt) { this.age += dt; }

    draw() {
        let frame = math.min(FINISHED, (this.age / RISING * FINISHED).floor());
        drawPicture(this.kind, this.x, this.y, this.side.index, 0, frame);
    }

    drawSelection() {
        let [columns, rows] = this.data.size;
        this.drawHealth(columns * TILE, this.y - rows * TILE / 2 - 3);
    }
}

// The cells that a building would cover, or `null` if a part of it would be outside.
export function footprint(kind, cell) {
    let [columns, rows] = BUILDINGS[kind].size;
    let left = world.column(cell);
    let top = world.row(cell);
    if (!world.has(left + columns - 1, top + rows - 1)) { return null; }
    let cells = [];
    for (let row in 0..<rows) {
        for (let column in 0..<columns) { cells.push(world.cell(left + column, top + row)); }
    }
    return cells;
}
```

`draw` goes through the frames of construction while `age` grows, and stays at the finished building after that.

**`side.gs`**, with the imports:

```ghost
import { Building } from "./building";
```

**`side.gs`**, at the top of `Side`:

```ghost
    buildings = [];
```

**`side.gs`**, in place of `update` in `Side`:

```ghost
    addBuilding(kind, cell) {
        let building = new Building(this, kind, cell);
        this.buildings.push(building);
        return building;
    }

    update(dt) {
        for (let building in this.buildings) { building.update(dt); }
        for (let unit in this.units) { unit.update(dt); }
    }
```

Each side now begins with a construction yard and three riflemen below it.

**`main.gs`**, in place of `begin`:

```ghost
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
    pointer = new Pointer(sides[0]);
    camera.lookAt(...world.middle(world.starts[0]));
    tell("Welcome, commander");
}
```

**`main.gs`**, in place of `draw`:

```ghost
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
    pointer.draw();
    camera.end();
    drawNews();
}
```

![A construction yard](rts/5.png)

Send the riflemen to the other side of the yard, and they walk around it.

## 6. The sidebar

This is the heart of a game like *Command & Conquer*: money and power at the top, buildings on the left, units on the
right. A click starts the work, the money drains away while it goes on, and a finished building waits until you place
it.

### Making things

The rules are in `Side`, and nothing about them is on the screen. That way the computer can play by the same ones in
chapter 10.

A side has three **lines**, one each for buildings, soldiers and vehicles. They work at the same time, and each makes
one thing after the other.

**`side.gs`**, with the imports:

```ghost
import "ghost:math";
import { Building, footprint } from "./building";
import { BUILDINGS, BUILD_SPEED, dataOf, UNITS } from "./data";
import { tell } from "./news";
import { world } from "./world";
```

**`side.gs`**, below the imports:

```ghost
// How far from its other buildings a side can build.
const NEARBY = 3;

// Something that is being made, and what is waiting for its turn after it.
class Line {
    kind = null;
    paid = 0;
    isReady = false;
    waiting = [];

    next() {
        this.kind = this.waiting.shift();
        this.paid = 0;
        this.isReady = false;
    }
}
```

**`side.gs`**, at the top of `Side`:

```ghost
    credits = 3000;
    lines = { building: new Line(), soldier: new Line(), vehicle: new Line() };
```

**`side.gs`**, in place of `update` in `Side`:

```ghost
    update(dt) {
        for (let _, line in this.lines) { this.work(line, dt); }
        for (let building in this.buildings) { building.update(dt); }
        for (let unit in this.units) { unit.update(dt); }
    }

    hasBuilding(kind) { return this.buildings.some((it) => it.kind == kind); }

    // The nearest building of a kind, or `null`.
    nearest(kind, cell) {
        let steps = (it) => world.steps(cell, it.nearestCell(cell));
        return this.buildings.filter((it) => it.kind == kind).sort((a, b) => steps(a) - steps(b)).first();
    }

    get powerMade() { return this.buildings.reduce((sum, it) => sum + math.max(0, it.data.power), 0); }
    get powerUsed() { return this.buildings.reduce((sum, it) => sum - math.min(0, it.data.power), 0); }
    get hasPower() { return this.powerMade >= this.powerUsed; }

    lineOf(kind) {
        return BUILDINGS.has(kind) ? this.lines.building : this.lines[UNITS[kind].armor];
    }

    isOffered(kind) { return dataOf(kind).needs.every((it) => this.hasBuilding(it)); }

    order(kind) {
        let line = this.lineOf(kind);
        if (!this.isOffered(kind)) { return; }
        // One building at a time, but as many units in a row as somebody likes.
        if (line.kind != null and BUILDINGS.has(kind)) { return; }
        line.waiting.push(kind);
        if (line.kind == null) { line.next(); }
    }

    // Takes back the last order of a kind. What was paid for it already comes back.
    cancel(kind) {
        let line = this.lineOf(kind);
        let last = line.waiting.reverse().indexOf(kind);
        if (last >= 0) {
            line.waiting.removeAt(line.waiting.length() - 1 - last);
        } else if (line.kind == kind) {
            this.credits += line.paid;
            line.next();
        }
    }

    private work(line, dt) {
        if (line.kind == null or line.isReady) { return; }
        let { name, cost } = dataOf(line.kind);
        // Without enough power everything takes twice as long. Without money it stands still.
        let part = BUILD_SPEED * dt * (this.hasPower ? 1 : 0.5);
        part = math.min(part, cost - line.paid, this.credits);
        this.credits -= part;
        line.paid += part;
        // Adding up many small parts comes out a tiny bit below the cost.
        if (line.paid < cost - 0.001) { return; }

        if (BUILDINGS.has(line.kind)) {
            line.isReady = true;
            this.say("Construction complete", "ready");
        } else if (this.deliver(line.kind)) {
            this.say(`${name} ready`, "ready");
            line.next();
        }
    }

    // Puts a new unit beside the building that it comes from.
    private deliver(kind) {
        let home = this.nearest(UNITS[kind].needs[0], 0);
        if (home == null) { return false; }
        let cells = world.freeCells(home.cells.last() + world.columns, 1);
        if (cells.isEmpty()) { return false; }
        this.addUnit(kind, cells[0]);
        return true;
    }

    // Whether a building can stand there: on free ground, and near another one of this side.
    canPlace(kind, cell) {
        let cells = footprint(kind, cell);
        if (cells == null or !cells.every((it) => this.canBuildOn(it))) { return false; }
        return this.buildings.some((it) => world.steps(it.nearestCell(cell), cell) <= NEARBY);
    }

    canBuildOn(cell) { return world.isFree(cell) and world.ore[cell] == 0; }

    place(kind, cell) {
        this.addBuilding(kind, cell);
        this.lines.building.next();
    }

    say(text, sound) {
        if (this.isPlayer) { tell(text, sound); }
    }
```

Nothing is paid at once. `work` takes a little money in each frame, up to what is there, so you can start a refinery
with half the money and finish it with what comes in. This is what gives these games their rhythm.

### Showing it

**`sidebar.gs`** is new:

```ghost
// The right side of the screen: the radar, the money, the power, and what can be made.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:mouse";
import { drawPicture, FINISHED } from "./art";
import { VIEW } from "./camera";
import { BUILDINGS, dataOf, UNITS } from "./data";
import { play } from "./news";

const PANEL = color.hex("#3a3440");
const BUTTON = color.hex("#5c5463");
const EDGE = color.hex("#7d7484");

// Two columns of buttons: buildings on the left, units on the right.
const COLUMNS = [
    ["power", "refinery", "barracks", "factory", "turret"],
    ["rifle", "rocket", "buggy", "tank", "harvester"],
];
const FIRST = 68;
const WIDTH = 30;
const HEIGHT = 28;

export class Sidebar {
    constructor(private side, private pointer) {}

    pressed(x, y, button) {
        let kind = this.kindAt(x, y);
        if (kind != null and this.side.isOffered(kind)) { this.pressedButton(kind, button); }
    }

    // What is on the button at a place, or `null`.
    private kindAt(x, y) {
        let column = ((x - VIEW.width - 1) / (WIDTH + 1)).floor();
        let row = ((y - FIRST) / (HEIGHT + 1)).floor();
        return row < 0 ? null : COLUMNS[column]?.[row];
    }

    private pressedButton(kind, button) {
        play("click");
        let line = this.side.lineOf(kind);
        if (button == "right") {
            this.side.cancel(kind);
            this.pointer.placing = null;
        } else if (line.isReady and line.kind == kind) {
            this.pointer.placing = kind;
        } else {
            this.side.order(kind);
        }
    }

    draw() {
        canvas.setColor(PANEL);
        canvas.filledRectangle(VIEW.width, 0, 64, VIEW.height);
        canvas.setColor(color.yellow);
        canvas.printf(`$${this.side.credits.round()}`, VIEW.width, 46, 62, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) {
                let x = VIEW.width + 1 + column * (WIDTH + 1);
                this.drawButton(kind, x, FIRST + row * (HEIGHT + 1));
            }
        }
        this.drawHint();
    }

    // How much of the power is used: green while there is enough.
    private drawPower() {
        let { powerMade: made, powerUsed: used } = this.side;
        let most = math.max(made, used, 1);
        canvas.setColor(color.black);
        canvas.filledRectangle(VIEW.width + 1, 63, 61, 3);
        canvas.setColor(this.side.hasPower ? color.green : color.red);
        canvas.filledRectangle(VIEW.width + 1, 63, 61 * used / most, 3);
        canvas.setColor(color.white);
        canvas.filledRectangle(VIEW.width + 61 * made / most, 62, 1, 5);
    }

    private drawButton(kind, x, y) {
        let isOffered = this.side.isOffered(kind);
        let line = this.side.lineOf(kind);
        let isNow = line.kind == kind;

        canvas.setColor(isOffered ? EDGE : PANEL);
        canvas.filledRectangle(x, y, WIDTH, HEIGHT);
        canvas.setColor(BUTTON);
        canvas.filledRectangle(x + 1, y + 1, WIDTH - 2, HEIGHT - 2);

        // Units are small, so they are shown at twice their size.
        let isUnit = UNITS.has(kind);
        canvas.push();
        canvas.translate(x + WIDTH / 2, y + HEIGHT / 2);
        canvas.scale(isUnit ? 2 : 1);
        canvas.setColor(255, 255, 255, isOffered ? 1 : 0.25);
        drawPicture(kind, 0, 0, this.side.index, 0, isUnit ? 0 : FINISHED);
        canvas.pop();

        if (isNow and line.isReady) {
            canvas.setColor(0, 0, 0, 0.7);
            canvas.filledRectangle(x + 1, y + 8, WIDTH - 2, 13);
            canvas.setColor(color.yellow);
            canvas.printf("Ready", x, y + 4, WIDTH + 1, "center");
        } else if (isNow) {
            // The shadow goes up as the work gets done.
            canvas.setColor(0, 0, 0, 0.6);
            canvas.filledRectangle(x + 1, y + 1, WIDTH - 2, (HEIGHT - 2) * (1 - line.paid / dataOf(kind).cost));
        }
        canvas.setColor(color.white);
        let count = line.waiting.filter((it) => it == kind).length() + (isNow ? 1 : 0);
        if (count > 1) { canvas.print(count, x + 3, y - 2); }
    }

    // The name and the price of what the mouse is on, or what is missing for it.
    private drawHint() {
        let kind = mouse.x < VIEW.width ? null : this.kindAt(mouse.x, mouse.y);
        if (kind == null) { return; }
        let { name, cost, needs } = dataOf(kind);
        let missing = needs.find((it) => !this.side.hasBuilding(it));
        let text = missing == null ? `${name}  $${cost}` : `${name}  needs a ${BUILDINGS[missing].name}`;
        let width = canvas.getFont().getWidth(text) + 8;
        canvas.setColor(0, 0, 0, 0.7);
        canvas.filledRectangle(VIEW.width - width, VIEW.height - 18, width, 18);
        canvas.setColor(color.white);
        canvas.print(text, VIEW.width - width + 4, VIEW.height - 18);
    }
}
```

The sidebar only reads from `Side` and calls `order` and `cancel`. It keeps nothing of its own, so it can never show
something that isn't true.

### Placing a building

**`pointer.gs`**, with the imports:

```ghost
import { drawPicture, FINISHED, TILE } from "./art";
import { footprint } from "./building";
import { BUILDINGS } from "./data";
```

**`pointer.gs`**, at the top of `Pointer`:

```ghost
    // The building that is about to be placed, or `null`.
    placing = null;
```

**`pointer.gs`**, in place of `pressed` in `Pointer`:

```ghost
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
        if (cell == null or !this.side.canPlace(this.placing, cell)) { return; }
        this.side.place(this.placing, cell);
        this.placing = null;
        play("click");
    }

    // The building under the mouse, on cells that are green if it can stand there.
    private drawPlacing() {
        let cell = this.corner(...camera.toWorld(mouse.x, mouse.y));
        let cells = cell == null ? null : footprint(this.placing, cell);
        if (cells == null) { return; }
        let canPlace = this.side.canPlace(this.placing, cell);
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
        drawPicture(this.placing, x, y, this.side.index, 0, FINISHED);
        canvas.setColor(color.white);
    }
```

**`pointer.gs`**, in place of `draw` in `Pointer`:

```ghost
    // This is drawn in the world.
    draw() {
        for (let unit in this.selected) { unit.drawSelection(); }
        if (this.start != null) {
            canvas.setColor(color.white);
            canvas.rectangle(...this.box());
        }
        if (this.placing != null and mouse.x < VIEW.width) { this.drawPlacing(); }
    }
```

**`main.gs`**, with the imports:

```ghost
import { Sidebar } from "./sidebar";
```

**`main.gs`**, below the imports:

```ghost
let sidebar;
```

**`main.gs`**, in place of `begin`:

```ghost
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
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(...world.middle(world.starts[0]));
    tell("Build a power plant");
}
```

**`main.gs`**, in place of `draw`:

```ghost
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
    pointer.draw();
    camera.end();

    sidebar.draw();
    drawNews();
}
```

**`main.gs`**, in place of `mousepressed`:

```ghost
function mousepressed(x, y, button, clicks) {
    if (x < VIEW.width) {
        pointer.pressed(...camera.toWorld(x, y), button, clicks);
    } else {
        sidebar.pressed(x, y, button);
    }
}
```

**`main.gs`**, in place of `keypressed`:

```ghost
function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if (key == "Escape") {
        pointer.placing = null;
        pointer.selected = [];
    }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

![Placing a power plant](rts/6.png)

Build a power plant, then barracks, then a few soldiers. What you can't have yet is pale, and the hint at the bottom
says what is missing for it. Keep an eye on the bar: once a side uses more power than it makes, the bar turns red and
all work takes twice as long.

Now you run out of money, and nothing brings any in.

## 7. Ore

### What the map gives

**`world.gs`**, at the end of `World`:

```ghost
    // The nearest cell with ore that nobody else is on, or `null`.
    findOre(start) {
        let best = null;
        let least = math.infinity;
        for (let cell, ore in this.ore) {
            if (ore > 0 and (cell == start or this.isFree(cell))) {
                let steps = this.steps(start, cell);
                if (steps < least) {
                    best = cell;
                    least = steps;
                }
            }
        }
        return best;
    }

    // Takes up to so much ore out of a cell, and answers how much there was.
    takeOre(cell, wanted) {
        let taken = math.min(wanted, this.ore[cell]);
        this.ore[cell] -= taken;
        return taken;
    }
```

### The harvester

A harvester is a unit that always knows what to do next. `Unit` calls `idle` whenever it stands still with nowhere to
go, so that is the only place where it has to decide.

**`harvester.gs`** is new:

```ghost
// The vehicle that a side lives on. It looks for ore, fills up, brings it to a refinery, and
// begins again, without being told.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { TILE } from "./art";
import { Unit } from "./unit";
import { world } from "./world";

// How many credits fit in, and how many it takes and gives in a second.
const LOAD = 500;
const MINING = 70;
const EMPTYING = 250;

export class Harvester extends Unit {
    private cargo = 0;
    private isFull = false;

    constructor(side, cell) { super(side, "harvester", cell); }

    idle(dt) {
        if (this.isFull) { this.deliver(dt); } else { this.mine(dt); }
    }

    private mine(dt) {
        if (world.ore[this.cell] > 0) {
            this.cargo += world.takeOre(this.cell, MINING * dt);
            this.isFull = this.cargo >= LOAD;
            return;
        }
        let ore = world.findOre(this.cell);
        if (ore != null) { this.moveTo(ore); } else { this.isFull = this.cargo > 0; }
    }

    private deliver(dt) {
        let refinery = this.side.nearest("refinery", this.cell);
        if (refinery == null) { return; }
        let cell = refinery.nearestCell(this.cell);
        if (world.steps(this.cell, cell) > 1) {
            this.moveTo(cell);
            return;
        }
        let part = math.min(this.cargo, EMPTYING * dt);
        this.cargo -= part;
        this.side.credits += part;
        this.isFull = this.cargo > 0;
    }

    // It moves often enough by itself.
    makeWay() {}

    drawSelection() {
        super.drawSelection();
        canvas.setColor(color.yellow);
        canvas.filledRectangle(this.x - TILE / 2, this.y + 6, TILE * math.min(1, this.cargo / LOAD), 1);
        canvas.setColor(color.white);
    }
}
```

There is no list of steps in here, only the question of what is true now. That makes it hard to break: send it somewhere
else, take its ore away, destroy its refinery, and it goes on with whatever makes sense from there.

**`side.gs`**, with the imports:

```ghost
import { Harvester } from "./harvester";
```

**`side.gs`**, in place of `addUnit` in `Side`:

```ghost
    addUnit(kind, cell) {
        let unit = kind == "harvester" ? new Harvester(this, cell) : new Unit(this, kind, cell);
        this.units.push(unit);
        return unit;
    }
```

**`side.gs`**, in place of `addBuilding` in `Side`:

```ghost
    addBuilding(kind, cell) {
        let building = new Building(this, kind, cell);
        this.buildings.push(building);
        // A refinery comes with somebody to work for it.
        if (kind == "refinery") {
            let cells = world.freeCells(building.cells.last() + world.columns, 1);
            if (!cells.isEmpty()) { this.addUnit("harvester", cells[0]); }
        }
        return building;
    }
```

![A harvester at work](rts/7.png)

Build a refinery near the ore, and money comes in. How near makes a real difference, and that is the first decision that
this game asks of you.

## 8. Shooting

### Shots and explosions

A shot is on its way for a moment, and does its damage when it gets there. It follows its target, so it always hits:
whether somebody dodged is hard to see with units of 8 pixels, and misses would only look like mistakes.

**`effects.gs`**, with the imports:

```ghost
import "ghost:math";
import { drawPicture, drawTile, frameOf, TILE } from "./art";
import { camera } from "./camera";
import { play } from "./news";
```

**`effects.gs`**, below the imports:

```ghost
class Shot {
    private x;
    private y;
    private weapon;

    constructor(shooter, private target) {
        this.x = shooter.x;
        this.y = shooter.y;
        this.weapon = shooter.data.weapon;
    }

    // Answers whether it still flies.
    update(dt) {
        let { x, y } = this.target;
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.weapon.speed * dt;
        if (distance <= step + 2) {
            let armor = this.target.isBuilding ? "building" : this.target.data.armor;
            this.target.hurt(this.weapon.damage * this.weapon.versus[armor]);
            if (this.weapon.damage > 10) { effects.blast(x, y); }
            return false;
        }
        this.x += (x - this.x) / distance * step;
        this.y += (y - this.y) / distance * step;
        return true;
    }

    draw() { drawTile(this.weapon.shot, 0, this.x - TILE / 2, this.y - TILE / 2); }
}
```

**`effects.gs`**, at the top of `Effects`:

```ghost
    private shots = [];
```

**`effects.gs`**, in place of `clear` in `Effects`:

```ghost
    clear() {
        this.shows = [];
        this.shots = [];
    }

    fire(shooter, target) {
        this.shots.push(new Shot(shooter, target));
        this.hear("shot", shooter);
    }

    // Only what happens on the screen is heard.
    hear(sound, thing) {
        if (camera.shows(thing.x, thing.y)) { play(sound); }
    }

    blast(x, y) {
        let left = x - TILE / 2;
        let top = y - TILE / 2;
        this.show(0.35, (share) => drawTile("blast", (share * 3.99).floor(), left, top));
    }

    // A soldier who falls, and lies there for a while.
    fall(unit) {
        let { kind, x, y, facing } = unit;
        let side = unit.side.index;
        this.show(4, (share) => {
            let frame = frameOf(kind, "fall", share < 0.05 ? 0 : 0.125);
            drawPicture(kind, x, y, side, facing, frame);
        });
    }
```

**`effects.gs`**, in place of `update` in `Effects`:

```ghost
    update(dt) {
        this.shots = this.shots.filter((it) => it.update(dt));
        for (let show in this.shows) { show.age += dt / show.seconds; }
        this.shows = this.shows.filter((it) => it.age < 1);
    }
```

**`effects.gs`**, in place of `draw` in `Effects`:

```ghost
    draw() {
        for (let show in this.shows) { show.draw(show.age); }
        for (let shot in this.shots) { shot.draw(); }
    }
```

### Fighting

Tanks and turrets fight in the same way, so it goes into `Thing`: shoot at what you were told to, or else at the nearest
enemy in range.

**`thing.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { world } from "./world";
```

**`thing.gs`**, at the top of `Thing`:

```ghost
    // What it was told to attack, and what it shoots at.
    target = null;
    private foe = null;
    private untilLook = 0;
    private untilShot = 0;
```

**`thing.gs`**, at the end of `Thing`:

```ghost
    hurt(damage) {
        if (this.isDead) { return; }
        this.health -= damage;
        this.side.wasHurt(this);
        if (this.health <= 0) {
            this.isDead = true;
            this.die();
        }
    }

    // How far it is to another, in cells.
    private reach(other) {
        let near = other.nearestCell(this.cell);
        let across = world.column(this.cell) - world.column(near);
        let down = world.row(this.cell) - world.row(near);
        return math.hypot(across, down);
    }

    private canHit(other) { return !other.isDead and this.reach(other) <= this.data.weapon.range; }

    // Shoots at somebody in range, and answers who that is. It is `null` if nobody is.
    fight(dt) {
        this.untilShot -= dt;
        this.untilLook -= dt;
        if (this.data.weapon == null) { return null; }

        if (this.target != null and this.canHit(this.target)) {
            this.foe = this.target;
        } else if (this.untilLook <= 0) {
            // Looking around takes time, so nobody does it in every frame.
            this.untilLook = 0.25;
            this.foe = this.nearestEnemy();
        }
        if (this.foe == null or !this.canHit(this.foe)) { return null; }

        if (this.untilShot <= 0) {
            this.untilShot = this.data.weapon.reload;
            effects.fire(this, this.foe);
        }
        return this.foe;
    }

    // Whoever moves goes first, as buildings don't run away.
    private nearestEnemy() {
        let { units, buildings } = this.side.enemy;
        return this.nearestOf(units) ?? this.nearestOf(buildings);
    }

    private nearestOf(things) {
        let best = null;
        let least = this.data.weapon.range;
        for (let other in things) {
            let reach = this.reach(other);
            if (!other.isDead and reach <= least) {
                best = other;
                least = reach;
            }
        }
        return best;
    }
```

A unit has to decide between walking and shooting. On a plain move it shoots in passing but keeps going, so that you can
always get your tanks out of a fight. When it stands still, or was told to attack, or to fight on its way, it stops.

**`unit.gs`**, with the imports:

```ghost
import { effects } from "./effects";
```

**`unit.gs`**, at the top of `Unit`:

```ghost
    // Whether it stops to fight whoever it meets on its way.
    isHunting = false;
```

**`unit.gs`**, in place of `moveTo` in `Unit`:

```ghost
    moveTo(goal, isHunting = false) {
        this.goal = goal;
        this.target = null;
        this.isHunting = isHunting;
        this.path = null;
        this.tries = 0;
        this.wait = 0;
    }

    attack(target) {
        this.moveTo(target.nearestCell(this.cell));
        this.target = target;
    }
```

**`unit.gs`**, in place of `update` in `Unit`:

```ghost
    update(dt) {
        this.time += dt;
        this.wait -= dt;
        if (this.isBetweenCells(dt)) { return; }

        if (this.target != null) { this.chase(); }
        let foe = this.fight(dt);
        if (foe != null and (this.goal == null or this.isHunting or foe == this.target)) {
            this.turnTo(foe);
            this.pose = "shoot";
            return;
        }
        this.pose = "idle";
        if (this.wait > 0) { return; }
        if (this.goal != null) { this.advance(); } else { this.idle(dt); }
    }

    // Goes after its target when that has moved, and stops once it is gone.
    private chase() {
        if (this.target.isDead) {
            this.moveTo(null);
            return;
        }
        let cell = this.target.nearestCell(this.cell);
        if (this.goal == null or world.steps(cell, this.goal) > 1) {
            this.goal = cell;
            this.path = null;
        }
    }

    private turnTo(other) {
        let angle = math.angle(this.x, this.y, other.x, other.y);
        this.facing = ((angle / (math.pi / 4)).round() + 8) % 8;
    }

    die() {
        world.units[this.cell] = null;
        if (this.data.armor == "soldier") {
            effects.fall(this);
        } else {
            effects.blast(this.x, this.y);
            effects.hear("blast", this);
        }
    }
```

Buildings burn when they are badly damaged, and a turret needs power.

**`building.gs`**, with the imports:

```ghost
import { drawPicture, drawTile, FINISHED, TILE } from "./art";
import { effects } from "./effects";
```

**`building.gs`**, in place of `update` in `Building`:

```ghost
    update(dt) {
        this.age += dt;
        if (this.age > RISING and this.side.hasPower) { this.fight(dt); }
    }

    die() {
        effects.hear("blast", this);
        for (let cell in this.cells) {
            world.buildings[cell] = null;
            effects.blast(...world.middle(cell));
        }
    }
```

**`building.gs`**, in place of `draw` in `Building`:

```ghost
    draw() {
        let frame = math.min(FINISHED, (this.age / RISING * FINISHED).floor());
        drawPicture(this.kind, this.x, this.y, this.side.index, 0, frame);
        if (this.share < 0.5) {
            drawTile("blast", (this.age * 6).floor(), this.x - TILE / 2, this.y - TILE);
        }
    }
```

### Who is gone, and who has to know

**`side.gs`**, at the top of `Side`:

```ghost
    private untilAlarm = 0;
```

**`side.gs`**, at the end of `Side`:

```ghost
    // Lets go of what was destroyed.
    bury() {
        this.units = this.units.filter((it) => !it.isDead);
        this.buildings = this.buildings.filter((it) => !it.isDead);
    }

    wasHurt(thing) {
        if (this.untilAlarm > 0 or !(thing.isBuilding or thing.kind == "harvester")) { return; }
        this.untilAlarm = 15;
        this.say(thing.isBuilding ? "Our base is under attack" : "Harvester under attack", "alarm");
    }
```

**`side.gs`**, in place of `update` in `Side`:

```ghost
    update(dt) {
        this.untilAlarm -= dt;
        for (let _, line in this.lines) { this.work(line, dt); }
        for (let building in this.buildings) { building.update(dt); }
        for (let unit in this.units) { unit.update(dt); }
    }
```

Damage is only done while the shots fly. So the dead are buried right after that, and none of them ever has another
turn.

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 3;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    for (let side in sides) { side.bury(); }
    pointer.update();
}
```

### Attack!

A click with the right button on an enemy is an attack now. With A held down, everybody fights whoever they meet on the
way.

**`pointer.gs`**, in place of `command` in `Pointer`:

```ghost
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
        let unit = this.unitAt(x, y, this.side.enemy);
        if (unit != null) { return unit; }
        let building = world.buildings[world.cellAt(x, y)];
        return building?.side == this.side.enemy ? building : null;
    }

    update() { this.selected = this.selected.filter((it) => !it.isDead); }
```

**`pointer.gs`**, in place of `send` in `Pointer`:

```ghost
    // Everybody gets a cell of their own, and the nearest one there is.
    private send(cell, isHunting) {
        let cells = world.freeCells(cell, this.selected.length());
        for (let unit in this.selected) {
            let steps = (it) => world.steps(unit.cell, it);
            let nearest = cells.sort((a, b) => steps(a) - steps(b)).first();
            if (nearest == null) { return; }
            cells.removeAt(cells.indexOf(nearest));
            unit.moveTo(nearest, isHunting);
        }
    }
```

It also helps to see how a building is doing. This shows the health of the one under the mouse:

**`pointer.gs`**, in place of `draw` in `Pointer`:

```ghost
    // This is drawn in the world.
    draw() {
        for (let unit in this.selected) { unit.drawSelection(); }
        if (mouse.x < VIEW.width) {
            let cell = world.cellAt(...camera.toWorld(mouse.x, mouse.y));
            if (cell != null) { world.buildings[cell]?.drawSelection(); }
        }
        if (this.start != null) {
            canvas.setColor(color.white);
            canvas.rectangle(...this.box());
        }
        if (this.placing != null and mouse.x < VIEW.width) { this.drawPlacing(); }
    }
```

![Tanks and riflemen attack the other base](rts/8.png)

The other side has a yard and three riflemen in the upper right corner, and does nothing yet. Build a few tanks and pay
them a visit.

**Try it:** change one number in `versus` and save. `--watch` puts it into the running battle.

## 9. The shroud and the radar

At the beginning everything is black, and each unit that goes somewhere uncovers a circle around itself. What was seen
once stays seen, as in the first of these games.

**`world.gs`**, at the end of `World`:

```ghost
    // Lifts the shroud in a circle around a cell.
    reveal(cell, sight) {
        for (let down in -sight..sight) {
            for (let across in -sight..sight) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let isNear = across * across + down * down <= sight * sight + 1;
                if (isNear and this.has(column, row)) { this.seen[this.cell(column, row)] = true; }
            }
        }
    }
```

Units and buildings have called `side.sees` all along, each time they entered a cell. Now it does something:

**`side.gs`**, in place of `sees` in `Side`:

```ghost
    // Only the player has a shroud to lift.
    sees(cell, sight) {
        if (this.isPlayer) { world.reveal(cell, sight); }
    }
```

**`side.gs`**, in place of `canBuildOn` in `Side`:

```ghost
    canBuildOn(cell) {
        return world.isFree(cell) and world.ore[cell] == 0 and (world.seen[cell] or !this.isPlayer);
    }
```

It must not be possible to find the enemy by clicking around in the dark:

**`pointer.gs`**, in place of `enemyAt` in `Pointer`:

```ghost
    private enemyAt(x, y) {
        let cell = world.cellAt(x, y);
        if (!world.seen[cell]) { return null; }
        let unit = this.unitAt(x, y, this.side.enemy);
        if (unit != null) { return unit; }
        let building = world.buildings[cell];
        return building?.side == this.side.enemy ? building : null;
    }
```

The shroud is drawn over the whole world, so it hides everything without anything else having to know of it. A wider
square in half black goes below, which gives it a soft edge.

**`main.gs`**, with the imports:

```ghost
import { TILE } from "./art";
```

**`main.gs`**, in place of `draw`:

```ghost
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
```

One leak is left: the health bar of a building under the mouse would show where the enemy lives.

**`pointer.gs`**, in place of `draw` in `Pointer`:

```ghost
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
```

### The radar

The map has 64 by 48 cells, and the free space at the top of the sidebar has 64 by 48 pixels. So each cell is one pixel,
and there is nothing to work out.

Three thousand points are a lot to draw in every frame for a picture that hardly changes. A `Target` is a picture that
the game draws itself, so the radar is drawn on one four times a second, and only shown in between.

**`sidebar.gs`**, with the imports:

```ghost
import canvas, { Target } from "lumen:canvas";
import { drawPicture, FINISHED, TILE } from "./art";
import { camera, VIEW } from "./camera";
import { world } from "./world";
```

**`sidebar.gs`**, below the imports:

```ghost
// What the radar shows: the ground, and the two sides.
const SAND = color.hex("#c9a672");
const ROCK = color.hex("#6f503c");
const ORE = color.hex("#78c85c");
const TINTS = [color.hex("#4aa0ff"), color.hex("#ff4a3c")];
```

**`sidebar.gs`**, at the top of `Sidebar`:

```ghost
    private radar = new Target(64, 48);
    private untilRadar = 0;
```

**`sidebar.gs`**, in place of `pressed` in `Sidebar`:

```ghost
    pressed(x, y, button) {
        if (y < this.radar.getHeight()) {
            this.pressedRadar((x - VIEW.width) * TILE, y * TILE, button);
            return;
        }
        let kind = this.kindAt(x, y);
        if (kind != null and this.side.isOffered(kind)) { this.pressedButton(kind, button); }
    }

    // The left button looks at a place, and the right one sends somebody there.
    private pressedRadar(x, y, button) {
        if (button == "right") { this.pointer.command(x, y); } else { camera.lookAt(x, y); }
    }

    update(dt) {
        this.untilRadar -= dt;
        if (this.untilRadar > 0) { return; }
        this.untilRadar = 0.25;
        canvas.setTarget(this.radar);
        canvas.clear(color.black);
        for (let cell, isSeen in world.seen) {
            if (isSeen) {
                canvas.setColor(this.tintOf(cell));
                canvas.filledRectangle(world.column(cell), world.row(cell), 1, 1);
            }
        }
        canvas.setTarget();
        canvas.setColor(color.white);
    }

    private tintOf(cell) {
        let thing = world.units[cell] ?? world.buildings[cell];
        if (thing != null) { return TINTS[thing.side.index]; }
        if (world.ore[cell] > 0) { return ORE; }
        return world.ground[cell] == "#" ? ROCK : SAND;
    }

    // The radar needs power, like everything else.
    private drawRadar() {
        canvas.setColor(color.black);
        canvas.filledRectangle(VIEW.width, 0, 64, 48);
        canvas.setColor(color.white);
        if (!this.side.hasPower) {
            canvas.printf("No power", VIEW.width, 15, 64, "center");
            return;
        }
        this.radar.draw(VIEW.width, 0);
        let left = VIEW.width + (camera.x / TILE).round();
        let top = (camera.y / TILE).round();
        canvas.rectangle(left + 0.5, top + 0.5, VIEW.width / TILE - 1, VIEW.height / TILE - 1);
    }
```

**`sidebar.gs`**, in place of `draw` in `Sidebar`:

```ghost
    draw() {
        canvas.setColor(PANEL);
        canvas.filledRectangle(VIEW.width, 0, 64, VIEW.height);
        this.drawRadar();
        canvas.setColor(color.yellow);
        canvas.printf(`$${this.side.credits.round()}`, VIEW.width, 46, 62, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) {
                let x = VIEW.width + 1 + column * (WIDTH + 1);
                this.drawButton(kind, x, FIRST + row * (HEIGHT + 1));
            }
        }
        this.drawHint();
    }
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 3;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update(dt);
}
```

![The shroud, and a radar at the top of the sidebar](rts/9.png)

## 10. The other side

Your opponent thinks once a second, and does three things: build, train, attack. It uses the methods of `Side` that your
clicks use. It pays the same prices, needs the same power, and loses its income if you destroy its harvesters.

It cheats in one way only: it knows where you are.

**`side.gs`**, at the end of `Side`:

```ghost
    count(kind) { return this.buildings.concat(this.units).filter((it) => it.kind == kind).length(); }

    get isBeaten() { return this.buildings.isEmpty(); }
```

**`commander.gs`** is new:

```ghost
// The computer. It looks at its side once a second, and does what a player could do: it
// orders, places and sends. It gets nothing for free.

import "ghost:math";
import "ghost:random";
import { BUILDINGS } from "./data";
import { world } from "./world";

// What it builds, in this order. Whatever is destroyed is built again.
const PLAN = [
    "power", "refinery", "barracks", "turret", "factory", "power", "turret", "refinery", "turret",
    "power", "turret",
];

export class Commander {
    private untilThought = 0;

    // How long it is until the next attack, and how many have to be there for it.
    private untilWave = 180;
    private wave = 6;

    constructor(private side) {}

    update(dt) {
        this.untilThought -= dt;
        this.untilWave -= dt;
        if (this.untilThought > 0 or this.side.isBeaten or this.side.enemy.isBeaten) { return; }
        this.untilThought = 1;
        this.build();
        this.train();
        this.attack();
    }

    private build() {
        let line = this.side.lines.building;
        if (line.isReady) {
            let cell = this.findPlace(line.kind);
            if (cell != null) { this.side.place(line.kind, cell); }
        } else if (line.kind == null) {
            let kind = this.nextInPlan();
            if (kind != null) { this.side.order(kind); }
        }
    }

    // The first building of the plan that it doesn't have.
    private nextInPlan() {
        let left = {};
        for (let kind in PLAN) {
            left[kind] = (left[kind] ?? this.side.count(kind)) - 1;
            if (left[kind] < 0 and this.side.isOffered(kind)) { return kind; }
        }
        return null;
    }

    // A place near one of its buildings, with room to drive around it. If it finds none this
    // time, it tries again in a second.
    private findPlace(kind) {
        let { buildings } = this.side;
        for (let _ in 1..60) {
            let near = buildings[random.integer(0, buildings.length() - 1)];
            let column = world.column(near.cell) + random.integer(-4, 5);
            let row = world.row(near.cell) + random.integer(-4, 5);
            if (!this.hasRoom(kind, column, row)) { continue; }
            let cell = world.cell(column, row);
            if (this.side.canPlace(kind, cell)) { return cell; }
        }
        return null;
    }

    private hasRoom(kind, column, row) {
        let [columns, rows] = BUILDINGS[kind].size;
        for (let y in row - 1..row + rows) {
            for (let x in column - 1..column + columns) {
                if (!world.has(x, y) or !world.isOpen(world.cell(x, y))) { return false; }
            }
        }
        return true;
    }

    private train() {
        let { soldier, vehicle } = this.side.lines;
        if (vehicle.kind == null) {
            let isPoor = this.side.count("harvester") < 2;
            this.side.order(isPoor ? "harvester" : random.integer(1, 3) == 1 ? "buggy" : "tank");
        }
        // The buildings should not have to wait for the soldiers.
        if (soldier.kind == null and this.side.credits > 400) {
            this.side.order(random.integer(1, 3) == 1 ? "rocket" : "rifle");
        }
    }

    // Once it is time and enough of them stand around, they go. The next wave is a larger one.
    private attack() {
        let idle = this.side.units.filter((it) => it.data.weapon != null and it.goal == null);
        let home = idle.filter((it) => !it.isHunting);
        if (this.untilWave <= 0 and home.length() >= this.wave) {
            this.untilWave = 60;
            this.wave = math.min(this.wave + 2, 24);
            for (let unit in home) { this.hunt(unit); }
        }
        // Those who are out already look for the next building.
        for (let unit in idle) {
            if (unit.isHunting) { this.hunt(unit); }
        }
    }

    private hunt(unit) {
        let steps = (it) => world.steps(unit.cell, it.nearestCell(unit.cell));
        let nearest = this.side.enemy.buildings.sort((a, b) => steps(a) - steps(b)).first();
        if (nearest != null) { unit.moveTo(nearest.nearestCell(unit.cell), true); }
    }
}
```

The plan is a list, and the computer always builds the first thing on it that it doesn't have. So there is no need to
say what happens when you destroy its power plant: the plant is missing again, and gets built.

**`main.gs`**, with the imports:

```ghost
import { Commander } from "./commander";
```

**`main.gs`**, below the imports:

```ghost
let commander;
```

**`main.gs`**, in place of `begin`:

```ghost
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
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 3;
    for (let side in sides) { side.update(dt); }
    commander.update(dt);
    effects.update(dt);
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update(dt);
}
```

![The computer attacks](rts/10.png)

The first attack comes after three minutes. Have a turret or two by then.

**Try it:** `untilWave`, `wave` and `PLAN` decide how hard the game is. Turn them into a choice between easy and hard.

## 11. Winning and losing

A side without buildings has lost.

**`main.gs`**, in place of `update`:

```ghost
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
```

The effects go on when it is over, so that the last building still blows up while everybody else stands still.

**`main.gs`**, in place of `draw`:

```ghost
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
```

**`main.gs`**, in place of `mousepressed`:

```ghost
function mousepressed(x, y, button, clicks) {
    if (isOver()) { return; }
    if (x < VIEW.width) {
        pointer.pressed(...camera.toWorld(x, y), button, clicks);
    } else {
        sidebar.pressed(x, y, button);
    }
}
```

**`main.gs`**, in place of `keypressed`:

```ghost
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
```

`begin()` makes everything anew, which is why playing again is a single line.

![Mission accomplished](rts/11.png)

That is a complete game. Play it a few times before you go on.

## 12. Hand it to somebody

One command puts the game and Lumen into a single program, for the system that you run it on:

```bash
lumen build . -o dust-and-ore
```

Whoever gets it needs nothing else. Delete `viewer.gs` and `parade.gs` first, or leave them, as they do no harm. If you
use the pack, a finished game with the pictures in it is what it was made for, but read the license once more before you
sell anything.

### Where to go from here

Roughly from easy to hard:

- **Sell and repair.** Select a building, and give back half of its cost, or trade money for health.
- **A place to gather.** Let a click with the right button say where new units go when they leave the factory.
- **Walls.** A building of one cell without needs. The pack has two kinds of them.
- **Ore that grows.** Every few seconds, let a cell with ore spread to a free one beside it.
- **Tanks with turrets.** Draw the hull by `facing` and the turret by the angle to its `foe`.
- **Fog.** Let what nobody sees *now* be half dark, with its units hidden. You need a second list like `seen` that is
  emptied and filled again a few times a second.
- **Capturing.** The pack has neutral buildings. An engineer who reaches one makes it yours.
- **Missions.** More `level.txt` files, and a condition of its own for each: hold out for ten minutes, destroy the
  refinery, bring a harvester home.
- **Two players.** The rules are in `Side` and the computer only calls its methods, so a second player can take its
  place.

### What to remember of it

- **One number for each cell** makes maps, paths and units simple.
- **One unit on each cell, taken before it moves there,** means that nobody ever has to be pushed apart.
- **Rules in one place, for everybody.** The player's clicks and the computer's plans call the same methods.
- **Ask what is true now** instead of keeping a list of steps. The harvester, the computer's plan and the sidebar all
  work that way, and all of them get over surprises.

### Credits

The game is made for the [RTS Micro Asset](https://iknowkingrabbit.itch.io/rts-micro-asset): pixel art by Aleksandr
Makarov (IKnowKingRabbit). The stand-in pictures and sounds in `examples/70_rts/resources` were made for this tutorial
and are part of Lumen.
