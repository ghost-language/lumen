//! What can be done with the files of the game: they are made, given other names, put elsewhere,
//! copied and thrown away, and what names them goes on doing so.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use lumen::archive;
use rune::{Icon, PointerPress, TextEdit, Tx};
use rune_kit::MenuItem;
use studio_core::organize::Plan;
use studio_core::resources::{self, OTHER, Part};
use studio_core::sprite::SpriteFile;
use studio_core::{Edge, File, Kind, Move, Moves, edits_of, folders_of, write_edits, write_file};

use crate::app::{App, Over};
use crate::choosing::{Choice, How};
use crate::files::Content;
use crate::icons;
use crate::new_tab;
use crate::saving::{file_at, made_by, why_no_name};
use crate::tabs::To;
use crate::undoing::{Steps, Way};

/// The field that a name is typed into.
pub const NAMING: &str = "naming";

/// A file or a folder of the game. The game's own folder has no path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub path: String,
    pub is_folder: bool,
    pub place: Place,
}

/// What a row in the list is, besides a file or a folder at a path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Nothing else.
    #[default]
    Own,
    /// The title of a group of resources, which is a folder that is always there.
    Group,
    /// What the resource with this path uses, below it.
    Under(String),
}

impl Spot {
    pub fn file(path: &str) -> Spot {
        Spot { path: path.to_owned(), is_folder: false, place: Place::Own }
    }

    pub fn folder(path: &str) -> Spot {
        Spot { path: path.to_owned(), is_folder: true, place: Place::Own }
    }

    /// What is at a path of the game in this folder now.
    pub fn at(root: &Path, path: &str) -> Spot {
        if root.join(path).is_dir() { Spot::folder(path) } else { Spot::file(path) }
    }

    /// The row of a resource.
    pub fn of(part: &Part) -> Spot {
        match part {
            Part::Group { group, .. } => Spot { place: Place::Group, ..Spot::folder(group.folder) },
            Part::Other { .. } => Spot { place: Place::Group, ..Spot::folder(OTHER) },
            Part::Folder { path, .. } | Part::Pack { path } => Spot::folder(path),
            Part::Resource { file, .. } => Spot::file(&file.path),
            Part::Used { file, of, .. } => {
                Spot { place: Place::Under(of.clone()), ..Spot::file(&file.path) }
            }
        }
    }

    pub fn name(&self) -> &str {
        self.path.rsplit_once('/').map_or(&self.path, |it| it.1)
    }

    /// The folder that it is in.
    pub fn parent(&self) -> &str {
        match &self.place {
            Place::Own => self.folder_path(),
            Place::Group => "",
            Place::Under(of) => of,
        }
    }

    fn folder_path(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |it| it.0)
    }

    /// The folder that something goes to that is made here.
    pub fn inside(&self) -> &str {
        if self.is_folder { &self.path } else { self.folder_path() }
    }

    /// Its row in the list. A file and a folder can't have the same path, but a title and a folder
    /// can.
    pub fn key(&self) -> String {
        let end = if self.is_folder { "/" } else { "" };
        match &self.place {
            Place::Under(of) => format!("{} in {of}", self.path),
            _ => format!("{}{end}", self.path),
        }
    }

    /// Whether it can be moved. A game starts with its `main.gs`, and has none without it.
    pub fn can_move(&self) -> bool {
        !self.path.is_empty() && self.path != "main.gs" && self.place != Place::Group
    }
}

/// What gets the name that is typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Naming {
    /// A file or a folder that is made in a folder.
    New { folder: String, is_folder: bool },
    /// One that is there.
    Of(Spot),
}

/// What the list of files is in the middle of.
#[derive(Default)]
pub struct Explorer {
    /// The menu that is open, what it is about and where it is.
    pub menu: Option<(Spot, PointerPress)>,
    /// Whether what can be made is seen beside that menu.
    pub is_new_open: bool,
    pub naming: Option<Naming>,
    pub typed: TextEdit,
    /// Why what is typed can't be the name.
    pub why: Option<String>,
    /// The folder that something is held over.
    pub over: Option<String>,
    /// The folder that something new is made in, if somebody has chosen one.
    pub new_in: Option<String>,
    /// What is chosen in the list.
    pub choice: Choice,
    /// What goes where if the game is put into the folders of Lumen, while somebody is asked.
    pub plan: Option<Plan>,
    /// What was done to files, and can be undone.
    pub steps: Steps,
}

impl Explorer {
    /// Opens the menu of a file or a folder where it was pressed.
    pub fn ask(&mut self, spot: Spot, point: PointerPress) {
        self.menu = Some((spot, point));
        self.is_new_open = false;
    }
}

/// What can be done with a file or a folder, from every menu that is about one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAct {
    /// Opens it beside the page that is seen.
    Beside,
    Cut,
    Copy,
    /// Looks for something in the files of a folder only.
    FindIn,
    /// Puts what was copied into the folder, from here or from anywhere else.
    Paste,
    Rename,
    Duplicate,
    CopyPath,
    CopyWholePath,
    Reveal,
    Outside,
    Trash,
}

use FileAct::*;

impl FileAct {
    pub const ALL: [FileAct; 12] = [
        Beside,
        FindIn,
        Cut,
        Copy,
        Paste,
        Rename,
        Duplicate,
        CopyPath,
        CopyWholePath,
        Reveal,
        Outside,
        Trash,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Beside => "Open to the Side",
            FindIn => "Find in Folder…",
            Cut => "Cut",
            Copy => "Copy",
            Paste => "Paste",
            Rename => "Rename",
            Duplicate => "Duplicate",
            CopyPath => "Copy Relative Path",
            CopyWholePath => "Copy Path",
            Reveal if cfg!(target_os = "macos") => "Reveal in Finder",
            Reveal if cfg!(windows) => "Reveal in File Explorer",
            Reveal => "Open Containing Folder",
            Outside => "Open in Default App",
            Trash if cfg!(windows) => "Move to Recycle Bin",
            Trash => "Move to Trash",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Beside => &icons::COLUMNS,
            FindIn => &icons::FILE_SEARCH,
            Cut => &icons::CUT,
            Copy => &icons::COPY,
            Paste => &icons::PASTE,
            Rename => &icons::PENCIL,
            Duplicate => &icons::ALL_LAYERS,
            CopyPath | CopyWholePath => &icons::COPY,
            Reveal => &icons::FOLDER_OPEN,
            Outside => &icons::OPEN_OUTSIDE,
            Trash => &icons::DELETE,
        }
    }

    /// Whether it can be done with all of them. With none it is about nothing.
    pub fn can(self, spots: &[Spot]) -> bool {
        let is_every = |is: fn(&Spot) -> bool| !spots.is_empty() && spots.iter().all(is);
        match self {
            Rename => spots.len() == 1 && is_every(Spot::can_move),
            Cut | Trash => is_every(Spot::can_move),
            Copy | Duplicate => is_every(|it| !it.path.is_empty() && it.place != Place::Group),
            Beside | Outside => is_every(|it| !it.is_folder),
            Paste => !spots.is_empty(),
            Reveal => spots.len() == 1,
            FindIn => spots.len() == 1 && spots[0].is_folder,
            CopyPath | CopyWholePath => is_every(|_| true),
        }
    }

    pub fn run(self, app: &mut App, spots: &[Spot], tx: &mut Tx) {
        let Some(folder) = app.project.as_ref().map(|it| it.folder.clone()) else { return };
        if !self.can(spots) {
            return;
        }
        let whole = |spot: &Spot| {
            if spot.path.is_empty() { folder.clone() } else { folder.join(&spot.path) }
        };
        let first = &spots[0];
        match self {
            Rename => app.begin_naming(Naming::Of(first.clone()), tx),
            Duplicate => app.duplicate(spots, tx),
            FindIn => app.search_in(&first.path, tx),
            Cut | Copy => app.copy_files(spots, self == Cut, tx),
            Paste => app.paste_files(first, tx),
            Beside => {
                app.put_at(&first.path, To::Own { pane: app.tabs.here(), edge: Edge::Right });
                spots[1..].iter().for_each(|it| app.open_and_keep(&it.path));
            }
            CopyPath => tx.copy(lines(spots.iter().map(|it| it.path.clone()))),
            CopyWholePath => {
                tx.copy(lines(spots.iter().map(|it| whole(it).display().to_string())));
            }
            Reveal => {
                let whole = whole(first);
                // A group is there before its folder is.
                let whole = if whole.exists() { whole } else { folder.clone() };
                if let Err(why) = tx.reveal_path(&whole) {
                    app.problem = Some(format!("can't show `{}`: {why}", whole.display()));
                }
            }
            Outside => spots.iter().for_each(|it| app.open_outside(&whole(it), tx)),
            Trash => {
                let spots = app.with_parts(spots, false);
                app.throw_away(&spots, Trash.title(), Way::New, tx);
            }
        }
    }

    /// It in the menu of files or folders, if it can be done with them. *Cut*, *Copy* and *Paste* are
    /// always there, as everywhere on a Mac.
    pub fn item(self, spots: &[Spot]) -> Option<MenuItem> {
        let (about, can) = (spots.to_vec(), self.can(spots));
        let item = MenuItem::new(self.title()).danger(self == Trash).disabled(!can).on_select_tx(
            move |app: &mut App, tx: &mut Tx| {
                app.explorer.menu = None;
                app.tab_menu = None;
                self.run(app, &about, tx);
            },
        );
        (can || matches!(self, Cut | Copy | Paste)).then_some(item)
    }
}

fn lines(all: impl Iterator<Item = String>) -> String {
    all.collect::<Vec<String>>().join("\n")
}

/// The ending of a name, in small letters.
fn ending(name: &str) -> Option<String> {
    name.rsplit_once('.').map(|it| it.1.to_ascii_lowercase())
}

impl App {
    /// The file that is seen, if it is one of the game.
    pub fn seen_file(&self) -> Option<Spot> {
        let path = &self.opened()?.file.path;
        (!new_tab::is_own(path)).then(|| Spot::file(path))
    }

    /// Where something new goes that nobody has said a folder for: beside the file that is seen.
    fn beside_seen(&self) -> String {
        let choice = &self.explorer.choice;
        let at = choice.at.clone().filter(|_| choice.has_keys);
        at.or_else(|| self.seen_file()).map_or_else(String::new, |it| it.inside().to_owned())
    }

    /// The folder that is chosen in the list, or that the file is in that is. It is the game's own if
    /// nothing is.
    pub fn chosen_folder(&self) -> String {
        let choice = &self.explorer.choice;
        let at = choice.at.as_ref().filter(|it| choice.has(it));
        at.map_or_else(String::new, |it| it.inside().to_owned())
    }

    /// Opens every folder that something is in, and shows it in the list.
    pub fn show_in_tree(&mut self, path: &str) {
        self.folders.extend(folders_of(path).map(str::to_owned));
    }

    /// Asks for the name of something in the list.
    pub fn begin_naming(&mut self, naming: Naming, tx: &mut Tx) {
        let mut typed = TextEdit::new("");
        match &naming {
            Naming::New { folder, .. } if !folder.is_empty() => {
                self.show_in_tree(&format!("{folder}/"));
            }
            Naming::New { .. } => {}
            Naming::Of(spot) => {
                self.show_in_tree(&spot.path);
                let name = &*self.called(spot);
                typed = TextEdit::new(name);
                // The ending mostly stays as it is.
                let stem = name.rfind('.').filter(|at| *at > 0 && !spot.is_folder);
                typed.set_selection(0, stem.unwrap_or(name.len()));
            }
        }
        if !self.is_in_sight(studio_core::Panel::Files) {
            self.show_or_hide(studio_core::Panel::Files);
        }
        self.explorer.naming = Some(naming);
        self.explorer.typed = typed;
        self.explorer.why = None;
        let home = self.home(studio_core::Panel::Files);
        if let Some(home) = home {
            tx.focus_window(home.key());
        }
        self.in_window(home, tx, |tx| tx.focus_when_shown(NAMING, false));
    }

    /// Asks for the name of a new file or folder, in the folder that is said or beside what is
    /// seen.
    pub fn begin_new(&mut self, folder: Option<String>, is_folder: bool, tx: &mut Tx) {
        let folder = folder.unwrap_or_else(|| self.beside_seen());
        self.begin_naming(Naming::New { folder, is_folder }, tx);
    }

    /// Makes something with a dialog of its own, in a folder.
    pub fn begin_made(&mut self, over: Over, folder: &str, name: &str, tx: &mut Tx) {
        self.show_over(Some(over), tx);
        self.explorer.new_in = Some(folder.to_owned());
        self.typed = TextEdit::new(name);
    }

    /// The path that is typed, or why there can't be one.
    fn path_typed(&self, naming: &Naming) -> Result<String, String> {
        let typed = self.explorer.typed.text.trim().trim_matches('/');
        if let Some(why) = typed.split('/').find_map(why_no_name) {
            return Err(why);
        }
        if let Some(made) = self.template_typed(naming, typed) {
            return made.map(|it| it.0);
        }
        if let Naming::Of(spot) = naming
            && let Some(path) = self.resource_typed(spot, typed)
        {
            return path;
        }
        let (folder, name) = match naming {
            Naming::New { folder, is_folder: true } => (folder.as_str(), typed.to_owned()),
            Naming::New { folder, .. } => {
                // What somebody writes in a game is mostly a program.
                let last = typed.rsplit('/').next().unwrap_or_default();
                let end = if last.contains('.') { "" } else { ".gs" };
                (folder.as_str(), format!("{typed}{end}"))
            }
            Naming::Of(spot) => {
                let old = spot.name().rfind('.').filter(|at| *at > 0 && !spot.is_folder);
                let end = old.filter(|_| !typed.contains('.')).map_or("", |at| &spot.name()[at..]);
                let folder = spot.path.rsplit_once('/').map_or("", |it| it.0);
                (folder, format!("{typed}{end}"))
            }
        };
        Ok(if folder.is_empty() { name } else { format!("{folder}/{name}") })
    }

    /// The file that a new resource gets and what is in it, or why there can't be one. `None` is for
    /// what is named like any file.
    fn template_typed(
        &self,
        naming: &Naming,
        typed: &str,
    ) -> Option<Result<(String, String), String>> {
        let Naming::New { folder, is_folder: false } = naming else { return None };
        if !self.sees_resources() || typed.is_empty() {
            return None;
        }
        let made = resources::template(folder, typed)?;
        let why = resources::why_no_class(typed).filter(|_| made.0.ends_with(".gs"));
        Some(why.map_or(Ok(made), Err))
    }

    /// Looks whether what is typed can be the name.
    pub fn check_naming(&mut self) {
        let Some(naming) = &self.explorer.naming else { return };
        let is_typed = !self.explorer.typed.text.trim().is_empty();
        let why = match self.path_typed(naming) {
            Err(why) => Some(why),
            Ok(path) => {
                let moves = match naming {
                    Naming::Of(it) if !it.is_folder => self.moves_of(&it.path, &path),
                    Naming::Of(it) => vec![Move { from: it.path.clone(), to: path }],
                    Naming::New { .. } => vec![Move { from: String::new(), to: path }],
                };
                let has = |it: &&Move| {
                    let is_there = self.project.as_ref().is_some_and(|game| game.has(&it.to));
                    is_there && it.from.to_lowercase() != it.to.to_lowercase()
                };
                let there = moves.iter().find(has);
                there.map(|it| format!("`{}` already exists.", Spot::file(&it.to).name()))
            }
        };
        self.explorer.why = why.filter(|_| is_typed);
    }

    pub fn stop_naming(&mut self) {
        self.explorer.naming = None;
        self.explorer.why = None;
    }

    /// Lets the name be as it was, and goes on in the list.
    pub fn leave_naming(&mut self, tx: &mut Tx) {
        self.stop_naming();
        self.go_to_files(tx);
    }

    /// Uses the name that is typed. If it can't be one, it is said why and goes on, unless
    /// somebody has left the field already.
    pub fn finish_naming(&mut self, is_left: bool, tx: &mut Tx) {
        self.check_naming();
        let is_empty = self.explorer.typed.text.trim().is_empty();
        if is_empty || is_left && self.explorer.why.is_some() {
            return self.stop_naming();
        }
        if self.explorer.why.is_some() {
            return;
        }
        let Some(naming) = self.explorer.naming.take() else { return };
        let done = self.path_typed(&naming).and_then(|path| match &naming {
            Naming::New { is_folder: true, .. } => self.make_folder(&path),
            Naming::New { .. } => {
                let typed = self.explorer.typed.text.trim().trim_matches('/').to_owned();
                match self.template_typed(&naming, &typed) {
                    Some(Ok((_, text))) => self.make_text(&path, &text, tx),
                    _ => self.make_file(&path, tx),
                }
            }
            Naming::Of(spot) => {
                let moves = match spot.is_folder {
                    true => vec![Move { from: spot.path.clone(), to: path }],
                    false => self.moves_of(&spot.path, &path),
                };
                let (done, problem) = self.put_each_elsewhere(moves);
                self.note_moved(done, "Rename");
                problem.map_or(Ok(()), Err)
            }
        });
        let is_made = done.is_ok();
        if let Err(why) = done {
            self.problem = Some(why);
        }
        // A file that is made is written in next. After anything else the list has the keys.
        let is_file = matches!(naming, Naming::New { is_folder: false, .. });
        if !is_left && !(is_file && is_made) {
            self.go_to_files(tx);
        }
    }

    fn make_folder(&mut self, path: &str) -> Result<(), String> {
        self.project.as_ref().map_or(Ok(()), |it| it.make_folder(path))?;
        self.show_in_tree(&format!("{path}/"));
        self.catch_up();
        self.note_made(&[path.to_owned()], "New Folder");
        self.choose_file(&Spot::folder(path), How::Alone);
        Ok(())
    }

    /// Makes a file and opens it. What can't begin empty is asked about first.
    fn make_file(&mut self, path: &str, tx: &mut Tx) -> Result<(), String> {
        let spot = Spot::file(path);
        let end = ending(spot.name()).unwrap_or_default();
        let over = match &*end {
            "sprite" | "png" => Some(Over::NewSprite),
            "map" => Some(Over::NewMap),
            "tiles" => Some(Over::NewTiles),
            "sound" => Some(Over::NewSound),
            "song" => Some(Over::NewSong),
            "particles" => Some(Over::NewParticles),
            "font" => Some(Over::NewFont),
            _ => None,
        };
        if let Some(over) = over {
            let stem = spot.name().rsplit_once('.').map_or(spot.name(), |it| it.0);
            self.begin_made(over, spot.inside(), stem, tx);
            return Ok(());
        }
        if matches!(Kind::of(path), Kind::Picture | Kind::Sound) {
            return Err(format!(
                "a `.{end}` file can't be empty. Use New Sprite or New Sound \
                instead"
            ));
        }
        let text = if matches!(&*end, "json" | "tmj") { "{}\n" } else { "" };
        self.make_text(path, text, tx)
    }

    /// Makes a file with a text in it, and has it written in.
    pub fn make_text(&mut self, path: &str, text: &str, tx: &mut Tx) -> Result<(), String> {
        let Some(project) = &self.project else { return Ok(()) };
        project.make_file(path, text)?;
        let file = file_at(&project.folder, path);
        self.catch_up();
        self.explorer.choice.keeps_keys = false;
        self.open_file(&file);
        self.note_made(&[path.to_owned()], "New File");
        self.tabs.keep(path);
        // The field may still have been the one with the keys when the text was there.
        self.write_when_shown(tx);
        Ok(())
    }

    /// Copies files beside themselves. If it is only one, it is asked what the copy is to be called.
    fn duplicate(&mut self, spots: &[Spot], tx: &mut Tx) {
        let mut copies = Vec::new();
        for spot in spots {
            match self.copy_beside(spot) {
                Ok(paths) => copies.extend(paths),
                Err(why) => {
                    self.problem = Some(why);
                    break;
                }
            }
        }
        if copies.is_empty() {
            return;
        }
        self.catch_up();
        self.note_made(&copies, "Duplicate");
        self.choose_all(&copies);
        match (&*copies, spots) {
            ([path, ..], [spot]) => {
                let copy = Spot { path: path.clone(), place: Place::Own, ..spot.clone() };
                self.begin_naming(Naming::Of(copy), tx);
            }
            _ => self.go_to_files(tx),
        }
    }

    fn copy_beside(&self, spot: &Spot) -> Result<Vec<String>, String> {
        let Some(project) = &self.project else { return Err("no game is open".to_owned()) };
        let path = project.free_path(&self.row_of(&spot.path).path);
        let moves = match spot.is_folder {
            true => vec![Move { from: spot.path.clone(), to: project.free_path(&spot.path) }],
            false => self.moves_of(&spot.path, &path),
        };
        for it in &moves {
            project.copy(&it.from, &it.to)?;
            own_picture(&project.folder, &it.to)?;
        }
        Ok(moves.into_iter().map(|it| it.to).collect())
    }

    /// Gives several files other paths. Answers those that have one, and why the next hasn't.
    fn put_each_elsewhere(&mut self, moves: Vec<Move>) -> (Vec<Move>, Option<String>) {
        let mut done = Vec::new();
        for it in moves.into_iter().filter(|it| it.from != it.to) {
            if let Err(why) = self.put_elsewhere(it.clone()) {
                return (done, Some(why));
            }
            done.push(it);
        }
        (done, None)
    }

    /// Puts all of them into a folder that can go there.
    pub fn put_all_into(&mut self, spots: &[Spot], folder: &str) {
        let spots = self.with_parts(spots, true);
        let to = |it: &Spot| {
            let name = it.name();
            let is_in_game = folder.is_empty() || folder == OTHER;
            if is_in_game { name.to_owned() } else { format!("{folder}/{name}") }
        };
        let can = spots.iter().filter(|it| self.can_go_into(it, folder));
        let moves = can.map(|it| Move { from: it.path.clone(), to: to(it) }).collect();
        let (moves, problem) = self.put_each_elsewhere(moves);
        self.problem = problem.or(self.problem.take());
        let moved: Vec<String> = moves.iter().map(|it| it.to.clone()).collect();
        self.note_moved(moves, "Move");
        if !moved.is_empty() {
            self.show_in_tree(&format!("{folder}/"));
            self.choose_all(&moved);
        }
    }

    /// Copies all of them into a folder, which is what ⌥ does while something is dragged.
    pub fn copy_all_into(&mut self, spots: &[Spot], folder: &str) {
        let Some(root) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let is_inside = |it: &&Spot| {
            it.is_folder && (folder == it.path || folder.starts_with(&format!("{}/", it.path)))
        };
        let all = spots.iter().filter(|it| !is_inside(it) && !it.path.is_empty());
        let all: Vec<PathBuf> = all.map(|it| root.join(&it.path)).collect();
        if !all.is_empty() {
            self.take_in(&all, folder);
        }
    }

    /// The files of this game that these are, if all of them are. They come from the Finder, or were
    /// dragged out of the window and back.
    pub fn own_spots(&self, paths: &[PathBuf]) -> Option<Vec<Spot>> {
        let root = &self.project.as_ref()?.folder;
        let own = |path: &PathBuf| {
            let inside = path.strip_prefix(root).ok()?.to_str()?;
            let path = inside.replace(std::path::MAIN_SEPARATOR, "/");
            (!path.is_empty()).then(|| Spot::at(root, &path))
        };
        paths.iter().map(own).collect()
    }

    /// Whether something can be let go over a folder.
    pub fn can_go_into(&self, spot: &Spot, folder: &str) -> bool {
        let is_inside = spot.is_folder
            && (folder == spot.path || folder.starts_with(&format!("{}/", spot.path)));
        let own = spot.path.rsplit_once('/').map_or("", |it| it.0);
        let to = if folder == OTHER { "" } else { folder };
        spot.can_move() && !is_inside && own != to && self.belongs_in(spot, folder)
    }

    /// Takes files from elsewhere into a folder of the game.
    pub fn take_in(&mut self, paths: &[PathBuf], folder: &str) {
        if self.project.is_none() {
            return;
        }
        let paths = &self.without_packs(paths, folder)[..];
        if paths.is_empty() {
            return;
        }
        let Some(project) = &self.project else { return };
        let folder = if folder == OTHER { "" } else { folder };
        // What doesn't belong there goes where it is found.
        let home = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let is_right = path.is_dir() || self.belongs_in(&Spot::file(&name), folder);
            if is_right { folder } else { resources::home_of(&name) }
        };
        let homes: HashSet<&str> = paths.iter().map(home).filter(|it| !it.is_empty()).collect();
        let taken: Result<Vec<String>, String> =
            paths.iter().map(|it| project.take_in(it, home(it))).collect();
        let root = project.folder.clone();
        self.folders.extend(homes.into_iter().map(str::to_owned));
        let named = taken
            .and_then(|all| all.iter().try_for_each(|it| own_picture(&root, it)).map(|()| all));
        self.catch_up();
        match named {
            Ok(all) => {
                self.note_made(&all, "Copy");
                self.choose_all(&all);
                if let [path] = &*all
                    && root.join(path).is_file()
                {
                    self.open_file(&file_at(&root, path));
                }
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// What is let go over the window from elsewhere: a game is opened.
    pub fn open_dropped(&mut self, paths: &[PathBuf], tx: &mut Tx) {
        if let Some(package) = paths.iter().find(|it| archive::is_archive(it)) {
            return self.open_package(package, tx);
        }
        let game = |it: &&PathBuf| it.join("main.gs").is_file();
        let of_main = || {
            let main = paths.iter().find(|it| it.file_name().is_some_and(|it| it == "main.gs"))?;
            main.parent().map(Path::to_owned)
        };
        if let Some(folder) = paths.iter().find(game).cloned().or_else(of_main) {
            return self.open_project(&folder);
        }
        let Some(root) = self.project.as_ref().map(|it| it.folder.clone()) else {
            self.problem = Some(
                "`main.gs` has to stay in the game folder, because the game \
                starts there"
                    .to_owned(),
            );
            return;
        };
        for path in paths {
            let own = path.strip_prefix(&root).ok().filter(|_| path.is_file());
            match own {
                Some(own) => {
                    let own = own.to_string_lossy().replace('\\', "/");
                    self.open_file(&file_at(&root, &own));
                }
                None => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let home = self.home_for(resources::home_of(&name));
                    let folder = home.unwrap_or_else(|| self.sprites_folder());
                    self.take_in(std::slice::from_ref(path), &folder);
                }
            }
        }
    }

    /// Gives something another path. What names it does so with the new one afterwards, and files
    /// that are open stay so.
    pub fn put_elsewhere(&mut self, it: Move) -> Result<(), String> {
        self.put_all_elsewhere(&it.into())
    }

    /// The same for several at once, which is all done or nothing of it.
    pub fn put_all_elsewhere(&mut self, it: &Moves) -> Result<(), String> {
        let Some(project) = &self.project else { return Ok(()) };
        let folder = project.folder.clone();
        let edits = project.edits_after(it);
        let back = it.back();
        let one = if let [one] = it.all() { Some(one) } else { None };
        let edited: HashSet<String> =
            edits.iter().map(|edit| back.of(&edit.file).unwrap_or(edit.file.clone())).collect();
        // What isn't saved can only be written into where it is a text.
        for shown in self.tabs.every() {
            let is_text = matches!(shown.opened.content, Content::Text(_));
            if edited.contains(shown.path()) && shown.is_changed() && !is_text {
                let path = shown.path();
                return Err(match one {
                    Some(it) => {
                        format!("save `{path}` first, because it refers to `{}`", it.from)
                    }
                    None => format!("save `{path}` first"),
                });
            }
        }
        let there: HashSet<String> = project.files.iter().map(|it| it.path.clone()).collect();
        let maker = one.and_then(|it| Some((it, made_by(&folder, &it.from)?)));
        project.put_all_elsewhere(it)?;
        let written = write_edits(&folder, &edits);
        let own = |path: &str| path.rsplit_once('/').map_or("", |it| it.0).to_owned();
        if let Some((it, maker)) = maker.filter(|(it, _)| own(&it.from) == own(&it.to)) {
            let name = it.to.rsplit('/').next().unwrap_or_default();
            // It would be written under its old name again.
            self.export_open_as(&folder, &maker, name)?;
        }
        let moved: Vec<String> = self.tabs.every().map(|it| it.path().to_owned()).collect();
        for path in moved {
            let now = it.of(&path);
            if now.is_none() && !edited.contains(&path) {
                continue;
            }
            self.forget_aside(&path);
            let Some(shown) = self.tabs.find_mut(&path) else { continue };
            let is_changed = shown.is_changed();
            if let Content::Text(editor) = &mut shown.opened.content
                && is_changed
            {
                editor.write_edits(&edits_of(editor.text(), &path, it, &there));
            }
            let mut file = file_at(&folder, now.as_deref().unwrap_or(&path));
            if edited.contains(&path) && !is_changed {
                // It is read again, as it says something else now.
                file.changed = None;
            }
            shown.goes_to(&folder, file);
        }
        self.tabs.closed_moved(it);
        self.move_outside(it);
        self.explorer.choice.moved(it);
        let searched = &mut self.searching.folder;
        if let Some(now) = searched.as_deref().and_then(|path| it.of(path)) {
            *searched = Some(now);
        }
        self.folders =
            self.folders.iter().map(|path| it.of(path).unwrap_or(path.clone())).collect();
        self.problems.retain(|path, _| it.of(path).is_none());
        self.catch_up();
        one.into_iter().for_each(|it| self.show_in_tree(&it.to));
        written
    }

    /// Has a sprite write its picture under another name, whether it is open or not.
    fn export_open_as(&mut self, folder: &Path, maker: &str, name: &str) -> Result<(), String> {
        export_as(&folder.join(maker), name)?;
        if let Some(shown) = self.tabs.find_mut(maker)
            && shown.is_changed()
            && let Content::Sprite(editor) = &mut shown.opened.content
        {
            editor.file.exports = Some(name.to_owned());
            shown.opened.file = file_at(folder, maker);
        }
        Ok(())
    }

    /// Moves files to the system's trash, where they can be taken out of again. Answers whether it
    /// began.
    pub fn throw_away(
        &mut self,
        spots: &[Spot],
        name: &'static str,
        way: Way,
        tx: &mut Tx,
    ) -> bool {
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return false };
        // What was done to them goes with them, rather than being lost.
        for path in spots.iter().flat_map(|it| self.open_in(&it.path)).collect::<Vec<_>>() {
            let is_changed = self.tabs.find_mut(&path).is_some_and(|it| it.is_changed());
            if is_changed && !self.save(&path) {
                return false;
            }
        }
        let kept = match self.keep_for_later(spots) {
            Ok(kept) => kept,
            Err(why) => {
                // They are still in the trash of the system, but an older step may need them.
                self.forget_steps();
                self.problem = Some(format!("{why}, so Undo can't restore it"));
                Vec::new()
            }
        };
        self.explorer.steps.is_busy = true;
        // The arrows go on from what comes after them.
        let is_gone = |it: &Spot| {
            let own = |gone: &Spot| Move { from: gone.path.clone(), to: String::new() };
            spots.iter().any(|gone| own(gone).of(&it.path).is_some())
        };
        let listed = self.listed();
        let last = listed.iter().rposition(is_gone).unwrap_or(0);
        let next = listed[last..].iter().find(|it| !is_gone(it));
        let next = next.or_else(|| listed[..last].iter().rfind(|it| !is_gone(it))).cloned();
        let paths: Vec<String> = spots.iter().map(|it| it.path.clone()).collect();
        let places: Vec<PathBuf> = paths.iter().map(|it| folder.join(it)).collect();
        let (gone, copies) = (paths.clone(), kept.clone());
        let asked = tx.trash_paths(places, move |app: &mut App, done, tx: &mut Tx| {
            app.is_thrown_away(&gone, done.map_err(|why| why.to_string()));
            app.note_gone(copies, name, way);
            if let Some(next) = next.filter(|_| app.explorer.choice.at.is_none()) {
                app.choose_file(&next, How::Alone);
                app.go_to_files(tx);
            }
        });
        if let Err(why) = asked {
            self.is_thrown_away(&paths, Err(why.to_string()));
            self.note_gone(kept, name, way);
        }
        true
    }

    pub fn is_thrown_away(&mut self, paths: &[String], done: Result<(), String>) {
        if let Err(why) = done {
            let what = match paths {
                [path] => format!("`{path}`"),
                all => format!("{} files", all.len()),
            };
            self.problem = Some(format!("can't delete {what}: {why}"));
        }
        // Some may be gone even if not all are.
        let is_gone = |it: &&String| self.project.as_ref().is_some_and(|project| !project.has(it));
        let gone: Vec<String> =
            paths.iter().filter(is_gone).flat_map(|it| self.open_in(it)).collect();
        self.close_now(&gone);
        let problem = self.problem.take();
        self.catch_up();
        self.problem = problem.or(self.problem.take());
    }

    /// The files that are open and are this one, or in this folder.
    fn open_in(&self, path: &str) -> Vec<String> {
        let it = Move { from: path.to_owned(), to: String::new() };
        let all = self.tabs.every().map(|it| it.path());
        all.filter(|path| it.of(path).is_some()).map(str::to_owned).collect()
    }

    /// Goes through the tree with the keys that open and close folders. Answers whether it did.
    pub fn turn_folder(&mut self, path: &str, is_open: bool) -> bool {
        if self.folders.contains(path) == is_open {
            return false;
        }
        self.toggle_folder(path);
        true
    }
}

/// Has a sprite that was copied write a picture of its own: two that write the same one would each
/// undo the other's.
fn own_picture(folder: &Path, path: &str) -> Result<(), String> {
    if ending(path).as_deref() != Some("sprite") {
        return Ok(());
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    export_as(&folder.join(path), &format!("{}.png", &name[..name.len() - ".sprite".len()]))
}

/// Has the file of a sprite say that its picture has another name.
fn export_as(place: &Path, name: &str) -> Result<(), String> {
    let shown = place.display();
    let bytes = std::fs::read(place).map_err(|why| format!("can't read `{shown}`: {why}"))?;
    let mut file =
        SpriteFile::read(&bytes).map_err(|why| format!("can't read `{shown}`: {why}"))?;
    if file.exports.is_none() {
        return Ok(());
    }
    file.exports = Some(name.to_owned());
    write_file(place, &file.write()?).map_err(|why| format!("can't write `{shown}`: {why}"))
}

/// What a file is that isn't made yet, for its icon.
pub fn as_file(name: &str) -> File {
    let name = if name.contains('.') { name.to_owned() } else { format!("{name}.gs") };
    File { kind: Kind::of(&name), path: name, size: 0, changed: None }
}
