//! Puts a game that has folders of its own into those of Lumen. `studio_core::organize` says what goes
//! where, and somebody sees that before anything moves.

use rune::Tx;
use studio_core::organize::Plan;
use studio_core::print::Place;

use crate::app::{App, Over};

/// How many of the places that somebody has to look at are opened by themselves.
const MOST_OPENED: usize = 6;

impl App {
    /// Shows what would go where.
    pub fn begin_organizing(&mut self, tx: &mut Tx) {
        let Some(plan) = self.project.as_ref().map(|it| it.plan()) else { return };
        self.show_over(Some(Over::Organizing), tx);
        self.explorer.plan = Some(plan);
    }

    /// Moves it all. If that can't be done nothing is moved, and the dialog says why.
    pub fn organize(&mut self, tx: &mut Tx) {
        let Some(plan) = self.explorer.plan.take() else { return };
        if let Err(why) = self.put_all_elsewhere(&plan.moves) {
            self.no_game = Some(why);
            self.explorer.plan = Some(plan);
            return;
        }
        self.note_moved_together(&plan.moves, "Organize Game");
        // A game without a scene gets the place for one, which is how Lumen knows the folders.
        if let Some(project) = self.project.as_ref().filter(|it| !it.is_laid_out()) {
            _ = project.make_folder("scenes");
            self.catch_up();
        }
        self.settings.shows_files = false;
        self.keep_settings();
        self.show_over(None, tx);
        // What is to be looked at is open afterwards, and the first of it is seen.
        for it in plan.left.iter().take(MOST_OPENED).rev() {
            let place = Place { path: it.file.clone(), line: it.line, words: 0..0 };
            self.go_to(&place, tx);
            self.tabs.keep(&it.file);
        }
    }
}

impl App {
    /// The plan for the game that is open, for pictures of the window.
    pub fn sample_organizing(&mut self, left: &[(&str, usize, &str)]) {
        let mut plan: Plan = self.project.as_ref().map(|it| it.plan()).unwrap_or_default();
        plan.left = left
            .iter()
            .map(|(file, line, words)| studio_core::Left {
                file: (*file).to_owned(),
                line: *line,
                words: (*words).to_owned(),
            })
            .collect();
        self.explorer.plan = Some(plan);
        self.over = Some(Over::Organizing);
    }
}
