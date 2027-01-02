//! A page of Markdown that is written on. Each block of it is a field of its own, as `studio_core::blocks` reads
//! them from the text, which stays the only truth: what is typed into a field is a change of it, and the fields follow.

use std::rc::Rc;

use rune::{Key, KeyEvent, TextEdit, Tx};
use studio_core::blocks::{self, Block, Done, Kind, Mark, Run};
use studio_core::code::Change;
use studio_core::pictures_in_tables;

use crate::app::App;
use crate::files::Page;
use crate::page_act::{self, PageAct};
use crate::text::TextEditor;

/// A page with more blocks is only read, as it would take too long to draw each letter.
const MOST: usize = 1_000;

/// The field of a block.
pub struct Row {
    /// It stays the same for as long as the block does, wherever that goes.
    pub id: u64,
    pub edit: TextEdit,
    /// Which block it is, from 1, for whoever hears what it is called.
    pub number: usize,
    /// What is drawn for a table, a picture and HTML while nobody types in it.
    pub page: Option<Rc<Page>>,
}

/// The blocks of a page, as they are in its text.
#[derive(Default)]
pub struct Writing {
    revision: Option<u64>,
    pub blocks: Vec<Block>,
    pub rows: Vec<Row>,
    next: u64,
    /// The block that was typed in last.
    last: Option<u64>,
    /// The one under the pointer.
    pub pointed: Option<u64>,
    /// Which of the kinds that are offered is chosen.
    pub offered: usize,
    /// Whether somebody doesn't want them.
    is_refused: bool,
    /// Whether the caret was put somewhere that has to be seen.
    is_led: bool,
}

/// The key of the field of a block.
pub fn field_key(id: u64) -> String {
    format!("block {id}")
}

/// The name of the field for where a link in a block leads.
pub fn link_key(id: u64) -> String {
    format!("link {id}")
}

impl Writing {
    /// The field that has the keys, or had them last.
    pub fn here(&self) -> Option<usize> {
        let has_keys = self.rows.iter().position(|it| it.edit.focused);
        has_keys.or_else(|| self.place_of(self.last?))
    }

    pub fn place_of(&self, id: u64) -> Option<usize> {
        self.rows.iter().position(|it| it.id == id)
    }

    /// The block somebody is in, with its field.
    pub fn block(&self) -> Option<(&Block, &Row)> {
        let here = self.here()?;
        Some((&self.blocks[here], &self.rows[here]))
    }

    fn row(&mut self, block: &Block) -> Row {
        self.next += 1;
        let mut edit = TextEdit::new(block.words.clone());
        edit.set_caret(0);
        Row { id: self.next, edit, number: 0, page: drawn(block) }
    }

    /// Takes the blocks as they are now. The fields of those that stay are kept, with the caret in them.
    fn take(&mut self, new: Vec<Block>) {
        let is_same = |(one, other): &(&Block, &Block)| {
            one.kind.is_like(other.kind) && one.words == other.words && one.level == other.level
        };
        let first = self.blocks.iter().zip(&new).take_while(is_same).count();
        let most = self.blocks.len().min(new.len()) - first;
        let ends = self.blocks.iter().rev().zip(new.iter().rev()).take(most);
        let last = ends.take_while(is_same).count();
        let (old_end, new_end) = (self.rows.len() - last, new.len() - last);
        let old: Vec<Row> = self.rows.drain(first..old_end).collect();
        let mut old = old.into_iter();
        let mut rows = Vec::new();
        for block in &new[first..new_end] {
            rows.push(match old.next() {
                Some(mut it) => {
                    if it.edit.text != block.words {
                        let at = it.edit.focus.min(block.words.len());
                        it.edit.replace_text(block.words.clone());
                        it.edit.set_caret(at);
                    }
                    it.page = drawn(block);
                    it
                }
                None => self.row(block),
            });
        }
        self.rows.splice(first..first, rows);
        self.rows.iter_mut().zip(1..).for_each(|(it, number)| it.number = number);
        self.blocks = new;
    }

    /// Puts the caret somewhere in the words of a block, and has the keys go there.
    fn go_to(&mut self, block: usize, [anchor, focus]: [usize; 2]) {
        for row in &mut self.rows {
            row.edit.focused = false;
        }
        if let Some(row) = self.rows.get_mut(block) {
            row.edit.focused = true;
            row.edit.set_selection(anchor, focus);
            self.last = Some(row.id);
            self.is_led = true;
        }
    }

    /// The kinds that are offered while `/` and a part of a name are typed.
    pub fn offers(&self) -> Vec<PageAct> {
        let Some((block, row)) = self.block().filter(|it| it.1.edit.focused) else {
            return Vec::new();
        };
        let Some(typed) = row.edit.text.strip_prefix('/') else { return Vec::new() };
        if block.kind != Kind::Text || self.is_refused {
            return Vec::new();
        }
        let typed = typed.to_lowercase();
        let fits = |it: &PageAct| {
            let mut names = std::iter::once(it.title()).chain(it.known_as().split(", "));
            names.any(|it| it.to_lowercase().split(' ').any(|it| it.starts_with(&typed)))
                || it.title().to_lowercase().starts_with(&typed)
        };
        page_act::KINDS.iter().copied().filter(fits).collect()
    }

    /// What the words at the caret are: bold, a link and so on.
    pub fn marks(&self) -> Vec<Run> {
        let Some((block, row)) = self.block().filter(|it| it.0.kind.is_words()) else {
            return Vec::new();
        };
        let (from, to) = row.edit.range();
        let is_in = |it: &Run| it.whole.start <= from && to <= it.whole.end;
        blocks::runs(&block.words).into_iter().filter(is_in).collect()
    }
}

/// It as a page of its own, if it isn't only words.
fn drawn(block: &Block) -> Option<Rc<Page>> {
    (block.kind == Kind::Other).then(|| {
        let in_tables = Rc::new(pictures_in_tables(&block.words));
        Rc::new(Page { text: block.words.as_str().into(), in_tables })
    })
}

impl TextEditor {
    /// Whether it is written on as a page, and not only read as one.
    pub fn is_written(&self) -> bool {
        self.has_page() && !self.writing.rows.is_empty()
    }

    /// Has the fields be what the text is.
    pub fn follow_text(&mut self) -> bool {
        let revision = self.edit.content_revision();
        if !self.has_page() || self.writing.revision == Some(revision) {
            return false;
        }
        let blocks = blocks::read(self.text());
        let blocks = if blocks.len() > MOST { Vec::new() } else { blocks };
        self.writing.take(blocks);
        self.writing.revision = Some(revision);
        true
    }

    /// Writes what was done to a block, and goes where somebody is then.
    fn write_page(&mut self, done: &Done, chosen: Option<[usize; 2]>) {
        let change = done.change(self.text());
        if let Some(change) = change {
            let now = blocks::read(&done.text);
            let at = now.get(done.block).map_or(0, |it| it.in_text(done.at.min(it.words.len())));
            self.write(&[change], at);
        }
        self.follow_text();
        let most = self.writing.blocks.get(done.block).map_or(0, |it| it.words.len());
        let caret = [done.at.min(most); 2];
        self.writing.go_to(done.block, chosen.unwrap_or(caret));
    }

    /// Writes what was typed into the field of a block.
    fn take_typed(&mut self, id: u64) -> bool {
        let writing = &self.writing;
        let Some(at) = writing.place_of(id) else { return false };
        let edit = &writing.rows[at].edit;
        let done = blocks::typed(self.text(), &writing.blocks, at, &edit.text, edit.focus);
        let Some(done) = done else { return false };
        let change = done.change(self.text());
        let end = change.as_ref().map_or(0, |it| it.range.start + it.text.len());
        // More than one block was pasted: the caret is where that ends.
        let most = blocks::read(&done.text).get(done.block).map_or(0, |it| it.words.len());
        if done.at > most {
            self.write_page(&done, None);
            let block = blocks::find(&self.writing.blocks, end);
            let place = self.writing.blocks[block].in_words(end);
            self.writing.go_to(block, [place; 2]);
            return true;
        }
        match change.filter(|it| !it.text.contains('\n')) {
            // As if it were typed there, so that a word is undone at once and not letter by letter.
            Some(Change { range, text }) => {
                if self.edit.range() != (range.start, range.start)
                    && self.edit.range() != (range.end, range.end)
                {
                    self.edit.break_history_group();
                }
                self.edit.set_selection(range.start, range.end);
                let key = if text.is_empty() { Key::Backspace } else { Key::Text(text) };
                self.edit.key(&KeyEvent { key, mods: Default::default() }, None);
                self.write_page(&done, None);
            }
            None => self.write_page(&done, None),
        }
        true
    }
}

impl App {
    /// The blocks of the page that is written on.
    pub fn writing(&self) -> Option<&Writing> {
        self.page().filter(|it| it.is_written()).map(|it| &it.writing)
    }

    pub fn writing_mut(&mut self) -> Option<&mut Writing> {
        self.page_mut().filter(|it| it.is_written()).map(|it| &mut it.writing)
    }

    /// Has the fields of each page be what its text is, whoever changed that, and the caret be seen after it was put
    /// somewhere.
    pub fn follow_writing(&mut self, tx: &mut Tx) -> bool {
        self.on_any(|app| {
            let has_changed = app.page_mut().is_some_and(TextEditor::follow_text);
            if app.writing_mut().is_some_and(|it| std::mem::take(&mut it.is_led)) {
                app.see_caret(tx);
            }
            has_changed
        })
    }

    /// Something was typed into the field of a block.
    pub fn typed_in(&mut self, id: u64) {
        let Some(editor) = self.page_mut() else { return };
        if editor.take_typed(id) {
            let writing = &mut editor.writing;
            writing.offered = 0;
            writing.is_refused &= writing.block().is_some_and(|it| it.0.words.starts_with('/'));
            self.has_typed();
        }
    }

    /// The caret is in this block now.
    pub fn is_in(&mut self, id: u64) {
        if let Some(writing) = self.writing_mut() {
            writing.last = Some(id);
        }
    }

    /// Does something to the block that somebody is in. Says whether it was done.
    pub fn change_block(
        &mut self,
        act: impl FnOnce(&str, &[Block], usize, usize) -> Option<Done>,
    ) -> bool {
        let Some(editor) = self.page_mut() else { return false };
        let writing = &editor.writing;
        let Some(here) = writing.here() else { return false };
        let at = writing.rows[here].edit.focus;
        let Some(done) = act(editor.text(), &writing.blocks, here, at) else { return false };
        editor.edit.break_history_group();
        editor.write_page(&done, None);
        self.has_typed();
        true
    }

    /// Writes other words into the block that somebody is in, with these chosen.
    pub fn change_words(&mut self, act: impl FnOnce(&str, [usize; 2]) -> (String, [usize; 2])) {
        let Some(editor) = self.page_mut() else { return };
        let writing = &editor.writing;
        let Some(here) = writing.here() else { return };
        let (block, edit) = (&writing.blocks[here], &writing.rows[here].edit);
        if !block.kind.is_words() {
            return;
        }
        let (words, chosen) = act(&block.words, [edit.anchor, edit.focus]);
        let done = blocks::typed(editor.text(), &writing.blocks, here, &words, chosen[1]);
        editor.edit.break_history_group();
        match done {
            Some(done) => editor.write_page(&done, Some(chosen)),
            None => editor.writing.go_to(here, chosen),
        }
        self.has_typed();
    }

    /// Goes to the end of a block that is known by its number, unless the caret is in it.
    pub fn go_to_writing(&mut self, id: u64) {
        let Some(writing) = self.writing() else { return };
        let Some(at) = writing.place_of(id) else { return };
        if writing.here() != Some(at) || !writing.rows[at].edit.focused {
            let end = writing.blocks[at].words.len();
            self.go_to_block(at, end);
        }
    }

    /// Goes to a place in a block.
    pub fn go_to_block(&mut self, block: usize, at: usize) {
        if let Some(writing) = self.writing_mut() {
            writing.go_to(block, [at; 2]);
        }
    }

    /// The caret is in sight again after what was typed or pressed.
    fn see_caret(&self, tx: &mut Tx) {
        let Some((_, row)) = self.writing().and_then(Writing::block) else { return };
        let (page, key) = (self.tabs.scope(), field_key(row.id));
        self.in_main(tx, move |tx| tx.scroll_into_view_in(page, key));
    }

    /// Puts the caret where the text was changed by *Undo*.
    pub fn go_to_change(&mut self) {
        let Some(editor) = self.page_mut() else { return };
        editor.follow_text();
        let at = editor.edit.focus;
        let writing = &mut editor.writing;
        if writing.blocks.is_empty() {
            return;
        }
        let block = blocks::find(&writing.blocks, at);
        let place = writing.blocks[block].in_words(at);
        writing.go_to(block, [place; 2]);
    }

    /// Goes on writing where the page ends.
    pub fn write_at_end(&mut self) {
        let Some(writing) = self.writing() else { return };
        let Some(last) = writing.blocks.len().checked_sub(1) else { return };
        let block = &writing.blocks[last];
        if block.kind.is_words() {
            let end = block.words.len();
            return self.go_to_block(last, end);
        }
        self.go_to_block(last, 0);
        self.change_block(blocks::followed);
    }

    /// The keys of the field of a block. Says whether it was one of them.
    pub fn block_key(&mut self, id: u64, event: &KeyEvent, tx: &mut Tx) -> bool {
        if page_act::on_key(self, event, tx) {
            return true;
        }
        let Some(writing) = self.writing() else { return false };
        let Some(here) = writing.place_of(id) else { return false };
        let (block, edit, mods) = (&writing.blocks[here], &writing.rows[here].edit, event.mods);
        if mods.cmd || mods.ctrl || mods.alt {
            return false;
        }
        let (from, to) = edit.range();
        let (is_start, is_end) = (to == 0, from == edit.text.len());
        let (is_item, is_words, kind) = (block.kind.is_item(), block.kind.is_words(), block.kind);
        let offers = writing.offers();
        if !offers.is_empty() && self.offer_key(&offers, event) {
            return true;
        }
        match event.key {
            Key::Enter if !is_words => false,
            Key::Enter if mods.shift => {
                self.without_chosen(id);
                self.change_block(blocks::broken);
                true
            }
            Key::Enter => {
                self.without_chosen(id);
                self.change_block(blocks::split);
                true
            }
            Key::Backspace if is_start => {
                self.change_block(|text, all, at, _| blocks::back(text, all, at));
                true
            }
            Key::Delete if is_end && from == to => {
                self.change_block(|text, all, at, _| blocks::joined_with_next(text, all, at));
                true
            }
            Key::Tab if is_item => {
                let is_in = !mods.shift;
                self.change_block(|text, all, block, at| {
                    blocks::indented(text, all, block, is_in, at)
                });
                true
            }
            // In code it is a tab. Escape leaves it, and then Tab goes on.
            Key::Tab if kind == Kind::Code && !mods.shift => {
                let edit = self.writing_mut().and_then(|it| it.rows.get_mut(here));
                if let Some(row) = edit {
                    row.edit.insert("\t");
                }
                self.typed_in(id);
                true
            }
            Key::Up | Key::Down if !mods.shift => {
                let is_up = event.key == Key::Up;
                let key = field_key(id);
                let is_at_edge = tx.input_at_visual_edge(&key, is_up) == Some(true);
                let across = tx.input_caret(&key).map(|it| it[0]);
                is_at_edge && self.go_beside(here, is_up, across, tx)
            }
            Key::Left if is_start && !mods.shift => self.go_beside(here, true, None, tx),
            Key::Right if is_end && from == to && !mods.shift => {
                self.go_beside(here, false, None, tx)
            }
            _ => false,
        }
    }

    /// Takes out what is chosen in a field.
    fn without_chosen(&mut self, id: u64) {
        let Some(editor) = self.page_mut() else { return };
        let Some(at) = editor.writing.place_of(id) else { return };
        let edit = &mut editor.writing.rows[at].edit;
        if !edit.selected().is_empty() {
            edit.insert("");
            editor.take_typed(id);
        }
    }

    /// Goes on in the block before or after one, under or over the same letter if it is known where that is.
    fn go_beside(&mut self, here: usize, is_up: bool, across: Option<f32>, tx: &mut Tx) -> bool {
        let Some(writing) = self.writing() else { return false };
        // Nobody can write in a line.
        let can = |it: &usize| writing.blocks[*it].kind != Kind::Rule;
        let next = if is_up {
            (0..here).rev().find(can)
        } else {
            (here + 1..writing.blocks.len()).find(can)
        };
        let Some(next) = next else { return false };
        let (id, words) = (writing.rows[next].id, writing.blocks[next].words.len());
        let is_drawn = writing.blocks[next].kind == Kind::Other;
        self.go_to_block(next, if is_up { words } else { 0 });
        if let Some(across) = across.filter(|_| !is_drawn) {
            tx.text_offset_on_edge_line(
                field_key(id),
                !is_up,
                across,
                move |app: &mut App, at: Option<usize>, _: &mut Tx| {
                    if let (Some(at), Some(writing)) = (at, app.writing_mut()) {
                        writing.go_to(next, [at; 2]);
                    }
                },
            );
        }
        true
    }

    /// The keys while kinds of blocks are offered.
    fn offer_key(&mut self, offers: &[PageAct], event: &KeyEvent) -> bool {
        let Some(writing) = self.writing_mut() else { return false };
        let at = writing.offered.min(offers.len() - 1);
        match event.key {
            Key::Down => writing.offered = (at + 1) % offers.len(),
            Key::Up => writing.offered = (at + offers.len() - 1) % offers.len(),
            Key::Escape => writing.is_refused = true,
            Key::Enter | Key::Tab => self.begin_kind(offers[at]),
            _ => return false,
        }
        true
    }

    /// Makes the block that `/` was typed in one of a kind.
    pub fn begin_kind(&mut self, act: PageAct) {
        if let Some(kind) = act.kind() {
            self.change_block(|text, all, at, _| blocks::begun(text, all, at, kind));
        }
    }

    /// Makes what is chosen bold and so on, or not any more.
    pub fn mark(&mut self, mark: Mark) {
        self.change_words(|words, chosen| blocks::marked(words, chosen, mark));
    }

    /// Asks where the words that are chosen lead, or the word at the caret.
    pub fn begin_link(&mut self, tx: &mut Tx) {
        let Some(writing) = self.writing() else { return };
        let Some((_, row)) = writing.block() else { return };
        let link = writing.marks().into_iter().find(|it| it.mark == Mark::Link);
        let (key, link) = (link_key(row.id), link.map_or(String::new(), |it| it.link));
        self.art.begin_typing(&key, &link);
        tx.focus_when_shown("typed-field", true);
    }

    /// Has some words of a block lead somewhere. With nothing they are no link any more.
    pub fn link_to(&mut self, id: u64, chosen: [usize; 2], link: &str) {
        let of = |it: &Writing| {
            let row = it.rows.iter().find(|it| it.edit.focused && it.id != id)?;
            Some((row.id, [row.edit.anchor, row.edit.focus]))
        };
        let Some(writing) = self.writing_mut() else { return };
        // Whoever went on to another block stays there.
        let elsewhere = of(writing);
        let Some(at) = writing.place_of(id) else { return };
        writing.go_to(at, chosen);
        self.change_words(|words, chosen| blocks::linked(words, chosen, link));
        if let Some((id, chosen)) = elsewhere
            && let Some(writing) = self.writing_mut()
            && let Some(at) = writing.place_of(id)
        {
            writing.go_to(at, chosen);
        }
    }

    /// Says in which language the code of a block is.
    pub fn say_language(&mut self, id: u64, language: &str) {
        let Some(editor) = self.page_mut() else { return };
        let writing = &editor.writing;
        let Some(at) = writing.place_of(id) else { return };
        let done = blocks::in_language(editor.text(), &writing.blocks, at, language);
        let change = done.and_then(|it| it.change(editor.text()));
        self.put_in_page(change);
    }

    /// Ticks a task off, or not.
    pub fn tick(&mut self, id: u64) {
        let Some(editor) = self.page_mut() else { return };
        let writing = &editor.writing;
        let Some(at) = writing.place_of(id) else { return };
        let done = blocks::ticked(editor.text(), &writing.blocks, at);
        let change = done.and_then(|it| it.change(editor.text()));
        self.put_in_page(change);
    }

    /// Changes the text of the page. The caret stays where it is.
    fn put_in_page(&mut self, change: Option<Change>) {
        if let Some((editor, change)) = self.page_mut().zip(change) {
            editor.put(change);
            editor.follow_text();
            self.has_typed();
        }
    }
}
