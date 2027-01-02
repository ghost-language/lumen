//! Finds mistakes in a game without running it, and puts programs in Ghost's style.

use ghost_lang::Checker;
use ghost_lang::color::Profile;
use ghost_lang::render::{Layout, Look};
use lumen::folders::{self, SPRITES};
use rune_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write;
use std::path::Path;
use studio_core::code::{self, Indent};
use studio_core::entities::{self, Entity};
use studio_core::map::{Map, Sheet, TileSet};
use studio_core::pack::{self, Pack};
use studio_core::sprite::SpriteFile;
use studio_core::{File, Kind, Project, write_file};

use crate::Tools;

/// How many mistakes are told at once. Those that come later often follow from the first.
const MOST: usize = 25;
/// How many letters a line of a report has room for.
const WIDTH: usize = 100;

/// Runs `lumen check`, which answers 1 if something is wrong.
pub fn run(arguments: &[OsString]) -> Result<i32, String> {
    let folder = match arguments {
        [] => Path::new("."),
        [folder] if !folder.to_string_lossy().starts_with('-') => Path::new(folder),
        _ => return Err("usage: lumen check [directory]".to_owned()),
    };
    let (is_fine, said) = look_through(folder)?;
    println!("{}", said.trim_end());
    Ok(i32::from(!is_fine))
}

/// Looks through all files of a game.
pub fn check(folder: &Path) -> Result<String, String> {
    Ok(look_through(folder)?.1)
}

/// Says whether all is right as well.
fn look_through(folder: &Path) -> Result<(bool, String), String> {
    let project = Project::open(folder)?;
    let mut checker = Checker::new();
    checker.set_directory(&project.folder);
    lumen::modules::describe(&mut checker);
    for file in project.files.iter().filter(|it| it.kind == Kind::Code) {
        // One that is gone since is no problem of the others.
        _ = checker.add_file(&file.path);
    }
    // As a file or a pipe gets them, with the line and the column of each.
    let look = Look { layout: Layout::Plain, profile: Profile::Plain, width: WIDTH };
    let faults = checker.finish();
    let report = |it| checker.render_all(std::slice::from_ref(it), look).trim().to_owned();
    let mut said: Vec<String> = faults.iter().map(report).collect();
    let game = Game::read(&project);
    for file in &project.files {
        let found = check_file(&project, file, &game).unwrap_or_else(|why| vec![why]);
        said.extend(found.iter().map(|why| format!("`{}`: {why}", file.path)));
    }
    said.extend(check_names(&project, &game));
    let files = match project.files.len() {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    };
    if said.is_empty() {
        return Ok((true, format!("No problems in {files}.")));
    }
    let count = said.len();
    let problems = if count == 1 { "1 problem" } else { &format!("{count} problems") };
    let mut out = format!("{problems} in {files}:\n\n{}\n", said[..count.min(MOST)].join("\n\n"));
    if count > MOST {
        _ = writeln!(out, "\n{} more that aren't shown.", count - MOST);
    }
    Ok((false, out))
}

/// Looks for what a game of scenes would not find by its name once it runs: the classes in the files
/// of scenes and entities.
fn check_names(project: &Project, game: &Game) -> Vec<String> {
    let mut said = Vec::new();
    if !entities::is_of_scenes(&game.programs) {
        return said;
    }
    let has_class = |text: &str, class: &str| {
        text.match_indices(&format!("class {class}")).any(|(at, found)| {
            let next = text[at + found.len()..].chars().next();
            next.is_none_or(|it| !it.is_alphanumeric() && it != '_')
        })
    };
    for (path, text) in &game.programs {
        let stem = Path::new(path).file_stem().unwrap_or_default().to_string_lossy();
        let class = folders::class_name(&stem);
        let is_named = path.starts_with("scenes/") || path.starts_with("entities/");
        if is_named && !has_class(text, &class) {
            said.push(format!(
                "`{path}` has no class `{class}`, which is the one that Lumen looks for there"
            ));
        }
    }
    for it in &game.entities {
        let Some(missing) = &it.missing else { continue };
        let help = match folders::find_in(&project.folder, &SPRITES, missing) {
            Err(why) => why.words(&SPRITES, missing).1,
            Ok(_) => continue,
        };
        said.push(format!("`{}`: can't find the sprite `{missing}`; {help}", it.path));
    }
    said
}

/// The programs of a game, and the classes among them that can stand on a map.
struct Game {
    programs: BTreeMap<String, String>,
    entities: Vec<Entity>,
}

impl Game {
    fn read(project: &Project) -> Game {
        let programs = project.files.iter().filter(|it| it.kind == Kind::Code).filter_map(|it| {
            Some((it.path.clone(), std::fs::read_to_string(project.place(it)).ok()?))
        });
        let programs = programs.collect();
        Game { entities: entities::in_folder(&project.folder, &programs), programs }
    }
}

/// Reads a file as a game would, and answers what else is wrong with it.
fn check_file(project: &Project, file: &File, game: &Game) -> Result<Vec<String>, String> {
    let path = project.place(file);
    let bytes = || std::fs::read(&path).map_err(|why| format!("can't be read: {why}"));
    let words = || pack::text_of(&file.path, bytes()?);
    if file.is_sprite() {
        SpriteFile::read(&bytes()?)?;
    } else if file.is_map() {
        let map = Map::read(&words()?)?;
        let inside = Pack::read(&bytes()?)?.inside;
        let beside = path.parent().unwrap_or(&project.folder);
        for layer in &map.layers {
            let Some(tiles) = layer.tiles() else { continue };
            let sheet = match pack::get(&inside, tiles) {
                Some(bytes) => Sheet::of(bytes, beside, tiles)?,
                None => Sheet::read(beside, tiles)?,
            };
            let missing = map.area().pixels().filter_map(|at| layer.cell(at).tile());
            if let Some(tile) = missing.max().filter(|it| *it >= sheet.count()) {
                return Err(format!(
                    "layer `{}` uses tile {tile}, but the last one in `{tiles}` is {}",
                    layer.name,
                    sheet.count().saturating_sub(1)
                ));
            }
        }
        // Only what stands on a scene is made of the classes of the game.
        if !file.path.starts_with("scenes/") || !entities::is_of_scenes(&game.programs) {
            return Ok(Vec::new());
        }
        return Ok(entities::problems(&map, &project.folder, &game.entities));
    } else if file.is_tiles() {
        TileSet::read(&words()?)?;
        let name = file.name();
        Sheet::read(path.parent().unwrap_or(&project.folder), name)?;
    } else if file.is_song() {
        lumen::synth::file::read(&bytes()?)?;
    } else if file.is_particles() {
        lumen::particles::file::read(words()?.as_bytes())?;
    } else if file.is_pixel_font() {
        lumen::pixel_font::file::read(&bytes()?)?;
    } else if file.kind == Kind::Picture {
        lumen::picture::decode(&bytes()?)?;
    }
    Ok(Vec::new())
}

/// Puts a program in Ghost's style, as `ghost fmt` does.
pub fn format(tools: &Tools, given: &Value) -> Result<String, String> {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    if path.extension().is_none_or(|it| it != "gs") {
        return Err(format!("`{name}` isn't a Ghost program, which ends with `.gs`"));
    }
    let old =
        std::fs::read_to_string(&path).map_err(|why| format!("can't read `{name}`: {why}"))?;
    let indent = Indent::of(&old).unwrap_or(Indent::spaces(2));
    let new = code::formatted(&name, &old, indent)
        .ok_or_else(|| format!("`{name}` has a syntax error; `check_game` says where"))?;
    if new == old {
        return Ok(format!("`{name}` was formatted already."));
    }
    write_file(&path, new.as_bytes()).map_err(|why| format!("can't write `{name}`: {why}"))?;
    Ok(format!("Formatted `{name}`."))
}
