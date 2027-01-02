# Component guide

What the interface of Lumen Studio is made of: which parts there are, when to take which, and how each one behaves.

[design.md](design.md) has the rules and why. [style-guide.md](style-guide.md) has the colors, letters, heights and distances, and [copy-guide.md](copy-guide.md) the
words. This page doesn't repeat them.

Files are named from `crates/studio/src`. `Button`, `Menu`, `Slider` and the like come from Rune's kit, and get their look from the `Kit` in `theme.rs`. All sizes are
points. Where the app does something else than this page, the page is right and the app is to be corrected.

## Which part

| Somebody wants to | Part |
|---|---|
| Do the one thing that a view is for | [Main button](#main-button) |
| Do something else there | [Plain button](#plain-button) |
| Do something often, where there is little room | [Icon button](#icon-button) |
| Delete something | [What destroys](#what-destroys) |
| Keep a way of working on or off, in a bar | [Toggle](#toggle) |
| Turn a setting on or off | [Switch](#switch) |
| Choose one of two to five words, all seen | [Segmented control](#segmented-control) |
| Choose one of a few that are easier shown than said | [Choice with a picture](#choice-with-a-picture) |
| Choose one of more | [Pop-up button](#pop-up-button) |
| Find one of very many | A list with a [search field](#search-field) over it |
| Choose an action from several | [Pull-down menu](#pull-down-menu) |
| Do something to the thing under the pointer | [Context menu](#context-menu) |
| Find any command or file | [Command palette](#command-palette) |
| Write a name or a text | [Text field](#text-field) |
| Set an exact number | [Number field](#number-field) |
| Set something by feeling | [Slider](#slider), or in an instrument a [knob](#knob) |
| Choose a color | [Swatch and color picker](#swatch-and-color-picker) |
| Go through many things | [List](#list), or a [tree](#tree) if some are inside others |
| Find something by how it looks | [Grid](#grid) |
| Take a tool | [Tool column](#tool-column) |
| Change how the tool works | [Options bar](#options-bar) |
| Make a new file | [Tile of a new file](#tile-of-a-new-file), then a [dialog](#dialog) |
| Go to another place | [Link](#link) |
| Go to one of many by its number | [Card for a number](#card-for-a-number) |

| The app wants to | Part |
|---|---|
| Ask for what a command needs | [Dialog](#dialog), or a [card on the canvas](#card-on-the-canvas) |
| Ask before something is lost | [Question](#question) |
| Say something about a file | [Note over a file](#note-over-a-file) |
| Say that something can't be done | [Status line](#status-line), or the words at the field |
| Say that something went wrong for good | [Error](#error) |
| Show that it works on something | [Progress](#progress) |
| Say why there is nothing here | [Empty view](#empty-view) |

## What is true for all of them

Each part below says, in this order, what it is for and when to take another one, what it is made of and how large it is, its states, its keys and what VoiceOver hears,
and what it is called in the code. It only says what is different from this:

- **States** look as the [style guide](style-guide.md#states) says. A part that can be pressed has at least four: at rest, under the pointer, held down, with the keys.
  What can't be used now is `.off(true)` from `parts.rs`: it stays where it is, at half its strength. Rune's `.disabled(true)` alone only tells VoiceOver. A `Button` of
  Rune's kit dims itself.
- **The ring** of what has the keys is drawn by Rune. Only a key brings it, never a click.
- **Keys:** Tab goes to it, Space presses it, Escape closes what it opened. Many that belong together are one stop, with `keys::roams`, and the arrows go through them.
- **VoiceOver** hears a role, a label and a state. In code: `.role()`, `.label()`, and one of `.checked()`, `.a11y_selected()`, `.expanded()`.
- **What explains in a row** has the color `look.quiet(is_chosen)`, which is stronger on the fill of a row that is chosen. What is cut off has a tooltip with all of it: `line` does
  that by itself, and `.help_when_truncated(…)` elsewhere.
- **What is chosen is told as well as shown.** A fill alone says nothing to somebody who can't see it.
- **A label is a name**, and never how to use the thing: that goes in the tooltip. Either the name changes, *Hide Layer* and then *Show Layer*, or it stays and the state is
  told, *Mute* that is on. Never both, or it says the opposite of what is so.
- **Every part has a `.key()`** that stays the same, or it loses its state and its motion when the view is made again.

## Buttons

### Main button

- **For** the one thing a dialog or a page is there for: *Create*, *Save*, *Build*. One in a view at most, and none in a panel or a bar that is always there.
- **Made of** one or two words on the strong color. No icon. *Size:* 28 tall. On the right of a foot. Only in a narrow column on its own it is as wide as the column.
- **States** Disabled while something is missing, and the foot says what.
- **Keys and VoiceOver** Enter presses it wherever the keys are, if it has `.default_button()`. Role `button`.
- **In the code** `Button::new("Create").variant(ButtonVariant::Contrast)`.

### Plain button

- **For** everything else at the foot of a dialog, in a settings row and in an empty view: *Cancel*, *Choose…*, *Restore Defaults*. In a bar take an [icon
  button](#icon-button), and for a place to go to a [link](#link).
- **Made of** a word or two. An icon only if all buttons beside it have one. *Size:* 28 tall, 8 from the next one.
- **Keys and VoiceOver** Space. Never Enter, which is the main button's. Role `button`.
- **In the code** `Button` with `ButtonVariant::Neutral`. `ButtonVariant::Ghost`, without a ground, is only for a small way back beside a value, such as *Use System
  Size*.

### Icon button

- **For** what is done often in a bar, a head or a row, and whose picture everybody knows. If two people would guess differently, use words.
- **Made of** an icon, and a tooltip with its name and keys. *Size:* 28 × 28, its icon 16. Buttons of one group touch or are 2 apart, and a `divider` stands between
  groups. In a row it is 20 × 20 with an icon of 12, which is the least there is.
- **States** At rest `muted`. One that is only there under the pointer also has to be there for the keys, and what it does has to be in a menu.
- **Keys and VoiceOver** Role `button`, and its label is the name of the command.
- **In the code** `look.command_button(key, command, app)` for whatever is a command: it knows the icon, name and keys, and when it can't be used. Otherwise
  `look.icon_button(key, image, label, act)`. The editors have `act_button` in `view/sprite.rs` and `view/map.rs` for theirs.

### Toggle

- **For** a way of working that stays on until it is pressed again, in a bar: *Grid*, *Loop*, *Onion Skin*. In the settings and in a dialog it is a [switch](#switch).
  It doesn't choose between two words: *Preview* and *Source* are a [segmented control](#segmented-control).
- **Made of** an icon button, filled with `select` while it is on.
- **Keys and VoiceOver** `.checked(is_on)`, and one label for both states.
- **In the code** `toggle` in `view/sprite.rs`, which every editor can use. One of several, such as a tool, is `one_of` beside it, which is raised instead. An `icon_button` with only a fill is not a toggle, because nobody hears it.

### What destroys

- **For** deleting what is inside a file, or moving a file to the trash. Most of it can be undone, so it is done at once. If it can't come back, a [question](#question)
  goes before it.
- **Made of** an item in a menu, the last one, in a group of its own and red. In a bar it is the usual icon button with the bin, at the end.
  If more goes than is seen beside it, its name has *All*, and the line at the bottom says how much it was.
- **States** Disabled when nothing is chosen, but left out of a context menu.
- **Keys and VoiceOver** ⌫ or ⌦ while the thing has the keys. The label names what goes: *Delete Layer*.
- **In the code** `MenuItem::danger(true)`, as `FileAct::item` in `explorer.rs` has it.

### Tile of a new file

- **For** a kind of file that can be made, on the page of a new tab. Nothing else is a tile: a place to go to is a row in a group.
- **Made of** `look.solid()`, 28, with the icon and the color of the kind, and its name in `BODY`. *Size:* The width is shared by four beside each other, or by two on a
  narrow page, 8 apart.
- **States** At rest `hover` with a line, under the pointer `select`.
- **Keys and VoiceOver** Role `button`. Its label is the command, *New Sprite*, though only *Sprite* can be read.
- **In the code** `offered` in `view/new_tab.rs`. The dialog that it opens has the same icon and the same color.

### Link

- **For** going somewhere: a page of the documentation, a line in a file, a site. What changes something is a button.
- **Made of** words in `blue.ink`. In a group it is a whole row, with an arrow at its end if it opens the browser. *Size:* As tall as its line or its row.
- **States** Under the pointer the ground is `blue.back`, or `hover` for a row. The pointer is a hand.
- **Keys and VoiceOver** Role `link`, and a label that says where it goes: *Go to player.gs:12*.
- **In the code** `link` in `view/report.rs` for a place in a file, and `link` in `about` of `view/settings.rs` for a row.

## Choosing and setting

### Switch

- **For** a setting that is on or off and works at once. In a bar take a [toggle](#toggle).
- **Made of** the switch, and its name before it, which can be seen. A second line says what is so when it is on, if the name doesn't. *Size:* 36 × 16, at the right end
  of its row.
- **States** On is green, off is gray. The knob is on the other side as well, so color isn't the only sign.
- **Keys and VoiceOver** Role `switch`, on or off, with the name as its label.
- **In the code** `look.switch(is_on, name, act)`. In the settings, `switch` in `view/settings.rs`, which also keeps the setting.

### Segmented control

- **For** one of two to five that are one or two words long, or an icon each. More or longer ones go into a [pop-up button](#pop-up-button).
- **Made of** the words side by side on one ground, the chosen one raised. *Size:* 28 tall, as wide as its words, with `.fit()`.
- **States** Exactly one is on, or none if what is chosen has several values.
- **Keys and VoiceOver** One stop. The arrows choose, Home and End go to the ends. It is a group of radio buttons, and has a label.
- **In the code** `SegmentedControl::new(&names, Some(at)).label(…).fit().on_pick(…)`, as in `gradient` in `view/sprite/options.rs`.

### Choice with a picture

- **For** a few things that say more as a picture: *Light* and *Dark*, an app icon. The templates in the dialog of a new file are the one place where many words are all
  seen, as pills in rows.
- **Made of** the picture, and its name under it. *Size:* The picture's, with the name 7 under it. A pill is 26 tall, 6 from the next.
- **States** The chosen one has a blue ring of 2 with 3 free between them, and a stronger name. A pill has a blue line and `blue.back`.
- **Keys and VoiceOver** Each has the role `radio` and `.checked()`. All of them are in something with the role `radiogroup` and a label.
- **In the code** `look.choice(name, picture, is_chosen)`, and around them `appearance` in `view/settings.rs`. A pill is `choice` in `view/making.rs`.

### Pop-up button

- **For** one of more than five, or of any number that can change: the font, the scale of a song, the tileset of a layer.
- **Made of** the value that is chosen and a chevron, with a line around it. It opens a menu with the chosen one marked. *Size:* 24 tall in a panel or a bar. It is as
  wide as the longest value, so that nothing moves when another one is chosen.
- **Keys and VoiceOver** Space opens it, the arrows go through it, typing finds, Enter or Space chooses, Escape closes it. Its label has the name and the value: *Key:
  C*.
- **In the code** `drop_down(look, value, label)` in `view/sprite.rs` as the trigger of a `Menu`. Its items have `.radio(true).checked(is_it)`.

### Pull-down menu

- **For** actions that don't need a button of their own: *More*, *New Layer*. Its commands are in the menu bar as well.
- **Made of** an icon button, or the name of what it is about with a chevron, as the game's name under the files. *Size:* Rows of 28.
- **States** An action that can't be done now is dimmed and stays. What is on has a check: `.checked()` without `.radio()`.
- **Keys and VoiceOver** As a pop-up button. The label is what the menu is for, not *Menu*.
- **In the code** `Menu::new(key).trigger(…).open(…).on_toggle(…).on_close(…)`, or `popup_menu` in `view/sprite.rs`. An item that is a command is `command.item(app)`,
  or `command.plain(app)` in a menu without icons.

### Context menu

- **For** what can be done to the thing that was clicked. All of it can be done in another way too.
  **Everything in a list that has a name or can be deleted has one**, with *Rename* first and *Delete* last. A right-click also selects what it is about.
- **Made of** at most about three groups, most used first, what destroys last. *Size:* That of a menu, at the pointer.
- **States** What can't be done is left out, but Cut, Copy and Paste are dimmed. If the thing was one of several that are chosen, the menu is about all of them.
- **Keys and VoiceOver** Arrows, Enter and Escape, as in every menu.
- **In the code** `context_menu` of Rune's kit, as in `with_menu` in `view/panels/files.rs`, and `menus.rs` for a text.

## Writing and measuring

### Text field

- **For** a name, an address, a few words. A number has a [field of its own](#number-field).
- **Made of** the field, and a label before or over it that stays. The gray word inside is an example, never the label. *Size:* 32 in a dialog, 24 in a panel.
- **States** Empty with its example, focused with a blue line, wrong with a red one. What is wrong is said right there, in red words that begin with what happened, and
  as soon as it is known. An empty field isn't wrong before somebody has typed.
- **Keys and VoiceOver** Enter takes what was typed and Escape leaves what was there. In a panel, clicking somewhere else takes it too. The words of a mistake have the
  role `alert`.
- **In the code** `TextInput` with `.label()`, `.placeholder()` and `.invalid()` in a dialog. `field` and `field_before` in `view/field.rs` in a panel: they are only a
  line until they are pressed, so the keys stay with the canvas.

### Search field

- **For** making a list shorter while typing.
- **Made of** a text field with the magnifying glass in front. Ways to search, such as *Match Case*, are toggles at its end. *Size:* That of a text field, as wide as
  the list under it.
- **States** What isn't found is said where the list was, in one line: *No results*. It isn't an [empty view](#empty-view) and isn't red, as nothing is wrong.
- **Keys and VoiceOver** The keys stay in the field. Up and Down go through the list, Enter takes the chosen one, and Escape goes back or closes. The list has the role
  `listbox`, its rows `option`.
- **In the code** `TextInput` with `.leading_icon(&icons::SEARCH)`. `on_key` in `view/palette.rs` has the keys of the list.

### Number field

- **For** an exact number: width, frame time, opacity in percent. If nobody would type it, take a [slider](#slider).
- **Made of** the number and its unit, with its name before it. *Size:* 24 tall, as wide as its largest number, and all those in a column alike.
- **States** The pointer shows that it can be pulled. A number outside its range becomes the nearest one inside when it is taken.
- **Keys and VoiceOver** Up and Down change it by one step, Page Up and Page Down by ten. Enter takes it and gives the keys back to the canvas, Escape leaves the old
  one. While it is pulled, Shift makes larger steps and Alt slower ones. One pull is one step to undo. Role `spinbutton`, with name and value.
- **In the code** `number(app, look, Number { … }, set)` in `view/sprite.rs`, which is `NumberField` with `.scrub_whole_field(true)`.

### Slider

- **For** something between two ends that is seen or heard while it changes: opacity, hue, volume.
- **Made of** its name on the left, its number on the right, and the slider under both, or all of it in one row. *Size:* 24 tall to press, also where the track is
  thinner.
- **Keys and VoiceOver** Arrows for a step, Page Up and Page Down for ten, Home and End for the ends. Escape ends a drag and brings the old value back. Role `slider`,
  with name and value.
- **In the code** `Slider::new(key, value).range(…).step(…).label(…).fill()`. `slide` in `view/sprite/asking.rs` puts the name and number over it.

### Knob

- **For** the sound of an instrument, and nowhere else. Each part of an instrument has exactly four.
- **Made of** the knob with what it is on around it, and beside it its name and its number with the unit. *Size:* 48 in an instrument, 24 at a track.
- **States** Its color is the track's, and gray while the part is off. What goes two ways is drawn from the middle.
- **Keys and VoiceOver** Drag up and down, finer with Shift. Arrows, Shift and arrows for finer ones, Page Up and Page Down, Home, End, and ⌫ or a double-click for
  where it began. Role `slider`, with its name and value.
- **In the code** `knob` in `view/song/knob.rs`, with `keys::turns`.

### Swatch and color picker

- **For** choosing a color: a swatch for one that exists, the picker for any other.
- **Made of** small squares in a palette. The picker has a field of shades, a hue, an opacity if there is one, and the value in figures that can be typed. *Size:* A
  swatch is 20 or more. The picker is as wide as its column, or 240 on a card.
- **States** The foreground color has a line in `ink`, those that are marked one in blue. Checks are behind what can be seen through.
- **Keys and VoiceOver** Space takes a swatch. Its label is its value, `#ff8800`, and it says that it is chosen.
- **In the code** `swatch` and `chosen` in `view/sprite/colors.rs`, and `card` in `view/picking.rs` for a color in code. Both are Rune's `ColorPicker`. Colors that
  people choose are never those of `theme.rs`.

## Lists and places

### List

- **For** things of one kind: layers, chats, problems, results. Settings with controls in them are a [group](#settings-page).
- **Made of** rows with an icon, a name, and at the end what is less important. Buttons in a row come at its end, two at most. *Size:* 24 a row in a narrow panel, 28 in
  a list, 32 with a tile. The style guide has [the heights](style-guide.md#heights).
- **States** The chosen row has the fill `select` and its name in `ink`. A name that is changed is typed in its row.
- **Keys and VoiceOver** One stop, and Up and Down, Home and End, Page Up and Page Down go through it. Shift takes more. The list has a label, and its chosen row says
  that it is.
- **In the code** Rows from `row()`, and for a list to choose from `entry` in `view/palette.rs`. A long one uses `.virtual_rows()`, and what is read lands at once with
  `.instant_changes()`.

### Grid

- **For** things that are told apart by how they look, such as the files of a pack in the *Library*.
- **Made of** cells with a picture, as large as whole pixels allow, and its name below it in one line. What has no picture shows the icon of its
  kind. Folders are headings with the count of what is in them. *Size:* 112 × 116 a cell.
- **States** A chosen cell has the fill `select` and its name in `ink`. What can't be used is paler. The status line has the whole path of what is chosen, so a
  name may be cut short.
- **Keys and VoiceOver** One stop, and the arrows go through it, also over the end of a row. Shift and ⌘ choose several, as in a list.
- **In the code** `items()` in `view/library.rs`.

### Tree

- **For** things inside others: files in folders, results in files, what a program declares.
- **Made of** a list with an arrow before whatever can be opened, and a step to the right for each level. *Size:* As a list. The whole row opens and closes a folder,
  not only the arrow. What is both, as an object with its sprite under it, opens with the arrow, and a press shows it. A group is a row of 28, and has no arrow while it is empty. Its **+** is at the end, under the pointer or while it has the keys. It is a level too: what is in it stands a step to the right, under a line from its arrow. What ends a row is in one column with that **+**: the **M** of a changed file, *First*, and the dot of 6 of a folder, group or closed resource with changes in it. The dot of a group gives way to its **+**.
- **States** Open and closed. In the list of files the chosen rows are blue while it has the keys and `select` otherwise. A group is only blue while it has them. A ring is there if several rows are chosen with the keys, around the one that the arrows go on from, and never after a click. A folder that will take what is dragged is
  blue.
- **Keys and VoiceOver** Those of a list. Right opens and goes in, Left closes and goes out. In the files Space shows one, and Enter renames on a Mac and opens
  elsewhere. Roles `tree` and `treeitem`, with `.level()` and `.expanded()`.
- **In the code** `group_row` and `resource_row` for resources, `folder_row` and `file_row` for files, in `view/panels/files.rs`, and `on_files_key` in `choosing.rs` for the keys.

### Tabs

- **For** files that are open, and panels that share a place. What only shows the same thing in two ways is a [segmented control](#segmented-control).
- **Made of** an icon, a name, and a button that closes it. The one that is seen is one with what is under it. *Size:* 35 tall. A name is at most 170 wide. The press
  area of the button that closes is at least 20.
- **States** Seen, not seen, only looked at for a moment (in italics), not saved (a dot where the button is), dragged. Where there is little room, panels that aren't
  seen are only an icon with a tooltip.
- **Keys and VoiceOver** ⌘W closes the one that is seen, and so does the middle button. Role `tab` with `.a11y_selected()`, in a `tablist`.
- **In the code** `look.tab()` and `look.tab_close()`. `view/tabs.rs` has the files and `view/panels/mod.rs` the panels.

### Panel

- **For** what goes with the open file and is needed beside it. What is needed once is a [dialog](#dialog), and what belongs to a tool is in its [options
  bar](#options-bar).
- **Made of** a head with its tab and the few buttons that are used most, what is in it, and sometimes a foot. The rest is in a menu at the end of the head. A foot only
  tells, or changes the view. *Size:* Head 35, buttons in it 28. A heading in it is a row of 24, and a button at its end is 28 wide and as tall as the row. Everything in it begins 12 from its side. Where it is narrow, words get shorter and buttons stay.
- **States** Empty: one sentence that says what goes there. The number of problems is on its tab.
- **Keys and VoiceOver** Each has a command that shows and hides it. Its group is a `region` with its name.
- **In the code** A file in `view/panels/`, which answers an `Inside` with its buttons and its body. It needs an entry in `studio_core::panels`, `docks.rs` and
  `view/panels/mod.rs`, and in [panels.md](panels.md).

### Toolbar

- **For** the few commands that everybody uses all the time and for any file: play, the chat, and what shows and hides a side. What is about one kind of file is in its
  editor.
- **Made of** icon buttons, and the name of the window in the middle. *Size:* 38 tall.
- **States** Nothing in it moves, whatever opens or closes. *Play* becomes *Stop* in the same place.
- **Keys and VoiceOver** Each button is a command, so it is in the menu bar and has keys.
- **In the code** `toolbar` in `view/toolbar.rs`, with `look.command_button`. *Play* alone is an `IconButton` with the variant `Ghost`, which is stronger.

### Status line

- **For** telling: where the pointer is, how large something is, which layer. At its left it says why something couldn't be done, or what was done.
- **Made of** words in `SMALL`, 12 apart. No buttons. *Size:* 24 tall, at the foot of an editor.
- **States** A message takes the place of the rest on the left: `red.ink` if something can't be done, `soft` if it was done. It goes with the next action.
- **Keys and VoiceOver** Tab doesn't stop there. A message that something can't be done has the role `alert`, one that it was done `status`.
- **In the code** `status` in `view/sprite.rs`, `view/map.rs` and the other editors. A message is `app.art.note` or `app.art.said`.

## Editors

### Tool column

- **For** tools: exactly one is taken, and it says what a press on the canvas does. What is done at once isn't a tool and goes in a bar or a menu.
- **Made of** icons under each other, with a short line between groups. Tools that are alike share a place with a small corner, and a second press or a right-click
  shows them. *Size:* 40 wide, a tool 28 × 28, 2 apart.
- **States** The one that is taken is raised. It doesn't change when the pointer is over another one.
- **Keys and VoiceOver** One letter takes a tool while the canvas has the keys. Tab stops at the one that is taken, and the arrows go on. The column is a `toolbar` with
  the label *Tools*, and the tool that is taken has `.checked()`.
- **In the code** `strip` in `view/sprite/strip.rs` and `view/map.rs`.

### Options bar

- **For** how the tool that is taken works: its size, its opacity, what it joins. It is about the next press and not about the file.
- **Made of** the name of the tool, then number fields, toggles, pop-up buttons and segmented controls, with a `divider` between what belongs together. *Size:* 38 tall,
  and what is in it 24. On a narrow page it scrolls sideways, and nothing in it gets smaller.
- **States** What isn't for the tool that is taken isn't there.
- **Keys and VoiceOver** Tab goes from left to right. It is a `toolbar` with a label. `[` and `]` change the size of a brush.
- **In the code** `view/sprite/options.rs` and `view/map/options.rs`, with `named` for a name before a control.

### Viewport

- **For** everything that can be zoomed or panned: a picture, a map, notes, clips, the preview.
- **Made of** what is seen, on `block`, and the controls: smaller, how large it is, larger, fit. They are in the head of the page or the foot of the panel, never over
  the picture. *Size:* The controls are icon buttons, and the percentage is at least 46 wide, so nothing moves. In a narrow place the percentage goes away.
- **States** *Zoom to Fit* stays pressed while it fits.
- **Keys and VoiceOver** Those of the table in [design.md](design.md#pointer-trackpad-and-zoom). A press on the percentage goes back to 100%.
- **In the code** A `View`, a `Sight` for it in `view/viewport.rs`, then `viewport::listen` and `viewport::controls`. A view never hears the wheel by itself.

### Handles and dividers

- **For** making something larger. A handle on the canvas changes a thing, and a grip between two views gives one of them more room.
- **Made of** a small square on the canvas, white with a dark line. A grip isn't drawn: it is the gap or the line that is there already. *Size:* A grip is the 6 of the
  gap between two cards. A handle can be drawn small, but is pressed on 20 × 20.
- **States** The pointer becomes the arrows of the direction that it goes in. Nobody can make a view so small that it can't be used.
- **Keys and VoiceOver** Escape ends a drag. A size can also be set in another way: with a number field for a thing, and by hiding a side. A grip has the role
  `separator` and a label.
- **In the code** `between` in `view/panels/mod.rs` for a grip. The two sides of the window are Rune's `SplitView`, whose grips have the role and the label. `divider`
  in `view/sprite.rs` is only a line, and `look.rule()` one between rows.

## Over the window

### Dialog

- **For** what a command needs before it can do anything: a name, a place, a template. If one value is enough and the thing is seen, type it where it is, such as a new
  name in the list of files.
- **Made of** a tile with an icon, the title and one line about it. Then a [group](#settings-page) with a row for each thing asked. Then the foot: what is wrong or what
  will be made on the left, *Cancel* and the main button on the right. *Size:* 480 wide. Rows of 48, with 72 for their names. The foot is always seen, and what is over
  it scrolls.
- **States** The main button works as soon as everything is there. A mistake is said in the foot, in red.
- **Keys and VoiceOver** The first field has the keys. Tab stays inside. Enter is the main button, wherever the keys are, and Escape or a press beside it is *Cancel*.
  The keys go back to where they were.
- **In the code** `Making { … }.build(…)` in `view/making.rs` for a new file. Otherwise `Dialog` with `look.asking(asked, foot)`, `look.hero()` and `look.group()`, and
  `.default_button()` on the main button.

### Card on the canvas

- **For** what changes the picture or the map while it is seen: *Canvas Size…*, *Adjust Colors…*. The change is shown before it is made, so a dialog over the middle
  would hide it. Nothing else lies over what somebody makes, and this only for as long as it asks.
- **Made of** a title, what it applies to, fields, and *Cancel* and the main button. *Size:* 236 wide, 10 from the corner, where what is changed isn't.
- **States** Everything in it shows at once on the canvas. *Cancel* takes all of it back, and the main button makes it one step to undo.
- **Keys and VoiceOver** Enter and Escape, also while the canvas has the keys. Role `dialog`, with its title.
- **In the code** `asking` in `view/sprite/asking.rs`.

### Card for a number

- **For** going to one of many things that have numbers: *Go to Line…*, *Go to Frame…*. It changes nothing, so it has no buttons.
- **Made of** what is counted, a field with the number of the one that is seen, selected, and how many there are: *Frame 37 of 60*. *Size:* 40 high, 8 from the
  top, over the right side of what it goes through.
- **States** It goes there while a number is typed, and to the nearest if there is none with that number.
- **Keys and VoiceOver** Enter stays there. Escape goes back to where it was. Then the keys are the page's again. In a sprite a press
  somewhere else stays there too. Role `dialog`, with the title of the command.
- **In the code** `Look::place_card` and `place_field`. `going` in `view/sprite/going.rs`, `line` in `view/finding.rs`.

### Question

- **For** what would be lost and can't come back. Nothing else is asked.
- **Made of** the question as the title, one line that says what will be lost, and buttons that say what they do. *Size:* 400 wide.
- **Keys and VoiceOver** Enter is the safe answer, *Save*, and Escape is *Cancel*. What loses something has no key.
- **In the code** `closing` in `view/new_sprite.rs`: *Don't Save* alone on the left, *Cancel* and *Save* on the right.

### Settings page

- **For** what people want different from each other. What is about the open file is in a panel.
- **Made of** parts with a heading, each with one group. A group has rows: the name, under it a second line if the name isn't enough, and one control at the end.
  *Size:* Rows at least 44 tall. 24 between groups. The column with the pages is 210 wide.
- **States** What is chosen works at once. *Restore Defaults* is there only while something is different.
- **Keys and VoiceOver** Tab goes through the rows. The control has the name of its row as its label. The pages are a `tablist`.
- **In the code** `part`, `setting` and `look.group` in `view/settings.rs`. A new setting also needs a word in `Page::words`, so that it is found. `look.fact()` is a
  row that only tells.

### Command palette

- **For** everything, by typing: files, commands, names in the code, pages of the documentation. No command is only there.
- **Made of** a field, a list of what fits best, and a foot with the keys that work. *Size:* 560 × 460, rows of 36 with a tile of 22.
- **States** With nothing typed the list is in groups with headings. The first row is always chosen.
- **Keys and VoiceOver** Those of a [search field](#search-field).
- **In the code** `palette` and `entry` in `view/palette.rs`. A command is in it as soon as it is in `commands.rs`.

### Tooltip and keycap

- **For** the name of an icon, a text that was cut off, or what a control does if its name can't say it. Nothing that somebody has to know is only in a tooltip.
- **Made of** one short line, and the keys in a box beside it. In a list or a menu the keys are at the end of the row. *Size:* A keycap is 18 tall. A tooltip has at
  most 75 letters.
- **Keys and VoiceOver** It isn't read twice: a keycap is hidden from VoiceOver, and the label is on the control.
- **In the code** `.help()` and `.help_keys()`. `look.keycap(keys)` in a row, and `look.key_in(keys, color)` where keys are what is talked about. Take keys from the
  command, never write them.

### Welcome screen

- **For** beginning: a new game, one of the last ones, the first steps. It is the only page with a picture of its own.
- **Made of** the picture with the name and the version, two columns of rows under headings, and at the foot a switch that turns it off. *Size:* 660 wide, the picture
  300 high, rows of 28.
- **States** The page of a window without a game, which is how the app starts, or over the last game if that is opened again. Without last games there are only *Start* and *Learn*.
- **Keys and VoiceOver** Escape, a press beside it or any shortcut goes on. Each column is a `group` with its heading.
- **In the code** `view/splash.rs`. Nothing is added to it without taking something out.

## Telling

### Note over a file

- **For** something that is so with this file, and what can be done about it: it changed on disk, or changes were brought back.
- **Made of** a sentence, and at most two small buttons at its end. *Size:* At least 34 tall, over the whole width of the page.
- **States** Blue if it is only good to know, red if something can be lost. It stays until it is answered or no longer true, and pushes the page down instead of
  covering it.
- **Keys and VoiceOver** Tab gets to its buttons. Role `status`.
- **In the code** `bar(&Bar, look)` in `view/sprite.rs`, and `offer` beside it for something that a command does.

### Error

- **For** what went wrong and doesn't belong to one field. Say it where it happened, in the smallest of these that fits:

  | Where | What |
  |---|---|
  | At a field | Red words beside or under it |
  | In an editor | The message in the [status line](#status-line) |
  | For the page or the game | The red box over the page, `problem` in `view/page.rs` |
  | In code | A line under the words, a card when it is asked for, and a row in *Problems* |
  | A game that stopped | Ghost's report, `card` in `view/report.rs` |
  | In the chat | The red box with what can be done, `trouble` in `view/panels/chat/talk.rs` |

- **Made of** what happened, and what to do next. An icon if there is room. Buttons only for what helps. *Size:* As wide as what it is in. The box has 12 around its
  words.
- **States** It goes away when it is no longer true, and not after a time.
- **Keys and VoiceOver** Role `alert`. Its words can be selected and copied.
- **In the code** As in the table. Never in a dialog that only has *OK*.

### Progress

- **For** what takes longer than a moment. What is there at once shows nothing.
- **Made of** a bar if its length is known, with what is being done right now in words under it. Otherwise a small turning mark beside the words. *Size:* The turning
  mark is 13. The bar is as wide as what it is about.
- **States** Running, stopping, done, failed. When it is done it says what came of it: *Built 3 files in 4.2 seconds*.
- **Keys and VoiceOver** A button *Stop* in the place of the one that began it. The bar has a label, and the end is told with `status`.
- **In the code** `Progress::new(Some(part))` as `bar` in `view/building.rs`, and `Loader::new().size(13.0)`.

### Empty view

- **For** a place where something will be. A search without results isn't one.
- **Made of** an icon in a box, what isn't there as a title, and one sentence that says how to begin. A button that begins it goes under that. *Size:* The box is 42,
  the text at most 300 wide. All of it is in the middle, a little above the center.
- **States** In a panel that is low or narrow, only the sentence, at the top left.
- **Keys and VoiceOver** The icon is hidden. The button is a stop.
- **In the code** `look.empty(image, title, more)`, and the button after it, as `beginning` in `view/panels/chat/talk.rs` puts its suggestions there.

### Chat

- **For** talking to a model, and only in its panel. Other parts of the app send something there with *Fix in Chat*.
- **Made of** what somebody said, in a box. The answer, as plain text over the whole width. What was done, as folded rows with an icon each. A card that asks before
  something is done. The field at the foot, with what goes with the message over it. *Size:* 12 around the words of a box, 24 for a folded row. The field grows with its
  text up to a limit, and then scrolls.
- **States** Working, waiting for an answer, stopped, failed. What it changed can be kept or undone, over the field.
- **Keys and VoiceOver** Enter sends, Shift and Enter makes a new line, Escape stops. A message is a `group` with who said it. A folded row has `.expanded()`.
- **In the code** `said`, `steps` and `leave` in `view/panels/chat/talk.rs`, and `view/panels/chat/writing.rs` for the field. The card's main button *Allow* is on the
  right, as in a dialog.

## Adding a new part

1. **Look whether it is needed.** Find the row in the first table that comes closest. If a part does it with another word or another icon, take that part.
2. **Look in Rune's kit** before you make one. Its parts already hear keys and speak to VoiceOver.
3. **Give it one place.** What more than one view uses is in `parts.rs`, as a method of `Look`. What only one editor has stays in its file. The second view that needs
   it moves it, and doesn't copy it.
4. **Give it everything at once:** all states, the keys, a role, a label and a state for VoiceOver, light and dark. `keys::presses`, `turns` and `roams` do most of it.
5. **Hold it to the tests.** `tests/keyboard.rs` in `crates/studio/src` finds what Tab can't reach, and `tests/motion.rs` what moves for too long. `tests/consistent.rs` measures
   what is in a scene and says which part is in none: add one to `SCENES` in `app.rs` then, for each state that looks different.
6. **Write it down here**, in the order of the others, with a row in the first table.
7. **Replace what it is better than** in the same change. Two parts for one thing are worse than the old one alone.

## Before a change is done

`.claude/skills/lumen-ui/scripts/check.sh` holds what can be measured to these guides, in every scene, and the skill there says how to look at the rest.

- [ ] Each control is one from this page, from `parts.rs` or from Rune's kit. None was drawn by hand.
- [ ] There is one main button at most, on the right, and Enter presses it.
- [ ] What destroys is last and red in its menu, and can be undone or asks first.
- [ ] What is chosen or on can be seen without color and is told to VoiceOver.
- [ ] Everything can be reached with Tab, used with the keys and left with Escape.
- [ ] A label is a name. The value or the state isn't missing, and isn't told twice.
- [ ] It was looked at empty, wrong, too long, disabled and still loading.
- [ ] Nothing moves when a value, a tool or a state changes.
- [ ] A part that is new is on this page, and what it replaces is gone.
