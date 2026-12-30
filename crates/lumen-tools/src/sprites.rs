//! Sprites as text: a letter for each pixel, and what color each letter is. An AI can write that,
//! and somebody can go on with it in Lumen Studio.

use rune_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use studio_core::map::{TILES_ENDING, TilesFile};
use studio_core::sprite::{
    Animation, Begin, CLEAR, Cel, Frame, Image, Rgba, Sprite, SpriteFile, USUAL_TIME, Way, color,
    from_png, hex, png,
};
use studio_core::write_file;

use crate::sheets;
use crate::values::{list, object, text, whole};
use crate::{Answer, Block, Tools};

/// What a pixel is that has no color.
const NOTHING: char = '.';
/// The letters for colors, in the order they are given.
const LETTERS: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-/:;<=>?@[]^_{|}~";
/// How large a sprite can be on a side, and how many frames it can have, to be read or written
/// like this. More is only a waste of words.
const MOST: i64 = 256;
const FRAMES: usize = 128;
/// The colors of animations over the frames, as Lumen Studio gives them.
const COLORS: [Rgba; 4] =
    [[96, 165, 250, 255], [251, 146, 60, 255], [74, 222, 128, 255], [192, 132, 252, 255]];

/// Opens a sprite, or an image as one.
fn open(path: &Path, name: &str) -> Result<SpriteFile, String> {
    let bytes = std::fs::read(path).map_err(|why| format!("can't read `{name}`: {why}"))?;
    let wrong = |why: String| format!("can't read `{name}`: {why}");
    if name.ends_with(".png") {
        let image = from_png(&bytes).map_err(|why| format!("`{name}` {why}"))?;
        return Ok(SpriteFile::new(Sprite::from_image(image)));
    }
    if name.ends_with(TILES_ENDING) {
        return TilesFile::read(&bytes, path.parent().unwrap_or(path)).map_err(wrong)?.drawing;
    }
    SpriteFile::read(&bytes).map_err(wrong)
}

/// The size of the tiles in a tileset that is only drawn yet.
const TILE: [i32; 2] = [16, 16];

/// The bytes of a sprite, or of a tileset with it as its image.
fn bytes_of(path: &Path, name: &str, file: &SpriteFile) -> Result<Vec<u8>, String> {
    if !name.ends_with(TILES_ENDING) {
        return file.write();
    }
    let set = match std::fs::read(path) {
        Ok(bytes) => TilesFile::read(&bytes, path.parent().unwrap_or(path))?.set,
        Err(_) => TilesFile::new(TILE, Image::new(1, 1)).set,
    };
    TilesFile::write(&set, Some(file))
}

/// The layer with a name.
fn layer(sprite: &Sprite, name: &str) -> Result<usize, String> {
    let of = |it: &studio_core::sprite::Layer| !it.is_group && it.name == name;
    sprite
        .layers
        .iter()
        .position(of)
        .ok_or_else(|| format!("there is no layer `{name}`; there are {}", layers(sprite)))
}

fn layers(sprite: &Sprite) -> String {
    let all = sprite.layers.iter().filter(|it| !it.is_group);
    all.map(|it| format!("`{}`", it.name)).collect::<Vec<_>>().join(", ")
}

/// Answers a sprite as text.
pub fn read(tools: &Tools, given: &Value) -> Result<String, String> {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    let sprite = open(&path, &name)?.sprite;
    let only = text(given, "layer").map(|it| layer(&sprite, it)).transpose()?;
    let [width, height] = [sprite.width, sprite.height].map(i64::from);
    if width > MOST || height > MOST || sprite.frames.len() > FRAMES {
        return Err(format!(
            "`{name}` is too large to be read as text: up to {MOST} pixels on a side and {FRAMES} \
             frames are possible. Use `view_file` to see it"
        ));
    }
    let picture = |frame: usize| match only {
        Some(layer) => sprite.cel(layer, frame).map_or_else(
            || Image::new(sprite.width, sprite.height),
            |it| it.over(sprite.area()).image.part(sprite.area()),
        ),
        None => sprite.flatten(frame, sprite.area()),
    };
    let mut palette: Vec<(Rgba, char)> = Vec::new();
    let mut frames = Vec::new();
    for (at, frame) in sprite.frames.iter().enumerate() {
        let image = picture(at);
        let mut rows = Vec::new();
        for y in 0..sprite.height {
            let mut row = String::new();
            for x in 0..sprite.width {
                let pixel = image.get([x, y]);
                row.push(if pixel[3] == 0 {
                    NOTHING
                } else if let Some((_, letter)) = palette.iter().find(|it| it.0 == pixel) {
                    *letter
                } else {
                    let letter = LETTERS.chars().nth(palette.len()).ok_or_else(|| {
                        let most = LETTERS.len();
                        format!("`{name}` has more than {most} colors, which are too many to be read as text. Use `view_file` to see it")
                    })?;
                    palette.push((pixel, letter));
                    letter
                });
            }
            rows.push(Value::from(row));
        }
        frames.push(object([("duration", frame.time.into()), ("rows", rows.into())]));
    }
    let palette = palette.iter().map(|(color, letter)| (letter.to_string(), hex(*color).into()));
    let animations = sprite.animations.iter().map(|it| {
        object([
            ("name", (&*it.name).into()),
            ("from", it.from.into()),
            ("to", it.to.into()),
            ("direction", it.way.name().into()),
        ])
    });
    let all = object([
        ("path", name.into()),
        (
            "layers",
            sprite
                .layers
                .iter()
                .filter(|it| !it.is_group)
                .map(|it| Value::from(&*it.name))
                .collect::<Vec<_>>()
                .into(),
        ),
        ("palette", palette.collect::<Vec<(String, Value)>>().into()),
        ("frames", frames.into()),
        ("animations", animations.collect::<Vec<_>>().into()),
    ]);
    all.to_string_pretty().map_err(|why| why.to_string())
}

/// What the letters stand for.
fn palette(given: &Value) -> Result<BTreeMap<char, Rgba>, String> {
    let mut colors = BTreeMap::from([(NOTHING, CLEAR), (' ', CLEAR)]);
    let all = given.get("palette").and_then(Value::as_object);
    for (letter, value) in all.ok_or("`palette` is missing: it says which color each letter is")? {
        let mut letters = letter.chars();
        let (Some(one), None) = (letters.next(), letters.next()) else {
            return Err(format!("`{letter}` in `palette` has to be a single letter"));
        };
        let written = value.as_str().unwrap_or_default();
        let it = color(written).ok_or_else(|| {
            format!("`{letter}` in `palette` has to be a color such as `#ff8800`, or `#ff880080`")
        })?;
        colors.insert(one, it);
    }
    Ok(colors)
}

/// Reads the pictures of all frames, which have one size, and how long each is seen.
fn pictures(given: &Value) -> Result<Vec<(Image, u32)>, String> {
    let colors = palette(given)?;
    let frames = list(given, "frames");
    if frames.is_empty() || frames.len() > FRAMES {
        return Err(format!("`frames` needs from 1 to {FRAMES} frames"));
    }
    let mut out: Vec<(Image, u32)> = Vec::new();
    for (at, frame) in frames.iter().enumerate() {
        let time = whole(frame, "duration", 1, 60_000)
            .map_err(|why| format!("frame {at}: {why}"))?
            .map_or(USUAL_TIME, |it| it as u32);
        let rows: Vec<Vec<char>> = list(frame, "rows")
            .iter()
            .map(|it| it.as_str().unwrap_or_default().chars().collect())
            .collect();
        let [width, height] = [rows.first().map_or(0, Vec::len), rows.len()];
        if width == 0 {
            return Err(format!("frame {at} has no `rows`"));
        }
        if width as i64 > MOST || height as i64 > MOST {
            return Err(format!("a sprite can be up to {MOST} pixels on a side"));
        }
        if let Some((y, row)) = rows.iter().enumerate().find(|it| it.1.len() != width) {
            return Err(format!(
                "frame {at}, row {y} has {} letters, but its first row has {width}",
                row.len()
            ));
        }
        if let Some((first, _)) = out.first()
            && [first.width(), first.height()] != [width as i32, height as i32]
        {
            return Err(format!(
                "frame {at} is {width} by {height}, but the first one is {} by {}",
                first.width(),
                first.height()
            ));
        }
        let mut image = Image::new(width as i32, height as i32);
        for (y, row) in rows.iter().enumerate() {
            for (x, letter) in row.iter().enumerate() {
                let color = colors.get(letter).ok_or_else(|| {
                    format!(
                        "frame {at}, row {y} has the letter `{letter}`, which isn't in `palette`"
                    )
                })?;
                image.set([x as i32, y as i32], *color);
            }
        }
        out.push((image, time));
    }
    Ok(out)
}

fn animations(given: &Value, count: usize) -> Result<Vec<Animation>, String> {
    let last = count as i64 - 1;
    let all = list(given, "animations").iter().enumerate();
    all.map(|(at, it)| {
        let name = text(it, "name").ok_or("an animation needs a `name`")?;
        let wrong = |why: String| format!("animation `{name}`: {why}");
        let frame = |field: &str, or: i64| {
            whole(it, field, 0, last).map(|it| it.unwrap_or(or) as usize).map_err(wrong)
        };
        let (from, to) = (frame("from", 0)?, frame("to", last)?);
        if from > to {
            return Err(wrong("`from` comes after `to`; use `backward` as its `direction`".into()));
        }
        let way = text(it, "direction").unwrap_or(Way::Forward.name());
        let way = Way::of(way).ok_or_else(|| {
            wrong(format!("there is no direction `{way}`; use forward, backward or ping-pong"))
        })?;
        Ok(Animation { name: name.to_owned(), from, to, way, color: COLORS[at % COLORS.len()] })
    })
    .collect()
}

/// Writes a sprite from text, or one layer of a sprite that is there.
pub fn write(tools: &Tools, given: &Value) -> Answer {
    let path = tools.file(given)?;
    let name = tools.named(&path);
    let pictures = pictures(given)?;
    let size = [pictures[0].0.width(), pictures[0].0.height()];
    let animations = animations(given, pictures.len())?;
    if name.ends_with(".png") {
        if pictures.len() > 1 || !animations.is_empty() {
            return Err(format!("`{name}` can only have one frame; a `.sprite` can have more"));
        }
        let folder = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder).map_err(|why| format!("can't write `{name}`: {why}"))?;
        put(&path, &name, &png(&pictures[0].0)?)?;
        let sprite = Sprite::from_image(pictures[0].0.clone());
        return shown(&name, "", &sprite);
    }
    let is_tiles = name.ends_with(".tiles");
    if !name.ends_with(".sprite") && !is_tiles {
        return Err(format!("`{name}` has to end with `.sprite`, `.tiles` or `.png`"));
    }
    if is_tiles && (pictures.len() > 1 || !animations.is_empty()) {
        return Err(format!("`{name}` has one image with all of its tiles, and no frames"));
    }

    let is_new = !path.exists();
    let mut file =
        if is_new { SpriteFile::new(Sprite::new(size[0], size[1])) } else { open(&path, &name)? };
    let sprite = &mut file.sprite;
    let at = match text(given, "layer") {
        Some(wanted) if is_new => {
            wanted.clone_into(&mut sprite.layers[0].name);
            0
        }
        Some(wanted) => match layer(sprite, wanted) {
            Ok(at) => at,
            Err(_) => {
                let id = sprite.add_layer(None);
                let at = sprite.place(id).unwrap_or(0);
                wanted.clone_into(&mut sprite.layers[at].name);
                at
            }
        },
        None if sprite.layers.len() > 1 => {
            return Err(format!(
                "`{name}` has several layers; say which `layer` to draw on: {}. A name that isn't \
                 there makes a new one on top",
                layers(sprite)
            ));
        }
        None => 0,
    };
    let is_alone = sprite.layers.len() == 1;
    if size != [sprite.width, sprite.height] {
        if !is_alone {
            return Err(format!(
                "`{name}` is {} by {} pixels, so a layer of it has to be as well",
                sprite.width, sprite.height
            ));
        }
        [sprite.width, sprite.height] = size;
    }
    let count = sprite.frames.len();
    if is_alone && pictures.len() < count {
        sprite.remove_frames(pictures.len()..count);
    }
    while sprite.frames.len() < pictures.len() {
        sprite.add_frame(sprite.frames.len() - 1, Begin::Empty);
    }
    for (frame, (image, time)) in pictures.iter().enumerate() {
        sprite.take(at, frame);
        if !image.is_clear() {
            sprite.put(at, frame, Cel { at: [0, 0], image: image.clone(), opacity: 255 });
        }
        sprite.frames[frame] = Frame { time: *time };
    }
    if !animations.is_empty() || is_new {
        sprite.animations = animations;
    }
    for color in palette(given)?.into_values().filter(|it| it[3] > 0) {
        if !sprite.palette.contains(&color) {
            sprite.palette.push(color);
        }
    }
    let bytes = bytes_of(&path, &name, &file)?;
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|why| format!("can't write `{name}`: {why}"))?;
    put(&path, &name, &bytes)?;
    // The image that the sprite keeps beside it for the game, as when it is saved in Lumen Studio.
    let mut also = String::new();
    if let Some(export) = file.exports.as_deref().filter(|it| it.ends_with(".png")) {
        put(&folder.join(export), export, &png(&file.sprite.sheet())?)?;
        also = format!(" `{export}` beside it was updated.");
    }
    shown(&name, &also, &file.sprite)
}

fn put(path: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    write_file(path, bytes).map_err(|why| format!("can't write `{name}`: {why}"))
}

/// What was made of it, to be looked at.
fn shown(name: &str, also: &str, sprite: &Sprite) -> Answer {
    let (about, image) = sheets::sprite(sprite);
    let text = format!("Saved `{name}`: {about}{also}");
    Ok(vec![Block::Text(text), Block::Picture(png(&image)?)])
}
