//! What somebody writes in a file: a program, a shader, some data or a page.
//!
//! Rune's `TextEdit` has the text, the carets and what can be undone. What is known about the
//! text, such as its colours and which lines can be folded, is found again when it changes.

use std::cell::{Cell, Ref, RefCell};
use std::ops::Range;
use std::rc::Rc;

use rune::{Caret as RuneCaret, TextEdit};
use rune_kit::syntax::Syntax;
use rune_kit::{CodeLayoutHandle, FoldRange, GridEditState};
use studio_core::code::{
    self, Caret, Change, Colored, Entry, Finder, Indent, LineAct, Pair, Part, Problem, Search,
    difference, line_at,
};
use studio_core::table::Table;
use studio_core::{Coding, Edit, Kind, pictures_in_tables};

use crate::files::{self, Page};
use crate::saving::{Upkeep, Work};
use crate::view::across::Across;
use crate::writing::Writing;

/// Text longer than this is shown without colours, which take too long to find.
const MOST_COLORED: usize = 1_000_000;
/// A line longer than this wasn't written by hand, and is slow to draw with colours.
const LONGEST_COLORED: usize = 2_000;

/// What is known about a text as it is now.
#[derive(Default)]
pub struct Known {
    revision: u64,
    text: Rc<str>,
    /// What its pieces are, in order.
    pub parts: Vec<(Range<usize>, Part)>,
    pub colors: Rc<Vec<(Range<usize>, Syntax)>>,
    /// The colours that are written in it.
    pub swatches: Vec<Colored>,
    /// Where each line begins.
    pub starts: Vec<usize>,
    pub pairs: Vec<Pair>,
    /// What can be folded: the line that stays, and the last one that goes.
    pub folds: Vec<[usize; 2]>,
    /// Where the lines begin that are folded.
    folded: Vec<usize>,
    /// What is wrong in it, as it was found last, where it is now.
    pub problems: Vec<Problem>,
    /// It as a page, if it is Markdown.
    pub page: Option<Rc<Page>>,
    /// It as a table, if it is data that is one.
    pub table: Option<Rc<Table>>,
    is_changed: bool,
}

impl Known {
    pub fn is_folded(&self, line: usize) -> bool {
        self.starts.get(line).is_some_and(|it| self.folded.contains(it))
    }

    /// The line that a place is in.
    pub fn line_of(&self, at: usize) -> usize {
        line_at(&self.starts, at)
    }

    /// The colours that are written in a line.
    pub fn colors_in(&self, line: usize) -> impl Iterator<Item = &Colored> {
        self.swatches.iter().filter(move |it| self.line_of(it.range.start) == line)
    }

    /// The lines that begin what a line is in, the outer ones first.
    pub fn around(&self, line: usize) -> Vec<usize> {
        // A line that only goes on with what is before it, such as `} else {`, begins it too.
        let is_in = |it: &&[usize; 2]| it[0] < line && line <= it[1];
        self.folds.iter().filter(is_in).map(|it| it[0]).collect()
    }
}

/// What was found, and for which text and which words.
type Found = (u64, Search, Option<Range<usize>>, Rc<Vec<Range<usize>>>);

/// A text that is open.
pub struct TextEditor {
    pub edit: TextEdit,
    pub path: String,
    /// Whether it is a map that was made with Tiled.
    pub is_tiled: bool,
    /// Whether each line ends as on Windows, and whether the file begins with the mark that some
    /// programs put there. Neither is in the text here, and both are written again.
    pub is_crlf: bool,
    has_mark: bool,
    saved: Rc<str>,
    known: RefCell<Known>,
    outline: RefCell<Option<(u64, Rc<Vec<Entry>>)>>,
    found: RefCell<Option<Found>>,
    /// Counts what the text itself doesn't: that it was saved.
    pub upkeep: Upkeep,
    pub layout: CodeLayoutHandle,
    /// How far a line is in that is inside another.
    pub indent: Indent,
    /// Whether somebody chose that for this file.
    is_indent_chosen: bool,
    /// How many rows are over the first one that is seen.
    pub top: Cell<usize>,
    /// The bar under lines that are longer than there is room.
    pub across: Across,
    /// What is to be seen, once.
    pub spot: Option<usize>,
    /// Which of the problems has its report open.
    pub open: Option<usize>,
    /// Where the caret was before more and more was selected.
    grown_from: Option<usize>,
    /// What is chosen in it as a table.
    pub grid: GridEditState,
    /// The fields of its blocks, while it is written on as a page.
    pub writing: Writing,
}

impl TextEditor {
    pub fn new(whole: &str, path: &str) -> TextEditor {
        let text = whole.strip_prefix('\u{feff}');
        let has_mark = text.is_some();
        let text = text.unwrap_or(whole);
        let is_crlf = text.contains("\r\n");
        let text = if is_crlf { text.replace("\r\n", "\n") } else { text.to_owned() };
        let mut edit = TextEdit::new(text.clone());
        edit.set_selection(0, 0);
        let mut editor = TextEditor {
            path: path.to_owned(),
            is_tiled: false,
            is_crlf,
            has_mark,
            saved: text.as_str().into(),
            known: RefCell::new(Known { revision: u64::MAX, ..Known::default() }),
            found: RefCell::new(None),
            outline: RefCell::new(None),
            upkeep: Upkeep::default(),
            layout: CodeLayoutHandle::new(),
            indent: Indent::of(&text).unwrap_or_default(),
            is_indent_chosen: false,
            top: Cell::new(0),
            across: Across::default(),
            spot: None,
            open: None,
            grown_from: None,
            grid: GridEditState::new().key(format!("table {path}")),
            writing: Writing::default(),
            edit,
        };
        editor.follow_text();
        editor
    }

    /// What the program declares, in the order it does.
    pub fn outline(&self) -> Rc<Vec<Entry>> {
        let revision = self.edit.content_revision();
        if let Some((was, found)) = &*self.outline.borrow()
            && *was == revision
        {
            return Rc::clone(found);
        }
        let found =
            if self.is_ghost() { code::outline(&self.path, self.text()) } else { Vec::new() };
        let found = Rc::new(found);
        *self.outline.borrow_mut() = Some((revision, Rc::clone(&found)));
        found
    }

    pub fn is_ghost(&self) -> bool {
        Kind::of(&self.path) == Kind::Code
    }

    pub fn text(&self) -> &str {
        &self.edit.text
    }

    /// The whole file, as it is to be written.
    pub fn whole(&self) -> String {
        let mark = if self.has_mark { "\u{feff}" } else { "" };
        let text = &self.edit.text;
        if self.is_crlf {
            format!("{mark}{}", text.replace("\r\n", "\n").replace('\n', "\r\n"))
        } else {
            format!("{mark}{text}")
        }
    }

    pub fn set_saved(&mut self) {
        self.saved = self.edit.text.as_str().into();
        self.known.get_mut().is_changed = false;
    }

    /// Takes what is in the file now. It can be undone, and the carets stay where they are.
    pub fn take(&mut self, whole: &str) {
        let new = TextEditor::new(whole, &self.path);
        (self.is_crlf, self.has_mark) = (new.is_crlf, new.has_mark);
        self.set_text(&new.edit.text);
        self.set_saved();
    }

    /// Takes what was put aside of it. It isn't what the file has.
    pub fn set_whole(&mut self, whole: &str) {
        let new = TextEditor::new(whole, &self.path);
        (self.is_crlf, self.has_mark) = (new.is_crlf, new.has_mark);
        self.set_text(&new.edit.text);
    }

    /// Puts a program in Ghost's style. Answers whether it can be read as one.
    pub fn format(&mut self) -> bool {
        if !self.is_ghost() {
            return true;
        }
        let Some(new) = code::formatted(&self.path, &self.edit.text, self.indent) else {
            return false;
        };
        let Some(change) = difference(&self.edit.text, &new) else { return true };
        let old = self.edit.text.clone();
        let after = |at: usize| code::after_format(&old, &new, at);
        let carets: Vec<Caret> = self.carets().iter().map(|it| it.map(after)).collect();
        // The change is one, so what is folded is put with its lines by hand as well.
        let folded: Vec<usize> = self.known().folded.iter().map(|it| after(*it)).collect();
        self.change(&[change], &carets);
        drop(self.known());
        let known = self.known.get_mut();
        known.folded = folded.iter().map(|it| known.starts[known.line_of(*it)]).collect();
        true
    }

    /// How far a level is in: as the settings say, unless its lines or somebody say otherwise.
    pub fn indent_like(&mut self, settings: &Coding) {
        if !self.is_indent_chosen {
            let found = settings.finds_indent.then(|| Indent::of(&self.edit.text)).flatten();
            self.indent = found.unwrap_or(settings.indent());
        }
    }

    /// Goes on with another indentation from here.
    pub fn choose_indent(&mut self, indent: Indent) {
        (self.indent, self.is_indent_chosen) = (indent, true);
    }

    /// Indents every line in another way.
    pub fn convert_indent(&mut self, indent: Indent) {
        let changes = self.indent.changes_to(indent, self.text(), &self.known().parts);
        self.apply(&changes);
        self.choose_indent(indent);
    }

    /// Makes some changes. The carets stay where they are in the words.
    pub fn apply(&mut self, changes: &[Change]) {
        if !changes.is_empty() {
            let carets = self.carets();
            let moved = |it: &Caret| it.map(|at| code::moved(changes, at));
            let carets: Vec<Caret> = carets.iter().map(moved).collect();
            self.change(changes, &carets);
        }
    }

    /// Takes out what is left over at the ends of lines, and ends the last one.
    pub fn tidy(&mut self, trims: bool, ends_lines: bool) {
        let text = self.text();
        let mut changes = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let kept = line.trim_end_matches([' ', '\t']).len();
            // What is in a string is a part of the program.
            let is_text = |at: usize| {
                self.known().parts.iter().any(|it| it.1 == Part::Text && it.0.contains(&at))
            };
            if trims && kept < line.len() && !is_text(start + kept) {
                let range = start + kept..start + line.len();
                changes.push(Change { range, text: String::new() });
            }
            start += line.len() + 1;
        }
        if ends_lines && !text.is_empty() && !text.ends_with('\n') {
            let end = text.len();
            match changes.last_mut().filter(|it| it.range.end == end) {
                Some(last) => last.text = "\n".to_owned(),
                None => changes.push(Change { range: end..end, text: "\n".to_owned() }),
            }
        }
        self.apply(&changes);
    }

    /// Whether it can be shown as a page.
    pub fn has_page(&self) -> bool {
        self.path.to_ascii_lowercase().ends_with(".md")
    }

    /// It as a table, if it is one.
    pub fn table(&self) -> Option<Rc<Table>> {
        // Most files can't be one, and what is known of those needn't be found out for this.
        let can_be = !self.is_tiled && Table::can_be(&self.path);
        can_be.then(|| self.known().table.clone()).flatten()
    }

    /// Makes it another text, and changes only what is different.
    pub fn set_text(&mut self, new: &str) {
        if let Some(change) = difference(&self.edit.text, new) {
            let carets = self.carets();
            let moved = |it: &Caret| it.map(|it| code::moved(std::slice::from_ref(&change), it));
            let carets = carets.iter().map(moved).collect::<Vec<_>>();
            self.change(std::slice::from_ref(&change), &carets);
        }
    }

    /// What is known about it as it is now.
    pub fn known(&self) -> Ref<'_, Known> {
        let revision = self.edit.content_revision();
        if self.known.borrow().revision != revision {
            let mut known = self.known.borrow_mut();
            let old = std::mem::take(&mut *known);
            *known = self.learn(old, revision);
        }
        self.known.borrow()
    }

    fn learn(&self, old: Known, revision: u64) -> Known {
        let text: Rc<str> = self.edit.text.as_str().into();
        let is_first = old.revision == u64::MAX;
        let change = if is_first { None } else { difference(&old.text, &text) };
        let change = change.as_slice();
        let (mut colors, mut parts) = (Vec::new(), Vec::new());
        if text.len() <= MOST_COLORED {
            if self.is_ghost() {
                parts = code::parts(&text);
                colors = files::colors(&parts);
            } else {
                colors = files::parts(&text, &self.path);
                colors.sort_by_key(|it| it.0.start);
                parts.extend(colors.iter().filter_map(|(range, kind)| match kind {
                    Syntax::String | Syntax::Regex => Some((range.clone(), Part::Text)),
                    Syntax::Comment => Some((range.clone(), Part::Comment)),
                    _ => None,
                }));
            }
        }
        let swatches = if self.is_ghost() {
            code::colors(&text, &parts, lumen::modules::color::named)
        } else {
            Vec::new()
        };
        let has_blocks = self.is_ghost() || !colors.is_empty();
        let starts = code::starts(&text);
        if starts.windows(2).any(|it| it[1] - it[0] > LONGEST_COLORED) {
            colors.retain(|(range, _)| {
                let line = line_at(&starts, range.start);
                let end = starts.get(line + 1).copied().unwrap_or(text.len());
                end - starts[line] <= LONGEST_COLORED
            });
        }
        // One that isn't at the start of a line any more has been joined with another.
        let folded = old.folded.iter().map(|it| code::moved(change, *it));
        let folded = folded.filter(|it| starts.binary_search(it).is_ok()).collect();
        let problems = old.problems.into_iter().filter_map(|mut it| {
            // One in which something was changed is likely gone, and is found again if not.
            let is_touched = change.iter().any(|change| {
                change.range.start < it.range.end && change.range.end > it.range.start
            });
            it.range = code::moved(change, it.range.start)..code::moved(change, it.range.end);
            (!is_touched).then_some(it)
        });
        Known {
            revision,
            problems: problems.collect(),
            page: self.has_page().then(|| {
                let in_tables = Rc::new(pictures_in_tables(&text));
                Rc::new(Page { text: (&*text).into(), in_tables })
            }),
            table: Table::read(&self.path, &text).map(Rc::new),
            pairs: if has_blocks { code::pairs(&text, &parts) } else { Vec::new() },
            folds: if has_blocks { code::folds(&text, &parts) } else { Vec::new() },
            is_changed: text != self.saved,
            folded,
            starts,
            parts,
            colors: Rc::new(colors),
            swatches,
            text,
        }
    }

    // The carets.

    pub fn carets(&self) -> Vec<Caret> {
        self.edit.carets().iter().map(|it| [it.anchor, it.focus]).collect()
    }

    /// The one that was put there last, which is the one that is seen.
    pub fn caret(&self) -> Caret {
        [self.edit.anchor, self.edit.focus]
    }

    pub fn set_carets(&mut self, carets: &[Caret]) {
        let mut all = carets.iter().map(|it| RuneCaret::selection(it[0], it[1]));
        if let Some(first) = all.next() {
            self.edit.set_carets(first, all);
        }
    }

    /// Selects something and has it seen, also if it is in lines that are folded.
    pub fn go_to(&mut self, range: Range<usize>) {
        self.set_carets(&[[range.start, range.end]]);
        self.show(range.end);
    }

    /// Has a place seen.
    pub fn show(&mut self, at: usize) {
        drop(self.known());
        let known = self.known.get_mut();
        let line = known.line_of(at);
        let hides = |it: &&[usize; 2]| it[0] < line && line <= it[1];
        for [first, _] in known.folds.iter().filter(hides) {
            let start = known.starts[*first];
            known.folded.retain(|it| *it != start);
        }
        self.spot = Some(at);
    }

    /// Where a line begins, from 0, after the blanks before it.
    pub fn line_start(&self, line: usize) -> usize {
        let known = self.known();
        let start = known.starts[line.min(known.starts.len() - 1)];
        start + code::indent_of(self.text()[start..].lines().next().unwrap_or_default()).len()
    }

    // What is done to it.

    /// Makes changes that are undone together.
    fn change(&mut self, changes: &[Change], carets: &[Caret]) {
        self.edit.undo_group(|edit| {
            for Change { range, text } in changes.iter().rev() {
                edit.set_selection(range.start, range.end);
                edit.insert(text);
            }
        });
        self.set_carets(carets);
    }

    /// Makes changes that are undone together, and puts the caret somewhere.
    pub fn write(&mut self, changes: &[Change], at: usize) {
        self.change(changes, &[[at, at]]);
        self.show(at);
    }

    /// Makes one change. The caret stays where it is in the words.
    pub fn put(&mut self, change: Change) {
        let caret = self.caret().map(|at| code::moved(std::slice::from_ref(&change), at));
        self.change(&[change], &[caret]);
    }

    /// Writes something into it from elsewhere. The carets stay where they are in the words.
    pub fn write_edits(&mut self, edits: &[Edit]) {
        let change = |it: &Edit| Change { range: it.range.clone(), text: it.new.clone() };
        let changes: Vec<Change> = edits.iter().map(change).collect();
        if !changes.is_empty() {
            let carets = self.caret().map(|at| code::moved(&changes, at));
            self.change(&changes, &[carets]);
        }
    }

    pub fn unit(&self) -> String {
        self.indent.unit()
    }

    /// What begins a comment.
    fn mark(&self) -> Option<&'static str> {
        let ending = self.path.rsplit_once('.').map_or("", |it| it.1);
        match ending {
            "gs" | "wgsl" | "glsl" | "vert" | "frag" | "rs" | "go" | "js" | "ts" | "c" | "h"
            | "cpp" | "hlsl" | "metal" => Some("//"),
            "sh" | "toml" | "yml" | "yaml" | "py" | "rb" | "gitignore" => Some("#"),
            "lua" | "sql" => Some("--"),
            _ => None,
        }
    }

    pub fn can_comment(&self) -> bool {
        self.mark().is_some()
    }

    /// Whether the lines that are selected are comments, and would be none after.
    pub fn is_commented(&self) -> bool {
        let (carets, known) = (self.carets(), self.known());
        self.mark().is_some_and(|it| code::is_commented(self.text(), &known.starts, &carets, it))
    }

    /// What is selected, if it is within one line.
    pub fn chosen_words(&self) -> &str {
        let (from, to) = self.edit.range();
        let chosen = &self.text()[from..to];
        if chosen.contains('\n') { "" } else { chosen }
    }

    pub fn act(&mut self, act: LineAct) {
        let (carets, unit) = (self.carets(), self.unit());
        if let Some((changes, carets)) =
            code::act(&self.edit.text, &carets, act, self.mark(), &unit)
        {
            self.change(&changes, &carets);
            self.show(carets[0][1]);
        }
    }

    /// Selects more around each caret, or less again.
    pub fn grow(&mut self, is_more: bool) {
        let all = self.carets();
        if all.len() == 1 && all[0][0] == all[0][1] {
            self.grown_from = Some(all[0][1]);
        }
        let known = self.known();
        let (text, parts) = (self.text(), &known.parts[..]);
        let next = |it: &Caret| {
            if is_more {
                return code::larger(text, parts, *it);
            }
            let within = it[0].min(it[1])..=it[0].max(it[1]);
            let from = self.grown_from.filter(|at| within.contains(at)).unwrap_or(it[1]);
            code::smaller(text, parts, *it, from)
        };
        let all: Vec<Caret> = all.iter().map(|it| next(it).unwrap_or(*it)).collect();
        drop(known);
        self.set_carets(&all);
    }

    /// Goes to the bracket that belongs to the one at the caret, or else to the end of what the
    /// caret is in.
    pub fn go_to_bracket(&mut self) {
        let at = self.caret()[1];
        let known = self.known();
        // The inner ones come after those that they are in, and are meant first.
        let to = known.pairs.iter().rev().find_map(|Pair { open, close, .. }| match at {
            _ if at == *open || at == open + 1 => Some(close + 1),
            _ if at == *close || at == close + 1 => Some(*open),
            _ => (*open < at && at < *close).then_some(*close),
        });
        drop(known);
        if let Some(to) = to {
            self.go_to(to..to);
        }
    }

    /// Selects everything that is the same as what is selected, or as the word at the caret.
    pub fn select_all_like(&mut self) {
        if self.edit.anchor == self.edit.focus && !self.edit.add_next_occurrence() {
            return;
        }
        let (from, to) = self.edit.range();
        let words = self.text()[from..to].to_owned();
        let all: Vec<Caret> =
            self.text().match_indices(&words).map(|it| [it.0, it.0 + words.len()]).collect();
        // The one that is seen stays the one that is seen.
        let first = all.iter().position(|it| it[0] == from).unwrap_or(0);
        let mut carets = vec![[from, to]];
        carets.extend(all.iter().enumerate().filter(|it| it.0 != first).map(|it| *it.1));
        self.set_carets(&carets);
    }

    // Folding.

    pub fn turn_fold(&mut self, line: usize) {
        drop(self.known());
        let known = self.known.get_mut();
        let start = known.starts[line];
        if known.folded.contains(&start) {
            known.folded.retain(|it| *it != start);
        } else if let Some([_, last]) = known.folds.iter().find(|it| it[0] == line).copied() {
            known.folded.push(start);
            // No caret is where nobody sees it.
            let gone = known.starts.get(line + 1).copied().unwrap_or(usize::MAX)
                ..=known.starts.get(last + 1).copied().unwrap_or(usize::MAX);
            let end = known.starts.get(line + 1).map_or(start, |it| it - 1);
            let carets = self.carets();
            let is_gone = |it: &Caret| gone.contains(&it[1]) && it[1] != *gone.end();
            if carets.iter().any(is_gone) {
                self.set_carets(&[[end, end]]);
            }
        }
    }

    /// Folds what the caret is in, or opens what is folded at its line.
    pub fn fold_here(&mut self, folds: bool) {
        let known = self.known();
        let line = known.line_of(self.caret()[1]);
        let around = known.folds.iter().rev().filter(|it| it[0] <= line && line <= it[1] + 1);
        let found = around.map(|it| it[0]).find(|it| known.is_folded(*it) != folds);
        drop(known);
        if let Some(line) = found {
            self.turn_fold(line);
        }
    }

    pub fn fold_all(&mut self, folds: bool) {
        drop(self.known());
        let known = self.known.get_mut();
        known.folded.clear();
        if !folds {
            return;
        }
        let mut last = None;
        for [first, end] in &known.folds {
            // Only the outer ones, and those directly in them, which are the methods.
            if last.is_none_or(|last| *first > last) {
                last = Some(*end);
            }
            known.folded.push(known.starts[*first]);
        }
        let line = known.line_of(self.edit.focus);
        let hidden = known.folds.iter().find(|it| it[0] < line && line <= it[1]).map(|it| it[0]);
        if let Some(first) = hidden {
            let end = known.starts[first + 1] - 1;
            self.set_carets(&[[end, end]]);
        }
    }

    pub fn has_folded(&self) -> bool {
        !self.known().folded.is_empty()
    }

    /// The same as the page needs it.
    pub fn fold_ranges(&self) -> Vec<FoldRange> {
        let known = self.known();
        let range = |it: &[usize; 2]| FoldRange::new(it[0], it[1], known.is_folded(it[0]));
        known.folds.iter().map(range).collect()
    }

    // Finding.

    /// Everywhere that something is. It is looked for again only when something has changed.
    pub fn find(
        &self,
        search: &Search,
        finder: &Finder,
        within: Option<&Range<usize>>,
    ) -> Rc<Vec<Range<usize>>> {
        let revision = self.edit.content_revision();
        if let Some((was, words, room, found)) = &*self.found.borrow()
            && (*was, words, room.as_ref()) == (revision, search, within)
        {
            return Rc::clone(found);
        }
        let found = Rc::new(finder.all(self.text(), within.cloned()));
        let key = (revision, search.clone(), within.cloned(), Rc::clone(&found));
        *self.found.borrow_mut() = Some(key);
        found
    }

    /// Writes something in the place of what was found, all of it at once.
    pub fn replace(&mut self, finder: &Finder, found: &[Range<usize>], with: &str) {
        let change = |range: &Range<usize>| Change {
            range: range.clone(),
            text: finder.instead(&self.edit.text, range, with),
        };
        let changes: Vec<Change> = found.iter().map(change).collect();
        if let Some(last) = changes.last() {
            let at = code::moved(&changes, last.range.end);
            self.change(&changes, &[[at, at]]);
        }
    }

    // What is wrong.

    /// Takes what was found wrong in it. `text` is what was looked at.
    pub fn set_problems(&mut self, text: &str, problems: Vec<Problem>) -> bool {
        if text != self.edit.text {
            return false;
        }
        drop(self.known());
        let known = self.known.get_mut();
        if known.problems == problems {
            return false;
        }
        // The one whose report is open stays open, if it is still there.
        let was = self.open.and_then(|it| known.problems.get(it)).map(|it| it.said.clone());
        self.open = was.and_then(|was| problems.iter().position(|it| it.said == was));
        known.problems = problems;
        true
    }

    /// Which color is meant in the line of the caret: the first that doesn't end before it, or else
    /// the last one.
    pub fn color_here(&self) -> Option<usize> {
        let (known, at) = (self.known(), self.caret()[1]);
        let line = known.line_of(at);
        let here = known.swatches.iter().enumerate();
        let mut here = here.filter(|it| known.line_of(it.1.range.start) == line).peekable();
        let mut last = None;
        while let Some((number, it)) = here.next() {
            last = Some(number);
            if it.range.end >= at || here.peek().is_none() {
                break;
            }
        }
        last
    }

    /// Goes to the next problem after the caret, or the one before it, and opens its report.
    pub fn step_problem(&mut self, is_forward: bool) {
        let at = self.edit.focus;
        let known = self.known();
        let problems = &known.problems;
        let count = problems.len();
        if count == 0 {
            return;
        }
        let next = match self.open {
            Some(open) if is_forward => (open + 1) % count,
            Some(open) => (open + count - 1) % count,
            None if is_forward => problems.iter().position(|it| it.range.end >= at).unwrap_or(0),
            None => problems.iter().rposition(|it| it.range.start <= at).unwrap_or(count - 1),
        };
        drop(known);
        self.open_problem(next);
    }

    pub fn open_problem(&mut self, which: usize) {
        let place = self.known().problems.get(which).map(|it| it.range.start);
        if let Some(at) = place {
            self.go_to(at..at);
            self.open = Some(which);
        }
    }
}

impl Work for TextEditor {
    fn is_changed(&self) -> bool {
        self.known().is_changed || self.has_typed_cell()
    }
    fn revision(&self) -> u64 {
        self.edit.content_revision()
    }
    fn is_busy(&self) -> bool {
        self.edit.is_composing() || self.grid.is_editing()
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.whole().into_bytes())
    }
    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }
    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "class Hero {\n  speed = 2;\n  step() {\n    this.x += 1;\n  }\n}\n";

    #[test]
    fn a_file_is_written_as_it_was_read() {
        for whole in ["a\nb\n", "\u{feff}a\r\nb\r\n", "a\r\nb", ""] {
            let mut editor = TextEditor::new(whole, "a.gs");
            assert_eq!(editor.whole(), whole);
            assert!(!editor.is_changed());
            editor.edit.insert("x");
            assert!(editor.is_changed());
            editor.edit.undo();
            assert!(!editor.is_changed(), "it is again as it was saved");
        }
        assert_eq!(TextEditor::new("a\r\nb", "a").text(), "a\nb");
    }

    #[test]
    fn how_far_lines_are_in_is_taken_from_the_file_or_the_settings() {
        let four = Coding { indent_size: 4, ..Coding::default() };
        let indent = |text: &str, settings: &Coding| {
            let mut editor = TextEditor::new(text, "a.gs");
            editor.indent_like(settings);
            editor.indent
        };
        assert_eq!(indent("a();", &Coding::default()), Indent::spaces(2));
        assert_eq!(indent("a();", &four), Indent::spaces(4));
        assert_eq!(indent("{\n  a();\n}", &four), Indent::spaces(2));
        let settings = Coding { finds_indent: false, ..four };
        assert_eq!(indent("{\n  a();\n}", &settings), Indent::spaces(4));

        let mut editor = TextEditor::new("if (b) {\n    a();\n}\n", "a.gs");
        editor.set_carets(&[[14, 14]]);
        editor.convert_indent(Indent::spaces(2));
        assert_eq!((editor.text(), editor.caret()), ("if (b) {\n  a();\n}\n", [12, 12]));
        editor.indent_like(&four);
        assert_eq!(editor.indent, Indent::spaces(2), "it was chosen for this file");
        assert!(editor.format());
        assert_eq!(editor.text(), "if (b) {\n  a();\n}\n");
    }

    #[test]
    fn what_is_left_over_is_taken_out() {
        let mut editor = TextEditor::new("a();  \n\t\nlet b = `c  \n`;  ", "a.gs");
        editor.set_carets(&[[5, 5]]);
        editor.tidy(true, true);
        assert_eq!(editor.text(), "a();\n\nlet b = `c  \n`;\n");
        assert_eq!(editor.caret(), [4, 4]);
        let mut editor = TextEditor::new("a();  ", "a.gs");
        editor.tidy(false, true);
        assert_eq!(editor.text(), "a();  \n");
    }

    #[test]
    fn what_is_done_to_lines_is_undone_at_once() {
        let mut editor = TextEditor::new("a\nb\nc\n", "a.gs");
        editor.set_carets(&[[0, 0], [4, 4]]);
        editor.act(LineAct::Comment);
        assert_eq!(editor.text(), "// a\nb\n// c\n");
        assert_eq!(editor.carets(), [[3, 3], [10, 10]]);
        editor.edit.undo();
        assert_eq!(editor.text(), "a\nb\nc\n");
        assert_eq!(editor.carets(), [[0, 0], [4, 4]]);
        editor.edit.redo();
        assert_eq!(editor.text(), "// a\nb\n// c\n");
    }

    #[test]
    fn folds_stay_with_their_lines_and_open_for_what_is_to_be_seen() {
        let mut editor = TextEditor::new(GAME, "a.gs");
        editor.set_carets(&[[45, 45]]);
        editor.turn_fold(2);
        let head = GAME.find("step() {").unwrap() + 8;
        assert_eq!(editor.caret(), [head, head], "it isn't in what is folded");
        editor.set_carets(&[[0, 0]]);
        editor.edit.insert("// one more\n");
        assert_eq!(editor.fold_ranges(), [FoldRange::expanded(1, 5), FoldRange::collapsed(3, 4)]);
        editor.go_to(60..60);
        assert!(!editor.has_folded());
        editor.fold_all(true);
        assert!(editor.fold_ranges().iter().all(|it| it.collapsed));
        editor.fold_here(false);
        assert!(!editor.fold_ranges()[0].collapsed);
    }

    #[test]
    fn everything_alike_is_selected_and_replaced_at_once() {
        let mut editor = TextEditor::new("a b a\na", "a.gs");
        editor.set_carets(&[[5, 5]]);
        editor.select_all_like();
        assert_eq!(editor.carets()[0], [4, 5]);
        assert_eq!(editor.carets().len(), 3);
        let search = Search { words: "a".to_owned(), ..Search::default() };
        let finder = search.finder().unwrap().unwrap();
        let found = editor.find(&search, &finder, None);
        editor.replace(&finder, &found, "long");
        assert_eq!(editor.text(), "long b long\nlong");
        editor.edit.undo();
        assert_eq!(editor.text(), "a b a\na");
    }

    #[test]
    fn what_another_app_wrote_is_taken_and_can_be_undone() {
        let mut editor = TextEditor::new("one\ntwo\nthree\n", "a.gs");
        editor.set_carets(&[[9, 9]]);
        editor.take("zero\none\ntwo\nthree\n");
        assert_eq!(editor.caret(), [14, 14]);
        assert!(!editor.is_changed());
        editor.edit.undo();
        assert_eq!(editor.text(), "one\ntwo\nthree\n");
        assert!(editor.is_changed());
    }

    #[test]
    fn the_other_bracket_is_found() {
        let mut editor = TextEditor::new("f(a, [b]);", "a.gs");
        for (from, to) in [(1, 9), (9, 1), (5, 8), (8, 5), (3, 8)] {
            editor.set_carets(&[[from, from]]);
            editor.go_to_bracket();
            assert_eq!(editor.caret(), [to, to], "from {from}");
        }
    }
}
