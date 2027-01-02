# Resources, files and tabs

The *Resources* panel shows what the game is made of. On Windows and Linux, use Ctrl instead of ⌘ and Alt
instead of ⌥.

## Resources

Each kind has a group: *Scenes*, *Objects*, *Scripts*, *Sprites*, *Tilesets*, *Sounds*, *Music*, *Particles*, *Shaders*,
*Fonts*, *Data* and *Documents*. A group is a folder of the game with the same name, so you always know where something is.

- Point at a group and click the **+** at its end to create something in it, then type its name. Spaces and capitals are fine: `Iron Gate` becomes
  `iron-gate.gs` with the class `IronGate`.
- Create folders inside a group to put things in order. They change nothing in the game.
- Click the arrow before a resource to see what it uses. A scene shows its class and the objects on its map, an object its
  sprite and scripts.
- A scene can be a map, a class or both. They are one resource: renaming, duplicating or deleting it does so to both.
- Renaming a resource also renames its class, and changes every place that names it, in code and on maps.
- *Library* has the [packs](library.md) of art and sounds that you downloaded.
- *Other Files* at the end has what is in none of these folders.

[Scenes and objects](guides/scenes.md) explains how they work together.

If the game is in a Git repository, the end of a row shows what has changed since the last commit:

| | |
|---|---|
| **M** | Modified |
| **U** | Untracked: a new file that Git doesn't know yet |
| **!** | A conflict, which you have to resolve |
| A dot | Something inside has changed: in a folder, in a group, or in what a closed resource consists of or uses |

To see the folders as they are on disk, choose *View as Files* in the **⋯** menu. A game without a `scenes` or `objects`
folder, or with most of its files elsewhere, is always shown that way.

## Organize an older game

A game with folders of its own still runs as it is. To have it in Lumen's, choose *Organize Game…* in the **⋯** menu or in the
*File* menu. Lumen shows how many files go where before it moves them.

- Folders inside your folders stay: `resources/foes/bat.sprite` becomes `sprites/foes/bat.sprite`.
- Everything that names a file changes with it: imports, paths in code, comments, maps, data and documents. Paths that are put
  together, such as `` `resources/foes/${name}.sprite` ``, change as well if all that they can mean goes to the same folder.
- Lumen lists the paths that it can't change, and opens them afterwards.
- `README.md`, licenses, tests and tools stay where they are.
- A game made with 2.0.0-beta.1 has a folder `entities`, which becomes `objects`. In its code `Entity` becomes `Object`, and
  `scene.entities` becomes `scene.objects`.
- Other code isn't rewritten: an older map and its class don't become a scene by themselves. [Scenes and
  objects](guides/scenes.md) explains what those are.

⌘Z in the list takes all of it back at once.

## Create a file

In *View as Files*, press ⌘N or click **New File** above the list, then type a name:

- A name without an extension creates a Ghost file: `player` creates `player.gs`.
- A `/` creates folders: `enemies/slime` creates `slime.gs` in `enemies`.
- `hero.sprite`, `town.map` or `coin.sound` opens the dialog for that type.

Press Enter to create it or Escape to cancel. The buttons above the list are:

| | |
|---|---|
| New File | Creates a file in the selected folder, or next to the selected file. Only in *View as Files* |
| New Folder | Creates a folder there |
| ⋯ | *New Resource*, *View as Resources* or *View as Files*, *Collapse All Folders* and *Refresh Files* |

*New Resource* creates a sprite, tileset, map, sound, song, particles or font. To create something in another folder,
right-click that folder.

## Navigate with the keyboard

Click a file or press ⇧⌘E to move the focus to the list.

| | macOS | Windows and Linux |
|---|---|---|
| Go to a file and preview it | ↑ ↓ | ↑ ↓ |
| Expand or collapse a folder | → ← | → ← |
| First or last item | Home, End | Home, End |
| Find an item by name | Start typing its name | Start typing its name |
| Open | ⌘↓, or double-click | Enter, or double-click |

Space plays the selected sound. The arrow keys → and ← then seek.

## Undo file changes

Press ⌘Z (Ctrl Z) in the list of files to undo the last thing you did to a file: move, rename, create, duplicate, paste or
move to the Trash. ⇧⌘Z (Ctrl Shift Z) does it again. *More Actions* at the top of the list says what it is, as in
*Undo Rename*. Imports and paths that changed with a file change back too. You can undo up to 50 steps, until you open
another game or quit.

## Select several files

⌘-click a file to add it to the selection. ⇧-click selects everything in between, and so does ⇧ with an
arrow key. ⌘A selects all, and Escape returns to one. The actions below then apply to all selected files.

## File actions

Right-click a file or a folder:

| | macOS | Windows and Linux | |
|---|---|---|---|
| Open to the Side | ⌃↩ | Ctrl Enter | Opens the file in a split |
| Open in Default App | | | The same as double-clicking it in Finder or File Explorer |
| Reveal in Finder | ⌥⌘R | Alt Shift R | Shows it in its folder |
| Add to Chat | | | Attaches the file to your next message |
| Cut, Copy | ⌘X ⌘C | Ctrl X, Ctrl C | Also to Finder or File Explorer |
| Copy Path | ⌥⌘C | Ctrl Alt C | The path on your computer |
| Copy Relative Path | ⌥⇧⌘C | Ctrl Alt Shift C | The path inside the game |
| Rename | ↩ or F2 | F2 | Keeps the extension unless you type another |
| Duplicate | | | Copies it to the same folder and asks for a name |
| Move to Trash | ⌘⌫ | Delete | You can undo it |

A folder also has:

| | macOS | Windows and Linux | |
|---|---|---|---|
| New File, New Folder, New Resource | | | Creates something in that folder |
| Find in Folder… | ⌥⇧F | Alt Shift F | [Searches](code.md#find-in-files) only the files in it |
| Paste | ⌘V | Ctrl V | Also from Finder or File Explorer |

Right-click the empty space below the list for the game's own folder.

Drag files or folders onto another folder to move them. Hold ⌥ (Alt) to copy them instead. Drag them out of the window to
copy them to Finder or another app. Drop files from elsewhere to copy them into the
game. Drop a folder with a `main.gs` on the window to open it.

If a sprite exports a PNG, its copy exports one of its own, named after the copy.

## References update automatically

When you rename or move a file, everything that refers to it is updated: imports, image and sound paths in
code, and in maps, tilesets, particles, `.json` files and Markdown. This also works for whole folders and for files with
unsaved changes.

A path that your code puts together, such as `` `sprites/${name}.png` ``, is updated if all files that it can mean go to
the same folder. `main.gs` can't be moved, because the game starts there.

## Tabs

Clicking a file, or going to it with the arrow keys, opens it as a preview with its name in italics. The focus
stays in the list, and the next file you open replaces it. Double-click the file to keep it open and start
typing.

| Shortcut | |
|---|---|
| ⌘T | New tab, to search for or create something |
| ⌘W | Close Tab |
| ⇧⌘T | Reopen Closed Tab |
| ⌃Tab and ⌃⇧Tab, or ⇧⌘] and ⇧⌘[ | Next or Previous Tab |
| ⌘1 to ⌘8, and ⌘9 | Go to that tab, or to the last tab |
| ⌘P, or ⌘K | Go to File |
| ⇧⌘P | Command Palette |
| ⌘S, and ⌥⌘S | Save, and Save All |

Drag a tab to move it, and right-click it for more. To close one, point at it and click its **×**, or middle-click
it. A dot in place of the × means that the file has unsaved changes. Your tabs are restored the next time you open
the game.

## Splits

See files side by side, such as code and its documentation, or a map and the code that loads it. Drag
a tab or a file over the page. The blue area shows where it will go: near an edge creates a new split,
and the center adds it to the tabs there.

| Shortcut | |
| --- | --- |
| ⌘\ | Split Right |
| ⌥⌘\ | Split Down |
| ⌥⌘→ and ⌥⌘← | Next or Previous Split |

Files open in the split you used last. Drag the divider to resize. A split closes with its last tab, and
*Join All Splits* in the *View* menu merges them. A map next to a sprite updates as you draw.

## Zoom and pan

Images, sprites, maps, tilesets, particles, songs and the preview all use the same controls:

| | Zoom | Pan |
|---|---|---|
| **Trackpad** | Pinch, or hold ⌘ and scroll | Scroll with two fingers |
| **Mouse** | Scroll | Drag with the middle button, or hold ⇧ and scroll to go sideways |
| **Keyboard** | ⌘+, ⌘−, ⌘0 to fit, ⌥⌘0 for the actual size | Hold Space and drag, or press the arrow keys |

Pinching and scrolling zoom at the pointer. The shortcuts apply to what the pointer is over, such as the preview or the
tiles below a map, and otherwise to the open file. The buttons beside the zoom level do the same.

Some keys have another use in some editors. Space plays songs and particles, and the arrow keys move selected pixels, objects
and notes. In an image, +, −, 0 and 1 also work without ⌘.
