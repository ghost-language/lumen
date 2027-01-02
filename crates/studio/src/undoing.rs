//! Undoes what was done to the files of the game: what was moved goes back, what was thrown away is
//! there again, and what was made is thrown away.
//!
//! A `Step` says what there is to do, not what was done, and doing it makes the step that is its
//! opposite. So to undo and to do again are the same, from one pile to the other.
//!
//! No system says where in its trash something is, and a Mac lets no app look. So what is thrown away
//! is kept here as well, until the app ends or another game is opened.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use rune::{KeyEvent, Tx};
use studio_core::{Move, Moves, keep};

use crate::app::App;
use crate::explorer::Spot;
use crate::files::Content;

/// How many steps there are to go back.
const MOST: usize = 50;
/// How long something is left that an app kept which didn't end by itself.
const LEFT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Something that was thrown away, and where it is kept.
#[derive(Clone, Debug)]
pub struct Kept {
    spot: Spot,
    place: PathBuf,
}

#[derive(Clone, Debug)]
enum What {
    Move(Vec<Move>),
    /// What moves at once, and is all done or nothing of it.
    Together(Moves),
    PutBack(Vec<Kept>),
    ThrowAway(Vec<Spot>),
}

/// What there is to do, and what that is called which it undoes.
#[derive(Clone, Debug)]
pub struct Step {
    what: What,
    name: &'static str,
}

/// Where the opposite of a step goes once it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Somebody did it, so there is nothing left to do again.
    New,
    Undo,
    Redo,
}

#[derive(Default)]
pub struct Steps {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Whether the system is still throwing something away.
    pub is_busy: bool,
    /// Where things are kept, once there are any, and how many there were.
    folder: Option<PathBuf>,
    count: usize,
    /// How often each file that is open was changed when the last step was made.
    was: HashMap<String, u64>,
}

impl Steps {
    fn pile(&self, is_back: bool) -> &Vec<Step> {
        if is_back { &self.undo } else { &self.redo }
    }

    /// What *Undo* or *Redo* is called now, if there is something to do.
    pub fn title(&self, is_back: bool) -> Option<String> {
        let step = self.pile(is_back).last().filter(|_| !self.is_busy)?;
        Some(format!("{} {}", if is_back { "Undo" } else { "Redo" }, step.name))
    }

    fn put(&mut self, step: Step, way: Way) {
        if way == Way::New {
            self.redo.drain(..).for_each(forget);
        }
        let pile = if way == Way::Undo { &mut self.redo } else { &mut self.undo };
        pile.push(step);
        if pile.len() > MOST {
            forget(pile.remove(0));
        }
    }
}

impl Drop for Steps {
    fn drop(&mut self) {
        if let Some(folder) = &self.folder {
            // Nobody can be told any more, and the next time clears it away as well.
            _ = fs::remove_dir_all(folder);
        }
    }
}

/// Lets go of what was only kept for a step.
fn forget(step: Step) {
    if let What::PutBack(all) = step.what {
        all.iter().for_each(|it| drop_kept(&it.place));
    }
}

fn drop_kept(place: &PathBuf) {
    _ = if place.is_dir() { fs::remove_dir_all(place) } else { fs::remove_file(place) };
}

impl App {
    /// Remembers that files were moved.
    pub fn note_moved(&mut self, moves: Vec<Move>, name: &'static str) {
        let back = |it: Move| Move { from: it.to, to: it.from };
        let moves: Vec<Move> = moves.into_iter().rev().map(back).collect();
        if !moves.is_empty() {
            self.note(Step { what: What::Move(moves), name }, Way::New);
        }
    }

    /// Remembers what was moved at once.
    pub fn note_moved_together(&mut self, moves: &Moves, name: &'static str) {
        self.note(Step { what: What::Together(moves.back()), name }, Way::New);
    }

    /// Remembers that files were made, by their paths.
    pub fn note_made(&mut self, paths: &[String], name: &'static str) {
        let Some(folder) = self.project.as_ref().map(|it| &it.folder) else { return };
        let spots: Vec<Spot> = paths.iter().map(|it| Spot::at(folder, it)).collect();
        if !spots.is_empty() {
            self.note(Step { what: What::ThrowAway(spots), name }, Way::New);
        }
    }

    /// Remembers that files were thrown away, of which these are kept.
    pub fn note_gone(&mut self, kept: Vec<Kept>, name: &'static str, way: Way) {
        self.explorer.steps.is_busy = false;
        let has = |it: &Kept| self.project.as_ref().is_some_and(|game| game.has(&it.spot.path));
        let (there, gone): (Vec<Kept>, Vec<Kept>) = kept.into_iter().partition(has);
        there.iter().for_each(|it| drop_kept(&it.place));
        if !gone.is_empty() {
            self.note(Step { what: What::PutBack(gone), name }, way);
        }
    }

    /// Forgets it all, where something was done that can't be undone.
    pub fn forget_steps(&mut self) {
        self.explorer.steps = Default::default();
    }

    fn note(&mut self, step: Step, way: Way) {
        self.explorer.steps.put(step, way);
        self.explorer.steps.was = self.revisions();
    }

    /// How often each file that is open was changed, but for texts: those have the keys themselves.
    fn revisions(&self) -> HashMap<String, u64> {
        let of = |it: &crate::tabs::Shown| {
            let is_text = matches!(it.opened.content, Content::Text(_));
            let work = it.opened.content.work().filter(|_| !is_text)?;
            Some((it.path().to_owned(), work.revision()))
        };
        self.tabs.every().filter_map(of).collect()
    }

    /// Whether what is seen was changed after anything was done to the files. Then that is undone
    /// first, though the list has the keys.
    fn is_page_newer(&self) -> bool {
        let Some(path) = self.opened().map(|it| it.file.path.clone()) else { return false };
        let Some(now) = self.revisions().get(&path).copied() else { return false };
        match self.explorer.steps.was.get(&path) {
            Some(was) => *was != now,
            None => self.is_changed(),
        }
    }

    /// Undoes or does again what was done to files, if a key in their list says so.
    pub fn step_files_on(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let is = |keys: &str| rune::Chord::parse(keys).is_ok_and(|it| it.matches_tx(key, tx));
        let is_back = is("mod+z");
        let is_again = is("mod+shift+z") || !cfg!(target_os = "macos") && is("mod+y");
        if !is_back && !is_again || self.is_page_newer() {
            return false;
        }
        self.step_files(is_back, tx)
    }

    /// Undoes the last thing that was done to files, or does it again. Answers whether there was one.
    pub fn step_files(&mut self, is_back: bool, tx: &mut Tx) -> bool {
        let steps = &mut self.explorer.steps;
        if steps.is_busy {
            return true;
        }
        let pile = if is_back { &mut steps.undo } else { &mut steps.redo };
        let Some(Step { what, name }) = pile.pop() else { return false };
        let way = if is_back { Way::Undo } else { Way::Redo };
        let other = if is_back { Way::Redo } else { Way::Undo };
        self.problem = None;
        match what {
            What::ThrowAway(spots) => {
                let has = |it: &Spot| self.project.as_ref().is_some_and(|game| game.has(&it.path));
                let (there, gone): (Vec<Spot>, Vec<Spot>) = spots.into_iter().partition(has);
                if there.is_empty() {
                    let name = gone.first().map_or("", Spot::name);
                    self.problem = Some(format!("`{name}` no longer exists"));
                } else if !self.throw_away(&there, name, way, tx) {
                    self.note(Step { what: What::ThrowAway(there), name }, other);
                }
            }
            What::Move(moves) => {
                let (done, left) = self.each(moves, |app, it| app.put_elsewhere(it.clone()));
                self.choose_all(&done.iter().map(|it| it.to.clone()).collect::<Vec<_>>());
                let back = |it: Move| Move { from: it.to, to: it.from };
                let done: Vec<Move> = done.into_iter().rev().map(back).collect();
                self.note_parts(What::Move(done), What::Move(left), name, [way, other]);
            }
            What::Together(moves) => match self.put_all_elsewhere(&moves) {
                Ok(()) => self.note(Step { what: What::Together(moves.back()), name }, way),
                Err(why) => {
                    self.problem = Some(why);
                    self.note(Step { what: What::Together(moves), name }, other);
                }
            },
            What::PutBack(kept) => {
                let (done, left) = self.each(kept, |app, it| {
                    let game = app.project.as_ref().ok_or("no game is open")?;
                    game.put_back(&it.place, &it.spot.path)
                });
                let problem = self.problem.take();
                self.catch_up();
                self.problem = problem.or(self.problem.take());
                let spots: Vec<Spot> = done.into_iter().map(|it| it.spot).collect();
                spots.iter().for_each(|it| self.show_in_tree(&it.path));
                self.choose_all(&spots.iter().map(|it| it.path.clone()).collect::<Vec<_>>());
                self.note_parts(What::ThrowAway(spots), What::PutBack(left), name, [way, other]);
            }
        }
        self.go_to_files(tx);
        true
    }

    /// Does something with each until one fails, and says why. Answers those that are done, and those
    /// that are left.
    fn each<T>(
        &mut self,
        all: Vec<T>,
        act: impl Fn(&mut App, &T) -> Result<(), String>,
    ) -> (Vec<T>, Vec<T>) {
        let mut done = Vec::new();
        let mut left = all.into_iter();
        while let Some(it) = left.next() {
            match act(self, &it) {
                Ok(()) => done.push(it),
                Err(why) => {
                    self.problem = Some(why);
                    return (done, std::iter::once(it).chain(left).collect());
                }
            }
        }
        (done, Vec::new())
    }

    /// What is done goes to the other pile. What is left stays in its own, unless it isn't there any
    /// more and never can be done.
    fn note_parts(&mut self, done: What, left: What, name: &'static str, ways: [Way; 2]) {
        let has = |path: &str| self.project.as_ref().is_some_and(|game| game.has(path));
        let left = match left {
            What::Move(mut all) => {
                all.retain(|it| has(&it.from));
                What::Move(all)
            }
            What::PutBack(mut all) => {
                all.retain(|it| it.place.symlink_metadata().is_ok());
                What::PutBack(all)
            }
            it => it,
        };
        for (what, way) in [(left, ways[1]), (done, ways[0])] {
            let is_empty = match &what {
                What::Move(all) => all.is_empty(),
                What::Together(all) => all.all().is_empty(),
                What::PutBack(all) => all.is_empty(),
                What::ThrowAway(all) => all.is_empty(),
            };
            if !is_empty {
                self.note(Step { what, name }, way);
            }
        }
    }

    /// Keeps files that are to be thrown away, so that this can be undone.
    pub fn keep_for_later(&mut self, spots: &[Spot]) -> Result<Vec<Kept>, String> {
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else {
            return Err("no game is open".to_owned());
        };
        let folder = self.kept_folder()?;
        let mut all = Vec::new();
        for spot in spots {
            let steps = &mut self.explorer.steps;
            steps.count += 1;
            let place = folder.join(steps.count.to_string());
            all.push(Kept { spot: spot.clone(), place: place.clone() });
            if let Err(why) = keep(&game.join(&spot.path), &place) {
                all.iter().for_each(|it| drop_kept(&it.place));
                return Err(format!("can't keep `{}`: {why}", spot.path));
            }
        }
        Ok(all)
    }

    /// The folder of this window, beside the settings. The first time, what others left is cleared.
    fn kept_folder(&mut self) -> Result<PathBuf, String> {
        if let Some(folder) = &self.explorer.steps.folder {
            return Ok(folder.clone());
        }
        let own = self.settings_file.as_ref().and_then(|it| it.parent());
        let all = own.map_or_else(|| std::env::temp_dir().join("lumen-studio"), PathBuf::from);
        let all = all.join("undone");
        for old in fs::read_dir(&all).into_iter().flatten().flatten() {
            let when = old.metadata().and_then(|it| it.modified()).ok();
            if when.and_then(|it| it.elapsed().ok()).is_some_and(|it| it > LEFT) {
                _ = fs::remove_dir_all(old.path());
            }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let name = format!("{}-{}", std::process::id(), now.unwrap_or_default().as_nanos());
        let folder = all.join(name);
        fs::create_dir_all(&folder)
            .map_err(|why| format!("can't create `{}`: {why}", folder.display()))?;
        self.explorer.steps.folder = Some(folder.clone());
        Ok(folder)
    }
}
