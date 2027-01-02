//! Everything that can be done to a text that is shown as a page: a table of data, or words in blocks. It is a part
//! of the list of commands. Undo and the like are those of the text, as a page is only another way to see it.

use std::rc::Rc;

use rune::{Icon, KeyEvent, Tx};
use rune_kit::{CellCoord, GridCellEdit, GridEditState};
use studio_core::blocks::{self, Kind, Mark};
use studio_core::code::Change;
use studio_core::table::{Put, Table};

use crate::act::{Keys, alt_named, cmd, cmd_alt, cmd_named, cmd_shift};
use crate::app::App;
use crate::files::Content;
use crate::icons;
use crate::tabs::Shown;
use crate::text::TextEditor;

/// Something that can be done to a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAct {
    Undo,
    Redo,
    Find,
    AddRow,
    AddColumn,
    RemoveRow,
    RemoveColumn,
    Bold,
    Italic,
    Strike,
    Code,
    Link,
    Text,
    Heading1,
    Heading2,
    Heading3,
    Bullets,
    Numbers,
    Tasks,
    Quote,
    CodeBlock,
    Divider,
    Indent,
    Outdent,
    BlockUp,
    BlockDown,
    Duplicate,
    RemoveBlock,
}

use PageAct::*;

type Row = (PageAct, &'static str, &'static Icon, Option<Keys>);

/// Every one, in the order they are listed.
pub const ALL: &[Row] = &[
    (Undo, "Undo", &icons::UNDO, cmd('z')),
    (Redo, "Redo", &icons::REDO, cmd_shift('z')),
    (Find, "Find in Source", &icons::SEARCH, cmd('f')),
    (AddRow, "Add Row", &icons::ADD_ROW, cmd_named("Enter")),
    (AddColumn, "Add Column", &icons::ADD_COLUMN, None),
    (RemoveRow, "Delete Row", &icons::DELETE, None),
    (RemoveColumn, "Delete Column", &icons::DELETE, None),
    (Bold, "Bold", &icons::BOLD, cmd('b')),
    (Italic, "Italic", &icons::ITALIC, cmd('i')),
    (Strike, "Strikethrough", &icons::STRIKE, cmd_shift('x')),
    (Code, "Code", &icons::SOURCE, cmd('e')),
    (Link, "Link", &icons::CEL_LINK, cmd('k')),
    (Text, "Text", &icons::PARAGRAPH, None),
    (Heading1, "Heading 1", &icons::HEADING_1, cmd_alt('1')),
    (Heading2, "Heading 2", &icons::HEADING_2, cmd_alt('2')),
    (Heading3, "Heading 3", &icons::HEADING_3, cmd_alt('3')),
    (Bullets, "Bulleted List", &icons::BULLETS, None),
    (Numbers, "Numbered List", &icons::NUMBERS, None),
    (Tasks, "Task List", &icons::TASKS, None),
    (Quote, "Quote", &icons::QUOTE, None),
    (CodeBlock, "Code Block", &icons::CODE_BLOCK, None),
    (Divider, "Divider", &icons::MINUS, None),
    (Indent, "Indent", &icons::INDENT, cmd(']')),
    (Outdent, "Outdent", &icons::OUTDENT, cmd('[')),
    (BlockUp, "Move Block Up", &icons::UP, alt_named("Up")),
    (BlockDown, "Move Block Down", &icons::DOWN, alt_named("Down")),
    (Duplicate, "Duplicate Block", &icons::COPY, cmd('d')),
    (RemoveBlock, "Delete Block", &icons::DELETE, None),
];

/// Those that say what a block is, in the order they are offered.
pub const KINDS: &[PageAct] =
    &[Text, Heading1, Heading2, Heading3, Bullets, Numbers, Tasks, Quote, CodeBlock, Divider];

/// Those that are about some of the words in a block.
pub const MARKS: [PageAct; 5] = [Bold, Italic, Strike, Code, Link];

impl PageAct {
    fn row(self) -> &'static Row {
        ALL.iter().find(|it| it.0 == self).unwrap_or(&ALL[0])
    }

    pub fn title(self) -> &'static str {
        self.row().1
    }

    /// What it would do now.
    pub fn name(self, app: &App) -> &'static str {
        let rows = app.page().filter(|_| self == RemoveRow).and_then(TextEditor::chosen_cells);
        if rows.is_some_and(|it| it.0.row < it.1.row) { "Delete Rows" } else { self.title() }
    }

    /// What others call it, for who looks for it.
    pub fn known_as(self) -> &'static str {
        match self {
            Text => "paragraph, plain",
            Heading1 => "h1, title",
            Heading2 => "h2, subtitle",
            Heading3 => "h3",
            Bullets => "unordered, ul",
            Numbers => "ordered, ol",
            Tasks => "todo, to-do, checkbox",
            Quote => "blockquote",
            CodeBlock => "program, ghost",
            Divider => "line, rule, hr",
            Strike => "cross out",
            _ => "",
        }
    }

    /// What it makes a block.
    pub fn kind(self) -> Option<Kind> {
        Some(match self {
            Text => Kind::Text,
            Heading1 => Kind::Heading(1),
            Heading2 => Kind::Heading(2),
            Heading3 => Kind::Heading(3),
            Bullets => Kind::Bullet,
            Numbers => Kind::Numbered(1),
            Tasks => Kind::Task(false),
            Quote => Kind::Quote,
            CodeBlock => Kind::Code,
            Divider => Kind::Rule,
            _ => return None,
        })
    }

    /// The one that makes a block what it is.
    pub fn of_kind(kind: Kind) -> Option<PageAct> {
        KINDS.iter().copied().find(|it| it.kind().is_some_and(|it| it.is_like(kind)))
    }

    /// What it makes words.
    pub fn mark(self) -> Option<Mark> {
        Some(match self {
            Bold => Mark::Bold,
            Italic => Mark::Italic,
            Strike => Mark::Strike,
            Code => Mark::Code,
            Link => Mark::Link,
            _ => return None,
        })
    }

    /// Whether it is about a table, and not about words in blocks.
    pub fn is_of_table(self) -> bool {
        matches!(self, AddRow | AddColumn | RemoveRow | RemoveColumn)
    }

    /// Whether it is about both.
    pub fn is_of_both(self) -> bool {
        matches!(self, Undo | Redo | Find)
    }

    pub fn icon(self) -> &'static Icon {
        self.row().2
    }

    pub fn keys(self) -> Option<String> {
        self.row().3.map(Keys::written)
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        let Some(editor) = app.page() else { return false };
        match self {
            Undo | Redo => return editor.edit.has_history(),
            Find => return true,
            _ if !self.is_of_table() => return self.can_write(app),
            _ => {}
        }
        let Some(table) = editor.table() else { return false };
        let cell = editor.chosen_cells().map(|it| it.0);
        match self {
            Undo | Redo | Find => true,
            AddRow => !table.columns.is_empty(),
            RemoveRow => cell.is_some_and(|it| it.row < table.len()),
            RemoveColumn => {
                cell.is_some_and(|it| it.column_of(&table).is_some_and(|it| !table.is_fixed(it)))
            }
            _ => true,
        }
    }

    /// The same for what is done to a block.
    fn can_write(self, app: &App) -> bool {
        let Some(writing) = app.writing() else { return false };
        let Some((here, (block, _))) = writing.here().zip(writing.block()) else { return false };
        let (all, kind) = (&writing.blocks, block.kind);
        match self {
            Indent | Outdent => {
                let text = app.page().map_or("", TextEditor::text);
                blocks::indented(text, all, here, self == Indent, 0).is_some()
            }
            BlockUp => here > 0,
            BlockDown => here + 1 < all.len(),
            Duplicate | RemoveBlock => true,
            _ if self.mark().is_some() => kind.is_words(),
            _ => !matches!(kind, Kind::Rule | Kind::Other),
        }
    }

    /// Does it to the block that somebody is in.
    fn write(self, app: &mut App, tx: &mut Tx) {
        if self == Link {
            return app.begin_link(tx);
        }
        if let Some(mark) = self.mark() {
            return app.mark(mark);
        }
        if let Some(kind) = self.kind() {
            app.change_block(|text, all, block, at| {
                // What it is already makes it plain again.
                let is_same = all[block].kind.is_like(kind);
                blocks::turned(text, all, block, if is_same { Kind::Text } else { kind }, at)
            });
            return;
        }
        app.change_block(|text, all, block, at| match self {
            Indent | Outdent => blocks::indented(text, all, block, self == Indent, at),
            BlockUp | BlockDown => blocks::moved(text, all, block, self == BlockUp, at),
            Duplicate => blocks::doubled(text, all, block),
            _ => blocks::removed(text, all, block),
        });
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, tx: &mut Tx) {
        let path = app.shown_path().to_owned();
        app.end_cell(&path);
        if !self.can(app) {
            return;
        }
        if self == Find {
            app.show_source(true);
            return app.begin_finding(false, tx);
        }
        if matches!(self, Undo | Redo) {
            let Some(editor) = app.page_mut() else { return };
            let before = editor.edit.content_revision();
            if self == Undo {
                editor.edit.undo()
            } else {
                editor.edit.redo()
            }
            if editor.edit.content_revision() != before {
                app.has_typed();
                app.go_to_change();
            }
            return;
        }
        if !self.is_of_table() {
            return self.write(app, tx);
        }
        (app.art.note, app.art.said) = (None, None);
        let Some(editor) = app.page_mut() else { return };
        let Some(table) = editor.table() else { return };
        let (cells, text) = (editor.chosen_cells(), editor.text());
        let cell = cells.map_or(CellCoord::new(0, 0), |it| it.0);
        let (row, column) = (cells.map(|it| it.1.row), cells.map(|it| it.1.col));
        let (changes, next) = match self {
            AddRow => {
                let after = row.or(table.len().checked_sub(1));
                let at = after.filter(|_| !table.is_empty()).map_or(0, |it| it + 1);
                (table.add_row(text, after), CellCoord::new(at, 0))
            }
            AddColumn => {
                let (name, changes) = table.add_column(text, column);
                editor.write_table(&changes);
                let new =
                    editor.table().and_then(|it| it.columns.iter().position(|it| *it == name));
                (Vec::new(), CellCoord::new(cell.row, new.unwrap_or(cell.col)))
            }
            RemoveRow => {
                let end = row.unwrap_or(cell.row) + 1;
                let left = table.len() - (end.min(table.len()) - cell.row);
                let next = CellCoord::new(cell.row.min(left.saturating_sub(1)), cell.col);
                (table.remove_rows(text, cell.row..end), next)
            }
            RemoveColumn => {
                let next = CellCoord::new(cell.row, cell.col.saturating_sub(1));
                (table.remove_column(text, cell.col), next)
            }
            _ => return,
        };
        editor.write_table(&changes);
        editor.grid.select_cell(next);
        editor.grid.reveal_cell(next, &next.row.to_string(), tx);
        editor.grid.focus_grid(tx);
        app.has_typed();
    }
}

/// What a cell is in.
trait Within {
    fn column_of(self, table: &Table) -> Option<usize>;
}

impl Within for CellCoord {
    fn column_of(self, table: &Table) -> Option<usize> {
        Some(self.col).filter(|it| *it < table.columns.len())
    }
}

/// Whether a key is one of these while somebody writes on a page. Three of them do something else in the app
/// otherwise, but everywhere on a Mac they make words bold and italic, and a link.
pub fn is_for_words(app: &App, event: &KeyEvent, tx: &Tx) -> bool {
    let is_it =
        |it: &&Row| MARKS.contains(&it.0) && it.3.is_some_and(|it| it.are(event, tx.key_base()));
    app.writing().is_some_and(|it| it.rows.iter().any(|it| it.edit.focused))
        && ALL.iter().find(is_it).is_some_and(|it| it.0.can(app))
}

/// The keys while a page is seen. Says whether it was one.
pub fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    let base = tx.key_base();
    let is_words = app.writing().is_some();
    let is_here = |it: PageAct| it.is_of_both() || it.is_of_table() != is_words;
    let is_it = |it: &&Row| it.3.is_some_and(|keys| keys.are(event, base)) && is_here(it.0);
    let Some(act) = ALL.iter().find(is_it) else {
        return false;
    };
    let can = act.0.can(app);
    act.0.run(app, tx);
    can
}

impl TextEditor {
    /// Makes some changes to the text of a table, as one step.
    pub fn write_table(&mut self, changes: &[Change]) {
        self.apply(changes);
    }

    /// Whether something else was typed into a cell, which is still open.
    pub fn has_typed_cell(&self) -> bool {
        let Some(at) = self.grid.editing_cell() else { return false };
        self.table().is_some_and(|it| it.words(at.row, at.col) != self.grid.editor().text)
    }

    /// The cells that are chosen, from the first to the last.
    pub fn chosen_cells(&self) -> Option<(CellCoord, CellCoord)> {
        let table = self.table()?;
        self.grid.clamped_selection_range(table.len(), table.columns.len())
    }
}

impl App {
    /// The text that is seen as a page, and not as it was written.
    pub fn page(&self) -> Option<&TextEditor> {
        match &self.tabs.shown().filter(|it| it.is_page())?.opened.content {
            Content::Text(editor) => Some(&**editor),
            _ => None,
        }
    }

    pub fn page_mut(&mut self) -> Option<&mut TextEditor> {
        let shown = self.tabs.shown_mut().filter(|it| it.is_page())?;
        match &mut shown.opened.content {
            Content::Text(editor) => Some(&mut **editor),
            _ => None,
        }
    }

    /// Whether what is open is a table, however it is seen.
    pub fn has_table(&self) -> bool {
        self.page().or(self.text()).is_some_and(|it| it.table().is_some())
    }

    /// A table that is open, wherever it is.
    pub fn table_at(&self, path: &str) -> Option<&TextEditor> {
        self.tabs.every().filter(|it| it.path() == path).find_map(|it| match &it.opened.content {
            Content::Text(editor) => Some(&**editor),
            _ => None,
        })
    }

    pub fn table_at_mut(&mut self, path: &str) -> Option<&mut TextEditor> {
        let mut those = self.tabs.every_mut().filter(|it| it.path() == path);
        those.find_map(|it| match &mut it.opened.content {
            Content::Text(editor) => Some(&mut **editor),
            _ => None,
        })
    }

    /// The grid of a table that is open. Whoever asks knows that it is.
    pub fn grid_at_mut(&mut self, path: &str) -> &mut GridEditState {
        fn of(it: &mut Shown) -> Option<&mut GridEditState> {
            match &mut it.opened.content {
                Content::Text(editor) => Some(&mut editor.grid),
                _ => None,
            }
        }
        let those = self.tabs.every_mut().filter(|it| it.path() == path);
        those.filter_map(of).next().unwrap_or(&mut self.no_grid)
    }

    /// Writes what was typed into cells, or pasted.
    pub fn put_cells(&mut self, path: &str, edits: &[GridCellEdit]) {
        let put = |it: &GridCellEdit| Put {
            row: it.coord.row,
            column: it.coord.col,
            words: it.value.clone(),
        };
        let puts: Vec<Put> = edits.iter().map(put).collect();
        let Some(editor) = self.table_at_mut(path) else { return };
        let Some(table) = editor.table() else { return };
        let changes = table.put(editor.text(), &puts);
        editor.write_table(&changes);
        for shown in self.tabs.every_mut().filter(|it| it.path() == path) {
            shown.is_kept = true;
        }
        self.has_typed();
    }

    /// Calls the column of a table something else. A name that can't be says why.
    pub fn name_column(&mut self, column: usize, name: &str) {
        (self.art.note, self.art.said) = (None, None);
        let Some(editor) = self.page_mut() else { return };
        let Some(table) = editor.table() else { return };
        if let Some(why) = table.refuses_name(column, name) {
            self.art.note = Some(crate::parts::told(&why));
            return;
        }
        let changes = table.rename_column(column, name);
        editor.write_table(&changes);
        self.has_typed();
    }

    /// Writes the cell that is typed into, before something is done to the file.
    pub fn end_cell(&mut self, path: &str) {
        let Some(editor) = self.table_at_mut(path) else { return };
        let is_new = editor.has_typed_cell();
        let value = editor.grid.editor().text.clone();
        let Some(coord) = editor.grid.cancel_edit(false, None) else { return };
        let refuses = |it: Rc<Table>| it.refuses(coord.row, coord.col, &value);
        if is_new && editor.table().and_then(refuses).is_none() {
            let edit = GridCellEdit { coord, previous: String::new(), value };
            self.put_cells(path, &[edit]);
        }
    }
}
