# lumen:editor

Panels in Lumen's editor, for changing a game while it runs.

```ghost
import "lumen:editor";

let speed = 120;
let isSafe = false;

editor.panel("Player", (panel) => {
    panel.slider("Speed", speed, 0, 400, (value) => { speed = value; });
    panel.toggle("Can't be hurt", isSafe, (value) => { isSafe = value; });
});
```

Play the game in the editor, and the panel is beside it. In a game that is played on its own nothing of this happens,
so it can stay in there.

### `panel(name: string, fill: function)`

Makes a panel, or gives the one of that name something else. `fill` gets a `Panel` and says what is on it. It is called about ten times a second while somebody looks, so it shows what is true at that time.

### `isOpen: boolean`

Whether the editor plays the game, for things that only you should see.
