# Design guidelines

How Lumen Studio looks, reads and behaves. Follow this page when you add or change anything that
somebody sees.

**Lumen Studio follows Apple's [Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/)**,
on every system. This page has the parts of them that matter to an app like this one, and what they mean
here. Where this page says nothing, Apple's page decides. Where the two differ, the reason is under
[Where Lumen differs](#where-lumen-differs), and nowhere else.

Three pages have the details:

- [style-guide.md](style-guide.md): colors, letters, sizes, distances, pictures and motion.
- [component-guide.md](component-guide.md): the parts of the interface, when to take which, and how each one behaves.
- [copy-guide.md](copy-guide.md): every word, and the names of things.

[design-audit.md](design-audit.md) lists where the app doesn't follow these pages yet.

What can be measured is: the tests in `crates/studio/src/tests/consistent.rs` look at every scene of the app, and
`.claude/skills/lumen-ui` says how to run them and how to look at the rest.

## Principles

1. **What somebody makes comes first.** The page is the largest thing in the window. Nothing is drawn over it, and
   everything around it is quieter than it is.
2. **One thing, one way.** The same action has the same name, icon, key and place everywhere. Before you make
   something new, look for a part, a command or a word that exists.
3. **Simple, but not poor.** Show what is needed often. Put the rest in a menu, a panel or the command palette.
4. **Nothing is lost.** Everything can be undone, or is asked about before.
5. **Everybody can use it.** With a mouse, a trackpad or only a keyboard, with VoiceOver, with little contrast or motion.

## Menu bar

Apple: [The menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar),
[Menus](https://developer.apple.com/design/human-interface-guidelines/menus)

- **Every command is in the menu bar**, also those that have a button. The menu bar is where people look for what an
  app can do. `commands.rs` has the commands, and `menus.rs` puts them in menus.
- The order is app, File, Edit, View, then Lumen's own menus Go, Game and Editor, then Window and Help. A title is one word.
- **Always show the same menus and items.** What can't be done now is dimmed, not gone. Only what is in *Editor* depends on the
  file that is open, as in Xcode.
- An item that shows or hides something says which: *Show Grid* or *Hide Grid*, never *Toggle Grid*. If a name for both
  states isn't clear, keep one name and use a checkmark.
- A name is a verb, or a verb and what it is done to, in Title Case: *Duplicate Layer*.
- **"…" follows a name if the command needs something more** before it can be done, such as a name or a choice in a dialog.
  It doesn't follow one that only opens a panel or does its work at once.
- Keep submenus to one level and to about five items or more. Give a group of items icons for all, or for none.

## Context menus

Apple: [Context menus](https://developer.apple.com/design/human-interface-guidelines/context-menus)

- Only what is about the thing that was clicked, most used first, in at most about three groups.
- **Leave out what can't be done**, but for Cut, Copy and Paste, which are dimmed.
- Everything in one is also somewhere else. Nobody has to find a right-click.
- No shortcuts in it. They are in the menu bar.
- What destroys something is last, and red.

## Keyboard

Apple: [Keyboards](https://developer.apple.com/design/human-interface-guidelines/keyboards),
[Focus and selection](https://developer.apple.com/design/human-interface-guidelines/focus-and-selection)

- **Don't give a [standard shortcut](https://developer.apple.com/design/human-interface-guidelines/keyboards#Standard-keyboard-shortcuts)
  another meaning** if its own meaning makes sense in Lumen. ⌘F finds, ⌘Z undoes, ⌘, opens the settings, ⌘? opens the help.
- One without a meaning here is free: Lumen has nothing to print and no bold text, so ⌘P, ⌘B and ⌘I are.
- ⌘ is the first modifier to use, then ⇧, then ⌥. Avoid ⌃, which the system and the terminal need. Write them
  in the order ⌃⌥⇧⌘.
- A single letter is only for tools, and only while the canvas has the keys.
- **Everything can be reached with Tab and used with the keyboard.** What can be pressed is `.focusable(true)`. Space
  presses it, the arrow keys move a slider or a knob, and a ring shows where the keys go. `view/keys.rs` has what does this:
  `turns` for whatever is turned or pulled, `presses` for what hears drags instead of presses, and `roams` for many that belong
  together, which are one stop, with the arrow keys from one to the next. A test finds whatever can't be reached.
- **Tab is never a shortcut**, or nobody gets out of the page with it. Escape goes from a control back to the file.
- Enter does what the main button of a dialog says, and Escape cancels.

## Pointer, trackpad and zoom

Apple: [Gestures](https://developer.apple.com/design/human-interface-guidelines/gestures),
[Pointing devices](https://developer.apple.com/design/human-interface-guidelines/pointing-devices)

- **Whatever zooms or pans does so in the same way.** `view/viewport.rs` has it, and [files.md](files.md#zoom-and-pan)
  tells it to people:

  | | Zoom | Pan |
  |---|---|---|
  | Trackpad | Pinch, or ⌘ and scroll | Scroll with two fingers |
  | Mouse | Scroll | Drag with the middle button |
  | Keyboard | ⌘+, ⌘−, ⌘0, ⌥⌘0 | Space and drag, or the arrow keys |

- A gesture is never the only way to do something.
- **Everything still works at 200%.** The interface grows with the size in the settings or the system's, and the window
  then has room for as little as 640 × 420 points.
- **What can be pressed is at least 20 × 20 points**, and 28 × 28 if there is room. A small mark can have a larger area
  around it that is pressed.
- The pointer says what a press will do: a hand to pan, arrows to resize, a bar for text.
- What can be dragged can also be moved with a command. A drag can be undone, and Escape ends it.

## Windows, toolbar and sidebars

Apple: [Windows](https://developer.apple.com/design/human-interface-guidelines/windows),
[Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars),
[Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars)

- A window is named after what is in it, and never after the app: *player.gs — My Game*. The system knows its title, its
  file and whether that has changes.
- **The app comes back as it was left:** window, game, tabs, panels, zoom.
- A window works at any size from its smallest on. Text gets shorter with "…", and nothing overlaps.
- A window that isn't in front looks quieter.
- What is in the toolbar is used often, and stays where it is. Each button is also a command in the menu bar.
- Each side can be hidden, and shown again, from the toolbar, the menu bar and with a key.
- Nothing important is at the bottom of a sidebar or a window. The bar there only tells.

## Starting

Apple: [Launching](https://developer.apple.com/design/human-interface-guidelines/launching)

- The app starts at once, without a game. The welcome screen is its page then: open a game, or make an empty one or one
  from a template. Apple would restore the last state, which is a setting here (*Reopen last game*).
- With that setting the game and its files are as they were left, and the welcome screen is over them. It never makes anybody
  wait: Escape, a click beside it or any shortcut goes on. It can be turned off where it is seen.
- It isn't shown when a game, a file or a package was opened, or after *Restart to Update*.
- A new version never interrupts: it is downloaded quietly and installed when the app is quit. Only a button in the toolbar
  says that it is there.
- The welcome screen has a picture, the version, the last games and where to begin. No news, no tips, and nothing to agree to.

## Dialogs

Apple: [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts),
[Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets),
[Modality](https://developer.apple.com/design/human-interface-guidelines/modality)

- **Ask only if something would be lost that can't come back.** What can be undone is done, without asking.
- Don't use a dialog to tell something. A note where it happened is enough.
- The title is the question or what happened. A second line is only there if it adds something.
- **A button says what it does**, with the word of the title: *Save*, *Don't Save*, *Move to Trash*. Never *Yes*, and
  *OK* only where there is nothing to decide.
- The main button is on the right, *Cancel* is left of it, and what loses something is apart from both.
- One dialog at a time. A dialog never opens another.

## Undo and saving

Apple: [Undo and redo](https://developer.apple.com/design/human-interface-guidelines/undo-and-redo),
[File management](https://developer.apple.com/design/human-interface-guidelines/file-management)

- **Everything that changes a file can be undone**, step by step, back to how it was opened. This is also true of what is
  done to files in the list, and of what the chat does.
- One action of a person is one step, however many things it changed. What was undone comes into view.
- Files save by themselves. While that is off, a dot shows what isn't saved, and closing asks.
- Work that wasn't saved is there again after a crash.

## Settings

Apple: [Settings](https://developer.apple.com/design/human-interface-guidelines/settings)

- **Choose a good default instead of adding a setting.** One is worth it if people really want different things.
- What is about the thing in front of somebody belongs there, not in the settings.
- What the system has a setting for, the app follows.
- A setting works at once, without *Apply* or *Save*. Its name is in sentence case and says what is so when it is on.
- They are a window of their own beside the main one, so that a change is seen at once. On a Mac its title is the name of its page.
- *Settings…* is in the app menu, with ⌘,. The page that was seen last opens again.

## Controls

Apple: [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons),
[Toggles](https://developer.apple.com/design/human-interface-guidelines/toggles),
[Text fields](https://developer.apple.com/design/human-interface-guidelines/text-fields),
[Pop-up buttons](https://developer.apple.com/design/human-interface-guidelines/pop-up-buttons)

| To | Use |
|---|---|
| Do something | A button |
| Turn a setting on or off | A switch |
| Choose one of two to five, all seen | A segmented control |
| Choose one of more | A menu |
| Set an exact number | A number field, which can be dragged |
| Set a feeling, such as a volume or a sweep | A slider or a knob, with its number |

- One main button in a view at most. It has the strong color.
- Use the parts of the app (`parts.rs`) and Rune's. Don't draw a control anew.
- A field has a label that stays, not only a gray word inside. A wrong value is told at the field, as soon as it is known.
- Something that takes longer than a moment shows progress: a bar if its length is known. It can be stopped,
  and the app can be used meanwhile.

## Color and contrast

Apple: [Color](https://developer.apple.com/design/human-interface-guidelines/color),
[Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode),
[Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)

- **Text has a contrast of at least 4.5:1** on what it is on, and 3:1 from 18 points, or if it is bold. More is better: aim for 7:1.
  What can't be used now, and what is only decoration, can have less.
- Colors come from `theme.rs`. Use the one that means what you mean:

  | | For |
  |---|---|
  | `ink` | What is chosen, titles, values |
  | `prose` | Long text |
  | `soft` | Labels |
  | `muted` | What explains, and icons at rest |
  | `faint` | Decoration and what is off. Never words that somebody needs |

- **Color is never the only sign.** A problem has an icon, a change a + or −, what is on another shape.
- One color has one meaning: blue is chosen, red is wrong or destroys, green is right or running, orange asks for attention.
- Look at everything in light and in dark. With *Increase Contrast* on, text and lines are stronger: at least 7:1 for every word,
  which `theme.rs` sees to by itself. Its tests hold every theme to both.

## Text and typography

Apple: [Typography](https://developer.apple.com/design/human-interface-guidelines/typography)

- **13 points for the interface, never less than 10.** Use the styles in `theme.rs` and no others.
- Weight and color make an order, not many sizes. Avoid light weights.
- What is cut off with "…" can be read in full in a tooltip.
- Numbers that change, code and paths are in the code font or have digits of one width.

## Icons

Apple: [Icons](https://developer.apple.com/design/human-interface-guidelines/icons),
[App icons](https://developer.apple.com/design/human-interface-guidelines/app-icons)

- One icon means one thing. `icons.rs` has them, `commands.rs` says which command has which, and `kinds.rs` which file.
- An icon alone is enough only for what everybody knows. It always has a tooltip and a label for VoiceOver.
- All have lines of 1.75 at 24 points and round ends. The logo and Ghost's mark are used as they are.

## Layout

Apple: [Layout](https://developer.apple.com/design/human-interface-guidelines/layout)

- What belongs together is close together. Use space first, then a line, then a box.
- What is most important is at the top, and where reading starts.
- Distances are 2, 4, 6, 8, 12, 16, 20 or 24 points. Rows and controls are 24, 28 or 32 tall.
- An empty view says what goes there, and has the button that begins it.

## Motion

Apple: [Motion](https://developer.apple.com/design/human-interface-guidelines/motion)

- Motion shows where something came from or went to. If it doesn't, leave it out.
- Nothing takes longer than a side that opens (`SLIDE`). What somebody reads is there at once.
- Nobody waits for motion: a press during it counts.
- With *Reduce Motion* on, things fade or are just there.

## Words

Apple: [Writing](https://developer.apple.com/design/human-interface-guidelines/writing)

- Plain, short and friendly, as if to somebody beside you. No jargon of ours, no jokes in an error.
- **Title Case** for commands, menus, buttons, tools and panels. **Sentence case** for everything else.
- The same word for the same thing: *game*, not project. *Delete* is for what is inside a file, *Move to Trash* for a file.
- An error says what happened and what to do next, says "can't", and never blames or says "please" or "sorry".
- **A tooltip has at most 75 letters.** It says what a control does and doesn't repeat a name that can be seen. An icon's
  is its name and its shortcut.

## Accessibility

Apple: [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility),
[VoiceOver](https://developer.apple.com/design/human-interface-guidelines/voiceover)

- What can be pressed has a role, a label and a state. What is only decoration is `.a11y_hidden()`.
- A label says what it is, not what it looks like: *Hide Layer*, not *Eye*.
- What changes by itself, such as an error or the end of a build, is said aloud: `role("alert")` or `role("status")`.
- The app does what the system is set to: Reduce Motion, Increase Contrast, Reduce Transparency, the size of text.
- What is told with sound is seen as well.

## Chat and AI

Apple: [Generative AI](https://developer.apple.com/design/human-interface-guidelines/generative-ai),
[Privacy](https://developer.apple.com/design/human-interface-guidelines/privacy)

- **The person decides.** The model asks before it does what can't be undone. What it changed can be seen, kept or undone.
- The app is complete without it.
- Say where a message goes before the first one is sent, and that answers can be wrong.
- Keys are in the Keychain, never in a file.

## Files, drag and drop, and the system

Apple: [Drag and drop](https://developer.apple.com/design/human-interface-guidelines/drag-and-drop),
[Going full screen](https://developer.apple.com/design/human-interface-guidelines/going-full-screen),
[Notifications](https://developer.apple.com/design/human-interface-guidelines/notifications)

- Files can be dropped on whatever could use them, and dragged from the app to the Finder. Where something will land is shown before.
- Within a game a drag moves, and from outside it copies. ⌥ copies.
- Full screen is the system's, with its key and its menu item.
- A notification is only for something long that ended while somebody was elsewhere. Never for anything else.

## Where Lumen differs

Each of these is on purpose. Add a row only when it was decided, with the reason.

| Apple | Lumen | Why |
|---|---|---|
| Use the system's fonts and symbols | Inter, JetBrains Mono and Lucide's icons, and others that people can choose | The app looks the same on macOS, Windows and Linux |
| Use the system's colors | Themes of its own, for light and for dark. Those named after other editors keep their colors of code, also where a color has less contrast | People bring the theme they are used to. Lumen's own two follow every rule here |
| Names as in Apple's apps | Where Apple has no word, the one of VS Code, Unity, Unreal and Godot: *Go to Definition*, *Onion Skin* | People who make games know them |
| Standard shortcuts | Those that mean nothing here are used as in VS Code and Aseprite: ⌘P, ⇧⌘P, ⌘B, ⌘I, ⌘T | Apple's page allows it, and they are in people's hands |
| Hide file extensions | They are shown | A program names its files with them |
| Ask where to export to | An export goes beside its file, with its name | The game loads it from there |
| Two levels in a sidebar | Files show every folder | They are the folder of the game |

## Before a change is done

- [ ] `.claude/skills/lumen-ui/scripts/check.sh` says that all is right, and it has a scene.
- [ ] It uses parts, colors, sizes and words that exist.
- [ ] It is a command, in the menu bar, with the right name.
- [ ] It works with only the keyboard, and Tab goes through it in order.
- [ ] Everything in it has a label, and nothing is told by color alone.
- [ ] It can be undone, or asks first.
- [ ] It was looked at in light and dark, at 640 × 420 and large, and empty.
- [ ] It was looked at with `--prefer increase-contrast` and `--prefer reduce-motion`.
- [ ] `docs/` says the same as the app.
