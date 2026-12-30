//! Something that is worked on as a whole, such as a song, and every step that was done to it.

use std::sync::Arc;

/// How many steps can be undone.
const MOST: usize = 400;

/// A song or the settings of particles, with what they were before.
pub struct Document<T> {
    now: Arc<T>,
    saved: Arc<T>,
    back: Vec<(String, Arc<T>)>,
    forth: Vec<(String, Arc<T>)>,
    /// What is being pulled, which is one step however long it takes.
    held: Option<String>,
    revision: u64,
    is_changed: bool,
}

impl<T: Clone + PartialEq> Document<T> {
    pub fn new(now: T) -> Document<T> {
        let now = Arc::new(now);
        Document {
            saved: Arc::clone(&now),
            now,
            back: Vec::new(),
            forth: Vec::new(),
            held: None,
            revision: 0,
            is_changed: false,
        }
    }

    pub fn now(&self) -> &T {
        &self.now
    }

    /// The same, for what plays it.
    pub fn shared(&self) -> Arc<T> {
        Arc::clone(&self.now)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_changed(&self) -> bool {
        self.is_changed
    }

    pub fn is_busy(&self) -> bool {
        self.held.is_some()
    }

    /// Does something to it, as one step. Says whether anything is another way now.
    pub fn edit(&mut self, name: &str, change: impl FnOnce(&mut T)) -> bool {
        self.settle();
        self.change(name, change, false)
    }

    /// The same for something that is pulled: everything until it is let go is one step.
    pub fn pull(&mut self, name: &str, change: impl FnOnce(&mut T)) -> bool {
        let is_same = self.held.as_deref() == Some(name);
        let is_changed = self.change(name, change, is_same);
        if is_changed && !is_same {
            self.held = Some(name.to_owned());
        }
        is_changed
    }

    /// What was pulled was let go.
    pub fn settle(&mut self) {
        self.held = None;
    }

    fn change(&mut self, name: &str, change: impl FnOnce(&mut T), is_same: bool) -> bool {
        let mut new = T::clone(&self.now);
        change(&mut new);
        if new == *self.now {
            return false;
        }
        let before = std::mem::replace(&mut self.now, Arc::new(new));
        if !is_same {
            self.back.push((name.to_owned(), before));
            if self.back.len() > MOST {
                self.back.remove(0);
            }
        }
        self.forth.clear();
        self.touch();
        true
    }

    fn touch(&mut self) {
        self.revision += 1;
        self.is_changed = self.now != self.saved;
    }

    pub fn can_undo(&self) -> Option<&str> {
        self.back.last().map(|it| &*it.0)
    }

    pub fn can_redo(&self) -> Option<&str> {
        self.forth.last().map(|it| &*it.0)
    }

    /// Goes a step back, or forth again.
    pub fn go(&mut self, is_back: bool) {
        self.settle();
        let (from, to) = if is_back {
            (&mut self.back, &mut self.forth)
        } else {
            (&mut self.forth, &mut self.back)
        };
        let Some((name, new)) = from.pop() else { return };
        to.push((name, std::mem::replace(&mut self.now, new)));
        self.touch();
    }

    /// What it is now is what its file has.
    pub fn set_saved(&mut self) {
        self.saved = Arc::clone(&self.now);
        self.is_changed = false;
    }

    /// It is another one, and its file doesn't have it.
    pub fn take(&mut self, new: T) {
        self.edit("Restore Unsaved Changes", |it| *it = new);
        self.is_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen::synth::Song;

    #[test]
    fn a_pull_is_one_step() {
        let mut document = Document::new(Song::default());
        for tempo in [90.0, 95.0, 99.0] {
            assert!(document.pull("Tempo", |song| song.tempo = tempo));
        }
        document.settle();
        assert!(document.edit("Volume", |song| song.volume = -3.0));
        assert!(!document.edit("Volume", |song| song.volume = -3.0), "nothing was changed");
        document.go(true);
        assert_eq!((document.now().tempo, document.now().volume), (99.0, 0.0));
        document.go(true);
        assert_eq!(document.now().tempo, Song::default().tempo);
        assert!(!document.is_changed() && document.can_undo().is_none());
        document.go(false);
        assert_eq!((document.now().tempo, document.can_redo()), (99.0, Some("Volume")));
        assert!(document.is_changed());
        document.set_saved();
        assert!(!document.is_changed());
    }
}
