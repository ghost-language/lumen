# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## The move to Rust

Lumen is moving from Go to Rust together with Ghost, whose `RUST.md` has the plan.
Phases 5 and 7 there are about Lumen. `src/` is the Rust version, and the examples,
the README and `install.sh` are for it. `cmd/`, `engine/`, `modules/` and
`resources/*.go` are the Go version, which stays only to compare with: it reads
programs from before Ghost 1.0, which the examples no longer are. Change it only when
asked.

## Build and Development Commands

```bash
make build              # target/release/lumen
make run EXAMPLE=60_rpg # build and run an example
make test               # unit tests, small games, and every example played at random
make examples           # run every example for a few seconds, without a window
make check              # fmt, clippy, test, examples: what CI runs
make go                 # the Go version, which needs SDL2
```

`Cargo.toml` looks for Ghost in `../ghost`, so Lumen is built against whatever is
checked out there. `LUMEN_HEADLESS=1` runs a game without a window, sound or GPU, and
`LUMEN_HEADLESS=gpu` without a window.

## Architecture Overview

Lumen is a game engine that runs games written in Ghost. A game is a folder with
a `main.gs` in it defining callbacks; Lumen drives them.

- `main.rs`, `cli.rs`: the command. `archive.rs` packages a game, and appends one to
  the program for `lumen build`.
- `play.rs`: the window and its events. `game.rs`: starts a game, calls its callbacks,
  keeps time, and is all that a run without a window needs.
- `mach.rs`: makes room for a game in a program for the Mac, which has to be signed.
- `engine.rs`: `Engine`, what every module and object shares, as an `Rc` with cells
  inside. **Never hold a borrow of one across a call into Ghost**: the game may call
  back into the same thing.
- `modules/`: one file for each `lumen:` module. `bind.rs` puts them and the classes
  on Ghost's host API (`ghost_lang::host`), and reads arguments that are Lumen's, such
  as a color or an image. `describe` tells a `ghost_lang::Checker` what they have, so that
  an editor finds mistakes in a game without running it.
  `docs/reference` has a page for each module and class, and `docs/guides` what is read from
  the start to the end. They are in `modules::PAGES`, and Lumen's editor shows them. A test
  fails when a function has no entry, when an entry is of something that isn't there, or when
  an example has a mistake, so a new function comes with its entry. The paragraph on
  `docs/reference` in Ghost's `CLAUDE.md` says how they are written.
- `image.rs`, `text.rs`, `color.rs`, `shader.rs`, `sound.rs`: the objects a game holds.
- `canvas.rs`: turns what a game draws into a `Frame` of vertices and steps. Draws in
  a row with the same texture, blend mode, shader and scissor are one step. Small
  images share one texture (`atlas.rs`), and what is off screen is left out.
- `paint/`: a `Painter` turns a `Frame` into pixels. `gpu.rs` is the one for a window,
  and `software.rs` the one for tests and servers, which has no shaders.
- `gamepad.rs`, `clipboard.rs`, `picture.rs`, `glyphs.rs`: each wraps one library.

### Dependencies

Windows, the GPU, sound and the decoders are from
[Rune](https://github.com/anomalyco/rune), pinned to one commit in `Cargo.toml`, and
gamepads are from `gilrs`. Each crate is used from one file, which `Cargo.toml` names,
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

`tests/everything/main.gs` calls every function and method there is: a new one goes in
there. `tests/games.rs` runs it and the reports, `package` and `build` through the real
program. `tests/restart.rs` starts games again: whatever an `Engine` keeps has to be in
`Engine::reset`, too. `src/live.rs` changes a game while it runs and talks to the editor
that plays it, whose messages are in `src/live/link.rs`; `tests/live.rs` does both. What a
game has loaded from a file has to be read again in `Game::reread`. `src/synth/` is the
synthesizer: `Song` is what a `.song` and a `.sound` hold, `file.rs` reads and writes them, and
`Player` plays one. It is `pub` because the editor plays with it, so that what somebody hears
there is what the game plays. Whatever changes how it sounds changes every song there is. It is
small on purpose: each part and each effect has four knobs, and a test counts them.
`docs/tutorials/rts.md` makes the game in
`examples/70_rts`, and `tests/tutorials.rs` follows it, so change the tutorial first:
`LUMEN_TUTORIAL=<folder>` keeps the game after each chapter, and the last one is the example.
`src/sprite.rs` and
`src/tilemap.rs` read what the editor saves, both through `src/json.rs`, and `src/collide.rs`
moves a box among the shapes that are in its way. `tests/play.rs` plays each example with random keys. To compare
what is drawn, use `canvas.screenshot()` with both painters. `LUMEN_PICTURES=<folder>
cargo test report` writes a picture of the error window in every size, theme and state:
look at them after changing it.

### Releases

`.github/workflows/build.yml` builds, tests and archives every platform, for CI and for
a release. Players install with `install.sh`, which `install_test.sh` tests, and which
depends on the names of the archives. There is no Homebrew cask and no crate. Before
tagging, change the version in `Cargo.toml`.

# The Go version

What follows is about the Go version only.

Its examples are gone from here: `git show 30d3d31` has them as they were.

Lumen links SDL2 through cgo, so a build always targets the machine that ran it.
`go.mod` points at `../ghost`, so the Ghost that Lumen builds against is whatever
is checked out there rather than the version in `require`.

## Architecture Overview

Lumen is a game engine that runs games written in Ghost. A game is a folder with
a `main.gs` in it defining callbacks; Lumen drives them.

**Ghost source → engine.Run → callbacks (load, update, draw, input) → SDL**

- **cmd/** — the CLI: running a game, `build` (a standalone binary with the game
  fused into it), and `package` (a `.lumen` archive). It finds the game, hands
  it to Ghost, and starts the loop.
- **engine/** — the loop, the window, drawing, audio, input, and the objects a
  game holds: `Image`, `Quad`, `Font`, `Color`, `Target`, `Source`, `Transform`,
  `Spritesheet`, `Animation`. These implement Ghost's `object.Object`, with
  types numbered above Ghost's own enum (`engine/types.go`).
- **modules/** — the module layer a game calls: `canvas`, `window`, `image`,
  `font`, `audio`, `color`, `keyboard`, `mouse`, `joystick`, `timer`,
  `filesystem`, `system`, `lumen`. Registered with Ghost in `modules.Register()`
  under Lumen's own `lumen:` import scheme (`ghost.RegisterModuleForScheme`),
  the same way Ghost's own standard library sits behind `ghost:` — a game
  writes `import "lumen:canvas"`, not a bare `canvas.scale(...)`. Host resources
  a script builds with `new` — `Image`, `Spritesheet`, `Animation`, `Source`,
  `Font`, `Target`, `Quad` — are native classes (`ghost.RegisterClassForScheme`,
  `object.NativeClass`/`Constructible`) rather than factory methods: `new
  Image(path)`, not `image.load(path)`. The constructor functions live beside
  the module they belong to (`modules/image.go`'s `imageConstructor`, and so
  on) and are plain `object.GoFunction`s like any other library method.
- **resources/** — what Lumen carries inside its own binary, currently the
  built-in font.

### Key design patterns

- **One engine, reachable globally.** Ghost's module layer is free functions with
  no receiver, so the running engine is `engine.Lumen`.
- **Batching is automatic.** Consecutive draws sharing a texture are collected
  into one call (`engine/batch.go`) and off-screen sprites are dropped before
  they reach SDL (`culled` in `engine/graphics.go`). Anything that draws outside
  that path has to `Flush()` first.
- **The draw state resets every frame.** A game that forgets to pop a transform
  does not compound it.
- **Logical size is separate from window size.** A game with a fixed coordinate
  space is scaled and letterboxed into the window (`engine/viewport.go`); input
  positions are mapped back through it.

## Error handling

Every failure is a `*fault.Fault` — Ghost's structured diagnostic: a kind, a
sentence, a position with a width, an optional suggested fix, and the calls that
were in flight. Nothing formats a position into a message by hand. See
`engine/errors.go` for how one is built and `engine/report.go` for what happens
to it.

Read Ghost's own `CLAUDE.md` chapter on this first: Lumen's rules are Ghost's
rules, applied to a program that draws in a window.

### Rules

- **Failures are reported twice.** A game runs in its own window, often on a
  machine nobody opened a terminal on, so a report that only reaches stderr
  reaches nobody. `engine.Raise` writes to the console and puts the same report
  on screen (`engine/errorscreen.go`). Reporting is the loop's job: nothing
  below it prints, and nothing below it decides whether the game carries on.
- **Errors never reach Go.** A game cannot produce a Go panic or a Go traceback.
  Module methods read their arguments through the helpers in `engine/errors.go`
  rather than asserting types inline, and `engine.call` recovers anything that
  still escapes as an `internal error` that asks to be reported, with the stack
  attached only when `LUMEN_DEBUG` is set.
- **One vocabulary.** `Arity`, `Number`, `Text`, `ImageArgument`, and the rest of
  `engine/errors.go` are the only place an argument problem is worded, and
  `modules/args.go` wraps them rather than restating them. The sentences are
  deliberately identical to Ghost's in `object/arguments.go` — they are not
  simply calls into Ghost's because Ghost has no name for a Lumen value and
  answers "unknown"; `engine.TypeName` is what fills that hole, and every
  message goes through it.
- **Kinds, not "runtime error".** Pick the `fault.Kind` that says what sort of
  mistake it is: `Syntax`, `Name`, `Type`, `Argument`, `Index`, `Value`,
  `Property`, `Import`, `System`, `Internal`. A failure that fits none of them is
  usually a message that has not been thought through yet.
- **Messages describe, they do not locate.** Write ``"`%s` expects a color"``,
  not `"%d:%d: runtime error: ..."`. The position comes from the token, which
  every module method and every object method is handed. Messages start
  lower-case, end without a full stop, and quote code in backticks.
- **Help is for what to do next.** Where Lumen is holding the answer, offer it:
  `Choice` lists the modes a method accepts and suggests the nearest, and
  `AssetFailure` suggests the file sitting next to the one that was asked for.
  A failure with nothing useful to suggest should not have a help line.
- **Start-up is the exception.** Failures in `initSDL` happen before there is a
  window to report them in, so they print and exit (`fatal` in `engine/sdl.go`).
  Nothing after that point exits: it has somewhere to put a report and someone
  looking at it.
- **Headless runs do not hold a window open.** A game run with SDL's dummy or
  offscreen driver has nobody to dismiss an error screen, so the loop stops on a
  failure instead of waiting. A run that ended on one exits non-zero.

### Objects and tokens

Lumen's objects implement `Method(method string, tok token.Token, args []Object)`.
The token is the method's own name in the source, and it is what lets a method
report a bad argument at the call that made it. Thread it through to every
helper; never build an error without one where one is available.
