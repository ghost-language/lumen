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

## Game loop

Lumen calls `load()` once, then `update(dt)` and `draw()` every frame until the
game quits.

### `load()`

Runs once, before the first frame. Load assets and build initial state here. If
`load()` raises an error Lumen reports it and exits, rather than running a game
whose state was never finished.

### `update(dt)`

`dt` is how many seconds the previous frame took. **Scale anything that moves by
it.** A speed written as pixels-per-frame changes with the frame rate; a speed
written as pixels-per-second does not.

```ghost
function update(dt) {
  x += 90 * dt;   // 90 pixels per second, on any machine
}
```

`dt` is capped at 0.25s, so a frame that stalls cannot teleport everything
through a wall. A game that ignores the argument still works — Ghost drops
arguments a function does not declare.

### `draw()`

Renders one frame. The draw state — transform, color, line width, blend mode,
scissor — is reset to its defaults before `draw()` runs, so each frame is
self-contained. The current font is the exception: it is a choice a game makes
once and keeps.

### Event callbacks

Every callback below is optional; define the ones a game needs.

| Callback | When |
| --- | --- |
| `keypressed(key, isRepeat)` | a key goes down |
| `keyreleased(key)` | a key comes up |
| `textinput(text)` | text is typed, between `keyboard.startTextInput()` and `stopTextInput()` |
| `mousepressed(x, y, button, clicks)` | a mouse button goes down |
| `mousereleased(x, y, button)` | a mouse button comes up |
| `mousemoved(x, y, dx, dy)` | the pointer moves |
| `wheelmoved(x, y)` | the wheel turns |
| `resize(width, height)` | the window is resized |
| `focus(hasFocus)` | the window gains or loses focus |
| `joystickadded(count)` / `joystickremoved(count)` | a controller is plugged in or unplugged |
| `quit()` | the window is closed; return `true` to cancel |
| `reloaded(files)` | files were saved while the game runs, and it uses them now ([below](#changing-a-game-while-it-runs)) |

Use `keypressed` rather than `keyboard.isDown` for menus and dialogue: it fires
once per physical press, where `isDown` is true on every frame the key is held.

## Changing a game while it runs

```bash
lumen --watch mygame
```

Save a file, and the game that runs has it, with the player where they were. A game that
Lumen's editor plays does this too.

**What you changed runs again, and everything else keeps what it has.**

```ghost
let score = 0;
const GRAVITY = 900;

class Player {
  speed = 100;
  jump() { ... }
}
```

| You change | What happens |
| --- | --- |
| a function or a method | it does the new thing from the next frame on, for every instance |
| `const GRAVITY = 900` to `700` | gravity is 700, and so is every `const` worked out from it |
| `speed = 100` to `150` | every `Player` that is there has a speed of 150 |
| anything else in the file | `score` stays what it was |
| a picture or a sound | everything that uses it has the new one |
| any other file | `reloaded(files)` is called, so that the game can read it again |

`reloaded(files)` is called each time, with the paths of what was saved. It is the place to
read a map again, or to make something new out of a value that was changed:

```ghost
function reloaded(files) {
  if (files.contains("maps/town.json")) { loadMap("maps/town.json"); }
}
```

A file with a mistake is reported in the console and the game goes on without it. If the
error window is up, saving a file that puts it right carries on. A game that never got
through `load()` starts again.

Calls and loops that stand outside of any function are not run again: they set the game up,
and doing that twice would be wrong. The console says which new ones wait for the next start.
A function that was made inside another one, and that something keeps, does the old thing
until it is made again.

## Coordinates and transforms

The origin is the top-left of the window, x to the right and y down. Every
coordinate passed to the canvas goes through the transform on top of the
transform stack, which is how cameras and zoom work.

```ghost
function draw() {
  canvas.push();                 // save the current transform
  canvas.scale(3);               // 16px tiles drawn at 48px
  canvas.translate(-camera.x, -camera.y);

  map.draw();                    // world coordinates
  player.draw();

  canvas.pop();                  // back to screen coordinates

  canvas.print('Score', 20, 20); // unaffected by the camera
}
```

Transforms **compose**: `canvas.scale(2)` after `canvas.scale(3)` gives 6x, it
does not replace the 3x. `canvas.push('all')` also saves the color, line width,
point size, blend mode, and scissor, and `canvas.pop()` restores them.

`canvas.toWorld(x, y)` and `mouse.getWorldPosition()` map a screen position back
through the current transform, which is how a game finds what the player clicked
on while a camera is active.

`canvas.getVisible()` goes the other way and reports `[x, y, width, height]`:
the region of the current coordinate space that is on screen. A game with a
world larger than the window uses it to loop over only the part of the world the
player can see, without having to redo the camera's arithmetic itself.

```ghost
let visible = canvas.getVisible();

let left = math.max(0, math.floor(visible[0] / tileSize));
let right = math.min(map.width - 1, math.ceil((visible[0] + visible[2]) / tileSize));
```

## Drawing performance

Sprites are not handed to the GPU one at a time. Consecutive draws that share a
texture, blend mode, shader, and scissor box are collected into a single call, and any
sprite whose transformed corners fall entirely off screen is dropped before it
gets that far. A tilemap drawing a few thousand tiles from one tileset costs one
call, not a few thousand.

Two things are worth knowing, because both are visible from Ghost:

**A primitive between two sprites ends the batch.** Batching only ever merges
draws with the ones immediately before them, because reordering them would put
sprites through each other. Drawing a rectangle between every two sprites is
therefore correct but slow. Drawing the sprites together and the primitives
together is the same picture for a fraction of the calls.

**Changing texture ends it too**, but less often than it seems. Lumen packs small
images into one large texture, so sprites from several files usually still draw
together. Large images, and images with `setFilter('linear')`, have a texture of
their own.

Neither is something a game has to manage, and neither changes what is drawn —
they are the two things that decide whether a frame is one call or a thousand.

As a measure, moving and drawing 10,000 sprites from Ghost takes about 2 ms of each
frame on one core of a server, out of the 16 ms that 60 frames a second allow.

Loading the same file twice hands back the same image rather than uploading a
second copy of it, and `clip()` reuses the view it made for a region last time,
so a spritesheet costs one texture and a fixed set of views however many times a
frame reaches for them.

## Colors

**Red, green, and blue run 0-255. Alpha runs 0-1.** The two ranges are
deliberately different: a single range that accepts both and guesses from the
value cannot tell `1` (nearly transparent) from `1.0` (fully opaque), and gets
it silently wrong either way.

```ghost
color.rgb(255, 128, 0);          // opaque orange
color.rgb(255, 128, 0, 0.5);     // the same orange at half opacity
color.hex('#ff8800');            // #rgb, #rgba, #rrggbb, and #rrggbbaa
color.hsl(30, 1, 0.5);           // hue in degrees, saturation and lightness 0-1
color.white.withAlpha(0.25);
```

The current color tints everything drawn, images and text included. Set it back
to `color.white` before drawing sprites you do not want tinted.

## Modules and imports

Ghost's standard library is import-only — `console` and `type` are the only
names reachable without one — and Lumen's own modules follow the same rule,
registered under their own `lumen:` scheme rather than borrowed from Ghost's
`ghost:`. A game imports whatever it uses, from whichever scheme it lives
under:

```ghost
import "ghost:math";                   // Ghost's own standard library
import "lumen:canvas";                 // the whole module, bound to `canvas`
import "lumen:canvas" as gfx;          // aliased
import { setColor, print } from "lumen:canvas";  // named imports
```

A class a module exports — `Image`, `Sprite`, `Spritesheet`, `Animation`, `Source`,
`Font`, `Target`, `Quad`, `Shader`, `Tilemap` — is pulled in the same way and `new`-ed exactly like
a Ghost-defined class:

```ghost
import { Image } from "lumen:image";

let sprite = new Image('resources/player.png');
```

Needing both the module and one of its classes doesn't take two lines — the
two forms combine, JS-style, with the module name first and the named list
braced after it:

```ghost
import audio, { Source } from "lumen:audio";

audio.setVolume(0.5);
let hit = new Source('resources/hit.wav');
```

The reference below names, for each module, which scheme it lives under —
`lumen:name` for everything in this section, `ghost:name` for Ghost's own
`math`, `random`, `json`, and the rest — and which classes it exports, if any.

### `canvas`

Drawing, the drawing state, and the transform stack.

**Shapes** — `rectangle(x, y, w, h)`, `filledRectangle(...)`,
`circle(x, y, r, [segments])`, `filledCircle(...)`,
`ellipse(x, y, rx, ry, [segments])`, `filledEllipse(...)`,
`arc(x, y, r, startAngle, endAngle, [segments])`, `filledArc(...)`,
`polygon(x1, y1, x2, y2, x3, y3, ...)` (or one list of coordinates),
`filledPolygon(...)`, `line(x1, y1, x2, y2, ...)` (any number of points),
`point(x, y, ...)`.

**State** — `clear([color])`, `setColor(color)` or `setColor(r, g, b, [a])`,
`getColor()`, `setBackgroundColor(color)`, `setLineWidth(n)`, `getLineWidth()`,
`setPointSize(n)`, `setBlendMode('alpha'|'add'|'multiply'|'none')`,
`setScissor(x, y, w, h)`, `clearScissor()`.

**Text** — `print(text, x, y, [rotation, sx, sy, ox, oy])`,
`printf(text, x, y, limit, ['left'|'center'|'right'], [rotation, sx, sy, ox, oy])`,
`setFont(font)`, `getFont()`, `resetFont()`.

**Transforms** — `push(['all'])`, `pop()`, `origin()`, `translate(x, y)`,
`rotate(radians)`, `scale(x, [y])`, `shear(x, y)`, `toScreen(x, y)`,
`toWorld(x, y)`, `getVisible()`.

**Targets** — `setTarget([target])`, `screenshot(filename)`. Setting a target
resets the transform, because a target is its own screen: (0, 0) is its own
corner, not the window's. Clearing it restores the transform the window draws
with. `new Target(w, h)` and `new Quad(x, y, w, h)` — see **Target** and
**Quad** below — are exported classes, imported with
`import { Target, Quad } from "lumen:canvas"`.

**Shaders** — `setShader([shader])`; see **Shader** below.

**Properties** — `canvas.width`, `canvas.height` (of the render target when one
is set, of the window otherwise).

### `color`

`rgb(r, g, b, [a])`, `rgba(...)`, `hex(string)`, `hsl(h, s, l, [a])`.

Named colors: `black`, `white`, `transparent`, `red`, `green`, `blue`, `yellow`,
`orange`, `purple`, `cyan`, `magenta`, `brown`, `gray`, `lightGray`, `darkGray`.

### `editor`

Panels in Lumen's editor, for changing values while the game runs. Without the editor they
do nothing, so they can stay in a game that you give to others.

```ghost
import "lumen:editor";

editor.panel("Player", (panel) => {
  panel.slider("Speed", player.speed, 0, 400, (value) => { player.speed = value; });
  panel.toggle("Can't be hurt", player.isSafe, (value) => { player.isSafe = value; });
  panel.button("Back to the start", () => { player.restart(); });
});
```

The function is called about ten times a second while somebody looks at the panel, so it
shows what the game has at that time. It should only say what is in the panel, and leave
changes to the functions that it hands over.

- `editor.panel(name, fill)` makes a panel, or gives the one of that name another function
- `editor.isOpen` is whether the editor plays the game

| On the panel | What it is |
| --- | --- |
| `slider(label, value, least, most, change)` | a number between two others; a step can go before `change` |
| `number(label, value, change)` | any number |
| `toggle(label, value, change)` | yes or no |
| `text(label, value, change)` | something to type |
| `choice(label, value, words, change)` | one of a list of strings |
| `color(label, value, change)` | a `Color` |
| `button(label, press)` | something to do |
| `show(label, value)` | something to read |
| `group(title)` | a title for what comes after it |

### `image`

No free functions of its own — it exists to hold the classes below.
`import { Image, Sprite, Spritesheet, Animation } from "lumen:image"`.

`new Image(path)` hands back the image already in memory when a path has been
loaded before, so loading the same sheet from two places costs one texture.
`new Spritesheet(path, frameSize)` or `new Spritesheet(path, frameWidth,
frameHeight)`, and `new Animation(sheet, frames, secondsPerFrame,
['loop'|'once'|'pingpong'])` — see **Image**, **Spritesheet**, and
**Animation** below.

### `font`

`system(size)` for the built-in font at a size, `system()` for the current
default. `new Font(path, size)` or `new Font(size)` for the built-in font —
see **Font** below; `import { Font } from "lumen:font"`.

### `audio`

`play(source)`, `stop([source])`, `pause()`, `resume()`, `setVolume(0-1)`,
`getVolume()`. `new Source(path, ['static'|'stream'])` — see **Source**
below; `import { Source } from "lumen:audio"`.

`'static'` decodes the whole sound up front and can overlap with itself — use it
for effects. `'stream'` decodes while playing — use it for music. WAV, OGG, and
MP3 are supported.

### `keyboard`

`isDown(key, ...)`, `isUp(key, ...)`, `wasPressed(key, ...)`,
`wasReleased(key, ...)`, `startTextInput()`, `stopTextInput()`,
`isTextInputActive()`.

Each takes any number of key names and is true if any of them matches, so one
action can be bound to several keys: `keyboard.isDown('left', 'a')`. Names are
SDL's key names and are matched case-insensitively (`'left'`, `'space'`,
`'escape'`, `'return'`, `'f1'`, `'a'`). An unrecognised name is an error rather
than a silent false.

### `map`

No free functions of its own. `new Tilemap(path)` loads a map that was made in
Lumen's editor — see **Tilemap** below.

### `mouse`

`showCursor()`, `hideCursor()`, `isVisible()`, `isButtonDown(button)`,
`isButtonUp(button)`, `wasButtonPressed(button)`, `wasButtonReleased(button)`,
`getPosition()`, `setPosition(x, y)`, `getWorldPosition()`,
`setRelativeMode(bool)`, `setGrabbed(bool)`.

Buttons are `'left'`, `'middle'`, `'right'`, `'x1'`, `'x2'`.

**Properties** — `mouse.x`, `mouse.y`, `mouse.wheel`, `mouse.wheelX`.

### `joystick`

`isDown(index, button)`, `isUp(...)`, `wasPressed(...)`, `wasReleased(...)`,
`getAxis(index, axis, [deadZone])`, `getName(index)`, `isConnected(index)`,
`vibrate(index, strength, [strength2], [seconds])`.

**Property** — `joystick.count`.

Controllers are numbered from 1. Buttons use SDL's game-controller names: `'a'`,
`'b'`, `'x'`, `'y'`, `'start'`, `'back'`, `'guide'`, `'leftshoulder'`,
`'rightshoulder'`, `'leftstick'`, `'rightstick'`, `'dpup'`, `'dpdown'`,
`'dpleft'`, `'dpright'`. Axes are `'leftx'`, `'lefty'`, `'rightx'`, `'righty'`,
`'triggerleft'`, `'triggerright'`; sticks report -1 to 1 and triggers 0 to 1,
with a 0.15 dead zone by default. Checking a controller that is not plugged in
reads as "not pressed" rather than raising.

### `timer`

`getDelta()`, `getFps()`, `getTime()`, `sleep(seconds)`.

**Properties** — `timer.delta`, `timer.averageDelta`, `timer.fps`, `timer.time`
(seconds since the game started), `timer.frame`.

### `window`

`setTitle(title)`, `setMode(w, h, [fullscreen])`, `setSize(w, h)`,
`setLogicalSize(w, h)`, `clearLogicalSize()`, `getLogicalSize()`,
`setPixelPerfect(bool)`, `setFullscreen(bool)`, `toggleFullscreen()`,
`setResizable(bool)`, `setBorderless(bool)`, `setVsync(bool)`, `setIcon(image)`,
`setPosition(x, y)`, `center()`, `maximize()`, `minimize()`, `restore()`,
`getDesktopDimensions()`, `getDimensions()`.

**Properties** — `window.width`, `window.height`, `window.scale`, `window.title`,
`window.fps`, `window.fullscreen`, `window.focused`.

#### A fixed canvas

By default a game draws in window pixels, so a bigger window shows more of the
world at the same size and leaves the interface stranded in the corner it was
placed in. That is the right answer for an application and the wrong one for a
game, where the layout of the screen is part of the design.

```ghost
window.setLogicalSize(320, 180);   // the game now draws in a 320x180 space
window.setPixelPerfect(true);      // ...scaled by whole numbers only
```

With a logical size set, Lumen scales that space to fill as much of the window
as it can, keeps its proportions, centres it, and paints black bars around what
is left. Going fullscreen makes the game bigger rather than wider.
`window.width` and `window.height` report the logical size — the space the game
actually draws in — and mouse positions and `mousepressed` arrive in the same
coordinates, so nothing in a game has to know that scaling is happening.
`window.getDimensions()` still reports the real window, and `window.scale` is
how many screen pixels one game pixel currently covers.

`setPixelPerfect(true)` rounds that scale down to a whole number, which is what
keeps pixel art from developing uneven edges; it costs more of the screen to the
bars, and is worth it for a small canvas and not for a large one. Scaling *down*
stays fractional either way, since a window smaller than the game still has to
show all of it.

### `filesystem`

Saved games belong in the player's own data directory, not next to the program:
a game installed read-only cannot write to its own folder. Ghost's built-in
`file` module reads and writes next to the source, which is right for assets
and wrong for saves, so Lumen adds this.

Saves land in `~/.local/share/lumen/<identity>` on Linux (honouring
`XDG_DATA_HOME`), `~/Library/Application Support/lumen/<identity>` on macOS, and
`%AppData%\lumen\<identity>` on Windows.

`setIdentity(name)` (call once in `load()`), `getSaveDirectory()`,
`write(name, contents)`, `append(name, contents)`, `read(name)`, `exists(name)`,
`remove(name)`, `createDirectory(name)`, `getDirectoryItems([name])`,
`readAsset(path)`.

`read()` returns `null` when the file does not exist, so "no save yet" is an
ordinary case rather than an error. Save paths cannot escape the save directory.

`readAsset(path)` is the read-only counterpart, resolved against the game's own
directory — use it for maps, dialogue, and other shipped data.

### `system`

`getClipboardText()`, `setClipboardText(text)`, `openUrl(url)` (http and https
only), `getPowerInfo()`.

**Properties** — `system.os`, `system.processorCount`.

### `lumen`

`quit()`, `setTargetFps(n)` (0 for uncapped), `getTargetFps()`.

**Property** — `lumen.version`.

### `math`

`import "ghost:math"` — this is Ghost's own module, not one of Lumen's. Among much
else it has `floor`, `ceil`, `round`, `sqrt`, `sin`, `cos`, `atan2`, `clamp`,
`lerp` and `distance`. Random numbers are in `ghost:random`.

## Objects

Ghost cannot expose properties on objects a host program defines, only methods,
so these are all method calls.

`Image`, `Sprite`, `Spritesheet`, `Animation`, `Source`, `Font`, `Target`, `Quad`,
`Shader`, and `Tilemap` are native classes: built and driven by Lumen, `new`-able exactly like a
Ghost-defined class once imported from the module that exports them (noted
under each one below). Everything else below is returned by a call rather than
constructed directly — `color.rgb(...)` for a `Color`, and so on.

### Image

`draw(x, y, [rotation, sx, sy, ox, oy])`,
`drawQuad(quad, x, y, [rotation, sx, sy, ox, oy])`,
`clip(x, y, size)` or `clip(x, y, w, h)`, `getWidth()`, `getHeight()`,
`getDimensions()`, `getPixel(x, y)`, `setFilter('nearest'|'linear')`.

Rotation is in radians, applied about the origin offset `(ox, oy)`. Negative
scale flips: `sprite.draw(x, y, 0, -1, 1)` mirrors horizontally.

`clip()` returns a lightweight view onto part of the image, which is how one
spritesheet becomes many sprites. `getPixel()` reads from the source image,
which lets collision or spawn data be baked into a map image.

The file is a PNG, a JPEG, a GIF, or a `.sprite`, which is an image of all of its
frames.

### Sprite

`play([name], ['loop'|'once'])`, `update([dt])`,
`draw(x, y, [rotation, sx, sy, ox, oy])`, `pause()`, `resume()`, `stop()`,
`reset()`, `seek(seconds)`, `clone()`, `isPlaying()`, `isPaused()`,
`isFinished()`, `getAnimation()`, `getAnimations()`, `getFrame()`,
`getFrameCount()`, `getElapsed()`, `getLength()`, `getSpeed()`, `setSpeed(n)`,
`getWidth()`, `getHeight()`, `getDimensions()`, `getSheet()`.

A `.sprite` from Lumen's editor: every frame, how long each is shown, and
animations with names. `import { Sprite } from "lumen:image"`.

```ghost
let hero = new Sprite('hero.sprite');

function update(dt) {
  if (keyboard.isDown('Right')) {
    hero.play('walk');
  } else {
    hero.play('idle');
  }
  hero.update(dt);
}

function draw() {
  hero.draw(x, y);
}
```

It begins with the first animation in the file, or goes through all of the
frames if there is none. **`play(name)` can be called in every frame**: the
animation that plays already just goes on. `play('jump', 'once')` stops on the
last frame, and `isFinished()` says when. Without a name, `play()` goes on after
`pause()`.

`getFrame()` is the number of the frame in the file, from 0, and `getSheet()` is
a `Spritesheet` with all of them. Two characters need a sprite each, as each has
its own time; the picture is loaded once, however many there are. `new Sprite`
also takes a PNG, which is one frame.

### Tilemap

`draw([x, y])`, `drawSorted(things)`, `drawLayer(layer, [x, y])`, `drawBelow(layer, [x, y])`,
`drawAbove(layer, [x, y])`, `move(x, y, width, height, dx, dy)`,
`isSolid(x, y, [width, height])`, `hasFlag(name, x, y, [width, height])`,
`getFlags(layer, column, row)`,
`getObject(name)`, `getObjects([kind])`, `getTile(layer, column, row)`,
`setTile(layer, column, row, tile)`, `getValues(layer, column, row)`,
`toTile(x, y)`, `getLayers()`, `isVisible(layer)`, `setVisible(layer, bool)`,
`getWidth()`, `getHeight()`, `getDimensions()`, `getColumns()`, `getRows()`,
`getTileWidth()`, `getTileHeight()`.

A `.map` from Lumen's editor: layers of tiles, which of them are in the way, and
objects such as doors and where a player starts. `import { Tilemap } from
"lumen:map"`.

```ghost
let village = new Tilemap('village.map');
let start = village.getObject('start');
let player = { x: start.x, y: start.y, width: 12, height: 10 };

function update(dt) {
  let { x, y, width, height } = player;
  let speed = 60 * dt;
  if (village.hasFlag('mud', x, y, width, height)) { speed = speed / 2; }
  let moved = village.move(x, y, width, height, speed, 0);
  player.x = moved.x;
  player.y = moved.y;
}

function draw() {
  village.drawSorted([{ y: player.y + player.height, draw: drawPlayer }]);
}
```

Only what can be seen is drawn, wherever a game has moved, turned or scaled its
canvas to. Tiles that move, such as water, move by themselves.

`drawSorted` draws the map together with what the game has on it, so that somebody who
walks in front of a tree covers it, and somebody behind it is covered. Each thing is a map
with the `y` of its feet and a function that draws it. Which tiles stand, and where their
feet are, is said in the editor on the page *Depth*; the crown of a tree stands where its
trunk does. What lies flat is drawn first, then everything that stands from the back to the
front, and the layers over the last one with something standing, such as clouds, come after
that. `draw` keeps to the same order.

A game can also draw its characters between two layers: `drawBelow` and `drawAbove` leave
out the layer they name.

`move` takes a box, in pixels, and how far it wants to go. It goes as far as nothing
is in its way, slides along walls and up and down slopes, and answers a map with the
`x` and `y` it has come to, and `left`, `right`, `above` and `below`, which say on
which sides it was stopped. The map knows what is in the way itself: in the editor
each tile can be, all of it or a part with up to 16 corners, and each layer says
whether its solid tiles, all of them, or none are, or that it opens the way, as a
bridge does over a river. A tile can also be a platform, which only holds what comes
from above. Everything outside of the map is solid.

`isSolid` only asks: whether a point, or any part of a box, is over something that is
in the way. Platforms aren't.

A flag is a name that tiles have in the editor, such as `water`, `ladder` or `hurts`,
and what it means is up to the game. `hasFlag` is true if a tile with it is under a
point or any part of a box, on any layer. What is under a layer that opens the way
doesn't count, so nobody gets wet on a bridge. A name that no tile sheet of the map
has is an error, with the one that was probably meant. `getFlags` answers the names
that the tile at one place has.

An object is a map with `name`, `kind`, `x`, `y`, `width`, `height` and `values`,
which has whatever was written beside it in the editor, as in `door.values.to`.
`getObject` answers `null` if there is none with that name.

Tiles are counted from 0, and so are columns and rows; `toTile(x, y)` answers which
column and row a position is in. `getTile` answers `null` where there is none, and
`setTile` with `null` takes one away. That is only so for this `Tilemap`, and it
stays so while the map is changed in the editor: a door that the game has opened
stays open. `getValues` has what the editor says of the tile that is there, such as
`{ "kind": "grass" }`.

### Spritesheet

`draw(frame, x, y, [rotation, sx, sy, ox, oy])`,
`getQuad(frame)`, `getImage()`, `getCount()`, `getColumns()`, `getRows()`,
`getFrameWidth()`, `getFrameHeight()`, `getFrameDimensions()`.

One image cut into a grid of equally sized frames, numbered left to right and
top to bottom from zero. The quads are built once, when the sheet is made, so
drawing a frame never allocates. `import { Spritesheet } from "lumen:image"`.

```ghost
let icons = new Spritesheet('icons.png', 16);   // square frames
let people = new Spritesheet('characters.png', 16, 24);
people.draw(4, x, y);
```

The first argument may also be an image that is already loaded, which is how two
sheets get cut from one file at different frame sizes.

### Animation

`update([dt])`, `draw(x, y, [rotation, sx, sy, ox, oy])`, `play()`, `pause()`,
`resume()`, `stop()`, `reset()`, `seek(seconds)`, `clone()`, `isPlaying()`,
`isPaused()`, `isFinished()`, `getFrame()`, `getFrameCount()`, `getElapsed()`,
`getLength()`, `getSheet()`, `getDuration()`, `setDuration(n)`, `getSpeed()`,
`setSpeed(n)`, `getMode()`, `setMode(name)`.

A sequence of a sheet's frames played against a clock, built with
`new Animation(sheet, frames, secondsPerFrame, ['loop'|'once'|'pingpong'])`;
`import { Animation } from "lumen:image"`.

**The clock is time, not frames drawn.** `secondsPerFrame` is what it says, so a
walk cycle runs at the same speed on a machine managing 30 FPS as on one managing
144. Counting draws instead is the obvious version of this and is wrong; it is
what two of the examples in this repository used to do.

```ghost
let walk = new Animation(sheet, [4, 5, 6, 7], 0.16);

function update(dt) {
  walk.update(dt);     // or walk.update() to use the last frame's time
}

function draw() {
  walk.draw(x, y);
}
```

A duration of `0` holds the first frame, which is how a still pose is written.
`'once'` stops on the last frame and sets `isFinished()`; `'loop'` (the default)
and `'pingpong'` never finish. `setSpeed(-1)` runs it backwards.

Each animation carries its own playhead, so two characters showing the same
walk cycle need one each — `clone()` is the cheap way to get one. A game that
already keeps its own clock can skip `update()` and call `seek(elapsed)` instead.

### Quad

`getX()`, `getY()`, `getWidth()`, `getHeight()`, `setViewport(x, y, w, h)`.

A quad is a rectangle of a texture. Building one per animation frame up front and
reusing it beats allocating one per draw. `new Quad(x, y, w, h)`;
`import { Quad } from "lumen:canvas"`.

### Font

`print(text, x, y, [...])`, `printf(text, x, y, limit, [align], [...])`,
`getWidth(text)`, `getHeight()`, `getLineHeight()`, `setLineHeight(n)`,
`getAscent()`, `getDescent()`, `getBaseline()`, `getWrap(text, limit)`,
`getSize()`.

`new Font(path, size)` loads a TrueType font at a pixel size; `new Font(size)`
returns Lumen's built-in font at that size. `import { Font } from "lumen:font"`.

`getWidth()` is what centring text and sizing a dialogue box need. Rendered
strings are cached, so drawing the same text every frame costs almost nothing;
text that changes every frame is evicted automatically.

### Color

`getRed()`, `getGreen()`, `getBlue()`, `getAlpha()`, `toHex()`,
`withAlpha(0-1)`, `lerp(other, amount)`.

### Target

`draw(x, y, [...])`, `getWidth()`, `getHeight()`, `getDimensions()`.

An off-screen surface. Draw into it with `canvas.setTarget(target)`, return to
the window with `canvas.setTarget()`, then draw it like any image.
`new Target(w, h)`; `import { Target } from "lumen:canvas"`.

### Shader

`send(name, value)`.

A shader decides the color of every pixel that is drawn while it is set, which is
how a game gets lighting, palette swaps, outlines, and effects on the whole screen.
It is a file in [WGSL](https://www.w3.org/TR/WGSL/) with one function, `paint`:

```wgsl
struct Numbers { amount: f32 }

fn paint(pixel: Pixel) -> vec4f {
    let color = texel(pixel.uv) * pixel.color;
    let gray = dot(color.rgb, vec3f(0.3, 0.6, 0.1));
    return vec4f(mix(color.rgb, vec3f(gray), numbers.amount), color.a);
}
```

```ghost
import canvas, { Shader } from "lumen:canvas";

let gray = new Shader('gray.wgsl');

function draw() {
  gray.send('amount', 0.5);
  canvas.setShader(gray);
  map.draw();
  canvas.setShader();
}
```

| In a shader | What it is |
| --- | --- |
| `pixel.position` | where the pixel is, in pixels of the window or target |
| `pixel.uv` | where it is in the texture, from 0 to 1 |
| `pixel.color` | the current color, as four numbers from 0 to 1 |
| `texel(uv)` | the color of the texture there |
| `texture_size()` | the size of the texture in pixels |
| `time()` | seconds since the game started |
| `numbers` | what the game sent; its own `struct Numbers` says what there is |

`send()` takes a number, a list of numbers for a vector or matrix, or a color. A
mistake in the shader is reported like any other, with the line it is on. For an
effect on the whole screen, draw the game into a `Target`, and draw that with the
shader. `14_shaders` shows two of them. With `LUMEN_HEADLESS=1` they
change nothing, as there is no GPU to run them.

### Source

`play()`, `stop()`, `pause()`, `resume()`, `isPlaying()`, `isPaused()`,
`setLooping(bool)`, `isLooping()`, `setVolume(0-1)`, `getVolume()`,
`fadeIn(seconds)`, `fadeOut(seconds)`, `clone()`,
`setPanning(left, right)`, `setPosition(angle, distance)`, `clearEffects()`.

`new Source(path, ['static'|'stream'])`; `import { Source } from "lumen:audio"`.

`setPanning` takes a volume per speaker, each 0 to 1, so `setPanning(1, 0)` is
hard left. `setPosition` is the convenient form for a sound with a place in the
world: an angle in degrees, where 0 is ahead and 90 is to the right, and a
distance from 0 to 1. Both apply to `'static'` sources only.

Up to 32 sounds play at once, and one more is dropped rather than raising. In a
loud moment the least important effect should go missing, not the frame that
triggered it.

## Writing Ghost for Lumen

A few of Ghost's rules surprise people coming from other languages.

**`let` makes a variable, and `=` changes one that exists.** State that lasts from
frame to frame is a variable outside the functions:

```ghost
let score = 0;

function update(dt) {
  score += 1;   // changes the one outside
}
```

**Only `false` and `null` count as false.** `0` and the empty string do not. A
negative or out-of-range list index reads as `null` rather than raising.

**A program from before Ghost 1.0** has neither `let` nor `;`. `ghost convert`
followed by the game's folder adds them.

**An imported name shadows anything else you'd call it.** If a file imports
`"lumen:font"`, naming a variable or parameter `font` in that file hides the
module for the rest of it. The same goes for a named class import — a file that
imports `{ Image }` cannot also use `Image` as a variable name. Name them
`bodyFont`, `sprite`, and so on; it only matters in the file that did the
importing, since imports are not global.

**`default` is a keyword.** It cannot be used as a method name, which is why the
built-in font is `font.system(size)`.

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
