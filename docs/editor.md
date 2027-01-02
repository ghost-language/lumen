# Lumen Studio

The app for making games with Lumen, written in Rust with [Rune](https://github.com/anomalyco/rune). The
engine is built in, so there is nothing else to install.

Open a game's folder to edit its code, sprites, maps, sounds and music, run it, and change it while it
runs. [plan.md](plan.md) has the roadmap.

```bash
cargo run -- examples/60_rpg
```

A game is any folder with a `main.gs` in it. The first build takes a few minutes.

Without a folder, Lumen Studio starts with the welcome screen. Open one of the games you worked on, choose another
folder with *Open Game…*, or start one: *New Empty Game…* has an empty scene, and *New Game from Template…* a cat that you
move with the arrow keys. [Your first game](guides/first-game.md) goes on from there.

To go on where you left off instead, turn on *Settings → General → Reopen last game*. The welcome screen is over the
game then. Press Escape or click beside it to go on. *Show at startup* on it turns it off, and *Help → Welcome* shows it
again.

The name of the game is in the middle of the toolbar. Click it to make or open another one, and for the documentation and the settings.
The settings are a window of their own, so you can see what a change does. ⌘W or Escape closes it.

## Updates

On a Mac, Lumen Studio looks for a new version when it starts and every few hours. It downloads one in the background, and
installs it when you quit. Once it is ready, *Update* in the toolbar restarts the app right away and opens your game again.
The `lumen` command is updated too, if it came from the same installer.

*Check for Updates…* in the menu of the app looks at once. In *Settings → About* you can see how far an update is, and turn off
*Update automatically*: then Lumen Studio only looks when you ask. It asks GitHub for the last release, and sends nothing
about you or your games.

*Get beta versions* beside it also finds versions that aren't finished. It is on in a beta, so that you get the next one. If you
turn it off there, you get the release once it is out.

An update needs an app in a folder that you can change, such as Applications. In its disk image Lumen Studio can only
tell you that there is a new version.

## Keyboard shortcuts

On Windows and Linux, use Ctrl instead of ⌘, and Alt instead of ⌥.

| Shortcut | |
|---|---|
| ⌘R | Play or restart the game |
| ⇧F5 | Stop the game |
| ⌘K, or ⌘P | Go to file |
| ⇧⌘P | Command palette |
| ⇧⌘F | Find in files |
| ⌘T | New tab |
| ⌘N | New file |
| ⌘S | Save the file, or apply changes from the running game to its code |
| ⌥⌘S | Save all |
| ⇧⌘N | New sprite |
| ⇧⌘M | New map |
| ⌘O | Open a game |
| ⇧⌘B | Build the game |
| ⇧⌘E | Move the focus to the files |
| ⇧⌘R | Refresh files |
| ⌘, | Settings |
| ⌘W | Close the tab |
| ⇧⌘T | Reopen the closed tab |
| ⌃Tab and ⌃⇧Tab, or ⇧⌘] and ⇧⌘[ | Next or previous tab |
| ⌘1 to ⌘8, and ⌘9 | Go to that tab, or to the last tab |
| ⌘\, ⌥⌘\ | Split right or down |
| ⌥⌘→, ⌥⌘← | Next or previous split |
| ⌘B | Show or hide the left sidebar |
| ⌘I | Show or hide the right sidebar |
| ⇧⌘Y | Show or hide the bottom panel |
| ⌃` | Show or hide the [terminal](panels.md) |
| ⌥⌘P | Switch between a document or a table and its source |
| Space | Play or pause a sound |
| ← and → | Seek in a sound |
| ⌘+ and ⌘− | [Zoom](files.md#zoom-and-pan), or change the size of code |
| ⌘0 | Zoom to fit, or reset the size of code |
| ⌥⌘0 | Actual size |

Everything that can be clicked can be used with the keyboard too:

- **Tab and ⇧Tab** go to the next or previous control. Tools, colors, frames, layers and characters are one stop
  each. The arrow keys move within them.
- **Space** presses the control that has the focus. Enter is for the main button of a dialog.
- **The arrow keys** turn a knob or move a slider. Hold ⇧ for smaller steps in a knob, and for larger ones on the
  ruler of a song. Home and End go to its ends, and Delete resets a knob.
- **Escape** returns to the file.

In the size and color curves of particles, ← and → go from point to point, ↑ and ↓ change a size, ⇧← and ⇧→ move
the point, Enter adds one and Delete removes it.

## Running a game

A game runs in its own window and its own process, so a crash or an endless loop can't affect
Lumen Studio. The *Output* panel shows what the game prints and any errors. Click a file name in an error to go
to the line.

To run the game inside Lumen Studio instead, set *Open games in* to *Editor Tab* in *Settings → Games*. The game gets
the keyboard while its tab has focus, except for shortcuts such as ⌘R. Drag the tab to a side to see the
game next to its code, or out of the window to play in a window that belongs to Lumen Studio. Click *Stop* or
close the tab or window to stop the game.

## Changing a running game

Save a file, in any app, and the running game picks it up without restarting. If the file has an error,
the error appears in the output and the game keeps running the previous version.

The *Game* panel on the right lists the variables of the running game. Drag a number, type a new value or
flip a switch to change them. Click *Apply* to write the changes to your code. A game can also add its own
controls there:

```ghost
import "lumen:editor";

editor.panel("Player", (panel) => {
    panel.slider("Speed", player.speed, 0, 400, (value) => { player.speed = value; });
    panel.button("Restart", () => { player.restart(); });
});
```

The field below the output runs Ghost code in the game. Press ↑ and ↓ for previous entries.

## Building a game

*Build Game…* opens a window with a row for each platform. Choose the ones you want and a location, and press
**Build**. Each row shows how far it is, and then the size of the file and a button that shows it. The files include
everything in the game's folder except hidden files. **Stop** ends a build, and closing the window doesn't. The
previous build is kept until the new one is finished.

| Platform | What players get |
| --- | --- |
| macOS | An app that runs on Macs with Apple silicon and with Intel processors |
| Windows | An `.exe` for 64-bit Windows |
| Linux | A program for 64-bit Linux |
| Package | A `.lumen` file, for players who have Lumen. It is much smaller, and the same file works on every system |

Players don't need Lumen for the first three. The downloaded Lumen Studio can build for every platform,
except that apps for macOS can only be built on a Mac. On Linux, players may have to allow the file to run,
with `chmod +x`.

## Opening a package

*File → Open Package…* extracts the game in a `.lumen` file to a new folder and opens it, so that you can play
and edit it. You can also double-click the file on a Mac, or drag it onto the window. A package contains
the game's code and assets, and so does every other build. To keep them small, they don't contain the layers and reference
images of sprites and tilesets, so those open with a single layer.

## Sharing a game

Mac and Windows warn about apps from unknown developers. On a Mac, whoever downloads the game has to allow
it once, in System Settings under *Privacy & Security*.

## Editors

- **[Sprites](sprites.md)**: layers, frames, onion skin, palettes, brushes and named animations. Edit a PNG
  directly, or a `.sprite`, which keeps everything and exports a PNG.
- **[Maps](maps.md)**: tile and object layers, auto tiles, collision, flags and animated tiles.
  Load one with `new Tilemap("town.map")`.
- **[Sounds and music](sounds.md)**: a sound effect generator and an eight-track song editor. Play them
  with `new Source("coin.sound")`.
- **[Particles](particles.md)**: effects such as fire, smoke and explosions, with a live preview. Particles can be
  shapes, images or animated sprites. Load one with `new Particles("fire.particles")`.
- **[Fonts](fonts.md)**: a preview of any TrueType or OpenType font at every size, with all of its characters.
- **[Pixel fonts](pixel-fonts.md)**: draw your own font, one character at a time, with kerning and TrueType export. Load
  it with `new Font("hero.font")`.
- **[Data](data.md)**: CSV and JSON as a table, with cells to type in and to paste from a spreadsheet.
- **[Documents](documents.md)**: notes and plans in Markdown, written on the page as it looks.
- **[Code](code.md)**: completions, inline errors, go to definition, rename, multiple cursors and the
  shortcuts of VS Code.
- **[Chat](chat.md)**: a language model that knows your game, writes code and plays it. Use Claude Code, Claude, ChatGPT,
  Gemini, a model on your own computer, or any other.

[Files and tabs](files.md) and [Panels](panels.md) describe the rest of the window.

## Documentation

The documentation is built in and works offline: guides, the reference for Lumen and Ghost, and these
pages. Open it with the book icon below the files. Press F1 or, on a Mac, ⌘? to open it, and
⇧F1, or type `?` in the command palette, to search it. In code, F1 opens the page for the symbol at the cursor.

## Appearance

*Settings → Appearance* sets whether Lumen Studio is light, dark or follows the system, and which color theme
each of the two uses. *Color Theme…* in the *View* menu or the command palette previews a theme as you move
through the list. Press Enter to apply it or Escape to keep the current one.

| Dark | Light |
|---|---|
| Lumen Dark | Lumen Light |
| [Ayu](https://github.com/ayu-theme) Dark | Ayu Light |
| [Catppuccin](https://catppuccin.com) Mocha | Catppuccin Latte |
| [Dracula](https://draculatheme.com) | Alucard |
| [GitHub](https://github.com/primer/github-vscode-theme) Dark | GitHub Light |
| [Gruvbox](https://github.com/morhetz/gruvbox) Dark | Gruvbox Light |
| Monokai | [Night Owl](https://github.com/sdras/night-owl-vscode-theme) Light |
| [Nord](https://www.nordtheme.com) | Quiet Light |
| [One](https://github.com/atom/one-dark-syntax) Dark | One Light |
| [Rosé Pine](https://rosepinetheme.com) | Rosé Pine Dawn |
| [Solarized](https://ethanschoonover.com/solarized/) Dark | Solarized Light |
| [Tokyo Night](https://github.com/tokyo-night/tokyo-night-vscode-theme) | Tokyo Night Light |

Code uses the colors that the authors of each theme published. Some colors of the interface are adjusted so
that text stays readable. With *Increase Contrast* (or a contrast theme) turned on in your system, text and lines are stronger in
every theme, and so is code.

### Interface size

*Settings → Appearance → Interface size* makes everything in the window larger, up to 200%: text, buttons, pictures and
panels. Until you change it, it follows the text size that Windows or Linux is set to, and *Use System Size* goes back to
that. In a small window things only grow as far as there is room for them, so make the window larger if nothing happens.

### App icon

Choose another icon for Lumen Studio in *Settings → Appearance*: the sun of Lumen, or Wisp, Ghost's mascot. On a Mac it changes at once, in the Dock and in the
Finder, and stays when you quit. If the Dock goes back to the old one after you quit, take Lumen Studio out of it once and add it again. On Windows and Linux the icon
changes the next time you open the app, and only in its windows.

### Fonts

| Font | Where to change it |
|---|---|
| Interface | *Settings → Appearance* |
| Code | *Settings → Code Editor* |
| Game output | *Settings → Games* |
| Terminal | *Settings → Terminal* |

The included fonts are [Inter](https://rsms.me/inter/) and
[JetBrains Mono](https://www.jetbrains.com/lp/mono/), and the icons are from
[Lucide](https://lucide.dev). Their licenses are in `resources/`, at the top of the repository.

The picture of the welcome screen is by [CraftPix.net](https://opengameart.org/content/sunset-clouds-over-the-sea-pixel-background),
under OGA-BY 3.0.

An earlier version, written in Ghost, is in this repository's history up to `c8762f9`.
