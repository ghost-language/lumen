//! What the panel for the preview shows of what somebody works on, and how it is looked at. The
//! page has a camera of its own.

use std::cell::{Ref, RefCell};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use rune::Tx;
use rune_kit::syntax::Syntax;
use studio_core::{File, Kind, Panel, headings};

use crate::app::App;
use crate::camera::Camera;
use crate::files::{self, Content, Opened};
use crate::view::document::heading_key;

/// What is under something that can be seen through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    #[default]
    Checks,
    Dark,
    Light,
}

impl Ground {
    pub fn next(self) -> Ground {
        match self {
            Ground::Checks => Ground::Dark,
            Ground::Dark => Ground::Light,
            Ground::Light => Ground::Checks,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ground::Checks => "checks",
            Ground::Dark => "dark",
            Ground::Light => "light",
        }
    }
}

/// A file that a program names: the line it does so on, and its path.
pub type Named = (usize, String);

/// What was read of a program: its path, its revision, how many files there were, and what it
/// names.
type Read = (String, u64, usize, Vec<Named>);

/// A file that takes longer than this to read is one that somebody would notice going past.
const SLOW: Duration = Duration::from_millis(12);
/// After one of those the next is read once the arrows have been still for so long.
const REST: Duration = Duration::from_millis(120);

#[derive(Default)]
pub struct Previewing {
    pub ground: Ground,
    /// What the camera looks at, and the camera.
    camera: RefCell<Option<(String, Camera)>>,
    named: RefCell<Option<Read>>,
    /// The file that is seen for a program.
    pub beside: Option<Opened>,
    /// The file that the arrows are at in the list of files, instead of the one that is open.
    pub listed: Option<Opened>,
    /// Whether the pointer is over the panel.
    pub is_pointed: bool,
    /// How long the last of them took to read, and which one is waited with, and since when.
    took: Duration,
    waits: Option<(String, Instant)>,
    /// The one that somebody chose, for as long as the caret stays in its line.
    chosen: Option<Named>,
    /// The heading that the page is at, for the source of one.
    heading: Option<usize>,
}

impl Previewing {
    /// Has the camera look at something, from where it did if it is the same as before.
    pub fn look_at<T>(&self, key: &str, size: [i32; 2], see: impl FnOnce(&Camera) -> T) -> T {
        let mut camera = self.camera.borrow_mut();
        let [wide, tall] = size.map(|it| it.max(1) as u32);
        let new = Camera::new(wide, tall);
        match &mut *camera {
            Some((is, camera)) if is == key => camera.resize(wide, tall),
            it => *it = Some((key.to_owned(), new)),
        }
        see(&camera.as_ref().expect("it was just put there").1)
    }

    pub fn change<T>(&mut self, act: impl FnOnce(&mut Camera) -> T) -> Option<T> {
        Some(act(&mut self.camera.get_mut().as_mut()?.1))
    }
}

/// Whether a file is something to look at.
fn is_seen(file: &File) -> bool {
    file.kind == Kind::Picture || file.is_map()
}

impl App {
    /// The files that the program names which is seen, in the order it does. A game writes their
    /// paths from its own folder.
    pub fn named(&self) -> Ref<'_, [Named]> {
        let mut read = self.previewing.named.borrow_mut();
        let empty = (String::new(), 0, 0, Vec::new());
        if let Some((editor, project)) = self.text().zip(self.project.as_ref()) {
            let (revision, count) = (editor.edit.content_revision(), project.files.len());
            let is_same = |it: &Read| it.0 == editor.path && (it.1, it.2) == (revision, count);
            if !read.as_ref().is_some_and(is_same) {
                let paths: BTreeSet<&str> =
                    project.files.iter().filter(|it| is_seen(it)).map(|it| &*it.path).collect();
                let known = editor.known();
                let colors = known.colors.iter().filter(|it| it.1 == Syntax::String);
                let words = colors.filter_map(|(range, _)| {
                    let words = editor.text().get(range.clone())?.trim_matches(['"', '\'', '`']);
                    let words = words.trim_start_matches("./");
                    let line = known.line_of(range.start);
                    // Some games write only the name of a file, and add the folder to it.
                    let is_it = |it: &&&str| {
                        let rest = it.strip_suffix(words);
                        rest.is_some_and(|it| it.is_empty() || it.ends_with('/'))
                    };
                    let is_long = words.contains('.');
                    let path = paths.iter().filter(|_| is_long).find(is_it)?;
                    Some((line, (*path).to_owned()))
                });
                let found = if editor.is_ghost() { words.collect() } else { Vec::new() };
                *read = Some((editor.path.clone(), revision, count, found));
            }
        } else {
            *read = Some(empty);
        }
        drop(read);
        Ref::map(self.previewing.named.borrow(), |it| it.as_ref().map_or(&[][..], |it| &it.3))
    }

    /// The one of them that is to be seen: the one that somebody chose, that of the caret's line,
    /// or else the last one before it.
    fn named_here(&self) -> Option<String> {
        let editor = self.text()?;
        let line = editor.known().line_of(editor.edit.focus);
        if let Some((at, path)) = &self.previewing.chosen
            && *at == line
        {
            return Some(path.clone());
        }
        let all = self.named();
        let before = all.iter().rev().find(|it| it.0 <= line);
        before.or(all.first()).map(|it| it.1.clone())
    }

    /// Shows one that the program names.
    pub fn choose_named(&mut self, path: String) {
        let line = self.text().map_or(0, |it| it.known().line_of(it.edit.focus));
        self.previewing.chosen = Some((line, path));
    }

    /// Goes on with what the preview shows. Says whether it is to be drawn again.
    pub fn go_on_with_preview(&mut self, tx: &mut Tx) -> bool {
        self.follow_uses();
        let is_other = self.follow_listed(tx);
        self.art.is_previewed = self.is_in_sight(Panel::Preview);
        if !self.art.is_previewed {
            self.previewing.beside = None;
            return is_other;
        }
        if self.previewing.listed.is_some() {
            return is_other | self.play_listed(tx);
        }
        is_other | self.follow_headings(tx) | self.follow_named(tx)
    }

    /// The file that the arrows are at in the list, if that isn't the one that is open.
    pub fn listed_file(&self) -> Option<&File> {
        let choice = &self.explorer.choice;
        let at = choice.at.as_ref().filter(|it| choice.has_keys && !it.is_folder)?;
        let is_open = self.opened().is_some_and(|it| it.file.path == at.path);
        self.project.as_ref()?.files.iter().find(|it| !is_open && it.path == at.path)
    }

    /// Has the preview show the file that the arrows are at. A folder leaves what was there, and so
    /// does whoever looks closer at it with the pointer, which takes the keys from the list.
    fn follow_listed(&mut self, tx: &mut Tx) -> bool {
        let choice = &self.explorer.choice;
        let stays = match (&choice.at, &self.previewing.listed) {
            (Some(at), _) if at.is_folder && choice.has_keys => true,
            (Some(at), Some(listed)) if !choice.has_keys && self.previewing.is_pointed => {
                at.path == listed.file.path && Some(at) != self.seen_file().as_ref()
            }
            _ => false,
        };
        let file = self.listed_file().filter(|_| self.is_in_sight(Panel::Preview)).cloned();
        let Some(file) = file else {
            self.previewing.waits = None;
            let is_left = !(stays && self.is_in_sight(Panel::Preview));
            return is_left && self.previewing.listed.take().is_some();
        };
        if self.previewing.listed.as_ref().is_some_and(|it| it.file == file) {
            self.previewing.waits = None;
            return false;
        }
        if self.previewing.took > SLOW {
            let since = match &self.previewing.waits {
                Some((path, since)) if *path == file.path => since.elapsed(),
                _ => {
                    self.previewing.waits = Some((file.path.clone(), Instant::now()));
                    Duration::ZERO
                }
            };
            if since < REST {
                tx.wake_after(REST - since);
                return false;
            }
        }
        let Some(project) = &self.project else { return false };
        let begun = Instant::now();
        let mut opened = files::glance(project, &file);
        self.show_whole(&mut opened);
        self.previewing.took = begun.elapsed();
        self.previewing.waits = None;
        self.previewing.listed = Some(opened);
        true
    }

    /// All of a sprite is seen, and not the tile that is drawn in.
    fn show_whole(&self, opened: &mut Opened) {
        if let Content::Sprite(editor) = &mut opened.content {
            editor.sheet = None;
            editor.refresh(&self.art);
        }
    }

    fn play_listed(&mut self, tx: &mut Tx) -> bool {
        let Some(Content::Sprite(editor)) =
            self.previewing.listed.as_mut().map(|it| &mut it.content)
        else {
            return false;
        };
        let was = editor.preview.as_ref().map(|it| it.0.frame);
        let soon: Option<Duration> = editor.go_on(&self.art);
        soon.into_iter().for_each(|it| tx.wake_after(it));
        was != editor.preview.as_ref().map(|it| it.0.frame)
    }

    /// Looks for the files that name the one that is seen, once for each.
    fn follow_uses(&mut self) {
        let Some((opened, project)) = self.opened().zip(self.project.as_ref()) else { return };
        let path = &opened.file.path;
        let is_known = self.used.as_ref().is_some_and(|it| it.0 == *path);
        if !is_known && self.is_in_sight(Panel::Details) {
            let used = project.uses(&opened.file);
            self.used = Some((path.clone(), used));
        }
    }

    /// Has the page beside its source go to the heading that the caret is under.
    fn follow_headings(&mut self, tx: &mut Tx) -> bool {
        let here = self.text().filter(|it| it.has_page()).and_then(|it| {
            let before = |heading: &studio_core::Heading| heading.at <= it.edit.focus;
            headings(it.text()).into_iter().rfind(before)
        });
        let here = here.map(|it| it.at);
        if std::mem::replace(&mut self.previewing.heading, here) == here {
            return false;
        }
        if let Some(at) = here {
            let home = self.home(Panel::Preview);
            self.in_window(home, tx, move |tx| tx.scroll_key_to(heading_key(at), 12.0));
        }
        true
    }

    fn follow_named(&mut self, tx: &mut Tx) -> bool {
        let project = self.project.as_ref();
        let file = self
            .named_here()
            .and_then(|path| project?.files.iter().find(|it| it.path == path).cloned());
        let is_new = self.previewing.beside.as_ref().map(|it| &it.file) != file.as_ref();
        if is_new {
            let mut opened = file.zip(project).map(|(file, project)| files::open(project, &file));
            opened.iter_mut().for_each(|it| self.show_whole(it));
            self.previewing.beside = opened;
        }
        let Some(Content::Sprite(editor)) =
            self.previewing.beside.as_mut().map(|it| &mut it.content)
        else {
            return is_new;
        };
        let was = editor.preview.as_ref().map(|it| it.0.frame);
        let soon: Option<Duration> = editor.go_on(&self.art);
        soon.into_iter().for_each(|it| tx.wake_after(it));
        is_new || was != editor.preview.as_ref().map(|it| it.0.frame)
    }
}
