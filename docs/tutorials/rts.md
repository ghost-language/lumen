# Make a real-time strategy game

Build a base, mine ore, raise an army, and flatten whoever lives on the other side of the map. This tutorial makes a
game in the manner of *Command & Conquer* in Lumen Studio, from *New Game…* to a program that you can hand to a friend.

![The finished game](rts/finished.png)

You will use most of the editors that Lumen Studio has, each at the moment when the game needs it:

- **the sprite editor**, for a flag of your own, with a palette, frames, onion skin, an animation and a slice
- **the tileset editor**, for ground that finds its own corners, with collision, flags, depth and values
- **the map editor**, for an island with layers, and objects that say where each side begins
- **the sound editor**, for shots, explosions and an alarm
- **the song editor**, for a march that gets louder in a fight
- **the code editor**, and panels of your own to balance the game while it runs

And you will write about 2,700 lines of Ghost: soldiers that find their way, tanks that drive in one direction and aim
in another, factories with doors, harvesters, walls that join, fog over what nobody has seen, and an opponent who plays
by the same rules as you. Every chapter ends with something that runs. You should know the basics of the language: if
you don't, read [Your first game](../guides/first-game.md) and Ghost's
[tour](https://github.com/ghost-language/ghost/blob/HEAD/docs/tour.md) first.

| | |
| --- | --- |
| [1. A new game](#1-a-new-game) | [9. Ore](#9-ore) |
| [2. Sprites](#2-sprites) | [10. Shooting](#10-shooting) |
| [3. The ground](#3-the-ground) | [11. Walls and gates](#11-walls-and-gates) |
| [4. The battlefield](#4-the-battlefield) | [12. Fog and the radar](#12-fog-and-the-radar) |
| [5. Soldiers and tanks](#5-soldiers-and-tanks) | [13. The other side](#13-the-other-side) |
| [6. Finding the way](#6-finding-the-way) | [14. A march](#14-a-march) |
| [7. Buildings with doors](#7-buildings-with-doors) | [15. Balance it while it runs](#15-balance-it-while-it-runs) |
| [8. The sidebar](#8-the-sidebar) | [16. Hand it to somebody](#16-hand-it-to-somebody) |

### What you need

Lumen Studio 1.0.0 or newer. In the first betas, a game can't change auto tiles while it runs, so this game
stops with *A tilemap has no method `setAutoTile`*. The [README](../../README.md#installation) says how to install it.

### How to follow along

Above each piece of code is the file it belongs to, and where in it:

- **is new**: make the file.
- **with the imports**: put it beside the other imports. If there is one like it for that module already, this one takes
  its place.
- **below the imports**: put it right after them.
- **at the top of**, **at the end of**: put it inside of that class, before or after everything else.
- **in place of**: this replaces the function, method or constant of that name, with the comment above it. If the piece
  has more than one of them, the others are new.
- **begins anew**: this replaces everything in the file.

Shortcuts are those of a Mac. On Windows and Linux, use Ctrl instead of ⌘ and Alt instead of ⌥.

If you lose your place, the finished game is in
[`examples/70_rts`](https://github.com/ghost-language/lumen/tree/HEAD/examples/70_rts). Each file that you make in an
editor is there too, so you can also take one from there and go on.

## 1. A new game

Open Lumen Studio and choose *New Game…*. Name it `Dust and Ore`, choose the template *Empty*, and click *Create*.

![Lumen Studio with a new game](rts/1-studio.png)

A game is a folder with a `main.gs` in it, and nothing else. The files are on the left. The page in the middle is an
editor for whatever is open. On the right are panels about it, and what the game prints comes up below.

It begins with a `main.gs` that does nearly nothing. Put this there instead:

**`main.gs`** begins anew:

```ghost
import "lumen:canvas";
import "lumen:color";
import "lumen:window";

function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
}

function draw() {
    canvas.clear(99, 199, 77);
    canvas.setColor(color.white);
    canvas.print("Hello, commander", 20, 20);
}

function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
}
```

Press ⌘R. The game draws on 640 by 360 pixels, and Lumen makes each of them two by two in the window, so every pixel
stays a clean square.

Leave the game running, change the text, and save with ⌘S. It changes in the window at once. **You will hardly ever
restart this game.** Code, sprites, maps and sounds are all replaced while it runs, so keep its window beside the editor
for the rest of the tutorial.

Now break something on purpose. Write `canvas.prin`, and the editor underlines it before you save, with the name you
meant. Point at any name to see what it does, and press F1 on one to open its page in the documentation.

### What you begin with

An army takes weeks to draw, so most of the pictures are here already. Download [Lumen's
repository](https://github.com/ghost-language/lumen/archive/HEAD.zip), and drag these onto the list of files:

- from `examples/70_rts/resources`, into a folder `resources`: the folders `blue`, `red` and `effects`, and the files
  `icons.sprite` and `panel.png`
- from `docs/tutorials/rts`, into the same folder: `ground.png` and `walls.png`

The terrain is from [Sunnyside World](https://danieldiggle.itch.io/sunnyside) by Daniel Diggle. The vehicles, the
buildings and the sidebar were drawn for this tutorial, in the colors of that pack so that they belong on its ground.
The soldiers began as characters by [AxulArt](https://axulart.itch.io/small-8-direction-characters).

What is missing, you make: a flag, the two tilesets, the map, five sounds and a song.

## 2. Sprites

### Look at a tank

Open `resources/blue/tank.sprite`.

![A tank in the sprite editor](rts/2-tank.png)

The strip at the bottom is the **timeline**: layers are its rows, and frames its columns. The colored bars above the
frames are **animations**. Click *drive down-right* and press Enter, and the tracks turn. The **Preview** on the right
plays the same animation at its real size.

Look at how the tank is taken apart. *drive* has the hull and *turret* only what turns on top, and there are eight of
each, one for every 45 degrees. So a tank can aim to its left while it drives to its right.

Everything is drawn to one scale. A soldier is 16 pixels high, a tank is as long as three of them, and it just fits
through the door of the factory. Everything is also seen from the same place, from halfway up, so what lies on the
ground looks half as deep as it is wide.

Choose the Slice tool with ⇧C. There is one **slice** in this sprite, called `base`. A slice is a box with a name that
the game can read, and this one says where the tank stands on the ground. You could count those pixels and write them
into the code. But then you would have to do it again whenever you change the drawing.

### Draw a flag

When you send somebody to a place, a flag should wave there. That one is yours to draw.

1. Press ⇧⌘N. Name it `flag`, and make it 16 by 20 pixels.
2. Open *Palette Options* above the colors on the left and choose **Endesga 32**, a palette that fits this pack. You
   only need six of its colors: two greys for the pole, a yellow and two shades of orange for the cloth, and the darkest
   one for outlines. **Few colors, and each with a job**: light from above, the color itself, and shade.
3. Take the Pencil with B. Draw the pole two pixels wide, light on its left, and the cloth beside it. Put a yellow row
   on top of the cloth and a dark orange one at its bottom. Leave out the outline.

Now let it wave. Press ⌥N for a second frame, which begins as a copy of the first. Press F3 for the **onion skin**, and
you see the frame before in red through this one. Cloth moves as a wave that runs away from the pole, so shift the last
columns up by one pixel, and in the next frame the ones before them. Four frames are enough. In the fourth, look whether
it leads back to the first.

![Four frames, with the onion skin](rts/2-onion.png)

The outline comes last, as a flag that is still changing would need a new one every time. Drag over all four frames in
the timeline, press ⇧O for *Outline…*, choose the darkest color, and apply it. It goes around all of them at once.

With the four frames still selected, press F2 to make an animation of them, and name it `wave`. Set the duration to 120
ms, press Enter to play it, and correct what jumps.

![The flag, with its outline](rts/2-flag.png)

The last thing is where the flag stands. Take the Slice tool, drag a box of two by two pixels over the foot of the pole,
and type `base` into the field above the canvas. Save with ⌘S.

### Show them

All that the game knows about pictures goes into one short file.

**`art.gs`** is new:

```ghost
// The pictures. All of them are files from the pixel editor, which also say where the feet of
// a unit are, how large a building is, and where its door is.

import "ghost:math";
import { Sprite } from "lumen:image";

// How wide and high a cell of the map is.
export const TILE = 16;

// Each side has a folder with its own pictures.
const SIDES = ["blue", "red"];

// The names of the eight directions in the pictures: right, and on clockwise.
const HEADINGS = ["right", "down-right", "down", "down-left", "left", "up-left", "up", "up-right"];

// Everything is seen from halfway up, so what lies on the ground looks half as deep as it is wide.
const DEPTH = 0.5;

const icons = new Sprite("resources/icons.sprite");

// The picture of a unit or a building. Everybody gets their own, as each is at another step of it.
export function spriteOf(side, kind) { return new Sprite(`resources/${SIDES[side]}/${kind}.sprite`); }

// Which of the eight directions on the ground is the nearest to one on the screen, from 0 to 7.
// Angles are in radians: 0 is right, and a quarter of a turn further is down.
function turnOf(angle) {
    let onGround = math.atan2(math.sin(angle) / DEPTH, math.cos(angle));
    return ((onGround / math.tau * 8).round() + 8) % 8;
}

export function headingOf(angle) { return HEADINGS[turnOf(angle)]; }

// How far right and down something is that is so far ahead of whoever points there. A barrel
// ends where it does in the picture, so this has the same eight directions.
export function ahead(angle, distance) {
    let onGround = turnOf(angle) / 8 * math.tau;
    return [math.cos(onGround) * distance, math.sin(onGround) * distance * DEPTH];
}

// Draws a picture so that the middle of its slice `base` is at `x` and `y`. One without that
// slice is drawn around them.
export function drawAt(sprite, x, y) {
    let [width, height] = sprite.getDimensions();
    let base = sprite.getSlice("base") ?? { x: 0, y: 0, width, height };
    let left = (base.x + base.width / 2).floor();
    let top = (base.y + base.height / 2).floor();
    sprite.draw(x.round() - left, y.round() - top);
}

export function drawIcon(kind, x, y) {
    icons.play(kind);
    icons.draw(x, y);
}
```

`drawAt` is the reason for the slices. It draws any sprite so that its `base` is at a place in the world, whatever its
size. `turnOf` finds the picture for an angle. The ground looks half as deep as it is, so an angle on the screen isn't
the same on the ground, and dividing by `DEPTH` corrects that.

To try it, let a tank turn and wave the flag at the mouse:

**`main.gs`**, with the imports:

```ghost
import "ghost:math";
import "lumen:mouse";
import { Sprite } from "lumen:image";
import { drawAt, headingOf, spriteOf } from "./art";
```

**`main.gs`**, below the imports:

```ghost
let tank;
let flag;
```

**`main.gs`**, in place of `load`:

```ghost
function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
    tank = spriteOf(0, "tank");
    flag = new Sprite("resources/flag.sprite");
}
```

**`main.gs`**, in place of `draw`:

```ghost
function update(dt) { flag.update(dt); }

function draw() {
    canvas.clear(99, 199, 77);
    let heading = headingOf(math.angle(320, 200, mouse.x, mouse.y));
    for (let part in ["drive", "turret"]) {
        tank.play(`${part} ${heading}`);
        drawAt(tank, 320, 200);
    }
    drawAt(flag, mouse.x, mouse.y);
}
```

![A tank that looks at your flag](rts/2.png)

The game has to restart once, since `load` is what loads the sprites: press ⌘R. From then on, draw on the flag and save,
and the one in the game changes too.

**Try it:** make the flag yours. *Adjust Colors…* (⌘U) turns all of it into another color, and with *Lock alpha* the
pencil only draws on what is there already, which is good for a sign on the cloth.

## 3. The ground

A map is made of tiles, and a **tileset** says what those tiles are. In this chapter you turn a picture into one that
finds its own corners, knows what is in the way, and moves.

Open `resources/ground.png`.

![The picture with the ground](rts/3-ground.png)

It is 16 tiles wide and 12 high, with 16 pixels to a tile. There are blocks of grass, of a hill, of a path and of a
lake, then trees and small things, ore, and water. White is for the fog of war, which comes much later.

Press ⌘K for the command palette, type `tileset`, and choose *New Tileset from Image*. That makes `ground.tiles` and
opens it. It has a copy of the picture inside, so you can delete `ground.png` now. If
you keep it and change it later, the tileset offers to copy it again. *Draw* and *Set Up* at the top switch
between the picture and what is known of its tiles. *Set Up* has six pages, on the keys 1 to 6. You will need all of them.

### Auto tiles

Look at the grass in the top left corner. It is a block of 3 by 3 tiles with an edge all around, and beside it are four
tiles for the corners that go inwards. That is all somebody has to draw. An **auto tile** picks the right one of them by
looking at what is around it.

Press 3 for *Auto Tiles*, click *New Auto Tiles*, and name it `Land`. Now paint over the grass, and leave out its
edges. So Studio knows on which sides of a tile the grass goes on, and where it ends. Each tile has 3 by 3 cells for
that, which you see under the pointer. Zoom in, and:

1. Press U for the **Rectangle**. Drag from the center of the first tile, in the very top left, to the center of the last
   one of the block. All nine tiles are painted, and what is left out is their edge.
2. Drag over all of the four tiles beside it, from corner to corner.
3. In the middle of those four is a hole. Drag over its four cells with the **right button** to erase them.

![The first auto tile](rts/3-auto.png)

That covers 13 of 47 shapes. What is missing is grass that is only one tile wide, and the like. Click **Generate the
Other 34**. Studio puts them together from the quarters of what is there and adds them below the picture, where you
could still draw on them.

![All 47 shapes](rts/3-made.png)

Try it in the **Test Area** on the right: draw with the auto tile, and every edge finds itself.

Now the others, all in the same way:

| Name | Paint | First tile, counted from 0 | |
| --- | --- | --- | --- |
| `Land` | the block and its four corners | column 0, row 0 | done |
| `Hill` | the block and its four corners | column 5, row 0 | and *Generate the Other 34* |
| `Path` | the block and its four corners | column 10, row 0 | and *Generate the Other 34* |
| `Lake` | the block and its four corners | column 0, row 3 | and *Generate the Other 34* |
| `Fog` | the block and its four corners | column 5, row 3 | and *Generate the Other 34* |
| `Slab` | only the block | column 0, row 9 | the floor under buildings, which are never one tile wide |
| `Sea` | whole tiles, with **Fill Tile** (G) | columns 0, 1 and 5 of row 7 | it has no edges, as the land has them |

Grass that is the same everywhere looks like a carpet. In row 6, the first six tiles are the same grass with a tuft or a
flower on it. Choose `Land` again, and drag over these six with **Fill Tile**. Now seven tiles have the same shape, and
Studio picks one at random. Plain grass should be the usual one, so click the middle of the block and give it a
**Probability** of 40. Do the same for the sea, with 12 for its first tile.

![Forty times grass for one tuft](rts/3-probability.png)

### What moves

Press 4 for *Animations*. Drag over the four tiles that begin at column 1 of row 7, and set 260 ms: that is a small
wave. The next four are a glint on the water, for which 300 ms are better. Wherever one of them is on a map, it moves.

![Water that moves](rts/3-animations.png)

### What is in the way

Press 1 for *Collision* and click the bottom half of each tree, the rock and the stump. Whatever is red can't be walked
on. The crowns of the trees stay as they are, since somebody can stand behind those. The sea and the hills need nothing:
for them, the map will say that a whole layer blocks.

![The trunks are in the way](rts/3-collision.png)

### What is in front

A soldier who stands below a tree is in front of it, and one above it is behind it. To draw that right, the game has to
know which tiles belong to one thing, and where that touches the ground.

Press 5 for *Depth*. Drag over the first tree, all 2 by 2 tiles of it, then over the second, and over the fir, which is
2 wide and 3 high. The line at the bottom of each is where it stands.

![Depth](rts/3-depth.png)

### What the game should know

Two things about the ground are only for the game.

Press 2 for *Flags*, click *New Flag*, and name it `road`. Drag over the path at the top, and over all of the generated
path tiles below. Vehicles will be faster there. A **flag** is a yes or no, and what it means is up to your code.

![A flag for the road](rts/3-flags.png)

Press 6 for *Values*. In row 6, from column 6 on, there is ore: two small heaps, two middling ones and two large ones.
Click the first, choose *Add Value*, type `amount`, press Tab, and type `100`. Give the second 100 too, the next two
200, and the large ones 300. A **value** is a flag with something in it.

![How much ore is in a heap](rts/3-values.png)

Save. If you want to compare, the finished one is in `examples/70_rts/resources`.

## 4. The battlefield

### Draw an island

Press ⇧⌘M for a new map. Name it `battlefield`, choose `ground.tiles`, and make it 144 tiles wide and 108 high. That is
a lot of ground: armies need room.

![A new map](rts/4-new.png)

A map has **layers**, which lie on top of each other like sheets of paper. Three are there already. Double-click
*Ground* and name it `Sea`. Choose the auto tile *Sea* below the map, press G for the bucket, and click. Then set
*Collision* of the layer to **All tiles**, on the left. Whatever is on it can't be walked on.

Name the next layer `Land`. The island is two gestures:

1. Take the Stamp with B, choose the auto tile *Land*, and draw the coast in one stroke, all the way around, with a wide
   brush. For that, drag over the map with the Eyedropper (I) to pick up a piece of 3 by 3 tiles of land that you drew
   before.
2. Press G and click inside of it.

There is land now, and the sea below still blocks. Set *Collision* of `Land` to **Walkable**. That clears a path over
what is below, as a bridge does.

Click the + beside *Layers* for each of the others, choose `ground.tiles`, and drag them until the order is this one,
from the top:

| Layer | Drawn with | Collision |
| --- | --- | --- |
| `Fog` | nothing yet | None |
| `Trees` | 2 by 2 tiles of a tree, or 2 by 3 of the fir | From tileset |
| `Trees 2` | the same, for trees that stand so close that they overlap | From tileset |
| `Ore` | the heaps in row 6 | None |
| `Slabs` | nothing yet | None |
| `Details` | flowers, stones and mushrooms | None |
| `Hills` | *Hill* | All tiles |
| `Lakes` | *Lake* | All tiles |
| `Paths` | *Path* | None |

The two empty ones are for the game, which will draw on them while it is played. It knows the layers by their names, so
write those exactly as they are here.

For a tree, drag over its tiles below the map, and click on the map wherever you want one. Draw paths three tiles wide
or more, so that tanks can pass each other. Hold ⇧ for a straight line.

![Trees](rts/4-trees.png)

Think like a player while you draw. Each side needs an open place for its base, with ore not far away and more of it in
the middle, where they will fight about it. Hills, lakes and forests make narrow ways that are good to defend.

![The whole island](rts/4-map.png)

You could spend an evening on this, and you should at some point. If you want to go on now, copy `battlefield.map` from
`examples/70_rts/resources`. The pictures from here on have that one.

### Say where things are

The game has to know where each side begins. You could write two numbers into the code. But then you would have to find
new ones whenever you change the island. An **object** is a place on the map that the game can ask for.

Choose the layer *Objects* and press O. Drag a box where the blue base should be, on the left. Below the map is what is
known about it:

1. Name it `Blue base`, with the kind `base`, and make it 96 by 48 pixels, which is the size of its first building.
2. *Add Value*, and type `side`, Tab, `blue`.
3. Click somewhere below the box. That adds a point. Name it `Blue base rally`, with the kind `rally`. Soldiers will
   wait there.
4. Click the box again and choose *Add Link*. Name it `rally`, and choose the point. An arrow goes from one to the
   other.

![A base and the place where its soldiers wait](rts/4-objects.png)

Do the same for `Red base` on the other side, with `red` as its side. Save.

### Put it on the screen

The game asks the map about everything, so there is one object that has it.

**`world.gs`** is new:

```ghost
// The map, what stands on it, and what the player has seen of it.
//
// A cell is one number: 0 is the top left, 1 is right of it, and each row goes on where the
// last one ended. All that is known about the cells is in lists with one entry for each.

import { Tilemap } from "lumen:map";
import { TILE } from "./art";

class World {
    columns = 0;
    rows = 0;
    // The map from the map editor. What changes in the game changes in it, too.
    map = null;

    load(path) {
        this.map = new Tilemap(path);
        this.columns = this.map.getColumns();
        this.rows = this.map.getRows();
    }

    // Where a side begins: the cell for its first building, and the one where its soldiers wait.
    startOf(name) {
        let base = this.map.getObjects("base").find((it) => it.values.side == name);
        let rally = this.map.getObject(base.values.rally);
        return [this.cellAt(base.x, base.y), this.cellAt(rally.x, rally.y)];
    }

    get width() { return this.columns * TILE; }
    get height() { return this.rows * TILE; }

    cell(column, row) { return row * this.columns + column; }
    column(cell) { return cell % this.columns; }
    row(cell) { return (cell / this.columns).floor(); }

    has(column, row) {
        return column >= 0 and row >= 0 and column < this.columns and row < this.rows;
    }

    // The cell there, or the nearest one if that is outside.
    inside(column, row) {
        return this.cell(column.clamp(0, this.columns - 1), row.clamp(0, this.rows - 1));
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
}

export const world = new World();
```

A place can be written down in three ways, and most of this file goes from one to another. `x` and `y` are pixels in the
world. A *column* and a *row* are those of a tile. And a *cell* is both of these in one number, which is what the game
uses most, since one number can be compared, kept in a list, and be the key of a map.

`startOf` finds the objects that you drew: a base by its `side`, and then the rally point that it is linked to.

The island is far larger than the screen, so there is a camera.

**`camera.gs`** is new:

```ghost
// Which part of the world is on the screen.

import "ghost:math";
import "lumen:canvas";
import "lumen:keyboard";
import "lumen:mouse";
import "lumen:window";
import { world } from "./world";

// How much of the screen shows the world. The rest is the sidebar.
export const VIEW = { width: 512, height: 360 };

const SPEED = 420;
const EDGE = 3;

// How large the world is drawn: 1 is as large as the sidebar, and less shows more of it.
const USUAL = 0.6;
const LEAST = 0.4;
const MOST = 2;

class Camera {
    x = 0;
    y = 0;
    zoom = 1;

    // The zoom that the player asked for, and how far the wheel turned towards the next one.
    private wanted = USUAL;
    private turned = 0;

    // Whether the mouse was ever here. Before that it is at 0, 0, which is an edge.
    hasMouse = false;

    // How much of the world is on the screen.
    get width() { return VIEW.width / this.zoom; }
    get height() { return VIEW.height / this.zoom; }

    // Every pixel of a picture covers a whole number of pixels on the screen, so that all of them
    // have the same size. That is why there are steps, and why they depend on the window.
    private step(zoom) {
        let least = (LEAST * window.scale).ceil();
        let most = math.max(least, (MOST * window.scale).floor());
        return math.clamp((zoom * window.scale).round(), least, most);
    }

    // Turns the wheel. What is under the mouse stays there.
    turnWheel(turns) {
        this.turned += turns;
        let steps = math.sign(this.turned) * this.turned.abs().floor();
        if (steps == 0) { return; }
        this.turned -= steps;
        let [x, y] = this.toWorld(mouse.x, mouse.y);
        this.wanted = this.step(this.step(this.wanted) / window.scale + steps / window.scale) / window.scale;
        this.zoom = this.wanted;
        this.moveTo(x - mouse.x / this.zoom, y - mouse.y / this.zoom);
    }

    update(dt) {
        // The window may have another size by now.
        this.zoom = this.step(this.wanted) / window.scale;
        let isAtEdge = (it) => this.hasMouse and window.focused and it;
        let across = 0;
        let down = 0;
        if (keyboard.isDown("Left") or isAtEdge(mouse.x < EDGE)) { across -= 1; }
        if (keyboard.isDown("Right") or isAtEdge(mouse.x >= window.width - EDGE)) { across += 1; }
        if (keyboard.isDown("Up") or isAtEdge(mouse.y < EDGE)) { down -= 1; }
        if (keyboard.isDown("Down") or isAtEdge(mouse.y >= window.height - EDGE)) { down += 1; }
        let distance = SPEED * dt / this.zoom;
        this.moveTo(this.x + across * distance, this.y + down * distance);
    }

    // Moves the top left corner, but never past the end of the world.
    moveTo(x, y) {
        this.x = math.clamp(x, 0, world.width - this.width);
        this.y = math.clamp(y, 0, world.height - this.height);
    }

    lookAt(x, y) {
        this.zoom = this.step(this.wanted) / window.scale;
        this.moveTo(x - this.width / 2, y - this.height / 2);
    }

    // What is in the world at a place on the screen.
    toWorld(x, y) { return [x / this.zoom + this.x, y / this.zoom + this.y]; }

    // Whether something there is on the screen, or a part of it.
    shows(x, y, margin = 0) {
        let isAcross = x >= this.x - margin and x <= this.x + this.width + margin;
        return isAcross and y >= this.y - margin and y <= this.y + this.height + margin;
    }

    // Between these two, everything is drawn in the world, and only in its part of the screen.
    begin() {
        canvas.push("all");
        canvas.scale(this.zoom);
        canvas.translate(-this.x.round(), -this.y.round());
        this.onlyBelow(this.y.round());
    }

    end() { canvas.pop(); }

    // From here on, only what is below a height in the world is drawn.
    onlyBelow(y) {
        let top = math.max(y.round(), this.y.round());
        let bottom = this.y.round() + this.height;
        canvas.setScissor(this.x.round(), top, this.width, math.max(0, bottom - top));
    }

    // Calls a function for every cell on the screen.
    eachCell(act) {
        let [left, top] = world.map.toTile(this.x, this.y);
        let [right, bottom] = world.map.toTile(this.x + this.width, this.y + this.height);
        for (let row in top..bottom) {
            for (let column in left..right) { act(column, row); }
        }
    }
}

export const camera = new Camera();
```

The left 512 pixels of the screen show the world, and the rest is kept for the sidebar. `toWorld` answers what is at a
place on the screen, and between `begin` and `end` everything is drawn in the world.

`step` is the part to look at twice. Pixel art looks bad when some of its pixels are drawn two wide and others three. So
the camera doesn't zoom to any size, but only to those where each pixel of a picture has the same whole number of pixels
on your display. `turnWheel` also keeps what is under the mouse where it is, so you can zoom in on something by pointing
at it.

`main.gs` was only for trying things out. Now it becomes the game.

**`main.gs`** begins anew:

```ghost
// A real-time strategy game in the manner of the classics: mine ore, build a base, and
// destroy the other one. docs/tutorials/rts.md says how it is made, step by step.

import "lumen:canvas";
import "lumen:mouse";
import "lumen:window";
import { camera, VIEW } from "./camera";
import { world } from "./world";

function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
    begin();
}

function begin() {
    world.load("resources/battlefield.map");
    let [start] = world.startOf("blue");
    camera.lookAt(...world.middle(start));
}

function update(dt) { camera.update(dt); }

function draw() {
    canvas.clear(24, 20, 37);
    camera.begin();
    world.map.draw(0, 0);
    camera.end();
}

function mousemoved(x, y, byX, byY) { camera.hasMouse = true; }

function wheelmoved(x, y) {
    if (mouse.x < VIEW.width) { camera.turnWheel(y); }
}

function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
}
```

![The island in the game](rts/4.png)

**Try it:** put the game beside the map editor, draw a lake, and press ⌘S. It is in the game before you let go of the
key.

## 5. Soldiers and tanks

### What they are

Everything that can be bought is in one file, with its price and what it can do. To balance the game you will only
change this one.

**`data.gs`** is new:

```ghost
// What everything costs, needs and can do. To change the balance, change this file.

// `versus` is how much of the damage gets through to each sort of armor. `barrel` is how far
// the end of the barrel is from the middle, `up` how high it is, `kick` how far a shot pushes it
// back, and `turn` how fast it can be aimed, in radians a second.
const RIFLE = {
    range: 6, damage: 6, reload: 0.6, shot: "bullet", speed: 340, barrel: 11, up: 4, kick: 0, turn: 14,
    versus: { soldier: 1, vehicle: 0.3, building: 0.25 },
};
const ROCKET = {
    range: 8, damage: 24, reload: 1.8, shot: "missile", speed: 180, barrel: 9, up: 6, kick: 0, turn: 14,
    versus: { soldier: 0.3, vehicle: 1, building: 0.8 },
};
const MACHINE_GUN = {
    range: 6.5, damage: 7, reload: 0.35, shot: "bullet", speed: 380, barrel: 17, up: 23, kick: 1, turn: 9,
    versus: { soldier: 1, vehicle: 0.4, building: 0.2 },
};
const CANNON = {
    range: 8, damage: 28, reload: 1.5, shot: "shell", speed: 300, barrel: 32, up: 20, kick: 2, turn: 4,
    versus: { soldier: 0.4, vehicle: 1, building: 1 },
};
const TWIN_CANNON = {
    range: 8, damage: 28, reload: 1.5, shot: "shell", speed: 300, barrel: 24, up: 12, kick: 2, turn: 4,
    versus: { soldier: 0.4, vehicle: 1, building: 1 },
};
const LOOKOUT_GUN = {
    range: 9, damage: 7, reload: 0.3, shot: "bullet", speed: 380, barrel: 11, up: 35, kick: 0, turn: 9,
    versus: { soldier: 1, vehicle: 0.35, building: 0.2 },
};

// `power` is what a building makes, or takes if it is below zero, and `sight` is in cells, like the
// range of a weapon. How large a building is and where its door is, its picture says. Walls are
// `tiles` instead: the names of their auto tiles for both sides.
export const BUILDINGS = {
    yard: {
        name: "Construction Yard", cost: 0, health: 1200, power: 20, sight: 15,
    },
    power: {
        name: "Power Plant", cost: 300, health: 400, power: 100, sight: 9,
        needs: ["yard"],
    },
    refinery: {
        name: "Refinery", cost: 1200, health: 700, power: -40, sight: 10,
        needs: ["yard", "power"],
    },
    barracks: {
        name: "Barracks", cost: 300, health: 500, power: -20, sight: 10,
        needs: ["yard", "power"],
    },
    factory: {
        name: "War Factory", cost: 1000, health: 800, power: -40, sight: 10,
        needs: ["yard", "refinery"],
    },
    turret: {
        name: "Gun Turret", cost: 400, health: 400, power: -20, sight: 12,
        needs: ["yard", "barracks"], weapon: TWIN_CANNON,
    },
    sandbags: {
        name: "Sandbags", cost: 20, health: 120, power: 0, sight: 2,
        needs: ["yard", "barracks"], isFence: true, tiles: ["Sandbags", "Sandbags"],
    },
    wall: {
        name: "Stone Wall", cost: 60, health: 400, power: 0, sight: 2,
        needs: ["yard", "barracks"], isFence: true, tiles: ["Blue wall", "Red wall"],
    },
    gate: {
        name: "Gate", cost: 150, health: 400, power: 0, sight: 3,
        needs: ["yard", "barracks"], isFence: true, isGate: true, turned: "gateDown",
    },
    // The same one for a wall that goes up and down.
    gateDown: {
        name: "Gate", cost: 150, health: 400, power: 0, sight: 3,
        needs: ["yard", "barracks"], isFence: true, isGate: true, turned: "gate",
    },
    tower: {
        name: "Guard Tower", cost: 250, health: 250, power: 0, sight: 14,
        needs: ["yard", "barracks"], weapon: LOOKOUT_GUN,
    },
};

// `speed` is in pixels a second and `turn` in radians a second. `needs` is the building that a
// unit comes out of. `tracks` is how far those of a vehicle are from its middle, and `mount` where
// its turret is, ahead of the middle.
export const UNITS = {
    rifle: {
        name: "Rifleman", needs: ["barracks"], cost: 100, health: 50, speed: 28, turn: 14,
        sight: 9, armor: "soldier", weapon: RIFLE,
    },
    rocket: {
        name: "Rocket Soldier", needs: ["barracks"], cost: 250, health: 45, speed: 24, turn: 14,
        sight: 10, armor: "soldier", weapon: ROCKET,
    },
    buggy: {
        name: "Buggy", needs: ["factory"], cost: 400, health: 120, speed: 72, turn: 8,
        sight: 13, armor: "vehicle", tracks: 12, weapon: MACHINE_GUN, mount: -5,
    },
    tank: {
        name: "Tank", needs: ["factory"], cost: 700, health: 300, speed: 42, turn: 5,
        sight: 10, armor: "vehicle", tracks: 14, weapon: CANNON, mount: 0,
    },
    harvester: {
        name: "Harvester", needs: ["factory"], cost: 900, health: 400, speed: 42, turn: 5,
        sight: 8, armor: "vehicle", tracks: 14,
    },
};

export function dataOf(kind) { return BUILDINGS[kind] ?? UNITS[kind]; }

// How many credits of work are done in a second.
export const BUILD_SPEED = 80;
```

Weapons come first because more than one of them could use the same. `versus` is what makes a strategy game: a rifle is
good against soldiers and nearly useless against a tank, and a rocket is the other way around. So nobody wins with only
one kind of unit. The buildings and the weapons have to wait a few chapters.

### A thing on the battlefield

Tanks, soldiers and buildings have a lot in common. They belong to a side, have some health, and point somewhere.

**`thing.gs`** is new:

```ghost
// What units and buildings have in common: they belong to a side, can be hurt, and may
// have a weapon.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { ahead, drawAt, headingOf, spriteOf } from "./art";

// Turns an angle towards another one, the short way around, by no more than `most`.
export function turned(angle, wanted, most) {
    let by = wanted - angle;
    by -= (by / math.tau).round() * math.tau;
    return angle + by.clamp(-most, most);
}

export class Thing {
    x = 0;
    y = 0;
    health = 0;
    isDead = false;

    // Which way it points, and which way its weapon does.
    angle = math.pi / 2;
    aim = math.pi / 2;

    // What it looks like, and the turret on top if the picture has one.
    sprite = null;
    turret = null;

    constructor(readonly side, readonly kind, readonly data) {
        this.health = data.health;
        this.sprite = spriteOf(side.index, kind);
        if (this.sprite.getAnimations().contains("turret right")) { this.turret = this.sprite.clone(); }
    }

    get share() { return this.health / this.data.health; }

    // Whoever has no turret turns all of itself.
    aimAt(angle, dt) {
        this.aim = turned(this.aim, angle, this.data.weapon.turn * dt);
        if (this.turret == null) { this.angle = this.aim; }
    }

    // Where its turret is, which on a buggy is behind the middle.
    get mount() {
        let [x, y] = ahead(this.angle, this.data.mount ?? 0);
        return [this.x.round() + x.round(), this.y.round() + y.round()];
    }

    drawTurret() {
        this.turret.play(`turret ${headingOf(this.aim)}`);
        drawAt(this.turret, ...this.mount);
    }

    drawHealth(width, top) {
        let left = (this.x - width / 2).round();
        canvas.setColor(24, 20, 37);
        canvas.filledRectangle(left - 1, top.round() - 1, width + 2, 4);
        canvas.setColor(this.share > 0.5 ? color.green : this.share > 0.25 ? color.yellow : color.red);
        canvas.filledRectangle(left, top.round(), math.max(1, (width * this.share).round()), 2);
        canvas.setColor(color.white);
    }
}
```

There are two angles, `angle` for the body and `aim` for the weapon. Whether something has a turret, its picture says:
if it has an animation called `turret right`, then it has one.

`turned` is worth keeping for other games. An angle of 350 degrees and one of 10 are close to each other, but their
difference is 340. Taking away whole turns until the rest is as small as possible gives the short way around.

### Units

**`unit.gs`** is new:

```ghost
// Soldiers and vehicles: how they get around, and what they do on their own.

import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { ahead, drawAt, headingOf } from "./art";
import { UNITS } from "./data";
import { ground } from "./ground";
import { Thing, turned } from "./thing";
import { world } from "./world";

export class Unit extends Thing {
    // The cell that it is on, or on its way into. Nobody else can have that one.
    cell;

    // How far it has gone, which leaves tracks behind.
    private driven = 0;

    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        // Nobody is exactly as fast as the others, so that they don't march in step.
        this.sprite.setSpeed(random.random(0.9, 1.1));
    }

    get isSoldier() { return this.data.armor == "soldier"; }

    // Where it touches the ground at the front.
    get front() { return this.y + (this.isSoldier ? 3 : 11); }

    update(dt) {
        let isMoving = this.move(dt);
        this.show(isMoving ? "walk" : "idle", dt);
    }

    // Plays the animation for what it does. Vehicles only have one, which stops when they do.
    private show(pose, dt) {
        this.sprite.play(`${this.isSoldier ? pose : "drive"} ${headingOf(this.angle)}`);
        if (this.isSoldier or pose == "walk") { this.sprite.update(dt); }
    }

    // Goes on to the middle of its cell, and answers whether it is not there yet.
    move(dt) {
        let [x, y] = world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        if (distance <= 0.5) { return false; }
        this.driveTo(x, y, distance, dt);
        return true;
    }

    private driveTo(x, y, distance, dt) {
        let wanted = math.angle(this.x, this.y, x, y);
        let before = this.angle;
        // The last bit is too short to turn for.
        if (distance > 3) { this.angle = turned(this.angle, wanted, this.data.turn * dt); }
        // A turret stays on the vehicle, and turns along with it.
        this.aim += this.angle - before;

        // It only gets ahead as far as it points there, so it slows down in a curve, and turns on
        // the spot for what is behind it.
        let ahead = distance > 3 ? math.max(0, math.cos(wanted - this.angle)) : 1;
        // Roads are faster than grass.
        let speed = this.data.speed * (world.isRoad(this.x, this.y) ? 1.3 : 1);
        let step = math.min(distance, speed * ahead * ahead * dt);
        let heading = distance > 3 ? this.angle : wanted;
        this.x += math.cos(heading) * step;
        this.y += math.sin(heading) * step;
        this.leaveTracks(step + (this.angle - before).abs() * 6);
    }

    private leaveTracks(step) {
        let before = (this.driven / 5).floor();
        this.driven += step;
        if (this.isSoldier or (this.driven / 5).floor() == before) { return; }
        // The tracks are to its left and its right, which is ahead for somebody a quarter turned.
        let [x, y] = ahead(this.angle, 1);
        for (let by in [-this.data.tracks, this.data.tracks]) {
            ground.mark(this.x - y * 2 * by, this.y + x / 2 * by, 5, 4);
        }
    }

    draw() { this.drawSelf(); }

    drawSelf() {
        drawAt(this.sprite, this.x, this.y);
        if (this.turret != null) { this.drawTurret(); }
    }

    // Four corners around it, and its health above.
    drawSelection() {
        let width = this.isSoldier ? 18 : 48;
        let height = this.isSoldier ? 21 : 44;
        let left = this.x.round() - width / 2;
        let top = this.y.round() + (this.isSoldier ? 4 : 16) - height;
        canvas.setColor(color.white);
        for (let [x, y] in [[0, 0], [1, 0], [0, 1], [1, 1]]) {
            let edge = [left + x * (width - 1), top + y * (height - 1)];
            canvas.filledRectangle(edge[0] - x * 3, edge[1], 4, 1);
            canvas.filledRectangle(edge[0], edge[1] - y * 3, 1, 4);
        }
        this.drawHealth(this.isSoldier ? 14 : 34, top - 5);
    }

    moveTo(cell) { this.cell = cell; }
}
```

`driveTo` is what makes a vehicle feel heavy. It doesn't slide to where it should go. It turns towards it, as fast as
its kind can turn, and drives in the direction that it points to right now. With something behind it, `ahead` is 0, so
it turns on the spot first. Set `turn` of the tank to 1 to see it work.

For the roads, `world` asks the map for the flag that you set in the tileset:

**`world.gs`**, at the end of `World`:

```ghost
    // Whether there is a road at a place. The tiles of one have that flag.
    isRoad(x, y) { return this.map.hasFlag("road", x, y); }
```

### Tracks on the ground

**`ground.gs`** is new:

```ghost
// What the battle leaves on the ground. The map has the ground itself, and this goes over it.

import "lumen:canvas";
import "lumen:color";
import { Target } from "lumen:canvas";
import { world } from "./world";

class Ground {
    // One picture as large as the map. However much is in it, a frame only has to draw that.
    private picture = null;
    private marks = [];

    clear() {
        this.picture = new Target(world.width, world.height);
        this.marks = [];
    }

    // What drives over the grass wears it down.
    mark(x, y, width, height) { this.marks.push([x, y, width, height]); }

    // All of it goes into the picture at once, as changing the target takes time.
    update() {
        if (this.marks.isEmpty()) { return; }
        canvas.setTarget(this.picture);
        canvas.setColor(74, 47, 53, 0.06);
        for (let [x, y, width, height] in this.marks) {
            canvas.filledRectangle(x - width / 2, y - height / 2, width, height);
        }
        canvas.setColor(color.white);
        canvas.setTarget();
        this.marks = [];
    }

    draw() { this.picture.draw(0, 0); }
}

export const ground = new Ground();
```

After an hour there will be a hundred thousand marks. Nobody can draw those in every frame. So they are drawn once, into
a **target**, which is a picture that the game draws itself, and from then on only that is drawn. Each mark is nearly
transparent, so ground where many have driven gets darker than ground where one did.

### Whose they are

**`side.gs`** is new:

```ghost
// One of the two sides: its money, its power, what it has and what it is making. The player
// and the computer have one each, and the rules are the same for both.

import { Unit } from "./unit";

export class Side {
    units = [];

    constructor(readonly index, readonly isPlayer) {}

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

### Give orders

A strategy game is played with the mouse, and everybody already knows how. A click selects one, a box selects many, a
double click selects all of a kind, and the right button sends them.

**`pointer.gs`** is new:

```ghost
// What the mouse does in the world: selecting, giving orders, and placing buildings.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:mouse";
import { camera, VIEW } from "./camera";
import { world } from "./world";

export class Pointer {
    selected = [];
    private groups = {};

    // Where in the world the button went down, while a box is drawn.
    private start = null;

    constructor(private side) {}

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
        if (cell == null) { return; }
        for (let unit in this.selected) { unit.moveTo(cell); }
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
        // What is seen of a unit is above the place where it stands.
        let distance = (it) => math.distance(it.x, it.y - (it.isSoldier ? 7 : 10), x, y);
        let near = side.units.filter((it) => distance(it) < (it.isSoldier ? 10 : 20));
        return near.sort((a, b) => distance(a) - distance(b)).first();
    }

    // Until there is somebody to shoot at, turrets follow the mouse.
    update(dt) {
        let [x, y] = camera.toWorld(mouse.x, mouse.y);
        for (let unit in this.selected.filter((it) => it.turret != null)) {
            unit.aimAt(math.angle(unit.x, unit.y, x, y), dt);
        }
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

A box that is less than four pixels large was meant as a click. And a box around everything leaves the harvesters out,
since nobody wants to send those into a battle by accident.

### All of it together

**`main.gs`**, with the imports:

```ghost
import { ground } from "./ground";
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
    world.load("resources/battlefield.map");
    ground.clear();
    sides = [new Side(0, true), new Side(1, false)];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        for (let step, kind in ["rifle", "rocket", "buggy", "tank"]) { side.addUnit(kind, rally + step * 4); }
    }
    pointer = new Pointer(sides[0]);
    camera.lookAt(sides[0].units[0].x, sides[0].units[0].y);
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    camera.update(dt);
    for (let side in sides) { side.update(dt); }
    ground.update();
    pointer.update(dt);
}
```

**`main.gs`**, in place of `draw`:

```ghost
function draw() {
    camera.begin();
    world.map.drawSorted(things());
    pointer.draw();
    camera.end();
}

// What the map draws among its trees and walls. Whatever touches the ground further down is nearer, so
// it is drawn later and hides what is behind it. The ground comes first.
function things() {
    let all = [{ y: -1, draw: drawGround }];
    for (let side in sides) {
        for (let it in side.units) {
            if (camera.shows(it.x, it.y, 90)) { all.push({ y: it.front, draw: () => it.draw() }); }
        }
    }
    return all;
}

function drawGround() { ground.draw(); }
```

**`main.gs`**, in place of `mousemoved`:

```ghost
function mousemoved(x, y, byX, byY) { camera.hasMouse = true; }

function mousepressed(x, y, button, clicks) {
    if (x < VIEW.width) { pointer.pressed(...camera.toWorld(x, y), button, clicks); }
}

function mousereleased(x, y, button) { pointer.released(button); }
```

**`main.gs`**, in place of `keypressed`:

```ghost
function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if (key == "Escape") { pointer.selected = []; }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

`drawSorted` is the answer to a question that every game seen from above has: who is in front? The rule is to draw
things in the order of **where they touch the ground**, from the top of the screen to the bottom. It is not where their
middle is, since a tank is much longer than a soldier. That is what `front` is for. The map sorts its trees in between,
by the *Depth* that you gave them.

![Turrets that follow the mouse](rts/5.png)

Select the tank, send it somewhere, and move the mouse around while it drives. Hull and turret go their own ways.

**Try it:** drive down a road and beside it. Then send everybody to the other side of a lake. They go straight through
the water and end up in one heap. That is what the next chapter is about.

## 6. Finding the way

### What is in the way

The map knows which places are solid. Asking it a thousand times a frame would be slow, so the world asks once for each
cell and keeps the answers. It also keeps who is where.

**`world.gs`**, with the imports:

```ghost
import "ghost:math";
```

**`world.gs`**, below the imports:

```ghost
// The eight ways out of a cell: right, and on clockwise.
export const WAYS = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];
```

**`world.gs`**, at the top of `World`:

```ghost
    isBlocked = [];
    units = [];
    buildings = [];

    // How many of the cells around each are blocked. Vehicles keep away from those.
    narrow = [];
```

**`world.gs`**, in place of `load` in `World`:

```ghost
    load(path) {
        this.map = new Tilemap(path);
        this.columns = this.map.getColumns();
        this.rows = this.map.getRows();
        let cells = 0..<this.columns * this.rows;
        this.isBlocked = cells.map((it) => this.map.isSolid(...this.middle(it)));
        this.units = cells.map((it) => null);
        this.buildings = cells.map((it) => null);
        this.narrow = cells.map((it) => 0);
        for (let cell, it in this.isBlocked) {
            if (it) { this.addNarrow(cell, 1); }
        }
    }

    private addNarrow(cell, by) {
        for (let [across, down] in WAYS) {
            let beside = this.inside(this.column(cell) + across, this.row(cell) + down);
            this.narrow[beside] += by;
        }
    }
```

**`world.gs`**, at the end of `World`:

```ghost
    // How many steps it is from one cell to another, if nothing is in the way.
    steps(a, b) {
        let across = (this.column(a) - this.column(b)).abs();
        let down = (this.row(a) - this.row(b)).abs();
        return math.max(across, down);
    }

    // Whether a unit could go there. Some buildings let some units through.
    isOpen(cell, unit = null) {
        if (this.isBlocked[cell]) { return false; }
        let building = this.buildings[cell];
        return building == null or (unit != null and building.lets(unit));
    }

    // Whether there is room for all of a unit. A soldier needs one cell, and a vehicle also those
    // beside it, or it would drive with a track inside of a wall.
    fits(cell, unit) {
        if (unit.isSoldier) { return this.isOpen(cell, unit); }
        let column = this.column(cell);
        if (column == 0 or column == this.columns - 1) { return false; }
        return this.isOpen(cell, unit) and this.isOpen(cell - 1, unit) and this.isOpen(cell + 1, unit);
    }

    // Whether a unit may stay there. A barrel is longer than its tank, so one that is parked beside
    // a wall would have it stuck in there.
    canPark(cell, unit) {
        if (!this.fits(cell, unit)) { return false; }
        return unit.isSoldier or (this.isOpen(cell - 2, unit) and this.isOpen(cell + 2, unit));
    }

    // Whether nobody stands there, not even with a part of a vehicle.
    isFree(cell) {
        let isWide = (it) => it != null and !it.isSoldier;
        if (isWide(this.units[cell - 1]) or isWide(this.units[cell + 1])) { return false; }
        return this.units[cell] == null and this.isOpen(cell);
    }

    // Whether two units would touch if they were in these cells. A vehicle is three cells wide
    // and two deep.
    touches(unit, cell, other, there) {
        let across = (this.column(cell) - this.column(there)).abs();
        let down = (this.row(cell) - this.row(there)).abs();
        if (unit.isSoldier and other.isSoldier) { return cell == there; }
        if (unit.isSoldier or other.isSoldier) { return across < 2 and down < 1; }
        return across < 3 and down < 2;
    }

    // Who is in the way of a unit that wants to go to a cell, or `null`. Whoever touches it
    // already is not in the way as long as they don't get any closer.
    blocker(unit, cell) {
        for (let down in -1..1) {
            for (let across in -2..2) {
                let there = this.inside(this.column(cell) + across, this.row(cell) + down);
                let other = this.units[there];
                if (other == null or there == unit.cell or !this.touches(unit, cell, other, there)) { continue; }
                if (there == cell or this.steps(there, cell) < this.steps(there, unit.cell)) { return other; }
            }
        }
        return null;
    }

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
                if (this.has(column, row) and !known.has(beside) and !this.isBlocked[beside]) {
                    known[beside] = true;
                    queue.push(beside);
                }
            }
        }
        return found;
    }

    // A place for each unit, as near to a cell as there is room, so that none of them touch.
    placesFor(units, near) {
        let cells = this.freeCells(near, units.length() * 9 + 9);
        let taken = [];
        return units.map((unit) => {
            let place = cells.find((it) => {
                return this.canPark(it, unit) and !taken.some(([other, there]) => this.touches(unit, it, other, there));
            });
            taken.push([unit, place ?? near]);
            return place ?? near;
        });
    }
```

This is where a soldier and a tank are not the same. A soldier fits into one cell. A tank is three cells wide, and its
barrel is longer still. If the game only looked at the cell in its middle, it would drive with one track through every
wall. So there are three questions instead of one:

- `isOpen`: could somebody go there at all?
- `fits`: is there room for all of this unit? A vehicle also needs the cells to its left and right.
- `canPark`: is there room for its barrel as well, once it stands there?

And `touches` says how near two units may get: soldiers stand in the next cell, and tanks keep three columns or two rows
between them.

`blocker` has an exception in it that took some games to find out. Two tanks that are too close already, because one
just came out of a factory, must be allowed to drive apart. So somebody who touches you isn't in the way, as long as you
don't get closer.

### A*

**`path.gs`** is new:

```ghost
// The way from one cell to another: A*, which looks at the most promising cell first.

import "ghost:math";
import { WAYS, world } from "./world";

const DIAGONAL = 1.4;
const NARROW = 0.6;

// How much more the rest of the way counts than what is behind. With 1 it finds the shortest way
// there is. With more it tries what leads ahead first, which is nearly as short and found much
// sooner.
const HASTE = 1.5;

// After looking at this many cells it gives up, and goes as near as it can. A way around others is
// short or there is none: they stand where everybody wants to be.
const ENOUGH = 1500;
const ENOUGH_AROUND = 250;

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
export function findPath(unit, goal, avoidsUnits = false) {
    let start = unit.cell;
    let costs = {};
    let before = {};
    let isDone = {};
    let isVehicle = !unit.isSoldier;
    let isStuck = !world.fits(start, unit);
    let looked = 0;
    let open = new Heap();
    let nearest = start;
    let least = guess(start, goal);
    costs[start] = 0;
    open.push(start, least);

    let enough = avoidsUnits ? ENOUGH_AROUND : ENOUGH;
    while (!open.isEmpty() and looked < enough) {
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
                // Whoever is somewhere too narrow already, as a wall was built there, may get out.
                let fits = isStuck ? world.isOpen(beside, unit) : world.fits(beside, unit);
                if (!fits) { continue; }
                if (avoidsUnits and world.blocker(unit, beside) != null) { continue; }
            }
            let isDiagonal = across != 0 and down != 0;
            // Nobody squeezes through between two corners.
            let hasRoom = world.fits(cell + across, unit) and world.fits(beside - across, unit);
            if (isDiagonal and !hasRoom and !isStuck) { continue; }
            let cost = costs[cell] + (isDiagonal ? DIAGONAL : 1);
            // A vehicle needs more room than its cell, so it goes along walls only if it has to.
            if (isVehicle) { cost += math.min(world.narrow[beside], 3) * NARROW; }
            if (cost < (costs[beside] ?? math.infinity)) {
                costs[beside] = cost;
                before[beside] = cell;
                open.push(beside, cost + guess(beside, goal) * HASTE);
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
    if (!path.isEmpty() and !world.fits(path[0], unit) and !isStuck) { path.removeAt(0); }
    return path;
}
```

This is A*, which every strategy game uses in one form or another. It goes from cell to cell and notes what it cost to
get to each. The next one that it looks at is always the one with the lowest score: what it cost to get there, plus a
guess of how far it still is. So it runs straight at the goal, and only spreads out where something is in the way.

- The cells that are still to be looked at are in a **heap**. That is a list in which the lowest is always first, and it
  is far quicker than sorting the list again for each cell.
- `HASTE` makes it hasty. The guess counts half as much again as it should, so it finds a way that is a tiny bit longer,
  but much sooner.
- `narrow` makes a vehicle keep away from walls and trees if it costs little. Tanks look clever for it.
- If there is no way, the path leads to the nearest cell that it found. A click into a lake sends an army to its shore.

### A flag and some dust

When somebody is sent away, your flag waves where they go, and vehicles raise some dust. Such things are there for a
moment and then gone, and the game needs many of them.

**`effects.gs`** is new:

```ghost
// Shots, explosions, and all else that is only there for a moment.

import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { Sprite } from "lumen:image";
import { ahead, drawAt } from "./art";
import { camera } from "./camera";

function spriteOf(name) { return new Sprite(`resources/effects/${name}.sprite`); }

class Effects {
    // What is above everything.
    private high = [];

    clear() { this.high = []; }

    // Plays the animation of an effect once. While it does, it moves up and to the right.
    private play(name, x, y, up = 0, right = 0, delay = 0) {
        let sprite = spriteOf(name);
        let length = sprite.getLength();
        this.show(length, (share) => {
            sprite.seek(share * length);
            drawAt(sprite, x + share * right, y - share * up);
        }, delay);
    }

    // Shows something for some seconds: `draw` gets how much of the time is over, from 0 to 1.
    // An age below zero is one that is still to come.
    show(seconds, draw, delay = 0) { this.high.push({ seconds, draw, age: -delay / seconds }); }

    // A small cloud that rises and is gone.
    puff(name, x, y) {
        if (camera.shows(x, y, 10)) { this.play(name, x, y, 5); }
    }

    // A flag where somebody was sent. A red one says that they fight on the way.
    mark(x, y, isHunting) {
        let flag = new Sprite("resources/flag.sprite");
        this.show(1.2, (share) => {
            flag.seek(share * 1.2);
            canvas.setColor(isHunting ? color.red : color.white);
            drawAt(flag, x, y);
            canvas.setColor(color.white);
        });
    }

    update(dt) {
        for (let show in this.high) { show.age += dt / show.seconds; }
        this.high = this.high.filter((it) => it.age < 1);
    }

    drawHigh() {
        for (let show in this.high) {
            if (show.age >= 0) { show.draw(show.age); }
        }
    }
}

export const effects = new Effects();
```

An effect is a function that draws, and how long it does. It gets a number from 0 to 1 that says how much of its time is
over. That is enough for dust and flags now, and for explosions later.

### A sound for an order

An order that nobody hears feels as if it was lost. So the first sound of this game is a click, and you make it.

Press ⌘K, choose *New Sound…*, and name it `click`.

![The sound editor](rts/6-sound.png)

A **sound** isn't a recording here. It is a few notes, played by an instrument that you can change. At the top are
presets. Each click on one makes another variation, and ⌘Z goes back to the last. Click *Blip* until you hear something
short and dry. In the steps below, drag the bars down to make it lower. In *Envelope*, turn *Decay* down until it only
ticks. Save.

**`news.gs`** is new:

```ghost
// What the player is told, one line at a time, and what they hear.

import { Source } from "lumen:audio";

// The sounds that were heard already, by their names.
const sounds = {};

export function play(name) {
    if (!sounds.has(name)) { sounds[name] = new Source(`resources/${name}.sound`); }
    sounds[name].play();
}
```

### On the way

A unit now has a `goal`, and a path that leads there. `cell` stays what it was: where it is, or where it is about to be.
It takes one cell after the other from its path, and only enters one when nobody else is in the way.

**`unit.gs`**, with the imports:

```ghost
import { ahead, drawAt, headingOf, TILE } from "./art";
import { effects } from "./effects";
import { findPath } from "./path";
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

**`unit.gs`**, in place of `constructor` in `Unit`:

```ghost
    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        world.units[cell] = this;
        // Nobody is exactly as fast as the others, so that they don't march in step.
        this.sprite.setSpeed(random.random(0.9, 1.1));
    }
```

**`unit.gs`**, in place of `update` in `Unit`:

```ghost
    update(dt) {
        this.wait -= dt;
        let isMoving = this.move(dt);
        if (!isMoving and this.wait <= 0) {
            if (this.goal != null) { this.advance(); } else { this.idle(dt); }
        }
        this.show(isMoving ? "walk" : "idle", dt);
    }
```

**`unit.gs`**, in place of `move` in `Unit`:

```ghost
    // Goes on to the middle of its cell, and answers whether it is not there yet.
    move(dt) {
        let [x, y] = world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        // Whoever goes on from here cuts the corner.
        let isPassing = this.path != null and !this.path.isEmpty();
        if (distance <= (isPassing ? TILE * 0.4 : 0.5)) { return false; }
        this.driveTo(x, y, distance, dt);
        return true;
    }
```

**`unit.gs`**, in place of `leaveTracks` in `Unit`:

```ghost
    private leaveTracks(step) {
        let before = (this.driven / 5).floor();
        this.driven += step;
        if (this.isSoldier or (this.driven / 5).floor() == before) { return; }
        // The tracks are to its left and its right, which is ahead for somebody a quarter turned.
        let [x, y] = ahead(this.angle, 1);
        for (let by in [-this.data.tracks, this.data.tracks]) {
            ground.mark(this.x - y * 2 * by, this.y + x / 2 * by, 5, 4);
        }
        if (random.integer(1, 3) == 1) { effects.puff("dust", this.x - x * 24, this.y - y * 24); }
    }
```

**`unit.gs`**, in place of `moveTo` in `Unit`:

```ghost
    moveTo(goal) {
        this.goal = goal;
        this.path = null;
        this.tries = 0;
        this.wait = 0;
    }
```

**`unit.gs`**, at the end of `Unit`:

```ghost
    // What it does with nothing else to do. Harvesters have something.
    idle(dt) {}

    // Takes the next cell on the way, if nobody is on it.
    private advance() {
        if (this.path == null) {
            // Whoever tries again leaves one for somebody who hasn't got any yet.
            if (paths.left <= (this.tries > 0 ? 1 : 0)) { return; }
            paths.left--;
            this.path = findPath(this, this.goal, this.tries > 0);
        }
        if (this.path.isEmpty()) {
            this.arrive();
            return;
        }

        let next = this.path.last();
        let other = world.blocker(this, next);
        if (!world.isOpen(next, this) or (world.fits(this.cell, this) and !world.fits(next, this))) {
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
        world.units[this.cell] = null;
        world.units[next] = this;
        this.cell = next;
    }

    private arrive() {
        this.goal = null;
        this.path = null;
        this.wait = 0.5;
    }

    // Somebody is in the way. First they are asked to move, then a way around them is looked
    // for, and after some tries this is near enough.
    private waitFor(other) {
        if (other.side == this.side) { other.makeWay(this, this.path.last()); }
        this.tries++;
        if (this.tries > 6 or (this.tries > 1 and this.path.length() == 1)) {
            this.arrive();
            return;
        }
        this.path = null;
        this.wait = 0.25;
    }

    // Goes to the nearest place where it doesn't touch a unit that wants to go to a cell.
    makeWay(unit, cell) {
        if (this.goal != null) { return; }
        let place = world.freeCells(this.cell, 40).find((it) => {
            if (!world.canPark(it, this)) { return false; }
            return !world.touches(this, it, unit, cell) and !world.touches(this, it, unit, unit.cell);
        });
        if (place != null) { this.moveTo(place); }
    }
```

Most of the work in any strategy game is about units that are in each other's way. Here there are three steps, and each
is only tried when the one before didn't help:

1. Ask politely. `makeWay` sends whoever stands around to a free place nearby.
2. Look for a new path, this time around everybody. The last argument of `findPath` is for that.
3. After a few tries, near enough is good enough.

A search takes time, and thirty at once would make the game stutter. So there are only two in each frame. A frame is a
sixtieth of a second, so the last tank of an army of thirty leaves a quarter of a second after the first, which looks
better than if all of them left at once.

### Orders for many

**`pointer.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { play } from "./news";
```

**`pointer.gs`**, in place of `command` in `Pointer`:

```ghost
    // Sends whoever is selected to a place.
    command(x, y) {
        let cell = world.cellAt(x, y);
        if (this.selected.isEmpty() or cell == null) { return; }
        play("click");
        this.send(cell);
        effects.mark(x, y, false);
    }

    // Everybody gets a place of their own. Whoever is nearest gets the first one, and vehicles
    // choose before soldiers, who can stand in between.
    private send(cell) {
        let steps = (it) => world.steps(it.cell, cell) + (it.isSoldier ? 1000 : 0);
        let units = this.selected.sort((a, b) => steps(a) - steps(b));
        for (let index, place in world.placesFor(units, cell)) { units[index].moveTo(place); }
    }
```

**`main.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { paths } from "./unit";
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        for (let kind in ["tank", "tank", "buggy", "rifle", "rifle", "rifle", "rocket", "rocket"]) {
            let unit = side.addUnit(kind, world.freeCells(rally, 1)[0]);
            unit.moveTo(world.placesFor([unit], rally)[0]);
        }
    }
    pointer = new Pointer(sides[0]);
    camera.lookAt(sides[0].units[0].x, sides[0].units[0].y);
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    camera.update(dt);
    paths.left = 2;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    ground.update();
    pointer.update(dt);
}
```

**`main.gs`**, in place of `things`:

```ghost
// What the map draws among its trees and walls. Whatever touches the ground further down is nearer, so
// it is drawn later and hides what is behind it. The ground comes first and what flies last.
function things() {
    let all = [{ y: -1, draw: drawGround }, { y: world.height * 2, draw: () => effects.drawHigh() }];
    for (let side in sides) {
        for (let it in side.units) {
            if (camera.shows(it.x, it.y, 90)) { all.push({ y: it.front, draw: () => it.draw() }); }
        }
    }
    return all;
}
```

![Everybody on their way around the forest](rts/6.png)

**Try it:** send a tank back and forth through a group of soldiers, and watch them step aside. Then open the map, draw a
wall of trees right in front of an army, and save. The game goes on with the new map, but its list of blocked cells is
from when it began, so press ⌘R for that one.

## 7. Buildings with doors

### What the picture knows

Open `resources/blue/factory.sprite` and take the Slice tool.

![The slices of the factory](rts/7-slices.png)

There are four slices. `base` is the ground that it covers, which is 6 by 3 cells. `door` is where vehicles come out.
The two `fire`s are where it burns when it is badly damaged. And in the timeline there are the animations `build`,
`stand`, `damaged` and `door`, which has only the shutter.

So the code doesn't have to know anything about any building. It reads all of that from the picture.

**`plan.gs`** is new:

```ghost
// What the picture of a building says about it: how many cells it covers, where its door is, and
// where it burns. All of that is drawn as slices in the pixel editor.

import { spriteOf, TILE } from "./art";
import { BUILDINGS } from "./data";
import { world } from "./world";

class Plan {
    // One picture that isn't of any building yet. It shows the finished one.
    sprite = null;

    columns = 1;
    rows = 1;

    // How far the picture goes up from the middle of its cells.
    height = 22;

    // `column` is the one in front of the door, and `y` how far its sill is below the middle.
    door = null;
    fires = [];

    constructor(kind) {
        // Walls are tiles, and one cell large.
        if (BUILDINGS[kind].tiles != null) { return; }
        this.sprite = spriteOf(0, kind);
        this.sprite.play((BUILDINGS[kind].isGate ?? false) ? "open" : "stand");
        let base = this.sprite.getSlice("base");
        let x = base.x + base.width / 2;
        let y = base.y + base.height / 2;
        this.columns = base.width / TILE;
        this.rows = base.height / TILE;
        this.height = y;
        for (let it in this.sprite.getSlices()) {
            let middle = it.x + it.width / 2;
            if (it.name == "door") {
                let column = ((middle - base.x) / TILE).floor();
                this.door = { column, y: it.y + it.height - y, width: it.width, height: it.height };
            } else if (it.name.startsWith("fire")) {
                this.fires.push([middle - x, it.y + it.height - y]);
            }
        }
    }
}

const plans = {};

export function planOf(kind) {
    if (!plans.has(kind)) { plans[kind] = new Plan(kind); }
    return plans[kind];
}

// The cells that a building would cover, or `null` if a part of it would be outside.
export function footprint(kind, cell) {
    let { columns, rows } = planOf(kind);
    let left = world.column(cell);
    let top = world.row(cell);
    if (!world.has(left + columns - 1, top + rows - 1)) { return null; }
    let cells = [];
    for (let row in 0..<rows) {
        for (let column in 0..<columns) { cells.push(world.cell(left + column, top + row)); }
    }
    return cells;
}

// The cell in front of the door that a building would have, or `null` if it has none.
export function exitOf(kind, cell) {
    let { door, rows } = planOf(kind);
    return door == null ? null : cell + world.cell(door.column, rows);
}
```

### Buildings

A building fills its cells, and those who look for a way go around it.

**`world.gs`**, at the end of `World`:

```ghost
    // Puts a building on its cells, or takes it away from there.
    fill(cells, building) {
        for (let cell in cells) {
            this.addNarrow(cell, building == null ? -1 : 1);
            this.buildings[cell] = building;
        }
    }
```

**`building.gs`** is new:

```ghost
// Buildings: they fill cells, some have a door that units come out of, and some shoot.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import { drawAt, TILE } from "./art";
import { camera } from "./camera";
import { BUILDINGS } from "./data";
import { exitOf, footprint, planOf } from "./plan";
import { Thing } from "./thing";
import { world } from "./world";

export class Building extends Thing {
    isBuilding = true;
    isSoldier = false;
    cells;
    readonly plan;

    // Whether it is still going up. That takes as long as its animation does.
    private isRising = true;
    private age = 0;

    // The cell in front of its door, and the unit that is inside.
    exit = null;
    guest = null;
    private isLeaving = false;

    // How far its door or gate is open, from 0 to 1, and for how long it still has to be.
    private open = 0;
    private untilShut = 0;

    // `cell` is its top left corner.
    constructor(side, kind, readonly cell) {
        super(side, kind, BUILDINGS[kind]);
        let { columns, rows } = planOf(kind);
        this.plan = planOf(kind);
        this.cells = footprint(kind, cell);
        world.fill(this.cells, this);
        this.x = (world.column(cell) + columns / 2) * TILE;
        this.y = (world.row(cell) + rows / 2) * TILE;
        this.exit = exitOf(kind, cell);
        this.setSlabs("Slab");
        this.sprite.play("build", "once");
    }

    // The slabs that it stands on, and walls, are tiles. The map picks those that fit together.
    private setSlabs(name) {
        for (let it in this.cells) { world.map.setAutoTile("Slabs", world.column(it), world.row(it), name); }
    }

    // Whether a unit gets through. Nobody does yet.
    lets(unit) { return false; }

    // The part of it that is nearest to a cell, which is what others walk up to.
    nearestCell(cell) {
        let { columns, rows } = this.plan;
        let left = world.column(this.cell);
        let top = world.row(this.cell);
        let column = world.column(cell).clamp(left, left + columns - 1);
        let row = world.row(cell).clamp(top, top + rows - 1);
        return world.cell(column, row);
    }

    // Where it touches the ground at the front.
    get front() { return this.y + this.plan.rows * TILE / 2; }

    // For what is there from the start, and doesn't have to be built first.
    finish() { this.isRising = false; }

    update(dt) {
        this.age += dt;
        if (this.isRising) {
            this.sprite.update(dt);
            this.isRising = !this.sprite.isFinished();
        }
        this.untilShut -= dt;
        this.open = math.clamp(this.open + (this.untilShut > 0 ? 3 : -3) * dt, 0, 1);
        this.watchGuest();
    }

    // Opens its door or gate for a moment, and answers whether it is all the way open by now.
    opens() {
        this.untilShut = 0.4;
        return this.open >= 1;
    }

    // Where the door is on the ground, and a place behind it where a vehicle is out of sight.
    private get doorway() { return [world.middle(this.exit)[0], this.y + this.plan.door.y]; }
    get inside() {
        let [x, y] = this.doorway;
        return [x, y - 21];
    }

    // Lets a unit out: through the door, and then into the cell in front of it.
    release(unit) {
        let [x, y] = this.doorway;
        this.guest = unit;
        this.isLeaving = true;
        unit.home = this;
        unit.lane = [[x, y + 13]];
        unit.x = x;
        // A soldier only has to be behind the door, and a vehicle further back than it is long.
        unit.y = y - (unit.isSoldier ? 6 : 21);
    }

    // Forgets the unit once it is out of the door, or no more.
    private watchGuest() {
        if (this.guest == null) { return; }
        if (this.guest.isDead or (this.isLeaving and this.guest.y > this.y + this.plan.door.y + 12)) {
            this.guest.home = null;
            this.guest = null;
        }
    }

    private drawSelf() {
        if (!this.isRising) { this.sprite.play("stand"); }
        drawAt(this.sprite, this.x, this.y);
    }

    draw() {
        let hasDoor = this.plan.door != null and !this.isRising;
        if (hasDoor) { this.drawInside(); }
        this.drawSelf();
        // What is out of the door already is in front of the building.
        if (hasDoor and this.guest != null) {
            camera.onlyBelow(this.y + this.plan.door.y);
            this.guest.drawSelf();
            camera.onlyBelow(0);
        }
        if (this.turret != null and !this.isRising) { this.drawTurret(); }
    }

    // The picture of the building has a hole where its door is. Behind that is the dark, then
    // whoever comes out, and then the shutter, which slides up.
    private drawInside() {
        let { width, height } = this.plan.door;
        let [x, y] = this.doorway;
        canvas.setColor(38, 28, 44);
        canvas.filledRectangle(x - width / 2, y - height, width, height);
        canvas.setColor(color.white);
        if (this.guest != null) { this.guest.drawSelf(); }
        this.sprite.play("door");
        drawAt(this.sprite, this.x, this.y - (this.open * height).round());
    }

    drawSelection() { this.drawHealth(this.plan.columns * TILE - 4, this.y - this.plan.height - 5); }
}
```

`setSlabs` is a line that does a lot. It puts the auto tile `Slab` on the empty layer *Slabs* of the map, and the map
picks the right edges, exactly as it does in the editor. That is why you kept that layer free. If you made a map of your
own and didn't, add it now, between *Details* and *Ore*.

### Through the door

A tank that simply appears in front of a factory looks wrong. It should roll out of it. But a picture is flat, so how
can something be inside?

The picture of the factory has a **hole** where its door is. Everything behind that is drawn first, and in this order:

1. the dark inside
2. the vehicle that comes out
3. the shutter, which slides up as far as the door is open
4. the building with its hole, which hides whatever of these is not in front of the hole

That is `drawInside` and `drawSelf`. Then the vehicle is half outside, and its front has to be *in front of* the
building. So it is drawn once more, but only what is below the sill of the door. `camera.onlyBelow` cuts off the rest.
The door in the picture and the exit on the map belong together, so the vehicle comes out in the middle of a cell, and
drives on from there like any other.

A unit inside of a building goes through places that are no cells. That is its `lane`.

**`unit.gs`**, at the top of `Unit`:

```ghost
    // Places to go through before it goes to the middle of its cell, such as a door.
    lane = [];
    // The building that it is still inside of.
    home = null;
```

**`unit.gs`**, in place of `update` in `Unit`:

```ghost
    update(dt) {
        this.wait -= dt;
        // Nobody goes through a door that isn't open.
        if (this.home != null and !this.home.opens()) { return; }
        let isMoving = this.move(dt);
        if (!isMoving and this.wait <= 0) {
            if (this.goal != null) { this.advance(); } else { this.idle(dt); }
        }
        this.show(isMoving ? "walk" : "idle", dt);
    }
```

**`unit.gs`**, in place of `move` in `Unit`:

```ghost
    // Goes on to the next place in its lane or to the middle of its cell, and answers whether
    // it is not there yet.
    move(dt) {
        let [x, y] = this.lane.first() ?? world.middle(this.cell);
        let distance = math.distance(this.x, this.y, x, y);
        // Whoever goes on from here cuts the corner.
        let isPassing = this.lane.isEmpty() and this.path != null and !this.path.isEmpty();
        if (distance <= (isPassing ? TILE * 0.4 : 0.5)) {
            if (this.lane.isEmpty()) { return false; }
            this.lane.shift();
            return true;
        }
        this.driveTo(x, y, distance, dt);
        return true;
    }
```

**`unit.gs`**, in place of `draw` in `Unit`:

```ghost
    // Those who are still inside are drawn by the building, behind its door.
    draw() {
        if (this.home == null) { this.drawSelf(); }
    }
```

### A base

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

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(rally, 3)) { side.addUnit("rifle", cell); }
    }
    // To try the doors. The next chapter does without these two.
    let yard = sides[0].buildings[0].cell;
    sides[0].addBuilding("factory", yard + 9);
    sides[0].addBuilding("barracks", yard + 18);
    pointer = new Pointer(sides[0]);
    camera.lookAt(sides[0].buildings[0].x, sides[0].buildings[0].y);
}

// Lets somebody out of a building, if nobody else is in its door.
function letOut(building, kind) {
    if (building.guest != null or world.units[building.exit] != null) { return; }
    let unit = sides[0].addUnit(kind, building.exit);
    building.release(unit);
    let near = world.inside(world.column(building.exit), world.row(building.exit) + 4);
    unit.moveTo(world.placesFor([unit], near)[0]);
}
```

**`main.gs`**, in place of `things`:

```ghost
// What the map draws among its trees and walls. Whatever touches the ground further down is nearer, so
// it is drawn later and hides what is behind it. The ground comes first and what flies last.
function things() {
    let all = [{ y: -1, draw: drawGround }, { y: world.height * 2, draw: () => effects.drawHigh() }];
    for (let side in sides) {
        for (let it in side.buildings.concat(side.units)) {
            if (camera.shows(it.x, it.y, 90)) { all.push({ y: it.front, draw: () => it.draw() }); }
        }
    }
    return all;
}
```

**`main.gs`**, in place of `keypressed`:

```ghost
function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if (key == "Escape") { pointer.selected = []; }
    if (key == "T") { letOut(sides[0].buildings[1], "tank"); }
    if (key == "S") { letOut(sides[0].buildings[2], "rifle"); }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

![A tank rolls out of the factory](rts/7.png)

Start again, watch the two buildings go up, and press T and S.

**Try it:** open the factory in the sprite editor and drag the slice `door` a few pixels to the side. When you save, the
next tank comes out somewhere else. Then take it back with ⌘Z.

## 8. The sidebar

Now for what makes it *Command & Conquer*: a bar on the right where you order things, wait for them, and put them down.

### Orders and work

Each side has three lines, one for buildings, one for soldiers and one for vehicles. Something is made in all three at
the same time, and in each of them one after the other.

**`side.gs`**, with the imports:

```ghost
import "ghost:math";
import { BUILDINGS, BUILD_SPEED, dataOf, UNITS } from "./data";
import { tell } from "./news";
import { exitOf, footprint } from "./plan";
import { world } from "./world";
```

**`side.gs`**, below the imports:

```ghost
// How far from its other buildings a side can build.
const NEARBY = 5;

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
    credits = 5000;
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
        let { name, cost, isFence } = dataOf(line.kind);
        // Without enough power everything takes twice as long. Without money it stands still.
        let part = BUILD_SPEED * dt * (this.hasPower ? 1 : 0.5);
        part = math.min(part, cost - line.paid, this.credits);
        this.credits -= part;
        line.paid += part;
        // Adding up many small parts comes out a tiny bit below the cost.
        if (line.paid < cost - 0.001) { return; }

        if (BUILDINGS.has(line.kind)) {
            line.isReady = true;
            if (isFence == null) { this.say("Construction complete", "ready"); }
        } else if (this.deliver(line.kind)) {
            this.say(`${name} ready`, "ready");
            line.next();
        }
    }

    say(text, sound) {
        if (this.isPlayer) { tell(text, sound); }
    }

    // Finds a door for a new unit to come out of. Answers whether there was one.
    private deliver(kind) {
        let home = this.buildings.find((it) => {
            if (it.kind != UNITS[kind].needs[0] or it.guest != null) { return false; }
            return world.fits(it.exit, this.newcomer(kind, it.exit)) and this.blockerOf(kind, it.exit) == null;
        });
        if (home == null) {
            this.clearExits(kind);
            return false;
        }
        let unit = this.addUnit(kind, home.exit);
        home.release(unit);
        // It goes a bit further, so that there is room for the next one.
        let near = world.inside(world.column(home.exit), world.row(home.exit) + 3);
        let [place] = world.placesFor([unit], near);
        unit.moveTo(place);
        return true;
    }

    // What the map has to know about a unit that isn't there yet, and who is in its way.
    private newcomer(kind, exit) { return { isSoldier: UNITS[kind].armor == "soldier", cell: exit }; }
    private blockerOf(kind, exit) {
        return world.units[exit] ?? world.blocker(this.newcomer(kind, exit), exit);
    }

    // Asks whoever stands in front of a door to go somewhere else.
    private clearExits(kind) {
        for (let { kind: other, exit } in this.buildings) {
            if (other != UNITS[kind].needs[0]) { continue; }
            this.blockerOf(kind, exit)?.makeWay(this.newcomer(kind, exit), exit);
        }
    }
```

In most games you pay when you order. Here, as in the classics, the money goes away bit by bit while the thing is built.
So you can order something that you can't afford yet, and if the money runs out, the work stands still until there is
more. Without enough **power** everything takes twice as long. Those few lines in `work` are most of the economy.

`deliver` looks for a building with a free door, and `release` from the last chapter does the rest. If everybody stands
in front of the factory, `clearExits` asks them to go away, and the tank waits inside.

### Where something can stand

**`side.gs`**, at the end of `Side`:

```ghost
    canBuildOn(cell) { return world.isFree(cell); }

    // Whether a building can stand there: on free ground, near another one of this side, and
    // with nothing in front of a door.
    canPlace(kind, cell) {
        let cells = footprint(kind, cell);
        if (cells == null or !cells.every((it) => this.canBuildOn(it))) { return false; }
        let exit = exitOf(kind, cell);
        // In front of a door there have to be three free cells, as that is how wide a tank is.
        let isAtDoor = (door, it) => (it - door).abs() < 2;
        if (exit != null and !world.fits(exit, { isSoldier: false })) { return false; }
        if (this.buildings.some((it) => it.exit != null and cells.some((cell) => isAtDoor(it.exit, cell)))) {
            return false;
        }
        // Every cell counts, so that it can be as far away on one side as on the other.
        let isNear = (cell, other) => world.steps(other.nearestCell(cell), cell) <= NEARBY;
        return this.buildings.some((other) => cells.some((it) => isNear(it, other)));
    }

    place(kind, cell) {
        this.addBuilding(kind, cell);
        this.lines.building.next();
    }
```

### What the player is told

**`news.gs`**, with the imports:

```ghost
import "lumen:canvas";
import "lumen:color";
```

**`news.gs`**, below the imports:

```ghost
let news = { text: "", left: 0 };
```

**`news.gs`**, in place of `play`:

```ghost
export function play(name) {
    if (!sounds.has(name)) { sounds[name] = new Source(`resources/${name}.sound`); }
    sounds[name].play();
}

export function tell(text, sound = null) {
    news = { text, left: 3 };
    if (sound != null) { play(sound); }
}

export function updateNews(dt) { news.left -= dt; }

export function drawNews() {
    if (news.left <= 0) { return; }
    let width = canvas.getFont().getWidth(news.text) + 14;
    canvas.setColor(24, 20, 37, 0.75);
    canvas.filledRectangle(6, 6, width, 20);
    canvas.setColor(color.white);
    canvas.print(news.text, 13, 6);
}
```

It wants a sound called `ready`. Make one: *New Sound…*, and this time try the preset *Coin* or *Power-Up*. A few notes
that go up say "done" in every language.

![Notes that go up](rts/8-ready.png)

### The bar itself

`panel.png` is a picture with empty frames in it: one for the radar, one for the money, and three columns for buttons.

**`sidebar.gs`** is new:

```ghost
// The right side of the screen: the radar, the money, the power, and what can be made.

import "ghost:math";
import "lumen:canvas";
import "lumen:color";
import "lumen:mouse";
import { Image } from "lumen:image";
import { drawIcon } from "./art";
import { VIEW } from "./camera";
import { BUILDINGS, dataOf } from "./data";
import { play } from "./news";

const panel = new Image("resources/panel.png");

// Three columns of buttons: the base, what guards it, and the units.
const COLUMNS = [
    ["power", "refinery", "barracks", "factory"],
    ["turret", "tower"],
    ["rifle", "rocket", "buggy", "tank", "harvester"],
];
const LEFT = VIEW.width + 3;
const FIRST = 132;
const WIDTH = 41;
const HEIGHT = 45;

export class Sidebar {
    constructor(private side, private pointer) {}

    pressed(x, y, button) {
        let kind = this.kindAt(x, y);
        if (kind != null and this.side.isOffered(kind)) { this.pressedButton(kind, button); }
    }

    // What is on the button at a place, or `null`.
    private kindAt(x, y) {
        let column = ((x - LEFT) / WIDTH).floor();
        let row = ((y - FIRST) / HEIGHT).floor();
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
        panel.draw(VIEW.width, 0);
        canvas.setColor(color.hex("#ffcb52"));
        canvas.printf(this.side.credits.round(), VIEW.width, 98, 118, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) { this.drawButton(kind, LEFT + column * WIDTH, FIRST + row * HEIGHT); }
        }
        this.drawHint();
    }

    // How much of the power is used: green while there is enough.
    private drawPower() {
        let { powerMade: made, powerUsed: used } = this.side;
        let most = math.max(made, used, 1);
        canvas.setColor(this.side.hasPower ? color.hex("#63c74d") : color.hex("#e23a43"));
        canvas.filledRectangle(VIEW.width + 18, 121, (104 * used / most).round(), 4);
        canvas.setColor(color.white);
        canvas.filledRectangle(VIEW.width + 17 + (104 * made / most).round(), 120, 1, 6);
    }

    private drawButton(kind, x, y) {
        let isOffered = this.side.isOffered(kind);
        let line = this.side.lineOf(kind);
        let isNow = line.kind == kind;

        canvas.setColor(255, 255, 255, isOffered ? 1 : 0.25);
        drawIcon(kind, x + 1, y + 2);

        if (isNow and line.isReady) {
            canvas.setColor(24, 20, 37, 0.75);
            canvas.filledRectangle(x + 2, y + 14, 36, 15);
            canvas.setColor(color.hex("#ffcb52"));
            canvas.printf("Place", x, y + 12, 41, "center");
        } else if (isNow) {
            // The shadow goes up as the work gets done.
            canvas.setColor(24, 20, 37, 0.6);
            let left = 1 - line.paid / dataOf(kind).cost;
            canvas.filledRectangle(x + 2, y + 2, 36, (39 * left).round());
        }
        canvas.setColor(color.white);
        let count = line.waiting.filter((it) => it == kind).length() + (isNow ? 1 : 0);
        if (count > 1) { canvas.print(count, x + 4, y); }
    }

    // The name and the price of what the mouse is on, or what is missing for it.
    private drawHint() {
        let kind = mouse.x < VIEW.width ? null : this.kindAt(mouse.x, mouse.y);
        if (kind == null) { return; }
        let { name, cost, needs } = dataOf(kind);
        let missing = needs.find((it) => !this.side.hasBuilding(it));
        let text = missing == null ? `${name}  $${cost}` : `${name}  needs a ${BUILDINGS[missing].name}`;
        let width = canvas.getFont().getWidth(text) + 14;
        canvas.setColor(24, 20, 37, 0.75);
        canvas.filledRectangle(VIEW.width - width - 6, VIEW.height - 26, width, 20);
        canvas.setColor(color.white);
        canvas.print(text, VIEW.width - width + 1, VIEW.height - 26);
    }
}
```

Nothing here is a widget. A button is a place in a table: `kindAt` works out from the mouse which one it is on, and
`drawButton` draws it. A left click orders one more, a right click takes one back, and what is ready says *Place*.

### Put it down

**`pointer.gs`**, with the imports:

```ghost
import { drawAt, TILE } from "./art";
import { footprint, planOf } from "./plan";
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

    // The cell for the top left corner of a building with the mouse at its middle. A building only
    // ever stands on whole cells, so this is where it snaps to.
    private corner(x, y) {
        let { columns, rows } = planOf(this.placing);
        return world.cellAt(x - (columns - 1) * TILE / 2, y - (rows - 1) * TILE / 2);
    }

    private build(x, y) {
        let cell = this.corner(x, y);
        let { isReady } = this.side.lines.building;
        if (!isReady or cell == null or !this.side.canPlace(this.placing, cell)) { return; }
        this.side.place(this.placing, cell);
        play("click");
        this.placing = null;
    }

    // The cells of the map, which are only shown while they matter.
    private drawGrid() {
        canvas.setColor(24, 20, 37, 0.12);
        camera.eachCell((column, row) => {
            canvas.filledRectangle(column * TILE - 1, row * TILE, 1, TILE - 1);
            canvas.filledRectangle(column * TILE - 1, row * TILE - 1, TILE, 1);
        });
        canvas.setColor(color.white);
    }

    // The building under the mouse, on cells that are green if it can stand there.
    private drawPlacing() {
        this.drawGrid();
        let cell = this.corner(...camera.toWorld(mouse.x, mouse.y));
        let cells = cell == null ? null : footprint(this.placing, cell);
        if (cells == null) { return; }
        let canPlace = this.side.canPlace(this.placing, cell);
        for (let it in cells) {
            let [x, y] = world.middle(it);
            // Yellow is good ground that is too far away.
            let tint = canPlace ? color.green : this.side.canBuildOn(it) ? color.yellow : color.red;
            canvas.setColor(tint.withAlpha(0.45));
            canvas.filledRectangle(x - TILE / 2, y - TILE / 2, TILE - 1, TILE - 1);
        }
        let { sprite, columns, rows } = planOf(this.placing);
        let x = (world.column(cell) + columns / 2) * TILE;
        let y = (world.row(cell) + rows / 2) * TILE;
        canvas.setColor(255, 255, 255, 0.6);
        drawAt(sprite, x, y);
        canvas.setColor(color.white);
    }
```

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

`corner` is all there is to **snapping**. It doesn't move the building to the nearest line. It only ever asks in which
cell its top left corner would be, so a building can't be anywhere but on the grid. The grid itself is only shown while
it matters.

### Into the game

**`main.gs`**, with the imports:

```ghost
import { drawNews, tell, updateNews } from "./news";
import { Sidebar } from "./sidebar";
```

**`main.gs`**, below the imports:

```ghost
let sidebar;
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(rally, 3)) { side.addUnit("rifle", cell); }
    }
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(sides[0].buildings[0].x, sides[0].buildings[0].y);
    tell("Build a power plant");
}
```

The factory has the sidebar now, so `letOut` can go:

**`main.gs`**, without `letOut`.

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 2;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    ground.update();
    pointer.update(dt);
}
```

**`main.gs`**, in place of `draw`:

```ghost
function draw() {
    camera.begin();
    world.map.drawSorted(things());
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

![A barracks is about to be placed](rts/8.png)

Build a power plant, then a refinery, then barracks and a factory, and order five riflemen at once.

**Try it:** build two refineries with one power plant, and watch the bar below the money turn red. Everything takes
twice as long until there is another plant.

## 9. Ore

5,000 credits don't last. A **harvester** goes out to the ore, fills up, brings it home, and begins again, without being
told.

### How much there is

You wrote the amounts into the tileset in chapter 3. The world reads them once.

**`world.gs`**, below the imports:

```ghost
// How much ore there is in a small heap. A middling one has twice, and a large one three times that.
const HEAP = 100;
```

**`world.gs`**, at the top of `World`:

```ghost
    ore = [];
```

**`world.gs`**, in place of `load` in `World`:

```ghost
    load(path) {
        this.map = new Tilemap(path);
        this.columns = this.map.getColumns();
        this.rows = this.map.getRows();
        let cells = 0..<this.columns * this.rows;
        this.isBlocked = cells.map((it) => this.map.isSolid(...this.middle(it)));
        this.ore = cells.map((it) => this.map.getValues("Ore", this.column(it), this.row(it))?.amount ?? 0);
        this.units = cells.map((it) => null);
        this.buildings = cells.map((it) => null);
        this.narrow = cells.map((it) => 0);
        for (let cell, it in this.isBlocked) {
            if (it) { this.addNarrow(cell, 1); }
        }
    }
```

**`world.gs`**, at the end of `World`:

```ghost
    // The nearest cell with ore where nobody else is, or `null`.
    findOre(unit) {
        let best = null;
        let least = math.infinity;
        for (let cell, ore in this.ore) {
            if (ore > 0 and this.fits(cell, unit)) {
                let steps = this.steps(unit.cell, cell);
                if (steps < least and this.blocker(unit, cell) == null) {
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
        let before = (this.ore[cell] / HEAP).ceil();
        this.ore[cell] -= taken;
        let left = (this.ore[cell] / HEAP).ceil();
        if (left < before) {
            // The next smaller heap is two tiles further left, as there are two of each size.
            let at = ["Ore", this.column(cell), this.row(cell)];
            this.map.setTile(...at, left == 0 ? null : this.map.getTile(...at) - 2);
        }
        return taken;
    }
```

A field gets smaller while it is mined. `setTile` changes the map that is on the screen, never the file, so the next
game begins with all of it again.

### The harvester

**`harvester.gs`** is new:

```ghost
// The vehicle that a side lives on. It looks for ore, fills up, brings it to a refinery, and
// begins again, without being told.

import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { ahead } from "./art";
import { effects } from "./effects";
import { Unit } from "./unit";
import { world } from "./world";

// How many credits fit in, and how many it takes and gives in a second.
const LOAD = 700;
const MINING = 120;
const EMPTYING = 400;

export class Harvester extends Unit {
    private cargo = 0;
    private isFull = false;

    constructor(side, cell) { super(side, "harvester", cell); }

    idle(dt) {
        if (this.home != null) {
            this.empty(dt);
        } else if (this.isFull) {
            this.deliver();
        } else {
            this.mine(dt);
        }
    }

    private mine(dt) {
        if (world.ore[this.cell] > 0) {
            this.cargo += world.takeOre(this.cell, MINING * dt);
            this.isFull = this.cargo >= LOAD;
            if (random.integer(1, 12) == 1) {
                let [x, y] = ahead(this.angle, 28);
                effects.puff("dust", this.x + x + random.integer(-6, 6), this.y + y);
            }
            return;
        }
        let ore = world.findOre(this);
        if (ore != null) { this.moveTo(ore); } else { this.isFull = this.cargo > 0; }
    }

    // Drives to the door of a refinery, and in if nobody is.
    private deliver() {
        let refinery = this.side.nearest("refinery", this.cell);
        if (refinery == null) { return; }
        if (this.cell != refinery.exit) {
            this.moveTo(refinery.exit);
        } else if (refinery.guest == null) {
            refinery.admit(this);
        }
    }

    private empty(dt) {
        let part = math.min(this.cargo, EMPTYING * dt);
        this.cargo -= part;
        this.side.credits += part;
        if (this.cargo > 0) { return; }
        // It leaves backwards, as there is no room to turn.
        this.isFull = false;
        this.isBacking = true;
        this.home.release(this);
    }

    // It waits inside with nowhere to go, which is not the middle of its cell.
    move(dt) {
        if (this.home != null and this.lane.isEmpty() and !this.isBacking) { return false; }
        let isMoving = super.move(dt);
        if (!isMoving) { this.isBacking = false; }
        return isMoving;
    }

    // It moves often enough by itself.
    makeWay(unit, cell) {}

    drawSelection() {
        super.drawSelection();
        canvas.setColor(color.yellow);
        let width = (34 * math.min(1, this.cargo / LOAD)).round();
        canvas.filledRectangle(this.x.round() - 17, this.y.round() + 17, width, 2);
        canvas.setColor(color.white);
    }
}
```

It is a `Unit` with something to do. `idle` is called whenever a unit has nowhere to go, and that did nothing until now.
A harvester asks itself where it is: inside of a refinery it empties, when it is full it drives home, and otherwise it
mines. There is no list of states and no plan. If you send it somewhere yourself, it goes there, and has a look around
for ore once it has arrived.

It has to drive in at the front and leave through the same door, and there is no room to turn. So vehicles can go
backwards:

**`unit.gs`**, at the top of `Unit`:

```ghost
    // Whether it drives backwards.
    isBacking = false;
```

**`unit.gs`**, in place of `driveTo` in `Unit`:

```ghost
    private driveTo(x, y, distance, dt) {
        let wanted = math.angle(this.x, this.y, x, y);
        let front = this.isBacking ? wanted + math.pi : wanted;
        let before = this.angle;
        // The last bit is too short to turn for.
        if (distance > 3) { this.angle = turned(this.angle, front, this.data.turn * dt); }
        // A turret stays on the vehicle, and turns along with it.
        this.aim += this.angle - before;

        // It only gets ahead as far as it points there, so it slows down in a curve, and turns on
        // the spot for what is behind it.
        let ahead = distance > 3 ? math.max(0, math.cos(front - this.angle)) : 1;
        // Roads are faster than grass.
        let speed = this.data.speed * (world.isRoad(this.x, this.y) ? 1.3 : 1);
        let step = math.min(distance, speed * ahead * ahead * dt);
        let heading = distance > 3 ? this.angle + (this.isBacking ? math.pi : 0) : wanted;
        this.x += math.cos(heading) * step;
        this.y += math.sin(heading) * step;
        this.leaveTracks(step + (this.angle - before).abs() * 6);
    }
```

And the building lets somebody in:

**`building.gs`**, at the end of `Building`:

```ghost
    // Lets a unit in that stands in front of it.
    admit(unit) {
        this.guest = unit;
        this.isLeaving = false;
        unit.home = this;
        unit.lane = [this.inside];
    }
```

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

    // The nearest building of a kind, or `null`.
    nearest(kind, cell) {
        let steps = (it) => world.steps(cell, it.nearestCell(cell));
        return this.buildings.filter((it) => it.kind == kind).sort((a, b) => steps(a) - steps(b)).first();
    }
```

**`side.gs`**, in place of `addBuilding` in `Side`:

```ghost
    addBuilding(kind, cell) {
        let building = new Building(this, kind, cell);
        this.buildings.push(building);
        // A refinery comes with somebody to work for it.
        if (kind == "refinery") {
            let cells = world.freeCells(building.exit, 1);
            if (!cells.isEmpty()) { this.addUnit("harvester", cells[0]); }
        }
        return building;
    }
```

**`side.gs`**, in place of `canBuildOn` in `Side`:

```ghost
    canBuildOn(cell) { return world.isFree(cell) and world.ore[cell] == 0; }
```

![A harvester fills up](rts/9.png)

Build a refinery, and look at the credits a minute later.

**Try it:** select the harvester to see how full it is. Then open `ground.tiles`, change the `amount` of the large heaps
to 3000, start again, and you are rich.

## 10. Shooting

### Three sounds

A battle is mostly heard. Make three sounds with *New Sound…*, and use the presets to begin with:

- `shot`, from **Laser**. It will be heard hundreds of times, so it has to be short and not too bright. Turn *Decay*
  down, and let the *Filter* take away the top.
- `blast`, from **Explosion**. Give it a long *Release* and some *Drive*.
- `alarm`, from **Blip**. Draw two notes that take turns, high and low, in the steps.

![A shot](rts/10-shot.png)

Listen to them in the game before you call them done. Alone in the editor, everybody makes sounds that are too long.

### What flies

A shot begins where the barrel ends and follows its target, so it always hits. That is not how a real shell does it. But
a tank that misses a target right in front of it looks like a mistake of the game, and nobody ever complains about one
that hits.

**`effects.gs`**, with the imports:

```ghost
import { play as playSound } from "./news";
```

**`effects.gs`**, in place of `spriteOf`:

```ghost
function spriteOf(name) { return new Sprite(`resources/effects/${name}.sprite`); }

class Shot {
    x;
    y;
    private angle;
    private weapon;
    private flown = 0;
    private pictures;

    constructor(shooter, private target) {
        this.weapon = shooter.data.weapon;
        this.pictures = spriteOf(this.weapon.shot).getSheet();
        this.angle = shooter.aim;
        // It begins where the barrel ends.
        let [x, y] = shooter.mount;
        let [across, down] = ahead(this.angle, this.weapon.barrel);
        this.x = x + across;
        this.y = y + down - this.weapon.up;
    }

    // Answers whether it still flies.
    update(dt) {
        let x = this.target.x;
        let y = this.target.y - (this.target.isSoldier ? 7 : 12);
        let distance = math.distance(this.x, this.y, x, y);
        let step = this.weapon.speed * dt;
        if (distance <= step + 4) {
            let armor = this.target.isBuilding ? "building" : this.target.data.armor;
            this.target.hurt(this.weapon.damage * this.weapon.versus[armor]);
            if (this.weapon.damage > 10) { effects.blast(x, y, true); } else { effects.puff("dust", x, y); }
            return false;
        }
        this.angle = math.angle(this.x, this.y, x, y);
        this.x += math.cos(this.angle) * step;
        this.y += math.sin(this.angle) * step;
        let puffs = (this.flown / 9).floor();
        this.flown += step;
        if (this.weapon.shot == "missile" and (this.flown / 9).floor() > puffs) {
            effects.puff("smoke", this.x, this.y);
        }
        return true;
    }

    // The pictures of a missile go once around, beginning at the right. A shell only has one.
    draw() {
        let count = this.pictures.getCount();
        let turn = ((this.angle / math.tau * count).round() + count) % count;
        let [width, height] = this.pictures.getFrameDimensions();
        this.pictures.draw(turn, this.x.round() - (width / 2).floor(), this.y.round() - (height / 2).floor());
    }
}
```

**`effects.gs`**, at the top of `Effects`:

```ghost
    private shots = [];

    // What lies on the ground.
    private low = [];
```

**`effects.gs`**, in place of `clear` in `Effects`:

```ghost
    clear() {
        this.shots = [];
        this.low = [];
        this.high = [];
    }

    fire(shooter, target) {
        let shot = new Shot(shooter, target);
        this.shots.push(shot);
        this.play("flash", shot.x, shot.y);
        this.hear("shot", shooter);
    }

    // Only what happens on the screen is heard.
    hear(sound, thing) {
        if (camera.shows(thing.x, thing.y)) { playSound(sound); }
    }

    blast(x, y, isSmall = false, delay = 0) { this.play(isSmall ? "pop" : "blast", x, y, 0, 0, delay); }

    // Something that is badly damaged smokes.
    smoke(thing, up) {
        if (random.integer(1, 7) == 1) { this.play("smoke", thing.x + random.integer(-4, 4), thing.y - up, 18, 5); }
    }

    // A soldier who falls, and lies there for a while.
    fall(sprite, x, y) {
        let draw = (share) => {
            canvas.setColor(255, 255, 255, math.min(1, (1 - share) * 4));
            drawAt(sprite, x, y);
            canvas.setColor(color.white);
        };
        this.low.push({ seconds: 5, draw, age: 0 });
    }
```

**`effects.gs`**, in place of `update` in `Effects`:

```ghost
    update(dt) {
        this.shots = this.shots.filter((it) => it.update(dt));
        let goOn = (shows) => {
            for (let show in shows) { show.age += dt / show.seconds; }
            return shows.filter((it) => it.age < 1);
        };
        this.low = goOn(this.low);
        this.high = goOn(this.high);
    }

    drawLow() {
        for (let show in this.low) { show.draw(show.age); }
    }
```

**`effects.gs`**, in place of `drawHigh` in `Effects`:

```ghost
    drawHigh() {
        for (let shot in this.shots) { shot.draw(); }
        for (let show in this.high) {
            if (show.age >= 0) { show.draw(show.age); }
        }
    }
```

An explosion leaves something behind:

**`ground.gs`**, with the imports:

```ghost
import { Sprite } from "lumen:image";
import { drawAt } from "./art";
```

**`ground.gs`**, below the imports:

```ghost
const scorch = new Sprite("resources/effects/scorch.sprite");
```

**`ground.gs`**, in place of `mark` in `Ground`:

```ghost
    // What drives over the grass wears it down, and what explodes burns it.
    mark(x, y, width, height) { this.marks.push([x, y, width, height]); }

    scorch(x, y) { this.marks.push([x, y]); }
```

**`ground.gs`**, in place of `update` in `Ground`:

```ghost
    // All of it goes into the picture at once, as changing the target takes time.
    update() {
        if (this.marks.isEmpty()) { return; }
        canvas.setTarget(this.picture);
        for (let [x, y, width, height] in this.marks) {
            if (width == null) {
                scorch.seek((x + y).round() % 2 + 0.5);
                drawAt(scorch, x, y);
            } else {
                canvas.setColor(74, 47, 53, 0.06);
                canvas.filledRectangle(x - width / 2, y - height / 2, width, height);
                canvas.setColor(color.white);
            }
        }
        canvas.setTarget();
        this.marks = [];
    }
```

### Who shoots at whom

Tanks, soldiers, towers and gun turrets all fight in the same way, so it belongs into `Thing`.

**`thing.gs`**, with the imports:

```ghost
import { effects } from "./effects";
import { world } from "./world";
```

**`thing.gs`**, at the top of `Thing`:

```ghost
    // What it was told to attack, and what it shoots at.
    target = null;
    foe = null;
    private untilLook = 0;
    private untilShot = 0;

    // How far the barrel is pushed back by a shot. It comes forward again.
    private recoil = 0;
```

**`thing.gs`**, in place of `drawTurret` in `Thing`:

```ghost
    drawTurret() {
        let [x, y] = this.mount;
        let [backX, backY] = ahead(this.aim, -this.recoil);
        this.turret.play(`turret ${headingOf(this.aim)}`);
        drawAt(this.turret, x + backX, y + backY);
    }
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

    // Aims at somebody in range and shoots, and answers who that is. It is `null` if nobody is.
    fight(dt) {
        if (this.data.weapon == null) { return null; }
        this.untilShot -= dt;
        this.untilLook -= dt;
        this.recoil = math.max(0, this.recoil - 12 * dt);

        if (this.target != null and this.canHit(this.target)) {
            this.foe = this.target;
        } else if (this.untilLook <= 0) {
            // Looking around takes time, so nobody does it in every frame.
            this.untilLook = 0.25;
            this.foe = this.nearestEnemy();
        }
        if (this.foe != null and !this.canHit(this.foe)) { this.foe = null; }
        if (this.foe == null) {
            this.aimAt(this.angle, dt);
            return null;
        }

        let wanted = math.angle(this.x, this.y, this.foe.x, this.foe.y);
        this.aimAt(wanted, dt);
        if (this.untilShot <= 0 and math.cos(wanted - this.aim) > 0.99) {
            this.untilShot = this.data.weapon.reload;
            this.recoil = this.data.weapon.kick;
            effects.fire(this, this.foe);
        }
        return this.foe;
    }

    // Whoever moves goes first, then what shoots, and fences only when nothing else is there.
    private nearestEnemy() {
        let { units, buildings } = this.side.enemy;
        return this.nearestOf(units)
            ?? this.nearestOf(buildings.filter((it) => it.data.weapon != null))
            ?? this.nearestOf(buildings.filter((it) => !it.isFence))
            ?? (this.isPassing ? null : this.nearestOf(buildings));
    }

    // Whether it is on its way to somewhere, and shouldn't stop for every fence.
    get isPassing() { return false; }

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

`fight` does three things. It finds somebody, which is what it was told to attack if that is near enough, and otherwise
whoever is most dangerous. It aims, which takes time. And it shoots once it has aimed and has loaded again.

Looking for an enemy means measuring the distance to all of them, so nobody does it more than four times a second. You
can't see the difference in the game, but with a hundred units you can see it in the frame rate.

### Units that fight

**`unit.gs`**, at the top of `Unit`:

```ghost
    // Whether it stops to fight whoever it meets on its way.
    isHunting = false;

    isBuilding = false;
    isFence = false;
```

**`unit.gs`**, in place of `update` in `Unit`:

```ghost
    nearestCell(cell) { return this.cell; }

    update(dt) {
        this.wait -= dt;
        // Nobody goes through a door that isn't open.
        if (this.home != null and !this.home.opens()) { return; }
        let isMoving = this.move(dt);
        let isShooting = this.act(dt, isMoving);
        this.show(isMoving ? "walk" : isShooting ? "shoot" : "idle", dt);
    }

    // Fights, or goes on to where it was sent. Answers whether it stands and shoots.
    private act(dt, isMoving) {
        // A turret can shoot on the way. Everybody else has to stand still for it.
        if (isMoving and (this.turret == null or this.home != null)) { return false; }
        if (this.target != null) { this.chase(); }
        let foe = this.fight(dt);
        if (isMoving) { return false; }
        let isStaying = this.goal == null or foe == this.target or (this.isHunting and !this.isCrowded());
        if (foe != null and isStaying) { return true; }
        if (this.wait > 0) { return false; }
        if (this.goal != null) { this.advance(); } else { this.idle(dt); }
        return false;
    }
```

**`unit.gs`**, in place of `drawSelf` in `Unit`:

```ghost
    get isPassing() { return this.goal != null; }

    // Whether another vehicle is right behind it. It then drives on a bit, to give it room.
    private isCrowded() {
        if (this.isSoldier) { return false; }
        return this.side.units.some((other) => {
            if (other.isSoldier or world.steps(other.cell, this.cell) > 3) { return false; }
            return world.steps(other.cell, this.goal) > world.steps(this.cell, this.goal);
        });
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

    die() {
        world.units[this.cell] = null;
        if (this.isSoldier) {
            this.sprite.play(`fall ${headingOf(this.angle)}`);
            effects.fall(this.sprite, this.x, this.y);
        } else {
            effects.blast(this.x, this.y);
            ground.scorch(this.x, this.y);
            effects.hear("blast", this);
        }
    }

    drawSelf() {
        drawAt(this.sprite, this.x, this.y);
        if (this.turret != null) { this.drawTurret(); }
        if (!this.isSoldier and this.share < 0.4) { effects.smoke(this, 18); }
    }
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

`act` reads like the rules of the game. A turret can shoot while its tank drives on, and everybody else has to stand
still for it. Somebody who is only sent away doesn't stop for a fight, but somebody who *hunts* does, and also somebody
who has reached what they were told to attack.

`isCrowded` is there because of roads. The first tank of a column sees an enemy, stops and shoots, and nine others are
stuck behind it. So it goes on a bit while somebody pushes from behind.

### Buildings that fight and burn

**`building.gs`**, with the imports:

```ghost
import "ghost:random";
import { Sprite } from "lumen:image";
import { effects } from "./effects";
import { ground } from "./ground";
```

**`building.gs`**, below the imports:

```ghost
const flame = new Sprite("resources/effects/flame.sprite");
```

**`building.gs`**, in place of `update` in `Building`:

```ghost
    get isFence() { return this.data.isFence ?? false; }

    update(dt) {
        this.age += dt;
        if (this.isRising) {
            this.sprite.update(dt);
            this.isRising = !this.sprite.isFinished();
        }
        if (!this.isRising and (this.side.hasPower or this.data.power == 0)) { this.fight(dt); }
        this.untilShut -= dt;
        this.open = math.clamp(this.open + (this.untilShut > 0 ? 3 : -3) * dt, 0, 1);
        this.watchGuest();
    }

    die() {
        effects.hear("blast", this);
        if (this.guest != null) { this.guest.home = null; }
        this.clear();
        for (let cell in this.cells) {
            let [x, y] = world.middle(cell);
            if (random.integer(1, 5) < 4) {
                // Not all of it at once, nor in a neat row.
                x += random.integer(-6, 6);
                y += random.integer(-12, 4);
                effects.blast(x, y, false, random.random(0, 0.6));
                ground.scorch(x, y);
            }
        }
    }

    private clear() {
        world.fill(this.cells, null);
        this.setSlabs(null);
    }
```

**`building.gs`**, in place of `drawSelf` in `Building`:

```ghost
    private get isBurning() { return this.share < 0.5 and !this.isRising; }

    private drawSelf() {
        if (!this.isRising) { this.sprite.play(this.isBurning ? "damaged" : "stand"); }
        drawAt(this.sprite, this.x, this.y);
    }
```

**`building.gs`**, in place of `draw` in `Building`:

```ghost
    draw() {
        let hasDoor = this.plan.door != null and !this.isRising;
        if (hasDoor) { this.drawInside(); }
        this.drawSelf();
        // What is out of the door already is in front of the building.
        if (hasDoor and this.guest != null) {
            camera.onlyBelow(this.y + this.plan.door.y);
            this.guest.drawSelf();
            camera.onlyBelow(0);
        }
        if (this.turret != null and !this.isRising) { this.drawTurret(); }
        if (this.isBurning) { this.drawFires(); }
    }

    private drawFires() {
        for (let index, [x, y] in this.plan.fires) {
            flame.seek(this.age + index * 0.2);
            drawAt(flame, this.x + x, this.y + y);
        }
        effects.smoke(this, 24);
    }
```

The fires burn where the slices in the picture say, and a gun turret without power stands still. That is worth a raid on
somebody's power plants.

### The other side

**`side.gs`**, at the top of `Side`:

```ghost
    enemy = null;
    private untilAlarm = 0;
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

**`side.gs`**, at the end of `Side`:

```ghost
    wasHurt(thing) {
        if (this.untilAlarm > 0 or !(thing.isBuilding or thing.kind == "harvester")) { return; }
        this.untilAlarm = 15;
        this.say(thing.isBuilding ? "Our base is under attack" : "Harvester under attack", "alarm");
    }

    // Lets go of what was destroyed.
    bury() {
        this.units = this.units.filter((it) => !it.isDead);
        this.buildings = this.buildings.filter((it) => !it.isDead);
    }
```

`bury` is called at the very end of a frame. Until then somebody who died is still in all lists, only with `isDead` set.
If they were taken out at once, a loop that goes over a list right now would skip somebody.

The right button now also attacks, and with A held down they fight on the way:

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
            effects.mark(enemy.x, enemy.y, true);
            return;
        }
        let isHunting = keyboard.isDown("A");
        this.send(cell, isHunting);
        effects.mark(x, y, isHunting);
    }

    private enemyAt(x, y) {
        let unit = this.unitAt(x, y, this.side.enemy);
        if (unit != null) { return unit; }
        let building = world.buildings[world.cellAt(x, y)];
        return building?.side == this.side.enemy ? building : null;
    }
```

**`pointer.gs`**, in place of `send` in `Pointer`:

```ghost
    // Everybody gets a place of their own. Whoever is nearest gets the first one, and vehicles
    // choose before soldiers, who can stand in between.
    private send(cell, isHunting) {
        let steps = (it) => world.steps(it.cell, cell) + (it.isSoldier ? 1000 : 0);
        let units = this.selected.sort((a, b) => steps(a) - steps(b));
        for (let index, place in world.placesFor(units, cell)) { units[index].moveTo(place, isHunting); }
    }
```

Turrets have something better to do now than to follow the mouse:

**`pointer.gs`**, in place of `update` in `Pointer`:

```ghost
    update() { this.selected = this.selected.filter((it) => !it.isDead); }
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(rally, 3)) { side.addUnit("rifle", cell); }
    }
    // Somebody to practice on, until the computer plays by itself.
    let [_, rally] = world.startOf("blue");
    for (let kind in ["tank", "rifle", "rocket"]) {
        let place = world.placesFor([sides[0].units[0]], rally + 30)[0];
        sides[1].addUnit(kind, place).moveTo(rally, true);
    }
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(sides[0].buildings[0].x, sides[0].buildings[0].y);
    tell("Build a power plant");
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 2;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    ground.update();
    for (let side in sides) { side.bury(); }
    pointer.update();
}
```

**`main.gs`**, in place of `drawGround`:

```ghost
function drawGround() {
    ground.draw();
    effects.drawLow();
}
```

![A fight](rts/10.png)

**Try it:** three of them come for you at once, and your riflemen can't do much against the tank. Build barracks and
order rocket soldiers, quickly.

## 11. Walls and gates

### A tileset for walls

Open `resources/walls.png`. There are three blocks of 4 by 4 tiles: a blue wall, a red one, and sandbags. Each tile is
16 pixels wide but **32 high**, since a wall stands up and hides a part of what is behind it.

Make a tileset from it, like you did with the ground:

1. ⌘K, *New Tileset from Image*. Set the height of a tile to 32. `walls.png` can be deleted too.
2. *Auto Tiles*: add `Blue wall`. With the Rectangle, drag from the center of its first tile to the center of the third
   one in the third row. The column on the right and the row at the bottom are walls that are one tile wide: drag from
   center to center of each, and click the center of the post in the corner. Then add `Red wall`, which begins at
   column 4, and `Sandbags`, at column 8.
3. *Depth*: drag over each of the four rows, one at a time. So every tile stands on its own bottom edge, and a wall is
   drawn among the units.

![Auto tiles for walls](rts/11-walls.png)

These 16 have a tile for a single post, for the ends, and for each corner and crossing. So that is all: a wall that finds
its own corners is the same thing as a coast that does.

In the map, click the + beside *Layers*, choose `walls.tiles`, name the layer `Walls`, and drag it between `Trees` and
`Fog`. The finished map has that already.

### Tiles that are buildings

A piece of a wall is a building like the others, with a price and health, but the map draws it. `data.gs` says so with
`tiles`.

**`thing.gs`**, in place of `constructor` in `Thing`:

```ghost
    constructor(readonly side, readonly kind, readonly data) {
        this.health = data.health;
        // Walls are part of the map, and have no picture of their own.
        if (data.tiles != null) { return; }
        this.sprite = spriteOf(side.index, kind);
        if (this.sprite.getAnimations().contains("turret right")) { this.turret = this.sprite.clone(); }
    }
```

**`building.gs`**, in place of `constructor` in `Building`:

```ghost
    // `cell` is its top left corner.
    constructor(side, kind, readonly cell) {
        super(side, kind, BUILDINGS[kind]);
        let { columns, rows } = planOf(kind);
        this.plan = planOf(kind);
        this.cells = footprint(kind, cell);
        world.fill(this.cells, this);
        this.x = (world.column(cell) + columns / 2) * TILE;
        this.y = (world.row(cell) + rows / 2) * TILE;
        this.exit = exitOf(kind, cell);
        if (this.isFence) { this.isRising = false; } else { this.setSlabs("Slab"); }
        this.sprite?.play(this.isGate ? "open" : "build", "once");
        if (this.data.tiles != null) { this.setWall(this.data.tiles[side.index]); }
    }

    private setWall(name) {
        world.map.setAutoTile("Walls", world.column(this.cell), world.row(this.cell), name);
    }
```

### Who gets through

A gate opens for its own side and for nobody else, and soldiers climb over sandbags. That is what `lets` was for.

**`building.gs`**, in place of `lets` in `Building`:

```ghost
    get isGate() { return this.data.isGate ?? false; }

    get isShut() { return this.isGate and this.open < 1; }

    // Whether a unit gets through: everybody of its own side through a gate, and soldiers over
    // sandbags.
    lets(unit) {
        if (this.isGate) { return unit.side == this.side; }
        return this.kind == "sandbags" and unit.isSoldier;
    }
```

**`building.gs`**, in place of `update` in `Building`:

```ghost
    update(dt) {
        this.age += dt;
        if (this.isRising) {
            this.sprite.update(dt);
            this.isRising = !this.sprite.isFinished();
        }
        if (!this.isRising and (this.side.hasPower or this.data.power == 0)) { this.fight(dt); }
        if (this.isGate and this.hasVisitor()) { this.opens(); }
        this.untilShut -= dt;
        this.open = math.clamp(this.open + (this.untilShut > 0 ? 3 : -3) * dt, 0, 1);
        this.watchGuest();
    }

    // Whether one of its own side is on its way near a gate, or in it.
    private hasVisitor() {
        return this.side.units.some((it) => {
            let steps = world.steps(it.cell, this.nearestCell(it.cell));
            return steps < (it.goal != null ? 4 : it.isSoldier ? 1 : 2);
        });
    }
```

**`building.gs`**, in place of `die` in `Building`:

```ghost
    die() {
        effects.hear("blast", this);
        if (this.guest != null) { this.guest.home = null; }
        this.clear();
        for (let cell in this.cells) {
            let [x, y] = world.middle(cell);
            if (this.isFence) {
                effects.blast(x, y, true);
            } else if (random.integer(1, 5) < 4) {
                // Not all of it at once, nor in a neat row.
                x += random.integer(-6, 6);
                y += random.integer(-12, 4);
                effects.blast(x, y, false, random.random(0, 0.6));
                ground.scorch(x, y);
            }
        }
    }

    // Takes it away without a bang, to make room for something else.
    remove() {
        this.isDead = true;
        this.clear();
    }
```

**`building.gs`**, in place of `clear` in `Building`:

```ghost
    private clear() {
        world.fill(this.cells, null);
        if (this.data.tiles != null) { this.setWall(null); } else if (!this.isFence) { this.setSlabs(null); }
    }
```

The picture of a gate has an animation `open` in which it sinks into the ground. A gate that is halfway open is simply
halfway through that animation, so it can turn around at any time.

**`building.gs`**, in place of `drawSelf` in `Building`:

```ghost
    // Whether all of it lies on the ground, so that whoever is there is in front of it. An open gate
    // does.
    private get isFlat() { return this.isGate and !this.isShut; }

    // Shows the picture that it needs now. A gate is as far into its animation as it is open.
    private drawSelf() {
        if (this.isGate) {
            this.sprite.seek(this.open * this.sprite.getLength());
        } else if (!this.isRising) {
            this.sprite.play(this.isBurning ? "damaged" : "stand");
        }
        drawAt(this.sprite, this.x, this.y);
    }

    drawGround() {
        if (this.isFlat) { this.drawSelf(); }
    }
```

**`building.gs`**, in place of `draw` in `Building`:

```ghost
    draw() {
        // The map draws the walls.
        if (this.isFlat or this.sprite == null) { return; }
        let hasDoor = this.plan.door != null and !this.isRising;
        if (hasDoor) { this.drawInside(); }
        this.drawSelf();
        // What is out of the door already is in front of the building.
        if (hasDoor and this.guest != null) {
            camera.onlyBelow(this.y + this.plan.door.y);
            this.guest.drawSelf();
            camera.onlyBelow(0);
        }
        if (this.turret != null and !this.isRising) { this.drawTurret(); }
        if (this.isBurning) { this.drawFires(); }
    }
```

An open gate lies in the ground, so whoever drives over it has to be in front of it, whatever `front` says. That is why
it is drawn along with the ground then.

**`world.gs`**, in place of `fill` in `World`:

```ghost
    // Puts a building on its cells, or takes it away from there. A gate is no obstacle.
    fill(cells, building) {
        for (let cell in cells) {
            let gone = this.buildings[cell];
            if (gone != null and !gone.isGate) { this.addNarrow(cell, -1); }
            if (building != null and !building.isGate) { this.addNarrow(cell, 1); }
            this.buildings[cell] = building;
        }
    }
```

Units wait in front of a gate until it is open, and sandbags protect who stands behind them:

**`unit.gs`**, in place of `advance` in `Unit`:

```ghost
    // Takes the next cell on the way, if nobody is on it.
    private advance() {
        if (this.path == null) {
            // Whoever tries again leaves one for somebody who hasn't got any yet.
            if (paths.left <= (this.tries > 0 ? 1 : 0)) { return; }
            paths.left--;
            this.path = findPath(this, this.goal, this.tries > 0);
        }
        if (this.path.isEmpty()) {
            this.arrive();
            return;
        }

        let next = this.path.last();
        let other = world.blocker(this, next);
        if (!world.isOpen(next, this) or (world.fits(this.cell, this) and !world.fits(next, this))) {
            // Somebody built something there, so it needs another path.
            this.path = null;
        } else if (other != null) {
            this.waitFor(other);
        } else if (this.isShutOut()) {
            this.wait = 0.1;
        } else {
            this.path.pop();
            this.tries = 0;
            this.enter(next);
        }
    }

    // Whether one of the next three cells is in a gate that is still shut. That far ahead, because
    // the front of a vehicle gets there long before its middle.
    private isShutOut() {
        let near = this.path.slice(math.max(0, this.path.length() - 3));
        return near.some((it) => world.buildings[it]?.isShut ?? false);
    }
```

**`unit.gs`**, at the end of `Unit`:

```ghost
    // Sandbags stop half of what is shot at a soldier behind them.
    hurt(damage) {
        let isCovered = this.isSoldier and world.buildings[this.cell]?.kind == "sandbags";
        super.hurt(isCovered ? damage / 2 : damage);
    }
```

`findPath` needs no change at all. It asks `world.fits`, which asks `isOpen`, which asks the building. So your tanks
look for the way through the gate, and those of the enemy for the way around the wall.

### Building a wall

Nobody wants to click forty times for a wall. If there is a piece of one in the same row or column, not too far away,
the gap between them is filled.

**`side.gs`**, below the imports:

```ghost
// How far apart two pieces of a wall can be for the gap between them to be filled.
const GAP = 6;
```

**`side.gs`**, in place of `canPlace` in `Side`:

```ghost
    // Whether a cell is a piece of its own wall, which makes room for a gate.
    isWall(cell) {
        let building = world.buildings[cell];
        return building?.kind == "wall" and building.side == this;
    }

    // Whether a building can stand there: on free ground, near another one of this side, and
    // with nothing in front of a door.
    canPlace(kind, cell) {
        let cells = footprint(kind, cell);
        let { isGate = false } = BUILDINGS[kind];
        let isGood = (it) => this.canBuildOn(it) or (isGate and this.isWall(it));
        if (cells == null or !cells.every(isGood)) { return false; }
        let exit = exitOf(kind, cell);
        // In front of a door there have to be three free cells, as that is how wide a tank is.
        let isAtDoor = (door, it) => (it - door).abs() < 2;
        if (exit != null and !world.fits(exit, { isSoldier: false })) { return false; }
        if (this.buildings.some((it) => it.exit != null and cells.some((cell) => isAtDoor(it.exit, cell)))) {
            return false;
        }
        // Every cell counts, so that it can be as far away on one side as on the other.
        let isNear = (cell, other) => world.steps(other.nearestCell(cell), cell) <= NEARBY;
        return this.buildings.some((other) => cells.some((it) => isNear(it, other)));
    }
```

**`side.gs`**, in place of `place` in `Side`:

```ghost
    place(kind, cell) {
        for (let it in this.gapsTo(kind, cell)) {
            let { cost } = BUILDINGS[kind];
            if (this.credits < cost) { break; }
            this.credits -= cost;
            this.addBuilding(kind, it);
        }
        for (let it in footprint(kind, cell)) { world.buildings[it]?.remove(); }
        this.addBuilding(kind, cell);
        this.lines.building.next();
    }

    // A wall goes on by itself to the next piece of the same kind in a straight line.
    gapsTo(kind, cell) {
        let cells = [];
        if (kind != "wall" and kind != "sandbags") { return cells; }
        for (let [across, down] in [[1, 0], [0, 1], [-1, 0], [0, -1]]) {
            let gap = [];
            for (let step in 1..GAP) {
                let column = world.column(cell) + across * step;
                let row = world.row(cell) + down * step;
                if (!world.has(column, row)) { break; }
                let next = world.cell(column, row);
                let other = world.buildings[next];
                if (other?.kind == kind and other.side == this) {
                    cells = cells.concat(gap);
                    break;
                }
                if (!this.canPlace(kind, next)) { break; }
                gap.push(next);
            }
        }
        return cells;
    }
```

A gate goes right into a wall and takes the place of three pieces of it, and it turns by itself if the wall goes up and
down:

**`pointer.gs`**, with the imports:

```ghost
import { BUILDINGS } from "./data";
```

**`pointer.gs`**, in place of `build` in `Pointer`:

```ghost
    // Turns a gate that is about to be placed, for a wall that goes the other way.
    turn() { this.placing = BUILDINGS[this.placing]?.turned ?? this.placing; }

    // A gate over a wall turns by itself, so that it fits in.
    private fit(x, y) {
        let cell = world.cellAt(x, y);
        if (!(BUILDINGS[this.placing].isGate ?? false) or cell == null) { return; }
        let isWall = (across, down) => this.side.isWall(cell + world.cell(across, down));
        let isAcross = isWall(-1, 0) or isWall(1, 0);
        let isDown = isWall(0, -1) or isWall(0, 1);
        if (isAcross != isDown) { this.placing = isDown ? "gateDown" : "gate"; }
    }

    private build(x, y) {
        this.fit(x, y);
        let cell = this.corner(x, y);
        let { isReady } = this.side.lines.building;
        if (!isReady or cell == null or !this.side.canPlace(this.placing, cell)) { return; }
        this.side.place(this.placing, cell);
        play("click");
        // Nobody wants just one piece of a wall, so the next one is ordered already.
        let { isFence = false, isGate = false } = BUILDINGS[this.placing];
        if (isFence and !isGate) {
            this.side.order(this.placing);
        } else {
            this.placing = null;
        }
    }
```

**`pointer.gs`**, in place of `drawPlacing` in `Pointer`:

```ghost
    // The building under the mouse, on cells that are green if it can stand there.
    private drawPlacing() {
        this.drawGrid();
        this.fit(...camera.toWorld(mouse.x, mouse.y));
        let cell = this.corner(...camera.toWorld(mouse.x, mouse.y));
        let cells = cell == null ? null : footprint(this.placing, cell);
        if (cells == null) { return; }
        let canPlace = this.side.canPlace(this.placing, cell);
        if (canPlace) { cells = cells.concat(this.side.gapsTo(this.placing, cell)); }
        for (let it in cells) {
            let [x, y] = world.middle(it);
            // Yellow is good ground that is too far away.
            let tint = canPlace ? color.green : this.side.canBuildOn(it) ? color.yellow : color.red;
            canvas.setColor(tint.withAlpha(0.45));
            canvas.filledRectangle(x - TILE / 2, y - TILE / 2, TILE - 1, TILE - 1);
        }
        // Of a wall there is no picture, and its cells say enough.
        let { sprite, columns, rows } = planOf(this.placing);
        if (sprite == null) {
            canvas.setColor(color.white);
            return;
        }
        let x = (world.column(cell) + columns / 2) * TILE;
        let y = (world.row(cell) + rows / 2) * TILE;
        canvas.setColor(255, 255, 255, 0.6);
        drawAt(sprite, x, y);
        canvas.setColor(color.white);
    }
```

**`sidebar.gs`**, in place of `COLUMNS`:

```ghost
// Three columns of buttons: the base, what guards it, and the units.
const COLUMNS = [
    ["power", "refinery", "barracks", "factory"],
    ["turret", "sandbags", "wall", "gate", "tower"],
    ["rifle", "rocket", "buggy", "tank", "harvester"],
];
```

**`main.gs`**, in place of `drawGround`:

```ghost
function drawGround() {
    ground.draw();
    effects.drawLow();
    for (let side in sides) {
        for (let building in side.buildings) { building.drawGround(); }
    }
}
```

**`main.gs`**, in place of `keypressed`:

```ghost
function keypressed(key, isRepeat) {
    if (isRepeat) { return; }
    if (key == "F11") { window.toggleFullscreen(); }
    if (key == "R") { pointer.turn(); }
    if (key == "Escape") {
        pointer.placing = null;
        pointer.selected = [];
    }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

![A wall with a gate, and a tower behind it](rts/11.png)

**Try it:** close your base with a wall and leave no gate in it. Then order a tank and send it out. It drives up to the
wall and stops, as near as it can get.

## 12. Fog and the radar

### Fog

Nobody should see the whole map from the start. The auto tile `Fog` covers everything, and each unit clears a circle
around it.

Choose the layer `Fog` in the map, set its *Tint* to `#1c1c22`, a dark charcoal, and hide it with the eye, so that it
isn't in your way while you draw. The game shows it again.

![The layer for the fog](rts/12-fog.png)

The tiles are white, and a tint colors all that is on a layer. So the same nine tiles could also be clouds, or snow.

**`world.gs`**, below the imports:

```ghost
// Which layers of the map show what kind of ground there is, with the top one first.
const GROUNDS = ["Trees", "Trees 2", "Hills", "Lakes", "Paths", "Land"];
```

**`world.gs`**, at the top of `World`:

```ghost
    // What the player has seen, and the cells that look different on the radar now.
    seen = [];
    changed = [];
```

**`world.gs`**, in place of `load` in `World`:

```ghost
    load(path) {
        this.map = new Tilemap(path);
        this.map.setVisible("Fog", true);
        this.columns = this.map.getColumns();
        this.rows = this.map.getRows();
        let cells = 0..<this.columns * this.rows;
        this.isBlocked = cells.map((it) => this.map.isSolid(...this.middle(it)));
        this.ore = cells.map((it) => this.map.getValues("Ore", this.column(it), this.row(it))?.amount ?? 0);
        this.units = cells.map((it) => null);
        this.buildings = cells.map((it) => null);
        this.narrow = cells.map((it) => 0);
        for (let cell, it in this.isBlocked) {
            if (it) { this.addNarrow(cell, 1); }
        }
        this.seen = cells.map((it) => false);
        this.changed = [];
    }
```

**`world.gs`**, in place of `takeOre` in `World`:

```ghost
    // Takes up to so much ore out of a cell, and answers how much there was.
    takeOre(cell, wanted) {
        let taken = math.min(wanted, this.ore[cell]);
        let before = (this.ore[cell] / HEAP).ceil();
        this.ore[cell] -= taken;
        let left = (this.ore[cell] / HEAP).ceil();
        if (left < before) {
            // The next smaller heap is two tiles further left, as there are two of each size.
            let at = ["Ore", this.column(cell), this.row(cell)];
            this.map.setTile(...at, left == 0 ? null : this.map.getTile(...at) - 2);
            if (left == 0 and this.seen[cell]) { this.changed.push(cell); }
        }
        return taken;
    }

    // Lifts the fog in a circle around a cell.
    reveal(cell, sight) {
        for (let down in -sight..sight) {
            for (let across in -sight..sight) {
                let column = this.column(cell) + across;
                let row = this.row(cell) + down;
                let isNear = across * across + down * down <= sight * sight + 1;
                if (!isNear or !this.has(column, row)) { continue; }
                let there = this.cell(column, row);
                if (this.seen[there]) { continue; }
                this.seen[there] = true;
                this.changed.push(there);
                this.map.setAutoTile("Fog", column, row, null);
            }
        }
    }

    // What kind of ground is in a cell, as the name of its topmost layer.
    groundAt(cell) {
        let hasTile = (layer) => this.map.getTile(layer, this.column(cell), this.row(cell)) != null;
        return GROUNDS.find(hasTile) ?? "Sea";
    }
```

This is the auto tile again, the other way around. `setAutoTile` with `null` takes the fog away from one cell, and those
around it get a soft edge. The map does that by itself.

Now everybody has to say what they see. Only the player needs it, as the computer isn't fooled by fog anyway.

**`side.gs`**, in place of `canBuildOn` in `Side`:

```ghost
    canBuildOn(cell) {
        return world.isFree(cell) and world.ore[cell] == 0 and (world.seen[cell] or !this.isPlayer);
    }

    // Only for the player is there fog to lift.
    sees(cell, sight) {
        if (this.isPlayer) { world.reveal(cell, sight); }
    }
```

**`unit.gs`**, in place of `constructor` in `Unit`:

```ghost
    constructor(side, kind, cell) {
        super(side, kind, UNITS[kind]);
        this.cell = cell;
        let [x, y] = world.middle(cell);
        this.x = x;
        this.y = y;
        world.units[cell] = this;
        // Nobody is exactly as fast as the others, so that they don't march in step.
        this.sprite.setSpeed(random.random(0.9, 1.1));
        side.sees(cell, this.data.sight);
    }
```

**`unit.gs`**, in place of `enter` in `Unit`:

```ghost
    private enter(next) {
        world.units[this.cell] = null;
        world.units[next] = this;
        this.cell = next;
        this.side.sees(next, this.data.sight);
    }
```

**`building.gs`**, in place of `constructor` in `Building`:

```ghost
    // `cell` is its top left corner.
    constructor(side, kind, readonly cell) {
        super(side, kind, BUILDINGS[kind]);
        let { columns, rows } = planOf(kind);
        this.plan = planOf(kind);
        this.cells = footprint(kind, cell);
        world.fill(this.cells, this);
        for (let it in this.cells) { side.sees(it, this.data.sight); }
        this.x = (world.column(cell) + columns / 2) * TILE;
        this.y = (world.row(cell) + rows / 2) * TILE;
        this.exit = exitOf(kind, cell);
        if (this.isFence) { this.isRising = false; } else { this.setSlabs("Slab"); }
        this.sprite?.play(this.isGate ? "open" : "build", "once");
        if (this.data.tiles != null) { this.setWall(this.data.tiles[side.index]); }
    }
```

What is in the fog can't be attacked, and doesn't show its health:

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

The frame at the top of the sidebar is still empty. The radar is a target with one pixel for each cell, and only the
cells that have changed are painted anew.

**`sidebar.gs`**, with the imports:

```ghost
import { Target } from "lumen:canvas";
import { drawIcon, TILE } from "./art";
import { camera, VIEW } from "./camera";
import { world } from "./world";
```

**`sidebar.gs`**, below the imports:

```ghost
// What the radar shows: each kind of ground, ore, and the two sides.
const GROUND = {
    Land: color.hex("#63c74d"), Paths: color.hex("#e4a672"), Hills: color.hex("#3e8948"),
    Trees: color.hex("#265c42"), "Trees 2": color.hex("#265c42"), Lakes: color.hex("#32dce8"),
    Sea: color.hex("#0099db"),
};
const ORE = color.hex("#ffcb52");
const TINTS = [color.hex("#1e4fd5"), color.hex("#e23a43")];
const FOG = color.hex("#1c1c22");
const DARK = color.hex("#181425");

// Where the radar is on the screen.
const RADAR = { x: VIEW.width + 3, y: 3, width: 122, height: 91 };
```

**`sidebar.gs`**, in place of `constructor` in `Sidebar`:

```ghost
    // One pixel for each cell.
    private radar = new Target(world.columns, world.rows);
    private scale = RADAR.width / world.columns;

    constructor(private side, private pointer) {
        canvas.setTarget(this.radar);
        canvas.clear(FOG);
        canvas.setTarget();
    }
```

**`sidebar.gs`**, in place of `pressed` in `Sidebar`:

```ghost
    pressed(x, y, button) {
        if (y < RADAR.y + RADAR.height) {
            let cellsAcross = (x - RADAR.x) / this.scale;
            let cellsDown = (y - RADAR.y) / this.scale;
            this.pressedRadar(cellsAcross * TILE, cellsDown * TILE, button);
            return;
        }
        let kind = this.kindAt(x, y);
        if (kind != null and this.side.isOffered(kind)) { this.pressedButton(kind, button); }
    }

    // The left button looks at a place, and the right one sends somebody there.
    private pressedRadar(x, y, button) {
        if (button == "right") { this.pointer.command(x, y); } else { camera.lookAt(x, y); }
    }

    // Paints what has changed since the last time, which is a few cells or none.
    update() {
        if (world.changed.isEmpty()) { return; }
        canvas.setTarget(this.radar);
        for (let cell in world.changed) {
            canvas.setColor(world.ore[cell] > 0 ? ORE : GROUND[world.groundAt(cell)]);
            canvas.filledRectangle(world.column(cell), world.row(cell), 1, 1);
        }
        canvas.setTarget();
        canvas.setColor(color.white);
        world.changed = [];
    }

    // The radar needs power, like everything else.
    private drawRadar() {
        let { x, y, width, height } = RADAR;
        if (!this.side.hasPower) {
            canvas.setColor(DARK);
            canvas.filledRectangle(x, y, width, height);
            canvas.setColor(color.white);
            canvas.printf("No power", x, y + 36, width, "center");
            return;
        }
        this.radar.draw(x, y, 0, this.scale);
        for (let side in [this.side, this.side.enemy]) {
            canvas.setColor(TINTS[side.index]);
            for (let thing in side.buildings.concat(side.units)) {
                if (!world.seen[thing.cell]) { continue; }
                let { columns, rows } = thing.isBuilding ? thing.plan : { columns: 1, rows: 1 };
                let left = x + world.column(thing.cell) * this.scale;
                let top = y + world.row(thing.cell) * this.scale;
                let width = math.max(2, columns * this.scale);
                canvas.filledRectangle(left, top, width, math.max(2, rows * this.scale));
            }
        }
        canvas.setColor(color.white);
        let small = this.scale / TILE;
        let left = x + (camera.x * small).round() + 0.5;
        let top = y + (camera.y * small).round() + 0.5;
        canvas.rectangle(left, top, camera.width * small - 1, camera.height * small - 1);
    }
```

**`sidebar.gs`**, in place of `draw` in `Sidebar`:

```ghost
    draw() {
        this.drawRadar();
        panel.draw(VIEW.width, 0);
        canvas.setColor(color.hex("#ffcb52"));
        canvas.printf(this.side.credits.round(), VIEW.width, 98, 118, "right");
        this.drawPower();
        for (let column, kinds in COLUMNS) {
            for (let row, kind in kinds) { this.drawButton(kind, LEFT + column * WIDTH, FIRST + row * HEIGHT); }
        }
        this.drawHint();
    }
```

`groundAt` looks through the layers from the top to find out which color a cell has. So the radar shows whatever you
draw on the map, and there is no second picture to keep up to date.

The radar is also a way to get around: the left button looks at a place, and the right one sends whoever is selected
there.

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    paths.left = 2;
    for (let side in sides) { side.update(dt); }
    effects.update(dt);
    ground.update();
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update();
}
```

![Most of the island is still in the fog](rts/12.png)

**Try it:** send a buggy around the coast. It sees further than a tank and is much faster, which is all that it is good
for.

## 13. The other side

The opponent has a side like yours, with the same prices and the same rules. All that is missing is somebody who plays
it.

**`side.gs`**, at the end of `Side`:

```ghost
    count(kind) { return this.buildings.concat(this.units).filter((it) => it.kind == kind).length(); }

    // Walls alone are no base.
    get isBeaten() { return this.buildings.every((it) => it.isFence); }
```

**`commander.gs`** is new:

```ghost
// The computer. It looks at its side once a second, and does what a player could do: it
// orders, places and sends. It gets nothing for free.

import "ghost:math";
import "ghost:random";
import { planOf } from "./plan";
import { world } from "./world";

// What it builds, in this order. Whatever is destroyed is built again.
const PLAN = [
    "power", "refinery", "barracks", "tower", "factory", "power", "turret", "refinery", "tower",
    "power", "turret", "tower", "turret",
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

    // A place near one of its buildings, with room to drive around it. Buildings are high, and hide
    // what is right behind them, so there is more room above and below than on the sides. If it finds
    // none this time, it tries again in a second.
    private findPlace(kind) {
        let { buildings } = this.side;
        for (let _ in 1..100) {
            let near = buildings[random.integer(0, buildings.length() - 1)];
            let column = world.column(near.cell) + random.integer(-10, 10);
            let row = world.row(near.cell) + random.integer(-10, 10);
            if (!this.hasRoom(kind, column, row)) { continue; }
            let cell = world.cell(column, row);
            if (this.side.canPlace(kind, cell)) { return cell; }
        }
        return null;
    }

    private hasRoom(kind, column, row) {
        let { columns, rows } = planOf(kind);
        for (let y in row - 3..row + rows + 2) {
            for (let x in column - 3..column + columns + 2) {
                if (!world.has(x, y) or !world.isOpen(world.cell(x, y))) { return false; }
            }
        }
        return true;
    }

    private train() {
        let { soldier, vehicle } = this.side.lines;
        if (vehicle.kind == null) {
            let isPoor = this.side.count("harvester") < 3;
            this.side.order(isPoor ? "harvester" : random.integer(1, 3) == 1 ? "buggy" : "tank");
        }
        // The buildings should not have to wait for the soldiers.
        if (soldier.kind == null and this.side.credits > 400) {
            this.side.order(random.integer(1, 3) == 1 ? "rocket" : "rifle");
        }
    }

    // Once it is time and enough of them stand around, they go. The next wave is a larger one.
    private attack() {
        let idle = this.side.units.filter((it) => {
            return it.data.weapon != null and it.goal == null and it.foe == null;
        });
        let home = idle.filter((it) => !it.isHunting);
        // Whoever can't afford a full wave goes with what there is after another minute.
        let isEnough = home.length() >= this.wave or this.untilWave < -60;
        if (this.untilWave <= 0 and isEnough and !home.isEmpty()) {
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
        let buildings = this.side.enemy.buildings.filter((it) => !it.isFence);
        let nearest = buildings.sort((a, b) => steps(a) - steps(b)).first();
        if (nearest != null) { unit.moveTo(nearest.nearestCell(unit.cell), true); }
    }
}
```

It thinks once a second, and only about three things.

`build` has a **plan**, a list of buildings in a good order. It builds the first one that is missing. That is the whole
strategy, and it has a nice side effect: if you destroy its refinery, the refinery is the first thing in the plan that
is missing, so it is built again before anything new.

`train` keeps both lines busy. While there are fewer than three harvesters, it gets more of those, as money comes first.

`attack` collects whoever has nothing to do. When the time has come and there are enough, all of them go at once. A wave
of eight tanks is a problem, and eight tanks one after the other are not. Each wave is larger than the last.

It doesn't cheat. But it does know where you are, which makes up for not being very clever.

### Winning and losing

**`main.gs`**, with the imports:

```ghost
import "lumen:color";
import { Commander } from "./commander";
```

**`main.gs`**, below the imports:

```ghost
let commander;
```

**`main.gs`**, in place of `begin`:

```ghost
function begin() {
    world.load("resources/battlefield.map");
    ground.clear();
    effects.clear();
    sides = [new Side(0, true), new Side(1, false)];
    sides[0].enemy = sides[1];
    sides[1].enemy = sides[0];
    for (let index, side in sides) {
        let [start, rally] = world.startOf(["blue", "red"][index]);
        side.addBuilding("yard", start).finish();
        for (let cell in world.freeCells(rally, 3)) { side.addUnit("rifle", cell); }
    }
    commander = new Commander(sides[1]);
    pointer = new Pointer(sides[0]);
    sidebar = new Sidebar(sides[0], pointer);
    camera.lookAt(sides[0].buildings[0].x, sides[0].buildings[0].y);
    tell("Build a power plant");
}

function isOver() { return sides.some((it) => it.isBeaten); }
```

**`main.gs`**, in place of `update`:

```ghost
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
    sidebar.update();
}
```

**`main.gs`**, in place of `draw`:

```ghost
function draw() {
    camera.begin();
    world.map.drawSorted(things());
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
    if (key == "R") {
        if (isOver()) { begin(); } else { pointer.turn(); }
    }
    if (key == "Escape") {
        pointer.placing = null;
        pointer.selected = [];
    }
    if ("123456789".contains(key)) { pointer.group(key); }
}
```

![An attack on the base](rts/13.png)

This is a game now. The first wave comes after three minutes, so have a few rocket soldiers and a gun turret by then.

**Try it:** find out what beats it. If you always win in the same way, change the plan or the first wave in
`commander.gs`, and it has an answer the next time.

## 14. A march

What is missing is music, and that is made in Studio too. Press ⌘K, choose *New Song…*, and name it `march`.

The upper half of the **song editor** is the arrangement, with a row for each track. The lower half has the notes of the
pattern that is selected, or its instrument. Tab changes between them, and Space plays.

Set the tempo to **112** and the key to **A minor**: serious, but with a spring in its step. The song is four bars long,
over and over. It has four tracks:

**Drums.** Begin here, as the rest leans on them. One bar is enough, repeated four times. A closed hat on every second
step, and a kick on the first and the third beat. The snare is on the second and the fourth, and two quick ones behind
the last make it a march.

![The drums](rts/14-drums.png)

**Bass.** Double-click an empty place in the second track, and choose a length of four bars. The notes are A, A, F and
G, one for each bar. Break each into eighths, and let a few jump up an octave, so that it walks. The brighter rows are
the notes of the key. As long as you stay on those, nothing can go wrong.

**Chords.** One for each bar, and quiet: A C E twice, then A C F, then G B D. Only one or two notes move from each to
the next, which is why it sounds smooth.

**Lead.** The melody. Name this track `Lead`, since the game looks for that name. Keep to a few notes, and let some of
them be long.

![The lead](rts/14-lead.png)

### Louder in a fight

A song is played by the game, note by note, so the game can also change it. The lead will only come in while there is a
fight.

**`news.gs`**, with the imports:

```ghost
import "ghost:math";
```

**`news.gs`**, below the imports:

```ghost
// The song goes on all the time. Its lead only comes in while there is a fight.
const music = new Source("resources/march.song");
let fight = 0;
```

**`news.gs`**, in place of `updateNews`:

```ghost
export function beginMusic() {
    music.setLooping(true);
    music.setVolume(0.5);
    music.play();
}

// Somebody shoots, so the lead stays in for a while, and fades out after that.
export function heat() { fight = 8; }

export function updateNews(dt) {
    news.left -= dt;
    fight = math.max(0, fight - dt);
    music.setTrackVolume("Lead", math.min(1, fight / 3));
}
```

**`effects.gs`**, with the imports:

```ghost
import { heat, play as playSound } from "./news";
```

**`effects.gs`**, in place of `fire` in `Effects`:

```ghost
    fire(shooter, target) {
        let shot = new Shot(shooter, target);
        this.shots.push(shot);
        this.play("flash", shot.x, shot.y);
        this.hear("shot", shooter);
        if (camera.shows(shot.x, shot.y)) { heat(); }
    }
```

**`main.gs`**, with the imports:

```ghost
import { beginMusic, drawNews, tell, updateNews } from "./news";
```

**`main.gs`**, in place of `load`:

```ghost
function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
    begin();
    beginMusic();
}
```

Each shot on the screen sets `fight` to eight seconds. While that runs out, the lead fades away again.

**Try it:** leave the song open while the game runs, change a note, and save. You hear it in the game. Four bars get old
quickly, so give the song four more in which the drums are silent.

## 15. Balance it while it runs

Now the game works, but is it good? Is a tank worth 700 credits? Does the first wave come too early? You find out by
playing, and it takes forever if you have to start again for each number.

So give yourself some knobs. A **panel** is a function that says what is in it, and Lumen Studio shows that beside the
game. Players never see it.

**`tuning.gs`** is new:

```ghost
// The panel in Lumen Studio that changes the units while the game runs. What turns out to be good
// goes into data.gs by hand.

import { UNITS } from "./data";

let kind = "tank";

export function tuneUnits(panel) {
    panel.choice("Unit", kind, UNITS.keys(), (name) => { kind = name; });
    let data = UNITS[kind];
    panel.slider("Speed", data.speed, 10, 120, (value) => { data.speed = value; });
    panel.slider("Sight", data.sight, 4, 20, 1, (value) => { data.sight = value; });
    if (data.weapon == null) { return; }
    panel.slider("Damage", data.weapon.damage, 1, 80, (value) => { data.weapon.damage = value; });
    panel.slider("Range", data.weapon.range, 2, 14, (value) => { data.weapon.range = value; });
}
```

**`commander.gs`**, at the end of `Commander`:

```ghost
    // Sends whoever there is at once, for whoever tunes the game.
    hurry() {
        this.untilWave = 0;
        this.wave = 1;
    }
```

**`main.gs`**, with the imports:

```ghost
import "lumen:editor";
import { tuneUnits } from "./tuning";
```

**`main.gs`**, below the imports:

```ghost
// How fast everything goes.
let speed = 1;
```

**`main.gs`**, in place of `load`:

```ghost
function load() {
    window.setTitle("Dust and Ore");
    window.setLogicalSize(640, 360);
    window.setPixelPerfect(true);
    window.setMode(1280, 720);
    window.setResizable(true);
    begin();
    beginMusic();
    editor.panel("Battle", tune);
    editor.panel("Units", tuneUnits);
}

// What Lumen Studio shows beside the game, to try things without playing up to them.
function tune(panel) {
    let us = sides[0];
    panel.number("Credits", us.credits.round(), (value) => { us.credits = value; });
    panel.slider("Speed", speed, 0, 4, (value) => { speed = value; });
    panel.show("Units", `${us.units.length()} against ${us.enemy.units.length()}`);
    panel.button("Attack Now", () => commander.hurry());
    panel.button("Reveal Map", () => world.reveal(world.cell(world.columns / 2, world.rows / 2), 90));
}
```

**`main.gs`**, in place of `update`:

```ghost
function update(dt) {
    updateNews(dt);
    camera.update(dt);
    dt *= speed;
    if (!isOver()) {
        paths.left = 2;
        for (let side in sides) { side.update(dt); }
        commander.update(dt);
    }
    effects.update(dt);
    ground.update();
    for (let side in sides) { side.bury(); }
    pointer.update();
    sidebar.update();
}
```

![The panels beside the game](rts/15.png)

The two panels are in *Game* on the right, above the variables of the game. To see the game right beside them, set
*Open games in* to *Editor Tab* in *Settings → Games*, and start it again.

Drag *Speed* to 4 and skip the first minutes. Press *Attack Now* and see whether your base holds. Choose the tank in
*Units* and drag its *Damage* while it is shooting.

A few things to look for:

- **Is there one unit that beats everything?** Then nobody builds the others. Make it more expensive, or give something
  else more `versus` it.
- **Does somebody who only builds defenses win?** Then the waves have to grow faster.
- **When is the first fight?** Before the fifth minute, or it gets boring.

What you change here is forgotten when the game ends. When a number feels right, write it into `data.gs`.

## 16. Hand it to somebody

Choose *Build Game…* (⇧⌘B), the systems it is for, and a place for it. What comes out is one file for each of them
with the whole game in it: an app for every Mac, an `.exe` for Windows, a program for Linux. Whoever plays it needs
neither Lumen nor Studio.

![Dust and Ore](rts/finished.png)

You made a real-time strategy game. Every picture, tile, note and line of it is in one folder, and all of it is yours to
change.

### What to take with you

- **Let the editors know things.** Where a door is, where a base begins, how much ore a tile has and what a road is:
  none of that is in the code. So you can change it without reading any.
- **One rule for who is in front.** Whatever touches the ground further down is drawn later.
- **A thing takes more room than its middle.** Ask whether all of it fits, before it goes there.
- **Share the work between frames.** Two paths, a look around four times a second, one thought a second. Nobody notices,
  and a hundred units run smoothly.
- **The computer plays by the same rules.** Then everything that you make for the player is there for it as well.

### Where to go from here

- **A second island.** Make another map with the same layers and objects, and let the player choose. No code has to
  change.
- **A mission.** Put an object of the kind `reinforcements` on the map, and let two tanks appear there when somebody
  comes near.
- **A new unit.** Copy `tank.sprite`, draw on it, and add a line to `UNITS`: an artillery with a range of 14 that can't
  defend itself.
- **Repair.** A building that heals the vehicles beside it, for credits.
- **Two players.** Everything that a player does goes through `Side`. It doesn't care who calls it.

### Credits

- The terrain is from [Sunnyside World](https://danieldiggle.itch.io/sunnyside) by Daniel Diggle. It is here because
  this is a tutorial. For a game of your own, get the pack from its page and read what the artist allows there.
- The soldiers are drawn over [Small 8-direction Characters](https://axulart.itch.io/small-8-direction-characters) by
  AxulArt, which is under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and were changed.
- Everything else was made for this tutorial and is part of Lumen.
