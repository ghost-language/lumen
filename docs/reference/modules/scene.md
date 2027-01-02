# lumen:scene

What a game is made of: scenes, the entities in them, and scripts. Extend the classes `Scene`, `Entity` and `Script`, and Lumen makes, updates and draws them. [Scenes and entities](../../guides/scenes.md) explains how they work together.

```ghost
import { game } from "lumen:scene";

game.title = "My Game";
game.first = "harbor";
```

The class `Camera` is here as well. Each scene has one.

### `game: Game`

The game itself: where it begins, which scene is shown, and the scripts that run all the time.
