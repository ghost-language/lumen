//! Making files of a game that others can play, and opening one of those again.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lumen::archive::{self, Step};
use lumen::players::{self, System};
use rune::{FileDialogOptions, Icon, TextEdit, Tx, Waker};
use studio_core::why_not;

use crate::app::{App, Over};
use crate::icons;
use crate::windows::Beside;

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
            Shape::Game(System::Mac) => &icons::APPLE,
            Shape::Game(System::Windows) => &icons::WINDOWS,
            Shape::Game(System::Linux) => &icons::LINUX,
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

    pub fn ending(self) -> &'static str {
        match self {
            Shape::Game(system) => system.ending(),
            Shape::Package => ".lumen",
        }
    }
}

/// How far one of them is.
#[derive(Clone, Debug, PartialEq)]
pub enum Made {
    Not,
    /// The game is packed first, which is the same for all of them.
    Waits,
    /// It is written, and this much of it is, up to one.
    Writes(f32),
    Signs,
    Is {
        file: PathBuf,
        size: u64,
    },
    Failed(String),
}

/// One of them, as it is offered.
#[derive(Clone, Debug)]
pub struct Offer {
    pub shape: Shape,
    /// The Lumen that it is made of, or why it can't be made here. A package needs none.
    player: Result<Option<PathBuf>, &'static str>,
    /// What it is for, in a few words, or why it can't be made.
    pub about: &'static str,
    pub is_chosen: bool,
    pub made: Made,
}

impl Offer {
    pub fn can(&self) -> bool {
        self.player.is_ok()
    }
}

/// What the window for builds is about: a game, and what is made of it.
pub struct Building {
    pub name: String,
    folder: PathBuf,
    /// How many files the game has, and how many bytes.
    pub size: (usize, u64),
    pub offers: Vec<Offer>,
    pub run: Option<Run>,
    /// How many files the last build has made, and how long that took.
    pub last: Option<(usize, Duration)>,
    /// Why there is nothing to make any of them of.
    pub problem: Option<String>,
}

/// A build that isn't done yet.
pub struct Run {
    told: Receiver<Told>,
    is_stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    start: Instant,
    /// How much of the game is packed, up to one, and the file that is packed now.
    pub packing: Option<(f32, String)>,
}

impl Building {
    /// Looks as if it was built just now, for a picture of the window.
    pub fn sample_run(&mut self, packing: Option<(f32, String)>) {
        let (tell, told) = channel();
        // As long as somebody could say something, it runs.
        std::mem::forget(tell);
        self.offers.iter_mut().for_each(|it| it.made = Made::Waits);
        let is_stopped = Arc::default();
        self.run = Some(Run { told, is_stopped, thread: None, start: Instant::now(), packing });
    }
}

impl Run {
    /// Whether it was told to stop, and hasn't yet.
    pub fn is_ending(&self) -> bool {
        self.is_stopped.load(Ordering::Relaxed)
    }
}

/// What the thread that builds says.
enum Told {
    Packs(f32, String),
    Made(Shape, Made),
    /// With the reason, if there was nothing to begin with.
    Ends(Option<String>),
}

impl App {
    /// Shows what the game can be built as, or how the build goes that runs.
    pub fn ask_for_build(&mut self, tx: &mut Tx) {
        if self.project.is_none() {
            return;
        }
        if self.building.is_none() {
            self.offer_builds();
        }
        self.open_window(Beside::Build, tx);
    }

    /// Looks at what the game that is open can be built as.
    pub fn offer_builds(&mut self) {
        let Some(project) = &self.project else { return };
        let chosen: Vec<&str> = match &self.settings.builds {
            Some(words) => words.split(' ').collect(),
            None => vec![System::HERE.word()],
        };
        let offer =
            |shape: Shape| {
                let player = match shape {
                    Shape::Game(system) => self.player_for(system).map(Some),
                    Shape::Package => Ok(None),
                };
                let about =
                    match (shape, &player) {
                        (_, Err(why)) => why,
                        (Shape::Package, _) => "For players who have Lumen",
                        // One that somebody has built is only for the Mac it was built on.
                        (Shape::Game(System::Mac), Ok(Some(player)))
                            if !players::is_for_every_mac(player) =>
                        {
                            if cfg!(target_arch = "aarch64") { "Apple silicon" } else { "Intel" }
                        }
                        (Shape::Game(System::Mac), _) => "Apple silicon and Intel",
                        _ => "64-bit",
                    };
                let is_chosen = player.is_ok() && chosen.contains(&shape.word());
                Offer { shape, player, about, is_chosen, made: Made::Not }
            };
        self.building = Some(Building {
            name: project.name.clone(),
            folder: project.folder.clone(),
            size: archive::measure(&project.folder).unwrap_or_default(),
            offers: Shape::ALL.map(offer).into(),
            run: None,
            last: None,
            problem: None,
        });
    }

    /// What a downloaded app offers on a Mac, for a picture of the window.
    pub fn sample_build(&mut self, change: fn(&mut Building)) {
        self.settings.builds_folder = Some("/home/ada/Games".into());
        self.offer_builds();
        let Some(building) = &mut self.building else { return };
        building.name = "Moss Garden".to_owned();
        building.size = (124, 38_400_000);
        let about = ["Apple silicon and Intel", "64-bit", "64-bit", "For players who have Lumen"];
        for (offer, about) in building.offers.iter_mut().zip(about) {
            (offer.player, offer.about, offer.is_chosen) = (Ok(None), about, true);
        }
        change(building);
        rune::scene_window(Beside::Build.spec(self));
    }

    /// Adds one of them, or leaves it out.
    pub fn choose_build(&mut self, shape: Shape) {
        if let Some(building) = self.building.as_mut().filter(|it| it.run.is_none())
            && let Some(offer) = building.offers.iter_mut().find(|it| it.shape == shape && it.can())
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
        let Some(building) = &self.building else { return Vec::new() };
        let folder = self.builds_folder();
        let place = |it: &Offer| folder.join(format!("{}{}", building.name, it.shape.ending()));
        building.offers.iter().filter(|it| it.is_chosen).map(|it| (it.clone(), place(it))).collect()
    }

    /// Why nothing can be built as it is now.
    pub fn why_no_build(&self) -> Option<&'static str> {
        let building = self.building.as_ref()?;
        let folder = self.builds_folder();
        // One that isn't there yet can't be a link to the game.
        if folder.canonicalize().unwrap_or(folder).starts_with(&building.folder) {
            // It would be a part of the game the next time.
            return Some("Choose a location outside the game");
        }
        self.builds().is_empty().then_some("Choose a platform")
    }

    /// Whether there is something already that a build would take the place of.
    pub fn replaces_build(&self) -> bool {
        self.builds().iter().any(|(_, to)| to.exists())
    }

    /// Makes all that were chosen.
    pub fn build_game(&mut self) {
        if self.why_no_build().is_some() {
            return;
        }
        let builds = self.builds();
        let words: Vec<&str> = builds.iter().map(|(offer, _)| offer.shape.word()).collect();
        self.settings.builds = Some(words.join(" "));
        self.keep_settings();
        // What is seen is what is built.
        self.save_all();
        let waker = self.waker();
        let Some(building) = self.building.as_mut().filter(|it| it.run.is_none()) else { return };
        (building.last, building.problem) = (None, None);
        building.size = archive::measure(&building.folder).unwrap_or(building.size);
        for offer in &mut building.offers {
            offer.made = if offer.is_chosen { Made::Waits } else { Made::Not };
        }
        let (tell, told) = channel();
        let is_stopped = Arc::new(AtomicBool::new(false));
        let (folder, stop) = (building.folder.clone(), Arc::clone(&is_stopped));
        let thread = thread::spawn(move || {
            let mut telling = Telling { tell, waker, is_stopped: stop, last: None };
            let problem = make(&folder, &builds, &mut telling).err();
            telling.say(Told::Ends(problem));
        });
        building.run = Some(Run {
            told,
            is_stopped,
            thread: Some(thread),
            start: Instant::now(),
            packing: Some((0.0, String::new())),
        });
    }

    /// Has the build end as soon as it can. What is whole by then stays.
    pub fn stop_build(&mut self) {
        if let Some(run) = self.building.as_ref().and_then(|it| it.run.as_ref()) {
            run.is_stopped.store(true, Ordering::Relaxed);
        }
    }

    /// The `lumen` that a game for a system is made of. For this one it is the one that games run
    /// with, if another was chosen, and otherwise the one that comes with the app. The app itself
    /// would put the editor in the game.
    fn player_for(&self, system: System) -> Result<PathBuf, &'static str> {
        if system == System::Mac && system != System::HERE {
            return Err("Can only be built on a Mac");
        }
        if system == System::HERE
            && let Some(lumen) = &self.settings.lumen
        {
            return Ok(lumen.clone());
        }
        let own = std::env::current_exe().map_err(|_| "Can't find Lumen")?;
        let own = own.with_file_name(format!("lumen{}", std::env::consts::EXE_SUFFIX));
        players::find(system, &own).ok_or(if system == System::HERE {
            // This only happens to those who build the app themselves.
            "Needs `cargo build -p lumen-cli`"
        } else {
            "Needs the downloaded Lumen Studio"
        })
    }

    /// Hears how far the build is, and whether another game is open now.
    pub fn follow_build(&mut self) -> bool {
        let folder = self.project.as_ref().map(|it| &it.folder);
        let Some(building) = &mut self.building else { return false };
        let Some(run) = &mut building.run else {
            if Some(&building.folder) == folder {
                return false;
            }
            self.building = None;
            if self.beside.contains(&Beside::Build) {
                self.offer_builds();
            }
            return true;
        };
        let mut has_heard = false;
        loop {
            let told = match run.told.try_recv() {
                Ok(told) => told,
                Err(TryRecvError::Empty) => return has_heard,
                Err(TryRecvError::Disconnected) => {
                    Told::Ends(Some("the build stopped unexpectedly".to_owned()))
                }
            };
            has_heard = true;
            match told {
                Told::Packs(part, file) => run.packing = Some((part, file)),
                Told::Made(shape, made) => {
                    run.packing = None;
                    let offer = building.offers.iter_mut().find(|it| it.shape == shape);
                    offer.expect("it was asked for").made = made;
                }
                Told::Ends(problem) => {
                    for offer in &mut building.offers {
                        if !matches!(offer.made, Made::Is { .. } | Made::Failed(_)) {
                            offer.made = Made::Not;
                        }
                    }
                    let made = building.offers.iter();
                    let made = made.filter(|it| matches!(it.made, Made::Is { .. })).count();
                    building.last = (made > 0).then(|| (made, run.start.elapsed()));
                    building.problem = problem;
                    building.run = None;
                    return true;
                }
            }
        }
    }

    /// The same, for the window of the build. The other one may be out of sight, and rest.
    pub fn watch_build(&mut self, tx: &mut Tx) -> bool {
        let has_heard = self.follow_build();
        if self.building.as_ref().is_some_and(|it| it.run.is_some()) {
            tx.wake_after(OFTEN);
        }
        has_heard
    }

    /// Forgets what is said of a build once its window is closed. One that runs goes on.
    pub fn end_build(&mut self) {
        if self.building.as_ref().is_some_and(|it| it.run.is_none()) {
            self.building = None;
        }
    }

    /// Stops the build, and waits until nothing half done is left of it.
    pub fn leave_build(&mut self) {
        self.stop_build();
        let run = self.building.take().and_then(|it| it.run);
        if let Some(thread) = run.and_then(|it| it.thread) {
            _ = thread.join();
        }
    }

    /// Shows what was built in the system's own list of files.
    pub fn reveal_build(&mut self, shape: Shape, tx: &mut Tx) {
        let Some(building) = &mut self.building else { return };
        let offer = building.offers.iter().find(|it| it.shape == shape);
        if let Some(Offer { made: Made::Is { file, .. }, .. }) = offer {
            let shown = tx.reveal_path(file);
            building.problem = shown.err().map(|why| format!("can't show the built file: {why}"));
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

/// How often is said how far something is. More is not seen.
const OFTEN: Duration = Duration::from_millis(30);

/// What the thread that builds talks through.
struct Telling {
    tell: Sender<Told>,
    waker: Option<Waker>,
    is_stopped: Arc<AtomicBool>,
    /// When it was last said how far something is.
    last: Option<Instant>,
}

impl Telling {
    fn say(&self, told: Told) {
        // Nobody listens any more once the app has ended.
        _ = self.tell.send(told);
        if let Some(waker) = &self.waker {
            waker();
        }
    }

    /// Says how far it is, if that wasn't said just now, and answers whether to go on.
    fn goes_on(&mut self, told: impl FnOnce() -> Told) -> bool {
        if self.last.is_none_or(|it| it.elapsed() >= OFTEN) {
            self.last = Some(Instant::now());
            self.say(told());
        }
        !self.is_stopped.load(Ordering::Relaxed)
    }
}

/// Makes the files. One that fails doesn't keep the others from being made.
fn make(game: &Path, builds: &[(Offer, PathBuf)], telling: &mut Telling) -> Result<(), String> {
    let Some((_, first)) = builds.first() else { return Ok(()) };
    if let Some(folder) = first.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|why| format!("can't create `{}`: {why}", folder.display()))?;
    }
    let part = |done: u64, all: u64| if all == 0 { 0.0 } else { (done as f64 / all as f64) as f32 };
    let packed = archive::pack(game, first, &mut |step| {
        telling.goes_on(|| match step {
            Step::Pack { done, all, file } => Told::Packs(part(done, all), file),
            _ => Told::Packs(1.0, String::new()),
        })
    });
    let packed = match packed {
        Err(why) if why == archive::STOPPED => return Ok(()),
        packed => packed?,
    };
    for (offer, to) in builds {
        let shape = offer.shape;
        telling.say(Told::Made(shape, Made::Writes(0.0)));
        let mut hear = |step: Step| {
            if step == Step::Sign {
                telling.last = None;
            }
            telling.goes_on(|| {
                let made = match step {
                    Step::Write { done, all } => Made::Writes(part(done, all)),
                    _ => Made::Signs,
                };
                Told::Made(shape, made)
            })
        };
        let done = match &offer.player {
            // Whatever else has that name isn't ours to replace. An app is looked at where it is
            // made.
            _ if to.exists() && !to.is_dir() && !archive::is_game(to) => {
                Err(format!("`{}` already exists, and isn't a built game", to.display()))
            }
            Ok(Some(player)) => archive::write_game(&packed, to, player, &mut hear),
            Ok(None) => archive::write(&packed, to, &mut hear),
            Err(why) => Err((*why).to_owned()),
        };
        let made = match done {
            Ok(()) => Made::Is { file: to.clone(), size: size_of(to) },
            Err(why) if why == archive::STOPPED => return Ok(()),
            Err(why) => Made::Failed(why),
        };
        telling.say(Told::Made(shape, made));
    }
    Ok(())
}

/// How many bytes something has. An app is a folder.
fn size_of(it: &Path) -> u64 {
    if it.is_dir() {
        return archive::measure(it).map_or(0, |(_, size)| size);
    }
    it.metadata().map_or(0, |it| it.len())
}
