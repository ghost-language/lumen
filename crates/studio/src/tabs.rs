//! The files that are open, each as it was left.
//!
//! A file that is only looked at makes way for the next one. One that is kept has a tab of its
//! own until it is closed.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use studio_core::{Edge, File, Moves, Pages};

use rune::{ScrollPos, Tx};

use crate::camera::Camera;
use crate::files::{Content, Opened};
use crate::particles::ParticleEditor;
use crate::saving::{Bar, Work};

/// How many closed files can be opened again.
const MOST_CLOSED: usize = 20;

/// A file that is open.
pub struct Shown {
    pub opened: Opened,
    /// Where a picture is looked at from.
    pub camera: Option<Camera>,
    /// Whether Markdown or a table is shown as it was written.
    pub is_source: bool,
    /// The line of a text that something led to, from 0.
    pub line: Option<usize>,
    /// Whether it stays when another file is opened.
    pub is_kept: bool,
    /// How far a text is scrolled: Markdown as a page, and anything as it was written.
    scrolled: Rc<[Cell<[f32; 2]>; 2]>,
}

impl Shown {
    pub fn new(opened: Opened) -> Shown {
        let camera = match opened.content {
            Content::Picture { width, height, .. } => Some(Camera::new(width, height)),
            Content::Sprite(ref editor) => {
                let area = editor.sprite().area();
                Some(Camera::new(area.w as u32, area.h as u32))
            }
            Content::Map(ref editor) => Some(editor.camera()),
            Content::Tiles(ref editor) => Some(editor.camera()),
            Content::Particles(_) => Some(ParticleEditor::camera()),
            _ => None,
        };
        Shown {
            opened,
            camera,
            is_source: false,
            line: None,
            is_kept: false,
            scrolled: Rc::default(),
        }
    }

    /// Takes the place of the same file as it was before it changed. A picture that is as large
    /// as it was is still seen from the same place, which is what somebody wants who draws it
    /// in another app.
    fn follow(&mut self, old: Shown) {
        self.is_kept = old.is_kept;
        self.is_source = old.is_source;
        self.scrolled = old.scrolled;
        if let (Content::Font(new), Content::Font(old)) =
            (&mut self.opened.content, &old.opened.content)
        {
            new.follow(old);
        }
        // What was done to a text before can still be undone, and the carets stay.
        if let (Content::Text(new), Content::Text(_)) =
            (&mut self.opened.content, &old.opened.content)
            && let Content::Text(mut it) = old.opened.content
        {
            it.take(&new.whole());
            it.is_tiled = new.is_tiled;
            **new = *it;
        }
        if let Some(camera) = &self.camera {
            let same = old.camera.filter(|it| it.is_like(camera));
            self.camera = same.or(self.camera.take());
        }
    }

    /// The key of what is scrolled.
    pub fn key(&self) -> String {
        format!("{} {}", if self.is_page() { "page" } else { "text" }, self.path())
    }

    /// Whether it is shown as a page.
    pub fn is_page(&self) -> bool {
        !self.is_source && self.has_page()
    }

    /// Whether it can be shown as a page.
    pub fn has_page(&self) -> bool {
        matches!(&self.opened.content, Content::Text(editor)
            if editor.has_page() || editor.table().is_some())
    }

    pub fn scrolled(&self) -> [f32; 2] {
        self.scrolled[usize::from(self.is_page())].get()
    }

    /// Lets it begin at its start.
    pub fn forget_scroll(&self) {
        self.scrolled.iter().for_each(|it| it.set([0.0; 2]));
    }

    /// Has it begin so far down.
    pub fn scroll_to(&self, down: f32) {
        self.scrolled.iter().for_each(|it| it.set([0.0, down]));
    }

    /// Whether it is a page of the documentation. One that is only looked at makes way for the
    /// next page, and never for a file, as somebody reads it beside what they write.
    pub fn is_doc(&self) -> bool {
        matches!(self.opened.content, Content::Doc(_))
    }

    /// Whether it is the page of a new tab.
    pub fn is_new(&self) -> bool {
        matches!(self.opened.content, Content::New)
    }

    /// Whether it is only there for now, so the next start of the app has none of it.
    pub fn is_passing(&self) -> bool {
        matches!(
            self.opened.content,
            Content::New | Content::Game | Content::Changes | Content::Pack(_)
        )
    }

    /// Goes where it was left, once it is there.
    pub fn goes_back(&self) -> impl Fn(&mut Tx) + 'static {
        let (key, [x, y]) = (self.key(), self.scrolled());
        move |tx| {
            if [x, y] != [0.0; 2] {
                tx.scroll_to_instant(key.clone(), x, y);
            }
        }
    }

    /// Takes how far it is scrolled now.
    pub fn hears_scroll(&self) -> impl Fn(ScrollPos) + 'static {
        let (all, at) = (Rc::clone(&self.scrolled), usize::from(self.is_page()));
        move |place| all[at].set(place.offset)
    }

    pub fn path(&self) -> &str {
        &self.opened.file.path
    }

    /// Whether it has changes that aren't saved.
    pub fn is_changed(&self) -> bool {
        self.opened.content.work().is_some_and(Work::is_changed)
    }

    /// Its file has another path now, and is as it was otherwise.
    pub fn goes_to(&mut self, folder: &Path, file: File) {
        let place = folder.join(&file.path);
        let beside = || place.parent().unwrap_or(&place).to_owned();
        match &mut self.opened.content {
            Content::Text(it) => it.path = file.path.clone(),
            Content::Map(it) => it.place = place.clone(),
            Content::Tiles(it) => it.folder = beside(),
            Content::Particles(it) => it.place = place.clone(),
            _ => {}
        }
        if let Some(work) = self.opened.content.work_mut() {
            work.upkeep_mut().aside = Default::default();
        }
        self.opened.file = file;
    }

    /// Shows the same file as it is now, from where it was seen.
    pub fn take(&mut self, opened: Opened) {
        let old = std::mem::replace(self, Shown::new(opened));
        self.follow(old);
    }
}

/// One of the pages beside each other: the files that have a tab there, in order.
#[derive(Default)]
struct Pane {
    id: u32,
    all: Vec<Shown>,
    /// The one that is seen. It is one of them, unless there are none.
    at: usize,
}

impl Pane {
    fn shown(&self) -> Option<&Shown> {
        self.all.get(self.at)
    }

    fn place(&self, path: &str) -> Option<usize> {
        self.all.iter().position(|it| it.path() == path)
    }

    /// Whether what is seen there is of the same sort: a page of the documentation, or a file.
    fn is_for(&self, shown: &Shown) -> bool {
        self.shown().is_none_or(|it| it.is_new() || it.is_doc() == shown.is_doc())
    }

    fn insert(&mut self, at: usize, shown: Shown) {
        self.at = at.min(self.all.len());
        self.all.insert(self.at, shown);
    }

    /// Takes one out. The one after it is seen then, or the one before if it was the last.
    fn remove(&mut self, at: usize) -> Shown {
        let gone = self.all.remove(at);
        if at < self.at || self.at == self.all.len() {
            self.at = self.at.saturating_sub(1);
        }
        gone
    }

    /// Opens a file in place of the one that is only looked at, or after the one that is seen.
    fn open(&mut self, shown: Shown) {
        // What is opened from a new tab is opened in it.
        if self.shown().is_some_and(Shown::is_new) {
            self.all[self.at] = Shown { is_kept: true, ..shown };
            return;
        }
        if let Some(at) = self
            .all
            .iter()
            .position(|it| !it.is_kept && !shown.is_new() && it.is_doc() == shown.is_doc())
        {
            self.all[at] = shown;
            self.at = at;
        } else {
            let after = if self.all.is_empty() { 0 } else { self.at + 1 };
            self.insert(after, shown);
        }
    }

    fn read_again(
        &mut self,
        is_all: bool,
        now: &impl Fn(&str) -> Option<File>,
        read: &impl Fn(&File) -> Opened,
    ) {
        let seen = self.shown().map(|it| it.path().to_owned());
        let before = self.at;
        let mut left = 0;
        for (at, mut old) in std::mem::take(&mut self.all).into_iter().enumerate() {
            let now = now(old.path());
            // Nobody loses what they have done, whatever has become of the file.
            let is_changed = old.is_changed();
            if let Some(work) = old.opened.content.work_mut()
                && (is_changed || now.as_ref() == Some(&old.opened.file))
            {
                match now {
                    Some(file) if file != old.opened.file => {
                        work.upkeep_mut().bar = Some(Bar::Clash);
                        old.opened.file = file;
                    }
                    Some(_) => {}
                    None => work.upkeep_mut().bar = Some(Bar::Gone),
                }
                old.opened.content.look_again();
                self.all.push(old);
                continue;
            }
            let Some(file) = now else {
                left += usize::from(at < before);
                continue;
            };
            // Nobody has touched it, so it stays as it is, a sound that plays too.
            if !is_all && file == old.opened.file {
                self.all.push(old);
                continue;
            }
            let mut shown = Shown::new(read(&file));
            shown.follow(old);
            self.all.push(shown);
        }
        self.at = (before - left).min(self.all.len().saturating_sub(1));
        self.at = seen.and_then(|it| self.place(&it)).unwrap_or(self.at);
    }
}

/// Where a tab can be put.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    /// Among the tabs of a page, before the one that is there now.
    Tab { pane: u32, at: usize },
    /// On a page of its own, at a side of another.
    Own { pane: u32, edge: Edge },
}

impl To {
    pub fn pane(self) -> u32 {
        match self {
            To::Tab { pane, .. } | To::Own { pane, .. } => pane,
        }
    }
}

/// Everything that is open. There can be several pages beside each other, each with tabs of its
/// own, and a file is on one of them. What is asked and done here is about the page that has the
/// keys, if nothing else is said, or about the one that is drawn just now.
pub struct Tabs {
    /// The pages in the order in which they were used, so the last one has the keys. There is
    /// always one, and each has a tab, unless there is only that one.
    panes: Vec<Pane>,
    /// Where each of them is.
    pages: Pages,
    /// The one that the pointer is over.
    pub over: Option<u32>,
    /// The one that is meant now, if it isn't the one that has the keys.
    meant: Cell<Option<u32>>,
    /// Whether another one has got the keys, and what is written on hasn't been told.
    has_turned: bool,
    /// The paths of those that were closed, the last one last.
    closed: Vec<(String, usize)>,
}

impl Default for Tabs {
    fn default() -> Tabs {
        Tabs::beside(Pages::default())
    }
}

impl Tabs {
    /// Pages that are beside each other so, with nothing on them.
    pub fn beside(pages: Pages) -> Tabs {
        let pane = |id| Pane { id, ..Pane::default() };
        let panes = pages.all().into_iter().rev().map(pane).collect();
        Tabs {
            panes,
            pages,
            over: None,
            meant: Cell::new(None),
            has_turned: false,
            closed: Vec::new(),
        }
    }

    fn now(&self) -> usize {
        let meant =
            self.meant.get().and_then(|it| self.panes.iter().position(|pane| pane.id == it));
        meant.unwrap_or(self.panes.len() - 1)
    }

    fn pane(&self) -> &Pane {
        &self.panes[self.now()]
    }

    fn pane_mut(&mut self) -> &mut Pane {
        let now = self.now();
        &mut self.panes[now]
    }

    /// The one with a file, and the place of that in it. The one that is meant is asked first.
    fn find(&self, path: &str) -> Option<(usize, usize)> {
        let now = self.now();
        let others = (0..self.panes.len()).rev().filter(|it| *it != now);
        std::iter::once(now).chain(others).find_map(|it| Some((it, self.panes[it].place(path)?)))
    }

    // The pages.

    /// The number of the page that is meant.
    pub fn here(&self) -> u32 {
        self.pane().id
    }

    /// Whether that one has the keys.
    pub fn is_here(&self) -> bool {
        self.now() + 1 == self.panes.len()
    }

    /// The key of the page that is meant. What is on two of them can have the same key, so it is
    /// looked for within this.
    pub fn scope(&self) -> String {
        format!("pane {}", self.here())
    }

    /// Has another page be the one that is meant, and answers which one was.
    pub fn mean(&self, pane: Option<u32>) -> Option<u32> {
        self.meant.replace(pane)
    }

    /// How the pages are beside each other.
    pub fn pages(&self) -> &Pages {
        &self.pages
    }

    /// Has the first of two pages that meet have so much of what both have.
    pub fn share(&mut self, gap: usize, share: f32) {
        self.pages.share(gap, share);
    }

    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    /// The files that are seen, on every page.
    pub fn seen(&self) -> impl Iterator<Item = &Shown> {
        self.panes.iter().filter_map(Pane::shown)
    }

    /// The page that a file is seen on.
    pub fn page_of(&self, path: &str) -> Option<u32> {
        let is_it = |it: &&Pane| it.shown().is_some_and(|it| it.path() == path);
        self.panes.iter().find(is_it).map(|it| it.id)
    }

    /// The files that aren't seen on any page.
    pub fn hidden_mut(&mut self) -> impl Iterator<Item = &mut Shown> {
        self.panes.iter_mut().flat_map(|pane| {
            let (at, all) = (pane.at, pane.all.iter_mut().enumerate());
            all.filter(move |it| it.0 != at).map(|it| it.1)
        })
    }

    /// Gives a page the keys. Answers whether it is another one than before.
    pub fn turn_to(&mut self, pane: u32) -> bool {
        let Some(at) = self.panes.iter().position(|it| it.id == pane) else { return false };
        self.meant.set(None);
        let is_other = at + 1 != self.panes.len();
        let pane = self.panes.remove(at);
        self.panes.push(pane);
        self.has_turned |= is_other;
        is_other
    }

    /// Whether another page has got the keys since this was asked last.
    pub fn take_turned(&mut self) -> bool {
        std::mem::take(&mut self.has_turned)
    }

    /// The page after the one that has the keys, from the left and from the top.
    pub fn next_page(&self, is_forward: bool) -> u32 {
        let all = self.pages.all();
        let at = all.iter().position(|it| *it == self.here()).unwrap_or(0);
        all[(at + if is_forward { 1 } else { all.len() - 1 }) % all.len()]
    }

    /// Makes a page at a side of another, and gives it the keys. It has to get a tab.
    pub fn split(&mut self, pane: u32, edge: Edge) -> u32 {
        let id = (0..).find(|id| self.panes.iter().all(|it| it.id != *id)).unwrap_or_default();
        self.pages.split(pane, edge, id);
        self.panes.push(Pane { id, ..Pane::default() });
        self.meant.set(None);
        self.has_turned = true;
        id
    }

    /// Lets go of the pages that have nothing left.
    pub fn tidy(&mut self) {
        let is_empty = |it: &Pane| it.all.is_empty();
        while self.is_split()
            && let Some(at) = self.panes.iter().position(is_empty)
        {
            self.has_turned |= at + 1 == self.panes.len();
            let gone = self.panes.remove(at);
            self.pages.remove(gone.id);
        }
    }

    /// Whether a tab would be anywhere else then.
    pub fn moves(&self, path: &str, to: To) -> bool {
        let Some((from, at)) = self.find(path) else { return true };
        let from = &self.panes[from];
        match to {
            _ if from.id != to.pane() => true,
            To::Tab { at: to, .. } => to != at && to != at + 1,
            To::Own { .. } => from.all.len() > 1,
        }
    }

    /// Puts a tab elsewhere, and shows it there.
    pub fn put(&mut self, path: &str, to: To) {
        if !self.moves(path, to) {
            return;
        }
        let Some((from, place)) = self.find(path) else { return };
        let from = self.panes[from].id;
        let Some(old) = self.panes.iter_mut().find(|it| it.id == from) else { return };
        let shown = old.remove(place);
        let to = match to {
            // Those after it have moved up.
            To::Tab { pane, at } if pane == from && place < at => To::Tab { pane, at: at - 1 },
            _ => to,
        };
        self.open_at(shown, to);
        self.tidy();
    }

    /// Opens a file at a certain place, where it stays.
    pub fn open_at(&mut self, mut shown: Shown, to: To) {
        shown.is_kept = true;
        let at = match to {
            To::Tab { pane, at } => {
                self.turn_to(pane);
                at
            }
            To::Own { pane, edge } => {
                self.split(pane, edge);
                0
            }
        };
        let pane = self.pane_mut();
        // Two pages can have a new tab, and one is enough.
        match pane.place(shown.path()) {
            Some(at) => pane.at = at,
            None => pane.insert(at, shown),
        }
    }

    /// Puts all of them on one page, in the order in which they are seen.
    pub fn join(&mut self) {
        let here = self.here();
        let seen = self.shown().map(|it| it.path().to_owned());
        let mut panes = std::mem::take(&mut self.panes);
        let mut one = Pane { id: here, ..Pane::default() };
        for id in self.pages.all() {
            let Some(at) = panes.iter().position(|it| it.id == id) else { continue };
            for shown in panes.remove(at).all {
                if one.place(shown.path()).is_none() {
                    one.all.push(shown);
                }
            }
        }
        one.at = seen.and_then(|it| one.place(&it)).unwrap_or(0);
        self.panes = vec![one];
        self.pages = Pages::One(here);
        self.meant.set(None);
    }

    /// Everything that is open, with the number of its page and whether it is seen there, for the
    /// next time. The page that has the keys comes last.
    pub fn kept(&self) -> impl Iterator<Item = (u32, bool, &Shown)> {
        self.panes.iter().flat_map(|pane| {
            let it = pane.all.iter().enumerate();
            it.map(|(at, shown)| (pane.id, at == pane.at, shown))
        })
    }

    /// Opens one as it was the last time, on the page with that number if there is one.
    pub fn open_as_kept(&mut self, page: u32, is_seen: bool, mut shown: Shown) {
        shown.is_kept = true;
        self.turn_to(page);
        let pane = self.pane_mut();
        pane.all.push(shown);
        if is_seen {
            pane.at = pane.all.len() - 1;
        }
    }

    // The tabs of the page.

    /// The file that is seen.
    pub fn shown(&self) -> Option<&Shown> {
        self.pane().shown()
    }

    pub fn shown_mut(&mut self) -> Option<&mut Shown> {
        let pane = self.pane_mut();
        pane.all.get_mut(pane.at)
    }

    /// Those that have a tab on the page.
    pub fn all(&self) -> &[Shown] {
        &self.pane().all
    }

    /// Those on all pages.
    pub fn every(&self) -> impl Iterator<Item = &Shown> {
        self.panes.iter().flat_map(|it| &it.all)
    }

    pub fn every_mut(&mut self) -> impl Iterator<Item = &mut Shown> {
        self.panes.iter_mut().flat_map(|it| &mut it.all)
    }

    pub fn at(&self) -> usize {
        self.pane().at
    }

    /// A file, if it is open.
    pub fn find_mut(&mut self, path: &str) -> Option<&mut Shown> {
        let (pane, at) = self.find(path)?;
        self.panes[pane].all.get_mut(at)
    }

    /// Goes to a file if it is open, wherever that is.
    pub fn go_to(&mut self, path: &str) -> bool {
        let Some((pane, at)) = self.find(path) else { return false };
        self.panes[pane].at = at;
        self.turn_to(self.panes[pane].id);
        true
    }

    /// Opens a file. Somebody who reads beside what they write goes on with both: a page of the
    /// documentation is opened where one is seen, and a file where there is none.
    pub fn open(&mut self, shown: Shown) {
        if !shown.is_new() && !self.pane().is_for(&shown) {
            let other = self.panes.iter().rev().find(|it| it.is_for(&shown)).map(|it| it.id);
            other.into_iter().for_each(|it| _ = self.turn_to(it));
        }
        self.pane_mut().open(shown);
    }

    /// Keeps a file open.
    pub fn keep(&mut self, path: &str) {
        if let Some(it) = self.find_mut(path) {
            it.is_kept = true;
        }
    }

    /// Has a file make way for the next one again, instead of any other that would.
    pub fn pass(&mut self, path: &str) {
        let Some((pane, at)) = self.find(path) else { return };
        let pane = &mut self.panes[pane];
        pane.all[at].is_kept = false;
        let is_doc = pane.all[at].is_doc();
        let other = |(place, it): (usize, &Shown)| {
            (place != at && !it.is_kept && it.is_doc() == is_doc).then_some(place)
        };
        if let Some(other) = pane.all.iter().enumerate().find_map(other) {
            pane.remove(other);
        }
    }

    /// Closes a file, and the page with it if it was the last there.
    pub fn close(&mut self, path: &str) {
        let Some((pane, at)) = self.find(path) else { return };
        let gone = self.panes[pane].remove(at);
        self.closed.retain(|(it, _)| it != gone.path());
        if !gone.is_passing() {
            self.closed.push((gone.opened.file.path, at));
        }
        if self.closed.len() > MOST_CLOSED {
            self.closed.remove(0);
        }
        self.tidy();
    }

    /// Opens one again where it was. It stays, and nothing makes way for it.
    pub fn open_again(&mut self, mut shown: Shown, at: usize) {
        shown.is_kept = true;
        self.pane_mut().insert(at, shown);
    }

    /// Goes on knowing those that were closed when something has moved.
    pub fn closed_moved(&mut self, it: &Moves) {
        for (path, _) in &mut self.closed {
            *path = it.of(path).unwrap_or(std::mem::take(path));
        }
    }

    /// The path of the file that was closed last, and where it was. It is forgotten.
    pub fn take_closed(&mut self) -> Option<(String, usize)> {
        self.closed.pop()
    }

    pub fn has_closed(&self) -> bool {
        !self.closed.is_empty()
    }

    /// Goes to the next one, or the one before. After the last comes the first.
    pub fn step(&mut self, is_forward: bool) {
        let pane = self.pane_mut();
        let count = pane.all.len().max(1);
        pane.at = (pane.at + if is_forward { 1 } else { count - 1 }) % count;
    }

    /// Goes through all of them after the folder was read. `now` answers the file as it is, or
    /// nothing if it is gone, and `read` reads one that has changed.
    pub fn read_again(
        &mut self,
        is_all: bool,
        now: impl Fn(&str) -> Option<File>,
        read: impl Fn(&File) -> Opened,
    ) {
        self.panes.iter_mut().for_each(|it| it.read_again(is_all, &now, &read));
        self.tidy();
    }
}

#[cfg(test)]
mod tests {
    use studio_core::Kind;

    use super::*;

    fn shown(path: &str) -> Shown {
        let file = File { path: path.to_owned(), kind: Kind::Other, size: 0, changed: None };
        Shown::new(Opened { file, content: Content::Nothing(String::new()) })
    }

    fn kept(paths: &[&str]) -> Tabs {
        let mut tabs = Tabs::default();
        for path in paths {
            tabs.open(shown(path));
            tabs.keep(path);
        }
        tabs
    }

    /// The paths, with the one that is seen in brackets.
    fn names(tabs: &Tabs) -> String {
        let name = |(at, it): (usize, &Shown)| {
            if at == tabs.at() { format!("[{}]", it.path()) } else { it.path().to_owned() }
        };
        tabs.all().iter().enumerate().map(name).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn one_that_is_only_looked_at_makes_way() {
        let mut tabs = kept(&["a", "b"]);
        assert!(tabs.go_to("a"));
        tabs.open(shown("c"));
        assert_eq!(names(&tabs), "a [c] b");
        tabs.go_to("b");
        tabs.open(shown("d"));
        assert_eq!(names(&tabs), "a [d] b");
        tabs.keep("d");
        tabs.open(shown("e"));
        assert_eq!(names(&tabs), "a d [e] b");
    }

    #[test]
    fn closing_one_shows_the_one_beside_it() {
        let mut tabs = kept(&["a", "b", "c", "d"]);
        tabs.go_to("b");
        tabs.close("b");
        assert_eq!(names(&tabs), "a [c] d");
        tabs.close("a");
        assert_eq!(names(&tabs), "[c] d");
        tabs.step(false);
        assert_eq!(names(&tabs), "c [d]");
        tabs.close("d");
        tabs.close("c");
        assert!(tabs.shown().is_none());
        tabs.step(true);
        tabs.close("c");
        while let Some((path, at)) = tabs.take_closed() {
            tabs.open_again(shown(&path), at);
        }
        assert_eq!(names(&tabs), "a [b] c d");
    }

    #[test]
    fn one_can_be_put_elsewhere() {
        let mut tabs = kept(&["a", "b", "c"]);
        let to = |at| To::Tab { pane: 0, at };
        // Before itself and before the next it is where it was.
        assert!(!tabs.moves("a", to(0)) && !tabs.moves("a", to(1)) && tabs.moves("a", to(2)));
        assert!(!tabs.moves("a", To::Own { pane: 0, edge: Edge::Left }) || tabs.all().len() > 1);
        tabs.put("a", to(2));
        assert_eq!(names(&tabs), "b [a] c");
        tabs.put("a", to(9));
        assert_eq!(names(&tabs), "b c [a]");
        tabs.step(true);
        assert_eq!(names(&tabs), "[b] c a");
    }

    /// The tabs of every page, with the page that has the keys marked.
    fn pages(tabs: &Tabs) -> String {
        let all = tabs.pages().all().into_iter().map(|pane| {
            let before = tabs.mean(Some(pane));
            let mark = if tabs.is_here() { "*" } else { "" };
            let named = format!("{mark}{}", names(tabs));
            tabs.mean(before);
            named
        });
        all.collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn pages_are_beside_each_other() {
        let mut tabs = kept(&["a", "b", "c"]);
        let own = |pane, edge| To::Own { pane, edge };
        tabs.put("a", own(tabs.here(), Edge::Right));
        assert_eq!(pages(&tabs), "b [c] | *[a]");
        // The page that has the keys is the one that things open on.
        tabs.open(shown("d"));
        assert_eq!(pages(&tabs), "b [c] | *a [d]");
        // Going to a file goes to the page that it is on.
        assert!(tabs.go_to("c"));
        assert_eq!(pages(&tabs), "*b [c] | a [d]");
        assert!(tabs.take_turned() && !tabs.take_turned());
        let right = tabs.next_page(true);
        tabs.put("c", To::Tab { pane: right, at: 1 });
        assert_eq!(pages(&tabs), "[b] | *a [c] d");
        // A page without tabs is none.
        tabs.close("b");
        assert_eq!(pages(&tabs), "*a [c] d");
        assert!(!tabs.is_split());
        tabs.put("d", own(tabs.here(), Edge::Top));
        assert_eq!(pages(&tabs), "*[d] | a [c]");
        tabs.join();
        assert_eq!(pages(&tabs), "*[d] a c");
        // The only one can't go beside itself.
        let mut one = kept(&["a"]);
        assert!(!one.moves("a", own(one.here(), Edge::Left)));
        one.put("a", own(one.here(), Edge::Left));
        assert_eq!(pages(&one), "*[a]");
    }

    #[test]
    fn what_is_gone_is_closed_on_every_page() {
        let mut tabs = kept(&["a", "b"]);
        tabs.put("b", To::Own { pane: tabs.here(), edge: Edge::Bottom });
        let read = |file: &File| shown(&file.path).opened;
        tabs.read_again(false, |path| (path != "b").then(|| shown(path).opened.file), read);
        assert_eq!(pages(&tabs), "*[a]");
    }

    #[test]
    fn those_that_are_gone_are_closed_when_the_folder_is_read() {
        let mut tabs = kept(&["a", "b", "c", "d"]);
        let read = |file: &File| shown(&file.path).opened;
        let without = |gone: &'static [&str]| {
            move |path: &str| (!gone.contains(&path)).then(|| shown(path).opened.file)
        };
        tabs.go_to("c");
        tabs.read_again(false, without(&["a"]), read);
        assert_eq!(names(&tabs), "b [c] d");
        tabs.read_again(true, without(&["c"]), read);
        assert_eq!(names(&tabs), "b [d]");
        assert!(tabs.all().iter().all(|it| it.is_kept));
        tabs.read_again(false, without(&["b", "d"]), read);
        assert!(tabs.shown().is_none());
    }
}
