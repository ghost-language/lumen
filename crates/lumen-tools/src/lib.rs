//! What an AI can do with a game: look things up in the documentation, find mistakes, play it and
//! see what it looks like, and draw sprites.
//!
//! [`Tools`] does it, whoever asks. [`mcp`] offers the tools to other programs, as `lumen mcp`.

pub use studio_core::base64;
pub mod checks;
pub mod docs;
mod figures;
mod list;
pub mod mcp;
mod play;
mod resources;
mod sheets;
mod sprites;
pub mod values;

pub use list::{ADVICE, TOOLS, Tool};
pub use play::Player;

use rune_json::Value;
use std::path::{Component, Path, PathBuf};
use values::text;

/// A part of what a tool answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// Something to read.
    Text(String),
    /// A PNG.
    Picture(Vec<u8>),
}

/// What a tool answers, or why it can't, for the AI to read.
pub type Answer = Result<Vec<Block>, String>;

/// The tools, for the games in one folder.
pub struct Tools {
    /// The folder that nothing is written out of. It is a game, or has games in it.
    root: PathBuf,
    player: Player,
    /// The game that runs, if one does.
    session: Option<play::Session>,
}

impl Tools {
    /// The tools for a folder. The player is what runs a game.
    pub fn new(root: &Path, player: Player) -> Result<Tools, String> {
        let known = root.canonicalize();
        let root = known.map_err(|why| format!("can't open `{}`: {why}", root.display()))?;
        Ok(Tools { root, player, session: None })
    }

    /// Uses a tool by its name. There has to be one with it.
    pub fn call(&mut self, name: &str, given: &Value) -> Answer {
        let words = |it: String| vec![Block::Text(it)];
        match name {
            "search_docs" => docs::search(given).map(words),
            "read_docs" => docs::read(given).map(words),
            "create_game" => self.create_game(given).map(words),
            "check_game" => checks::check(&self.game(given)?).map(words),
            "format_code" => checks::format(self, given).map(words),
            "play_game" => self.play(given),
            "view_file" => sheets::view(self, given),
            "read_sprite" => sprites::read(self, given).map(words),
            "write_sprite" => sprites::write(self, given),
            "read_resource" => resources::read(self, given).map(words),
            "write_resource" => resources::write(self, given).map(words),
            _ => Err(format!("there is no tool `{name}`")),
        }
    }

    /// The folder of the game that is meant: the one that is named, or the only one there is.
    fn game(&self, given: &Value) -> Result<PathBuf, String> {
        if let Some(name) = text(given, "game") {
            let folder = self.place(name)?;
            if folder.join("main.gs").is_file() {
                return Ok(folder);
            }
            return Err(format!("`{name}` isn't a Lumen game, because it has no `main.gs`"));
        }
        if self.root.join("main.gs").is_file() {
            return Ok(self.root.clone());
        }
        let games = games(&self.root);
        match &games[..] {
            [only] => Ok(only.clone()),
            [] => Err("there is no game here: no folder has a `main.gs`. `create_game` makes one"
                .to_owned()),
            several => {
                let names: Vec<String> =
                    several.iter().map(|it| format!("`{}`", self.named(it))).collect();
                Err(format!("there are several games; say which `game`: {}", names.join(", ")))
            }
        }
    }

    /// How a place in the folder is written.
    pub fn named(&self, path: &Path) -> String {
        let inside = path.strip_prefix(&self.root).unwrap_or(path);
        let parts: Vec<_> = inside.iter().map(|it| it.to_string_lossy()).collect();
        if parts.is_empty() { ".".to_owned() } else { parts.join("/") }
    }

    /// Where a file or a folder is that was named. It has to be inside of the folder, also when a
    /// link leads elsewhere.
    fn place(&self, name: &str) -> Result<PathBuf, String> {
        let outside = || format!("`{name}` is outside of `{}`", self.root.display());
        let path = self.root.join(name);
        if path.components().any(|it| it == Component::ParentDir) {
            return Err(outside());
        }
        // What isn't there yet has a folder that may be.
        let there = path.ancestors().find_map(|it| it.canonicalize().ok());
        if there.is_some_and(|it| it.starts_with(&self.root)) { Ok(path) } else { Err(outside()) }
    }

    /// The file that is named with `path`: in the folder of the game that is meant, or from the top.
    pub fn file(&self, given: &Value) -> Result<PathBuf, String> {
        let name = text(given, "path").ok_or("`path` is missing")?;
        let own = self.place(name)?;
        if own.exists() && text(given, "game").is_none() {
            return Ok(own);
        }
        match self.game(given) {
            Ok(game) => self.place(&game.join(name).to_string_lossy()),
            Err(why) if text(given, "game").is_some() => Err(why),
            Err(_) => Ok(own),
        }
    }

    /// A file that is named beside another one: in the folder of its game, or from the top.
    fn beside(&self, other: &Path, name: &str) -> Result<PathBuf, String> {
        let game = other.ancestors().skip(1).find(|it| it.join("main.gs").is_file());
        let own = game.map(|it| it.join(name)).filter(|it| it.exists());
        match own {
            Some(it) => self.place(&it.to_string_lossy()),
            None => self.place(name),
        }
    }

    fn create_game(&self, given: &Value) -> Result<String, String> {
        use studio_core::Start;
        let name = text(given, "name").ok_or("`name` is missing")?;
        let start = match text(given, "start") {
            None | Some("empty") => Start::Empty,
            Some("player") => Start::Player,
            Some(other) => {
                return Err(format!("can't start with `{other}`; use `empty` or `player`"));
            }
        };
        let game = studio_core::new_game(&self.root, name, start)?;
        let name = self.named(&game);
        let project = studio_core::Project::open(&game)?;
        let mut said = format!("Created `{name}` with {} files:\n", project.files.len());
        for file in &project.files {
            said += &format!("\n- `{name}/{}`", file.path);
            if file.path.ends_with(".gs") {
                let program = std::fs::read_to_string(game.join(&file.path)).unwrap_or_default();
                said += &format!("\n\n```ghost\n{program}```\n");
            }
        }
        Ok(said)
    }

    fn play(&mut self, given: &Value) -> Answer {
        let goes_on = given.get("continue").and_then(Value::as_bool).unwrap_or(false);
        let steps = play::steps(given)?;
        let mut session = match self.session.take() {
            Some(session) if goes_on => session,
            _ if goes_on => {
                return Err("no game is running, so leave out `continue` to start one".to_owned());
            }
            _ => play::Session::start(&self.player, &self.game(given)?)?,
        };
        let (blocks, is_running) = session.play(&steps)?;
        self.session = is_running.then_some(session);
        Ok(blocks)
    }
}

/// The folders with a `main.gs` that are in a folder, not too deep.
fn games(root: &Path) -> Vec<PathBuf> {
    /// How deep a game can be, and how many are listed.
    const DEEPEST: usize = 3;
    const MOST: usize = 40;
    let (mut found, mut folders) = (Vec::new(), vec![(root.to_owned(), 0)]);
    while let Some((folder, deep)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let is_folder = entry.file_type().is_ok_and(|it| it.is_dir());
            if !is_folder || name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            let path = entry.path();
            if path.join("main.gs").is_file() {
                found.push(path);
            } else if deep + 1 < DEEPEST {
                folders.push((path, deep + 1));
            }
        }
        if found.len() >= MOST {
            break;
        }
    }
    found.sort();
    found
}
