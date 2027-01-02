# Papercuts

Small things in Lumen that cost time again and again while games are made with it. None of them stops anybody, and together they
hurt. Write one down when you meet it: what happens, what it costs, and what would be better. Tick it off in the change that
fixes it.

What doesn't follow the design guidelines is in the [design audit](design-audit.md), and what is broken belongs in an issue.

**Each was tried** with Lumen 1.3.0 on 1 January 2027, by reviewing two larger games and writing a small one, unless it says otherwise.

## Objects on a map

- [x] **1. The kind of an object is only text.** A game has to ask for `"foe"` and look up which class that is. In one game this
  link is written again in about 20 files. Nothing says so if a kind is misspelled: nobody asks for `"fo"`, so nothing appears.
  *Do:* let a game say which kinds there are, offer them in the field *Kind*, and have `check_game` name the objects that have another.
  *Done:* the classes of the game are the kinds (see *Classes for objects* in [Maps and tiles](maps.md#classes-for-objects)).
- [x] **2. The values of an object are only text too.** The editor doesn't know that a foe takes `health` and that it is a number, so
  `helth` is kept and never read.
  *Do:* take the values, their types and their defaults from the same place as the kinds, and show a field for each.
  *Done:* from the public fields of the class.
- [x] **3. An object is a point, a box or a polygon, and not what will stand there.** Whoever places a foe or a chest doesn't see its size, or
  whether it fits behind the tree.
  *Do:* draw the first frame of the sprite that belongs to the kind, and keep the shape for what has none.
  *Done:* from the sprite with the name of the class, or from its `static sprite`.

## Files of a game

- [ ] **4. A test can't be in a folder of its own.** Paths count from the file that imports, and then from where the program
  starts. So `lumen tests/main.gs` doesn't find `"app/player"`, and each game keeps a `tests.gs` beside its `main.gs`.
  *Do:* `lumen test`, which runs `tests/` without a window and counts paths from the folder of the game.
- [x] **5. A game can't be checked from a terminal.** `ghost check` doesn't know the modules of `lumen:` and reports each import.
  Only the tool `check_game` of `lumen mcp` does, and that is for an AI.
  *Do:* `lumen check`, with the same answer.
  *Done:* there is one.
- [ ] **6. A game can't ask which files it has.** `filesystem.getDirectoryItems()` only sees the save folder, and answers an empty
  list for `resources`. So a test can't go through all maps, and a game keeps a list of its sounds by hand.
  *Do:* the same for the files of the game, as `readAsset()` is to `read()`.
- [ ] **7. Code that several games share has to be copied.** Cameras, settings and saved games were written anew in each, and a mistake
  that is fixed in one stays in the others. Ghost can't install packages yet, and a module of Lumen can only be written in Rust.
  *Do:* decide whether Lumen gets modules written in Ghost, as Ghost's own `ghost:http` is, or waits for packages.
  *So far:* `lumen:scene` is written in Ghost, and has scenes, objects and a camera. Settings and saved games are left.
- [ ] **8. A new game is one file.** *New Game* and `create_game` offer `main.gs`, empty or with a square, and nothing shows how a
  larger one is put together.
  *Do:* a start with folders, a title, a pause and a saved game.
  *So far:* a new game begins with a scene, and the template *Player* has a map, an object and a sprite in their folders. A title, a
  pause and a saved game are left.
- [ ] **16. A class that is renamed leaves its objects behind.** The kind of an object is the name of its class, and *Rename Symbol*
  only looks at programs. `lumen check` names the objects that are left, and each map has to be changed by hand.
  *Do:* rename the kind in all maps with the class.
  *So far:* renaming an object under *Resources* does. *Rename Symbol* doesn't yet.

## While a game runs

- [ ] **9. A wrong key in `keypressed()` is never noticed.** `key == "Enter"` is never true, as the key is `"Return"`.
  `keyboard.isDown("Enter")` is an error, which is good, but it doesn't say what the key is called.
  *Do:* answer "did you mean `Return`" there, and have the checker look at what `key` is compared with.
- [ ] **10. The 33rd sound isn't played,** however important it is. A game with many of them has to count, and to choose which ones
  to stop.
  *Do:* a priority for a `Source`, so that the least important one makes room.
- [ ] **11. A shader counts in pixels of the window.** An effect that should stick to the map needs the camera, its zoom and the scale
  of the screen sent to it. Whoever forgets one sees it drift, and often only on another screen.
  *Do:* give `paint()` the position in the canvas as well, with what was translated and scaled taken out.
- [ ] **12. A shader reads one image.** To change between two, such as summer and autumn, both have to be in one picture.
  *Do:* let `send()` take an `Image`.
- [ ] **13. On a Mac, `setGrabbed()` does nothing.** The system can't hold the pointer inside a window. A game that scrolls at the edges
  has to lock the pointer, and to move and draw one itself. (From the page of `mouse`, and a game that does it. Not tried here.)
  *Do:* do that in Lumen, so that `setGrabbed()` means the same everywhere.

## Working on Lumen and with it

- [ ] **14. A build on Linux fails after minutes** if `libudev-dev` is missing, with a message about `pkg-config`. The README says
  so, but a long way after the command.
  *Do:* say it before the command, and add a `lumen` for Linux to the releases, which have only those for Macs.

## In Ghost

- [ ] **15. A field can't be set by its name.** `ghost:reflect` tells which fields a class has, for "a saved game that is read back into
  them", and there is no way to do that: `object["health"] = 3` is an error. Each class writes its own `restore()`.
  *Do:* a function in `ghost:reflect` that sets one, with the rules for types and private fields.

## Looked at, and fine by now

- A limit for frames: `lumen.setTargetFps()`.
- Pictures without a window or a GPU: `play_game` of `lumen mcp` takes them.
