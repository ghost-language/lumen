# The editor: a plan

A clean, minimal app for making games with Lumen, with tools for sprites, maps, sounds
and code. This is a plan for a session that starts from nothing. None of it is built.

What was asked for:

- **An app for making games**, as Unity, Unreal and Godot have, with tools for what comes
  up in every game: sprites, maps, sounds, and perhaps code.
- **Clean and minimal.** Lumen is inspired by LÖVE and its simplicity, and the editor has
  to be as simple to use.
- **The look and feel of Lumen's error window**, which is inspired by Affect UI.

*Facts* below were read in the code in December 2026. *Untried* marks what nobody has run.

## 1. What it is, and what it is not

**The folder is the project.** A game stays a folder with a `main.gs`, which `lumen .`
runs. These follow from that, and every feature is measured against them:

1. The editor opens any folder with a `main.gs`. There is no import and no project file.
2. It writes files that a game could have had without it: `.png`, `.wav`, `.json`, `.gs`.
   Deleting the editor, or anything it keeps for itself, never breaks a game.
3. It adds no scene tree, components or inspector that a game has to be written for.
   Lumen has callbacks, and a map or a sprite is a file that they load.
4. A file that was changed elsewhere, in VS Code or Aseprite, shows up at once. Nobody has
   to use all of its tools to use one.
5. One thing is open at a time, with few panels. What is used rarely is in the command
   palette and not on the screen.

**Not in it:** 3D, visual scripting, an asset store, accounts, plug-ins, building for
another platform than the one it runs on.

## 2. What to build it with

**Recommended: a Rust app on Rune's interface library, with Lumen as a crate.**

| | For | Against |
|---|---|---|
| **A. Rust on Rune** *(recommended)* | Most of an editor's hard parts are there already (below). Lumen has Rune pinned already, so the two can share a GPU. | Rune is young and changes quickly. |
| B. Rust on the error window's parts (`src/report/pen.rs`, `shell.rs`) | Has the exact look, and we know every line of it. | It has buttons, rows, tabs and scrolling. Text fields, IME, menus, drag and drop, docking and a code editor would all be ours to write. |
| C. Ghost on Lumen, continuing Studio and its toolkit Chisel | Shows what Ghost can do. Two editors exist. | Lumen has no file dialogs, no pixels to write and no samples to read, and would have to grow them for the editor's sake. Its look was made to match Picotron and Aseprite, not this. |

Facts about Rune, at the commit that Lumen's `Cargo.toml` pins (`fe9b5cf`):

- `rune-kit-core` has a code editor with folding, several carets and highlighting that can
  be replaced; a timeline; zooming and panning; a tree; tables; menus; a colour picker; a
  shell of panels; sortable lists; a find bar; a recorder for shortcuts. All of it takes
  its colours, type and radii from one `Kit`, so it can have our look.
- `rune-el` opens and saves with the system's dialogs, and takes dropped files.
  `rune-fs-watch` watches a folder.
- `El::effect` leaves a slot in the window that another renderer paints through a
  `Compositor`, on the same `Device`. `examples/gpu-compute` does it.
- Every app can run without a window, to PNG or to a tree of its elements, so an agent can
  look at its own work.

**The way out if Rune fails us** is the same as Lumen's: keep it to one side. Documents,
tools, undo and file formats go in a crate that knows of no interface at all.

### How it relates to what exists

- **`ghost-language/studio`**: about 8,900 lines of Ghost from before 1.0: Chisel, a sprite
  editor, a map editor, commands, a keymap, tools and undo. **Port its design, not its
  code.** Worth taking: the layers that only depend downwards (editors → studio →
  toolkit); a `Tool` as `begin`, `drag` and `finish` on a document; one stroke as one step
  of undo; commands that carry their own shortcut, from which menus and tooltips are made;
  and the `Editable` contract that sprites and maps share. Its undo copies the whole
  document, which it says itself is the first thing to change.
- **`docs/papercuts.md` there** lists what got in the way. A Rust editor is free of
  nearly all of it, as it does not go through a game's API.
- **`ghost-language/vscode`** stays. The editor's own code editor is for small changes.
- **`ghost-language/pixel-editor`** holds only an empty start.

**Recommended home: the `studio` repository, and that name**, with the Ghost version kept
in its history. The editor is its own program and its own download, so that `lumen` stays
small.

## 3. How it looks and feels

The error window is the reference. Run a game that fails, or see
[error-window.png](error-window.png) and [error-window-light.png](error-window-light.png).
Its code is the specification:

| What | Where |
|---|---|
| Colours of both themes, type sizes, radii | `src/report/pen.rs`: `DARK`, `LIGHT`, the `Style`s |
| Icons: [Lucide](https://lucide.dev/icons/), with lines 1.75 thick on their grid of 24 | `src/report/icons.rs` and `resources/icons/`. Keep its licence beside them. |
| Sidebar, page, panel, drawer, and at which widths they change | `src/report/shell.rs` |
| Fonts: Inter, and JetBrains Mono for code | `resources/`. Those are cut down to few letters: the editor needs the whole fonts. |

Rules that come with it:

- **One `Kit`** is made from those values, and nothing else names a colour or a size.
- A dark shell, with a rounded page on it. The sidebar on the left has the files, and the
  panel on the right has what belongs to the open one. Both can be closed, and what was
  open is remembered.
- One primary button on a page. Here it is **Play**.
- Colour means something: red for a mistake, green for advice, and so on. The game's own
  art is the most colourful thing on the screen.
- Everything can be reached with the keyboard, focus is visible, and light and dark follow
  the system until somebody chooses.
- Affect UI is a paid kit. It is an inspiration: use none of its source, icons or logo.
- **Lumen's logo is Lucide's `sun`**, in a warm yellow on a dark tile (`mark` in
  `shell.rs`), so nothing else uses that icon. Wisp, Ghost's mascot, is always drawn the
  same everywhere, so don't improvise one.

```
┌──────────────┬────────────────────────────────────────┬───────────────┐
│ ● my-game  ▯ │  hero.png                 ⟲  ▶ Play  ▯ │ Colours       │
│ ⌕ Find    ⌘K │ ┌────────────────────────────────────┐ │ ■■■■■■■■      │
│              │ │                                    │ │               │
│ ◇ main.gs    │ │                                    │ │ Animations    │
│ ◇ player.gs  │ │       what is open, and nothing    │ │ walk    4  ▸  │
│ ▦ hero.png   │ │               else                 │ │ idle    2  ▸  │
│ ▤ level.json │ │                                    │ │               │
│ ∿ jump.wav   │ │                                    │ │ Layers        │
│              │ └────────────────────────────────────┘ │               │
│ ◐ Running    │  ✎ ◻ ◍ ╱ ▭ ⬚                    800 %  │               │
└──────────────┴────────────────────────────────────────┴───────────────┘
```

## 4. The parts

**Every editor** opens from the file it is for, saves to it, has undo without a practical
limit, and shows a change from elsewhere (asking first if both sides changed).

### Play
Runs the game that is open and shows what it prints. **Start with a process of its own**,
`lumen <folder>`, in its own window: a game that never ends or that crashes can't take
unsaved work with it. Its errors already have a window with *Restart* (`R`), which reads
every file again.

Later, **the game inside the editor**: Lumen is a library, a `Game` takes any `Painter` and
any `Stage`, and `Game::restart` starts it afresh. *Untried:* a second `Painter` on Rune's
device, painting into an `El::effect` slot. A game there has to be stopped if it never
returns, which Ghost's host API can't do today.

### Sprites
Pencil, eraser, fill, line, rectangle, select and move, pick a colour; layers; a palette
taken from the picture; frames with onion skin, and a preview that plays. Saves one `.png`
in a grid of equal cells, which is what `new Spritesheet(path, width, height)` reads.

A PNG can't hold layers or the names and speeds of animations. Those go in `hero.json`
beside `hero.png`, and without it the picture still opens, as one layer. Lumen would have
to learn to read the names (§6).

### Maps
Tiles from a sheet, several layers, stamp, erase, fill, rectangle, automatic edges between
terrains, and objects: points and boxes with a name and values, for where a player starts
or a door leads. **Saves Tiled's JSON**, as `52_tiled_maps` and `60_rpg` read it already, and Tiled
opens it too. What Tiled knows and we don't must survive being saved: keep it, untouched.

### Sounds
A generator for jumps, coins, hits and lasers in the manner of sfxr, with a button for a
random one and a few sliders; and a view of any `.wav` to cut, fade and loop. Saves `.wav`.
The sliders of a generated one go in a chunk of that file, which players skip, so that it
can be opened again. Music is out of it for now.

### Code
Rune's code editor with Ghost's own scanner for colours and its parser for mistakes while
typing (`ghost_lang::scanner`, `parser`, `render::Parts`), so it says what the error window
says. An error opens the file at its line. Completion and going to a definition can wait.

## 5. How it is put together

```
studio (the app)      windows, panels, the Kit, input           → Rune
  └ studio-core       documents, tools, undo, commands, files   → std, ghost-lang
lumen (a crate)       runs and draws the game
```

- **`studio-core` has no interface**, so that all of it is tested without one: a list of
  strokes in, a file out.
- **Undo keeps what changed**, such as a rectangle of pixels before and after.
- **Everything is a `Command`** with a name, a shortcut and whether it can be used now. The
  palette, the menus and the tooltips are made from that one list.
- **Saving can't lose work:** write beside the file, then rename, as Lumen's
  `filesystem.write` does. Unsaved work is also kept aside for after a crash.
- What the editor keeps for itself, such as open tabs, goes in the system's folder for
  settings, never in the game's.
- `unsafe` is forbidden, and dependencies are few and each used from one place, as in
  Lumen. Pin **the same commit of Rune** as Lumen, or two of them are compiled in.
- Messages follow Ghost's rules: lower-case, "can't", code in backticks.

## 6. What Lumen may have to add

Lumen is worked on in its own session. Ask for these there when a phase needs them, and add
nothing to Lumen that is only for the editor.

| What | For | When |
|---|---|---|
| A `Tilemap` that reads Tiled's JSON, and draws only what is seen. Two examples carry one of their own today. | Maps. Useful without an editor. | Phase 3 |
| Animations by name, from `hero.json`. | Sprites. Useful without an editor. | Phase 2 |
| Starting again when a file changes, as `lumen --watch`. `Game::restart` is there. | Play. Useful with any editor. | Phase 1 |
| A painter that draws into somebody else's device, and a way to stop a game that hangs. | The game inside the editor | Phase 5 |

## 7. In which order

Each phase ends with something that is useful on its own, and with a check.

| Phase | What | Done when |
|---|---|---|
| **0. Try it** | A window on Rune with our `Kit`: sidebar, page, panel, both themes, and a field, a list and a menu in it. | Beside the error window it looks like the same app. It builds on macOS, Windows and Linux, and starts quickly. **If it can't be made to look right, choose again in §2.** |
| **1. A home for a game** | Open a folder, the files, the palette, new game, Play with its output, pictures and sounds shown, settings. | A game made in VS Code is nicer to run from here than from a terminal. |
| **2. Sprites** | The sprite editor | The hero of a new example was drawn in it, and is in the game without a line changed. |
| **3. Maps** | The map editor | The map of `60_rpg` opens, is changed, is saved, and works in the game and in Tiled. |
| **4. Sounds and code** | The generator, the wave view, the code editor | A small game is made from an empty folder without leaving the app. |
| **5. Together** | The game inside the editor, and what the first games showed was missing | |

Sprites come before maps because a map needs tiles, and code comes late because everybody
has an editor for it already.

## 8. What to decide first

1. **Is it Rust on Rune** (A), or Ghost on Lumen as Studio is (C)? A is recommended. C is
   worth it only if showing what Ghost can do matters more than the editor itself.
2. **Does it take over the `studio` repository and its name?** Recommended.
3. **Is Tiled's JSON the format of a map?** Recommended.
4. **Does this app share Lumen's logo**, or have one of its own?

## 9. To start a session on it

Give it `ghost-language/studio` to write to, and `ghost-language/lumen` and
`ghost-language/ghost` to read. Then:

> Read `docs/editor.md` in the Lumen repository; until Lumen's pull request 22 is merged it
> is on the branch `claude/wonderful-ritchie-mavka5`. Go through §8 with me, then build
> phase 0 and show me pictures of it beside Lumen's error window, in light and dark.
