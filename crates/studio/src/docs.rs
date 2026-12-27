//! The documentation in the window: a page of it is open in a tab, as a file is, and what is
//! asked about a name leads there.

use std::ops::Range;
use std::sync::Arc;

use rune::{TextEdit, Tx};
use studio_core::code::{Meaning, text_in};
use studio_core::docs::{Doc, Docs, PLACE, Spot};
use studio_core::game_docs::{self, Written};
use studio_core::{File, Kind};

use crate::app::{App, Over};
use crate::files::{Content, Opened};
use crate::tabs::Shown;

/// What is typed first to find something in the documentation.
pub const SOUGHT: char = '?';

/// How far what was led to is from the top.
const ABOVE: f32 = 28.0;

/// The page that is open, which is the list of all of them if there is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub doc: Option<usize>,
    /// The part of it that something led to.
    pub part: Option<usize>,
}

impl Reading {
    /// Reads what the path of a tab says.
    fn of(docs: &Docs, path: &str) -> Option<Reading> {
        if path == PLACE {
            return Some(Reading::default());
        }
        let Spot { doc, part } = docs.follow("", path)?;
        Some(Reading { doc: Some(doc), part })
    }

    pub fn page(self, docs: &Docs) -> Option<&Arc<Doc>> {
        docs.all.get(self.doc?)
    }

    /// What the tab with a path is called.
    pub fn name(self, path: &str) -> &str {
        match self.doc {
            None => "Documentation",
            // Those about a game come after all others, and end with what they are about.
            Some(at) => docs()
                .all
                .get(at)
                .map_or_else(|| path.rsplit('/').next().unwrap_or(path), |doc| &doc.page.title),
        }
    }
}

/// Every page that comes with Lumen.
pub fn docs() -> &'static Arc<Docs> {
    lumen_tools::docs::all()
}

/// Whether the path of a tab is that of a page of the documentation.
pub fn is_doc(path: &str) -> bool {
    path.starts_with(PLACE)
}

/// What the tab of a page has for a file.
pub fn file(docs: &Docs, path: &str) -> Option<File> {
    let size = Reading::of(docs, path)?.page(docs).map_or(0, |it| it.text.len() as u64);
    Some(File { path: path.to_owned(), kind: Kind::Other, size, changed: None })
}

/// Opens the page that a path is of.
pub fn open(docs: &Docs, path: &str) -> Option<Shown> {
    let reading = Reading::of(docs, path)?;
    let path = path.split('#').next().unwrap_or(path);
    Some(Shown::new(Opened { file: file(docs, path)?, content: Content::Doc(reading) }))
}

/// The key of a part of a page.
pub fn part_key(part: usize) -> String {
    format!("part {part}")
}

impl App {
    /// The page of the documentation that is seen.
    pub fn reading(&self) -> Option<Reading> {
        match self.opened()?.content {
            Content::Doc(it) => Some(it),
            _ => None,
        }
    }

    /// Takes what the pages about the game say now. A page that is open stays so.
    pub fn take_game_docs(&mut self, pages: Vec<Written>) -> bool {
        let new = self.docs.with_game(pages);
        let is_same = new.all.len() == self.docs.all.len()
            && new.all.iter().zip(&self.docs.all).all(|(new, old)| Arc::ptr_eq(new, old));
        if is_same {
            return false;
        }
        let old = std::mem::replace(&mut self.docs, Arc::new(new));
        for shown in self.tabs.every_mut() {
            if let Content::Doc(reading) = &mut shown.opened.content {
                let key = reading.page(&old).map(|it| it.key.clone());
                *reading = Reading { doc: key.and_then(|it| self.docs.find(&it)), ..*reading };
            }
        }
        true
    }

    /// Reads the pages about the game, as it has just been opened.
    pub fn read_game_docs(&mut self) {
        let Some(project) = &self.project else { return };
        let code = project.files.iter().filter(|it| it.kind == Kind::Code);
        let read = |it: &File| Some((it.path.clone(), text_in(&project.folder.join(&it.path))?));
        let pages = game_docs::pages(&code.filter_map(read).collect());
        self.take_game_docs(pages);
    }

    /// Shows the list of all pages.
    pub fn show_docs(&mut self, tx: &mut Tx) {
        self.go_and_remember(PLACE, 0..0, tx);
    }

    /// Shows a page, or a part of one.
    pub fn read_about(&mut self, spot: Spot, tx: &mut Tx) {
        self.go_and_remember(&self.docs.link(spot), 0..0, tx);
    }

    /// Finds something in the documentation.
    pub fn search_docs(&mut self, words: &str, tx: &mut Tx) {
        self.show_over(Some(Over::Palette), tx);
        self.typed = TextEdit::new(format!("{SOUGHT}{words}"));
    }

    /// Shows what the documentation says of a name, or looks for it there.
    pub fn read_meaning(&mut self, meaning: Option<&Meaning>, tx: &mut Tx) {
        match meaning.map(|it| (self.docs.about(it), it)) {
            Some((Some(spot), _)) => self.read_about(spot, tx),
            Some((None, it)) => self.search_docs(&it.name, tx),
            None => self.show_docs(tx),
        }
    }

    /// Goes to a page that is known by its path, and as far down as somebody was. It answers
    /// whether there is one.
    pub fn go_to_doc(&mut self, path: &str, down: Range<usize>, tx: &mut Tx) -> bool {
        let Some(shown) = open(&self.docs, path) else { return false };
        let Content::Doc(reading) = shown.opened.content else { return false };
        let was_seen = self.reading().is_some_and(|it| it.doc == reading.doc);
        self.show_tab(shown);
        let Some(shown) = self.tabs.shown_mut() else { return false };
        shown.opened.content = Content::Doc(reading);
        let key = shown.key();
        if let Some(part) = reading.part {
            // One that is only drawn now goes there by itself.
            shown.forget_scroll();
            if was_seen {
                tx.scroll_key_to(part_key(part), ABOVE);
            }
        } else {
            shown.scroll_to(down.start as f32);
            if was_seen {
                tx.scroll_to_instant(key, 0.0, down.start as f32);
            }
        }
        true
    }

    /// Goes where a link in the documentation leads. It answers whether it is one of those.
    pub fn follow_doc(&mut self, link: &str, tx: &mut Tx) -> bool {
        let Some(from) = self.reading().and_then(|it| it.page(&self.docs)) else { return false };
        let Some(spot) = self.docs.follow(&from.key, link) else { return false };
        self.read_about(spot, tx);
        true
    }
}

/// Goes to the part that something led to, once it is there.
pub fn goes_to_part(part: usize) -> impl Fn(&mut Tx) + 'static {
    move |tx| tx.scroll_key_to(part_key(part), ABOVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_can_be_read() {
        let docs = docs();
        assert!(docs.all.len() > 60);
        for doc in &docs.all {
            let (key, page) = (&doc.key, &doc.page);
            assert!(!page.title.is_empty(), "{key} has no title");
            assert!(page.brief.len() > 10, "{key} doesn't say what it is: {}", page.brief);
            assert!(!page.brief.starts_with(['-', '|', '#']), "{key}: {}", page.brief);
        }
    }

    /// A link that leads nowhere is only text to whoever reads, so nobody would say so.
    #[test]
    fn links_between_pages_lead_somewhere() {
        for doc in &docs().all {
            for link in doc.text.split("](").skip(1) {
                let link = link.split(')').next().unwrap_or_default();
                let is_page = link.ends_with(".md") || link.contains(".md#");
                if is_page && !link.contains("://") {
                    assert!(docs().follow(&doc.key, link).is_some(), "{}: {link}", doc.key);
                }
            }
        }
    }
}
