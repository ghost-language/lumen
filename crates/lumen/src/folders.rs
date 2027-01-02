//! Where a game has what: the folders with fixed names, and how something in them is found.
//!
//! A name is enough. `new Sprite("orc")` finds `sprites/enemies/orc.sprite`, whatever folder in
//! `sprites` it is in, so that folders are only for order and moving a file breaks nothing. Two
//! with one name need as much of their folders as tells them apart. A path with an ending, such
//! as `resources/orc.sprite`, is only ever the file that it names.

use crate::engine::Engine;
use ghost_lang::host::nearest;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The folders of a game.
pub const FOLDERS: [&str; 12] = [
    "scenes",
    "objects",
    "scripts",
    "sprites",
    "tilesets",
    "sounds",
    "music",
    "particles",
    "shaders",
    "fonts",
    "data",
    "documents",
];

/// Packs that somebody got elsewhere and takes things from, which aren't a part of the game.
pub const LIBRARY: &str = "library";

/// The folders of a game that nobody gets who plays it: its library, and what is written about it.
/// A game that isn't laid out in the folders above may call its own like that, and keeps them.
pub fn left_out(game: &Path) -> &'static [&'static str] {
    let has = |name: &str| game.join(name).is_dir();
    if has("scenes") || has("objects") {
        &[LIBRARY, "documents"]
    } else if game.join(LIBRARY).join(".gitignore").is_file() {
        &[LIBRARY]
    } else {
        &[]
    }
}

/// A kind of thing that a game asks for by its name.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Sought {
    /// What one is called in a message.
    pub what: &'static str,
    /// The folders that it can be in.
    pub folders: &'static [&'static str],
    /// What its files end with. If one thing has several, the first one counts.
    pub endings: &'static [&'static str],
}

/// What [`crate::sprite::Sprite`] is made of.
pub const SPRITES: Sought = Sought {
    what: "sprite",
    folders: &["sprites"],
    endings: &["sprite", "png", "gif", "jpg", "jpeg"],
};
/// Songs and sounds are both played by a `Source`.
pub const SOUNDS: Sought = Sought {
    what: "sound",
    folders: &["sounds", "music"],
    endings: &["sound", "song", "ogg", "wav", "mp3"],
};
/// Files of the particle editor.
pub const PARTICLES: Sought =
    Sought { what: "particles", folders: &["particles"], endings: &["particles"] };
/// Shaders in WGSL.
pub const SHADERS: Sought = Sought { what: "shader", folders: &["shaders"], endings: &["wgsl"] };
/// Fonts.
pub const FONTS: Sought =
    Sought { what: "font", folders: &["fonts"], endings: &["font", "ttf", "otf"] };
/// The map of a scene.
pub const MAPS: Sought = Sought { what: "map", folders: &["scenes"], endings: &["map"] };
/// The class of a scene.
pub const SCENES: Sought = Sought { what: "scene", folders: &["scenes"], endings: &["gs"] };
/// The class that an object of a map is made from.
pub const OBJECTS: Sought = Sought { what: "object", folders: &["objects"], endings: &["gs"] };

/// Why nothing was found.
#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    /// Nothing has that name. There may be one that is nearly called that.
    Nothing(Option<String>),
    /// Several do: their paths, from the game's folder.
    Several(Vec<String>),
}

impl Missing {
    /// What a report says about it, and what to do.
    pub fn words(&self, sought: &Sought, name: &str) -> (String, String) {
        let what = sought.what;
        let folders: Vec<String> = sought.folders.iter().map(|it| format!("`{it}`")).collect();
        let folders = folders.join(" and ");
        match self {
            Missing::Nothing(meant) => (
                format!("can't find the {what} `{name}`"),
                match meant {
                    Some(meant) => format!("did you mean `{meant}`?"),
                    None => {
                        let ending = sought.endings[0];
                        format!("Lumen looks for `{name}.{ending}` in {folders}")
                    }
                },
            ),
            Missing::Several(paths) => {
                let paths: Vec<String> = paths.iter().map(|path| format!("`{path}`")).collect();
                let message = format!("can't tell which {what} `{name}` is meant");
                let example = Path::new(name).file_name().unwrap_or_default().to_string_lossy();
                let help = format!(
                    "there are {}; write the folder too, as in `folder/{example}`",
                    paths.join(" and ")
                );
                (message, help)
            }
        }
    }
}

/// What was found before, by what was sought and its name.
#[derive(Debug, Default)]
pub struct Known(HashMap<(&'static str, String), PathBuf>);

impl Known {
    /// Forgets all of it, as files may have moved.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Finds something by its name.
pub fn find(engine: &Engine, sought: &Sought, name: &str) -> Result<PathBuf, Missing> {
    let key = (sought.what, name.to_owned());
    if let Some(path) = engine.known.borrow().0.get(&key) {
        return Ok(path.clone());
    }
    let path = find_in(&engine.folder, sought, name)?;
    engine.known.borrow_mut().0.insert(key, path.clone());
    Ok(path)
}

/// The same for what is sought by a path or a name, as the classes of `lumen:image` take it.
/// `None` is for what has to be taken as a path.
pub fn by_name(engine: &Engine, sought: &Sought, name: &str) -> Option<Result<PathBuf, Missing>> {
    let has_ending = Path::new(name).extension().is_some_and(|ending| {
        sought.endings.iter().any(|known| ending.eq_ignore_ascii_case(known))
    });
    if has_ending || name.is_empty() {
        return None;
    }
    let found = find(engine, sought, name);
    // A file may be called so without an ending, or with one that nobody knows.
    if found.is_err() && engine.folder.join(name).is_file() {
        return None;
    }
    // A game that has none of these folders is laid out in its own way.
    let has_folder = || sought.folders.iter().any(|it| engine.folder.join(it).is_dir());
    if found.is_err() && !has_folder() { None } else { Some(found) }
}

/// The same in the folder of a game that doesn't run.
pub fn find_in(folder: &Path, sought: &Sought, name: &str) -> Result<PathBuf, Missing> {
    let all = all(folder, sought);
    let is_at_end = |path: &str| path == name || path.ends_with(&format!("/{name}"));
    let mut found: Vec<(&String, &String)> = all.iter().filter(|(it, _)| is_at_end(it)).collect();
    if found.len() > 1 {
        // The whole path in its folder is always one that can be written.
        let whole = |it: &str| sought.folders.iter().any(|of| it == format!("{of}/{name}"));
        let exact: Vec<_> =
            found.iter().filter(|(it, _)| *it == name || whole(it)).copied().collect();
        if exact.len() == 1 {
            found = exact;
        }
    }
    match found[..] {
        [(_, file)] => Ok(folder.join(file)),
        [] => {
            let last = |it: &str| it.rsplit('/').next().unwrap_or_default().to_owned();
            // In another folder than the one that was written.
            if let Some(path) = all.keys().find(|it| last(it) == last(name)) {
                let within = path.split_once('/').map_or(path.as_str(), |(_, within)| within);
                return Err(Missing::Nothing(Some(within.to_owned())));
            }
            let names: Vec<String> = all.keys().map(|it| last(it)).collect();
            let meant = nearest(&last(name), names.iter().map(String::as_str));
            Err(Missing::Nothing(meant.map(str::to_owned)))
        }
        _ => Err(Missing::Several(found.into_iter().map(|(_, file)| file.clone()).collect())),
    }
}

/// Everything of a kind: each path from the game's folder without its ending, and the file.
fn all(folder: &Path, sought: &Sought) -> BTreeMap<String, String> {
    let mut all: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for within in sought.folders {
        for file in files(folder, within) {
            let Some((name, ending)) = file.rsplit_once('.') else { continue };
            let known = |it: &&str| ending.eq_ignore_ascii_case(it);
            let Some(rank) = sought.endings.iter().position(known) else { continue };
            let better = all.get(name).is_none_or(|it| rank < it.0);
            if better {
                all.insert(name.to_owned(), (rank, file));
            }
        }
    }
    all.into_iter().map(|(name, (_, file))| (name, file)).collect()
}

/// The files in one of the folders, and in those within it, by their paths from the game's.
fn files(folder: &Path, within: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut open = vec![within.to_owned()];
    while let Some(at) = open.pop() {
        // One that isn't there has nothing.
        for entry in std::fs::read_dir(folder.join(&at)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{at}/{name}");
            if kind.is_dir() {
                open.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// What the file of a class is called: `IronGate` is in `iron-gate.gs`.
pub fn file_name(class: &str) -> String {
    let letters: Vec<char> = class.chars().collect();
    let mut name = String::new();
    for (at, letter) in letters.iter().enumerate() {
        let before = at.checked_sub(1).map(|it| letters[it]);
        let begins_word = letter.is_uppercase()
            && before.is_some_and(|before| {
                let ends_short = letters.get(at + 1).is_some_and(|next| next.is_lowercase());
                before != '_' && (!before.is_uppercase() || ends_short)
            });
        if begins_word {
            name.push('-');
        }
        name.extend(letter.to_lowercase());
    }
    name
}

/// What the class in a file is called: the file `iron-gate` has `IronGate`.
pub fn class_name(file: &str) -> String {
    let words = file.split(['-', '_', ' ']).filter(|word| !word.is_empty());
    words
        .map(|word| {
            let mut letters = word.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect::<String>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        for file in files {
            let path = folder.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        folder
    }

    #[test]
    fn a_name_is_enough() {
        let folder = folder(
            "folders",
            &[
                "sprites/hero.sprite",
                "sprites/hero.png",
                "sprites/enemies/orc.sprite",
                "sprites/flowers/rose.sprite",
                "sprites/garden/rose.png",
                "sprites/lamp.sprite",
                "sprites/town/lamp.sprite",
                "sprites/notes.txt",
                "orcs/troll.sprite",
            ],
        );
        for (name, expected) in [
            ("hero", Ok("sprites/hero.sprite")),
            ("orc", Ok("sprites/enemies/orc.sprite")),
            ("enemies/orc", Ok("sprites/enemies/orc.sprite")),
            ("sprites/enemies/orc", Ok("sprites/enemies/orc.sprite")),
            ("flowers/rose", Ok("sprites/flowers/rose.sprite")),
            // The one that isn't in a folder can only be called that.
            ("lamp", Ok("sprites/lamp.sprite")),
            ("town/lamp", Ok("sprites/town/lamp.sprite")),
            (
                "rose",
                Err(Missing::Several(vec![
                    "sprites/flowers/rose.sprite".to_owned(),
                    "sprites/garden/rose.png".to_owned(),
                ])),
            ),
            ("ork", Err(Missing::Nothing(Some("orc".to_owned())))),
            ("troll", Err(Missing::Nothing(None))),
            ("notes", Err(Missing::Nothing(None))),
            ("nemies/orc", Err(Missing::Nothing(Some("enemies/orc".to_owned())))),
        ] {
            assert_eq!(
                find_in(&folder, &SPRITES, name),
                expected.map(|it| folder.join(it)),
                "{name}"
            );
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_class_and_its_file_have_one_name() {
        for (class, file) in [
            ("Orc", "orc"),
            ("IronGate", "iron-gate"),
            ("Level2", "level2"),
            ("NPC", "npc"),
            ("HTTPServer", "http-server"),
            ("ToolInHand", "tool-in-hand"),
        ] {
            assert_eq!(file_name(class), file);
        }
        for (file, class) in [("orc", "Orc"), ("iron-gate", "IronGate"), ("town_2", "Town2")] {
            assert_eq!(class_name(file), class);
        }
    }
}
