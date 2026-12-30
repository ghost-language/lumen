//! Shows a sprite, an image, a tileset or a map, with what there is to know about it.

use rune_json::Value;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;
use studio_core::map::{Content, Map, Sheet, Sheets, draw};
use studio_core::pack::{self, Pack};
use studio_core::sprite::{Area, Image, Sprite, SpriteFile, png};
use studio_core::zip::Entry;

use crate::figures::{MOST, enlarged, numbered};
use crate::values::whole;
use crate::{Answer, Block, Tools};

/// How many frames of a sprite are in a row, if it doesn't say so itself.
const FRAMES: i32 = 8;

/// Shows the file that is asked for.
pub fn view(tools: &Tools, given: &Value) -> Answer {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    let read = || std::fs::read(&path).map_err(|why| format!("can't read `{name}`: {why}"));
    let wrong = |why: String| format!("can't read `{name}`: {why}");
    let beside = path.parent().unwrap_or(Path::new("."));
    let end = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let (about, image) = match &*end {
        "sprite" => {
            let file = SpriteFile::read(&read()?).map_err(wrong)?;
            sprite(&file.sprite)
        }
        "png" | "jpg" | "jpeg" | "gif" => {
            let (width, height, pixels) = lumen::picture::decode(&read()?).map_err(wrong)?;
            let image = Image::from_bytes(width, height, &pixels);
            (format!("{width} by {height} pixels."), enlarged(&image))
        }
        "tiles" => {
            let own = path.file_name().unwrap_or_default().to_string_lossy();
            tileset(&Sheet::read(beside, &own)?)
        }
        "map" => {
            let Pack { text, inside } = Pack::read(&read()?, pack::MAP).map_err(wrong)?;
            let map = Map::read(&text).map_err(wrong)?;
            draw_map(&map, &inside, beside, part(&map, given)?)
        }
        _ => {
            return Err(format!(
                "`{name}` can't be shown. Sprites, images, tilesets and maps can, and all other \
                 files of a game are text"
            ));
        }
    };
    Ok(vec![Block::Text(format!("`{name}`: {about}")), Block::Picture(png(&image)?)])
}

/// What there is to know about a sprite, and all of its frames.
pub fn sprite(sprite: &Sprite) -> (String, Image) {
    let count = sprite.frames.len();
    let mut about = format!(
        "{} by {} pixels, {count} {}.",
        sprite.width,
        sprite.height,
        if count == 1 { "frame" } else { "frames" }
    );
    for it in &sprite.animations {
        let way = it.way.name();
        _ = write!(about, " Animation `{}`: frames {} to {}, {way}.", it.name, it.from, it.to);
    }
    let layers = sprite.layers.iter().filter(|it| !it.is_group);
    let layers: Vec<String> = layers.map(|it| format!("`{}`", it.name)).collect();
    if layers.len() > 1 {
        _ = write!(about, " Layers from the bottom: {}.", layers.join(", "));
    }
    if count == 1 {
        return (about, enlarged(&sprite.flatten(0, sprite.area())));
    }
    let frames: Vec<Image> = (0..count).map(|it| sprite.flatten(it, sprite.area())).collect();
    about.push_str(" The numbers in the image are the frames.");
    let across = if sprite.columns > 0 { sprite.columns as i32 } else { FRAMES };
    (about, numbered(&frames, across))
}

fn tileset(sheet: &Sheet) -> (String, Image) {
    let set = &sheet.set;
    let [across, down] = sheet.grid();
    let [width, height] = set.tile;
    let mut about = format!(
        "{} tiles of {width} by {height} pixels, {across} across and {down} down.",
        sheet.count()
    );
    let numbers = |tiles: &BTreeSet<u32>| {
        tiles.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
    };
    if !set.solid.is_empty() {
        _ = write!(about, " Solid: {}.", numbers(&set.solid));
    }
    for it in &set.flags {
        _ = write!(about, " Flag `{}`: {}.", it.name, numbers(&it.tiles));
    }
    for it in &set.terrains {
        _ = write!(about, " Auto tile `{}`.", it.name);
    }
    about.push_str(" The numbers in the image are the tiles, as a map has them.");
    let tiles = (0..sheet.count()).filter_map(|it| Some(sheet.picture.part(sheet.place(it)?)));
    (about, numbered(&tiles.collect::<Vec<_>>(), across))
}

/// The part of a map that is asked for, in tiles: all of it, unless something is said.
fn part(map: &Map, given: &Value) -> Result<Area, String> {
    let all = map.area();
    let side = |name: &str, or: i32| {
        let most = i64::from(all.w.max(all.h));
        Ok::<i32, String>(whole(given, name, 0, most)?.map_or(or, |it| it as i32))
    };
    let (x, y) = (side("x", 0)?, side("y", 0)?);
    let area = Area::new(x, y, side("width", all.w - x)?, side("height", all.h - y)?).and(all);
    if area.is_empty() {
        return Err(format!("nothing of the map is there, which is {} by {} tiles", all.w, all.h));
    }
    Ok(area)
}

fn draw_map(map: &Map, inside: &[Entry], beside: &Path, area: Area) -> (String, Image) {
    let mut sheets = Sheets::new();
    for path in map.layers.iter().filter_map(|it| it.tiles()) {
        sheets.entry(path.to_owned()).or_insert_with(|| match pack::get(inside, path) {
            Some(bytes) => Sheet::of(bytes, beside, path),
            None => Sheet::read(beside, path),
        });
    }
    let [width, height] = map.tile;
    let size = map.area();
    let mut about = format!("{} by {} tiles of {width} by {height} pixels.", size.w, size.h);
    for layer in &map.layers {
        _ = match &layer.content {
            Content::Objects(objects) => {
                let named = |it: &studio_core::map::MapObject| format!("`{}`", it.name);
                let names: Vec<String> = objects.iter().map(named).collect();
                write!(about, " Layer `{}` has the objects {}.", layer.name, names.join(", "))
            }
            _ => write!(
                about,
                " Layer `{}` uses `{}`.",
                layer.name,
                layer.tiles().unwrap_or_default()
            ),
        };
    }
    for why in sheets.values().filter_map(|it| it.as_ref().err()) {
        _ = write!(about, " Some tiles are missing: {why}.");
    }
    let longest = (area.w * width).max(area.h * height);
    let step = (longest + MOST - 1) / MOST;
    let ([w, h], pixels) = draw(map, &sheets, area, step.max(1), 0);
    if area != size {
        _ = write!(about, " Shown: {} by {} tiles from {}, {}.", area.w, area.h, area.x, area.y);
    }
    (about, enlarged(&Image::from_bytes(w as u32, h as u32, &pixels)))
}
