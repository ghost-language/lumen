//! Makes the folder of a new game.

use std::fs;
use std::path::{Path, PathBuf};

/// What a new game starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// A scene with nothing in it.
    Empty,
    /// A scene with somebody to walk around with the arrow keys.
    Player,
}

impl Start {
    /// Every one, in the order they are offered.
    pub const ALL: [Start; 2] = [Start::Player, Start::Empty];

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Start::Empty => "Empty",
            Start::Player => "Player",
        }
    }

    /// What is in it.
    pub fn about(self) -> &'static str {
        match self {
            Start::Empty => "An empty scene",
            Start::Player => "A cat you move with the arrow keys",
        }
    }

    /// The file that somebody wants to see first: where the scene is made.
    pub fn first(self) -> &'static str {
        self.files()[0].0
    }

    /// What is made beside `main.gs`.
    fn files(self) -> &'static [(&'static str, &'static [u8])] {
        match self {
            Start::Empty => &[("scenes/start.gs", include_bytes!("../games/empty/start.gs"))],
            Start::Player => &[
                ("scenes/start.map", include_bytes!("../games/player/start.map")),
                ("scenes/start.gs", include_bytes!("../games/player/start.gs")),
                ("entities/player.gs", include_bytes!("../games/player/player.gs")),
                ("sprites/player.sprite", include_bytes!("../games/player/player.sprite")),
            ],
        }
    }
}

/// The program that a game begins with.
fn main_of(name: &str) -> String {
    // No name of a folder has a quote in it, and a backslash neither.
    format!(
        "import {{ game }} from \"lumen:scene\";\n\n\
        game.title = \"{name}\";\n\
        game.first = \"start\";\n"
    )
}

/// Why a game can't have this name, if it can't. It is the name of a folder on any system.
pub fn why_not(folder: &Path, name: &str) -> Option<String> {
    let name = name.trim();
    let wrong = |letter: &char| r#"/\:*?"<>|"#.contains(*letter) || letter.is_control();
    if name.is_empty() {
        return Some("enter a name".to_owned());
    }
    if let Some(letter) = name.chars().find(wrong) {
        return Some(format!("a name can't contain `{letter}`"));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Some("a name can't start or end with a dot".to_owned());
    }
    if folder.join(name).exists() {
        return Some(format!("`{name}` already exists in that folder"));
    }
    None
}

/// Makes a game in a folder, and answers where it is.
pub fn new_game(folder: &Path, name: &str, start: Start) -> Result<PathBuf, String> {
    if let Some(why) = why_not(folder, name) {
        return Err(why);
    }
    let game = folder.join(name.trim());
    let make = || {
        fs::create_dir_all(folder)?;
        // This fails if somebody else has made it since, so nothing is written over.
        fs::create_dir(&game)?;
        for (path, bytes) in start.files() {
            let path = game.join(path);
            fs::create_dir_all(path.parent().unwrap_or(&game))?;
            fs::write(path, bytes)?;
        }
        fs::write(game.join("main.gs"), main_of(name.trim()))
    };
    make().map_err(|why: std::io::Error| format!("can't create `{}`: {why}", game.display()))?;
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;

    #[test]
    fn makes_a_game_and_writes_over_nothing() {
        let folder = std::env::temp_dir().join(format!("lumen-new-{}", std::process::id()));
        for start in Start::ALL {
            let game = new_game(&folder, &format!(" {} game ", start.name()), start).unwrap();
            let project = Project::open(&game).unwrap();
            assert!(project.is_laid_out(), "{start:?}");
            let has = |path: &str| project.files.iter().any(|it| it.path == path);
            assert!(has("main.gs") && has(start.first()), "{start:?}");
        }
        let why = new_game(&folder, "Empty game", Start::Player).unwrap_err();
        assert_eq!(why, "`Empty game` already exists in that folder");
        let main = fs::read_to_string(folder.join("Empty game/main.gs")).unwrap();
        assert!(main.contains("game.title = \"Empty game\";"), "{main}");
        assert!(!folder.join("Empty game/entities").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn says_which_names_no_folder_can_have() {
        let why = |name| why_not(Path::new("/nowhere"), name);
        assert_eq!(why("Lamp & Moth 2"), None);
        assert_eq!(why("  ").unwrap(), "enter a name");
        assert_eq!(why("a/b").unwrap(), "a name can't contain `/`");
        assert_eq!(why("..").unwrap(), "a name can't start or end with a dot");
    }
}
