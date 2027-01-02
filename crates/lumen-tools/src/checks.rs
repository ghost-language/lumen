//! Finds mistakes in a game without running it, and puts programs in Ghost's style.

use ghost_lang::Checker;
use ghost_lang::color::Profile;
use ghost_lang::render::{Layout, Look};
use lumen::folders::{self, ENTITIES};
use rune_json::Value;
use std::fmt::Write;
use std::path::Path;
use studio_core::code::{self, Indent};
use studio_core::map::{Map, Sheet, TileSet};
use studio_core::pack::{self, Pack};
use studio_core::sprite::SpriteFile;
use studio_core::{File, Kind, Project, write_file};

use crate::Tools;

/// How many mistakes are told at once. Those that come later often follow from the first.
const MOST: usize = 25;
/// How many letters a line of a report has room for.
const WIDTH: usize = 100;

/// Looks through all files of a game.
pub fn check(folder: &Path) -> Result<String, String> {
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
    for file in &project.files {
        if let Err(why) = check_file(&project, file) {
            said.push(format!("`{}`: {why}", file.path));
        }
    }
    said.extend(check_names(&project));
    let files = match project.files.len() {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    };
    if said.is_empty() {
        return Ok(format!("No problems in {files}."));
    }
    let count = said.len();
    let problems = if count == 1 { "1 problem" } else { &format!("{count} problems") };
    let mut out = format!("{problems} in {files}:\n\n{}\n", said[..count.min(MOST)].join("\n\n"));
    if count > MOST {
        _ = writeln!(out, "\n{} more that aren't shown.", count - MOST);
    }
    Ok(out)
}

/// Looks for what a game of scenes would not find by its name once it runs: the classes in the files
/// of scenes and entities, and those of the objects on its maps.
fn check_names(project: &Project) -> Vec<String> {
    let text = |file: &File| std::fs::read_to_string(project.place(file)).unwrap_or_default();
    let is_code = |it: &&File| it.kind == Kind::Code;
    let programs: Vec<(&File, String)> =
        project.files.iter().filter(is_code).map(|it| (it, text(it))).collect();
    // The folders of any other game can have what it likes.
    if !programs.iter().any(|(_, text)| text.contains("\"lumen:scene\"")) {
        return Vec::new();
    }
    let mut said = Vec::new();
    let has_class = |text: &str, class: &str| {
        text.match_indices(&format!("class {class}")).any(|(at, found)| {
            let next = text[at + found.len()..].chars().next();
            next.is_none_or(|it| !it.is_alphanumeric() && it != '_')
        })
    };
    for (file, text) in &programs {
        let is_in = |folder: &str| file.path.starts_with(folder);
        let stem = Path::new(&file.path).file_stem().unwrap_or_default().to_string_lossy();
        let class = folders::class_name(&stem);
        if (is_in("scenes/") || is_in("entities/")) && !has_class(text, &class) {
            said.push(format!(
                "`{}` has no class `{class}`, which is the one that Lumen looks for there",
                file.path
            ));
        }
    }
    for file in project.files.iter().filter(|it| it.is_map() && it.path.starts_with("scenes/")) {
        // One that can't be read is told of already.
        let bytes = std::fs::read(project.place(file)).unwrap_or_default();
        let map = pack::text_of(&file.path, bytes).and_then(|text| Map::read(&text));
        let Ok(map) = map else { continue };
        for it in map.layers.iter().flat_map(|layer| layer.objects()) {
            if it.kind.is_empty() {
                continue;
            }
            let name = folders::file_name(&it.kind);
            if let Err(missing) = folders::find_in(&project.folder, &ENTITIES, &name) {
                let (_, help) = missing.words(&ENTITIES, &name);
                let what = format!("`{}` is a `{}`", it.name, it.kind);
                said.push(format!("`{}`: {what}, which is no entity; {help}", file.path));
            }
        }
    }
    said
}

/// Reads a file as a game would.
fn check_file(project: &Project, file: &File) -> Result<(), String> {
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
    Ok(())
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
