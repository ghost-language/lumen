# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

This is Lumen: an engine that runs games written in Ghost, and Lumen Studio, an app for making them. *Lumen*
alone is the engine, also in what somebody reads: a game runs with Lumen, and a file is opened in Lumen Studio.
Only beside the logo and in the menu bar of a Mac the app is *Lumen* for short.

- `crates/lumen` is the engine, and all that the `lumen` command does with a game. **Its own `CLAUDE.md` is about it**;
  what follows here is about all of it, and about the app.
- `crates/lumen-tools` is what an AI can do with a game, whoever asks: `list.rs` tells it which tools there are, `Tools`
  uses one by its name, and `mcp.rs` offers them to other programs as `lumen mcp`. A new tool needs an entry in `TOOLS`, an arm
  in `Tools::call`, a row in `docs/mcp.md` and a test in `crates/lumen-cli/tests/mcp.rs`. What it answers is read by an
  AI, so an error says what to do instead. A game that it plays follows `lumen::steps`.
- `crates/lumen-cli` is the `lumen` program: the engine's command with `mcp` added. It has the tests that need the program.
- `crates/studio` and `crates/studio-core` are Lumen Studio. `docs/plan.md` is its plan, with what was
  decided, the order to build in, and how far it is. Read it first, and keep it true.
- `docs/design.md` has the design guidelines: Apple's, and what they mean here. Read it before you change anything that is seen,
  and go through the list at its end when you are done. `docs/design-audit.md` has what doesn't follow them yet.
  `docs/style-guide.md` has the exact colors, sizes and distances, `docs/component-guide.md` the parts to build with, and
  `docs/copy-guide.md` the words. Look there before you make a new one of anything.
- `docs/papercuts.md` has the small things that cost time while games are made with Lumen. Add one when you meet it, also in the
  middle of something else, and tick it off when you fix it.
- `.claude/skills/lumen-ui` is how those guides are held to. **Use it for whatever is seen, read or pressed**, also in a small
  change and in a review. Its `check.sh` measures every scene (`crates/studio/src/tests/consistent.rs`), `look.sh` takes the same
  pictures each time, and `press.sh` uses the app without a window. What was wrong before is in `consistent/known.txt`, which only
  gets shorter. A scene in `SCENES` is what makes all of this see something new.
- `docs/` has what people read, `examples/` games to look at and to test with.

All crates have one version, and get Ghost and Rune at the commits that the `Cargo.toml` at the top names.

## Commands

```bash
cargo run -- examples/60_rpg             # open a game in the editor
cargo run -p lumen-cli -- examples/60_rpg    # only play it
cargo test -p lumen -p lumen-cli -p lumen-tools
cargo test -p studio -p studio-core
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
make check                               # those, and every example without a window
```

To build with a Ghost that is being worked on, beside this repository, without changing `Cargo.toml`:

```bash
cargo --config 'patch."https://github.com/ghost-language/ghost".ghost-lang.path="../ghost/crates/ghost-lang"' build
```

Cargo writes that into `Cargo.lock`, so don't commit it then.

Take a picture of the window without having one, and look at it, after changing anything
that is seen. Do it in both themes:

```bash
cargo run -- --snap window.png --settle --theme dark --size 1200x760 --scale 2 --scene picture examples/60_rpg
```

That is Rune's `tooling`, a feature that is on unless the app is built to be given to somebody
(`--no-default-features`). `--list-scenes` says which scenes there are (`SCENES` in `app.rs`), and `--tree tree.json`
writes where everything is. `docs/error-window.png` and `docs/error-window-light.png` are
what it has to look like.

## Where things are in Lumen Studio

- `crates/studio-chat` talks to language models, and has no interface: `provider.rs` has who can be added, `speak/` the three
  ways they are spoken to, `agent.rs` the turns of a conversation, `hands.rs` what a model can do to a game and how it is
  undone. `claude.rs` is for Claude Code, a program that somebody has already: it is started as it is and tells the same `Event`s.
  Never touch its login, and never build what it does itself. `chatting.rs` in the app is what the window knows of it. Tests talk to a server on this computer: none may
  ever ask a provider.
- `crates/studio-core` knows of games and their files and has no interface. Documents,
  tools, undo and file formats go here, with tests. `pack.rs` is a file with others inside, as a map has its tileset, and
  `lumen::resource` the same for a game. A file is one thing with all it needs: nothing writes a second one beside it. A path goes
  on into a file (`town.map/tilesets/ground.tiles`), so read with `pack::read` and write with `pack::write`. Such a file is
  JSON with the others under `files` at its end, so that git can merge it; the ZIP of before is only read.
- `crates/studio` is the app. `app.rs` is its state and what can be done to it,
  `view/` the toolbar, page, panels and dialogs, `parts.rs` the small things they are made of, and
  `files.rs` reads what is shown.
- `tabs.rs` has the files that are open: which one is seen, and how each was left. `App` asks it,
  and `view/tabs.rs` draws it. Files can be seen beside each other, each page with tabs of its own:
  `studio-core/pages.rs` says where the pages are, `view/pages.rs` draws them and takes what is dropped.
  One page has the keys. `Tabs` answers about the page that is *meant*, which is that one unless
  `App::within` says another: so drawing, `poll` and answers from threads go through `within` or `on_any`,
  and a handler for a wheel or a pointer that only passes by is wrapped in `on_page`. A press needs
  neither, as it gives its page the keys first. Read a size with `cx.layout_size_in(&app.tabs.scope(), …)`,
  as a key stands once in each page. What is about all files that are open asks `every()`, not `all()`.
- `studio_core::panels` has which panels there are and where each one is, which is a part of the settings.
  `docks.rs` says which have something to show now, and opens the sides; ask it (`is_in_sight`, `reveal`) and never
  a side. `view/panels/mod.rs` draws the groups, their tabs, and where one that is dragged would go; what is in a
  panel is in a file of its own there. A new one needs an entry in each of the three, and in `docs/panels.md`.
- `outside.rs` has the images that are open in another app: it writes them to a folder of the app, looks whether they were
  saved, and takes them back as one step. `sheets.rs` looks whether the image a tileset was copied from has changed (`Source`).
- `previewing.rs` is what the preview has beside what is open: its camera, its ground, and the file
  that a program names. `view/panels/preview.rs` draws it.
- `commands.rs` has everything that can be done from anywhere, once. The keys, menus, tooltips,
  the palette and the settings' page of keys are made from it.
- `view/splash.rs` is the welcome screen: the page of a window without a game, as the app starts, and over the last game for those who reopen it. Its picture
  is `resources/app/splash/sunset-clouds.png`, pixel art that is never drawn at another size. `CREDITS.md` beside it says whose it
  is, and so does *About* in the settings: its license asks for that.
- Lumen is a crate that the app is built with. `studio_core::run` runs a game as a process of its own: the
  app itself, started again with `--play`, which `main.rs` hands to `lumen::cli`, and `studio_core::print` reads what
  it prints: lines, and Ghost's reports. It asks for the colours of a terminal and takes the
  drawing apart. If Ghost draws them another way (`render/drawn.rs` there), look here.
  `view/report.rs` draws one, and `report.txt` and `problems.txt` are real ones, for pictures and
  tests, with `^` for the letter that begins a colour.
- `windows.rs` has the windows beside the main one: a build, the settings, the game, and panels that were taken out. It also
  has the system know what the main window shows and where it was.
- `view/settings.rs` has a page for each thing, in a window that `App::open_settings` opens. A new setting is a field of `Settings` in
  `studio_core`, a row there, and a word in `Page::words` so that it is found.
- `studio_core::resources` is what the panel *Resources* shows: the groups, which are the folders that Lumen knows, a row for each
  resource, which can be several files, and what each uses. `resources.rs` in the app finds that in the thread of `checking.rs`
  and has what is done to a resource: made, and its class named. A game that isn't laid out is seen as files.
- `studio_core::library` has the packs in `library/`: how a ZIP or a folder gets there, what is in one, how large a frame
  is, and how a file becomes a resource, with its line in `documents/credits.md`. `library.rs` in the app reads them in threads and has
  what is chosen, and `view/library.rs` draws a pack's page and the dialog. A pack is a folder that is open like a file (`is_pack`). Nothing
  in it is a part of the game: no list of files, build or watch may go into one (`lumen::folders::left_out`).
- `studio_core::organize` plans how a game with folders of its own goes into Lumen's, and `organizing.rs` asks and does it, as `Moves`
  that are made and undone at once. What names a file that moves is `studio_core::moves`'s to find, for one file as for all of them,
  also in paths that are put together (`Built`).
- `explorer.rs` is what is done to files in the list of them: made, renamed, moved, copied, thrown
  away. `undoing.rs` undoes that: whatever changes files from the list says so with `note_moved` or `note_made`. `studio_core::moves` finds what names a file, and writes it anew. Whatever keeps the path of an open file has to hear of it in `Shown::goes_to`.
- `terminal.rs` is the shell in the folder of the game: when it starts, and which keys and presses it gets. What is on its
  screen is `studio_core::terminal`'s to know, the only place that uses `alacritty_terminal`. `view/panels/terminal.rs`
  draws it, and `boxes.rs` beside it the signs that lines are made of. While it has the keys, Control and a letter are the shell's. A
  test only ever starts `/bin/sh`, and `terminal.txt` is what is on the screen in a picture.
- `new_tab.rs` is the page of a new tab, which stands in `Tabs` under a path that no file can have (`is_own`).
- `menus.rs` makes the menu bar of a Mac from the commands, and the menu of a text. A new command belongs in one of its menus,
  which a test holds it to: what is done to the open file in *Editor*. A name says what will happen now (`name`), and never *Toggle*.
- `tiles.rs` is a tileset that is open, a `TilesEditor`. It has its image as an `Editor`, that of a sprite, which draws it in
  the mode *Draw*. `sheets.rs` is all that is done with images of tiles, `maps.rs` which tilesets are in a map, beside it or lent
  from another tab, and `saving.rs` writes one that is inside of a file into that file.
- `updating.rs` looks for a new version of the app, downloads it in a thread, and has it put in place when the app ends or is
  restarted. `studio_core::update` knows which version is newer and exchanges the apps, and has no connection. It only looks by itself in
  an installed app: no test may ask GitHub. `package_test.sh` tries it with the real app and `--update`.
- `objects.rs` has the classes of objects: those in `objects` that extend `Object`, each an `ObjectClass`. An object is what is placed on a map.
  `studio_core::objects` reads them and their public fields from the programs, also from broken ones, and holds maps to them for
  `check_game`. Where a game has what, and how it is found by its name, is `lumen::folders`'s to say, for the app as well. They are
  found in the thread of `checking.rs`, with the first frame of each sprite. `view/map/objects.rs` has what a map shows of them.
- `sound.rs` reads and plays the open sound, in a thread, and `studio_core::wave` measures it.
- `song.rs` is a `.song` or a `.sound` that is open, a `SongEditor`: a sound is a song with one track and
  one pattern. What it is, what it sounds like and how it is written is Lumen's (`lumen::synth`), so a
  game plays the same as the editor. `song/document.rs` has its undo, `song/desk.rs` plays it,
  `song/presets.rs` and `song/make.rs` have the instruments and the sounds to begin with, and
  `song_act.rs` everything that can be done to one, with its keys and the piano of letters.
  `view/song.rs` draws it. Each part of an instrument is one picture (`view/song/screen.rs`) and exactly
  four knobs. That is on purpose: a new part has four as well, and a mixer or automation is too much.
- `camera.rs` is how large a preview is drawn and which part of it is seen, and `timeline.rs` the same for what goes by
  in time, as notes do. Both are a `View`, and know nothing of Rune. `view/viewport.rs` gives every `View` the wheel, the
  trackpad, the drags, the keys and the buttons, so that they are the same everywhere: whatever can be zoomed or panned
  is a `Sight` there, and hears nothing of a wheel by itself.
- `page_act.rs` is all that is done to a text that is seen as a page, which is a table of data or a document. The text stays the only truth: `studio_core::table` reads
  it as rows and columns and answers changes to the text, so undo, saving and the source know nothing of tables. `App::text` is the text that is
  seen as code, and `App::page` the one that is seen as a page. `view/table.rs` draws it with Rune's `EditableGrid`.
- `writing.rs` is a page of Markdown that is written on, which each `.md` is when it isn't seen as its source. `studio_core::blocks` reads the text
  as blocks and answers each change as a whole new text, of which only the difference is written, so the text stays the only truth here too. Each block
  is a field of its own (`Row`), known by a number that it keeps, and `Writing::take` has the fields follow. `view/writing.rs` draws it with the
  sizes of `view/document.rs`, which still draws the pages of the documentation, and tables, pictures and HTML on this one. ⌘B, ⌘I and ⌘K are about
  words while somebody writes (`page_act::is_for_words`), and the app's everywhere else.
- `view/keys.rs` is what makes something work without a pointer: `turns`, `presses` and `roams`. Whatever can be pressed is
  `.focusable(true)`, and `tests/keyboard.rs` finds what isn't. Tab is never a shortcut. `tests/heard.rs` finds what is
  too small to press, and what is chosen without VoiceOver hearing it.
- The colours of code come from `studio_core::code` for Ghost, which uses Ghost's own scanner,
  and from Rune's highlighter for the rest.
- `text.rs` is a text that is open, a `TextEditor`: Rune's `TextEdit` holds the text, the carets and what
  can be undone, and `Known` what was found out about the text as it is, once for each change. What is
  done to a text without a window is in `studio_core::code`, each in a file of its own.
  `text_act.rs` has everything that can be done to one, with its keys. `finding.rs` finds and replaces,
  and `searching.rs` does so in every file of the game, in a thread, with `studio_core::code::look_through`.
  `view/code.rs` draws it: whatever lies over the text is placed with the layout of the same frame.
- `checking.rs` looks for what is wrong, in a thread, with Ghost's `Checker` and
  `lumen::modules::describe`, which knows what the `lumen:` modules have. Problems move with the text
  until it has looked again.
- `suggesting.rs` has what is suggested, what a name means and what a call takes. A thread keeps one
  `Checker::for_editing` and answers, and `studio_core::code::answer` puts the question. An answer is
  used only if it is still about what is at the caret: `App::names`, `card` and `call` say so, and
  `view/suggesting.rs` draws nothing else.
- `docs.rs` has the documentation as the app shows it. The pages are put together in `lumen_tools::docs`: Ghost's
  (`ghost_lang::reference::PAGES`), Lumen's (`lumen::modules::PAGES`) and those about the app, both from `docs/`. They are Markdown, and tests hold
  them to what they are about. Ghost's are in its own repository, so correct one there. `studio_core::docs`
  puts them in order, searches them and follows their links, and `view/docs.rs` draws the first page and the
  others. A page is open in a tab like a file, as `docs:` and its place.
- `view/document.rs` sets a page of Markdown, in the manner of Tailwind's typography.
  `pictures.rs` has the pictures in it.
- `Zoom` in `view/mod.rs` is how large the interface is drawn, as the settings or the system say. Everything else is in points
  that know nothing of it.
- `theme.rs` has every colour, letter size and radius, taken from Lumen's error window. It
  makes the `Kit` that Rune's widgets read. Nothing else names a colour,
  but for the picture of a new game. `SLIDE` there is how a side opens, and nothing moves for longer.
  What somebody reads or goes through lands at once: a list of rows gets `instant_changes()`, or Rune
  has its rows arrive like the lines of a chat, and another page gets `parts::at_once`. Everything in a page does so by itself
  (`body` in `view/page.rs`), and so does whatever hears a wheel: a picture that grows more slowly than the grid over it looks broken. `tests/motion.rs`
  films the window and holds it to that.
- `app_icon.rs` has the icons that the app can have, from `resources/app/icons`. Each `.png` there is its `.svg` at 512, and
  `graphite.png` is `resources/app/lumen.svg`. A new one needs both, and a line in `ALL`. Wisp's have the outline of
  `resources/app/wisp/wisp.svg`, which a test compares: only light and material differ.
  `show` is about the app while it runs, and `keep` gives the app on the disk of a Mac the same one. The Dock has a picture of
  its own of an app that isn't running, so it loads `resources/app/dock-tile`, the one part in Objective-C: `package.sh`
  compiles it into the app, and `package_test.sh` tries it where a release is built.
- `resources/app/wisp` has Wisp as it is drawn from about 32 pixels up: at rest, its poses `wave` and `cheer`, and its
  expressions. Its body and its eyes at rest are those of `ghost-mark.svg`, which stays the one for smaller sizes. Use these
  files as they are, and never draw another.
- `fonts.rs` has the four fonts that can be chosen. The one of the interface and the one of code are
  the two that Rune's window knows (`Family::Sans` and `Family::Mono`); the output's and the terminal's are named. Code
  is drawn with `look.code`, what is printed with `look.output` and the terminal with `look.terminal`, never with `CODE`.
- `kinds.rs` says which icon and colour each kind of file has, by its ending. Whatever shows a file asks it, so that a
  file looks the same everywhere. A new kind needs a row there.
- `icons.rs` has the icons, which are Lucide's with lines 1.75 thick. `sun` is the logo and
  is used for nothing else. `ghost-mark` is Ghost's own: never draw it another way.

## Rules

- The folder is the project. The editor adds no file to a game that the game couldn't have had
  without it.
- Rune and Ghost are pinned once, in the `Cargo.toml` at the top. Every crate of Rune has the same commit,
  or two of it are compiled into one program.
- `unsafe` is forbidden. Add no dependency without asking.
- Affect UI is an inspiration and a paid kit: use none of its source, icons or logo. Don't
  improvise Wisp, Ghost's mascot: its drawings are in `resources/app/wisp`.
- Lumen Studio follows Apple's Human Interface Guidelines on every system. What is different on purpose is in `docs/design.md`,
  under *Where Lumen differs*. Whoever makes something different asks first.
- Messages say "can't", and quote code in backticks.
- Nothing is drawn over what somebody makes. Its buttons are in the toolbar.
- What is in the toolbar stays where it is when a side opens or closes, on the way too. Each
  button is drawn once: `toolbar.rs` has the one that hides the files, and lies over the window.
- A view is made afresh for each change, so nothing in it may read a file.

In Rune's layout a child doesn't shrink unless it is told to (`shrink`, `grow` or
`truncate`), text stays on one line until `wrap`, and what scrolls needs `min_h(0.0)` on the
columns around it.
