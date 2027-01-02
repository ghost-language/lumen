//! A game as what it is made of, rather than as folders: its scenes, its entities, its sprites.
//!
//! The groups are the folders that `lumen::folders` has, always the same and in the same order.
//! What belongs together is one resource, such as the map of a scene and its class. Below it there
//! is what it uses: the sprite and the scripts of an entity, the entities of a scene. All of it
//! is read from the files, so nothing has to be kept in step with them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use lumen::folders::{self, ENTITIES, FONTS, PARTICLES, SHADERS, SOUNDS, SPRITES, Sought};

use crate::entities::Entity;
use crate::library::{self, LIBRARY};
use crate::map::{MAP_ENDING, TILES_ENDING};
use crate::moves::{imports_of, leads_to};
use crate::{File, Kind, Project, folders_of};

/// The group of all that is in none of the folders. No folder of a game can be called this.
pub const OTHER: &str = "/other";

/// The resources of one kind.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    /// The folder they are in.
    pub folder: &'static str,
    /// What they are called.
    pub title: &'static str,
    /// What one of them is called.
    pub one: &'static str,
    /// The endings that are left out, as the group says them already.
    endings: &'static [&'static str],
}

const fn group(
    folder: &'static str,
    title: &'static str,
    one: &'static str,
    endings: &'static [&'static str],
) -> Group {
    Group { folder, title, one, endings }
}

/// All of them, in the order that they are shown in.
pub const GROUPS: [Group; 13] = [
    group("scenes", "Scenes", "Scene", &[MAP_ENDING, "gs"]),
    group("entities", "Entities", "Entity", ENTITIES.endings),
    group("scripts", "Scripts", "Script", &["gs"]),
    group("sprites", "Sprites", "Sprite", SPRITES.endings),
    group("tilesets", "Tilesets", "Tileset", &[TILES_ENDING, "png"]),
    group("sounds", "Sounds", "Sound", SOUNDS.endings),
    group("music", "Music", "Song", SOUNDS.endings),
    group("particles", "Particles", "Particles", PARTICLES.endings),
    group("shaders", "Shaders", "Shader", SHADERS.endings),
    group("fonts", "Fonts", "Font", FONTS.endings),
    group("data", "Data", "Data", &[]),
    group("documents", "Documents", "Document", &["md"]),
    group(LIBRARY, "Library", "Pack", &[]),
];

/// The group that something at a path is in, or that is the folder there.
pub fn group_of(path: &str) -> Option<&'static Group> {
    let first = path.split('/').next()?;
    GROUPS.iter().find(|it| it.folder == first)
}

/// Whether a path is the folder of a group, which is always there.
pub fn is_group(path: &str) -> bool {
    path == OTHER || GROUPS.iter().any(|it| it.folder == path)
}

/// What the resources use of each other, by the paths of their first files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Links {
    /// The files that each uses.
    pub uses: BTreeMap<String, Vec<String>>,
    /// The name of the scene that the game begins with.
    pub first: Option<String>,
}

/// What a map has of other files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnMap {
    /// The kinds of its objects.
    pub kinds: BTreeSet<String>,
    /// The tilesets that are beside it, by their paths from the folder of the game.
    pub tiles: BTreeSet<String>,
}

/// A row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// The title of a group.
    Group {
        /// Which one.
        group: &'static Group,
        /// Whether there is nothing in it.
        is_empty: bool,
        /// Whether what is in it is shown.
        is_open: bool,
    },
    /// The title over all that is in none of the groups.
    Other {
        /// Whether what is in it is shown.
        is_open: bool,
    },
    /// A folder that somebody made in a group, or beside them.
    Folder {
        /// Where it is in the game.
        path: String,
        /// How far in it is: 1 in a group, and one more for each folder there.
        depth: usize,
        /// Whether what is in it is shown.
        is_open: bool,
    },
    /// A pack in the library, which is opened as one.
    Pack {
        /// Its folder.
        path: String,
    },
    /// A resource.
    Resource {
        /// The file that is opened for it.
        file: File,
        /// What it is called, which is how the game finds it.
        name: String,
        /// How far in it is: 1 in a group, one more for each folder there, and 0 beside the groups.
        depth: usize,
        /// Whether what it uses is shown. `None` if it uses nothing.
        is_open: Option<bool>,
    },
    /// A resource that the one above uses.
    Used {
        /// Its file.
        file: File,
        /// What it is called.
        name: String,
        /// The resource that uses it.
        of: String,
        /// How far in it is: 1 in a group, and one more for each folder there.
        depth: usize,
    },
}

/// The path without its ending, and that.
fn parts(path: &str) -> (&str, &str) {
    let name = path.rfind('/').map_or(0, |at| at + 1);
    match path[name..].rfind('.') {
        Some(at) if at > 0 => (&path[..name + at], &path[name + at + 1..]),
        _ => (path, ""),
    }
}

/// What a file is together with, by what the files of a group end with: the first is the one that
/// is opened.
fn together(path: &str) -> &'static [&'static str] {
    match path.split('/').next() {
        Some("scenes") => &[MAP_ENDING, "gs"],
        // The sprite writes the picture, and so there is one more.
        Some("sprites") => &["sprite", "png"],
        Some("tilesets") => &[TILES_ENDING, "png"],
        _ => &[],
    }
}

/// What a resource is called that has this file, in its group.
pub fn name_of(path: &str) -> String {
    let (stem, ending) = parts(path);
    let name = stem.rsplit('/').next().unwrap_or(stem);
    let Some(group) = group_of(path) else {
        return path.rsplit('/').next().unwrap_or(path).to_owned();
    };
    if !group.endings.iter().any(|it| ending.eq_ignore_ascii_case(it)) {
        return path.rsplit('/').next().unwrap_or(path).to_owned();
    }
    // An object of a map says the class.
    if group.folder == "entities" { folders::class_name(name) } else { name.to_owned() }
}

impl Project {
    /// Whether the game is laid out in the folders that Lumen knows. A game from before may have a
    /// folder that only has the name of one, and most of its files elsewhere.
    pub fn is_laid_out(&self) -> bool {
        let is_part = |it: &&File| it.kind != Kind::Other && it.path != "main.gs";
        let (inside, outside): (Vec<&File>, Vec<&File>) =
            self.files.iter().filter(is_part).partition(|it| group_of(&it.path).is_some());
        let has_scenes = self.folders.iter().any(|it| it == "scenes" || it == "entities");
        has_scenes && outside.len() <= inside.len()
    }

    /// All files of the resource that one belongs to, and first the one that is opened for it.
    pub fn parts_of(&self, path: &str) -> Vec<String> {
        let (stem, ending) = parts(path);
        let known = together(path);
        if !known.iter().any(|it| ending.eq_ignore_ascii_case(it)) {
            return vec![path.to_owned()];
        }
        let all = known.iter().filter_map(|ending| {
            let is_it = |it: &&File| {
                let (own, its) = parts(&it.path);
                own == stem && its.eq_ignore_ascii_case(ending)
            };
            self.files.iter().find(is_it).map(|it| it.path.clone())
        });
        let all: Vec<String> = all.collect();
        if all.iter().any(|it| it == path) { all } else { vec![path.to_owned()] }
    }

    /// The rows of the list, given what is open: folders, groups and resources, by their paths.
    pub fn resources(&self, open: &HashSet<String>, links: &Links) -> Vec<Part> {
        let files: HashMap<&str, &File> =
            self.files.iter().map(|it| (it.path.as_str(), it)).collect();
        // Small letters are enough here, as that only hides a file under another.
        let has: HashSet<String> = self.files.iter().map(|it| it.path.to_lowercase()).collect();
        let is_first = |path: &str| {
            let (stem, ending) = parts(path);
            let known = together(path);
            let at = known.iter().position(|it| ending.eq_ignore_ascii_case(it));
            let before = known.iter().take(at.unwrap_or(0));
            before.into_iter().all(|it| !has.contains(&format!("{stem}.{it}").to_lowercase()))
        };
        let list = List { open, links, files: &files };
        let mut rows = Vec::new();
        if let Some(main) = files.get("main.gs") {
            let (file, name) = ((*main).clone(), "main".to_owned());
            rows.push(Part::Resource { file, name, depth: 0, is_open: None });
        }
        for group in &GROUPS {
            let within = format!("{}/", group.folder);
            let all = self.files.iter().filter(|it| it.path.starts_with(&within));
            let all: Vec<&File> = all.filter(|it| is_first(&it.path)).collect();
            let is_open = open.contains(group.folder);
            let is_empty = if group.folder == LIBRARY {
                !self.folders.iter().any(|it| library::is_pack(it))
            } else {
                all.is_empty()
            };
            rows.push(Part::Group { group, is_empty, is_open });
            if !is_open {
                continue;
            }
            let folders = self.folders.iter().filter(|it| it.starts_with(&within));
            list.add(&mut rows, folders, all, 1);
        }
        let is_other = |path: &str| path != "main.gs" && group_of(path).is_none();
        let others: Vec<&File> = self.files.iter().filter(|it| is_other(&it.path)).collect();
        if !others.is_empty() {
            let is_open = open.contains(OTHER);
            rows.push(Part::Other { is_open });
            if is_open {
                let folders = self.folders.iter().filter(|it| is_other(it));
                list.add(&mut rows, folders, others, 0);
            }
        }
        rows
    }
}

/// What is needed to list a group.
struct List<'a> {
    open: &'a HashSet<String>,
    links: &'a Links,
    /// All files of the game by their paths.
    files: &'a HashMap<&'a str, &'a File>,
}

impl List<'_> {
    /// Adds the rows of a group, whose folders are this deep in the game.
    fn add<'a>(
        &self,
        rows: &mut Vec<Part>,
        folders: impl Iterator<Item = &'a String>,
        files: Vec<&'a File>,
        from: usize,
    ) {
        let &List { open, links, files: known } = self;
        let is_shown = |path: &str| folders_of(path).skip(from).all(|folder| open.contains(folder));
        let mut names: HashMap<(&str, String), usize> = HashMap::new();
        for it in &files {
            *names.entry((it.folder(), name_of(&it.path))).or_default() += 1;
        }
        // Where it goes in the list, its path, and the file if it is no folder.
        type Row<'a> = (Vec<(bool, String)>, String, Option<&'a File>);
        let mut all: Vec<Row> = Vec::new();
        for folder in folders.filter(|it| is_shown(it)) {
            all.push((in_order(folder, true), folder.clone(), None));
        }
        for file in files.into_iter().filter(|it| is_shown(&it.path)) {
            all.push((in_order(&file.path, false), file.path.clone(), Some(file)));
        }
        all.sort_by(|one, other| (&one.0, &one.1).cmp(&(&other.0, &other.1)));
        for (_, path, file) in all {
            let depth = folders_of(&path).count() - from + 1;
            let Some(file) = file else {
                let is_open = open.contains(&path);
                rows.push(if library::is_pack(&path) {
                    Part::Pack { path }
                } else {
                    Part::Folder { path, depth, is_open }
                });
                continue;
            };
            let mut name = name_of(&path);
            // Two that only end differently would look the same.
            if names.get(&(file.folder(), name.clone())).is_some_and(|it| *it > 1) {
                file.name().clone_into(&mut name);
            }
            let used = links.uses.get(&path).into_iter().flatten();
            let mut used: Vec<&File> =
                used.filter_map(|it| known.get(it.as_str()).copied()).collect();
            // The class of a scene is a part of it, but somebody has to get to it.
            let own = format!("{}.gs", parts(&path).0);
            let own = known.get(own.as_str()).filter(|it| file.is_map() && it.path != path);
            used.splice(0..0, own.copied());
            let is_open = (!used.is_empty()).then(|| open.contains(&path));
            rows.push(Part::Resource { file: file.clone(), name, depth, is_open });
            if is_open != Some(true) {
                continue;
            }
            for it in used {
                let is_own = own.is_some_and(|own| own.path == it.path);
                let name = if is_own { it.name().to_owned() } else { name_of(&it.path) };
                let depth = depth + 1;
                rows.push(Part::Used { file: it.clone(), name, of: path.clone(), depth });
            }
        }
    }
}

/// What a path is sorted by: folders come before files, and both by their names.
fn in_order(path: &str, is_folder: bool) -> Vec<(bool, String)> {
    let count = path.split('/').count();
    let part = |(at, name): (usize, &str)| (at + 1 == count && !is_folder, name.to_lowercase());
    path.split('/').enumerate().map(part).collect()
}

/// What the resources of a game use of each other, as its programs and maps say.
pub fn links(
    programs: &BTreeMap<String, String>,
    entities: &[Entity],
    maps: &BTreeMap<String, OnMap>,
) -> Links {
    let mut uses: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let kind = |name: &str| entities.iter().find(|it| it.name == name).map(|it| it.path.clone());
    for (path, map) in maps.iter().filter(|it| it.0.starts_with("scenes/")) {
        let all = map.kinds.iter().filter_map(|it| kind(it)).chain(map.tiles.iter().cloned());
        uses.insert(path.clone(), all.collect());
    }
    for (path, text) in programs {
        let is_scene = path.starts_with("scenes/");
        if !is_scene && !path.starts_with("entities/") {
            continue;
        }
        // What a scene with a map uses is under that.
        let map = format!("{}.{MAP_ENDING}", parts(path).0);
        let own = if maps.contains_key(&map) { map } else { path.clone() };
        let all = uses.entry(own).or_default();
        let sprite = entities.iter().find(|it| it.path == *path).and_then(|it| it.sprite.clone());
        let imports = imports_of(text, path)
            .into_iter()
            .filter(|it| it.starts_with("scripts/") || is_scene && it.starts_with("entities/"));
        for it in sprite.into_iter().chain(imports) {
            if !all.contains(&it) && (!it.ends_with(".gs") || programs.contains_key(&it)) {
                all.push(it);
            }
        }
    }
    uses.retain(|_, all| !all.is_empty());
    let first = programs.get("main.gs").and_then(|it| first_scene(it));
    Links { uses, first }
}

/// The name that `main.gs` gives to `game.first`.
fn first_scene(main: &str) -> Option<String> {
    let mut rest = main;
    while let Some(at) = rest.find("game.first") {
        rest = &rest[at + "game.first".len()..];
        let Some(value) = rest.trim_start().strip_prefix('=') else { continue };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|it| matches!(it, '"' | '\'' | '`'))?;
        return value[1..].split_once(quote).map(|it| it.0.to_owned());
    }
    None
}

/// The kind of thing that the files of a group are found as, when a program names one.
pub fn sought(path: &str) -> Option<&'static Sought> {
    match path.split('/').next()? {
        "sprites" => Some(&SPRITES),
        "sounds" | "music" => Some(&SOUNDS),
        "particles" => Some(&PARTICLES),
        "shaders" => Some(&SHADERS),
        "fonts" => Some(&FONTS),
        "entities" => Some(&ENTITIES),
        "scenes" => Some(&folders::MAPS),
        _ => None,
    }
}

impl OnMap {
    /// What the text of a map has. It is at this path in the game.
    pub fn of(path: &str, map: &crate::map::Map) -> OnMap {
        let objects = map.layers.iter().flat_map(|it| it.objects());
        let kinds = objects.map(|it| it.kind.clone()).filter(|it| !it.is_empty()).collect();
        let folder = path.rsplit_once('/').map_or("", |it| it.0);
        let tiles = map.layers.iter().filter_map(|it| it.tiles());
        let tiles = tiles.filter_map(|it| leads_to(folder, it)).collect();
        OnMap { kinds, tiles }
    }
}

/// What a new file of a group begins with, if it is a text: its path and what is in it.
pub fn template(folder: &str, typed: &str) -> Option<(String, String)> {
    let (within, name) = typed.rsplit_once('/').map_or(("", typed), |it| (it.0, it.1));
    let within = if within.is_empty() { String::new() } else { format!("{within}/") };
    let class = folders::class_name(name.strip_suffix(".gs").unwrap_or(name));
    let file = folders::file_name(&class);
    let of = |what: &str, body: &str| {
        format!(
            "import {{ {what} }} from \"lumen:scene\";\n\n\
            export class {class} extends {what} {{\n{body}}}\n"
        )
    };
    let text = match group_of(folder)?.folder {
        "scenes" => of("Scene", "    update(dt) {\n    }\n\n    draw() {\n    }\n"),
        "entities" => of("Entity", "    update(dt) {\n    }\n"),
        "scripts" => of("Script", "    update(dt) {\n    }\n"),
        "documents" => {
            let name = name.strip_suffix(".md").unwrap_or(name);
            return Some((format!("{folder}/{within}{name}.md"), format!("# {name}\n\n")));
        }
        "shaders" => {
            let name = name.strip_suffix(".wgsl").unwrap_or(name);
            let text = include_str!("../games/shader.wgsl").to_owned();
            return Some((format!("{folder}/{within}{name}.wgsl"), text));
        }
        "data" => {
            let name = if name.contains('.') { name.to_owned() } else { format!("{name}.json") };
            // A list with one thing in it, so that it opens as a table with a column.
            let is_json = name.ends_with(".json");
            let text = if is_json { "[\n  { \"name\": \"\" }\n]\n" } else { "name\n" };
            let is_table = is_json || name.ends_with(".csv") || name.ends_with(".tsv");
            let text = if is_table { text } else { "" };
            return Some((format!("{folder}/{within}{name}"), text.to_owned()));
        }
        _ => return None,
    };
    Some((format!("{folder}/{within}{file}.gs"), text))
}

/// The group that a file from elsewhere goes to, by its ending.
pub fn home_of(name: &str) -> &'static str {
    let (_, ending) = parts(name);
    match &*ending.to_ascii_lowercase() {
        "gs" => "scripts",
        MAP_ENDING | "tmj" | "tmx" => "scenes",
        TILES_ENDING | "tsx" => "tilesets",
        "song" => "music",
        "sound" | "wav" | "ogg" | "mp3" | "flac" => "sounds",
        "particles" => "particles",
        "wgsl" => "shaders",
        "font" | "ttf" | "otf" => "fonts",
        "md" | "markdown" | "txt" | "pdf" => "documents",
        _ if Kind::of(name) == Kind::Picture => "sprites",
        _ => "data",
    }
}

/// Why a class can't be called after what is typed.
pub fn why_no_class(typed: &str) -> Option<String> {
    let name = typed.rsplit('/').next().unwrap_or(typed);
    let class = folders::class_name(name.strip_suffix(".gs").unwrap_or(name));
    match class.chars().next() {
        None => Some("Enter a name with a letter in it.".to_owned()),
        Some(it) if it.is_alphabetic() => None,
        Some(it) => Some(format!("A class can't start with `{it}`.")),
    }
}

/// Whether a file is what its group is for, rather than something beside it.
pub fn is_at_home(file: &File) -> bool {
    match group_of(&file.path).map(|it| it.folder) {
        Some("scenes") => file.is_map() || file.kind == Kind::Code,
        Some("entities" | "scripts") => file.kind == Kind::Code,
        Some("sprites") => file.kind == Kind::Picture,
        Some("sounds" | "music") => file.kind == Kind::Sound,
        Some(_) => true,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(files: &[&str], folders: &[&str]) -> Project {
        let file = |path: &&str| File {
            path: (*path).to_owned(),
            kind: Kind::of(path),
            size: 1,
            changed: None,
        };
        let mut all: BTreeSet<String> =
            files.iter().flat_map(|it| folders_of(it)).map(str::to_owned).collect();
        all.extend(folders.iter().map(|it| (*it).to_owned()));
        Project {
            folder: PathBuf::new(),
            name: String::new(),
            files: files.iter().map(file).collect(),
            folders: all.into_iter().collect(),
            has_library: true,
        }
    }

    /// The rows as somebody sees them.
    fn shown(rows: &[Part]) -> Vec<String> {
        let sign = |is_open: bool| if is_open { "v" } else { ">" };
        let row = |it: &Part| match it {
            Part::Group { group, is_empty, is_open } => {
                let more = if *is_empty { " (empty)" } else { "" };
                format!("{} {}{more}", sign(*is_open), group.title)
            }
            Part::Other { is_open } => format!("{} Other", sign(*is_open)),
            Part::Folder { path, depth, is_open } => {
                format!("{}{} {path}/", "  ".repeat(*depth), sign(*is_open))
            }
            Part::Pack { path } => format!("  # {path}"),
            Part::Resource { file, name, depth, is_open } => {
                let sign = is_open.map_or("-", sign);
                format!("{}{sign} {name} = {}", "  ".repeat(*depth), file.path)
            }
            Part::Used { file, name, depth, .. } => {
                format!("{}* {name} = {}", "  ".repeat(*depth), file.path)
            }
        };
        rows.iter().map(row).collect()
    }

    const FILES: [&str; 17] = [
        "main.gs",
        "README.md",
        "src/old.gs",
        "data/foes.csv",
        "entities/garden/iron-gate.gs",
        "entities/orc.gs",
        "scenes/harbor.gs",
        "scenes/harbor.map",
        "scenes/title.gs",
        "scripts/patrol.gs",
        "sounds/step.ogg",
        "sounds/step.wav",
        "sprites/orc.png",
        "sprites/orc.sprite",
        "sprites/orc.txt",
        "tilesets/Town.png",
        "tilesets/town.tiles",
    ];

    #[test]
    fn a_game_is_listed_as_what_it_is_made_of() {
        let game = project(&FILES, &["music", "sprites/old"]);
        assert!(game.is_laid_out());
        let rows = game.resources(&HashSet::new(), &Links::default());
        let closed = [
            "- main = main.gs",
            "> Scenes",
            "> Entities",
            "> Scripts",
            "> Sprites",
            "> Tilesets",
            "> Sounds",
            "> Music (empty)",
            "> Particles (empty)",
            "> Shaders (empty)",
            "> Fonts (empty)",
            "> Data",
            "> Documents (empty)",
            "> Library (empty)",
            "> Other",
        ];
        assert_eq!(shown(&rows), closed);

        let open = ["scenes", "entities", "entities/garden", "sprites", "sounds", "tilesets"];
        let open = open.iter().chain(&["scenes/harbor.map", "entities/orc.gs", OTHER]);
        let open: HashSet<String> = open.map(|it| (*it).to_owned()).collect();
        let links = Links {
            uses: [
                ("scenes/harbor.map", vec!["entities/orc.gs", "tilesets/town.tiles"]),
                ("entities/orc.gs", vec!["sprites/orc.sprite", "gone.gs"]),
            ]
            .map(|(of, all)| (of.to_owned(), all.into_iter().map(str::to_owned).collect()))
            .into(),
            first: None,
        };
        let rows = shown(&game.resources(&open, &links));
        let all = [
            "- main = main.gs",
            "v Scenes",
            "  v harbor = scenes/harbor.map",
            "    * harbor.gs = scenes/harbor.gs",
            "    * Orc = entities/orc.gs",
            "    * town = tilesets/town.tiles",
            "  - title = scenes/title.gs",
            "v Entities",
            "  v entities/garden/",
            "    - IronGate = entities/garden/iron-gate.gs",
            "  v Orc = entities/orc.gs",
            "    * orc = sprites/orc.sprite",
            "> Scripts",
            "v Sprites",
            "  > sprites/old/",
            "  - orc = sprites/orc.sprite",
            "  - orc.txt = sprites/orc.txt",
            "v Tilesets",
            "  - town = tilesets/town.tiles",
            "v Sounds",
            "  - step.ogg = sounds/step.ogg",
            "  - step.wav = sounds/step.wav",
            "> Music (empty)",
            "> Particles (empty)",
            "> Shaders (empty)",
            "> Fonts (empty)",
            "> Data",
            "> Documents (empty)",
            "> Library (empty)",
            "v Other",
            "  > src/",
            "  - README.md = README.md",
        ];
        assert_eq!(rows, all);
    }

    #[test]
    fn what_belongs_together_is_one_resource() {
        let game = project(&FILES, &[]);
        assert_eq!(game.parts_of("scenes/harbor.gs"), ["scenes/harbor.map", "scenes/harbor.gs"]);
        assert_eq!(game.parts_of("sprites/orc.sprite"), ["sprites/orc.sprite", "sprites/orc.png"]);
        assert_eq!(game.parts_of("tilesets/town.tiles"), ["tilesets/town.tiles"]);
        assert_eq!(game.parts_of("entities/orc.gs"), ["entities/orc.gs"]);
        assert_eq!(game.parts_of("sprites/orc.txt"), ["sprites/orc.txt"]);
        assert!(!project(&["main.gs", "sprites/a.png"], &[]).is_laid_out());
        assert!(project(&["main.gs"], &["scenes", "entities"]).is_laid_out());
        assert!(!project(&["main.gs", "scenes/menu.gs", "src/a.gs", "b.gs"], &[]).is_laid_out());
    }

    #[test]
    fn what_uses_what_is_read_from_the_programs_and_the_maps() {
        let texts = [
            ("main.gs", "import { game } from \"lumen:scene\";\ngame.first = \"harbor\";"),
            ("entities/orc.gs", "import { Patrol } from \"../scripts/patrol\"; import \"./foe\";"),
            (
                "scenes/harbor.gs",
                "import { Cat } from \"../entities/cat\"; import \"scripts/gone\";",
            ),
            ("scenes/title.gs", "import \"lumen:color\";"),
            ("entities/cat.gs", ""),
            ("scripts/patrol.gs", ""),
        ];
        let programs = texts.map(|(path, text)| (path.to_owned(), text.to_owned())).into();
        let entity = |name: &str, sprite: Option<&str>| Entity {
            name: name.to_owned(),
            path: format!("entities/{}.gs", folders::file_name(name)),
            at: 0..0,
            about: String::new(),
            sprite: sprite.map(str::to_owned),
            missing: None,
            values: Vec::new(),
        };
        let entities = [entity("Cat", None), entity("Orc", Some("sprites/orc.sprite"))];
        let map = OnMap {
            kinds: ["Orc", "Gone"].map(str::to_owned).into(),
            tiles: ["tilesets/town.tiles".to_owned()].into(),
        };
        let found = links(&programs, &entities, &[("scenes/harbor.map".to_owned(), map)].into());
        assert_eq!(found.first.as_deref(), Some("harbor"));
        let uses: Vec<(&str, String)> =
            found.uses.iter().map(|(of, all)| (of.as_str(), all.join(" "))).collect();
        let wanted = [
            ("entities/orc.gs", "sprites/orc.sprite scripts/patrol.gs"),
            ("scenes/harbor.map", "entities/orc.gs tilesets/town.tiles entities/cat.gs"),
        ];
        assert_eq!(uses, wanted.map(|(of, all)| (of, all.to_owned())));
    }

    #[test]
    fn a_new_one_begins_with_what_it_needs() {
        let (path, text) = template("entities", "garden/iron gate").unwrap();
        assert_eq!(path, "entities/garden/iron-gate.gs");
        assert!(text.contains("export class IronGate extends Entity {"), "{text}");
        assert_eq!(template("scenes", "Harbor").unwrap().0, "scenes/harbor.gs");
        assert_eq!(
            template("data", "foes.csv").unwrap(),
            ("data/foes.csv".into(), "name\n".into())
        );
        assert_eq!(template("documents", "Ideas").unwrap().0, "documents/Ideas.md");
        assert_eq!(template("sprites", "orc"), None);
    }
}
