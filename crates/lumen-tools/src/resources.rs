//! Reads and writes the JSON of a map, a tileset and particles without what they have inside: a tileset its image, a map tilesets of its own, particles their image.

use std::path::Path;

use lumen::particles;
use rune_json::Value;
use studio_core::map::{MAP_ENDING, Map, TILES_ENDING, TileSet, TilesFile};
use studio_core::pack::{self, Pack};
use studio_core::sprite::{Image, Sprite, SpriteFile, png};
use studio_core::write_file;

use crate::Tools;
use crate::values::{list, text};

/// How the file ends, which says what it is.
fn ending<'a>(path: &'a Path, name: &str) -> Result<&'a str, String> {
    let path = path.to_str().filter(|it| pack::is_pack(it));
    path.and_then(|it| Some(it.rsplit_once('.')?.1)).ok_or_else(|| {
        format!("`{name}` isn't a `.map`, a `.tiles` or a `.particles`; other files are text")
    })
}

/// Answers the JSON of a file, and what is inside of it.
pub fn read(tools: &Tools, given: &Value) -> Result<String, String> {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    ending(&path, &name)?;
    let wrong = |why: String| format!("can't read `{name}`: {why}");
    let bytes = pack::read(&path).map_err(|why| wrong(why.to_string()))?;
    let Pack { text, inside } = Pack::read(&bytes).map_err(wrong)?;
    let inside: Vec<String> = inside.iter().map(|it| format!("`{}`", it.0)).collect();
    Ok(match &inside[..] {
        [] => text,
        all => format!("{text}\n\nInside of the file: {}.", all.join(", ")),
    })
}

/// Reads an image of the game, to be copied.
fn image(place: &Path, name: &str) -> Result<Image, String> {
    let wrong = |why: String| format!("can't read `{name}`: {why}");
    let bytes = std::fs::read(place).map_err(|why| wrong(why.to_string()))?;
    if name.ends_with(".sprite") {
        return Ok(SpriteFile::read(&bytes).map_err(wrong)?.sprite.sheet());
    }
    let (width, height, pixels) = lumen::picture::decode(&bytes).map_err(wrong)?;
    Ok(Image::from_bytes(width, height, &pixels))
}

/// Writes the JSON of a file, and copies others into it. What is inside stays otherwise.
pub fn write(tools: &Tools, given: &Value) -> Result<String, String> {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    let ending = ending(&path, &name)?;
    let wrong = |why: String| format!("can't write `{name}`: {why}");
    let before = path.exists().then(|| pack::read(&path)).transpose();
    let before = before.map_err(|why| wrong(why.to_string()))?;
    let is_new = before.is_none();
    let text = text(given, "text");
    if is_new && text.is_none() && ending != TILES_ENDING {
        return Err(format!("`{name}` is new, so it needs a `text`"));
    }
    let mut adds = Vec::new();
    for it in list(given, "add") {
        let it = it.as_str().ok_or("`add` has the paths of files")?;
        let place = tools.beside(&path, it)?;
        adds.push((place, it.rsplit('/').next().unwrap_or(it).to_owned()));
    }

    let folder = path.parent().unwrap_or(Path::new("."));
    let bytes = if ending == TILES_ENDING {
        let mut file = match (&before, &adds[..]) {
            (Some(bytes), _) => TilesFile::read(bytes, folder).map_err(wrong)?,
            (None, [_]) => TilesFile::new([16, 16], Image::new(1, 1)),
            (None, _) => {
                return Err(format!(
                    "`{name}` is new, so it needs an image: name one in `add`, or draw it with \
                     `write_sprite`"
                ));
            }
        };
        if let Some(text) = text {
            file.set = TileSet::read(text).map_err(wrong)?;
        }
        match &adds[..] {
            [] => {}
            [(place, name)] => {
                file.drawing = Ok(SpriteFile::new(Sprite::from_image(image(place, name)?)));
            }
            _ => return Err("a tileset has one image, so `add` can only have one".to_owned()),
        }
        file.bytes().map_err(wrong)?
    } else {
        let mut pack = match &before {
            Some(bytes) => Pack::read(bytes).map_err(wrong)?,
            None => Pack::default(),
        };
        if let Some(text) = text {
            text.clone_into(&mut pack.text);
        }
        for (place, name) in &adds {
            let (own, bytes) = if ending == particles::file::ENDING {
                let stem = name.rsplit_once('.').map_or(&**name, |it| it.0);
                (format!("{stem}.png"), png(&image(place, name)?)?)
            } else if name.ends_with(TILES_ENDING) {
                let wrong = |why: String| format!("can't read `{name}`: {why}");
                let bytes = std::fs::read(place).map_err(|why| wrong(why.to_string()))?;
                let file = TilesFile::read(&bytes, place.parent().unwrap_or(folder));
                (name.clone(), file.and_then(|it| it.bytes()).map_err(wrong)?)
            } else {
                return Err(format!("`{name}` isn't a `.tiles`, and a map has only those inside"));
            };
            pack::put(&mut pack.inside, &own, bytes);
        }
        // What can't be read is never written.
        if ending == MAP_ENDING {
            Map::read(&pack.text).map_err(wrong)?;
        } else {
            particles::file::read(pack.text.as_bytes()).map_err(wrong)?;
        }
        pack.write().map_err(wrong)?
    };
    std::fs::create_dir_all(folder).map_err(|why| wrong(why.to_string()))?;
    write_file(&path, &bytes).map_err(|why| wrong(why.to_string()))?;
    let names: Vec<String> = adds.iter().map(|it| format!("`{}`", it.1)).collect();
    let copied = if names.is_empty() {
        String::new()
    } else {
        format!(" It has its own copy of {} now.", names.join(", "))
    };
    Ok(format!("{} `{name}`.{copied}", if is_new { "Created" } else { "Saved" }))
}
