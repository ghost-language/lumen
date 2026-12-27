//! Making files of a game that others can play, and opening one of those again.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use lumen::archive;
use lumen::players::{self, System};
use rune::Icon;
use rune::{FileDialogOptions, TextEdit, Tx};
use studio_core::why_not;

use crate::app::{App, Over};
use crate::icons;

/// What a game can be built as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// What runs without Lumen.
    Game(System),
    /// A `.lumen` file.
    Package,
}

impl Shape {
    pub const ALL: [Shape; 4] = [
        Shape::Game(System::Mac),
        Shape::Game(System::Windows),
        Shape::Game(System::Linux),
        Shape::Package,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Game(system) => system.name(),
            Shape::Package => "Package",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Shape::Game(System::Mac) => &icons::COMMAND,
            Shape::Game(System::Windows) => &icons::TILES,
            Shape::Game(System::Linux) => &icons::OUTPUT,
            Shape::Package => &icons::PACKAGE,
        }
    }

    /// What it is called in the settings.
    fn word(self) -> &'static str {
        match self {
            Shape::Game(system) => system.word(),
            Shape::Package => "package",
        }
    }

    fn ending(self) -> &'static str {
        match self {
            Shape::Game(system) => system.ending(),
            Shape::Package => ".lumen",
        }
    }
}

/// One of them, as it is offered.
#[derive(Clone, Debug)]
pub struct Offer {
    pub shape: Shape,
    /// The Lumen that it is made of, or why it can't be made here. A package needs none.
    player: Result<Option<PathBuf>, String>,
    /// What it is for, in a few words.
    pub about: &'static str,
    pub is_chosen: bool,
}

impl Offer {
    pub fn can(&self) -> bool {
        self.player.is_ok()
    }
}

/// A build, from when it is asked for until somebody has read how it went.
pub enum Building {
    Asked(Vec<Offer>),
    Running { answer: Receiver<Result<Vec<PathBuf>, String>> },
    Done(Vec<PathBuf>),
    Failed(String),
}

impl App {
    /// Shows what the game can be built as.
    pub fn ask_for_build(&mut self) {
        if self.project.is_none() {
            return;
        }
        let was = self.settings.builds.clone();
        let chosen: Vec<&str> = match &was {
            Some(words) => words.split(' ').collect(),
            None => vec![System::HERE.word()],
        };
        let offers =
            Shape::ALL.map(|shape| {
                let player = match shape {
                    Shape::Game(system) => self.player_for(system).map(Some),
                    Shape::Package => Ok(None),
                };
                let about =
                    match (&shape, &player) {
                        (Shape::Package, _) => ".lumen",
                        // One that somebody has built is only for the Mac it was built on.
                        (Shape::Game(System::Mac), Ok(Some(player)))
                            if !players::is_for_every_mac(player) =>
                        {
                            if cfg!(target_arch = "aarch64") { "Apple silicon" } else { "Intel" }
                        }
                        (Shape::Game(System::Mac), _) => "Universal",
                        _ => "64-bit",
                    };
                let is_chosen = player.is_ok() && chosen.contains(&shape.word());
                Offer { shape, player, about, is_chosen }
            });
        self.building = Some(Building::Asked(offers.into()));
    }

    /// What a downloaded app offers on a Mac, for a picture of the window.
    pub fn sample_build(&mut self) {
        self.settings.builds_folder = Some("/home/ada/Games".into());
        let about = ["Universal", "64-bit", "64-bit", ".lumen"];
        let offers = Shape::ALL.into_iter().zip(about).map(|(shape, about)| Offer {
            shape,
            player: Ok(None),
            about,
            is_chosen: shape != Shape::Package,
        });
        self.building = Some(Building::Asked(offers.collect()));
    }

    /// Adds one of them, or leaves it out.
    pub fn choose_build(&mut self, shape: Shape) {
        if let Some(Building::Asked(offers)) = &mut self.building
            && let Some(offer) = offers.iter_mut().find(|it| it.shape == shape && it.can())
        {
            offer.is_chosen = !offer.is_chosen;
        }
    }

    /// The folder that builds go into.
    pub fn builds_folder(&self) -> PathBuf {
        let beside = || Some(self.project.as_ref()?.folder.parent()?.to_owned());
        self.settings.builds_folder.clone().or_else(beside).unwrap_or_default()
    }

    pub fn ask_for_builds_folder(&mut self, tx: &mut Tx) {
        self.ask_for_folder("Choose Build Folder", tx, |app, folder| {
            app.settings.builds_folder = Some(folder);
            app.keep_settings();
        });
    }

    /// The files that would be made.
    fn builds(&self) -> Vec<(Offer, PathBuf)> {
        let (Some(Building::Asked(offers)), Some(project)) = (&self.building, &self.project) else {
            return Vec::new();
        };
        let folder = self.builds_folder();
        let place = |it: &Offer| folder.join(format!("{}{}", project.name, it.shape.ending()));
        offers.iter().filter(|it| it.is_chosen).map(|it| (it.clone(), place(it))).collect()
    }

    /// Why nothing can be built as it is now.
    pub fn why_no_build(&self) -> Option<&'static str> {
        let project = self.project.as_ref()?;
        if self.builds_folder().starts_with(&project.folder) {
            // It would be a part of the game the next time.
            return Some("Choose a folder outside the game");
        }
        self.builds().is_empty().then_some("Choose what to build")
    }

    /// Whether there is something already that a build would take the place of.
    pub fn replaces_build(&self) -> bool {
        self.builds().iter().any(|(_, to)| to.exists())
    }

    /// Makes all that were chosen.
    pub fn build_game(&mut self) {
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        if self.why_no_build().is_some() {
            return;
        }
        let builds = self.builds();
        let words: Vec<&str> = builds.iter().map(|(offer, _)| offer.shape.word()).collect();
        self.settings.builds = Some(words.join(" "));
        self.keep_settings();
        // What is seen is what is built.
        self.save_all();
        let (tell, answer) = channel();
        let waker = self.waker();
        thread::spawn(move || {
            // Nobody listens any more once the window is closed.
            _ = tell.send(make(&folder, &builds));
            if let Some(waker) = waker {
                waker();
            }
        });
        self.building = Some(Building::Running { answer });
    }

    /// The `lumen` that a game for a system is made of. For this one it is the one that games run
    /// with, if another was chosen, and otherwise the one that comes with the app. The app itself
    /// would put the editor in the game.
    fn player_for(&self, system: System) -> Result<PathBuf, String> {
        if system == System::Mac && system != System::HERE {
            return Err("Games for macOS can only be built on a Mac.".to_owned());
        }
        if system == System::HERE
            && let Some(lumen) = &self.settings.lumen
        {
            return Ok(lumen.clone());
        }
        let own = std::env::current_exe().map_err(|why| format!("Can't find Lumen: {why}."))?;
        let own = own.with_file_name(format!("lumen{}", std::env::consts::EXE_SUFFIX));
        players::find(system, &own).ok_or_else(|| {
            if system == System::HERE {
                "Can't find `lumen` next to the app. Build it with `cargo build -p lumen-cli`."
                    .to_owned()
            } else {
                "Only a downloaded Lumen Studio can build for other systems.".to_owned()
            }
        })
    }

    /// Why some of them can't be chosen.
    pub fn no_offer(&self) -> Option<&str> {
        let Some(Building::Asked(offers)) = &self.building else { return None };
        offers.iter().find_map(|it| it.player.as_ref().err()).map(String::as_str)
    }

    /// Whether the build has ended since this was asked last.
    pub fn follow_build(&mut self) -> bool {
        let Some(Building::Running { answer }) = &self.building else { return false };
        let ended = match answer.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("the build stopped unexpectedly".to_owned()),
            Ok(ended) => ended,
        };
        self.building = Some(match ended {
            Ok(made) => Building::Done(made),
            Err(why) => Building::Failed(why),
        });
        true
    }

    /// Puts away what is said of a build. One that runs goes on, and is told of once it is done.
    pub fn end_build(&mut self) {
        if !matches!(self.building, Some(Building::Running { .. })) {
            self.building = None;
        }
    }

    /// Shows what was built in the system's own list of files.
    pub fn reveal_build(&mut self, tx: &mut Tx) {
        if let Some(Building::Done(made)) = &self.building
            && let Some(first) = made.first()
        {
            let shown = tx.reveal_path(first);
            self.building = shown
                .err()
                .map(|why| Building::Failed(format!("can't show the built file: {why}")));
        }
    }

    /// Asks for a package to open.
    pub fn ask_for_package(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Open Package".to_owned(),
            directory: Some(self.games_folder()),
            filters: vec![("Lumen Package".to_owned(), vec![archive::EXTENSION.to_owned()])],
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, tx| match answer {
            Ok(Some(file)) => app.open_package(&file, tx),
            Ok(None) => {}
            Err(why) => app.problem = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Asks where the game in a package is to go, so that it can be changed.
    pub fn open_package(&mut self, file: &Path, tx: &mut Tx) {
        self.show_over(Some(Over::Package), tx);
        self.offer_package(file);
    }

    /// Suggests the name of the package, or that with a number if there is such a game already.
    pub fn offer_package(&mut self, file: &Path) {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let folder = self.games_folder();
        let free = (2..100)
            .map(|number| format!("{name} {number}"))
            .find(|it| why_not(&folder, it).is_none())
            .filter(|_| folder.join(&name).exists());
        self.typed = TextEdit::new(free.unwrap_or(name));
        self.package = Some(file.to_owned());
        self.check_name();
    }

    /// Puts the game of the package into its folder, and opens that.
    pub fn extract_package(&mut self, tx: &mut Tx) {
        let Some(file) = &self.package else { return };
        let games = self.games_folder();
        let name = self.typed.text.trim();
        let folder = games.join(name);
        let done = match why_not(&games, name) {
            Some(why) => Err(why),
            None => archive::extract(file, &folder),
        };
        match done {
            Ok(()) => {
                self.show_over(None, tx);
                self.open_project(&folder);
            }
            Err(why) => self.no_game = Some(why),
        }
    }
}

/// Makes the files, and answers which they are. It takes a moment, so it isn't for the thread that
/// draws.
fn make(game: &Path, builds: &[(Offer, PathBuf)]) -> Result<Vec<PathBuf>, String> {
    let folder = builds.first().and_then(|(_, to)| to.parent());
    if let Some(folder) = folder {
        std::fs::create_dir_all(folder)
            .map_err(|why| format!("can't create `{}`: {why}", folder.display()))?;
    }
    for (offer, to) in builds {
        // Whatever else has that name isn't ours to replace. An app is looked at where it is made.
        if to.exists() && !to.is_dir() && !archive::is_game(to) {
            return Err(format!("`{}` already exists, and isn't a built game", to.display()));
        }
        match offer.player.clone()? {
            Some(player) => archive::build(game, to, &player),
            None => archive::package(game, to),
        }
        .map_err(|why| format!("{}: {why}", offer.shape.name()))?;
    }
    Ok(builds.iter().map(|(_, to)| to.clone()).collect())
}
