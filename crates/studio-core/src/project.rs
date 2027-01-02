//! A game's folder, and what is in it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::library::{self, LIBRARY};
use crate::map::{MAP_ENDING, TILES_ENDING};
use crate::sprite::ENDING;

/// A folder with more files than this isn't a game, and listing them all takes too long.
const MOST_FILES: usize = 20_000;

/// Folders that hold what a tool made, not what somebody did.
const NOT_OURS: [&str; 3] = ["target", "node_modules", "dist"];

/// How the name of a file ends that says how particles look and move.
const PARTICLES: &str = "particles";
/// How a font ends that is drawn in the editor.
const PIXEL_FONT: &str = "font";

/// What a file is to a game, which decides how it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A Ghost program.
    Code,
    /// A picture, such as a sprite sheet.
    Picture,
    /// A sound or a piece of music.
    Sound,
    /// Data that a game reads, such as a map.
    Data,
    /// Anything else.
    Other,
}

impl Kind {
    /// Every kind, in the order they are listed.
    pub const ALL: [Kind; 5] = [Kind::Code, Kind::Picture, Kind::Sound, Kind::Data, Kind::Other];

    /// The kind of a file, going by its name.
    pub fn of(name: &str) -> Kind {
        let end = name.rsplit_once('.').map(|(_, end)| end.to_ascii_lowercase());
        match end.as_deref() {
            Some("gs") => Kind::Code,
            Some("png" | "jpg" | "jpeg" | "gif" | "sprite") => Kind::Picture,
            Some("wav" | "ogg" | "mp3" | "sound" | "song") => Kind::Sound,
            Some("json" | "tmj" | MAP_ENDING | TILES_ENDING | PARTICLES | PIXEL_FONT) => Kind::Data,
            _ => Kind::Other,
        }
    }

    /// What several files of this kind are called.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Code => "Code",
            Kind::Picture => "Images",
            Kind::Sound => "Sounds",
            Kind::Data => "Data",
            Kind::Other => "Other",
        }
    }
}

/// A file of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Where it is in the project's folder, with `/` between the parts on every system.
    pub path: String,
    /// What it is.
    pub kind: Kind,
    /// How many bytes it has.
    pub size: u64,
    /// When it was changed last, if the system knows.
    pub changed: Option<SystemTime>,
}

impl File {
    /// Its name, without the folders it is in.
    pub fn name(&self) -> &str {
        self.path.rsplit_once('/').map_or(&self.path, |(_, name)| name)
    }

    /// The folder it is in, which is empty for the project's own.
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    /// What it is called, more exactly than its kind.
    pub fn what(&self) -> &'static str {
        let end = self.name().rsplit_once('.').map(|(_, end)| end.to_ascii_lowercase());
        match (self.kind, end.as_deref()) {
            (Kind::Code, _) => "Ghost code",
            (Kind::Picture, Some(ENDING)) => "Sprite",
            (Kind::Picture, _) => "Image",
            (Kind::Sound, Some("song")) => "Song",
            (Kind::Sound, Some("sound")) => "Sound Effect",
            (Kind::Sound, _) => "Sound",
            (Kind::Data, Some(MAP_ENDING)) => "Map",
            (Kind::Data, Some(TILES_ENDING)) => "Tileset",
            (Kind::Data, Some(PARTICLES)) => "Particles",
            (Kind::Data, Some(PIXEL_FONT)) => "Pixel Font",
            (Kind::Data, _) => "Data",
            (Kind::Other, Some("md" | "markdown")) => "Markdown",
            (Kind::Other, Some("wgsl" | "glsl")) => "Shader",
            (Kind::Other, Some("ttf" | "otf")) => "Font",
            (Kind::Other, _) => "File",
        }
    }

    /// Whether it is a sprite with its layers and frames.
    pub fn is_sprite(&self) -> bool {
        self.what() == "Sprite"
    }

    /// Whether it is a song, or a sound that is made of notes.
    pub fn is_song(&self) -> bool {
        matches!(self.what(), "Song" | "Sound Effect")
    }

    /// Whether it is a map.
    pub fn is_map(&self) -> bool {
        self.what() == "Map"
    }

    /// Whether it says what is known of the tiles in a picture.
    pub fn is_tiles(&self) -> bool {
        self.what() == "Tileset"
    }

    /// Whether it says how particles look and move.
    pub fn is_particles(&self) -> bool {
        self.what() == "Particles"
    }

    /// Whether it is a PNG, which can be drawn on as well.
    pub fn is_png(&self) -> bool {
        self.kind == Kind::Picture && self.path.to_ascii_lowercase().ends_with(".png")
    }

    /// Whether it is a font that is drawn in the editor.
    pub fn is_pixel_font(&self) -> bool {
        self.what() == "Pixel Font"
    }

    /// Whether it is a font that a game can write with.
    pub fn is_font(&self) -> bool {
        self.what() == "Font"
    }

    /// Whether it is Markdown, which is shown as a page.
    pub fn is_page(&self) -> bool {
        self.what() == "Markdown"
    }

    /// How big it is, for somebody to read.
    pub fn size(&self) -> String {
        size_words(self.size)
    }
}

/// How big something is, for somebody to read.
pub fn size_words(bytes: u64) -> String {
    match bytes {
        1 => "1 byte".to_owned(),
        0..1000 => format!("{bytes} bytes"),
        1000..1_000_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// A game that is open. Its folder is all there is to it.
#[derive(Clone, Debug)]
pub struct Project {
    /// The folder, as an absolute path.
    pub folder: PathBuf,
    /// The folder's name.
    pub name: String,
    /// Its files: `main.gs` first, then by kind and path.
    pub files: Vec<File>,
    /// Its folders, empty ones too, in no order.
    pub folders: Vec<String>,
    /// Whether its folder `library` is for packs, and not a part of the game.
    pub has_library: bool,
}

impl Project {
    /// Opens a folder, or says in a sentence why it can't.
    pub fn open(folder: &Path) -> Result<Project, String> {
        let shown = folder.display();
        let folder = folder.canonicalize().map_err(|why| format!("can't open `{shown}`: {why}"))?;
        if !folder.join("main.gs").is_file() {
            return Err(format!("`{shown}` isn't a Lumen game, because it has no `main.gs`"));
        }
        let (mut files, mut inside) = (Vec::new(), Vec::new());
        // A pack can have thousands of files, and none of them is a part of the game.
        let has_library = lumen::folders::left_out(&folder).contains(&LIBRARY);
        let mut folders = vec![(folder.clone(), String::new())];
        while let Some((from, before)) = folders.pop() {
            // One that can't be read is left out, rather than all the others with it.
            let Ok(entries) = fs::read_dir(&from) else { continue };
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else { continue };
                // A link isn't followed, as it may lead back to where it is.
                let Ok(about) = entry.metadata() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let path = format!("{before}{name}");
                if about.is_dir() && !NOT_OURS.contains(&&*name) {
                    if !has_library || !library::is_pack(&path) {
                        folders.push((entry.path(), format!("{path}/")));
                    }
                    inside.push(path);
                } else if about.is_file() {
                    let (kind, changed) = (Kind::of(&name), about.modified().ok());
                    files.push(File { path, kind, size: about.len(), changed });
                }
            }
            if files.len() > MOST_FILES {
                return Err(format!("`{shown}` has more than {MOST_FILES} files"));
            }
        }
        files.sort_by_cached_key(|file| {
            (file.kind, file.path != "main.gs", file.path.to_lowercase(), file.path.clone())
        });
        let name =
            folder.file_name().map_or_else(|| shown.to_string(), |name| name.display().to_string());
        Ok(Project { folder, name, files, folders: inside, has_library })
    }

    /// Whether a path is the folder of a pack.
    pub fn is_pack(&self, path: &str) -> bool {
        self.has_library && library::is_pack(path)
    }

    /// The programs, maps, sheets and particles that name a file, each with the first line that does,
    /// from 1.
    pub fn uses(&self, file: &File) -> Vec<(File, usize)> {
        let can = |it: &&File| {
            let has_names =
                it.kind == Kind::Code || it.is_map() || it.is_tiles() || it.is_particles();
            has_names && it.size <= MOST_READ && it.path != file.path
        };
        let used = |it: &File| {
            let text = fs::read_to_string(self.place(it)).ok()?;
            Some((it.clone(), line_naming(&text, &file.path)?))
        };
        self.files.iter().filter(can).filter_map(used).collect()
    }

    /// Where a file of it is on the disk.
    pub fn place(&self, file: &File) -> PathBuf {
        self.folder.join(&file.path)
    }

    /// The file that a link in another one leads to, such as `../art/hero.png#top`.
    pub fn linked(&self, from: &File, link: &str) -> Option<&File> {
        let link = link.split(['#', '?']).next().unwrap_or_default().replace("%20", " ");
        // A link that starts with `/` starts in the game's folder, as it does on a website.
        let folder = if link.starts_with('/') { "" } else { from.folder() };
        let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
        for part in link.split('/') {
            match part {
                "" | "." => {}
                // It leads out of the game.
                ".." => drop(parts.pop()?),
                _ => parts.push(part),
            }
        }
        let path = parts.join("/");
        self.files.iter().find(|file| file.path == path)
    }
}

/// Files larger than this aren't searched.
const MOST_READ: u64 = 4_000_000;

/// The first line of a text with a string that names a file. A program is named without its
/// ending, and anything can be named without its folder.
fn line_naming(text: &str, path: &str) -> Option<usize> {
    let is_code = Kind::of(path) == Kind::Code;
    let path = if is_code { path.rsplit_once('.').map_or(path, |it| it.0) } else { path };
    let names = |words: &str| {
        let words = words.trim_start_matches("./").trim_start_matches("../");
        let rest = path.strip_suffix(words);
        !words.is_empty() && rest.is_some_and(|it| it.is_empty() || it.ends_with('/'))
    };
    let has = |line: &str| {
        // Every second part is between quotes.
        ['"', '\'', '`'].iter().any(|quote| line.split(*quote).skip(1).step_by(2).any(names))
    };
    let mut lines = text.lines().enumerate();
    let found = lines.find(|(_, it)| {
        let is_import = it.trim_start().starts_with("import") || it.contains(" from ");
        (!is_code || is_import) && !it.trim_start().starts_with("//") && has(it)
    });
    found.map(|(at, _)| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_with_its_folder_or_without() {
        let text = "// 'hero.png'\nlet it = new Sprite('art/hero.png');\nimport { a } from \"./player\";\n";
        assert_eq!(line_naming(text, "art/hero.png"), Some(2));
        assert_eq!(line_naming("\"image\": \"hero.png\"", "art/hero.png"), Some(1));
        assert_eq!(line_naming("\"o.png\"", "art/hero.png"), None);
        assert_eq!(line_naming(text, "player.gs"), Some(3));
        assert_eq!(line_naming("let it = \"player\";", "player.gs"), None);
    }

    /// A folder that is there for one test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, files: &[&str]) -> Folder {
            let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
            for file in files {
                let path = folder.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, "12345").unwrap();
            }
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn paths(files: &[File]) -> Vec<&str> {
        files.iter().map(|file| &*file.path).collect()
    }

    #[test]
    fn lists_a_games_files_by_kind_with_main_first() {
        let names = [
            "world.gs",
            "main.gs",
            "Battle.gs",
            "resources/hero.PNG",
            "resources/hit.wav",
            "maps/town.json",
            "README.md",
        ];
        let folder = Folder::new("lists", &names);
        let project = Project::open(&folder.0).unwrap();
        let listed = [
            "main.gs",
            "Battle.gs",
            "world.gs",
            "resources/hero.PNG",
            "resources/hit.wav",
            "maps/town.json",
            "README.md",
        ];
        assert_eq!(paths(&project.files), listed);
        assert_eq!(project.files[3].kind, Kind::Picture);
        assert_eq!(project.files[3].name(), "hero.PNG");
        assert_eq!(project.files[3].folder(), "resources");
        assert_eq!(project.files[0].folder(), "");
        assert_eq!(project.files[0].size, 5);
        assert!(project.place(&project.files[3]).is_file());
    }

    #[test]
    fn leaves_out_what_is_hidden_or_made_by_a_tool() {
        let names = ["main.gs", ".git/config", ".DS_Store", "target/debug/game.gs", "dist/a.gs"];
        let folder = Folder::new("leaves", &names);
        assert_eq!(paths(&Project::open(&folder.0).unwrap().files), ["main.gs"]);
    }

    #[test]
    fn says_why_a_folder_is_not_a_game() {
        let folder = Folder::new("not", &["notes.txt"]);
        let why = Project::open(&folder.0).unwrap_err();
        assert!(why.ends_with("because it has no `main.gs`"), "{why}");
        let why = Project::open(&folder.0.join("nowhere")).unwrap_err();
        assert!(why.starts_with("can't open `"), "{why}");
    }

    #[test]
    fn follows_links_between_files_but_not_out_of_the_game() {
        let folder = Folder::new("links", &["main.gs", "docs/a.md", "art/my hero.png"]);
        let project = Project::open(&folder.0).unwrap();
        let from = |path: &str| project.files.iter().find(|file| file.path == path).unwrap();
        let linked = |at, link| project.linked(from(at), link).map(|file| &*file.path);
        assert_eq!(linked("docs/a.md", "../art/my%20hero.png?raw=1"), Some("art/my hero.png"));
        assert_eq!(linked("docs/a.md", "./a.md#top"), Some("docs/a.md"));
        assert_eq!(linked("docs/a.md", "/main.gs"), Some("main.gs"));
        assert_eq!(linked("main.gs", "docs/a.md"), Some("docs/a.md"));
        assert_eq!(linked("docs/a.md", "../../main.gs"), None);
        assert_eq!(linked("docs/a.md", "https://example.com/main.gs"), None);
        assert_eq!(linked("docs/a.md", "#top"), None);
    }

    #[test]
    fn writes_sizes_for_people() {
        let file = |size| File { path: String::new(), kind: Kind::Other, size, changed: None };
        let size = |bytes| file(bytes).size();
        assert_eq!(
            [size(1), size(999), size(1500), size(2_340_000)],
            ["1 byte", "999 bytes", "1.5 kB", "2.3 MB"]
        );
    }
}
