# Your first game

Build a small game where a cat collects coins.

## Create the game

Choose *New Game from Template…* in Lumen Studio, give it a name, and click *Create*. Press Play and walk around with the arrow
keys.

The *Resources* panel shows what the game is made of:

| Group | Resource | |
|---|---|---|
| | `main` | Says which scene the game begins with |
| Scenes | `start` | A map, and a class for what happens there |
| Entities | `Player` | A class that says what the player does |
| Sprites | `player` | What the player looks like |

**The name is the link.** The map has an object of the kind `Player`, so Lumen makes one of that class, and gives it the sprite
with the same name. Nothing else has to connect them.

Each of these is a file in the folder of the game, such as `entities/player.gs`. Without Lumen Studio, run `lumen --watch` in
that folder.

## Change the player

Open `Player` under *Entities*. Lumen calls `update()` in every frame, and passes the duration of the last one in seconds:

```ghost
import "lumen:keyboard";
import { Entity } from "lumen:scene";

export class Player extends Entity {
    speed = 120;

    update(dt) {
        let across = (keyboard.isDown("right") ? 1 : 0) - (keyboard.isDown("left") ? 1 : 0);
        let down = (keyboard.isDown("down") ? 1 : 0) - (keyboard.isDown("up") ? 1 : 0);
        this.move(across * this.speed * dt, down * this.speed * dt);
    }
}
```

Keep the game running, change `speed` to 200 and save. The game picks up the change, and the cat is faster.

**Always multiply speeds by `dt`.** The player then moves 200 pixels per second, no matter how fast the computer is.

## Add coins

Press + beside *Entities*, and name the new one `Coin`:

**`entities/coin.gs`** is new:

```ghost
import "lumen:canvas";
import "lumen:color";
import { Entity } from "lumen:scene";
import { Player } from "./player";

export class Coin extends Entity {
    width = 10;
    height = 10;

    // Called in every frame for each entity that it touches.
    touch(other) {
        if (other is Player) { this.remove(); }
    }

    draw() {
        canvas.setColor(color.yellow);
        canvas.filledCircle(this.x, this.y - 5, 5);
    }
}
```

`x` and `y` are where an entity stands: the middle of its lower side. `width` and `height` are how much room it takes, and what
others can touch.

Now open `start` under *Scenes*, which shows its map. Choose `Coin` among the entities below the map, and click where you want
coins. Save, and play again to collect them.

## Count them

A scene has a class too. Click the arrow before `start`, open `start.gs`, and have it count the coins and draw the score:

**`scenes/start.gs`** begins anew:

```ghost
import "lumen:canvas";
import "lumen:color";
import { Scene } from "lumen:scene";

export class Start extends Scene {
    coins = 0;

    // Called once, when everything is there.
    begin() {
        this.camera.zoom = 2;
    }

    // Called in every frame. It is over everything else, and the camera doesn't move it.
    draw() {
        canvas.setColor(color.white);
        canvas.print(`Coins: ${this.coins}`, 20, 20);
    }
}
```

Every entity knows the scene it is in. When a coin is collected, it adds to the score and goes to another place:

**`entities/coin.gs`** begins anew:

```ghost
import "ghost:random";
import "lumen:canvas";
import "lumen:color";
import { Entity } from "lumen:scene";
import { Player } from "./player";

export class Coin extends Entity {
    width = 10;
    height = 10;

    touch(other) {
        if (!(other is Player)) { return; }
        this.scene.coins += 1;
        this.x = random.integer(10, this.scene.map.getWidth() - 10);
        this.y = random.integer(20, this.scene.map.getHeight() - 10);
    }

    draw() {
        canvas.setColor(color.yellow);
        canvas.filledCircle(this.x, this.y - 5, 5);
    }
}
```

## Next steps

- Press + beside *Sprites*, draw a `coin`, and take `draw()` out of the class. The coin looks like the sprite with its name.
- Draw a tileset, and paint the ground of the map with it.
- Make a sound called `coin`, and play it with `new Source("coin").play()` when a coin is collected.
- Read [Scenes and entities](scenes.md) for everything they can do.

A game doesn't need any of this: `main.gs` can also declare `update(dt)` and `draw()` and do all of it alone.
[The game loop](game-loop.md) describes that.
