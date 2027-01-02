# The engine

This is about `crates/lumen`: the engine, and what the `lumen` command does with a game. The program itself is in
`crates/lumen-cli`, which adds what the engine doesn't know of. Paths that begin with
`src/`, `tests/` or `resources/` are in here, and all others are from the top of the repository.

## Build and Development Commands

```bash
make build              # target/release/lumen
make run EXAMPLE=60_rpg # build and run an example
cargo test -p lumen -p lumen-cli   # unit tests, small games, and every example played at random
make examples           # run every example for a few seconds, without a window
cargo bench -p lumen    # how long a frame of some games takes, without painting it
make check              # fmt, clippy, test, examples: what CI runs, for the editor too
```

Time what is on the way of a game's drawing before and after changing it: `benches/frames.rs` plays the games in
`benchmarks/` and some examples. Only trust what a computer says that has nothing else to do, and compare several runs.

`LUMEN_HEADLESS=1` runs a game without a window, sound or GPU, and
`LUMEN_HEADLESS=gpu` without a window.

## Architecture Overview

Lumen is a game engine that runs games written in Ghost. A game is a folder with
a `main.gs` in it defining callbacks; Lumen drives them.

- `cli.rs`: the command. `archive.rs` packages a game, and appends one to
  the program for `lumen build`.
- `play.rs`: the window and its events. `game.rs`: starts a game, calls its callbacks,
  keeps time, and is all that a run without a window needs.
- `steps.rs`: plays a game by steps that another program sends, for `play_game` in `crates/lumen-tools`.
- `mach.rs`: makes room for a game in a program for the Mac, which has to be signed.
- `engine.rs`: `Engine`, what every module and object shares, as an `Rc` with cells
  inside. **Never hold a borrow of one across a call into Ghost**: the game may call
  back into the same thing.
- `modules/`: one file for each `lumen:` module. `bind.rs` puts them and the classes
  on Ghost's host API (`ghost_lang::host`), and reads arguments that are Lumen's, such
  as a color or an image. `describe` tells a `ghost_lang::Checker` what they have, so that
  an editor finds mistakes in a game without running it.
  `docs/reference` has a page for each module and class, and `docs/guides` what is read from
  the start to the end. They are in `modules::PAGES`, and Lumen Studio shows them. A test
  fails when a function has no entry, when an entry is of something that isn't there, or when
  an example has a mistake, so a new function comes with its entry. The paragraph on
  `docs/reference` in Ghost's `CLAUDE.md` says how they are written.
- `folders.rs`: the folders that a game has, and how `new Sprite("orc")` and the rest are found in them by a
  name. Whatever loads files by a name goes through `assets::found`.
- `modules/scene.gs`: the classes of `lumen:scene`, which games extend, and the order in which everything is
  updated and drawn. It is Ghost, and `scene.rs` beside it has what that can't do. `Game::run_scenes` calls it after
  the game's own `update()` and before its `draw()`. What it has to know of an instance is in the private field `lumen`,
  so that no name is taken from a game: every other member of these classes is one that a game can't use for itself, and has
  an entry in the reference. Ghost says nothing about where in this file a mistake is, so look at it with
  `ghost check`. `modules/scene/tests.rs` plays small games.
- `image.rs`, `text.rs`, `color.rs`, `shader.rs`, `sound.rs`: the objects a game holds.
- `canvas.rs`: turns what a game draws into a `Frame` of vertices and steps. Draws in
  a row with the same texture, blend mode, shader and scissor are one step. Small
  images share one texture (`atlas.rs`), and what is off screen is left out. This runs thousands of times
  in a frame, so it asks for no memory: corners are written straight into the frame.
- `quick.rs`: the maps to use for what is looked up for each tile or letter that is drawn.
- `paint/`: a `Painter` turns a `Frame` into pixels. `gpu.rs` is the one for a window,
  and `software.rs` the one for tests and servers, which has no shaders.
- `gamepad.rs`, `clipboard.rs`, `picture.rs`, `glyphs.rs`: each wraps one library.

### Dependencies

Windows, the GPU, sound and the decoders are from
[Rune](https://github.com/anomalyco/rune), pinned to one commit in the `Cargo.toml` at the top, and
gamepads are from `gilrs`. Each crate is used from one file, which the `Cargo.toml` in here names,
so that it can be replaced. Add no others without asking. `unsafe` is forbidden.

### Reports

Ghost's rules apply: read the paragraph on reports in its `CLAUDE.md`. Messages start
lower-case, say "can't", name values with their article, and quote code in backticks.
Whatever goes wrong because of an argument is made with `Call::fault` or
`bind::wrong`, never by hand. `report.rs` writes a failure to the console and shows it
in the window, as a player has no terminal. A panic in Lumen is reported as an
internal error, and ends the game. Anything else the command says goes through
`terminal.rs`, which paints it like `ghost` does.

The window is an app of its own, in `src/report/`. What it says comes from Ghost
(`Interpreter::parts`), so that it says the same as the terminal: change it there.
- `letters.rs`: text in Inter and JetBrains Mono, placed to a quarter of a pixel.
- `icons.rs`: icons from [Lucide](https://lucide.dev/icons/), read from their own files in
  `resources/icons/`. For another, add its file as it is and a line to `Icon`. Lucide's
  `sun` is Lumen's logo, so use it for nothing else.
- `pen.rs`: the colours of both themes, and parts such as buttons, rows and badges. A part
  that can be pressed leaves a `Zone` with its `Action`.
- `shell.rs`: `Shell` has what is open, chosen and scrolled, and `Frame` lays out the
  sidebar, the page and the panel. Everything is laid out again for each frame, in
  pixels of the design; `report.rs` works out how many of the display's that is.

The layout, its sizes and its colours are modelled on Affect UI's app shell. Nothing of
theirs is in here. The fonts in `resources/` are cut down to the letters that a report
needs, and their licences are next to them. A letter that they lack comes from the
built-in font.

### Tests

`tests/everything/main.gs` in `crates/lumen-cli` calls every function and method there is: a new one goes in
there. `tests/games.rs` there runs it and the reports, `package` and `build` through the real
program. `tests/waiting.rs` has functions that wait, which go on in `Game::follow_waits` before each `update()`.
`tests/restart.rs` starts games again: whatever an `Engine` keeps has to be in
`Engine::reset`, too. `src/live.rs` changes a game while it runs and talks to the editor
that plays it, whose messages are in `src/live/link.rs`; `tests/live.rs` beside it does both. What a
game has loaded from a file has to be read again in `Game::reread`. `src/synth/` is the
synthesizer: `Song` is what a `.song` and a `.sound` hold, `file.rs` reads and writes them, and
`Player` plays one. It is `pub` because the editor plays with it, so that what somebody hears
there is what the game plays. In a game a thread makes the samples of a `.sound` (`Clip::make` in
`src/sound.rs`), and one that is played before all of them are there is heard as they come.
Whatever changes how it sounds changes every song there is. It is
small on purpose: each part and each effect has four knobs, and a test counts them.
`docs/tutorials/rts.md` makes the game in
`examples/70_rts`, and `tests/tutorials.rs` follows it, so change the tutorial first:
`LUMEN_TUTORIAL=<folder>` keeps the game after each chapter, and the last one is the example.
`src/resource.rs` finds a file that is named by another, inside of it or beside it. `src/sprite.rs` and
`src/tilemap.rs` read what the editor saves, both through `src/json.rs`, and `src/collide.rs`
moves a box among the shapes that are in its way. `src/path.rs` finds the way, for `PathGrid` and, with the ground in
`src/tilemap/walk.rs`, for `Tilemap.findPath()`. `move()` has to be able to follow every path of that one, which
`tests/paths.rs` tries on maps made by chance, so a change in `collide.rs` needs a look there too. `tests/play.rs` plays each example with random keys. To compare
what is drawn, use `canvas.screenshot()` with both painters. `LUMEN_PICTURES=<folder>
cargo test -p lumen report` writes a picture of the error window in every size, theme and state:
look at them after changing it.

### Releases

`.github/workflows/build.yml` builds and packs the `lumen` command and the app for every platform,
for a release and when CI is run by hand. `test.yml` runs the tests on Linux, for those, for `main`
and for pull requests, which start from what `main` has built and so take a few minutes. No tests run
on Macs: `build.yml` only has the one that packs look at what came of it. `package.sh` puts the app together, with `lumen` in it
as a second program, and `package_test.sh` tries what came of it. People install with `install.sh`,
which `install_test.sh` tests, which draws in a terminal as the one of Ghost does, and which depends on the names of the archives:
`lumen_<version>_<platform>` and `lumen-studio_<version>_<platform>`. It takes the latest release,
or the newest beta while there has been nothing else. There is no Homebrew cask and no crate. Before
tagging, change the version in the `Cargo.toml` at the top.
