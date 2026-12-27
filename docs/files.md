# Files and tabs

The *Files* panel shows the files in the game's folder. On Windows and Linux, use Ctrl instead of ⌘ and Alt
instead of ⌥.

## Create a file

Press ⌘N or click **+** above the list, then type a name:

- A name without an extension creates a Ghost file: `player` creates `player.gs`.
- A `/` creates folders: `enemies/slime` creates `slime.gs` in `enemies`.
- `hero.sprite`, `town.map` or `coin.sound` opens the dialog for that type.

Press Enter to create it or Esc to cancel. To create a file in a specific folder, right-click the folder.

## Navigate with the keyboard

Click a file or press ⇧⌘E to move the focus to the list.

| | macOS | Windows and Linux |
|---|---|---|
| Move the selection | ↑ ↓ | ↑ ↓ |
| Expand or collapse a folder | → ← | → ← |
| First or last item | Home, End | Home, End |
| Find an item by name | Start typing its name | Start typing its name |
| Preview, and stay in the list | Space | Space |
| Open | ⌘↓, or double-click | Enter, or double-click |

If a sound is open, Space plays it and the arrow keys → and ← seek.

## Select several files

⌘-click a file to add it to the selection. ⇧-click selects everything in between, and so does ⇧ with an
arrow key. ⌘A selects all, and Esc returns to one. The actions below then apply to all selected files.

## File actions

Right-click a file, a folder or the empty space below them:

| | macOS | Windows and Linux | |
|---|---|---|---|
| Open to the Side | | | Opens the file in a split |
| Cut, Copy, Paste | ⌘X ⌘C ⌘V | Ctrl X, Ctrl C, Ctrl V | Also to and from Finder or File Explorer |
| Copy Path | ⌥⌘C | Ctrl Alt C | The path on your computer |
| Copy Relative Path | ⌥⇧⌘C | Ctrl Alt Shift C | The path inside the game |
| Reveal in Finder | | | Shows it in its folder |
| Open in Default App | | | The same as double-clicking it there |
| Rename… | ↩ or F2 | F2 | Keeps the extension unless you type another |
| Duplicate | | | Copies it to the same folder and asks for a name |
| Move to Trash | ⌘⌫ | Delete | Asks first, unless you turn off *Confirm before deleting files* under *Settings → General* |

*Collapse All Folders* is in the menu above the list.

Drag files or folders onto another folder to move them. Drop files from elsewhere to copy them into the
game. Drop a folder with a `main.gs` on the window to open it.

A copy of a sprite exports an image of its own, named after the copy.

## References update automatically

When you rename or move a file, everything that refers to it is updated: imports, image and sound paths in
code, the tilesets of a map and the image of a tileset. This also works for whole folders and for files with
unsaved changes.

Paths that your code builds while it runs can't be updated. `main.gs` can't be moved, because the game
starts there.

## Tabs

Clicking a file opens it as a preview, with its name in italics, and leaves the focus in the list. The next
file you open replaces it. Double-click the file to keep it open and start typing.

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
