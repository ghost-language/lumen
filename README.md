# Lumen

A lightweight 2D game engine for [Ghost](https://github.com/ghost-language/ghost).

Lumen gives Ghost a game loop, a renderer, input, audio, and file access, so a
whole game can be written in Ghost and nothing else. It takes its shape from
[LÖVE](https://love2d.org): the same game loop, the same transform stack, the
same drawing model.

```ghost
import "lumen:keyboard";
import { Image } from "lumen:image";

let player = new Image('resources/player.png');
let x = 100;

function update(dt) {
  if (keyboard.isDown('right', 'd')) {
    x += 120 * dt;
  }
}

function draw() {
  player.draw(x, 100);
}
```

## Installation

On macOS and Linux:

```bash
curl -fsSL https://github.com/ghost-language/lumen/raw/HEAD/install.sh | sh
```

This puts `lumen` in `~/.lumen/bin`, and says how to add that folder to your
`PATH`. Run it again to update. `LUMEN_VERSION` picks a version and `LUMEN_HOME`
another folder. To uninstall, delete the folder.

On Windows, download the archive for the
[latest release](https://github.com/ghost-language/lumen/releases/latest) and put
`lumen.exe` somewhere in your `PATH`.

If you installed Lumen with Homebrew, remove that one first with
`brew uninstall --cask lumen`: the tap no longer gets new versions.

There is nothing else to install on macOS and Windows. On Linux, Lumen uses what a
desktop already has: Vulkan, Wayland or X11, and PulseAudio or ALSA. On X11 it also
needs `libxkbcommon-x11`, which Debian and Ubuntu call `libxkbcommon-x11-0`.

## Building Lumen

Lumen is written in Rust, and `rust-toolchain.toml` names the version it is built
with. Ghost is expected beside it, in `../ghost`.

```bash
make build                  # builds target/release/lumen
make run EXAMPLE=60_rpg     # builds and runs an example
make check                  # formatting, lints, tests and every example
```

On Linux the build needs `libudev-dev` and `pkg-config`, for gamepads.

The Go version of Lumen, in `cmd/`, `engine/` and `modules/`, is still here to
compare with, and reads only programs from before Ghost 1.0. `make go` builds it,
which needs SDL2, SDL2_image, SDL2_ttf and SDL2_mixer.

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
lumen build mygame -o mygame            # a standalone executable; players just run it
lumen package mygame -o mygame.lumen    # one file; players run `lumen mygame.lumen`
```

A `.lumen` file is a zip of the game's sources and assets with `main.gs` at
the root. `build` appends that archive to a copy of the Lumen binary, so the
result is one file with both the engine and the game in it. `lumen fuse` is an
older name for the same command and still works.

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

The same pages are in Lumen's editor, where `F1` opens the one about whatever the caret is on.

| To begin with | |
| --- | --- |
| [Your first game](docs/guides/first-game.md) | from an empty folder to something that can be played |
| [The game loop](docs/guides/game-loop.md) | what Lumen calls, and when |
| [Cameras and large worlds](docs/guides/cameras.md) | moving, turning and scaling what is drawn, and what makes that fast |
| [Changing a game while it runs](docs/guides/changing.md) | what happens when a file is saved |
| [Make a real-time strategy game](docs/tutorials/rts.md) | a long tutorial: bases, harvesters, armies, and an opponent |

| Module | What it is for |
| --- | --- |
| [`lumen:canvas`](docs/reference/modules/canvas.md) | Everything a game draws, and how: shapes, text, colors, and where on the screen it goes. |
| [`lumen:color`](docs/reference/modules/color.md) | Colors: some that have a name, and ways to make any other. |
| [`lumen:image`](docs/reference/modules/image.md) | Pictures, and what is made of them. It has no functions, only classes. |
| [`lumen:font`](docs/reference/modules/font.md) | Fonts to write with. The class `Font` loads one from a file. |
| [`lumen:audio`](docs/reference/modules/audio.md) | Sounds and music, one by one and all together. |
| [`lumen:keyboard`](docs/reference/modules/keyboard.md) | Which keys are down. |
| [`lumen:mouse`](docs/reference/modules/mouse.md) | Where the mouse is, and its buttons and wheel. |
| [`lumen:joystick`](docs/reference/modules/joystick.md) | Gamepads. They are counted from 1, and one that isn't there has nothing pressed, so there is nothing to check first. |
| [`lumen:map`](docs/reference/modules/map.md) | Maps that the map editor made. It has no functions, only the class `Tilemap`. |
| [`lumen:window`](docs/reference/modules/window.md) | The window, and the space that a game draws in. |
| [`lumen:timer`](docs/reference/modules/timer.md) | The time, in seconds. |
| [`lumen:filesystem`](docs/reference/modules/filesystem.md) | What a game saves, in a folder that is all its own, and the files it comes with. |
| [`lumen:system`](docs/reference/modules/system.md) | The computer that the game runs on. |
| [`lumen:editor`](docs/reference/modules/editor.md) | Panels in Lumen's editor, for changing a game while it runs. |
| [`lumen:lumen`](docs/reference/modules/lumen.md) | The engine itself. |

| Class | What it is |
| --- | --- |
| [`Image`](docs/reference/classes/image.md) | A picture: a PNG, a JPEG, a GIF or a `.sprite`. |
| [`Sprite`](docs/reference/classes/sprite.md) | A character or a thing with animations, made in the sprite editor. |
| [`Spritesheet`](docs/reference/classes/spritesheet.md) | A picture that is cut into frames of the same size, which are counted from 0, row by row. |
| [`Animation`](docs/reference/classes/animation.md) | Some frames of a `Spritesheet`, one after the other. |
| [`Tilemap`](docs/reference/classes/tilemap.md) | A map from the map editor: its tiles, what is in the way, and the things on it. |
| [`Font`](docs/reference/classes/font.md) | What text is written with, in one size. |
| [`Color`](docs/reference/classes/color.md) | A color, as those in `lumen:color` are. It never changes: what makes another one of it answers that. |
| [`Source`](docs/reference/classes/source.md) | A sound or a piece of music, from a WAV, OGG or MP3 file. |
| [`Quad`](docs/reference/classes/quad.md) | A part of a picture, for `drawQuad()` of an `Image`. |
| [`Target`](docs/reference/classes/target.md) | A picture that a game draws itself, to use it as often as it likes. |
| [`Shader`](docs/reference/classes/shader.md) | A small program that decides the color of each pixel: for light, water, outlines, or a flash when somebody is hit. |
| [`Panel`](docs/reference/classes/panel.md) | What the function of `editor.panel()` gets, to say what is on a panel. |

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
exits non-zero.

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
| `50_conway` | Conway's Game of Life |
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

**Cross-compiling.** `lumen build` appends the game to a copy of the Lumen that is
running, so it builds for the machine it runs on. There is no way yet to build a
Windows executable from a Mac.

**Reloading fonts and shaders.** `lumen --watch` changes code, pictures, sprites, maps and
sounds in a game that runs. A font or a shader is read once: a game can make a new one in
`reloaded(files)`.

**Text input polish.** The pieces are there — `keyboard.startTextInput()` and the
`textinput` callback — but every game that wants a name entry field has to build
caret movement, selection, and clipboard handling itself.

**Particles.** They can be written in Ghost, and will be fine for most games.

**Physics.** Axis-aligned collision is a few lines of Ghost, which covers a
top-down RPG and most puzzle games, and covers nothing that needs slopes, joints,
or stacking.

None of that stops a game shipping today on the platform it was built on. It is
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
  reach the GPU. See **Drawing performance** below for what keeps that working.
- Spritesheets and animations are engine objects. LÖVE leaves both to libraries
  like `anim8`; Lumen has no package ecosystem to leave them to, so
  `Spritesheet` and `Animation` ship with it as native classes.
- Not implemented: particle systems, physics (Box2D), meshes, threads,
  video, and touch. Simple axis-aligned collision is a few lines of Ghost —
  `04_collision` and `60_rpg` both show it.
