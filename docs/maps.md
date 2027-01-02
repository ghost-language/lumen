# Maps and tiles

A **map** has layers of tiles and objects. A **tileset** has the image with the tiles and everything about them:
collision, flags, auto tiles, animations, depth and values. Each is one file.

Press ⇧⌘M to create a map, and choose its tileset:

- **Blank** starts with an empty image, to draw your own tiles.
- **An image**, from the game or from *Import Image…*, is copied into the map. The original file isn't changed, and the
  map no longer needs it.
- **A `.tiles` file** of the game stays a file of its own, which several maps can use. All of them show your changes to it.

A tileset that isn't a file of its own is inside the map. To use it in other maps too, choose *Share Tileset with Other
Maps* in the menu of the map, which saves it as a `.tiles` file. *Copy Tileset into Map* is the way back.

A tileset remembers which image of the game it was copied from. When that image changes, for example because you
edited it in another app, the tileset says so when you open it, and *Update Image* copies it again.

*New Tileset…* in the command palette (⌘K) creates a `.tiles` file, blank or from an image. To use a map made with Tiled,
open it and click *Convert to Lumen Map*. The original file isn't changed. On Windows and Linux, use Ctrl instead of ⌘.

## Draw tiles

Open a tileset, or click *Edit Tileset* below the map. **Draw** and **Set Up** above the canvas switch between its image
and the properties of its tiles. *Draw* is the sprite editor, with layers and extra options for tiles:

- **Lock to Tile** (⇧I) keeps each stroke inside the tile where it started. This also applies to fills, symmetry,
  the magic wand and the Move tool. Turn it off to draw something larger than one tile.
- **Tiled Mode** (⇧T) wraps strokes around the edges of the tile, and the preview repeats it 3 × 3 to show the
  seams. The Move tool wraps as well.
- **Animated tiles** play in the preview.
- **Snap to Tiles** makes selections and moves snap to whole tiles.

Open maps show your changes before you save. To use another image, choose *Replace Tileset Image…* in the command palette.
What you set up stays with the tiles in the same places. To draw in another app, see
[Edit in another app](sprites.md#edit-in-another-app).

## Set up tiles

| Shortcut | | |
|---|---|---|
| 1 | Collision | Choose a shape and click tiles to add it. Drag the corners in the large view for a custom shape with up to 16 corners. *One way* makes a platform. |
| 2 | Flags | Labels that the game can check for, such as water or ladder. A tile can have several. |
| 3 | Auto Tiles | Terrain such as grass, water or a path that picks its own edges. Paint over it in the image and leave out its edges. |
| 4 | Animations | Drag over the frames of an animated tile. Click one to set its frame duration. |
| 5 | Depth | Drag over a whole object, such as a tree or a house. Characters in front of its base are drawn over it, and those behind it are hidden by it. Click one to set its base offset. |
| 6 | Values | Any other data, as names and values |

Right-click to remove any of these from a tile.

### Auto tiles

An auto tile picks its shape from the eight tiles around it, which gives 47 shapes. You don't have to draw all of them.

Click *New Auto Tiles*, then paint over the tiles in the image and leave out their edges. Each tile is divided into 3 × 3
cells: its center, sides and corners. A painted side or corner connects to the next tile, and one that isn't painted has
an edge. The center has to be painted for the tile to be used.

| Shortcut | Tool | |
|---|---|---|
| B | Brush | Paints one cell after the other. |
| E | Eraser | The right button erases with any tool. |
| U | Rectangle | Paints all cells between two corners. One drag is enough for a pond or an island. |
| G | Fill Tile | Paints whole tiles, for those without an edge. If there are several, they are used at random. |

What to paint in common images:

- **A 3 × 3 border**: drag with the Rectangle from the center of its first tile to the center of its last tile.
- **The four inner corners**: fill the tiles, then erase the corners where the image has an edge.
- **Rows and columns that are one tile wide**: drag from the center of one end to the center of the other.
- **RPG Maker auto tiles** (2 × 3): paint the lower 2 × 2 tiles from center to center. In the tile at the top right, paint
  everything except the four corners. Then generate the other shapes.

*Preview* shows the result while you paint.

- **Generate the Other 34** creates the missing shapes from the ones you drew and adds them to the bottom of the image,
  where you can touch them up. A border, its middle and the inner corners are enough, and *Shapes* says what is still to be
  painted. *Regenerate* updates them after you change the originals.
- **Test Area** is a small map for trying them out.
- **Thumbnail Tile** is the tile shown at the pointer and in the tile list.
- **Probability** sets how often a tile is used when several share a shape. A tile with 5 appears five times as often as
  one with 1.
- **Connects To** removes the edge between two terrains, such as a path and its bridge.

## Edit a map

| Shortcut | Tool | |
|---|---|---|
| B | Stamp | Draws the tiles or auto tile selected below the map. Hold Shift to draw a line. |
| E | Eraser | The right button erases with any tool. |
| I | Eyedropper | Drag over the map to pick up tiles. |
| G, L, U | Fill, line, rectangle | |
| M | Select | Hold Shift to add and Alt to subtract. Drag the selection to move it, or hold Alt to copy it. |
| O | Object | Drag to draw a box, or click to add a point. |
| H | Hand | Hold Space, or drag with the middle button, to pan with any tool. The tiles below the map [zoom and pan](files.md#zoom-and-pan) in the same way. |

X, Y and Z flip and rotate the brush, and R draws random tiles from it. ⌘' shows or hides the grid,
⇧S collision, and ⇧⌘J the tileset.

**Brushes**: click the bookmark above the map to save the current brush, such as a house. Saved brushes are to the
right of the tiles, and are stored in the map.

**Objects** are points, boxes or polygons with a name, a kind and values. Change the type with *Shape*. Drag the corners of a
polygon to move them, or the dot in the middle of a line to add one. Right-click a corner to delete it. Corners snap to
half tiles. Hold Alt to turn that off. *Add Link* points to another object, such as a switch to its gate, and is
updated when that object is renamed. An object can have a [class](#classes-for-objects) of your game: choose what to place below the map.
Right-click an object in the list or in the *Outline* to rename, duplicate or delete it.

**Layers** have an opacity, a tint and a parallax. Parallax sets how far a layer moves when the camera moves: 50% for
distant mountains, 130% for something in the foreground. The editor always shows layers without parallax.

*Collision* sets which tiles of a layer block movement: those marked in the tileset, all, or none. *Walkable* clears a
path over the layers below, such as a bridge over a river. Its tiles that are marked in the tileset still block, such
as the railing of the bridge.

## Classes for objects

An object can have a class, which says what it does in the game. Such a class is in the folder `objects` and extends `Object`:
a snail, for example, or a chest. It looks like the sprite with its name, and its public fields are what an object can set:

```ghost
// objects/snail.gs
import { Object } from "lumen:scene";

export class Snail extends Object {
    // How fast it is, in pixels a second.
    speed = 8;
    isAsleep = false;
    // Another object, such as the chest it guards.
    guards = null;

    // What is private isn't shown on a map.
    private way = 1;
}
```

Lumen Studio reads them from your code while you write it. There is nothing to register.

- Go to an object layer. Your classes are below the map: choose one and click on the map to place it. Or choose it above
  the map, beside *Object*.
- An object is drawn with the first frame of its class's sprite. It stands on its point, or in the middle of the lower side of its
  box. Without a sprite it is a point or a box.
- An object without a class is only a place with a name, such as `start`. The code finds it with `map.getObject("start")`.
- Each value has a field, which shows the value of the class until you enter another. Click the arrow beside it to go back to that.
  The comment above a value is its tooltip. A value that is `null` is a link to another object, unless its type says otherwise:
  `title: string? = null` is a text.
- The box beside *Kind* opens the class. *Other…* is for a kind that isn't a class.

A class has the sprite and the values of the class it extends. An abstract class can't be placed. A sprite with another name is
`static sprite = "animals/snail"`. Lists and maps aren't shown, as an object can't set them.

[Scenes and objects](guides/scenes.md) is about what they do in a game. `lumen check` finds objects with a kind or a
value that doesn't exist.

## In a game

```ghost
import { Tilemap } from "lumen:map";

let island = new Tilemap("resources/island.map");

function update(dt) {
    let moved = island.move(hero.x, hero.y, 10, 6, x * 60 * dt, y * 60 * dt);
    hero.x = moved.x;
    hero.y = moved.y;
    if (island.hasFlag("water", hero.x, hero.y, 10, 6)) { swim(); }
}

function draw() {
    island.drawSorted([{ y: hero.y + 6, draw: drawHero }]);
}
```

- `move` stops at collisions and slides along them, including slopes.
- `findPath` finds a way around collisions, for characters that walk by themselves (see the guide *Pathfinding*).
- `drawSorted` draws the map and your characters from back to front. `y` is the position of a character's feet, and *Depth*
  sets it for tiles. `drawBelow` and `drawAbove` draw only some layers.
- `getObjectsAt(x, y)` returns the objects at a position, and the `points` of an object are its corners, for
  `canvas.polygon()`. A link is the name of the other object, for `getObject()`.

In a game of scenes, Lumen makes an instance of the class that an object has as its kind, and its values are the fields of that
(see the guide *Scenes and objects*).

Save the map or its tileset while the game runs to update it there. See the reference for `Tilemap` for everything else, and
`examples/10_maps` for a small example.

## The file formats

A `.map`, a `.tiles` and a `.particles` are JSON, with everything they need inside. What other files would hold is under
`files`, at the end:

```json
{
  "version": 1,
  "image": "sheet.png",
  "source": { "file": "island.png", "checksum": "8c1f03de" },
  "tileWidth": 16,
  "tileHeight": 16,
  "solid": [5, 8, 42],
  "shapes": { "42": "5,4 11,4 11,16 5,16" },
  "oneWay": [9],
  "flags": [{ "name": "water", "color": "#2379ea", "tiles": [5, 8] }],
  "animations": [{ "tile": 5, "frames": [5, 6, 7, 6], "duration": 260 }],
  "autoTiles": [{ "name": "Path", "color": "#c79a62", "tiles": { "12": "e se s" } }],
  "depth": { "32": 16, "42": 0 },
  "values": { "46": { "says": "Welcome" } },
  "files": {
    "sheet.png": "iVBORw0KGgoAAAANSUhEUg…"
  }
}
```

That is a `.tiles`. An image is one line of base64, and a tileset with layers also has a `sprite.json` and its `cels`, as a
[`.sprite`](sprites.md#the-sprite-format) does. In a `.map`, the tilesets inside are under `files` too, as the same JSON.

A name in a file is looked for inside the file first, and then next to it. So a map can use the tileset inside it, one next
to it, or both, and tilesets from before Lumen 1.2 still work: those have no `files`, and the name of an image next to them.
When you save one in Lumen Studio, it takes the image in, and you can delete the other file if nothing else uses it.

Tiles count from 0, left to right and top to bottom. A solid tile without a shape blocks as a whole, and a shape is
a list of corners in pixels. An auto tile lists the sides and corners on which each tile connects. Its optional fields are
`probability`, `connectsTo`, `generated` (the tiles that Lumen Studio created) and `thumbnail`. `depth` is how many pixels the base of a tile is below its bottom edge, and can be negative. `margin` and
`spacing` are there if the image has space around or between its tiles.

`source` is the image of the game that was copied, with a CRC-32 of that file. It is there only for Lumen Studio.

In a `.map`, each layer has a `name`, a `type` of `tiles` or `objects`, `visible`, `locked` and `opacity`. A tile layer names its
`tileset`, has a `collision` of `tileset`, `all`, `none` or `walkable`, and has one string for each row, with a number for each tile and `.` for empty cells. An object layer
has a list of objects, with `points` relative to the object for a polygon. `tint` and `parallax` are left out when they have
their default values, and a link is `{ "object": "gate" }`. `brushes` has the saved brushes with their `tileset` and `rows`. Fields from newer
versions are kept when a file is saved.

### Work together with git

As these files are text, git can compare and merge them. If two people change different layers of a map, or one draws and
the other sets up collisions, both changes are usually kept. An image is a single line, so if two people draw on the same
image, git reports a conflict. Open the file as text, keep one of the two lines, and remove the markers. Lumen Studio
doesn't open a file with conflicts in it, and says why.
