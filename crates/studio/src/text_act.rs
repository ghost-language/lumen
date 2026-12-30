//! Everything that can be done to the text that is open. It is a part of the list of commands,
//! and the keys, the menus and the tooltips are made from it as well.

use rune::{Chord, Icon, Key, KeyEvent, TextEdit, Tx};
use studio_core::code::{Ask, Indent, LineAct};

use crate::app::{App, Over};
use crate::icons;

/// Something that can be done to a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAct {
    Undo,
    Redo,
    Find,
    Replace,
    /// Looks for what is selected, without the bar that finds.
    FindThis,
    Next,
    Last,
    GoToLine,
    /// Scrolls to where the caret is.
    ToCaret,
    Line(LineAct),
    CaretAbove,
    CaretBelow,
    NextSame,
    AllSame,
    Grow,
    Shrink,
    ToBracket,
    Fold,
    Unfold,
    FoldAll,
    UnfoldAll,
    Format,
    ToSpaces,
    ToTabs,
    Trim,
    Wrap,
    NextProblem,
    LastProblem,
    Fix,
    /// Opens the picker of the color at the caret, or of the next one in its line.
    Color,
    Suggest,
    ShowCall,
    Explain,
    ToMade,
    ToName,
    Rename,
    Uses,
    Read,
    Back,
    Forth,
}

use TextAct::*;

/// What it is called, its icon, and its keys: on a Mac, and elsewhere if they are others.
type Row = (TextAct, &'static str, &'static Icon, &'static str, &'static str);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (Undo, "Undo", &icons::UNDO, "mod+z", ""),
    (Redo, "Redo", &icons::REDO, "mod+shift+z", ""),
    (Find, "Find", &icons::SEARCH, "mod+f", ""),
    (Replace, "Replace", &icons::REPLACE, "mod+alt+f", "mod+h"),
    (FindThis, "Use Selection for Find", &icons::SEARCH, "mod+e", ""),
    (Next, "Find Next", &icons::DOWN, "mod+g", "f3"),
    (Last, "Find Previous", &icons::UP, "mod+shift+g", "shift+f3"),
    (GoToLine, "Go to Line…", &icons::ENTER, "ctrl+g", ""),
    (ToCaret, "Jump to Selection", &icons::CARET, "mod+j", ""),
    (Line(LineAct::Up), "Move Line Up", &icons::UP, "alt+up", ""),
    (Line(LineAct::Down), "Move Line Down", &icons::DOWN, "alt+down", ""),
    (Line(LineAct::CopyUp), "Copy Line Up", &icons::COPY, "alt+shift+up", ""),
    (Line(LineAct::CopyDown), "Copy Line Down", &icons::COPY, "alt+shift+down", ""),
    (Line(LineAct::Delete), "Delete Line", &icons::DELETE, "mod+shift+k", ""),
    (Line(LineAct::Comment), "Comment or Uncomment Line", &icons::COMMENT, "mod+/", ""),
    (Line(LineAct::Below), "Insert Line Below", &icons::PLUS, "mod+enter", ""),
    (Line(LineAct::Above), "Insert Line Above", &icons::PLUS, "mod+shift+enter", ""),
    (Line(LineAct::Join), "Join Lines", &icons::MERGE, "ctrl+j", "-"),
    (CaretAbove, "Add Cursor Above", &icons::CARET, "mod+alt+up", ""),
    (CaretBelow, "Add Cursor Below", &icons::CARET, "mod+alt+down", ""),
    (NextSame, "Add Next Occurrence", &icons::SELECT_ONE, "mod+d", ""),
    (AllSame, "Select All Occurrences", &icons::SELECT, "mod+shift+l", ""),
    (Grow, "Expand Selection", &icons::SELECT, "ctrl+shift+mod+right", "alt+shift+right"),
    (Shrink, "Contract Selection", &icons::SELECT, "ctrl+shift+mod+left", "alt+shift+left"),
    (ToBracket, "Go to Bracket", &icons::BRACKETS, "mod+shift+\\", ""),
    (Fold, "Fold", &icons::CHEVRON_RIGHT, "mod+alt+[", "ctrl+shift+["),
    (Unfold, "Unfold", &icons::CHEVRON_DOWN, "mod+alt+]", "ctrl+shift+]"),
    (FoldAll, "Fold All", &icons::CHEVRON_RIGHT, "-", ""),
    (UnfoldAll, "Unfold All", &icons::CHEVRON_DOWN, "-", ""),
    (Format, "Format Document", &icons::WAND, "alt+shift+f", ""),
    (ToSpaces, "Convert Indentation to Spaces", &icons::INDENT, "-", ""),
    (ToTabs, "Convert Indentation to Tabs", &icons::INDENT, "-", ""),
    (Trim, "Trim Trailing Whitespace", &icons::CUT, "-", ""),
    (Wrap, "Wrap Lines", &icons::WRAP, "alt+z", ""),
    (NextProblem, "Next Problem", &icons::PROBLEM, "f8", ""),
    (LastProblem, "Previous Problem", &icons::PROBLEM, "shift+f8", ""),
    (Fix, "Quick Fix…", &icons::FIX, "mod+.", ""),
    (Color, "Edit Color…", &icons::COLORS, "-", ""),
    (Suggest, "Show Suggestions", &icons::HELP, "ctrl+space", ""),
    (ShowCall, "Show Parameters", &icons::FUNCTION, "mod+shift+space", ""),
    (Explain, "Show Documentation", &icons::HELP, "mod+shift+i", ""),
    (ToMade, "Go to Definition", &icons::TEXT_SEARCH, "f12", ""),
    (ToName, "Go to Symbol in File…", &icons::LIST_TREE, "mod+shift+o", ""),
    (Rename, "Rename Symbol", &icons::PENCIL, "f2", ""),
    (Uses, "Find All References", &icons::LIST_TREE, "shift+f12", ""),
    (Read, "Open Documentation", &icons::PAGE, "f1", ""),
    (Back, "Go Back", &icons::COME_BACK, "ctrl+-", "alt+left"),
    (Forth, "Go Forward", &icons::GO_ON, "ctrl+shift+-", "alt+right"),
];

impl TextAct {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    /// What it is called in a list of all: whatever it would do now.
    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// What it would do now.
    pub fn name(self, app: &App) -> &'static str {
        match (self, app.text()) {
            (Line(LineAct::Comment), Some(editor)) if editor.is_commented() => "Uncomment Line",
            (Line(LineAct::Comment), Some(_)) => "Comment Line",
            _ => self.title(),
        }
    }

    /// Whether it is on, if it is something that stays on.
    pub fn is_on(self, app: &App) -> Option<bool> {
        (self == Wrap).then_some(app.settings.code.wraps)
    }

    /// What else it is looked for as, by those who know it from another editor.
    pub fn known_as(self) -> &'static str {
        match self {
            Line(LineAct::Comment) => "Toggle Line Comment",
            Wrap => "Toggle Word Wrap",
            Suggest => "Trigger Suggest",
            ShowCall => "Trigger Parameter Hints",
            Explain => "Show Hover",
            _ => "",
        }
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    /// Its keys on this system, as they are in the list.
    pub fn first_chord(self) -> Option<&'static str> {
        let (.., mac, other) = *self.row();
        let is_mac = cfg!(target_os = "macos") || other.is_empty();
        Some(if is_mac { mac } else { other }).filter(|it| *it != "-")
    }

    fn chord(self) -> Option<Chord> {
        Chord::parse(self.first_chord()?).ok()
    }

    /// Whether a key is the one that does it.
    pub fn is_key(self, event: &KeyEvent, tx: &Tx) -> bool {
        // On a Mac, Control and Space change the language that is typed in. Xcode has this one.
        let other = (self == Suggest).then(|| Chord::parse("alt+escape").ok()).flatten();
        self.chord().into_iter().chain(other).any(|it| it.matches_tx(event, tx))
    }

    pub fn keys(self) -> Option<String> {
        let label = self.chord()?.label();
        // Elsewhere the keys of every other command stand beside each other too.
        Some(if cfg!(target_os = "macos") { label } else { label.replace('+', " ") })
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        let Some(editor) = app.text() else { return false };
        match self {
            Undo | Redo => editor.edit.has_history(),
            FindThis => !editor.chosen_words().is_empty(),
            Next | Last => !app.finding.search.words.is_empty(),
            Line(LineAct::Comment) => editor.can_comment(),
            Fold | FoldAll => !editor.known().folds.is_empty(),
            Unfold | UnfoldAll => editor.has_folded(),
            Format | Suggest | ShowCall | Explain | ToMade | ToName | Rename | Uses | Read => {
                editor.is_ghost()
            }
            Back | Forth => app.can_go(self == Back),
            Fix | NextProblem | LastProblem => !editor.known().problems.is_empty(),
            Color => app.settings.code.has_colors && editor.color_here().is_some(),
            _ => true,
        }
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, tx: &mut Tx) {
        if !self.can(app) {
            return;
        }
        match self {
            Find | Replace => return app.begin_finding(self == Replace, tx),
            FindThis => return app.find_chosen(),
            Next | Last => return app.step_found(self == Next, tx),
            GoToLine => return app.ask_for_line(tx),
            Fix => return app.begin_fixing(),
            Color => {
                if let Some(at) = app.text().and_then(crate::text::TextEditor::color_here) {
                    app.press_swatch(at, tx);
                }
                return;
            }
            Suggest => return app.suggest(Ask::Names),
            ShowCall => return app.suggest(Ask::Call),
            Explain => return app.suggest(Ask::Name),
            ToMade => {
                let at = app.text().map_or(0, |it| it.caret()[1]);
                return app.go_to_made(at);
            }
            ToName => {
                app.show_over(Some(Over::Palette), tx);
                app.typed = TextEdit::new("@");
                return;
            }
            Rename => return app.begin_renaming(tx),
            Uses => return app.find_uses(),
            Read => return app.read_about_caret(tx),
            Back | Forth => return app.go_back(self == Back, tx),
            Wrap => {
                app.settings.code.wraps = !app.settings.code.wraps;
                app.keep_settings();
                return;
            }
            _ => {}
        }
        if matches!(self, Undo | Redo) && app.step_renamed(self == Undo) {
            return;
        }
        let Some(before) = app.text().map(|it| it.edit.content_revision()) else { return };
        if self == Format {
            app.format();
        }
        let size = app.settings.code.indent_size;
        let Some(editor) = app.text_mut() else { return };
        match self {
            ToCaret => {
                let at = editor.caret()[1];
                editor.show(at);
            }
            Undo => editor.edit.undo(),
            Redo => editor.edit.redo(),
            Line(act) => editor.act(act),
            CaretAbove => _ = editor.edit.add_caret_above(None),
            CaretBelow => _ = editor.edit.add_caret_below(None),
            NextSame => {
                // The new one is seen, wherever it is.
                let before = editor.carets();
                if editor.edit.add_next_occurrence()
                    && let Some(new) = editor.carets().iter().find(|it| !before.contains(it))
                {
                    editor.show(new[1]);
                }
            }
            AllSame => editor.select_all_like(),
            Grow => editor.grow(true),
            Shrink => editor.grow(false),
            ToBracket => editor.go_to_bracket(),
            Fold => editor.fold_here(true),
            Unfold => editor.fold_here(false),
            FoldAll => editor.fold_all(true),
            UnfoldAll => editor.fold_all(false),
            ToSpaces => editor.convert_indent(Indent::spaces(size)),
            ToTabs => editor.convert_indent(Indent::TABS),
            Trim => editor.tidy(true, false),
            NextProblem => editor.step_problem(true),
            LastProblem => editor.step_problem(false),
            _ => {}
        }
        if matches!(self, Undo | Redo) {
            let at = editor.edit.focus;
            editor.show(at);
        }
        if editor.edit.content_revision() != before {
            app.has_typed();
        }
        app.follow_spot(tx);
    }
}

/// What a key does to the text that is open, before it is typed.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape && !Suggest.is_key(event, tx) {
        return escape(app, tx);
    }
    let is_it = |it: &&Row| it.0.is_key(event, tx);
    let Some((act, ..)) = ALL.iter().find(is_it) else { return false };
    // One that has nothing to do is still not typed, except where the system has its own.
    if matches!(act, Undo | Redo) && !act.can(app) {
        return false;
    }
    act.run(app, tx);
    true
}

/// Goes back by one: an open report closes, then the bar that finds, and then there is one caret.
fn escape(app: &mut App, tx: &mut Tx) -> bool {
    if app.finding.line.take().is_some() || std::mem::take(&mut app.finding.is_open) {
        tx.instant();
        app.write_here(tx);
        return true;
    }
    let Some(editor) = app.text_mut() else { return false };
    if editor.open.take().is_some() {
        return true;
    }
    let [from, to] = editor.caret();
    if editor.carets().len() > 1 {
        editor.set_carets(&[[from, to]]);
        return true;
    }
    if from != to {
        editor.set_carets(&[[to, to]]);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_can_be_read_and_does_one_thing() {
        for column in [0, 1] {
            let mut seen = Vec::new();
            for (act, _, _, mac, other) in ALL {
                let keys = if column == 0 || other.is_empty() { mac } else { other };
                if *keys == "-" {
                    continue;
                }
                let chord = Chord::parse(keys).unwrap_or_else(|why| panic!("{act:?}: {why}"));
                let written = chord.to_string();
                assert!(!seen.contains(&written), "{act:?} has the keys of another: {written}");
                seen.push(written);
            }
        }
    }
}
