//! Finding something in every file of the game, and writing something else in its place. It is
//! looked for in a thread of its own, once somebody has stopped typing for a moment.

use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use rune::{TextEdit, Tx};
use studio_core::code::{self, Looked, Search};
use studio_core::{Panel, write_file};

use crate::app::App;
use crate::files::Content;

/// How long somebody has typed nothing.
const PAUSE: Duration = Duration::from_millis(120);
/// Nobody reads more of them.
const MOST: usize = 2_000;
/// The key of the field with the words.
pub const WORDS: &str = "search-words";

/// What is looked for in the whole game.
#[derive(Default)]
pub struct Searching {
    /// Whether its panel is there.
    pub is_open: bool,
    pub is_replacing: bool,
    pub words: TextEdit,
    pub with: TextEdit,
    pub search: Search,
    /// The folder that it is looked for in, instead of the whole game.
    pub folder: Option<String>,
    pub looked: Looked,
    /// The name whose uses are listed, instead of what was typed.
    pub uses: Option<String>,
    /// Why nothing can be found with a pattern.
    pub why: Option<String>,
    /// The files whose finds aren't listed.
    pub closed: HashSet<String>,
    /// The one that was gone to last: its file and its number in that, both in `looked`.
    pub at: Option<(usize, usize)>,
    /// What was replaced last, which can be taken back.
    pub done: Option<Done>,
    due: Option<Instant>,
    running: Option<Receiver<(Search, Option<String>, Looked)>>,
}

/// Something that was written into files.
pub struct Done {
    pub count: usize,
    pub files: Vec<Written>,
}

/// A file with what it said before, and what it says since.
pub struct Written {
    pub path: String,
    pub before: String,
    pub after: String,
}

/// Some that were written, for a picture of the window.
pub fn sample() -> Vec<Written> {
    let it =
        |path: &str| Written { path: path.to_owned(), before: String::new(), after: String::new() };
    ["main.gs", "npc.gs", "player.gs"].map(it).into()
}

/// What is in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A file, by its number.
    File(usize),
    /// Something in a file, by its number there.
    Match(usize, usize),
}

impl Searching {
    /// The rows of the list, without what is in closed files.
    pub fn rows(&self) -> Vec<Row> {
        let of_file = |(at, (path, all)): (usize, &(String, Vec<code::Match>))| {
            let count = if self.closed.contains(path) { 0 } else { all.len() };
            std::iter::once(Row::File(at)).chain((0..count).map(move |it| Row::Match(at, it)))
        };
        self.looked.files.iter().enumerate().flat_map(of_file).collect()
    }

    /// Whether it is still being looked for.
    pub fn is_busy(&self) -> bool {
        self.running.is_some() || self.due.is_some()
    }
}

impl App {
    /// Opens the panel, with what is selected in it.
    pub fn begin_searching(&mut self, is_replacing: bool, tx: &mut Tx) {
        let chosen = self.text().map(|it| {
            let (from, to) = it.edit.range();
            it.text()[from..to].to_owned()
        });
        self.end_uses();
        let it = &mut self.searching;
        it.is_open = true;
        it.is_replacing |= is_replacing;
        if let Some(chosen) = chosen.filter(|it| !it.is_empty() && !it.contains('\n')) {
            it.words.replace_text(chosen);
            self.search_typed();
        }
        let words = &mut self.searching.words;
        words.set_selection(0, words.text.len());
        self.reveal(Panel::Search);
        self.keep_settings();
        let home = self.home(Panel::Search);
        if let Some(home) = home {
            tx.focus_window(home.key());
        }
        self.in_window(home, tx, |tx| tx.focus_when_shown(WORDS, false));
    }

    /// Opens the panel to look for something in a folder only. The game's own has no path, and is all
    /// of it.
    pub fn search_in(&mut self, folder: &str, tx: &mut Tx) {
        self.begin_searching(false, tx);
        self.search_only(Some(folder.to_owned()).filter(|it| !it.is_empty()));
    }

    /// Looks for the same in a folder, or in the whole game.
    pub fn search_only(&mut self, folder: Option<String>) {
        self.searching.folder = folder;
        self.change_searching(|_| {});
    }

    /// Closes the panel. What was typed is there again the next time.
    pub fn end_searching(&mut self, tx: &mut Tx) {
        self.end_uses();
        self.searching.is_open = false;
        self.write_here(tx);
    }

    /// Lists every use of a name instead of what was typed.
    pub fn show_uses(&mut self, name: &str, looked: Looked) {
        let it = &mut self.searching;
        (it.is_open, it.uses, it.looked) = (true, Some(name.to_owned()), looked);
        (it.at, it.done, it.running, it.due) = (None, None, None, None);
        it.closed.clear();
        self.reveal(Panel::Search);
        self.keep_settings();
    }

    /// Goes back from the uses of a name to what was typed.
    pub fn end_uses(&mut self) {
        if self.searching.uses.take().is_some() {
            self.searching.looked = Looked::default();
            self.searching.at = None;
            self.search_after(Duration::ZERO);
        }
    }

    /// Takes what was typed.
    pub fn search_typed(&mut self) {
        let words = self.searching.words.text.clone();
        self.change_searching(|it| it.words = words);
    }

    /// Changes how it is looked for.
    pub fn change_searching(&mut self, change: impl FnOnce(&mut Search)) {
        let it = &mut self.searching;
        change(&mut it.search);
        it.closed.clear();
        it.done = None;
        self.search_after(PAUSE);
    }

    /// Has it looked for again, as the texts are others now.
    pub fn search_after(&mut self, pause: Duration) {
        self.searching.due = Some(Instant::now() + pause);
    }

    /// Goes on with looking. Answers whether something else is found.
    pub fn follow_searching(&mut self, tx: &mut Tx) -> bool {
        let mut is_new = false;
        if let Some(running) = &self.searching.running {
            match running.try_recv() {
                Ok((search, folder, looked)) => {
                    let it = &mut self.searching;
                    it.running = None;
                    is_new = true;
                    // While it was looked for, somebody may have typed on.
                    if search == it.search && folder == it.folder {
                        if looked != it.looked {
                            it.at = None;
                        }
                        it.looked = looked;
                    }
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => self.searching.running = None,
            }
        }
        let Some(due) = self.searching.due else { return is_new };
        if !self.searching.is_open {
            // It is still due once the panel is there.
            return is_new;
        }
        let left = due.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.searching.due = None;
            self.search_now();
            return true;
        }
        tx.wake_after(left);
        is_new
    }

    fn search_now(&mut self) {
        if self.searching.uses.is_some() {
            return;
        }
        let Some(project) = &self.project else { return };
        let it = &mut self.searching;
        // A folder that is gone would never have anything in it again.
        it.folder.take_if(|it| !project.has(it));
        let finder = it.search.finder();
        it.why = finder.as_ref().err().cloned();
        let Ok(Some(finder)) = finder else {
            it.looked = Looked::default();
            it.at = None;
            return;
        };
        let files = project.files.iter().filter(|it| code::is_written(it));
        let only = it.folder.clone();
        let is_meant = |path: &str| {
            let own = only.as_ref().map(|it| path.strip_prefix(it.as_str()));
            own.is_none_or(|it| it.is_some_and(|it| it.starts_with('/')))
        };
        let files = files.map(|it| it.path.clone()).filter(|it| is_meant(it));
        let paths: Vec<String> = files.collect();
        let (folder, search) = (project.folder.clone(), it.search.clone());
        let (texts, waker) = (self.open_texts(), self.waker());
        let (tell, running) = channel();
        self.searching.running = Some(running);
        thread::spawn(move || {
            let looked = code::look_through(&folder, &paths, &texts, &finder, MOST);
            // Nobody waits for it when the window is closed.
            _ = tell.send((search, only, looked));
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Looks for it now and waits for that, for a picture of the window.
    pub fn search_here(&mut self) {
        self.searching.due = None;
        self.search_now();
        if let Some(Ok((.., looked))) = self.searching.running.take().map(|it| it.recv()) {
            self.searching.looked = looked;
        }
    }

    /// The texts that are open, as they are now.
    fn open_texts(&self) -> BTreeMap<String, String> {
        let texts = self.tabs.every().filter_map(|shown| match &shown.opened.content {
            Content::Text(editor) => Some((shown.path().to_owned(), editor.text().to_owned())),
            _ => None,
        });
        texts.collect()
    }

    /// Goes to something that was found.
    pub fn go_to_match(&mut self, file: usize, number: usize, tx: &mut Tx) {
        let Some((path, all)) = self.searching.looked.files.get(file) else { return };
        let Some(range) = all.get(number).map(|it| it.range.clone()) else { return };
        let path = path.clone();
        self.searching.at = Some((file, number));
        self.go_and_remember(&path, range, tx);
        if self.searching.uses.is_some() {
            return;
        }
        // Lines can end in another way on the disk than in the editor, and somebody may have
        // typed since. The number stays right for longer than the place.
        let Ok(Some(finder)) = self.searching.search.finder() else { return };
        let Some(editor) = self.text_mut().filter(|it| it.path == path) else { return };
        if let Some(range) = finder.all(editor.text(), None).get(number).cloned() {
            editor.go_to(range);
            self.follow_spot(tx);
        }
    }

    /// Goes to the next one, or the one before. After the last comes the first.
    pub fn step_match(&mut self, is_forward: bool, tx: &mut Tx) {
        let files = self.searching.looked.files.iter().enumerate();
        let all: Vec<(usize, usize)> =
            files.flat_map(|(at, it)| (0..it.1.len()).map(move |number| (at, number))).collect();
        if all.is_empty() {
            return;
        }
        let now = self.searching.at.and_then(|now| all.iter().position(|it| *it == now));
        let next = match (now, is_forward) {
            (Some(at), true) => (at + 1) % all.len(),
            (Some(at), false) => (at + all.len() - 1) % all.len(),
            (None, true) => 0,
            (None, false) => all.len() - 1,
        };
        self.go_to_match(all[next].0, all[next].1, tx);
    }

    /// Whether something can be written in the place of what was found.
    pub fn can_replace_matches(&self) -> bool {
        self.searching.uses.is_none()
            && !self.searching.is_busy()
            && !self.searching.looked.files.is_empty()
    }

    /// Writes what is typed in the place of all that was found, of what is in one file, or of a
    /// single one.
    pub fn replace_matches(&mut self, only: Option<Row>) {
        if !self.can_replace_matches() {
            return;
        }
        let it = &self.searching;
        let Ok(Some(finder)) = it.search.finder() else { return };
        let with = it.with.text.clone();
        let (file, number) = match only {
            None => (None, None),
            Some(Row::File(file)) => (Some(file), None),
            Some(Row::Match(file, number)) => (Some(file), Some(number)),
        };
        let files = it.looked.files.iter().enumerate();
        let paths: Vec<String> = files
            .filter(|(at, _)| file.is_none_or(|it| it == *at))
            .map(|(_, it)| it.0.clone())
            .collect();
        let mut done = Done { count: 0, files: Vec::new() };
        let mut why = None;
        for path in paths {
            let Some(before) = self.text_of(&path) else { continue };
            let made = code::replaced(&before, &finder, &with, number);
            let Some((after, count)) = made.filter(|it| it.0 != before) else { continue };
            match self.write_text(&path, &after) {
                Ok(()) => {
                    done.count += count;
                    done.files.push(Written { path, before, after });
                }
                Err(it) => why = why.or(Some(it)),
            }
        }
        self.after_writing(why);
        self.searching.done = Some(done).filter(|it| it.count > 0);
    }

    /// Has the files say again what they did before the last time. One that says something else by
    /// now stays as it is.
    pub fn take_replaced_back(&mut self) {
        let Some(done) = self.searching.done.take() else { return };
        let mut why = None;
        for Written { path, before, after } in done.files {
            let written = if self.text_of(&path).as_ref() == Some(&after) {
                self.write_text(&path, &before)
            } else {
                Err(format!("`{path}` has changed since the search, so it was skipped"))
            };
            why = why.or(written.err());
        }
        self.after_writing(why);
    }

    pub fn after_writing(&mut self, why: Option<String>) {
        self.catch_up();
        self.check_soon();
        if why.is_some() {
            self.problem = why;
        }
    }

    /// What a file says: in the editor, if it is open there.
    pub fn text_of(&mut self, path: &str) -> Option<String> {
        if let Some(shown) = self.tabs.find_mut(path) {
            return match &shown.opened.content {
                Content::Text(editor) => Some(editor.text().to_owned()),
                _ => None,
            };
        }
        code::text_in(&self.project.as_ref()?.folder.join(path))
    }

    /// Has a file say something else. One that is open and has changes keeps them unsaved, and
    /// every other one is written.
    pub fn write_text(&mut self, path: &str, text: &str) -> Result<(), String> {
        let Some(place) = self.project.as_ref().map(|it| it.folder.join(path)) else {
            return Ok(());
        };
        let put = |text: &str| {
            let written = write_file(&place, text.as_bytes());
            written.map_err(|why| format!("can't write `{path}`: {why}"))
        };
        let Some(shown) = self.tabs.find_mut(path) else { return put(text) };
        let is_changed = shown.is_changed();
        shown.is_kept = true;
        if let Content::Text(editor) = &mut shown.opened.content {
            editor.set_text(text);
            if !is_changed {
                put(&editor.whole())?;
                editor.set_saved();
            }
        }
        Ok(())
    }
}
