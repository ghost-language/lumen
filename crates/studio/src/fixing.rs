//! Quick fixes: what can be done at once about something that is wrong in a program, in a menu
//! at the caret and on the cards that say what is wrong.

use rune::{Key, KeyEvent, Tx};
use studio_core::code::{Ask, Fix};

use crate::app::App;
use crate::suggesting::Why;
use crate::text_act::TextAct;

/// What can be done about the problem that somebody looks at.
#[derive(Debug, Default)]
pub struct Fixing {
    /// Which one was asked about: in which file as it was when, and at which byte.
    asked: Option<(String, u64, usize)>,
    /// What was answered.
    all: Vec<Fix>,
    /// Which row of the menu is chosen, while that is open.
    pub chosen: Option<usize>,
    /// Whether the menu opens with the answer.
    opens: bool,
}

impl App {
    /// The problem that is looked at: its report is open, or it is on the card.
    fn problem_seen(&self) -> Option<usize> {
        let editor = self.text().filter(|it| it.is_ghost())?;
        let at = editor.open.or_else(|| self.card()?.problem)?;
        editor.known().problems.get(at).map(|it| it.range.start)
    }

    /// Asks what can be done about the problem that is looked at, once for each.
    pub fn look_for_fixes(&mut self) {
        if let Some(at) = self.problem_seen() {
            self.ask_for_fixes(at);
        }
    }

    fn ask_for_fixes(&mut self, at: usize) {
        let Some(editor) = self.text() else { return };
        let asked = (editor.path.clone(), editor.edit.content_revision(), at);
        if self.fixing.asked.as_ref() == Some(&asked) {
            return;
        }
        let wrong = editor.known().problems.iter().map(|it| it.range.start).collect();
        self.fixing.asked = Some(asked);
        self.fixing.all.clear();
        self.ask(Ask::Fixes(wrong), Why::Say, at);
    }

    /// Takes what was answered.
    pub fn take_fixes(&mut self, all: Vec<Fix>) {
        self.fixing.all = all;
        if std::mem::take(&mut self.fixing.opens) {
            self.open_fixes();
        }
    }

    fn open_fixes(&mut self) {
        if self.fixing.all.is_empty() {
            self.art.said = Some("No quick fixes available.".to_owned());
        } else {
            self.end_suggesting();
            self.fixing.chosen = Some(0);
        }
    }

    /// What can be done about a problem, as far as that is known.
    pub fn fixes_of(&self, at: usize) -> &[Fix] {
        let is_it = |editor: &crate::text::TextEditor| {
            let asked = self.fixing.asked.as_ref();
            asked.is_some_and(|(path, revision, place)| {
                (path, *revision, *place) == (&editor.path, editor.edit.content_revision(), at)
            })
        };
        if self.text().is_some_and(is_it) { &self.fixing.all } else { &[] }
    }

    /// The menu that is open: where it is, and which row is chosen.
    pub fn fix_menu(&self) -> Option<(usize, usize)> {
        let (at, chosen) = (self.fixing.asked.as_ref()?.2, self.fixing.chosen?);
        (!self.fixes_of(at).is_empty()).then_some((at, chosen))
    }

    /// Opens the menu for the problem at the caret, or else the first one in its line.
    pub fn begin_fixing(&mut self) {
        let Some(editor) = self.text() else { return };
        let caret = editor.caret()[1];
        let known = editor.known();
        let line = known.line_of(caret);
        let is_here = |range: &std::ops::Range<usize>| range.start <= caret && caret <= range.end;
        let problems = || known.problems.iter().map(|it| &it.range);
        let found = problems()
            .find(|it| is_here(it))
            .or_else(|| problems().find(|it| known.line_of(it.start) == line))
            .map(|it| it.start);
        drop(known);
        let Some(at) = found else {
            self.art.said = Some("No quick fixes available.".to_owned());
            return;
        };
        let is_known = !self.fixes_of(at).is_empty();
        self.ask_for_fixes(at);
        if is_known { self.open_fixes() } else { self.fixing.opens = true }
    }

    /// The keys that go through the menu. Any other closes it.
    pub fn fix_on_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let Some((at, chosen)) = self.fix_menu() else {
            self.fixing.chosen = None;
            return false;
        };
        if matches!(key.key, Key::Modifier { .. }) || TextAct::Fix.is_key(key, tx) {
            return true;
        }
        let last = self.fixes_of(at).len() - 1;
        self.fixing.chosen = match key.key {
            Key::Up => Some(chosen.checked_sub(1).unwrap_or(last)),
            Key::Down => Some(if chosen == last { 0 } else { chosen + 1 }),
            _ => None,
        };
        if matches!(key.key, Key::Enter | Key::Tab) {
            self.fix(chosen, tx);
        }
        matches!(key.key, Key::Up | Key::Down | Key::Enter | Key::Tab | Key::Escape)
    }

    /// Does one of what can be done.
    pub fn fix(&mut self, row: usize, tx: &mut Tx) {
        let Some(at) = self.fixing.asked.as_ref().map(|it| it.2) else { return };
        let Some(fix) = self.fixes_of(at).get(row).cloned() else { return };
        self.fixing = Fixing::default();
        self.end_suggesting();
        if let Some(editor) = self.text_mut() {
            editor.open = None;
            editor.apply(&fix.changes);
        }
        self.suggest_nothing();
        self.has_typed();
        self.write_here(tx);
    }
}
