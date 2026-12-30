---
name: lumen-ui
description: Keeps the interface of Lumen Studio clean and consistent with exact checks and a fixed way of looking at pictures. Use it whenever something that people see, read or press in Lumen Studio is added, changed, moved, renamed or reviewed - a dialog, panel, button, menu, setting, tooltip, icon, color, spacing, shortcut, error text or empty view - also if the request is only "add a command", "fix this bug in the panel" or "make it look better" and doesn't mention design, accessibility or consistency. Also use it for an audit of the app, and before a pull request that touches `crates/studio/src`.
---

# The interface of Lumen Studio

The rules are in `docs/`, and only there. This skill makes sure that they are followed: what can be measured is measured by
tests, over every scene of the app, and what can't be is looked at in the same pictures with the same questions each time.
So two people who follow it come to the same answer.

| Page | Has |
|---|---|
| `docs/design.md` | The principles, and *Where Lumen differs* from Apple's guidelines |
| `docs/style-guide.md` | Colors, letters, distances, heights, corners, icons, motion, states |
| `docs/component-guide.md` | Which part to take, and all that each part has to do |
| `docs/copy-guide.md` | Names, capitals, punctuation, the word list |
| `docs/design-audit.md` | What doesn't follow them yet, and is known |

If a rule is missing or wrong, change the page, and don't work around it. Nothing here repeats what they say, because two
copies soon say two things.

## Before you change something

1. **Find what is there already.** Most of what looks inconsistent began as a second way to do something. Look at the first
   table of the component guide for the part, in `commands.rs` for the command, in the word list for the word and in `icons.rs`
   for the icon. Open the view that comes closest and read how it does it.
2. **Read the sections that are about it**, not the whole guides, which are long. `grep -n '^#' docs/component-guide.md` lists them.

   | What it is | Component guide | Copy guide |
   |---|---|---|
   | Anything | *What is true for all of them* | *Names*, *Capitals*, and its words in *Word list* |
   | A button in a bar, a tool | *Icon button* or *Toggle*, *Options bar* or *Toolbar* | *Commands and menus*, *Tooltips* |
   | A command, a menu, a key | *Pull-down menu*, *Context menu* | *Commands and menus*, *Keys* |
   | A setting | *Settings page* and its control | *Fields and settings* |
   | A field or a choice | The part itself | *Fields and settings*, *Numbers and units* |
   | A dialog or a question | *Dialog*, *Question*, *Main button* | *Dialogs*, *Buttons* |
   | A panel or a list | *Panel*, *List* or *Tree*, *Empty view* | *Empty views* |
   | Something that went wrong | *Error*, *Note over a file* | *Errors, problems and warnings* |

   Every word in the *Not* column of the word list is held to by a test, so a new one there is asked of the whole app.
3. **Say where it goes.** Whatever can be done is a command, in `commands.rs` and in one menu. What is about one thing is in
   its context menu as well. A bar only has what is used often.
4. **Take the pictures of before**, of the scenes that show it: `scripts/look.sh before map tiles`. It builds the code as it is, so begin to
   edit once they are made. Afterwards nobody can say what moved.

## While you change it

- Make it from parts that exist. A size, a color or a distance that you type as a number is nearly always one that has a name.
- Give it all its states at once: empty, wrong, too long, disabled, chosen, with the keys, and while it loads.
- **Give it a scene.** The checks only know what a scene shows, so a dialog without one is never looked at again. Add it to
  `SCENES` in `app.rs`, one for each state that looks different. This is what keeps the rules true for what comes later.

## Check

```bash
.claude/skills/lumen-ui/scripts/check.sh map tiles   # these scenes, after each change
.claude/skills/lumen-ui/scripts/check.sh             # everything, once, before you are done
```

Without scenes it runs all tests of the app, and the checks are among them, so there is nothing to run after it.

It answers with one line for each thing that is wrong: the rule, where it is, what it should be, and the scenes that show it.
Put it right in the view, or in the shared part if the line is the same in many places.

**The line going away isn't the goal.** Two controls that touched no longer do if one of them is cut off, and that is worse. Ask
what somebody would want to see there, make that, and look at the place again in the picture. If you catch yourself moving a
number until the check is quiet, stop and look at why there is no room.

`crates/studio/src/tests/consistent/known.txt` has what was wrong before a rule was made. It only gets shorter. **Don't add to
it to get done:** a line there is a decision of whoever owns Lumen, and has a reason over it. If you believe that a rule is
wrong, say so and show the picture. A line says which things it is about, so another one like them is new. If you put something
right that is in it, run the check with `LUMEN_UI_TIDY=1`, which takes the line out.

## Look

A window can pass each check and still be ugly. So look at it, always in the same way:

```bash
.claude/skills/lumen-ui/scripts/look.sh after map tiles
```

It makes five pictures of each scene: dark, light, with more contrast, at 200%, and as small as the window gets. Open them and
answer the questions in [references/by-eye.md](references/by-eye.md), beside the picture of before. Look at the edges of what
you changed at full size: a gap of 0 or a line that is one point off doesn't show in a whole window.

## Use it

What a picture of a scene can't show is what happens. So press it, as somebody would:

```bash
.claude/skills/lumen-ui/scripts/press.sh sprite                                 # what can be pressed there, with its keys
.claude/skills/lumen-ui/scripts/press.sh dim.png sprite press:grid              # off, as it begins on
.claude/skills/lumen-ui/scripts/press.sh tip.png sprite point:grid              # its tooltip
.claude/skills/lumen-ui/scripts/press.sh keys.png sprite key:Tab key:Enter type:12  # only with the keys
SETTINGS='code-tab-size 8' .claude/skills/lumen-ui/scripts/press.sh set.png text key:Tab   # what a setting does
```

Compare it with the picture without the step. **If only the button has changed, it does nothing**, and nothing else matters as
much. Then the questions under *Used* in the same list.

## Before you are done

- [ ] `check.sh` without scenes says that all is right, and `known.txt` isn't longer.
- [ ] It was pressed, pointed at and used with the keys alone.
- [ ] Each question of `by-eye.md` was answered for each scene that changed.
- [ ] A new part, word or rule is in its guide, a finding that was fixed is ticked in the audit, and `docs/` says what the app
      does.

## What to tell

Say what changed for who uses the app, show the pictures of before and after in dark and light, and then:

- what the checks said;
- what you saw with your own eyes and put right;
- what you left, with its reason, and whether it is in the audit.

## Only looking: a review or an audit

Don't change anything. Run `check.sh` without scenes in the background, as nothing tells which scenes a change is seen in, and
meanwhile look at the pictures and use what is new. The checks find what can be measured. What they can't is whether it does
anything, whether it is in the right place, and whether it should be there at all, so give your time to that. Of a change that is
made already there is no picture of before: hold it beside the editor or panel that is most like it. List what you find from
worst to least: what somebody can't do or read, then what misleads them, then what is only uneven. Each finding has the scene, what is wrong, the sentence of the guide that it breaks, and what to do. If no guide has
such a sentence it is an opinion: say so, or propose the sentence. A finding that a test could have made is worth a rule:
`crates/studio/src/tests/consistent.rs` says how one is written.
