//! Puts files and folders somewhere else, or gives them another name, and finds what names them:
//! an import in a program, the tiles of a map, the picture of a tileset.

use std::fs;
use std::ops::Range;
use std::path::Path;

use crate::pack::{self, Pack};
use crate::{Edit, File, Kind, Project};

/// Files larger than this aren't looked through.
const MOST_READ: u64 = 4_000_000;

/// A file or a folder that gets another path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    /// Where it is, in the game's folder.
    pub from: String,
    /// Where it is to be.
    pub to: String,
}

impl Move {
    /// Where a file or a folder is after this, if it is another place.
    pub fn of(&self, path: &str) -> Option<String> {
        let rest = path.strip_prefix(&self.from)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", self.to))
    }

    fn after(&self, path: &str) -> String {
        self.of(path).unwrap_or_else(|| path.to_owned())
    }
}

/// How the parts of a file name others.
#[derive(Clone, Copy, PartialEq)]
enum Names {
    /// A program names what it loads from the game's folder on, and what it imports beside itself
    /// as well.
    Program,
    /// A map, a tileset and particles name what is beside them.
    Beside,
}

fn names_of(path: &str) -> Option<Names> {
    let file = File { path: path.to_owned(), kind: Kind::of(path), size: 0, changed: None };
    if file.kind == Kind::Code {
        return Some(Names::Program);
    }
    (file.is_map() || file.is_tiles() || file.is_particles()).then_some(Names::Beside)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |it| it.0)
}

/// Where a path leads that is counted from a folder, if it stays in the game.
fn leads_to(folder: &str, words: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in words.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// How a path is written that is counted from a folder.
pub fn written_from(folder: &str, path: &str) -> String {
    let folder: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let path: Vec<&str> = path.split('/').collect();
    let last = path.len() - 1;
    let same = folder.iter().zip(&path[..last]).take_while(|(one, other)| one == other).count();
    let up = std::iter::repeat_n("..", folder.len() - same);
    up.chain(path[same..].iter().copied()).collect::<Vec<_>>().join("/")
}

/// The texts between quotes, without the quotes, and whether each is the path of an import.
/// What is in a comment is none.
fn texts(text: &str) -> Vec<(Range<usize>, bool)> {
    let bytes = text.as_bytes();
    let (mut all, mut at, mut code) = (Vec::new(), 0, 0);
    while at < bytes.len() {
        let rest = &text.as_bytes()[at..];
        if rest.starts_with(b"//") {
            at += rest.iter().position(|it| *it == b'\n').unwrap_or(rest.len());
            code = at;
            continue;
        }
        if rest.starts_with(b"/*") {
            at = text[at..].find("*/").map_or(bytes.len(), |it| at + it + 2);
            code = at;
            continue;
        }
        let quote = bytes[at];
        if !matches!(quote, b'"' | b'\'' | b'`') {
            at += 1;
            continue;
        }
        let from = at + 1;
        let mut to = from;
        while to < bytes.len() && bytes[to] != quote && (quote == b'`' || bytes[to] != b'\n') {
            to += if bytes[to] == b'\\' { 2 } else { 1 };
        }
        let to = to.min(bytes.len());
        let before = text[code..at].trim_end();
        let word = before.rsplit(|it: char| !it.is_alphanumeric()).next().unwrap_or_default();
        if text.get(from..to).is_some() {
            all.push((from..to, matches!(word, "import" | "from")));
        }
        at = to + 1;
        code = at.min(bytes.len());
    }
    all
}

/// What has to be written differently in the text of a file once something has moved, which may be
/// the file itself. `file` is where it was. `is_there` says whether there was a file at a path.
pub fn edits_of(text: &str, file: &str, it: &Move, is_there: impl Fn(&str) -> bool) -> Vec<Edit> {
    let Some(names) = names_of(file) else { return Vec::new() };
    let now = it.after(file);
    let [own, own_now] = [folder_of(file), folder_of(&now)];
    let ending = if names == Names::Program { ".gs" } else { "" };
    let edit = |(range, is_import): (Range<usize>, bool)| {
        let old = &text[range.clone()];
        let is_path = !old.is_empty() && !old.starts_with('/') && !old.contains([':', '\\', '\n']);
        if !is_path {
            return None;
        }
        let ending = if is_import { ending } else { "" };
        // Which folders it can be counted from, and which those are afterwards.
        let folders: &[(&str, &str)] = match (names, is_import) {
            (Names::Beside, _) => &[(own, own_now)],
            (Names::Program, true) => &[(own, own_now), ("", "")],
            (Names::Program, false) => &[("", "")],
        };
        let found = folders.iter().find_map(|(was, is)| {
            let path = leads_to(was, &format!("{old}{ending}")).filter(|path| is_there(path))?;
            Some((written_from(is, &it.after(&path)), it.of(&path).is_some() || was != is))
        });
        let (path, _) = found.filter(|it| it.1)?;
        let path = path.strip_suffix(ending).unwrap_or(&path);
        let is_dotted = old.starts_with("./") && !path.starts_with("../");
        let new = if is_dotted { format!("./{path}") } else { path.to_owned() };
        // What only leads there in another way, such as `a/../b`, stays as somebody wrote it.
        let same = leads_to(own_now, &new) == leads_to(own_now, old) && own == own_now;
        (new != old && !same).then(|| Edit { file: now.clone(), range, old: old.to_owned(), new })
    };
    texts(text).into_iter().filter_map(edit).collect()
}

impl Project {
    /// What has to be written differently in the files of the game once something has moved. The
    /// edits are for afterwards.
    pub fn edits_after(&self, it: &Move) -> Vec<Edit> {
        let paths: std::collections::HashSet<&str> =
            self.files.iter().map(|it| it.path.as_str()).collect();
        let read = |file: &&File| names_of(&file.path).is_some() && file.size <= MOST_READ;
        let edits = |file: &File| {
            let bytes = fs::read(self.place(file)).unwrap_or_default();
            let text = pack::text_of(&file.path, bytes.clone()).unwrap_or_default();
            let mut edits = edits_of(&text, &file.path, it, |path| paths.contains(path));
            // What a file has inside goes with it, whatever else has that name.
            if let Some(about) = pack::about_of(&file.path) {
                let pack = Pack::read(&bytes, about).unwrap_or_default();
                edits.retain(|it| pack.get(&it.old).is_none());
            }
            edits
        };
        self.files.iter().filter(read).flat_map(edits).collect()
    }

    /// Whether something is at a path, a file or a folder.
    pub fn has(&self, path: &str) -> bool {
        self.folder.join(path).symlink_metadata().is_ok()
    }

    /// A path that nothing has yet: this one, or the same with a number, such as `hero-2.png`.
    pub fn free_path(&self, path: &str) -> String {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        // A name that begins with a dot is all name.
        let (stem, ending) = match name.rsplit_once('.').filter(|it| !it.0.is_empty()) {
            Some((stem, ending)) => (stem, format!(".{ending}")),
            None => (name, String::new()),
        };
        // The copy of `hero-2` is `hero-3`.
        let counted = stem.rsplit_once('-').and_then(|it| Some((it.0, it.1.parse::<u32>().ok()?)));
        let (own, first) = counted.unwrap_or((stem, 1));
        let folder = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let next = (first + 1..).map(|at| format!("{folder}{own}-{at}{ending}"));
        std::iter::once(path.to_owned()).chain(next).find(|it| !self.has(it)).unwrap_or_default()
    }

    /// Moves a file or a folder. What names it is another matter.
    pub fn put_elsewhere(&self, it: &Move) -> Result<(), String> {
        let [from, to] = [&it.from, &it.to].map(|path| self.folder.join(path));
        if it.to.starts_with(&format!("{}/", it.from)) {
            return Err(format!("`{}` can't go into itself", it.from));
        }
        // Where big and small letters are the same, a name can change only in those.
        let is_same =
            || from.canonicalize().ok().is_some_and(|it| to.canonicalize().ok() == Some(it));
        if self.has(&it.to) && !is_same() {
            return Err(format!("`{}` already exists", it.to));
        }
        let why = |why| format!("can't move `{}`: {why}", it.from);
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        fs::rename(&from, &to).map_err(why)
    }

    /// Copies a file or a folder to a path that is free.
    pub fn copy(&self, from: &str, to: &str) -> Result<(), String> {
        copy(&self.folder.join(from), &self.folder.join(to))
            .map_err(|why| format!("can't copy `{from}`: {why}"))
    }

    /// Takes a file or a folder from anywhere into one of the game's, under a name that is free.
    /// Answers its path.
    pub fn take_in(&self, from: &Path, folder: &str) -> Result<String, String> {
        let name = from.file_name().map(|it| it.to_string_lossy().into_owned());
        let name = name.ok_or_else(|| format!("`{}` can't be copied", from.display()))?;
        let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
        let path = self.free_path(&path);
        let to = self.folder.join(&path);
        if to.starts_with(from) {
            return Err(format!("`{}` can't go into itself", from.display()));
        }
        copy(from, &to).map_err(|why| format!("can't copy `{}`: {why}", from.display()))?;
        Ok(path)
    }

    /// Puts something back that was kept, at a path that is free. It isn't kept afterwards.
    pub fn put_back(&self, kept: &Path, path: &str) -> Result<(), String> {
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        let place = self.folder.join(path);
        let why = |why| format!("can't restore `{path}`: {why}");
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        if fs::rename(kept, &place).is_ok() {
            return Ok(());
        }
        // It is on another disk. What is left of it there does no harm.
        keep(kept, &place).map_err(why)?;
        _ = if kept.is_dir() { fs::remove_dir_all(kept) } else { fs::remove_file(kept) };
        Ok(())
    }

    /// Makes a file, and the folders that it is in. There is none at that path yet.
    pub fn make_file(&self, path: &str, text: &str) -> Result<(), String> {
        let place = self.folder.join(path);
        let why = |why| format!("can't create `{path}`: {why}");
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(why)?;
        }
        fs::write(place, text).map_err(why)
    }

    /// Makes a folder, and those that it is in.
    pub fn make_folder(&self, path: &str) -> Result<(), String> {
        if self.has(path) {
            return Err(format!("`{path}` already exists"));
        }
        fs::create_dir_all(self.folder.join(path))
            .map_err(|why| format!("can't create `{path}`: {why}"))
    }
}

/// Keeps a file or a folder in another place, with everything in it, or fails. On the same disk that
/// takes no room and no time, as it is the same file under a second name.
pub fn keep(from: &Path, to: &Path) -> std::io::Result<()> {
    let kind = from.symlink_metadata()?.file_type();
    if kind.is_symlink() {
        return link(from, to);
    }
    if !kind.is_dir() {
        return fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop));
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        keep(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

/// On Windows only an administrator makes links.
#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "it is a link"))
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        // A link isn't followed, as it may lead back to where it is.
        if !entry.file_type()?.is_symlink() {
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{self, Pack};

    const THERE: [&str; 8] = [
        "main.gs",
        "player.gs",
        "enemies/bat.gs",
        "enemies/wing.gs",
        "art/hero.png",
        "maps/town.map",
        "maps/ground.tiles",
        "maps/ground.png",
    ];

    /// The text of a file after something has moved.
    fn after(text: &str, file: &str, from: &str, to: &str) -> String {
        let it = Move { from: from.to_owned(), to: to.to_owned() };
        let mut text = text.to_owned();
        for edit in edits_of(&text.clone(), file, &it, |it| THERE.contains(&it)).iter().rev() {
            assert_eq!(text[edit.range.clone()], edit.old);
            text.replace_range(edit.range.clone(), &edit.new);
        }
        text
    }

    #[test]
    fn a_program_goes_on_naming_what_has_moved() {
        let main = "import { P } from \"./player\"; // \"player\"\nimport \"lumen:canvas\";\n\
                    let it = new Sprite('art/hero.png'); let words = \"player\";";
        assert_eq!(
            after(main, "main.gs", "player.gs", "hero.gs"),
            main.replacen("./player", "./hero", 1)
        );
        assert_eq!(
            after(main, "main.gs", "player.gs", "who/hero.gs"),
            main.replacen("./player", "./who/hero", 1)
        );
        let art = main.replace("art/hero.png", "pictures/hero.png");
        assert_eq!(after(main, "main.gs", "art", "pictures"), art);
        assert_eq!(after(main, "main.gs", "ar", "pictures"), main);
    }

    #[test]
    fn what_a_file_names_is_right_when_it_moves_itself() {
        let bat = "import { Wing } from \"wing\";\nimport { P } from \"../player\";\n\
                   import { M } from \"main\";\nnew Sprite(\"art/hero.png\");";
        assert_eq!(
            after(bat, "enemies/bat.gs", "enemies/bat.gs", "bat.gs"),
            bat.replace("\"wing", "\"enemies/wing").replace("../player", "player")
        );
        // They go together.
        assert_eq!(after(bat, "enemies/bat.gs", "enemies", "foes"), bat);
        assert_eq!(
            after(bat, "enemies/bat.gs", "enemies", "all/foes"),
            bat.replace("../player", "../../player")
        );
        let tiles = "{\"image\": \"ground.png\"}";
        let file = "maps/ground.tiles";
        assert_eq!(after(tiles, file, "maps", "places"), tiles);
        assert_eq!(
            after(tiles, file, file, "ground.tiles"),
            tiles.replace("ground", "maps/ground")
        );
        assert_eq!(
            after(tiles, file, "maps/ground.png", "art/ground.png"),
            tiles.replace("ground.png", "../art/ground.png")
        );
    }

    #[test]
    fn paths_are_written_from_a_folder() {
        assert_eq!(written_from("", "a/b.gs"), "a/b.gs");
        assert_eq!(written_from("a", "a/b.gs"), "b.gs");
        assert_eq!(written_from("a/c", "a/b.gs"), "../b.gs");
        assert_eq!(written_from("a/c", "d.gs"), "../../d.gs");
        // A folder with the name of the file itself is no way to it.
        assert_eq!(written_from("a/b.gs", "a/b.gs"), "../b.gs");
    }

    #[test]
    fn files_are_made_copied_and_moved() {
        let folder = std::env::temp_dir().join(format!("lumen-moves-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("art/old")).unwrap();
        fs::write(folder.join("main.gs"), "import \"enemies/bat\";").unwrap();
        fs::write(folder.join("art/hero.png"), "h").unwrap();
        fs::write(folder.join("art/old/hero.png"), "o").unwrap();
        // It has one tileset inside, and names another.
        let layers = |tiles: &str| format!("{{\"layers\": [{{\"tileset\": \"{tiles}\"}}]}}");
        let inside = vec![("tilesets/own.tiles".to_owned(), b"own".to_vec())];
        let packed = Pack { text: layers("../art/ground.tiles"), inside };
        fs::create_dir(folder.join("maps")).unwrap();
        fs::write(folder.join("maps/town.map"), packed.write(pack::MAP).unwrap()).unwrap();
        fs::write(folder.join("art/ground.tiles"), "{}").unwrap();
        let game = Project::open(&folder).unwrap();
        game.make_file("enemies/bat.gs", "").unwrap();
        assert_eq!(
            game.make_file("enemies/bat.gs", "").unwrap_err(),
            "`enemies/bat.gs` already exists"
        );
        assert_eq!(game.free_path("art/hero.png"), "art/hero-2.png");
        assert_eq!(game.free_path("art/new.png"), "art/new.png");
        game.copy("art", "art-2").unwrap();
        assert_eq!(game.free_path("art-2"), "art-3");
        assert_eq!(fs::read_to_string(folder.join("art-2/old/hero.png")).unwrap(), "o");
        assert_eq!(
            game.take_in(&folder.join("art/hero.png"), "art-2").unwrap(),
            "art-2/hero-2.png"
        );

        let game = Project::open(&folder).unwrap();
        let it = Move { from: "enemies".to_owned(), to: "foes".to_owned() };
        let edits = game.edits_after(&it);
        game.put_elsewhere(&it).unwrap();
        crate::write_edits(&folder, &edits).unwrap();
        assert_eq!(fs::read_to_string(folder.join("main.gs")).unwrap(), "import \"foes/bat\";");
        assert!(folder.join("foes/bat.gs").is_file() && !folder.join("enemies").exists());

        let it = Move { from: "art/ground.tiles".to_owned(), to: "maps/ground.tiles".to_owned() };
        crate::write_edits(&folder, &game.edits_after(&it)).unwrap();
        let bytes = fs::read(folder.join("maps/town.map")).unwrap();
        let packed = Pack::read(&bytes, pack::MAP).unwrap();
        assert_eq!(packed.text, layers("ground.tiles"));
        assert_eq!(packed.get("tilesets/own.tiles"), Some(&b"own"[..]));
        let into = |from: &str, to: &str| Move { from: from.to_owned(), to: to.to_owned() };
        assert!(game.put_elsewhere(&into("art", "art/old/art")).is_err());
        assert!(game.put_elsewhere(&into("art", "foes")).is_err());
        assert_eq!(game.free_path(".gitignore"), ".gitignore");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_kept_is_put_back_whole() {
        let folder = std::env::temp_dir().join(format!("lumen-kept-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("game/art/deep")).unwrap();
        fs::write(folder.join("game/main.gs"), "").unwrap();
        fs::write(folder.join("game/art/deep/hero.png"), "hero").unwrap();
        let game = Project::open(&folder.join("game")).unwrap();
        let (art, kept) = (folder.join("game/art"), folder.join("kept"));
        keep(&art, &kept).unwrap();
        assert_eq!(game.put_back(&kept, "art").unwrap_err(), "`art` already exists");
        fs::remove_dir_all(&art).unwrap();
        game.put_back(&kept, "art").unwrap();
        assert_eq!(fs::read_to_string(art.join("deep/hero.png")).unwrap(), "hero");
        assert!(!kept.exists() && keep(&folder.join("none"), &kept).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
