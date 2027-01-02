//! Looks for what is wrong in the programs, without running them. It is done in a thread of its
//! own, once somebody has stopped typing for a moment.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use rune::Tx;
use studio_core::Kind;
use studio_core::code::{self, Problem};
use studio_core::game_docs::{self, Written};

use studio_core::resources::Links;

use crate::app::App;
use crate::entities::{self, Found};
use crate::files::Content;
use crate::resources::{self, Maps};
use crate::text::TextEditor;

/// How long somebody has typed nothing.
const PAUSE: Duration = Duration::from_millis(350);

/// What was found in the programs of a game.
struct Answer {
    /// Those that were open, as they were then.
    texts: BTreeMap<String, String>,
    /// What is wrong in which.
    problems: BTreeMap<String, Vec<Problem>>,
    /// The pages about them.
    pages: Vec<Written>,
    /// The classes that can stand on a map.
    entities: Found,
    /// What uses what, and what the maps have.
    resources: (Links, Maps),
}

#[derive(Default)]
pub struct Checking {
    due: Option<Instant>,
    running: Option<Receiver<Answer>>,
}

impl App {
    /// The text that is seen and can be written in.
    pub fn text(&self) -> Option<&TextEditor> {
        let shown = self.tabs.shown().filter(|it| !it.is_page())?;
        match &shown.opened.content {
            Content::Text(editor) => Some(&**editor),
            _ => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut TextEditor> {
        let shown = self.tabs.shown_mut().filter(|it| !it.is_page())?;
        match &mut shown.opened.content {
            Content::Text(editor) => Some(&mut **editor),
            _ => None,
        }
    }

    /// What follows from a change to the text that is seen.
    pub fn has_typed(&mut self) {
        let Some(shown) = self.tabs.shown_mut() else { return };
        // What somebody works on doesn't make way for the next file.
        shown.is_kept = true;
        shown.line = None;
        self.check_after(PAUSE);
        self.suggest_after_typing();
    }

    /// Has what was asked for be seen.
    pub fn follow_spot(&mut self, tx: &mut Tx) {
        let Some(key) = self.tabs.shown().map(|it| it.key()) else { return };
        if self.text().is_some_and(|it| it.spot.is_some()) {
            self.in_main(tx, move |tx| {
                tx.scroll_center_unless_visible_in_instant(key, crate::view::code::SPOT);
            });
        }
    }

    /// Has every text indented as the settings say, unless it says so itself.
    pub fn indent_all(&mut self) {
        for shown in self.tabs.every_mut() {
            if let Content::Text(editor) = &mut shown.opened.content {
                editor.indent_like(&self.settings.code);
            }
        }
    }

    /// Puts the program that is seen in Ghost's style.
    pub fn format(&mut self) {
        let is_done = self.text_mut().is_none_or(TextEditor::format);
        self.art.note = (!is_done).then(|| "Can't format a file with syntax errors.".to_owned());
    }

    /// Has the programs looked at soon.
    pub fn check_soon(&mut self) {
        self.check_after(Duration::ZERO);
    }

    fn check_after(&mut self, pause: Duration) {
        self.checking.due = Some(Instant::now() + pause);
        self.search_after(pause);
    }

    /// Goes on with looking for problems. Answers whether some were found, or are gone.
    pub fn follow_checking(&mut self, tx: &mut Tx) -> bool {
        let mut is_new = false;
        if let Some(running) = &self.checking.running {
            match running.try_recv() {
                Ok(Answer { texts, problems, pages, entities, resources }) => {
                    self.checking.running = None;
                    is_new = self.take_problems(&texts, problems)
                        | self.take_game_docs(pages)
                        | self.take_entities(entities)
                        | self.resources.take(resources);
                }
                Err(TryRecvError::Empty) => return false,
                // The thread has ended without an answer, and there is none.
                Err(TryRecvError::Disconnected) => self.checking.running = None,
            }
        }
        let Some(due) = self.checking.due else { return is_new };
        let left = due.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.checking.due = None;
            self.check();
        } else {
            tx.wake_after(left);
        }
        is_new
    }

    fn check(&mut self) {
        let Some(project) = &self.project else { return };
        let code = project.files.iter().filter(|it| it.kind == Kind::Code);
        let files: Vec<String> = code.map(|it| it.path.clone()).collect();
        let texts = self.programs();
        if files.is_empty() {
            return;
        }
        let (folder, waker) = (project.folder.clone(), self.waker());
        let stamps = self.entities.stamps();
        let maps = project.files.iter().filter(|it| it.is_map() && it.path.starts_with("scenes/"));
        let maps: Vec<String> = maps.map(|it| it.path.clone()).collect();
        let known = self.resources.maps();
        let (tell, running) = channel();
        self.checking.running = Some(running);
        thread::spawn(move || {
            let problems = code::check(&folder, &files, &texts, lumen::modules::describe);
            let mut all = texts.clone();
            for path in files {
                if !all.contains_key(&path)
                    && let Some(text) = code::text_in(&folder.join(&path))
                {
                    all.insert(path, text);
                }
            }
            let pages = game_docs::pages(&all);
            let entities = entities::find(&folder, &all, &stamps);
            let resources = resources::find(&folder, &all, entities.all(), &maps, &known);
            // Nobody waits for it when the window is closed.
            _ = tell.send(Answer { texts, problems, pages, entities, resources });
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    fn take_problems(
        &mut self,
        texts: &BTreeMap<String, String>,
        mut found: BTreeMap<String, Vec<Problem>>,
    ) -> bool {
        let mut is_new = self.problems != found;
        self.problems.clone_from(&found);
        for (path, text) in texts {
            let Some(shown) = self.tabs.find_mut(path) else { continue };
            if let Content::Text(editor) = &mut shown.opened.content {
                is_new |= editor.set_problems(text, found.remove(path).unwrap_or_default());
            }
        }
        is_new
    }
}
