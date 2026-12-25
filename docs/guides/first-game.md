# Your first game

A game in Lumen is a folder with a file called `main.gs`. This page makes one, a little at a time, until there is something to play.

## Something on the screen

Lumen calls `draw()` for every frame. What it draws is what there is to see:

```ghost
import "lumen:canvas";
import "lumen:color";

function draw() {
    canvas.setColor(color.yellow);
    canvas.filledCircle(100, 100, 16);
}
```

Press Play in the editor, or run `lumen --watch` in its folder. Leave the game running from here on: when you save the file, the game has it at once.

## Something that moves

`update()` is called before every `draw()`, with how many seconds the last frame took. What changes goes in there. What
has to be remembered goes in a variable outside of the functions:

```ghost
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";

const SPEED = 180;

let x = 100;
let y = 100;

function update(dt) {
    if (keyboard.isDown("Left")) { x -= SPEED * dt; }
    if (keyboard.isDown("Right")) { x += SPEED * dt; }
    if (keyboard.isDown("Up")) { y -= SPEED * dt; }
    if (keyboard.isDown("Down")) { y += SPEED * dt; }
}

function draw() {
    canvas.setColor(color.yellow);
    canvas.filledCircle(x, y, 16);
}
```

**A speed is always multiplied by `dt`.** 180 means 180 pixels in a second then, on a slow computer as on a fast one.

## Something to do

Coins to collect make a game of it. Each is a map with a place, and all of them are a list. A coin that is touched goes
somewhere else:

```ghost
import "ghost:math";
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import "lumen:keyboard";
import "lumen:window";

const SPEED = 180;

let player = { x: 100, y: 100 };
let coins = [];
let score = 0;

function place(coin) {
    coin.x = random.integer(20, window.width - 20);
    coin.y = random.integer(20, window.height - 20);
}

function load() {
    for (let count in 1..5) {
        let coin = { x: 0, y: 0 };
        place(coin);
        coins.push(coin);
    }
}

function update(dt) {
    if (keyboard.isDown("Left")) { player.x -= SPEED * dt; }
    if (keyboard.isDown("Right")) { player.x += SPEED * dt; }
    if (keyboard.isDown("Up")) { player.y -= SPEED * dt; }
    if (keyboard.isDown("Down")) { player.y += SPEED * dt; }

    for (let coin in coins) {
        if (math.distance([player.x, player.y], [coin.x, coin.y]) < 24) {
            place(coin);
            score += 1;
        }
    }
}

function draw() {
    canvas.setColor(color.yellow);
    for (let coin in coins) { canvas.filledCircle(coin.x, coin.y, 8); }
    canvas.setColor(color.cyan);
    canvas.filledCircle(player.x, player.y, 16);
    canvas.setColor(color.white);
    canvas.print(`Coins: ${score}`, 20, 20);
}
```

`load()` is called once, before anything else.

## Something to look at

- Draw a character in the sprite editor, and show it with a `Sprite`.
- Draw a world in the map editor, and walk around in it with a `Tilemap`.
- Load a sound with a `Source`, and play it when a coin is found.
