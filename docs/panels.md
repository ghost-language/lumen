# Panels

Panels sit to the left and right of the page and below it. You can move them, and the layout is the same
for every game. On Windows and Linux, use Ctrl instead of ⌘.

| Panel | |
|---|---|
| Files | The files of the game, with buttons to switch games and open the documentation and settings |
| Search | Results of Find in Files and Find All References |
| Outline | The symbols of a program, the headings of a page or the objects of a map. Click one to go to it. |
| Details | Information about the open file, and which files use it |
| Colors | The colors of an image. Click one to copy it. |
| Chat | A [chat](chat.md) with a language model that knows your game |
| Game | The variables of the running game, which you can change |
| Preview | A live preview of what you are working on |
| Output | What the game prints, and its errors |
| Problems | Problems in all files of the game |

Panels hide when they have nothing to show for the open file.

## Move a panel

Drag a panel by its tab. The blue area shows where it will go:

- **Between tabs**, or in the center of a group, adds it to that group.
- **At the top or bottom of a group** gives it its own space. In the bottom panel, use the left or right.
- **At the edge of the page** opens a closed sidebar.

Drag the space between two groups to resize them. Right-click a tab to move or hide a panel, or to show a
hidden one. *Reset Panel Layout* restores the default layout.

## Close a panel

Point at a tab and click its **×**, or middle-click the tab. To open the panel again, use *View → Panels*, the
command palette or the right-click menu of another tab. Closing the last panel on a side closes that side.

## Use a separate window

Drag a panel's tab out of the window to open the panel in a window of its own, for example on a second
display. You can also right-click the tab and choose *Move into New Window*, or use *View → Move into New
Window*.

Close the window to put the panel back where it was. Panels that have a window open in it again the next
time you start Lumen Studio.

| Shortcut | |
|---|---|
| ⌘B | Toggle Left Sidebar |
| ⌘I | Toggle Right Sidebar |
| ⌘J | Toggle Bottom Panel |
| ⌃⌘I | Chat (Ctrl+Alt+I on Windows and Linux) |

## The Preview panel

The preview depends on the open file:

- **A sprite** plays the current animation as you draw. Click *Pause* to stay on the current frame. F7
  toggles the preview.
- **A tileset image** shows the tile you are drawing, animated if the tile is, and repeated 3 × 3 when *Tiled
  Mode* is on.
- **A map** is shown as a whole. The frame marks the visible area. Click or drag to go somewhere else.
- **A tileset** shows the selected tile, or a test area for auto tiles.
- **Markdown** is shown as a formatted page next to its source.
- **Code** shows the image, sprite or map that is named closest to the cursor.

In the Files panel, the arrow keys preview each file as you reach it, without opening it. Click *Open* to
open the file. Sounds, songs, particles and fonts have no preview there.

Scroll to zoom and drag to pan. Click the zoom level to fit. The round button switches between a checkered, dark or
light background.
