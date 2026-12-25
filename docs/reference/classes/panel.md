# Panel

What the function of `editor.panel()` gets, to say what is on a panel.

```ghost
import "lumen:color";
import "lumen:editor";

let sky = color.hex("#87ceeb");
let weather = "sun";

editor.panel("World", (panel) => {
    panel.color("Sky", sky, (value) => { sky = value; });
    panel.choice("Weather", weather, ["sun", "rain", "snow"], (value) => { weather = value; });
    panel.show("Is it dry?", weather == "sun");
});
```

What it adds is there in that order. The last argument is called with the new value when somebody changes it.

### `slider(label: string, value: number, least: number, most: number, step?: number, change: function)`

A number between two others. Without a step it moves in what is right for that range.

### `number(label: string, value: number, change: function)`

Any number.

### `toggle(label: string, value: boolean, change: function)`

Yes or no.

### `text(label: string, value: string, change: function)`

Something to type.

### `choice(label: string, value: string, words: list, change: function)`

One of some words.

### `color(label: string, value: Color, change: function)`

A `Color`.

### `button(label: string, press: function)`

Something to do.

### `show(label: string, value)`

Something to read.

### `group(title: string)`

A title for what comes after it.
