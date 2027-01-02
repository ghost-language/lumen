# Data

What a game is made of besides pictures and sound, such as foes, items, levels and prices, is kept in `data` as CSV or
JSON. Lumen Studio shows such a file as a table.

Press + beside *Data* in the *Resources* panel to make one. A name without an ending makes a JSON file, and `foes.csv` a CSV file.

## Change a table

- Click a cell and type to replace it, or press Return to change what is in it. Return goes on to the next row and Tab to
  the next column. Escape leaves the cell as it was.
- Drag, or hold Shift, to select several cells. They are copied and pasted as in any spreadsheet, also to and from one. Delete
  empties them.
- **Add Row** (⌘Return) and **Add Column** in the toolbar put a new one behind the selected cell. **Delete** takes out the
  selected rows or the column. A right-click on a cell offers the same.
- **Column** in the toolbar is the name of the selected column. Every row gets its new name, but the code that reads it doesn't.
- Drag the line between two names to make a column wider.

Undo and Save are the same as in code. Only what you change is written, so spaces, lines and the order of everything else stay, and a
change is easy to see in git.

The buttons beside the tabs switch between the table and its *Source*, the text as it is in the file.

## Which files are tables

| File | As a table |
|---|---|
| `.csv`, `.tsv` | The first line has the names of the columns. A comma, semicolon or tab can separate the values. |
| A JSON list of maps | A row for each map, and a column for each key. |
| A JSON map of maps | A row for each map. The first column is its key, such as `"slime"` in `{ "slime": { "health": 3 } }`. |

Any other JSON opens as text, and so does a file that has a mistake in it.

In JSON, text stays text: `12` typed over a word is the text `"12"`. Anywhere else `12` is a number, and `true`, `false`, `null`, a list and a
map are what they are in JSON. An emptied cell that held no text takes its key out of the row.

## Use it in a game

`readAsset()` reads the file, and `ghost:csv` or `ghost:json` makes values of it:

```ghost
import "lumen:filesystem";
import "ghost:csv";
import "ghost:json";

const foes = csv.decode(filesystem.readAsset("data/foes.csv"));
const items = json.decode(filesystem.readAsset("data/items.json"));
```

Every value of a CSV file is a string, so use `toNumber()` where you count with it. A game that runs reads its data again if
you do so in [`reloaded()`](guides/changing.md).
