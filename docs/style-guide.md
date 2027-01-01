# Style guide

What things in Lumen Studio look like: colors, letters, sizes, distances, pictures and motion.

[design.md](design.md) has the rules and why. This page has the exact values, so that nobody has to guess one.
[component-guide.md](component-guide.md) says how each part of the interface works, and [copy-guide.md](copy-guide.md) how it is worded.

All sizes are points. A name such as `CARD` is a constant in `crates/studio/src/theme.rs`, unless another file is named. **Use the
name, not the number.** Where the app does something else than this page, the page is right and the app is to be corrected.

## The look in short

- A dark or a light shell, with cards on it. The page is the largest, and what somebody makes is the most colorful thing in the window.
- Everything else is gray. Color is only there where it means something.
- Few sizes of letters. Weight and strength of the gray make the order.
- Thin lines, small corners, hardly a shadow. Only what floats has a soft one.
- One bright button at most.

## Color

Nothing outside `theme.rs` and `themes.rs` names a color. A view gets a `Look`, and takes from it what it means: `look.muted`,
`look.red.ink`. The values here are of *Lumen Dark* and *Lumen Light*, as they are seen on a page. Other themes have others.

### Text

| | Dark | Light | Contrast | For | Not for |
|---|---|---|---|---|---|
| `ink` | `#e8e8e8` | `#1f1f1f` | 15.0, 16.5 | Titles, values, what is chosen or pressed | Whole paragraphs |
| `prose` | `#c7c7c7` | `#3d3d3d` | 10.9 | Long text, such as the documentation and answers in the chat | Labels, buttons |
| `soft` | `#a6a6a6` | `#636363` | 7.6, 6.0 | Labels, headings over a list, names that aren't chosen, icons of tools | What explains |
| `muted` | `#828283` | `#747474` | 4.8, 4.7 | What explains, units, counts, hints in a field, tabs that aren't seen, icons at rest | A label or a value |
| `faint` | `#565657` | `#bababa` | 2.5, 1.9 | Decoration, and what is off | Any word that somebody needs |

`muted` is the weakest that a word can have. It keeps 4.5:1 on every surface of a theme, and `faint` doesn't.

### Surfaces

From the back to the front:

| | Dark | Light | For |
|---|---|---|---|
| `shell` | `#0e0e10` | `#f8f8f8` | The window, the band with tabs, the status line, columns inside a page: tools, colors, values |
| `page` | `#141416` | `#ffffff` | Every card on the shell, bars with options, and the inside of a field |
| `block` | `#222225` | `#f7f7f7` | The ground around a picture, a map or a letter, and code in a text |
| `raised` | `#1b1b1e` | `#ffffff` | What is in front: menus, dialogs, buttons, the tool that is chosen |

- In the dark, what is in front is lighter. In the light, both are white, and the line and the shadow keep them apart. So always use
  `look.raise()` for what is raised, which has them, and never the color alone.
- A group of rows on a dialog or a page is `look.group()`, filled with `hover`. It is flat: no line around it, and no shadow.
- Never put a card on a card. What needs an order inside a card gets space, a line or a group.

### Fills and lines

They are the ink, very thin, so they fit on each surface.

| | Dark | Light | For |
|---|---|---|---|
| `hover` | ink at 4.5% | ink at 3% | Under the pointer, and the ground of a group |
| `select` | ink at 8% | ink at 5.5% | What is chosen, and what is held down |
| `line` | ink at 8% | ink at 6% | Between rows, around cards, under a band |
| `edge` | ink at 18% | ink at 16% | Around what can be typed in or changed, and the track of a switch that is off |

### Colors that mean something

| | Dark, and its back | Light, and its back | Means | Never |
|---|---|---|---|---|
| `red` | `#ff8a7a` on `#421f1f` | `#c52e11` on `#fde9e5` | Wrong, or destroys something | To make something stand out |
| `amber` | `#f4bf75` on `#3a2f22` | `#9a5b00` on `#fdf1dc` | Asks for attention: a warning, changed on the disk | An error |
| `green` | `#7dcf9f` on `#25332d` | `#1e7a47` on `#e4f1ea` | Right, new, or running | The main button |
| `blue` | `#7cc3fe` on `#212d39` | `#0a6fc2` on `#e0f2ff` | Chosen, has the keys, a link | A button |
| `purple` | `#c59cf6` on `#2f273b` | `#7f42c4` on `#f4ebfc` | Only a kind of file, or of name in code | A state |
| `cyan` | `#76d1ec` on `#203138` | `#0e7490` on `#e1f4fa` | Only a kind of file, or of name in code | A state |

- Each is a `Tint` with two parts. `ink` is for letters, icons and rings. `back` is the ground of a notice, and only `ink` of the same tint goes on it.
- On a ground of `ink` itself, such as a badge, letters have the color `page`. Never white: on the light blue of the dark theme that has 1.9:1.
- Color is never the only sign. An icon, a letter or a shape says the same.

### Kinds of things

Each kind of file has one icon and one color everywhere: in the list of files, on a tab, on the *New Tab* page and in the dialog that
makes one. `kinds.rs` decides.

| Kind | Tint | Tile |
|---|---|---|
| Sprite, font | `amber` | `ORANGE` |
| Picture, tileset | `green` | `GREEN` |
| Map | `cyan` | `TEAL` |
| Sound | `purple` | `PURPLE` |
| Song | `red` | `RED` |
| Particles, documents, sources | `blue` | `BLUE` |
| Program in Ghost, plain text | `soft` | `BLUE`, only for *New File* |

The others, such as a license or a shader, are in `kinds.rs` too.

A **tile** is a white icon on one of nine strong colors: these six, and `GREY`, `SLATE` and `BLACK` for what has no color of its own. It is
the same in light and dark. Tiles are 20 in a list, 28 on a card and 52 over the name of a dialog, all from `look.solid()`. They are
for things to choose from and for the head of a dialog. A tool or a button never has one.

### Colors on what somebody makes

A mark that lies on a picture or a map can't trust any theme, as the picture can have every color. Draw it in white with a black line
around it, so that one of the two is always seen. Only here, and for words
on the picture of the welcome screen, a view may use `Color::WHITE` and `Color::BLACK`. The ground behind what is transparent is
`look.checks`, in two grays.

## Letters

Inter for the interface, JetBrains Mono for code. Use these styles and make no others.

| | Size | Weight | Line | For |
|---|---|---|---|---|
| `HERO` | 20 | 600 | 26 | The name under the picture of a dialog or of an empty page |
| `PAGE` | 15 | 600 | 20 | The name of a page in the settings |
| `BRAND` | 14 | 500 | 18 | The name beside the logo, and nothing else |
| `PART` | 13 | 600 | 20 | A part of a settings page |
| `TITLE` | 13 | 500 | 20 | The title of a row that is chosen, of a report, of an empty view |
| `BODY` | 13 | 400 | 20 | Everything that has no other style here |
| `BUTTON` | 12.5 | 500 | 18 | Words on a button |
| `HEADING` | 12 | 500 | 16 | The heading of a section in a panel or over a list, in `soft` |
| `SMALL` | 12 | 400 | 16 | What explains, the status line, values and names in a narrow panel |
| `KEY` | 11 | 400 | 18 | Shortcuts |
| `BADGE` | 10.5 | 600 | 16 | The one word on a badge |
| `CODE` | 12 | 400 | 20 | Code and paths inside the interface, in JetBrains Mono |

- **A new view needs `BODY`, `SMALL` and `HEADING`,** and seldom more. If something should stand out, make it `ink` first, then 500, and larger last.
- Weights in the interface are 400, 500 and 600. Nothing is lighter. Italic is only for a tab that is just looked at.
- A line in the interface stays one line and ends with "…". What explains can wrap.
- Long text is at most 680 wide, about seventy letters. It has 15 on 26 and headings of its own, from `style()` in `view/document.rs`.
- **What people read as code uses their font:** `look.code` in the editor, `look.output` for what a game prints and `look.terminal`
  in the terminal. They choose its size (10 to 20) and the height of its lines (1.2 to 2.2), so nothing may count on 20 points for a line.

### Numbers

- A number that changes while somebody looks is in `CODE`, or has digits of one width. Inter's own don't: its 1 is narrower than the others.
- Give it a fixed place, so that nothing beside it moves. The zoom in a toolbar is 46 wide for this reason.
- A unit is in `muted`: 32 px, 240 ms, 80%. The number is `ink`.
- In a list of facts the numbers end at the right.

## Distances

**2, 4, 6, 8, 12, 16, 20 and 24.** If none seems right, take the nearest smaller one.

| | Where |
|---|---|
| 2 | Between buttons of one group in a toolbar |
| 4 | Between a title and what explains it, around the rows of a menu |
| 6 | Between the cards of the window (`EDGE` in `view/mod.rs`), between a tab's name and its close button |
| 8 | Between an icon and its word, between two buttons, beside the words in a row or a field, from a heading to what it is over |
| 12 | Beside everything in a panel, in a group and in a bar. Between a label and its value |
| 16 | Between two sections without a line, around a card with a lot in it |
| 20 | Between the parts of a dialog |
| 24 | Beside everything in a dialog and on a settings page. Between two groups there |

- **In a panel, words begin 12 from its side**, all of them under each other: headings, labels, rows. A row that can be pressed has its
  fill 4 from the side, and its words 8 further in.
- **In a dialog** 24 is free on each side, and 8 between the buttons at its foot.
- **In a section** with a line around it or over it, 8 is free over and under what is in it, and 12 beside it.
- Inside a button of Rune's kit there are 11 beside the words, which is Rune's and stays so.
- A long page has free room under its last line, so that it can be scrolled up.

## Heights

| | Height | |
|---|---|---|
| Row in a narrow panel: values, layers, outline | 24 | Words in `SMALL` or `CODE` |
| Row in a list: files, menus, results, facts | 28 | Words in `BODY` |
| Row to choose from, with a tile or a picture of 20 | 32 | |
| Row with a control in it | The control, and 8 over and under it | 44 in the settings, 48 in a dialog |
| Button or field in a bar or a panel | 24 | |
| Button in a toolbar or at the foot of a dialog | 28 | |
| Field in a dialog | 32 | |
| Toolbar, and the bar with options of a tool | 38 | `TALL` in `view/toolbar.rs` |
| Band with tabs, and every head or foot in a panel | 35 | `HEAD` |
| Status line | 24 | `FIELD` in `view/sprite.rs` |

What can be pressed is never less than 20 × 20, also if its picture is smaller.

A dialog is 480 wide, one that only asks 400, and the settings are 780 × 580. All of them get narrower in a small window, and scroll inside.

## Corners

| | Radius | For |
|---|---|---|
| `CARD` | 10 | Cards of the window, dialogs, the palette, a card that floats on code |
| `BLOCK` | 9 | A box inside a card: a group, a report, a notice, code in a text |
| `CONTROL` | 7 | Buttons, fields, menus, rows that can be pressed, tools |
| `ROUND` | 6 | A tab, a row in a menu, a small button inside another part |
| | 4 | What is 20 or smaller: colors, keys, marks on a picture |
| | Half its height | Switches, dots, and what is a pill |

- **What is inside is never rounder than what it is in.** Take the next smaller one of these: a card has 10, a group in it 9, a field in that 7,
  and a color in a field 4.
- A picture that touches the side of a card is cut off with the card's corners, at all four.
- What fills the whole width of a card, such as a band or a row of a table, has no corners.
- A tile is as round as 27% of its size.

## Lines and shadows

- A line is 1 thick and has the color `line`. `look.rule()` lies between two rows, `divider()` in `view/sprite.rs` stands between two groups of
  buttons, 16 tall with 4 beside it.
- A line is **between** things: there is none over the first or under the last. In a group it begins where the words begin.
- Around something that can be typed in or changed on the shell or a page is `edge`.
- There are two shadows and no third:

  | | Dark | Light | For |
  |---|---|---|---|
  | `look.lift()` | 1 down, 2 soft, black 40% | black 5% | Raised buttons, fields, the tool that is chosen |
  | `look.float()` | and 8 down, 24 soft, black 45% | black 12% | What lies over the window: menus, dialogs, cards on code |

  Both have a ring of half a point, which is their edge. So what has a shadow gets no line as well.
- Behind a dialog the window is darker: black at 50%, or at 20% in the light. A menu doesn't darken anything.

## Icons

- They are [Lucide](https://lucide.dev/icons/)'s: lines of 1.75 on a grid of 24, with round ends. They get thinner with their size, and nobody corrects that.
- One is added to `icons.rs` under a name that says what it means. The same drawing never has two names, and one name never two meanings.

| Size | Where |
|---|---|
| 12 | In a button of 20, an arrow that opens something |
| 14 | Beside words, on a tab, in a button of 24 |
| 16 | Alone in a button of 28, tools, in a dialog's list |
| 18 | The logo in the toolbar, and in the box of an empty view |
| 62% of its tile | On a tile |

- At rest an icon is `muted`, beside a word that can be pressed `soft`, and `ink` when it is chosen or under the pointer. Only the icon of a file has a color.
- An icon stands in the middle of the first line of its words, not of all of them.

## The logo and Wisp

- **Lumen's logo is `icons::LOGO`, a sun**, drawn with lines like every icon. It has the color of the words beside it: `ink` in the window,
  white on the picture of the welcome screen. Nothing else uses this sun, not even for light or weather.
- Its sizes are 18 with `BRAND` and 32 with `HERO`. Never fill it, turn it, or give it a color, a shadow or a ground. The app icons have it in other
  light, and are the only place for that.
- **Wisp is Ghost's mascot, and is always the same.** From about 32 pixels up use the files in `resources/app/wisp` as they are: at rest, waving,
  cheering, and with six expressions. Below that `ghost-mark` is the one, which is also the icon of a program in Ghost.
- Don't draw another Wisp, change its outline, put one together from parts, stretch it, or make one of pixels.
- Wisp isn't in the way of work. Its place is an app icon, or a page where nothing is to be done.

## Pictures

- **Pixel art is drawn with hard pixels**, and in whole steps from 100% up, so that all its pixels have the same size. It is never made soft.
- The picture of the welcome screen has 1320 × 600 pixels for 660 × 300 points. It is cut off where there is less room, and never scaled.
- A picture that isn't ours has its author and license in a `CREDITS.md` beside it, and in *About* if the license asks for that.
- Around what somebody makes is `block`, and nothing is drawn over it but marks for what is being done.
- A small picture of a file keeps its shape, and has a corner of 4.

## Motion

| | How | Constant |
|---|---|---|
| A side opens or closes | 0.2 seconds, without a bounce | `SLIDE` |
| A menu, a dialog or the palette | There at once, or within `SLIDE`. Fades when it goes | |
| A list, a page, a tab, a folder, what is found | At once | `at_once` in `parts.rs`, `.instant_changes()` |
| What is zoomed or moved, the grid and marks over it, and everything else in a page | At once, all of it together | `body` in `view/page.rs` and `viewport::listen` do it |
| Under the pointer | At once, and 0.1 seconds to go | Rune does this |
| A switch or a choice | Within `SLIDE` | |
| A scroll bar, where the system hides it | Goes after 0.75 seconds, within `SLIDE` | `view/across.rs` |

- **Nothing moves for longer than `SLIDE`**, and nothing bounces. `tests/motion.rs` films the window and allows no more than 250 milliseconds until all is still.
- What somebody waits for can move until it is there: a bar, or the edge of a selection. It is small, and stops with the work.
- With *Reduce Motion* nothing slides. It fades, or is just there.
- A game's own picture in a preview may move. The interface around it doesn't.

## States

| | How it looks |
|---|---|
| At rest | No fill. An icon is `muted`, a name `soft` |
| Under the pointer | `hover` as a fill, an icon becomes `ink` |
| Held down | `select` as a fill |
| Chosen in a list | `select` as a fill, its name in `TITLE` and `ink` |
| One tool or tab of several that is chosen | Raised, with `look.raise()`, and `ink` |
| A button that is turned on | `select` as a fill, and `ink` |
| A switch that is turned on | Its track is the lower color of `GREEN`, in light and dark |
| A picture that is chosen | A ring of 2 in `blue.ink`, with 3 free between them |
| Has the keys | A ring of 1.5 in `blue.ink`, outside a control, and inside a row or a cell (`RING`) |
| Can't be used | The whole thing at 50%. It keeps its place, and nothing happens under the pointer |
| Wrong | `red.ink` for the words beside it, with an icon |
| Will take what is dragged | `blue.ink` at 16% as a fill, with a line of 1.5 |
| In a window that isn't in front | The toolbar at 50%, and what is chosen as in a list that doesn't have the keys. What somebody makes stays as it is |

Chosen and focused are two things: a row can be both, and then has the fill and the ring.

## Light, dark, contrast and size

- **Look at each change in both.** A color that was only tried in the dark is often too weak in the light.
- **With *Increase Contrast*** `Look` gives stronger values by itself: `muted` becomes `#a8a8a9` or `#575757` with at least 7:1, `faint` gets 4.5:1, `line` 2:1,
  `edge` 3:1, and the fills `hover` 1.25:1 and `select` 1.6:1. A view does nothing for it, as long as it takes every color from `look`. So never make a color weaker with `.alpha()` for a word or a line that is needed.
- **The interface can be twice as large.** All sizes grow with it, so the window then has room for as little as 640 × 420. Text gets shorter and
  columns scroll. What isn't needed there, such as the name of the window, goes away first.
- **Another theme** gives four surfaces, one ink, six tints and the colors of code, and `Look` makes everything else from them. A new one is a row in
  `ALL` in `themes.rs`, and there are as many light ones as dark ones. If a color can't be read, `Look` corrects it for the interface, but not in code.
- A view therefore never asks which theme it has. If it needs to know whether that is dark, the color belongs in `theme.rs`.

## Before a change is done

- [ ] Every color comes from `look`, and means what this page says.
- [ ] Every letter has a style from the table.
- [ ] Every distance is 2, 4, 6, 8, 12, 16, 20 or 24, and words begin at one line down the panel.
- [ ] Rows and controls are 24, 28 or 32 tall, and can be pressed on at least 20 × 20.
- [ ] Corners have a name, and what is inside isn't rounder than what it is in.
- [ ] There is one bright button at most, and space was tried before a line, and a line before a box.
- [ ] A thing has the same icon and color as everywhere else.
- [ ] Nothing moves for longer than `SLIDE`, and what is read is there at once.
- [ ] It was looked at in *Lumen Dark*, *Lumen Light* and one other theme, with *Increase Contrast*, at 200%, and at 640 × 420.
