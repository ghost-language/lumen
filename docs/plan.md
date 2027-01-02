# Lumen Studio: the plan

A clean, minimal app for making games with Lumen, with tools for sprites, maps, sounds and
code. This is the plan it is built by. §9 says what is built.

What was asked for:

- **An app for making games**, as Unity, Unreal and Godot have, with tools for what comes
  up in every game: sprites, maps, sounds, and perhaps code.
- **Clean and minimal.** Lumen is inspired by LÖVE and its simplicity, and the editor has
  to be as simple to use.
- **The look and feel of Lumen's error window**, which is inspired by Affect UI.

*Facts* below were read in the code in December 2026. *Untried* marks what nobody has run.

## What was decided

In December 2026:

1. **Rust on Rune.**
2. **One repository with the engine.** It was Studio's, and has the history of both. The Ghost
   version of Studio is in there, and neither its code nor its design is carried over. The crates
   `studio` and `studio-core` are the app, and `lumen` is the engine.
3. **A format of our own for maps**, around what our games need. Tiled's JSON is an
   inspiration for it, not something to stay compatible with.
4. **Lumen's logo**, shared.
5. **Godot and Picotron are the inspiration for the tools**, Picotron most of all for
   sprites, sounds and maps. **Affect UI is the one for the shell and the look.**
6. **The app is Lumen Studio, and the engine is Lumen.** Beside the logo and in a Mac's menu bar it
   is Lumen for short, as Visual Studio Code is Code. One app and one install: it is the editor, and
   it is the `lumen` command. How is in §5.
7. **Errors look as Ghost's own do** on a terminal, and **the settings are laid out as Apple's
   are**: the pages on the left with a colored tile each, and rows in groups.
8. **Apple's Human Interface Guidelines are ours**, all that are about an app like this one, on every
   system. [design.md](design.md) has them, and [design-audit.md](design-audit.md) what is left to do.

In January 2027, for 2.0:

9. **Lumen dictates the folders of a game**, as Rails and Laravel do, and a name is the link between a scene, its map,
   its objects and their sprites. What it gives up is that everybody lays out a game as they like. What it gains is that
   Lumen Studio can show a game as scenes, objects and sprites, and that one game is read like another.

   | Step | What | |
   |---|---|---|
   | 1 | The engine: `lumen:scene`, and short names for what is in the folders | **Built** |
   | 2 | Lumen Studio shows these in place of files ([files.md](files.md)) | **Built** |
   | 3 | They are made, renamed, moved and thrown away there | **Built** |
   | 4 | A library for packs of art and sounds, from which one is added to the game ([library.md](library.md)) | **Built** |
   | 5 | Games from before are brought into the folders | **Built** |
   | 6 | Tables for what is in `data` ([data.md](data.md)), and an editor for `documents` ([documents.md](documents.md)) | **Built** |
   | 7 | A new game begins with a scene and a player | **Built** |

   In 2.0.0-beta.1 objects were called entities. A map had objects as well, and two words for one thing were one too many.

   All of it is on the branch `2.0`, which goes into `main` with the release of 2.0.0. What is put right in `main` until then
   is merged into it.

   Left for after 2.0.0-beta.1:

   - how a script says whether it stops while the game is paused, a scene over another, and saving
   - the examples `60_rpg` and `70_rts`, and the tutorial of the latter, which have folders of their own
   - dragging a block of a document, and selecting text across several
   - an AI that organizes a game: only the app can do that now

## 1. What it is, and what it is not

**The folder is the project.** A game stays a folder with a `main.gs`, which `lumen .`
runs. These follow from that, and every feature is measured against them:

1. The editor opens any folder with a `main.gs`. There is no import and no project file.
2. It writes files that a game could have had without it: `.png`, `.wav`, `.json`, `.gs`. A
   `.tiles`, `.map` or `.particles` is JSON, with images as base64, so that git can compare and merge what several people
   do. A `.sprite` is a ZIP of such files, as almost all of it is pixels.
   Deleting the editor, or anything it keeps for itself, never breaks a game.
   **One file is one thing, with all that it needs.** What comes from elsewhere, such as a PNG, is copied into the file
   that uses it. What is Lumen's own, such as a `.tiles` or a `.sprite`, is inside of it or a file that several share, as
   in Godot. A name is looked for inside first and then beside, so files from before 1.2 work, and are one file once they
   are saved.
3. Lumen says how a game is laid out: a folder for each kind of thing, and a class for each scene and each object
   that is named like its file ([scenes.md](guides/scenes.md)). That is how the engine finds them, so a game is the same
   without the editor. There are objects and scripts, and no components or systems beside them. A game with nothing but
   callbacks in its `main.gs` goes on working.
4. A file that was changed elsewhere, in VS Code or Aseprite, shows up at once. Nobody has
   to use all of its tools to use one. What is inside of a file goes to another app and back with *Edit Image in Another
   App*, and a tileset tells when the image it was copied from has changed.
5. One page has the keys, and the panels are about it. One that has nothing to say about it isn't
   there. The other files that are open are tabs over the page, or on pages beside it. What is used rarely is in the command palette and not on the screen.

**Not in it:** 3D, visual scripting, an asset store, accounts of our own and plug-ins.

## 2. What it is built with

Rust, on [Rune](https://github.com/anomalyco/rune)'s interface library, with Lumen as a
crate. Facts about Rune, at the commit that `Cargo.toml` pins:

- `rune-kit-core` has a code editor with folding, several carets and highlighting that can
  be replaced; a timeline; zooming and panning; a tree; tables; menus; a color picker; a
  shell of panels; sortable lists; a find bar; a recorder for shortcuts. All of it takes
  its colors, type and radii from one `Kit`, so it can have our look.
- `rune-el` opens and saves with the system's dialogs, and takes dropped files.
  `rune-fs-watch` watches a folder.
- `El::effect` leaves a slot in the window that another renderer paints through a
  `Compositor`, on the same `Device`. `examples/gpu-compute` does it.
- Every app can run without a window, to PNG or to a tree of its elements, so an agent can
  look at its own work.

**The way out if Rune fails us** is to keep it to one side: documents, tools, undo and file
formats are in `studio-core`, which knows of no interface at all.

**Speed.** Ghost makes machine code of what runs often in a game, with Cranelift, which comes with
`ghost-lang` as its feature `machine-code`. `cargo bench -p lumen` says how long a frame takes. *Untried:* a
Mac refuses such code to an app that is signed with `--options runtime`, as `package.sh` does once there is an
identity. Ghost sees that and goes on without, which is slower but right. To keep the speed, the app and
`lumen` need the entitlement `com.apple.security.cs.allow-unsigned-executable-memory`, which has to be decided
before the first app is notarized.

`ghost-language/vscode` stays, for those who have an editor already.

## 3. How it looks and feels

The error window is the reference. Run a game that fails, or see
[error-window.png](error-window.png) and [error-window-light.png](error-window-light.png).
Its code is the specification, all of it in `crates/lumen`:

| What | Where |
|---|---|
| Colors of both themes, type sizes, radii | `src/report/pen.rs`: `DARK`, `LIGHT`, the `Style`s |
| Icons: [Lucide](https://lucide.dev/icons/), with lines 1.75 thick on their grid of 24 | `src/report/icons.rs` and `resources/icons/`. Keep its licence beside them. |
| Sidebar, page, panel, drawer, and at which widths they change | `src/report/shell.rs` |
| Fonts: Inter, and JetBrains Mono for code | `resources/`. Those are cut down to few letters, so the editor has whole ones of its own. |

Rules that come with it:

- **One `Look`** is made from those values (`crates/studio/src/theme.rs`), with the `Kit` that
  Rune's widgets read, and nothing else names a color. It is made from one of the color themes in
  `crates/studio/src/themes.rs`, of which there are as many dark ones as light ones. A new one is a row
  there and a row in `docs/editor.md`.
- A dark shell, with rounded cards on it: the page, and panels on its left, on its right and
  under it. At first the files are on the left, what belongs to the open one is on the right with
  the preview at its lower end, and the output is under the page. Every panel can be dragged to another
  place, every side can be closed, and all of that is remembered. `docs/panels.md` has the rest.
- The toolbar goes over the page and the panel, and nothing in it moves when a side opens.
  Its buttons are icons, with their names in the tooltips.
- Over the page, the panel and the output is a band with tabs. The one that is seen is one with
  what is under it. What belongs to the open file, such as its zoom, is at the end of the band.
- What is done most stands out by its ink alone: **Play** is solid and bright, with no box around it.
- Color means something: red for a mistake, green for advice, and so on. The game's own
  art is the most colorful thing on the screen.
- Everything can be reached with the keyboard, focus is visible, and light and dark follow
  the system until somebody chooses.
- Affect UI is a paid kit. It is an inspiration: use none of its source, icons or logo.
- **Lumen's logo is Lucide's `sun`**, on its own and in the color of the text beside it, so
  nothing else uses that icon. Wisp, Ghost's mascot, is always drawn the same everywhere, so
  don't improvise one. Its solid mark, copied as it is, is the icon of a `.gs` file. Where there is
  room, from about 32 pixels up, it has two small arms: `resources/app/wisp` has it at rest, with
  two poses and six expressions, all with the body of the mark.

```
┌──────────────┬────────────────────────────────────────┬───────────────┐
│ ▯ ● Lumen St…│         hero.png — my-game             │     ↗ ▭ ▯ ⟲ ▶ │
│ ⌕ Search  ⌘K │ ╭ hero.png × ╮ main.gs ── − 800% + ⛶ ─╮│╭ Colors ╮─────│
│              │ │                                    │ │ ■■■■■■■■      │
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

**Where the ideas come from.** Picotron's editors open straight onto the thing itself, with
the tools around it and hardly a dialog, and keep the sheet beside the map. Godot has what
grows with a game: terrains that find their own edges, animations with names, and a panel
for what is chosen. Take how they work, never how they look: that is §3.

### Play
Runs the game that is open and shows what it prints. **Start with a process of its own**,
`lumen <folder>`, in its own window: a game that never ends or that crashes can't take
unsaved work with it. **Built:** it can also be seen in a tab, where it still has its process: it
paints without a window and sends each picture over (`live/screen.rs`, `playing.rs`). What Ghost reports is asked for as it is drawn for a terminal, and
`studio-core`'s `print.rs` takes that apart, so that the output draws the same report: the
code and its marks, what would fix it, and the calls, with a link for each place. Its errors
already have a window with *Restart* (`R`), which reads every file again.

**A window of its own is the default, and stays it**: a normal one, with the title bar and
buttons of the system, which is what Lumen makes for a game that asks for nothing. Its size,
and whether it is borderless or fills the screen, is for the game's code to say
(`window.setMode`, `setBorderless`, `setFullscreen`). The editor has no setting for these.
**The game inside the editor** is for who asks for it, with *Open games in* in the settings.

### Sprites
**Built.** It is a whole editor and not a small one: [Aseprite](https://www.aseprite.org) is what it
is measured by, and where things are is taken from it, as anybody who draws pixels knows that. What
is set about a tool is over the canvas, the colors are on the left, the tools on the right, and the
layers and frames at the bottom. The code, the icons and the look are ours. It was made from
Aseprite's manual, and nobody read its source for it.

[sprites.md](sprites.md) says what it does, its keys, and what is in its file.

- **A PNG opens and is saved as a PNG.** It can't hold layers or animations, so one that got them is
  kept as a `.sprite` beside it, which goes on to write the PNG.
- **A `.sprite` is a ZIP** with a JSON, a PNG for each drawing and a finished sheet, so that everything
  is in one file and still opens without the editor. All the frames go in a grid of equal cells, which
  is what `new Spritesheet(path, width, height)` reads.
- **Colors are colors.** There is no mode with numbered colors as in a GIF. What it is good for is
  there without one: replacing a color everywhere, using the palette's colors only, and shading
  through a row of them.
- Slices with names for a game, text, and a reference image to draw after.
- Later, as games ask for it: a layer of tiles in a sprite. Sheets of tiles are drawn as they are.

### Maps
Tiles from a sheet, several layers, stamp, erase, fill, rectangle, automatic edges between
terrains, and objects: points and boxes with a name and values, for where a player starts
or a door leads. An object whose kind is the name of a class is an instance of it in the game.

Built, with a page for the tiles of a sheet: what part of each is in the way, with corners that
are pulled, platforms, flags with names, auto tiles whose insides are painted over, as in Godot, animations, depth and
values. The sheet itself is drawn in
the editor for sprites, which keeps to its tiles and shows how one repeats.
[maps.md](maps.md) has all of it.

The classes in `objects` are what an object can be. They and what can be set, which are their public
fields, are read from the code as it is written, by `studio_core::objects`, so a game registers nothing and has no file more. The
editor draws them on the map, offers them below it and has a field for each value, and `check_game` and `lumen check` name the
objects that don't fit.

It takes from Godot that a property is painted over many tiles, collision shapes for each tile and
platforms that hold only from above, tiles that come up by chance and that a map is drawn in the order
of what stands on it; from Tiled its terrains and objects with values; from Picotron and
PICO-8 flags without a meaning of their own, and that a tile is drawn, marked and put on the map
without leaving the app. A layer can be tinted and move at its own speed, objects can be polygons and
lead to one another, and brushes are saved with the map. Not there yet, as games ask for it: drawing only
the tiles with a flag.

**Saves a format of our own**, as JSON, which `new Tilemap(path)` of Lumen reads. It was designed by
these rules:

- A person can read it, and a change to a map is a small change to its file.
- It has only what the editor makes and a game uses: which sheet, how large a tile is,
  layers as rows of tiles, and objects.
- It says which version of the format it is, and what a newer one added survives being saved.

### Sounds and music
As small as Picotron's: a few notes, an instrument with five parts and five effects, and one picture and
four knobs for whichever is open. Buttons make a coin, a jump or a laser to begin with. A song has up to
eight tracks of patterns, each with a volume and a switch, and no mixer or automation.
`docs/sounds.md` is how it is used.

A `.sound` and a `.song` hold notes and instruments, not samples. The game plays them with the same
code as the editor, so it can change a song while it plays. Cutting and fading a `.wav` is out of it for
now.

### Code
Rune's code editor with Ghost's own scanner for colors and its parser for mistakes while
typing (`ghost_lang::scanner`, `parser`, `render::Parts`), so it says what the error window
says. An error opens the file at its line. `docs/code.md` is how it is used.

It was built in three steps: writing, finding, folding, several carets,
formatting and what is wrong while somebody writes; and then what could be written, what something is
when it is pointed at, what a call takes, going to where it is made, and what a file declares. Ghost
answers those (`Checker::for_editing`), so the editor has no idea of its own of what a program means.
The third was what goes through every file: finding and replacing, renaming a symbol and finding its
references. Colors are shown at the end of the line that names them, with a picker. A result of a
search isn't edited in its list, as a press on it opens the line with the caret in it. The problems
of every file have a panel, and so has the outline, and the preview shows the pictures that a program names.

From VS Code are its keys, folding and the headings at the top. From Zed are the calm page, and problems
said at the end of their line. That the whole report opens under it is ours.

A text of up to 50 MB can be opened. One of 10 MB is drawn again in less than a frame, and
`how_long_a_large_text_takes` measures it: what goes through the whole text belongs in `Known`, which is made
once for each change, and never in a view.

### Documentation
As in Godot, all of it is in the editor, and what somebody writes leads there: F1 on a name, *Read more*
on its card, and F12 on what is not made in the game. A page has a list of what is on it, links to others,
and examples that can be copied. One search goes through everything.

The pages are Markdown and nothing else. Each is kept with what it is about, in Ghost or here,
and is as readable on GitHub. In Ghost and in Lumen a test fails when something has no entry, when an entry
is of something that isn't there, and when an example has a mistake. What an editor says while somebody
writes comes from the same entries. A game's own classes have pages too, made from how they are declared
and the `///` comments over them (`game_docs.rs` in the core), and made again as somebody writes.

### Working with an AI
Two things for 1.0, on the same tools (`crates/lumen-tools`).

**An MCP server, `lumen mcp`. Built** ([mcp.md](mcp.md)). Claude Code, Codex, VS Code and others look things up in the
documentation, check a game, play it step by step and see pictures of it, and draw sprites. It is written by hand on
standard input and output, for the version of July 2026 and those before it: the official crate would bring tokio and
opens nothing that we need. It has no tool for what every such app does itself, such as changing a text.

**A chat in Lumen Studio. Built** ([chat.md](chat.md)), in the manner of Copilot in VS Code: a panel that is out of the way until it is used, which knows
the open file, what is selected and the current errors, and shows each change to keep or to undo.

- Any number of providers: OpenAI, Anthropic, Google, Ollama, and any address that speaks the same as one of them.
- With an API key, which is kept in the Keychain and never in a game's folder. With a login where the provider allows one to
  an app like ours: ChatGPT, OpenRouter. **There is no login with a Claude account**, which Anthropic doesn't allow to other apps,
  and none with Google's: those two take a key.
- **Claude Code, for those who have it.** Whoever has a Claude subscription uses it with the `claude` on their computer, which
  the app starts without a terminal and shows in the chat (`studio-chat/src/claude.rs`). It is theirs and stays as it is: its
  own login, which the app never sees or asks for, its own way to work, and its own tools, with those of Lumen as an MCP server.
  We build no copy of it. What it does to files is noted like any change, and what can't be undone is asked for in the chat.
  What a game brings along for it, such as hooks, only runs in a folder that somebody has trusted there.
- What talks to the providers, keeps the chats and changes files is `crates/studio-chat`, which knows nothing of the window.
  `chatting.rs` in the app is its door. The official crate of Anthropic needs tokio, so the requests are written by hand on
  Rune's HTTP client. An answer is read in a thread of its own, so that it can be stopped while the server says nothing.
- Hugging Face and GitHub Copilot would allow a login too, once an app is registered with them.
- Not in 1.0: images and music that are generated, and completions while somebody types.

**A terminal in Lumen Studio. Built** ([panels.md](panels.md)): a panel beside the output, with the shell somebody has, in
the folder of the game.

- **What a terminal is comes from `alacritty_terminal`**, the crate that Alacritty and Zed stand on: it starts the shell
  on all three systems, and knows what is on its screen. Doing that ourselves needs `unsafe`, which is forbidden here.
  libghostty was looked at too. It needs Zig to build it and has no stable interface yet.
- `studio_core::terminal` is the only place that uses it. It gives out a `Screen`, which is plain lines, colours and a
  cursor, so another crate can take its place.
- Its shell, cursor and font have a page in the settings. How far it goes back and the rest are fixed, as the shell's own
  files say most of what somebody wants another way.
- There is one terminal, and it ends with its game. Several of them, with tabs, can come later.

## 5. How it is put together

```
the app               windows, panels, the Kit, input           → Rune
  └ studio-core       documents, tools, undo, commands, files   → std, ghost-lang, four of Rune's
                                                                   small crates: PNG, JPEG, ZIP and JSON,
                                                                   and alacritty_terminal for the terminal
  └ studio-chat       providers, keys, conversations and what they change → lumen-tools, and Rune's HTTP and JSON
  └ lumen-tools       what an AI can do with a game           → lumen, studio-core
  └ lumen             runs and draws the game, in a process of its own
```

**One app called Lumen Studio.** Somebody installs one thing. Opening it gives the editor, and
`lumen` on a terminal does what it does today.

- **Lumen is a part of the editor.** It is a crate that the app is built with.
  To play a game the app starts itself once more with `--play <folder>`, and is Lumen then. So
  Lumen is never missing, and a game still has a process of its own.
- **A page of the settings is about a thing that somebody uses**, such as the code editor, the terminal or games, and has all of
  it, its font too. There is no page for fonts, and none for what is left over.
- **The app has nineteen icons to choose from.** Ten are the logo in another light, and nine are Wisp, whose outline never changes.
  The bundle keeps the first.
- The settings can name another `lumen` to run games with, for whoever works on it.
- **A game that is given to others is made of the small `lumen`**, which is a second program in the
  app. `lumen build` copies the program it is into the game, so with everything in one program every
  game would carry the editor. It is also what `lumen` on a terminal is: the installer puts it there.
- **A game is made for every system from one computer.** The app has the small `lumen` of Windows and
  Linux in it, in `players`, and the one for the Mac is for both processors. `build.yml` builds them, and plays on
  Windows and Linux what a Mac has made for those. A Mac app has to be signed, which only a Mac does.
- **Building has a window of its own**, as the first of those in `windows.rs`. They all show the same `App`. The build
  goes on without its window, and says of each file how much is written.
- **A panel, and the game that is played in a tab, can have a window too**, with the frame of the system. `Panels`
  remembers where the panel was, so closing its window puts it back, as in Godot. `follow_windows` opens
  and closes what the layout asks for. What scrolls or has the keys belongs to one window: `App::in_window` does it in the
  right one, and a command that shows something brings the main window to the front.
- **A `.lumen` file can be opened again**, which extracts the game to a folder.
- **The engine, `studio-core`, the tools for an AI, the `lumen` program and the app are crates of one workspace**: one version, one
  commit of Rune, one release. `package.sh` makes what is downloaded, for each release, and
  `package_test.sh` tries it. The app is only packed for Macs, until it is tried on more than
  that. Nothing is signed by a developer whom Apple or Microsoft know yet.

- **`studio-core` has no interface**, so that all of it is tested without one: a list of
  strokes in, a file out.
- **Undo keeps what changed**, such as a rectangle of pixels before and after.
- **Everything is a `Command`** with a name, a shortcut and whether it can be used now. The
  palette, the menus, the menu bar of a Mac and the tooltips are made from that one list.
- **Saving can't lose work:** write beside the file, then rename, as Lumen's
  `filesystem.write` does. Unsaved work is also kept aside for after a crash.
- What the editor keeps for itself, such as open tabs, goes in the system's folder for
  settings, never in the game's.
- `unsafe` is forbidden, and dependencies are few and each used from one place, as in
  Lumen. Pin **the same commit of Rune** as Lumen, or two of them are compiled in.
- Messages follow Ghost's rules: lower-case, "can't", code in backticks.

## 6. What Lumen may have to add

Nothing is added to the engine that is only for the editor.

| What | For | When |
|---|---|---|
| A `Tilemap` that reads our format of a map, and draws only what is seen, and moves a box among what is in its way. | Maps. Useful without an editor. | **Built** |
| Reading a `.sprite`: its sheet, and its animations by name and with their speeds. Until then a game reads the PNG that is written beside it. | Sprites | **Built** |
| Taking a changed file into the game that runs, as `lumen --watch`, and a way for the editor and the game to talk (§8). | Hot reload. Useful with any editor. | **Built** |
| `lumen:editor`, for panels that a game makes (§8). | Values that are changed while it runs | **Built** |
| A game that sends its pictures to the editor and hears of the keys and the mouse from there. | The game inside the editor | **Built** |
| `Particles`, which Lumen moves itself and draws in one batch. Its editor shows them live, with a curve for size and a gradient for color over their life, and stores them in a `.particles` file. Turbulence, trails, and other particles where one ends. | Fire, smoke, sparks, fireworks, and sprites as particles. | **Built** |
| Reading a `.font`, which is JSON with a picture of each character. Lumen makes a TrueType of it and reads that as any other, so a text looks the same in every program. | Fonts that are drawn in the editor | **Built** |
| Finding the way over a map, done by Lumen itself and not by each game in Ghost. In a battle of `70_rts` it was the largest part of the time that the game's own code takes. | Units and enemies that go around what is in their way: `Tilemap.findPath()` in pixels and for a box of any size, and `PathGrid` from cell to cell ([pathfinding.md](guides/pathfinding.md)). | **Built** |

## 7. What is taken from Defold

[Defold's editor](https://defold.com/manuals/editor/) has a shell much like this one: files on
the left, the page, properties on the right, the console under it. This is what it has that we
didn't, from its manual as it was in December 2026. All of it was agreed to.

| What it does | What it is here | When |
|---|---|---|
| Tabs, and little room between things | Tabs over the page, which look and work as in VS Code, and a tighter shell | **Built** |
| [Hot reload](https://defold.com/manuals/hot-reload/): a changed file is run again in the game that runs, which keeps what it has, and `on_reload` is called | Saving a file changes the running game, see §8 | **Built** |
| A field to type into under the console, which works in the call that is stopped | A line under the output that runs Ghost in the running game: `player.health = 100;` | **Built** |
| [Search in all files](https://defold.com/manuals/editor/), with the results beside the console | The same, as a panel beside the output, which also replaces | **Built** |
| Two pages beside each other | For a map and its code, or any two files, beside or under each other | **Built** |
| Changed Files: what is new, changed or gone since the last commit, with its difference | Marks in the tree on files that are new, changed or in conflict, and on their folders. The difference is for Git's own tools | **Built** |
| [The tile map](https://defold.com/manuals/tilemap/): Space shows the tiles over the map, Shift picks a tile or a block of them from it, X and Y flip the brush, and Z turns it | X, Y and Z are the same. Space moves what is open, as everywhere here, and the tiles are under the map. | **Built** |
| Outline: what is in the open file, with an eye to hide a part | The layers of a sprite are in its timeline. **Built.** The functions of a file have a panel, and so do the objects of a map | **Built** |
| New files from templates in the project | Files of every kind from the buttons over the tree, its menu, a new tab or the palette, without templates of a project | **Built** |
| Breakpoints, stepping, and what each name holds | Later. Ghost's machine has nothing to stop at yet. | After 5 |

## 8. A game that is changed while it runs

**Built.** Save a file, in whichever app, and the game that runs has it, with the player where they
were. The *Game* panel shows what the game has while it does, and changes it. Neither
needs the game to be inside the editor.

**What Godot does, and what this does.**

| Godot | Here |
|---|---|
| *Synchronize Script Changes*: a saved script is read again, and objects keep their values | The same, for every file, picture and sound, and without anything to switch on |
| `@export` puts a variable of a script into the inspector, with a control for its type | Every variable is in there without a word of code: a switch for a boolean, a number that is dragged or typed, text |
| The *Remote* tree shows the nodes of the running game, and changes are lost when it ends | The variables of each file, and what is in them. **What was changed is kept in the code** with one button, also after the game has ended. |
| `@tool` scripts and `add_dock` put panels into the editor, which run in the editor | `lumen:editor`: a panel is made in the game, by the game's own code, and runs there. A mistake in it can't hurt the editor. |

**The rule of a reload:** what was changed is run again, and everything else keeps what it has.

- Ghost goes through a file one statement at a time. A function or class that is written differently
  takes the place of the old one, so whatever has kept it, such as a timer, has the new one. An
  instance has the new methods, and new fields with what they start with.
- A `let` that is written differently gets its new value. One that is not keeps what it has.
- If a file has a mistake, nothing changes. The report is in the output and the game goes on.
- A line that only runs when the game starts, such as in `load()`, is named, as playing again is
  the only way to see it.
- A game that wants to know has a function `reloaded(files)`.
- Shaders and fonts are read again like pictures. A shader keeps the numbers that the game sent it.

**Panels that a game makes:**

```ghost
import "lumen:editor";

editor.panel("Player", (panel) => {
    panel.slider("Speed", player.speed, 0, 400, (value) => { player.speed = value; });
    panel.toggle("Can't be hurt", player.isSafe, (value) => { player.isSafe = value; });
    panel.show("Steps", player.steps);
    panel.button("Back to the start", () => { player.restart(); });
});
```

There are also `number`, `text`, `choice`, `color` and `group`. The function is called again some
times a second, so that the panel shows what is true. The editor draws it, in our look. Without the
editor, `editor.panel` does nothing, so it can stay in a game that is given to others.

**Keeping a change in the code.** Ghost knows where the value of a variable is written, as in
`speed = 100;` in a class. Lumen finds which variables a panel's control changed, so a slider can be
kept as well. The editor writes `150` where it says `100`, if it still says that, and nothing else in
the file. What was worked out has no such place, and can't be kept. A button does something and
sets no value, so there is nothing to keep of it. Playing again begins with the code, and forgets
what was not kept.

**How they talk.** The editor waits at an address on this computer, which only the game that it
starts is told, in `LUMEN_EDITOR`. They send each other lines of text there, as what the game prints
is the game's own. A game that is played with an older Lumen just runs.

## 9. In which order

Each phase ends with something that is useful on its own, and with a check.

| Phase | What | Done when |
|---|---|---|
| **0. Try it** | A window on Rune with our `Kit`: sidebar, page, panel, both themes, and a field, a list and a menu in it. | Beside the error window it looks like the same app. It builds on macOS, Windows and Linux, and starts quickly. |
| **1. A home for a game** | Open a folder, the files, the palette, new game, Play with its output, pictures and sounds shown, settings. | A game made in VS Code is nicer to run from here than from a terminal. |
| **2. Sprites** | The sprite editor | The hero of a new example was drawn in it, and is in the game without a line changed. |
| **3. Maps** | The map editor | The map of `60_rpg` is one of ours, is changed, is saved, and works in the game. |
| **4. Sounds and code** | The editors for sounds, music and code | A small game is made from an empty folder without leaving the app. |
| **5. Together** | The game inside the editor as a choice (its own window stays the default), which is **built**, and what the first games showed was missing | |

Phases 0 and 1 are built. It opens a game, shows its files as a tree or by type, colors its
code, sets its Markdown as pages, zooms its pictures and plays its sounds. It makes a new game,
runs one and shows what it prints, and a report leads to its line. One palette finds files,
commands and games. What is set, and which games were open, is kept in the system's folder.
The files that are open are tabs, which are there again next time. Files are made, renamed, moved
and thrown away in the list, several at once and with the keyboard as in VS Code, and what names them
follows ([files.md](files.md)). The menu of the list has the groups and names of VS Code, and each kind
of file has an icon of its own.
A game is changed while it runs, by saving a file or in the panel (§8).

What the editor says follows what other editors say: names of commands, tools and panels are those of
VS Code, Unity, Godot and macOS where they have one, in title case, and settings and fields are in
sentence case. A name of our own needs a reason. The files use the same names as the screen and the
modules: a tileset has `autoTiles`, and a filter a `resonance`.

The editor for sprites is built as well. Phase 2 is done when the hero of a new example was drawn in
it, which nobody has done yet: of `examples/70_rts`, only the flag was. The editor for maps is built too, the ones for
sounds and music, the one for code and the documentation. The island of that example, its tilesets, its sounds and its
march were made in them, and its [tutorial](tutorials/rts.md) goes through these editors, from an empty folder to
the finished game. Fonts are shown as a game draws them ([fonts.md](fonts.md)),
and fonts of pixels are drawn in an editor of their own ([pixel-fonts.md](pixel-fonts.md)). The one for code indents as the file does or as the settings say, writes the
imports that a name needs, and has quick fixes for names ([code.md](code.md)). Stop has the keys of
VS Code, ⇧F5, as ⌘. opens the quick fixes there too.

**New versions install themselves**, from 1.3 on ([editor.md](editor.md#updates)). The app trusts what `install.sh` trusts: the connection to
GitHub, and the checksums that are in the same release. Once the app is signed with a name, the signature of a new one should be checked too.

**Next, after 1.3: games that a Mac opens without a warning.** A game that somebody downloads is blocked until they allow it in *System
Settings*, as *Build Game…* signs it without a name, and Steam takes no game that Apple hasn't checked. So whoever makes one chooses their certificate (*Developer
ID*) once, and *Build Game…* signs with it, has Apple notarize the app and staples the answer to it. Without one it stays as it is. To find out on a
real Mac: whether the machine code that Ghost makes needs `com.apple.security.cs.allow-jit` there. Lumen Studio itself needs the same
(finding 7 of the [audit](design-audit.md)), and both need a membership in Apple's Developer Program.

Sprites come before maps because a map needs tiles, and code comes late because everybody
has an editor for it already.
