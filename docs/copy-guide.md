# Copy guide

Every word that Lumen Studio says, and how to choose the next one. [design.md](design.md) has the principles, under *Words*.
This is how they are carried out. How words look is in the [style guide](style-guide.md), and what each part of the
interface takes is in the [component guide](component-guide.md).

When you write something new, go through this in order:

1. Is it in the [word list](#word-list)? Use that word.
2. Does the app say something like it already? Say it the same way.
3. Does Apple have a word for it? If not, what do VS Code, Unity, Unreal and Godot call it?
4. Read it aloud. If you wouldn't say it to somebody beside you, write it again.

## Voice

Plain, short and friendly. The app says what is so and what can be done, and then it is quiet.

| Yes | No | Why |
|---|---|---|
| Saves one second after your last change. | Automatically persists modifications after an idle period. | Short words, and what somebody sees |
| `hero.png` already exists. | Oops! That name is taken. | No jokes when something went wrong |
| Your changes will be lost if you don't save them. | Are you sure? | Say what happens |
| A pixel font that you draw yourself, one character at a time. | Create stunning custom typography. | Say what it is, don't sell it |

- Speak to the person as *you*. The game is *your game* where it matters whose it is, and *the game* otherwise.
- The app never says *I* or *we*, and uses the present: "opens", not "will open".
- Use *can't*, *isn't* and *don't*, never *cannot* or *is not*.
- One thought in each sentence. If there is an *and* in the middle, try two sentences.
- American spelling: *color*, *gray*, *center*.

## Names

| Name | What it is | Notes |
|---|---|---|
| **Lumen Studio** | The app | In every sentence. Never *the editor* or *the IDE* |
| **Lumen** | The engine | A game *runs with Lumen*, and a file *is opened in Lumen Studio*. |
| **Ghost** | The language | Code is *written in Ghost*. Never *GhostScript* or *Ghost lang* |
| **Wisp** | Ghost's mascot | Never speaks. Named only where its icons are chosen |

The app is *Lumen* for short in two places only: beside the logo, and as the title of its menu in the menu bar of a Mac. The
item in that menu is *About Lumen Studio*.

Names of others are written as they write them: *Aseprite*, *Tiled*, *Claude Code*, *GitHub*, *macOS*.

## Capitals

| Title Case | Sentence case |
|---|---|
| Commands and menu items: *Split Right* | Settings: *Show welcome screen* |
| Buttons: *Don't Save* | Labels of fields: *Tile size* |
| Tools: *Magic Wand* | Headings of a group: *New games*, *App icon* |
| Panels and pages of the settings: *Code Editor* | Lines that explain, tooltips that are a sentence |
| Tabs, segments and choices in a menu: *New Window*, *Color Dodge* | Errors and notes |
| Titles of dialogs that are named after their command: *New Sprite* | Titles of dialogs that are a question |

In Title Case, small words stay small unless they are first or last: *a, an, and, as, at, by, for, from, in, into, of, on, or,
the, to, via, with*. *Go to File*, *New Layer via Copy*, *Reveal in Finder*. The second half of a word with a hyphen has a capital:
*Pixel-Perfect*.

What Lumen, Ghost or a file calls something stays as it is, also at the start: `update()`, `main.gs`.

## Punctuation

- **A sentence ends with a full stop**, wherever it is shown: under a setting, in a dialog, in an error, in a bar over a file.
- **A name or a count doesn't:** a command, a label, a heading, *No results*, *3 files*, *Loading…*.
- **"…"** is one character. It has two meanings: a command needs something more from somebody, or something is still going on.
- **Apostrophes are straight**: can't. So are quotes, but the app hardly needs them.
- **Backticks** are around code, names of files and whatever somebody typed, in errors and notes: "`hero` already exists."
  Not in a title, a label or a list, and not where the name is drawn in the code font.
- **A dash** (—) is only in the title of a window: *player.gs — My Game*. In a text, use a full stop, a comma or a colon.
- No exclamation marks. A question mark is only in the title of a dialog or of a request.
- No *e.g.*, *i.e.* or *etc.* Write *such as*, or leave it out.
- No emoji.

## Numbers and units

| | Written | Notes |
|---|---|---|
| Size of an image | 32 × 32 | A real ×, with spaces. *px* only if it isn't clear: 16 × 16 px |
| Size of a map | 50 × 50 tiles | |
| Percent | 100% | No space |
| Angle | 15° | No space |
| Everything else | 240 ms, 0.91 s, 112 bpm, 12 pt, −4.0 dB | A space before the unit, and always the short form |
| Below zero | −4 | A real minus where it is shown. Somebody types a hyphen |
| Files | 1 byte, 999 bytes, 1.5 kB, 2.3 MB | `size_words` writes them |
| Counts | 1 file, 3 files | Never *file(s)* |
| Place in code | Line 12, Column 5 | In a sentence: "at line 12 of `player.gs`" |

Use digits, also for small numbers. In a sentence a unit is a word: *Built 2 files in 3.1 seconds*.

## Keys

| | On a Mac | On Windows and Linux |
|---|---|---|
| Written | ⇧⌘Z: signs, nothing between them | Ctrl Shift Z: words, with a space between them |
| Order | ⌃ ⌥ ⇧ ⌘ | Ctrl, Alt, Shift |

- The app makes these from the command. Never write a shortcut into a text of the app by hand.
- Keys that have a word are written with it in a sentence: *Enter*, *Escape*, *Tab*, *Space*, *Delete*, *Shift*. Not
  *Return*, *Esc* or *Del*.
- You *press* a key, *hold* one while you do something else, and *type* a text.
- With the pointer: *click*, *double-click*, *right-click*, *Shift-click*, *drag*. You *point at* something
  and don't *hover* over it, but for the setting *Documentation on hover*, whose name people know.

## Commands and menus

A command is a verb, or a verb and what it is done to: *Trim Sprite*, *Merge Down*, *Split Right*. A thing that is opened can be
only its name: *Settings…*, *Command Palette*.

- **Name the thing if the command can be seen away from it.** The palette shows it among all others, so it is *Delete Layer*. In a
  menu of that layer, *Delete* is enough.
- **"…" only if the command needs something more** before it does its work: a name, a size, a file. *Canvas Size…*,
  *New Sprite…*, *Build Game…*. Not if it opens a panel or a page: *Documentation*, *Show Problems*.
  *Check for Updates…* has it all the same, as in every app on a Mac.
- **Show and hide says which.** *Show Grid* while it is hidden, *Hide Grid* while it is seen. A list that must have one name for
  both, such as the shortcuts, says *Show or Hide Grid*. *Play* and *Restart* work the same way: *Play or Restart*.
- **A mode has one name and a checkmark:** *Onion Skin*, *Wrap Lines*, *Tiled Mode*.
- **A button that stays pressed is called what it is:** *Grid*, *Match Case*, *Use Regular Expression*.
- **Never *Toggle*.**
- **Two directions are two commands:** *Comment Line* and *Uncomment Line*, *Undo* and *Redo*, *Next Tab* and *Previous Tab*.
- Say what it does for somebody, not how it is called inside: *Show Suggestions*, *Show Parameters*, *Show Documentation*. What VS
  Code calls these still finds them in the palette.
- What makes something is *New* and the thing: *New Layer*, *New Map…*. What puts something into a list that already has a place
  for it is *Add*: *Add Track*.

The menus are **File, Edit, View, Go, Game, Editor, Window** and **Help**, and each has one word.

| Menu | Has |
|---|---|
| *File* | New, open, save, close. *Open Recent* ends with *Clear Menu* |
| *Edit*, *View*, *Go* | Changing, what is seen, and moving to a file, a symbol or back |
| *Game* | Play, stop, build |
| *Editor* | What can be done to the kind of file that is open. It is always there |
| *Window*, *Help* | The windows of the app; *Lumen Studio Help*, the documentation, the welcome screen |

*Undo* says what it undoes, with the name of the command: *Undo Delete Layer*. So each step has a name in Title Case.

The menu of a thing leaves out what can't be done, has no shortcuts, and ends with what deletes something.

What depends on the system says so in its own words: *Reveal in Finder*, *Reveal in File Explorer*, *Open Containing Folder* on
Linux. *Move to Trash* is *Move to Recycle Bin* on Windows.

## Buttons

- A button says what will happen: *Create*, *Convert*, *Import*, *Replace All*. If a text beside it names the action, it uses the
  same word: "Convert it to edit it here." has *Convert*.
- One or two words, three if a second thing would be unclear: *Discard Changes*, *Keep My Changes*, *Reload from Disk*.
- Never *Yes* or *No*. *OK* only where there is nothing to decide.
- *Cancel* leaves everything as it was. *Done* closes something that already did its work. *Close* closes a tab, a panel or a
  window.
- *Choose…* opens the system's dialog for a file or a folder.
- The button with ⋯ is *More Actions*. It has no "…", as it only opens a menu.

## Tooltips

At most 75 letters.

| On | Says | Example |
|---|---|---|
| An icon | Its name, and its shortcut | *Play ⌘R* |
| Something with a name | What the name doesn't say, or nothing | "Steps through the selected palette colors" |
| A knob | Its value, and what it does | "−4.0 dB. The volume of the track. Double-click to reset." |
| What is cut off | All of it | |

## Fields and settings

A label is a noun, or a few words, in sentence case and without a colon: *Name*, *Location*, *Tile size*, *Letter spacing*. It
stays when something is typed. The gray text inside a field is an example or a default, never the label.

A setting says what is so when it is on: *Reopen last game*, *Format on save*, *Show welcome screen*. Never "Don't…",
*Enable* or *Disable*, which make somebody think twice.

**The line under it** is there only if the name leaves a question. It is one sentence with a full stop, and says one of these:

| It says | For example |
|---|---|
| What the app does then | *Auto save*: "Saves one second after your last change." |
| What it leaves out | *Format on save*: "Skips files with syntax errors." |
| What is so either way | *Show output when a game prints*: "Errors always show it." |
| What the number counts | *Tab size*: "Spaces for each level." |

It begins with the verb, *Shows*, *Adds*, *Keeps*, and not with "This setting". *Word wrap* and *Indent guides* need none.

## Dialogs

| Part | Rule | Example |
|---|---|---|
| Title that asks | A whole question, with the name of the thing | *Do you want to save the changes to slime.sprite?* |
| Title that makes something | The command, without "…" | *New Tileset* |
| Second line | Only if it adds something. One sentence | "Your changes will be lost if you don't save them." |
| Buttons | The verb of the title | *Don't Save*, *Cancel*, *Save* |

For something new, the second line says what it is, for somebody who has never made one: "A map with tile and object layers."

**A bar over a file** says what happened in one or two sentences, and its buttons are the ways on: "This file has changed on disk,
and you have unsaved changes." has *Reload from Disk* and *Keep My Changes*.

## Errors, problems and warnings

Say what happened, then what to do next, if there is something to do.

| Yes | No |
|---|---|
| Can't open `town.map`: it was made with a newer version of Lumen Studio. | Error: unsupported format version 4 |
| `hero.png` already exists. | File name invalid |
| Enter a name. | Name is a required field! |
| Can't export the map: an image of 20000 × 16 pixels is too large. | Export failed |
| No game is open. | There is no game |

- What can't be done begins with *Can't* and the verb of the command. Then a colon, and why. Not *Couldn't*, *Failed to* or
  *Unable to*.
- Never blame: not *you entered* or *invalid*. Never *please*, *sorry* or *oops*.
- What is wrong in a field is told at the field and says what is allowed: "A name can't start with a dot."
- **In code**, a reason is written as Ghost writes its own: it begins small and has no full stop, so that it can go after a colon.
  Whatever shows it as a sentence gives it the capital and the full stop. Nobody writes either by hand.

Lumen Studio shows Ghost's reports as Ghost wrote them. Don't say them again in other words.

| Word | Means |
|---|---|
| **Error** | Something failed: a game that stopped, a file that can't be opened |
| **Problem** | What the check found in code. The panel is *Problems* |
| **Warning** | A problem that does no harm, such as an import that isn't used |

## Empty views

| Where | Says | Example |
|---|---|---|
| A panel or list that somebody fills | What goes there, and the button or the way to begin | "No layers yet. Click + to add one." |
| One that fills by itself | A title, and a line about what will be there | *No Changes*, "Files edited in the chat appear here." |
| A search | *No results*, always, and nothing else | |
| A check that found nothing | *No problems found* | |
| What needs something else first | What is missing | *No game is open*, *No object selected* |

Never leave it blank, and never write *Nothing to show*.

## In progress and done

| | Form | Example |
|---|---|---|
| Going on | The verb with *-ing*, and "…" | *Starting…*, *Loading…*, *Finding references…* |
| Its turn comes later | | *Waiting…* |
| Done, in a note | The verb in the past, and what | "Exported `hero.wav`.", "Replaced 12 in 3 files." |
| Done, as a state | One word | *Finished*, *Stopped*, *Copied* |

- Use the verb of the command: *Export* is *Exporting…* and then *Exported*.
- Don't say *successfully*, and don't tell what can be seen. A file that is in the list now needs no note.

## Chat and AI

- It is **the chat**. What answers is **the model**, or its name. Not *the AI*, *the assistant*, or *the bot*. **Agent** is
  only the name of the mode, beside *Plan* and *Ask*.
- Who offers a model is a **provider**. What opens it is an **API key**.
- Say plainly what it does: "Edits files and plays your game. You review every change." Not *magic*, *smart*, *powered by* or
  *thinks for you*. No ✨.
- A request for permission is a question with the thing in it, *Play the game?*, and has *Allow* and *Skip*. A wider one says how
  wide: *Allow in This Chat*, *Always Allow Playing*.
- A step has two forms, for while and after: *Reading* and *Read*, *Editing* and *Edited*.
- *Keep* and *Undo* are for what it changed. *Restore Checkpoint* goes back to before a message.
- Before the first message, say where it goes. Near the place where one is written, say that answers can be wrong: "Answers can be
  wrong. Check what matters."
- Say where something is kept with the name the system has for it: *the Keychain* on a Mac, *Credential Manager* on Windows, *the
  keyring* on Linux.

## For VoiceOver

- A label is a name and not a sentence: *Volume*, *Hide Layer*. What it does is its help.
- It says what it is, not what it looks like, and never its role: *Play*, not *Play button* or *Triangle*.
- What is in a row of equal things says which one: *Hide Layer Shadow*, *Close player.gs*.
- A value is its own part and isn't written into the label. A pop-up button has no such part, so its label has both: *Key: C*.
- What needs explaining is in the tooltip, which says nothing that the name has said already.

## Documentation

`docs/` is for somebody who wants to get something done. The same words, and more room.

- A page begins with one or two sentences: what it is, and the quickest way to begin. No heading before them, but the title.
- A heading is in sentence case and says what is done there: *Rename a symbol*, *Zoom and pan*.
- Write *you*, and begin with the verb: "Press F2 to rename a symbol everywhere it is used in the game."
- What is on the screen is in *italics* and exactly as it is there: *New Game…*. A way through menus has arrows: *Settings →
  General*, *Help → Welcome*. Keys are plain. Code and files are in backticks.
- Shortcuts are in a table, for a Mac. The first lines of the page say once: "On Windows and Linux, use Ctrl instead of ⌘ and Alt
  instead of ⌥." Only what is different gets a column or a note of its own.
- Every program can be run as it is. A picture shows what the text is about, and says in its text what it shows.
- An entry in the reference begins with what it does: "Draws a filled rectangle."
- Pages in `docs/` say what is there, never what is planned. That is in `plan.md`.

## What to avoid

| Not | But |
|---|---|
| *simply*, *just*, *easily*, *of course* | Leave it out |
| *powerful*, *seamless*, *beautiful*, *robust*, *next-level* | Say what it does |
| *utilize*, *perform*, *in order to*, *functionality* | *use*, *do*, *to*, and what it does |
| *user* | *you*, or *players* for who plays the game |
| *invalid*, *illegal*, *fatal*, *abort* | What is wrong, and *stop* |
| *currently*, *at this time*, *any more* | *now*, *no longer*, or nothing |
| *Unlock* for what you can do now, *Supercharge*, "It's not a tool. It's a studio." | Nothing, or one plain sentence |
| Three of something because it sounds good | As many as there are |

## Word list

One word for each thing and each action. If something isn't here, add it with the change that brings it.

### Things

| Use | For | Not |
|---|---|---|
| **game** | The folder with `main.gs` | project, workspace |
| **resource** | What a game is made of, such as a scene, an object or a sprite. One can be several files | asset |
| **scene**, **object**, **script** | A place of the game, somebody or something in it, and code that others use | level, prefab, component |
| **document** | A page of Markdown in the group *Documents*, and nothing else | |
| **file** | Whatever is in it. A page in *Documents* is the only one that is a document | asset |
| **folder** | | directory |
| **pack** | A download with art or sounds, in the *Library* | asset pack, bundle |
| **package** | A `.lumen` file | archive, bundle |
| **tab** | An open file | |
| **split** | One of several areas for files, side by side | pane, group, column |
| **panel** | *Resources*, *Outline*, *Output* and the others | pane, tool window, view |
| **sidebar** | *Left Sidebar*, *Right Sidebar* | dock, side |
| **bottom panel** | The area at the bottom, with panels in it | drawer, console |
| **shortcut** | Keys for a command | hotkey, key binding |
| **theme** | Light or dark. **Color theme** is one with a name | skin |
| **image** | A file, or what is drawn in it | picture, bitmap, texture |
| **sprite** | A `.sprite` file: layers, frames, animations | |
| **layer** | Also in a map: **tile layer**, **object layer** | level, plane |
| **frame** | One moment of a sprite | cell, step |
| **cel** | One layer in one frame | cell, keyframe |
| **animation** | A named run of frames | tag, clip, sequence |
| **palette**, **color** | | swatches, colour |
| **selection**, **slice** | An area chosen now; one with a name that stays | region |
| **tile**, **tileset** | | tile set, tile sheet, atlas |
| **auto tiles** | Tiles that pick their own edges. *Auto Tiles* as a name | terrain, autotile, wang set |
| **map**, **object**, **value** | A `.map`, what is placed in it, what it carries | property |
| **object** | Somebody or something in a scene, and the resource with its class. Where both are meant at once, that one is *the class* | entity, actor, prefab, node |
| **collision**, **flag**, **depth** | What a tile has | solid, tag, z-index |
| **sound** | A `.sound` file, or any sound in a game | sound effect, SFX, audio |
| **song**, **track**, **pattern**, **note** | A `.song` and its parts. A **clip** is a pattern placed on a track | tune, channel, region |
| **particles** | A `.particles` file. In the text: *an effect* | particle system, emitter |
| **font**, **character** | A `.font` you draw, and one sign in it | typeface, glyph |
| **kerning**, **pair** | The space between two characters of a font, and two characters that have their own | |
| **output** | What a game prints | console, log |
| **report** | What Ghost says about an error | stack trace |
| **symbol** | A name in code: a function, class or variable | identifier |
| **suggestion** | What is offered while you type | completion, IntelliSense |
| **cursor** | Where you type | caret |
| **pointer** | What the mouse moves | mouse cursor |
| **chat**, **message**, **model**, **provider** | | conversation, prompt, AI, vendor |
| **build** | What *Build Game…* makes for players | export, bundle, artifact |
| **editor** | The view for one kind of file: *the map editor* | designer |

### Actions

| Use | For | Not |
|---|---|---|
| **New** | Making something | Create |
| **Go to** | Showing another place, and changing nothing: *Go to Line…*, *Go to Frame…* | |
| **Insert** | What goes in where the cursor is: *Insert Line Below*. Also the button of a text for a sprite | |
| **Create** | The button that ends a dialog for something new | OK, Make |
| **Add** | Putting one more into a list | Append |
| **Delete** | What is inside a file, and is gone then: a layer, a note | Erase, Remove |
| **Move to Trash** | A file or folder | Delete |
| **Remove** | Taking something off a list, while it is still there or can be had again: a provider, an attached file | Delete |
| **Clear** | Emptying something that stays: *Clear Output*, *Clear Menu* | Reset, Empty |
| **Reset** | One thing back to its usual state: *Reset Font Size* | Clear |
| **Restore** | Something back that was there before: *Restore Checkpoint*. Also *Restore Defaults*, as everywhere | Revert, Roll Back |
| **Discard Changes** | Losing what wasn't saved | Revert, Don't Keep |
| **Open**, **Close** | A game, file, tab, window or dialog | Launch, Dismiss, Exit |
| **Show**, **Hide** | What can be seen or not | Toggle, Display, Enable |
| **Turn on**, **turn off** | A setting, in a text | Enable, Disable |
| **Play**, **Stop** | The game, a sound, an animation | Run, Launch, Kill |
| **Restart** | *Play* while the game runs | Reload |
| **Reload** | Reading a file again: *Reload from Disk*. *Reloaded* also when a running game takes a change. A list is *refreshed*: *Refresh Files* | |
| **Build** | Making a game for players | Export, Package, Compile |
| **Export**, **Import** | Another format out of a file, or into one | Load |
| **Convert** | Turning a file into another kind | Migrate, Upgrade |
| **Choose** | Picking one of several, in a text or on a button | Browse, Pick |
| **Select** | Marking what the next command is for | Highlight |
| **Find** | In the open file, or a symbol: *Find in Files* | Look up |
| **Search** | The panel, and any field that narrows a list | Filter, Query |
| **Replace**, **Rename**, **Duplicate** | | Substitute, Clone |
| **Expand Selection**, **Contract Selection** | | Grow, Shrink |

## Before the words are done

- [ ] Each word is one of the list, or was added to it.
- [ ] It has the right capitals, and a full stop only if it is a sentence.
- [ ] Every "…" stands for something that is still needed or still going on.
- [ ] The button, the title and the step in *Undo* use the same verb.
- [ ] An error says what to do next, if there is something to do.
- [ ] The tooltip, the label for VoiceOver and `docs/` use the same name.
- [ ] It fits at 640 × 420.
