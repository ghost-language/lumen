//! Finding something in the text that is open, and going to a line of it.

use std::ops::Range;
use std::rc::Rc;

use rune::{TextEdit, Tx};
use studio_core::code::{Caret, Search};

use crate::app::App;
use crate::text::TextEditor;

/// More of what was found isn't marked, which would only be slow.
pub const MOST_SHOWN: usize = 2_000;

/// What is looked for. It is the same in every file.
#[derive(Default)]
pub struct Finding {
    pub is_open: bool,
    /// Whether what is written instead can be typed too.
    pub is_replacing: bool,
    pub words: TextEdit,
    pub with: TextEdit,
    pub search: Search,
    /// The part of the text that is looked through, if it isn't all of it.
    pub within: Option<Range<usize>>,
    /// Where the caret was when it was opened, from where the first one is looked for.
    from: usize,
    /// The number of a line to go to, while it is typed.
    pub line: Option<TextEdit>,
    /// Where the carets were before, which Escape goes back to.
    line_from: Vec<Caret>,
}

/// What was found: every one, which of them is selected, and why nothing can be.
#[derive(Default)]
pub struct Found {
    pub all: Rc<Vec<Range<usize>>>,
    pub at: Option<usize>,
    pub why: Option<String>,
}

impl Finding {
    /// Looks through a text.
    pub fn look(&self, editor: &TextEditor) -> Found {
        let finder = match self.search.finder() {
            Ok(Some(finder)) => finder,
            Ok(None) => return Found::default(),
            Err(why) => return Found { why: Some(why), ..Found::default() },
        };
        let all = editor.find(&self.search, &finder, self.within.as_ref());
        let (from, to) = editor.edit.range();
        let at = all.binary_search_by_key(&from, |it| it.start).ok();
        let at = at.filter(|it| all[*it].end == to);
        Found { all, at, why: None }
    }
}

impl App {
    /// Opens the bar that finds, with what is selected in it.
    pub fn begin_finding(&mut self, is_replacing: bool, tx: &mut Tx) {
        let Some(editor) = self.text() else { return };
        // The text goes down at once, as somebody reads it.
        tx.instant();
        let (from, to) = editor.edit.range();
        let chosen = editor.chosen_words().to_owned();
        let finding = &mut self.finding;
        finding.line = None;
        let was_open = std::mem::replace(&mut finding.is_open, true);
        finding.is_replacing = is_replacing || was_open && finding.is_replacing;
        finding.from = from;
        if !chosen.is_empty() {
            finding.search.words = chosen.clone();
            finding.words.replace_text(chosen);
        }
        if !was_open {
            // Lines that are selected are what is looked through.
            let lines = self.text().map(|it| it.text()[from..to].contains('\n'));
            self.finding.within = lines.unwrap_or(false).then_some(from..to);
        }
        let words = &mut self.finding.words;
        words.set_selection(0, words.text.len());
        tx.focus_when_shown("find-words", false);
    }

    /// Looks for what is selected from now on, as *Find Next* does.
    pub fn find_chosen(&mut self) {
        let chosen = self.text().map(|it| it.chosen_words().to_owned()).unwrap_or_default();
        if !chosen.is_empty() {
            self.finding.words.replace_text(chosen.clone());
            self.finding.search.words = chosen;
        }
    }

    pub fn end_finding(&mut self, tx: &mut Tx) {
        tx.instant();
        self.finding.is_open = false;
        self.finding.within = None;
        self.write_here(tx);
    }

    /// Takes what was typed, and goes to the first one after where it began.
    pub fn look_for_typed(&mut self, tx: &mut Tx) {
        self.finding.search.words = self.finding.words.text.clone();
        self.look_from(self.finding.from, tx);
    }

    /// Changes how it is looked for.
    pub fn change_search(&mut self, change: impl FnOnce(&mut Search), tx: &mut Tx) {
        change(&mut self.finding.search);
        self.look_from(self.finding.from, tx);
    }

    fn look_from(&mut self, from: usize, tx: &mut Tx) {
        let Some(editor) = self.text() else { return };
        let found = self.finding.look(editor).all;
        let next = found.iter().find(|it| it.start >= from).or(found.first()).cloned();
        if let (Some(next), Some(editor)) = (next, self.text_mut()) {
            editor.go_to(next);
            self.follow_spot(tx);
        }
    }

    /// Goes to the next one, or the one before. After the last comes the first.
    pub fn step_found(&mut self, is_forward: bool, tx: &mut Tx) {
        let Some(editor) = self.text() else { return };
        let found = self.finding.look(editor).all;
        let (from, to) = editor.edit.range();
        let next = if is_forward {
            found.iter().find(|it| it.start >= to && it.start > from).or(found.first())
        } else {
            found.iter().rfind(|it| it.end <= from).or(found.last())
        };
        let Some(next) = next.cloned() else { return };
        self.finding.from = next.start;
        if let Some(editor) = self.text_mut() {
            editor.go_to(next);
        }
        self.follow_spot(tx);
    }

    /// Writes what is typed in the place of the one that is selected and goes to the next, or of
    /// all of them.
    pub fn replace_found(&mut self, is_all: bool, tx: &mut Tx) {
        let Ok(Some(finder)) = self.finding.search.finder() else { return };
        let Some(editor) = self.text() else { return };
        let Found { all, at, .. } = self.finding.look(editor);
        let with = self.finding.with.text.clone();
        let those = match at {
            _ if is_all => all.to_vec(),
            Some(at) => vec![all[at].clone()],
            None => return self.step_found(true, tx),
        };
        if those.is_empty() {
            return;
        }
        let Some(editor) = self.text_mut() else { return };
        let long = editor.text().len();
        editor.replace(&finder, &those, &with);
        let by = editor.text().len() as isize - long as isize;
        if let Some(within) = &mut self.finding.within {
            within.end = within.end.saturating_add_signed(by);
        }
        self.has_typed();
        if !is_all {
            self.step_found(true, tx);
        }
    }

    /// Looks only through what is selected, or through everything again.
    pub fn turn_within(&mut self, tx: &mut Tx) {
        let chosen = self.text().map(|it| it.edit.range()).filter(|it| it.0 < it.1);
        self.finding.within = match (&self.finding.within, chosen) {
            (None, Some((from, to))) => Some(from..to),
            _ => None,
        };
        let from = self.finding.within.as_ref().map_or(self.finding.from, |it| it.start);
        self.look_from(from, tx);
    }

    // Going to a line.

    pub fn ask_for_line(&mut self, tx: &mut Tx) {
        // Asked once more, it still goes back to where it began.
        if self.finding.line.is_none() {
            self.finding.line_from = self.text().map(TextEditor::carets).unwrap_or_default();
        }
        let line = self.text().map(|it| it.known().line_of(it.edit.focus) + 1);
        let mut typed = TextEdit::new(line.unwrap_or(1).to_string());
        typed.set_selection(0, typed.text.len());
        self.finding.is_open = false;
        self.finding.line = Some(typed);
        tx.focus_when_shown("line-field", false);
    }

    /// Closes the field with the number. The line that is seen stays, or it is again the one from before.
    pub fn end_line(&mut self, is_taken: bool, tx: &mut Tx) {
        self.finding.line = None;
        let from = std::mem::take(&mut self.finding.line_from);
        if !is_taken && !from.is_empty() {
            if let Some(editor) = self.text_mut() {
                editor.set_carets(&from);
            }
            self.follow_spot(tx);
        }
        self.write_here(tx);
    }

    /// Goes to the line that is typed so far.
    pub fn go_to_typed_line(&mut self, tx: &mut Tx) {
        let typed = self.finding.line.as_ref().map(|it| it.text.trim().to_owned());
        let mut parts = typed.iter().flat_map(|it| it.split([':', ',', ' ']));
        let mut number = || parts.next()?.parse::<usize>().ok();
        let (Some(line), column) = (number(), number()) else { return };
        if let Some(editor) = self.text_mut() {
            let line = line.clamp(1, editor.known().starts.len()) - 1;
            let mut at = editor.line_start(line);
            if let Some(column) = column {
                let start = editor.known().starts[line];
                let words = editor.text()[start..].lines().next().unwrap_or_default();
                let far = words.char_indices().nth(column.saturating_sub(1));
                at = start + far.map_or(words.len(), |it| it.0);
            }
            editor.go_to(at..at);
        }
        self.follow_spot(tx);
    }
}
