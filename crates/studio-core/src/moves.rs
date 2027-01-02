//! Puts files and folders somewhere else, or gives them another name, and finds what names them:
//! an import in a program, the tiles of a map, the picture of a tileset. A game that is laid out in the
//! folders of Lumen names most of it without a path, and a class like its file, so those change too.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::Path;

use ghost_lang::token::TokenKind;
use lumen::folders::{self, FONTS, MAPS, PARTICLES, SCENES, SHADERS, SOUNDS, SPRITES, Sought};

use crate::entities::tokens;
use crate::library::CREDITS;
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

/// The credits name what came from a pack, each on a line that starts with it.
fn edits_of_credits(text: &str, it: &Move, there: &HashSet<String>) -> Vec<Edit> {
    let (mut edits, mut at) = (Vec::new(), 0);
    for line in text.split_inclusive('\n') {
        let named = line.strip_prefix("- `").and_then(|it| it.split_once('`')).map(|it| it.0);
        if let Some(old) = named.filter(|old| there.contains(*old))
            && let Some(new) = it.of(old)
        {
            let range = at + 3..at + 3 + old.len();
            edits.push(Edit { file: it.after(CREDITS), range, old: old.to_owned(), new });
        }
        at += line.len();
    }
    edits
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
pub(crate) fn leads_to(folder: &str, words: &str) -> Option<String> {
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

/// The files that a program imports, by their paths in the game. Each can be counted from the folder of
/// the program or from that of the game, so both are here, whether they are there or not.
pub(crate) fn imports_of(text: &str, path: &str) -> Vec<String> {
    let imports = texts(text).into_iter().filter(|it| it.1).map(|it| &text[it.0]);
    let files = imports.filter(|it| !it.contains(':'));
    files
        .flat_map(|it| [folder_of(path), ""].map(|from| leads_to(from, &format!("{it}.gs"))))
        .flatten()
        .collect()
}

/// What has to be written differently in the text of a file once something has moved, which may be
/// the file itself. `file` is where it was, and `there` all files that there were.
pub fn edits_of(text: &str, file: &str, it: &Move, there: &HashSet<String>) -> Vec<Edit> {
    if file == CREDITS {
        return edits_of_credits(text, it, there);
    }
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
            let path =
                leads_to(was, &format!("{old}{ending}")).filter(|path| there.contains(path))?;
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
    let mut all: Vec<Edit> = texts(text).into_iter().filter_map(edit).collect();
    let mut add = |range: Range<usize>, new: String| {
        let old = text[range.clone()].to_owned();
        if old != new && all.iter().all(|it| it.range != range) {
            all.push(Edit { file: now.clone(), range, old, new });
        }
    };
    for (range, is_import) in texts(text) {
        let old = &text[range.clone()];
        let before = text[..range.start - 1].trim_end();
        if names == Names::Program && !is_import {
            let new = named_by(before).and_then(|sought| name_after(old, sought, it, there));
            new.into_iter().for_each(|new| add(range.clone(), new));
        }
    }
    let Some([old, new]) = classes_of(it) else { return all };
    if names == Names::Beside {
        // The kind of an object is the name of its class.
        let is_kind = |range: &Range<usize>| {
            text[range.clone()] == old && text[..range.start - 1].trim_end().ends_with("\"kind\":")
        };
        if it.from.starts_with("entities/") {
            texts(text)
                .into_iter()
                .map(|it| it.0)
                .filter(is_kind)
                .for_each(|it| add(it, new.clone()));
        }
    } else if file == it.from || imports_of(text, file).contains(&it.from) {
        names_in(text, &old).into_iter().for_each(|it| add(it, new.clone()));
    }
    all.sort_by_key(|it| it.range.start);
    all
}

/// What a program means with a string that comes after this: the name of a sprite or of a scene, as
/// the classes of Lumen take it.
fn named_by(before: &str) -> Option<&'static [&'static Sought]> {
    let is_word = |it: char| it.is_alphanumeric() || it == '_';
    if let Some(call) = before.strip_suffix('(') {
        let name = call.rsplit(|it| !is_word(it)).next()?;
        let before = call[..call.len() - name.len()].trim_end();
        return match name {
            "go" if before.ends_with('.') => Some(SCENE),
            _ if !before.ends_with("new") => None,
            "Sprite" | "Image" => Some(&[&SPRITES]),
            "Source" => Some(&[&SOUNDS]),
            "Particles" => Some(&[&PARTICLES]),
            "Shader" => Some(&[&SHADERS]),
            "Font" => Some(&[&FONTS]),
            "Tilemap" => Some(&[&MAPS]),
            _ => None,
        };
    }
    let line = before.strip_suffix('=')?.rsplit(['\n', ';', '{']).next()?.trim();
    if line.ends_with("game.first") {
        return Some(SCENE);
    }
    let field = line.strip_prefix("static ")?.split(':').next()?.trim();
    (field == "sprite").then_some(&[&SPRITES])
}

/// A scene is a map, a class, or both.
const SCENE: &[&Sought] = &[&MAPS, &SCENES];

/// How something is named once it has moved that a program names without its folder and its ending.
fn name_after(
    name: &str,
    sought: &[&Sought],
    it: &Move,
    there: &HashSet<String>,
) -> Option<String> {
    // Those that it can be, by their paths without the endings, and how early each ending counts.
    let mut found: BTreeMap<&str, (usize, &str)> = BTreeMap::new();
    let endings = sought.iter().flat_map(|of| of.endings.iter().map(move |ending| (of, ending)));
    for (rank, (of, ending)) in endings.enumerate() {
        for path in there {
            let Some((stem, own)) = path.rsplit_once('.') else { continue };
            let is_in = of.folders.iter().any(|it| stem.starts_with(&format!("{it}/")));
            let is_it = is_in && own.eq_ignore_ascii_case(ending);
            if is_it && (stem == name || stem.ends_with(&format!("/{name}"))) {
                let first = found.entry(stem).or_insert((rank, path));
                *first = (*first).min((rank, path));
            }
        }
    }
    let whole = |stem: &str| stem == name || stem.split_once('/').is_some_and(|it| it.1 == name);
    if found.len() > 1 {
        found.retain(|stem, _| whole(stem));
    }
    let [(_, path)] = found.into_values().collect::<Vec<_>>()[..] else { return None };
    let now = it.of(path)?;
    let (stem, _) = now.rsplit_once('.')?;
    let parts: Vec<&str> = stem.split('/').skip(1).collect();
    // As many folders as before, as those told it apart.
    let count = name.split('/').count().min(parts.len());
    Some(parts[parts.len() - count..].join("/"))
}

/// The class that is called like a file, before and after that has another name.
fn classes_of(it: &Move) -> Option<[String; 2]> {
    let is_class = |path: &str| {
        ["entities/", "scenes/", "scripts/"].iter().any(|folder| path.starts_with(folder))
    };
    let class = |path: &str| {
        let stem = path.rsplit('/').next()?.strip_suffix(".gs")?;
        is_class(path).then(|| folders::class_name(stem))
    };
    let [old, new] = [class(&it.from)?, class(&it.to)?];
    (old != new && !new.is_empty()).then_some([old, new])
}

/// Where a program has a name, and not that of a member.
fn names_in(text: &str, name: &str) -> Vec<Range<usize>> {
    let mut is_member = false;
    let mut all = Vec::new();
    for token in tokens(text) {
        if token.kind == TokenKind::Name && token.words == name && !is_member {
            all.push(token.at.clone());
        }
        is_member = token.kind == TokenKind::Dot;
    }
    all
}

impl Project {
    /// What has to be written differently in the files of the game once something has moved. The
    /// edits are for afterwards.
    pub fn edits_after(&self, it: &Move) -> Vec<Edit> {
        let paths: HashSet<String> = self.files.iter().map(|it| it.path.clone()).collect();
        let has_names = |path: &str| names_of(path).is_some() || path == CREDITS;
        let read = |file: &&File| has_names(&file.path) && file.size <= MOST_READ;
        let edits = |file: &File| {
            let bytes = fs::read(self.place(file)).unwrap_or_default();
            let text = pack::text_of(&file.path, bytes.clone()).unwrap_or_default();
            let mut edits = edits_of(&text, &file.path, it, &paths);
            // What a file has inside goes with it, whatever else has that name.
            if pack::is_pack(&file.path) {
                let pack = Pack::read(&bytes).unwrap_or_default();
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
        fs::create_dir_all(self.folder.join(folder))
            .map_err(|why| format!("can't create `{folder}`: {why}"))?;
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

    #[test]
    fn the_credits_know_where_something_went() {
        let text =
            "# Credits\n\n- `sprites/axe.sprite` from `Axe.png`\n- `sprites/b.png` from `b`\n";
        let it = Move { from: "sprites/axe.sprite".into(), to: "sprites/tools/ax.sprite".into() };
        let there = ["sprites/axe.sprite", "sprites/b.png"].map(str::to_owned).into();
        let edits = edits_of(text, CREDITS, &it, &there);
        assert_eq!(edits.len(), 1);
        assert_eq!((&text[edits[0].range.clone()], &*edits[0].new), (&*it.from, &*it.to));
    }
    use crate::pack::Pack;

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
        edited(text, file, &it, &THERE)
    }

    fn edited(text: &str, file: &str, it: &Move, there: &[&str]) -> String {
        let there = there.iter().map(|it| (*it).to_owned()).collect();
        let mut text = text.to_owned();
        for edit in edits_of(&text.clone(), file, it, &there).iter().rev() {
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
    fn what_is_named_without_a_path_gets_the_new_name() {
        let there = [
            "main.gs",
            "entities/orc.gs",
            "scenes/harbor.gs",
            "scenes/harbor.map",
            "scripts/patrol.gs",
            "sprites/orc.png",
            "sprites/orc.sprite",
            "sprites/old/orc.sprite",
            "sprites/old/hat.png",
            "sounds/orc.wav",
        ];
        let after = |text: &str, file: &str, from: &str, to: &str| {
            edited(text, file, &Move { from: from.to_owned(), to: to.to_owned() }, &there)
        };
        let main = "import { Orc } from \"./entities/orc\";\ngame.first = \"harbor\";\n\
            new Sprite(\"orc\"); new Sprite(\"old/orc\"); new Source(\"orc\"); new Orc(); // Orc\n\
            game.go(\"harbor\"); let hat = new Sprite(\"hat\"); scene.find(\"orc\"); it.Orc;\n";
        // The string that an entity is found by isn't the name of a sprite.
        let sprite = main.replace("Sprite(\"orc\")", "Sprite(\"ogre\")");
        assert_eq!(after(main, "main.gs", "sprites/orc.sprite", "sprites/ogre.sprite"), sprite);
        // The picture that a sprite writes isn't what is found by that name.
        assert_eq!(after(main, "main.gs", "sprites/orc.png", "sprites/ogre.png"), main);
        let old = main.replace("old/orc", "foes/orc");
        assert_eq!(after(main, "main.gs", "sprites/old", "sprites/foes"), old);
        let scene = main.replace("harbor", "port");
        assert_eq!(after(main, "main.gs", "scenes/harbor.map", "scenes/port.map"), scene);
        assert_eq!(after(main, "main.gs", "scenes/harbor.gs", "scenes/port.gs"), main);
        let class = main
            .replace("{ Orc }", "{ BigOrc }")
            .replace("entities/orc", "entities/big-orc")
            .replace("new Orc", "new BigOrc");
        assert_eq!(after(main, "main.gs", "entities/orc.gs", "entities/big-orc.gs"), class);

        let orc = "import { Patrol } from \"../scripts/patrol\";\nexport class Orc extends Entity {\n  \
            static sprite: string = \"orc\";\n  static of = Orc;\n  sprite = \"orc\";\n}\n";
        let own = orc.replace("Orc", "Ogre");
        assert_eq!(after(orc, "entities/orc.gs", "entities/orc.gs", "entities/ogre.gs"), own);
        let sprite = orc.replacen("= \"orc\"", "= \"ogre\"", 1);
        let moved = after(orc, "entities/orc.gs", "sprites/orc.sprite", "sprites/ogre.sprite");
        assert_eq!(moved, sprite);
        let script = orc.replace("Patrol", "Walk").replace("patrol", "walk");
        assert_eq!(after(orc, "entities/orc.gs", "scripts/patrol.gs", "scripts/walk.gs"), script);
        // Another class of that name is none of it.
        let other = "class Orc {}\n";
        assert_eq!(after(other, "main.gs", "entities/orc.gs", "entities/ogre.gs"), other);

        let map = "{\"objects\": [{\"name\": \"Orc\", \"kind\": \"Orc\"}, {\"kind\": \"Orca\"}]}";
        let moved = after(map, "scenes/harbor.map", "entities/orc.gs", "entities/ogre.gs");
        assert_eq!(moved, map.replace("\"kind\": \"Orc\"", "\"kind\": \"Ogre\""));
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
        fs::write(folder.join("maps/town.map"), packed.write().unwrap()).unwrap();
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
        let packed = Pack::read(&bytes).unwrap();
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
