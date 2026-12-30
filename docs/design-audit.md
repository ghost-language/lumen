# Design audit

Where Lumen Studio doesn't follow the [design guidelines](design.md) yet. It was compared with all 172 pages of Apple's
[Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/) on 29 December 2026,
at version 1.1.0 with [#71](https://github.com/ghost-language/lumen/pull/71).

Tick off what is done, in the same change that does it. A finding that turns out to be on purpose moves to
*Where Lumen differs* in the guidelines. Once nothing is left, this page goes.

**How it was looked at:** the code, pictures of 24 scenes with a list of all that is in them, and a test where a
key was pressed. Nobody tried it on a Mac for this. What needs one is under [Not tried](#not-tried).

## First: it stops somebody, or can lose something

- [x] **1. Much can't be reached with the keyboard.** About 140 controls in the scenes can be pressed but not reached with Tab.
  Most are in the editors: knobs, mutes, tabs and lamps of a song (`view/song/knob.rs`, `device.rs`), tools, colors,
  frames and layers of a sprite (`view/sprite/`), marks of a tile (`view/tiles.rs`), curves and menus of particles, and the
  providers, *Send*, model and mode in the chat. Tools have letters as shortcuts, the others have nothing. The files, tabs and
  dialogs are fine. And in a sprite, a map and a song Tab itself was a shortcut, so it went nowhere.
  *Do:* `.focusable(true)`, Space to press, as on a Mac (Return is for the main button), arrows for each `slider`, and a test that finds whatever has a role and no focus.
  *Left:* what opens the hidden lines of a comparison in the chat is drawn by Rune, which has no keys for it.
  ([Focus](https://developer.apple.com/design/human-interface-guidelines/focus-and-selection),
  [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility))
- [x] **2. Grey text has too little contrast.** Apple wants 4.5:1. `muted` only promises 3.3 and `faint` 1.9 (`theme.rs`). *Lumen Dark*
  has 4.5 for `muted`, *Lumen Light* 3.4, and every other theme between 3.3 and 4.3. `faint` is 1.9 to 2.5 everywhere, and about 30 places write
  words with it: *No results*, *Loading…*, counts, line numbers of results, the shortcuts in menus.
  *Do:* 4.5 for `muted`, move words from `faint` to `muted`, and comments and punctuation of *Lumen Light* from 3.4 to 4.5. A test can hold every theme to it.
  ([Color contrast](https://developer.apple.com/design/human-interface-guidelines/accessibility),
  [Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode))
- [x] **3. *Increase Contrast* does nothing.** The picture with it is the same to the last pixel. Rune says when it is on
  (`system_increased_contrast()`), and nothing asks.
  *Do:* with it, 7:1 for `soft` and `muted`, and lines that can be seen well.
- [x] **4. The interface can't be made larger.** Only code can. The size of text that Windows and Linux are set to does nothing either. macOS has
  no such setting for apps, so it needs one here.
  *Do:* a size for the interface under *Appearance*, up to 200 %, which begins as what the system says.
  ([Typography](https://developer.apple.com/design/human-interface-guidelines/typography))
- [x] **5. Return doesn't save.** In *Do you want to save the changes to …?* Return does nothing (tried). In *Move to Trash* it works.
  *Do:* `.press_on_return()` for *Save* in `view/new_sprite.rs`, as the other dialog has.
  ([Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts))
- [x] **6. What is done to files can't be undone.** Moving, renaming and throwing away in *Files* have no undo. That is why
  the app has to ask before it moves something to the Trash, which Apple advises against for what is common and can come back.
  *Do:* ⌘Z in the list for each of them. Then don't ask any more, and drop the setting *Confirm before deleting*.
  ([Undo](https://developer.apple.com/design/human-interface-guidelines/undo-and-redo))
- [ ] **7. macOS blocks the download.** The app isn't notarized, so the first thing somebody sees is a warning, and the way past it is in System
  Settings. This isn't in Apple's guidelines, but nothing else is as unlike a Mac app.
  *Do:* sign and notarize in `release.yml`. It needs a membership in Apple's Developer Program.

## Next: it isn't what people know from a Mac

- [x] **8. A menu comes and goes.** Sprite, Map, Song, Font and Particles are only in the menu bar while such a file is open, so the menus after it move.
  *Do:* one menu that is always there, or all five, dimmed.
  ([Menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar))
- [x] **9. Standard items are missing.** *Clear Menu* in *Open Recent*, which is gone when it is empty instead of dimmed; *Zoom* and *Bring All to Front* in *Window*;
  the tabs, which belong in *Window* rather than in *Go*. *Help* has *Documentation* on F1 and no *Lumen Studio Help* on ⌘?.
- [x] **10. "Toggle" in names.** *Toggle Grid*, *Toggle Pixel Grid*, *Toggle Timeline*, *Toggle Tileset*, *Toggle Preview*, *Toggle Layer Visibility*, *Toggle Word Wrap*. The
  sides already say *Show* or *Hide*.
  *Do:* the same for these, and *Comment Line* or *Uncomment Line*.
- [x] **11. Names only a programmer of editors knows.** *Trigger Suggest*, *Trigger Parameter Hints*, *Show Hover*.
  *Do:* *Show Suggestions*, *Show Parameters*, *Show Documentation*, and keep the old names as words to search for.
- [x] **12. Shortcuts that already mean something.** ⌃Space changes the input source for everybody who writes in two languages, so
  suggestions never open. ⌘E is *Use Selection for Find* and ⌘J *Jump to Selection* in every Mac text editor. Here they
  show the source and the bottom panel.
  *Do:* add ⌥Escape for suggestions, as Xcode has, give ⌘E and ⌘J their own meaning in code, and find others for the two.
  ([Keyboards](https://developer.apple.com/design/human-interface-guidelines/keyboards))
- [x] **13. Settings are a dialog over the window.** On a Mac they are a window of their own, named after its page, so a change can be seen
  beside them. Now the window behind is dimmed, also while a theme is chosen. The page seen last is there again until the app ends.
  *Do:* a window, as panels can have already (`windows.rs`), and remember the page.
  ([Settings](https://developer.apple.com/design/human-interface-guidelines/settings))
- [x] **14. The app's own light and dark.** Apple advises against such a setting. It begins with *System*, which is right, but a button at the bottom of
  *Files* and a command in *View* change it for good with one press, and after that the app doesn't follow the system.
  *Do:* take away the button and the command, and keep the choice under *Appearance*, next to the themes.
  ([Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode))
- [x] **15. What matters is at the bottom of a sidebar.** The game, the documentation and the settings are at the lower edge of *Files*, and are gone with
  it when that panel is closed or moved.
  *Do:* the game at the top, as its name in the toolbar. The other two are in the menu bar.
  ([Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars))
- [x] **16. The system doesn't know the window.** It is always called *Lumen Studio*, in the *Window* menu, Mission Control and for VoiceOver, while the title that is drawn is right.
  No unsaved dot in the close button, no file to drag from the title. Rune has `set_title`, `set_document_edited` and `set_represented_file`.
  ([Windows](https://developer.apple.com/design/human-interface-guidelines/windows))
- [x] **17. The main window forgets its place.** Its size and position aren't kept. Those of panels in windows of their own are.
  ([Launching](https://developer.apple.com/design/human-interface-guidelines/launching))
- [x] **18. A window in the back looks like the one in front**, but for its three buttons.
  *Do:* a quieter toolbar and selection, with `window_focused()`.
- [x] **19. Context menus are like the menu bar.** They show shortcuts, and dim what can't be done, such as *Rename…* for several files. Apple leaves out both.
  ([Context menus](https://developer.apple.com/design/human-interface-guidelines/context-menus))
- [x] **20. Files only come in.** They can't be dragged to the Finder or another app, and ⌥ doesn't copy while dragging in the list.
  ([Drag and drop](https://developer.apple.com/design/human-interface-guidelines/drag-and-drop))

## Then: polish

- [x] **21. "…" isn't always right.** *New Game* and *Open Game* on the first page open something and have none. *Rename…* has one, but the name is written in its place, as in the Finder.
- [x] **22. What the title asks isn't what the button does.** *Are you sure you want to delete…?* and then *Move to Trash*.
  *Do:* *Move 3 items to the Trash?* It is gone with 6.
- [x] **23. Small things to press.** Under 20 points are the × of a tab (18), colors of a palette (18), folding (16 wide), names of animations (16) and colors in code (12).
  *Do:* keep how they look, and make what is pressed 20.
  *Left:* the arrows that fold are drawn by Rune, 16 wide.
- [x] **24. Letters under 10 points.** 9.5 under the knobs of a song (`TINY` in `knob.rs`).
- [x] **25. Long tooltips.** That of a file seen for a moment has 85 letters, and those of colors say the same two things on each.
  *Do:* say it once, in the bar below.
- [x] **26. On and off by color alone.** The bar under *Wave*, *Drive* and the other parts of an instrument is blue or grey.
  *Do:* a shape as well, such as a full and an empty one.
- [ ] **27. Too many distances.** The views use 20 different ones from 1 to 28 points, with 5, 7, 9, 10, 11 and 14 among them, and at least
  a dozen sizes of text outside `theme.rs`.
  *Do:* the ones in the guidelines, one view at a time, with pictures of before and after.
- [x] **28. The chat doesn't say that it can be wrong.** It says well where messages go and where keys are.
  *Do:* one line where a chat begins.
  ([Generative AI](https://developer.apple.com/design/human-interface-guidelines/generative-ai))
- [ ] **29. Nobody hears that a long build or a chat is done** while they are in another app.
  *Do:* a bounce of the icon in the Dock (`request_attention`), and nothing more. It needs the handle of the main window, and a Mac to try it on.
- [ ] **30. *Undo* doesn't say what it undoes**, as in *Undo Move Layer*. The tooltips, the menus of the editors and the palette
  say it now. The menu bar of a Mac still doesn't, as Rune has these two there.
- [ ] **31. The app icon has one look.** macOS now also has dark, clear and tinted icons, made of layers in Icon Composer.
  ([App icons](https://developer.apple.com/design/human-interface-guidelines/app-icons))

## Then: one way for one thing

These came up while the [style](style-guide.md), [component](component-guide.md) and [copy](copy-guide.md) guides were written.
Tests find all of these by now. `crates/studio/src/tests/consistent/known.txt` has each place that is left, so none is added.

- [x] **32. One kind of file, two colors.** A sprite was orange in a new tab and purple in its dialog; so were a map, a sound, a song, a game and a package.
- [x] **33. Enter doesn't press the main button** in most dialogs, and what deletes isn't red in most menus.
- [x] **34. A chat is deleted at once**, with no question and no way back.
- [x] **35. Two names for one thing**, and reasons that begin small and end without a full stop.
- [ ] **36. Heights.** Rows are 22 to 30 tall in 39 places that aren't 24, 28 or 32, and heads and bars of a panel have six heights.
  *Do:* the heights in the style guide, one view at a time.
- [ ] **37. Sides of a panel.** Words begin 10, 12 or 14 from its edge. *Do:* 12.
- [x] **38. Headings in two strengths.** 13 are `muted` and 6 `soft`; names of values are both as well. *Do:* `soft`.
- [x] **39. A chosen tool looks two ways.** It is raised for sprites and maps, and filled for fonts, songs and instruments. *Do:* raised.
- [ ] **40. Pop-up buttons have four looks**, and choosing one of a few has seven. *Do:* `drop_down` in `view/sprite.rs`, and a segmented control for words.
- [ ] **41. Empty views** are written anew in about ten places, and `look.empty` has no room for a button.
- [x] **42. VoiceOver doesn't hear what is chosen** among layers, tracks, chats and swatches, nor whether *Zoom to Fit* and *Loop* are on.
  Nine groups to choose from have no `radiogroup`, and five grips have no role and no label.
- [ ] **43. Corners and icons as bare numbers.** About 100 corners of 3 to 6, and icons of 13. *Do:* the names in `theme.rs`.
- [x] **44. *Increase Contrast* leaves `hover` and `select` as they are.**
- [ ] **45. Rune's motion.** Its controls and menus take 0.25 to 0.3 seconds, longer than `SLIDE`.
- [ ] **46. Built more than once:** the frame of a dialog, the stepper with − and +, the name before a control, the eye and the lock.

## What follows already

- **Zoom and pan** are as Apple has them, in every editor (#71).
- **Nothing is lost:** files save by themselves, unsaved work comes back after a crash, a file that changed on disk asks.
- **The game, tabs and panels** come back at the start.
- **Reduce Motion** is followed. What somebody reads is there at once.
- **Names for VoiceOver:** every control that was found has a role and a label.
- **Shortcuts** can be found in the menu bar, tooltips, palette and a page of the settings.
- **The menu bar** has standard titles in the standard order, and About, Services, Hide and Quit. Sides say *Show* or *Hide*.
- **Dialogs** name what their buttons do, with *Cancel* and the main button where a Mac has them. Escape cancels.
- **The Trash** is the system's.
- **Settings** are few, work at once, are laid out as in System Settings, and can be searched.
- **The guides are held to by tests** in every scene: contrast, words that are cut off, tooltips, labels, sizes, distances, colors, names and texts.
- **Each setting** is found by its name, and does something.
- **Empty views** say what goes there. The first page has one main button.
- **The chat** asks before it runs or deletes something, its changes can be seen and undone, keys are in the Keychain, and the app is complete without it.
- **Errors** say what happened, where it happened, in plain words.
- **The smallest window**, 640 × 420, still works.

## Not tried

These need a Mac, and somebody in front of it:

- [ ] VoiceOver from start to end: open a game, change a line, run it.
- [ ] Full screen, its item in *View*, and what the toolbar does there.
- [ ] *Window*: which items macOS adds by itself.
- [ ] Pinching and scrolling with two fingers on a real trackpad.
- [ ] *Reduce Transparency* and *Keyboard navigation* in System Settings.
- [ ] The icon in the Dock beside others, in every style of icons.

## Which pages of Apple's were used

**In the guidelines and here:** accessibility, alerts, app icons, boxes, branding, buttons, color, color wells, combo boxes, context menus, dark mode, design principles, designing for macOS,
disclosure controls, Dock menus, drag and drop, edit menus, entering data, feedback, file management, focus and selection, generative AI, gestures, going full screen, icons, images, inclusion,
keyboards, labels, launching, layout, lists and tables, loading, materials, menus, modality, motion, multitasking, notifications, offering help, onboarding, outline views, panels, pickers, playing audio, pointing
devices, pop-up buttons, popovers, privacy, progress indicators, pull-down buttons, scroll views, search fields, searching, segmented controls, settings, sheets, sidebars, sliders, split views, steppers,
tab views, text fields, text views, the menu bar, toggles, toolbars, typography, undo and redo, VoiceOver, windows and writing.

**Not about an app like this:** those for iPhone, iPad, Apple Watch, Apple TV and Apple Vision Pro and their inputs, and those for a service or device that Lumen Studio
doesn't use, such as Apple Pay, HealthKit, Maps, Siri, SharePlay, widgets, iCloud, Game Center, sign-in and in-app purchase. Printing is one of them on purpose.
*Right to left* will matter once the app is in other languages. *Designing for games* and *Game controls* are about what people make with Lumen.
