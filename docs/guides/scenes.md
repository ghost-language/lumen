# Scenes and objects

Build a game from scenes, objects and scripts that find each other by their names.

## Folders

Each kind of thing has its folder. Make as many folders inside as you like.

| Folder | What is in it |
|---|---|
| `scenes` | Places, each with a map, a class, or both |
| `objects` | Who and what can be in a scene |
| `scripts` | What objects, scenes or the game share |
| `sprites` | Sprites and images |
| `tilesets` | Tilesets that several maps use |
| `sounds`, `music` | Sounds and songs |
| `particles`, `shaders`, `fonts` | One kind each |
| `data`, `documents` | Tables, texts and notes |

`main.gs` is beside them. It says where the game begins:

```ghost
import { game } from "lumen:scene";

game.title = "My Game";
game.first = "harbor";
```

A game that declares `update(dt)` and `draw()` in `main.gs` and uses none of this works as well. Both can be used together: `update(dt)` runs before the scene, and `draw()` draws over it.

## Names

**The name is the link.** A class has the name of its file, with a capital for each word:

| You write | Lumen finds |
|---|---|
| `game.go("harbor")` | `harbor.map` and `harbor.gs`, with the class `Harbor`, in `scenes` |
| An object of the kind `Orc` | `orc.gs`, with the class `Orc`, in `objects` |
| The class `Orc` | `orc.sprite` in `sprites` |
| `new Particles("rain")` | `rain.particles` in `particles` |
| `new Source("step")` | `step.sound` in `sounds` or `music` |

The folders inside are only for order. `orc.sprite` can be in `sprites/enemies` today and in `sprites/forest` tomorrow, and nothing else has to change. If two files have the same name, write the folder too, as in `new Sprite("flowers/rose")`.

An `import` is the exception. It names the whole path, as in every program.

## On the map

Put objects on a map, and give them the name of a class as their kind. When the game goes to the scene, Lumen makes an instance of the class for each of them.

```ghost
import "lumen:keyboard";
import { Object } from "lumen:scene";

export class Player extends Object {
    speed = 70;

    update(dt) {
        let across = (keyboard.isDown("right") ? 1 : 0) - (keyboard.isDown("left") ? 1 : 0);
        this.move(across * this.speed * dt, 0);
    }
}
```

The public fields of the class are its values. An object can have others: set `speed` to 90 on the map, and this one is faster. A value can be a link to another object, such as the key that opens a door. In the game the field holds that object, so a door asks `this.key.isTaken`.

Every object can do without a class. Leave its kind empty, and it is only a place with a name, such as where a player starts. Nothing is made for it, so the map has it, and not the scene:

| On the map | In the game |
|---|---|
| An object of the kind `Player` | The scene has it: `scene.find(Player)`, or `scene.find("Anna")` by its name |
| An object without a kind, called `start` | The map has it: `scene.map.getObject("start")` answers its `x` and `y` |

## What happens when

Every class has the same methods. Write those you need:

| Method | When it is called |
|---|---|
| `begin()` | Once, when everything is there |
| `update(dt)` | Every frame |
| `touch(other)` | Every frame while two objects touch |
| `draw()` | Every frame, after all updates |
| `end()` | Once, when it is removed or the scene ends |

## Scripts

If two objects do the same thing, or a class gets too long, write a script and add it:

```ghost
import { Object, Script } from "lumen:scene";

class Patrol extends Script {
    private start = 0;

    begin() { this.start = this.owner.x; }

    update(dt) {
        if (this.owner.x < this.start + 48) { this.owner.move(8 * dt, 0); }
    }
}

class Snail extends Object {
    begin() { this.add(new Patrol()); }
}
```

A scene takes scripts too, for the weather of one place. `game.add()` takes those that always run, such as a clock.

The example `18_scenes` is a small game made like this.
