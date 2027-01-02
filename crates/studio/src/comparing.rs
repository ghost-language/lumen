//! Which files were changed since the last commit. Git is asked in a thread of its own, whenever
//! the folder is read.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use studio_core::resources::group_of;
use studio_core::{Changed, Changes, changes};

use crate::app::App;

#[derive(Default)]
pub struct Comparing {
    all: Changes,
    running: Option<Receiver<Changes>>,
    /// Whether the folder was read again while Git still answered.
    is_due: bool,
    /// Whether it is made up, for a picture of the window.
    is_sample: bool,
}

impl Comparing {
    /// What was done to a file.
    pub fn of(&self, path: &str) -> Option<Changed> {
        self.all.get(path).copied()
    }

    /// Whether something in a folder was changed, and what matters most of that.
    pub fn within(&self, folder: &str) -> Option<Changed> {
        let from = format!("{folder}/");
        let inside = self.all.range(from.clone()..).take_while(|it| it.0.starts_with(&from));
        inside.map(|it| *it.1).max()
    }

    /// Whether something was changed that is in none of the folders of a game, and isn't the file
    /// that it begins with, which has a row of its own.
    pub fn elsewhere(&self) -> Option<Changed> {
        let all = self.all.iter().filter(|it| group_of(it.0).is_none() && it.0 != "main.gs");
        all.map(|it| *it.1).max()
    }

    /// Makes some up, for a picture of the window.
    pub fn sample(&mut self, all: Changes) {
        *self = Comparing { all, is_sample: true, ..Comparing::default() };
    }
}

impl App {
    /// Forgets what was changed in the last game.
    pub fn compare_anew(&mut self) {
        self.comparing = Comparing::default();
        self.compare();
    }

    /// Asks what was changed since the last commit.
    pub fn compare(&mut self) {
        let Some(project) = self.project.as_ref().filter(|_| !self.comparing.is_sample) else {
            return;
        };
        if self.comparing.running.is_some() {
            self.comparing.is_due = true;
            return;
        }
        let (folder, waker) = (project.folder.clone(), self.waker());
        let (tell, running) = channel();
        self.comparing.running = Some(running);
        thread::spawn(move || {
            // Nobody waits for it when the window is closed.
            _ = tell.send(changes(&folder));
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Takes what Git said. Answers whether that is something new.
    pub fn follow_comparing(&mut self) -> bool {
        let Some(running) = &self.comparing.running else { return false };
        let all = match running.try_recv() {
            Ok(all) => all,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Changes::new(),
        };
        self.comparing.running = None;
        if std::mem::take(&mut self.comparing.is_due) {
            self.compare();
        }
        let is_new = all != self.comparing.all;
        self.comparing.all = all;
        is_new
    }
}
