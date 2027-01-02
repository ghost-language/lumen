# Lumen

A lightweight 2D game engine for [Ghost](https://github.com/ghost-language/ghost), and Lumen
Studio, an app to make games with it.

A game is made of scenes, entities and scripts, and each kind of thing has its folder. The
name is the link: put an object of the kind `Player` on the map of a scene, and it becomes
this class and looks like `sprites/player.sprite`.

```ghost
// entities/player.gs
import "lumen:keyboard";
import { Entity } from "lumen:scene";

export class Player extends Entity {
    speed = 120;

    update(dt) {
        if (keyboard.isDown("right", "d")) { this.move(this.speed * dt, 0); }
    }
}
```

Underneath are a game loop, a renderer, input, audio and file access in the manner of
[LÖVE](https://love2d.org). A small game can also be one `main.gs` with `update(dt)` and `draw()`.
See [Your first game](docs/guides/first-game.md) and [Scenes and entities](docs/guides/scenes.md).

## Lumen Studio

An editor for code, sprites, maps, sound effects, music, data and documents, with built-in documentation. It lists what the game is
made of, keeps the packs of art that you download, and finds what uses what. Press Play to run the game, and save a file to update it while
it runs.

```bash
cargo run -- examples/60_rpg
```

A game is a folder with a `main.gs` file. Lumen Studio doesn't add project files of its own. See
[docs/editor.md](docs/editor.md) for its features and keyboard shortcuts.

## Working with an AI

`lumen mcp` is an MCP server for Claude Code, Codex, VS Code and other AI apps. It looks things up in the documentation,
finds mistakes, plays the game and looks at it, and draws sprites. In the folder of your game:

```bash
claude mcp add lumen -- lumen mcp
```

See [docs/mcp.md](docs/mcp.md) for other apps and what it can do.

## Installation

Lumen is only built for Macs for now, with an Apple or an Intel processor. On other systems,
[build it from source](#building-lumen).

This installs Lumen Studio and the `lumen` command:

```bash
curl -fsSL https://github.com/ghost-language/lumen/raw/HEAD/install.sh | sh
```

The app is installed in Applications, and the command in `~/.lumen/bin`. The installer shows how to add that
folder to your `PATH`. Lumen Studio updates itself and the command. Without the app, run the installer again to update.

| | |
|---|---|
| `LUMEN_STUDIO=no` | Installs only the command |
| `LUMEN_VERSION=1.0.0` | Installs a specific version |
| `LUMEN_HOME=/opt/lumen` | Installs to another folder |
| `LUMEN_PRERELEASE=yes` | Installs the newest version, also if it is a beta |

Set them before `sh`: `curl … | LUMEN_STUDIO=no sh`. Betas also have a flag, `--prerelease`. Lumen 2 is made on the branch
`2.0`, and so is the installer that knows its betas:

```bash
curl -fsSL https://github.com/ghost-language/lumen/raw/2.0/install.sh | sh -s -- --prerelease
```

To uninstall, delete the folder and the app.

There is also a disk image on the [releases page](https://github.com/ghost-language/lumen/releases).
Lumen Studio isn't notarized by Apple yet, so macOS blocks a copy that you downloaded with a browser.
Open it once, then click *Open Anyway* in System Settings, under *Privacy & Security*. The installer
above doesn't need this step.

If you installed Lumen with Homebrew, remove that one first with
`brew uninstall --cask lumen`: the tap no longer gets new versions.

## Building Lumen

Lumen is written in Rust, and `rust-toolchain.toml` names the version it is built
with. Cargo fetches Ghost and Rune, at the commits that `Cargo.toml` names.

```bash
make build                  # builds target/release/lumen, which runs games
make run EXAMPLE=60_rpg     # builds and runs an example
make editor                 # builds and opens Lumen Studio
make check                  # formatting, lints, tests and every example
```

| Folder | |
| --- | --- |
| `crates/lumen` | the engine |
| `crates/lumen-cli` | the `lumen` command |
| `crates/lumen-tools` | what an AI can do with a game, and the MCP server |
| `crates/studio-chat` | what the chat in Lumen Studio says to language models |
| `crates/studio` | Lumen Studio |
| `crates/studio-core` | the parts of Lumen Studio that work without an interface |
| `docs`, `examples` | documentation and example games |

On Linux the build needs `libudev-dev` and `pkg-config`, for gamepads. To run, Lumen uses what a
desktop already has: Vulkan, Wayland or X11, and PulseAudio or ALSA. On X11 it also
needs `libxkbcommon-x11`, which Debian and Ubuntu call `libxkbcommon-x11-0`.

## Running a game

```bash
lumen main.gs         # run a specific file
lumen examples/60_rpg # run the main.gs inside a directory
lumen game.lumen      # run a packaged game
lumen                 # run the main.gs beside the binary, or in the
                      # working directory
lumen --watch mygame  # go on with files as you save them
```

Asset paths (`new Image(path)`, `new Font(path, size)`, `new Source(path)`,
`filesystem.readAsset`) resolve relative to the directory the entry file is in.

## Shipping a game

A game is a folder. To hand it to someone who does not have Lumen, build it.

```bash
lumen build mygame                      # a game that players just run
lumen build mygame --target windows     # the same for another system: mac, windows or linux
lumen package mygame                    # one file; players run `lumen mygame.lumen`
```

`-o` names the file. A game for Macs is an app that runs on both kinds of them, and is built on a Mac. The
`lumen` that comes with Lumen Studio builds for every system. Files and folders whose names start with a dot,
such as `.git`, are left out. In Lumen Studio use *Build Game…*, and *Open Package…* to edit the game in
a `.lumen` file.

A `.lumen` file is a zip of the game's sources and assets with `main.gs` at
the root. `build` appends that archive to a copy of the Lumen binary for that system, so the
result is one file with both the engine and the game in it. An app for the Mac has it in its
`Resources` instead.

On macOS a built binary is re-signed with an ad-hoc signature as the last step,
because appending anything to an executable invalidates its existing signature
and the system kills a binary whose signature does not match its contents. That
needs `codesign`, which arrives with the Xcode command line tools; shipping to
other people's machines wants a real identity and notarisation on top.

A packaged game is unpacked into a cache directory the first time it runs, and
run from there. That is deliberate rather than incidental: Ghost resolves
`import` and its own `file` module against the real filesystem, so serving Lumen's
loaders out of the zip while Ghost's imports still needed real paths would give
a game two disagreeing views of its own files. Unpacking costs a moment on first
launch and keeps every path in the system pointing at the same thing. Archives
are keyed by a hash of their contents, so a second launch reuses what is there
and a changed game never reads a stale mixture.

## Documentation

The same pages are built into Lumen Studio, where `F1` opens the page for the symbol at the cursor.

| Guide | |
| --- | --- |
| [Your first game](docs/guides/first-game.md) | Build a small game from an empty folder |
| [The game loop](docs/guides/game-loop.md) | The functions that Lumen calls in a game |
| [Cameras and large worlds](docs/guides/cameras.md) | Transforms, cameras and performance |
| [Pathfinding](docs/guides/pathfinding.md) | Characters that find their way around walls, water and each other |
| [Hot reload](docs/guides/changing.md) | What happens when you save a file while the game runs |
| [Make a real-time strategy game](docs/tutorials/rts.md) | A long tutorial in Lumen Studio: pictures, a map, sounds, a song, and a game with bases and armies |

| Module | Description |
| --- | --- |
| [`lumen:canvas`](docs/reference/modules/canvas.md) | Draws shapes and text, and sets colors, transforms and render targets. |
| [`lumen:color`](docs/reference/modules/color.md) | Creates colors, and has a set of named colors. |
| [`lumen:image`](docs/reference/modules/image.md) | Contains the classes for images and sprites. |
| [`lumen:font`](docs/reference/modules/font.md) | Contains the default font, and the class `Font` for loading others. |
| [`lumen:audio`](docs/reference/modules/audio.md) | Plays sounds and music, and controls the master volume. |
| [`lumen:keyboard`](docs/reference/modules/keyboard.md) | Reads the keyboard. |
| [`lumen:mouse`](docs/reference/modules/mouse.md) | Reads the position, buttons and wheel of the mouse. |
| [`lumen:joystick`](docs/reference/modules/joystick.md) | Reads gamepads. They are numbered from 1. A gamepad that isn't connected has no buttons pressed, so you don't need to check first. |
| [`lumen:map`](docs/reference/modules/map.md) | Contains the classes `Tilemap`, for maps from the map editor, and `PathGrid`, for pathfinding on a grid. |
| [`lumen:window`](docs/reference/modules/window.md) | Controls the window and the resolution of the game. |
| [`lumen:timer`](docs/reference/modules/timer.md) | Measures time. All values are in seconds. |
| [`lumen:filesystem`](docs/reference/modules/filesystem.md) | Reads and writes save files, and reads files from the game's folder. |
| [`lumen:system`](docs/reference/modules/system.md) | Information about the computer, the clipboard and the browser. |
| [`lumen:editor`](docs/reference/modules/editor.md) | Adds panels to Lumen Studio for tuning a game while it runs. |
| [`lumen:lumen`](docs/reference/modules/lumen.md) | Controls the engine. |

| Class | Description |
| --- | --- |
| [`Image`](docs/reference/classes/image.md) | An image, loaded from a PNG, JPEG, GIF or `.sprite` file. |
| [`Sprite`](docs/reference/classes/sprite.md) | An animated sprite from the sprite editor. |
| [`Spritesheet`](docs/reference/classes/spritesheet.md) | An image split into frames of the same size. Frames are numbered from 0, row by row. |
| [`Animation`](docs/reference/classes/animation.md) | An animation made of frames from a `Spritesheet`. |
| [`Tilemap`](docs/reference/classes/tilemap.md) | A map from the map editor, with its tiles, collisions and objects. |
| [`PathGrid`](docs/reference/classes/path-grid.md) | A grid for pathfinding, with solid cells and cells that cost more than others. |
| [`Font`](docs/reference/classes/font.md) | A font for drawing text, at a fixed size. |
| [`Color`](docs/reference/classes/color.md) | A color, such as those in `lumen:color`. Colors are immutable: methods such as `lerp()` return a new color. |
| [`Source`](docs/reference/classes/source.md) | A sound effect or a piece of music, loaded from a `.sound`, `.song`, WAV, OGG or MP3 file. |
| [`Quad`](docs/reference/classes/quad.md) | A rectangular part of an image, for use with `Image.drawQuad()`. |
| [`Target`](docs/reference/classes/target.md) | An off-screen image that you can draw to. |
| [`Shader`](docs/reference/classes/shader.md) | A GPU program that computes the color of each pixel, for effects such as lighting, water, outlines or hit flashes. |
| [`Particles`](docs/reference/classes/particles.md) | A particle system: many small shapes, images or sprites that move and fade, for effects such as fire, smoke, rain, sparks and explosions. |
| [`Panel`](docs/reference/classes/panel.md) | Adds controls to a panel in the editor. The function you pass to `editor.panel()` receives one. |

What the language itself has is in [Ghost's documentation](https://github.com/ghost-language/ghost/tree/HEAD/docs).

## When something goes wrong

A game runs in its own window, and often on a machine nobody started it from a
terminal on. So every failure is reported twice: once to the console, and once
into the window, where whoever is looking at the game will actually see it.

Both say what sort of failure it is, what happened, where, which values were
involved, what was in flight at the time, and what to do about it. In a terminal the
report is drawn the way `ghost` draws one. In a file or a pipe it is plain text:

```
argument error: `canvas.printf()` expects argument 3 to be a number, got a string
 --> main.gs:6:10
  |
6 |   canvas.printf(score, 10, "10", 100);
  |          ^^^^^^
  |
  = in drawScore(), called at main.gs:10:3
  = in draw()
```

In the window, the game holds still while you look around:

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/error-window-light.png">
  <img alt="The error window" src="docs/error-window.png" width="800">
</picture>

- **The sidebar** lists what went wrong, what caused it, and the calls that led
  there. Pick a call to see the code that made it.
- **The page** has the code, with what each value was tied to it, where a bad value
  came from, and a suggestion. Each block of code has a button that copies it.
- **The panel** has the values in full, and the report as text.

It follows the light or dark setting of your system. In a small window the sidebar
and the panel become drawers. Everything can be clicked, and has a key:

| Key | What it does |
| --- | --- |
| `esc` or `q` | close the game |
| `enter` or `space` | press what is selected, or else carry on, or start again if the game can't |
| `r` | start the game again, with every file read anew |
| `tab` | select the next button, or with `shift` the one before |
| `c` | copy the whole report to the clipboard |
| `b`, `i` | open or close the sidebar, or the panel |
| `t` | change between light and dark |
| arrows, `page up`, `page down`, `home`, `end` | scroll |

**Restart** is for when you have changed the game: it reads every file again, images and
sounds too, and starts from `load()` in the same window. Nothing of the old run is left.

Carrying on is offered for a failure inside `update()`, `draw()`, or an input
callback — one bad frame is worth watching past. It is not offered for a failure
in `load()` or in the game's source, because neither ever built the state every
later frame reads. A failure carried on past is not stopped for again: it is
counted in the console instead, so the same broken frame cannot bury everything
above it.

While the error window is up, no game code runs at all — not `update()`, not
`draw()`, and not the input callbacks, so the keys above always belong to the
error window even in a game that has bound them.

### What the kinds mean

The first two words say what sort of mistake it is before the sentence explains
it, and they are Ghost's own kinds, used the same way:

| Kind | What it means |
| --- | --- |
| `syntax error` | source that could not be read |
| `name error` | a reference to something that was never defined |
| `type error` | an operation applied to the wrong sort of value |
| `argument error` | a call whose arguments do not fit what it is calling |
| `index error` | a subscript outside what it indexes — a frame the sheet does not have, a pixel outside the image |
| `value error` | a value of the right type the operation cannot accept — a negative size, a mode that does not exist |
| `property error` | a member the value does not have |
| `system error` | the world outside the game refusing: a missing asset, a file that will not open |
| `internal error` | a bug in Lumen or Ghost, with a note asking for it to be reported |

Where Lumen is holding the answer, it offers it. A misspelled asset name is
answered with the file sitting next to it, and a misremembered mode, key, button,
or axis name with the nearest real one:

```
system error: `new Image()` can't load `playr.png`: there is no such file
 --> main.gs:5:12
  |
5 |   player = new Image("playr.png");
  |            ^^^
  |
  = in load()
  = help: did you mean `player.png`?
```

### Running without a window

With `LUMEN_HEADLESS=1` a game runs without a window, for CI, a build script, or
ssh. Lumen then draws everything itself, without a GPU, plays no sound, and has no
gamepads. `canvas.screenshot()` works as always. Nobody could dismiss an error
screen, so the first failure is written to the console and ends the run, which
exits non-zero. The numbers of `ghost:random` are the same in every such run, so that a
test can be repeated. In a window they are other ones each time.

`LUMEN_HEADLESS=gpu` is the same, but draws with the GPU, which shaders need.

Console reports are colored when the terminal can show it, and follow the usual
switches: `NO_COLOR`, `CLICOLOR=0`, `FORCE_COLOR`, `CLICOLOR_FORCE`.

## Examples

`make run EXAMPLE=<name>`, or `lumen examples/<name>`.

| Example | Shows |
| --- | --- |
| `01_draw` | shapes and colors |
| `02_input` | reading the keyboard |
| `03_modular` | splitting a game across files |
| `04_collision` | rectangle overlap |
| `05_translate` | moving the world under a camera |
| `06_spritesheets` | slicing an image into tiles |
| `07_animations` | frame animation |
| `08_tilemap` | drawing a grid of tiles |
| `09_sprites` | playing a sprite from the editor |
| `10_maps` | walking around on a map from the editor |
| `11_camera` | following a player |
| `12_mouse` | pointer position and buttons |
| `13_mouse_select` | click-and-drag selection |
| `14_shaders` | water and an outline, drawn by shaders |
| `15_particles` | fire, smoke, snow and sparks |
| `16_particle_files` | leaves, a campfire and fireworks from the particle editor |
| `17_pathfinding` | walking to where you click, around walls and others |
| `18_scenes` | a game of scenes, entities and scripts, in the folders that Lumen knows |
| `50_conway` | Conway's Game of Life, simulated on the GPU by a shader |
| `51_player_animations` | directional walk cycles |
| `52_tiled_maps` | loading a map exported from Tiled |
| `53_top_down` | a tiled world with a following camera |
| `60_rpg` | **a complete top-down RPG with turn-based battles** |
| `70_rts` | **a complete real-time strategy game**, made step by step in [its tutorial](docs/tutorials/rts.md) |

`60_rpg` is the one to read first if you are building something. It has a
map with per-layer collision, a smoothed camera with bounds and
screen shake, dt-driven walk animations, depth-sorted characters, NPCs and
typewriter dialogue, weighted random encounters, front-view turn-based battles
with spells and items, levelling, a party with equipment and a shared pack,
scrolling menus, saving and loading, sound, and gamepad support.

## What Lumen still needs

Lumen can now carry a real game from an empty folder to a file you hand someone.
`60_rpg` is the proof: a world, battles, menus, saving, sound, and a single-file
build, in Ghost and nothing else. What follows is an honest account of what is
still missing, roughly in the order it will bite.

**Text input polish.** The pieces are there — `keyboard.startTextInput()` and the
`textinput` callback — but every game that wants a name entry field has to build
caret movement, selection, and clipboard handling itself.

**Physics.** `Tilemap.move()` stops a box at the tiles of a map, slides it along walls
and follows slopes, and boxes that meet are a few lines of Ghost. That covers a top-down
RPG, a platformer and most puzzle games, and covers nothing that needs joints or stacking.

None of that stops a game shipping today. It is
the difference between an engine that works and one that gets out of your way.

## Differences from LÖVE

Lumen follows LÖVE's model but is not a port, and does not try to be.

- Drawing methods live on the objects being drawn (`sprite.draw(x, y)`) rather
  than on the graphics module (`love.graphics.draw(sprite, x, y)`), which is the
  shape the rest of Ghost's standard library already has.
- The graphics module is `canvas`; render targets are `Target` objects.
- Color channels are 0-255 and alpha is 0-1, where LÖVE uses 0-1 for both.
- The draw state resets every frame, where LÖVE carries color and line width
  across frames.
- Batching is automatic rather than an object a game builds. There is no
  `SpriteBatch` to fill: consecutive draws that share a texture are collected
  into one call as they are made, and off-screen sprites are dropped before they
  reach the GPU. [Cameras and large worlds](docs/guides/cameras.md#performance)
  says what keeps that working.
- Spritesheets and animations are engine objects. LÖVE leaves both to libraries
  like `anim8`; Lumen has no package ecosystem to leave them to, so
  `Spritesheet` and `Animation` ship with it as native classes.
- Particles are described by a map of options or a file from the particle editor, and
  Lumen moves them itself.
- Not implemented: physics (Box2D), meshes, threads, video, and touch. Simple
  axis-aligned collision is a few lines of Ghost, as `04_collision` shows.
