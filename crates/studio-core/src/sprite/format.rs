//! The files that sprites are kept in.
//!
//! A `.sprite` is an ordinary ZIP. In it are `sprite.json`, which says what there is, a PNG for
//! each cel, and `sheet.png`, which has every frame as a game shows them. So whoever wants to get
//! at a sprite without this editor needs nothing but an unzipper.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use rune_codecs::png::{
    BitDepth, ColorType, EncodeOptions, FilterStrategy, decode_rgba8, encode_raw, encode_rgba8,
};
use rune_codecs::{CodecError, DecodeLimits};
use rune_json::{Value, parse_owned};

use super::blend::Blend;
use super::image::{Area, Image, Rgba};
use super::model::{Animation, Cel, Frame, Id, Layer, MOST_SIDE, Sprite, USUAL_TIME, Way};
use super::palette::colors_of;
use super::slices::{Reference, Slice};
use crate::zip;

/// How the files of a sprite end.
pub const ENDING: &str = "sprite";

/// What is written now. What is newer isn't read, because it would lose something.
const VERSION: u64 = 1;

/// What the JSON of a sprite is called in its file.
pub const ABOUT: &str = "sprite.json";
/// What the picture with every frame is called in there.
pub const SHEET: &str = "sheet.png";
const CELS: &str = "cels/";
/// In a folder, so that a game leaves it alone.
const REFERENCE: &str = "editor/reference.png";

/// What a file has.
#[derive(Clone, Debug, PartialEq)]
pub struct SpriteFile {
    /// The sprite.
    pub sprite: Sprite,
    /// The picture beside it that a game uses, and that is written whenever this is.
    pub exports: Option<String>,
    /// What this version doesn't know, which stays in the file.
    rest: Rest,
}

type Fields = Vec<(String, Value)>;

#[derive(Clone, Debug, Default, PartialEq)]
struct Rest {
    fields: Fields,
    layers: BTreeMap<Id, Fields>,
    files: Vec<zip::Entry>,
}

const KNOWN: [&str; 12] = [
    "version",
    "width",
    "height",
    "sheet",
    "columns",
    "export",
    "frames",
    "animations",
    "layers",
    "palette",
    "slices",
    "reference",
];
const KNOWN_OF_LAYER: [&str; 10] =
    ["id", "name", "type", "visible", "locked", "linked", "expanded", "opacity", "blend", "parent"];

/// A colour as `#rrggbb`, with two more figures if it isn't solid.
pub fn hex([r, g, b, a]: Rgba) -> String {
    let solid = format!("#{r:02x}{g:02x}{b:02x}");
    if a == 255 { solid } else { format!("{solid}{a:02x}") }
}

/// The colour that three, six or eight figures stand for, with `#` or without.
pub fn color(text: &str) -> Option<Rgba> {
    let text = text.trim().trim_start_matches('#');
    if !text.bytes().all(|it| it.is_ascii_hexdigit()) {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    match text.len() {
        3 => {
            let part = |at: usize| Some(u8::from_str_radix(text.get(at..=at)?, 16).ok()? * 17);
            Some([part(0)?, part(1)?, part(2)?, 255])
        }
        6 => Some([part(0)?, part(2)?, part(4)?, 255]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

/// A picture as a PNG. One with few colors, as pixel art is, has a list of them and numbers in it,
/// which is much smaller.
pub fn png(image: &Image) -> Result<Vec<u8>, String> {
    let (wide, tall) = (image.width() as u32, image.height() as u32);
    let bytes = image.bytes();
    let written = match palette(&bytes) {
        Some(colors) => indexed(wide, tall, &bytes, &colors),
        None => encode_rgba8(wide, tall, &bytes),
    };
    written.map_err(|why| format!("can't write an image: {why}"))
}

/// The colors of a picture, if a list of them can have all. Those that aren't solid come first,
/// as only they say how much of them is seen.
fn palette(bytes: &[u8]) -> Option<Vec<Rgba>> {
    let mut colors = BTreeSet::new();
    let mut last = None;
    for &[r, g, b, a] in bytes.as_chunks().0 {
        let it = [a, r, g, b];
        if last.replace(it) != Some(it) && colors.insert(it) && colors.len() > 256 {
            return None;
        }
    }
    let colors = colors.into_iter().map(|[a, r, g, b]| [r, g, b, a]);
    Some(colors.collect()).filter(|it: &Vec<Rgba>| !it.is_empty())
}

fn indexed(wide: u32, tall: u32, bytes: &[u8], colors: &[Rgba]) -> Result<Vec<u8>, CodecError> {
    let (depth, bits) = match colors.len() {
        ..=2 => (BitDepth::One, 1),
        3..=4 => (BitDepth::Two, 2),
        5..=16 => (BitDepth::Four, 4),
        _ => (BitDepth::Eight, 8),
    };
    let numbers: HashMap<&Rgba, u8> =
        colors.iter().enumerate().map(|(at, it)| (it, at as u8)).collect();
    // Each row begins in a byte of its own.
    let row = |row: &[u8]| {
        let mut out = vec![0_u8; (wide as usize * bits).div_ceil(8)];
        for (x, it) in row.as_chunks::<4>().0.iter().enumerate() {
            out[x * bits / 8] |= numbers[it] << (8 - bits - x * bits % 8);
        }
        out
    };
    let rows: Vec<u8> = bytes.chunks_exact(wide as usize * 4).flat_map(row).collect();
    let solid: Vec<[u8; 3]> = colors.iter().map(|[r, g, b, _]| [*r, *g, *b]).collect();
    let seen: Vec<u8> = colors.iter().map(|it| it[3]).take_while(|it| *it < 255).collect();
    let seen = Some(&seen[..]).filter(|it| !it.is_empty());
    let options =
        EncodeOptions { compression: 9, filter: FilterStrategy::None, ..EncodeOptions::default() };
    encode_raw(wide, tall, ColorType::Indexed, depth, &rows, Some(&solid), seen, &options)
}

/// The picture that a PNG shows.
pub fn from_png(bytes: &[u8]) -> Result<Image, String> {
    let limits = DecodeLimits::default();
    let picture = decode_rgba8(bytes, limits).map_err(|why| format!("can't be read: {why}"))?;
    let (width, height) = (picture.info.width, picture.info.height);
    let most = MOST_SIDE as u32;
    if width > most || height > most {
        return Err(format!("is {width} by {height} pixels, and {most} is the most on a side"));
    }
    Ok(Image::from_bytes(width, height, &picture.pixels))
}

fn entry(name: &str, value: impl Into<Value>) -> (String, Value) {
    (name.to_owned(), value.into())
}

impl SpriteFile {
    /// One for a sprite that has no file yet.
    pub fn new(sprite: Sprite) -> SpriteFile {
        SpriteFile { sprite, exports: None, rest: Rest::default() }
    }

    /// The same, with other files that stay with it.
    pub fn with(self, files: Vec<zip::Entry>) -> SpriteFile {
        SpriteFile { rest: Rest { files, ..self.rest }, ..self }
    }

    /// The bytes of the file.
    pub fn write(&self) -> Result<Vec<u8>, String> {
        zip::write(&self.files()?)
    }

    /// What is in the file.
    pub fn files(&self) -> Result<Vec<zip::Entry>, String> {
        let sprite = &self.sprite;
        // Cels that several frames show are one picture, and those that are clear are none.
        let mut pictures: BTreeMap<Id, (String, [i32; 2])> = BTreeMap::new();
        let sheet = sprite.sheet();
        let mut files = Vec::new();
        for (id, cel) in &sprite.cels {
            let bounds = cel.bounds();
            if bounds.is_empty() {
                continue;
            }
            // The only one there is looks like the whole, and isn't in the file twice.
            let all = sprite.area();
            let is_all = |it: &Cel| it.image.part(all.moved([-it.at[0], -it.at[1]])) == sheet;
            if sprite.frames.len() == 1 && bounds.and(all) == bounds && is_all(cel) {
                pictures.insert(*id, (SHEET.to_owned(), [0, 0]));
                continue;
            }
            let name = format!("{CELS}{}.png", files.len() + 1);
            let image = cel.image.part(bounds.moved([-cel.at[0], -cel.at[1]]));
            files.push((name.clone(), png(&image)?));
            pictures.insert(*id, (name, [bounds.x, bounds.y]));
        }
        let frames = sprite.frames.iter().map(|it| Value::from(vec![entry("duration", it.time)]));
        let animations = sprite.animations.iter().map(|it| {
            Value::from(vec![
                entry("name", &it.name),
                entry("from", it.from),
                entry("to", it.to),
                entry("direction", it.way.name()),
                entry("color", hex(it.color)),
            ])
        });
        let layers = sprite.layers.iter().map(|it| self.layer(it, &pictures));
        let mut about = vec![
            entry("version", VERSION),
            entry("width", sprite.width),
            entry("height", sprite.height),
            entry("sheet", SHEET),
            entry("columns", sprite.grid()[0]),
        ];
        about.extend(self.exports.as_ref().map(|it| entry("export", it)));
        about.extend([
            entry("frames", frames.collect::<Vec<_>>()),
            entry("animations", animations.collect::<Vec<_>>()),
            entry("layers", layers.collect::<Vec<_>>()),
            entry(
                "palette",
                sprite.palette.iter().map(|it| hex(*it).into()).collect::<Vec<Value>>(),
            ),
        ]);
        if !sprite.slices.is_empty() {
            let slices = sprite.slices.iter().map(|it| {
                let Area { x, y, w, h } = it.area;
                let place = [("x", x), ("y", y), ("width", w), ("height", h)];
                let place = place.map(|(name, it)| entry(name, it));
                Value::from([vec![entry("name", &it.name)], place.to_vec()].concat())
            });
            about.push(entry("slices", slices.collect::<Vec<_>>()));
        }
        if let Some(it) = &sprite.reference {
            files.push((REFERENCE.to_owned(), png(&it.image)?));
            let reference = vec![
                entry("image", REFERENCE),
                entry("x", it.at[0]),
                entry("y", it.at[1]),
                entry("width", it.width),
                entry("opacity", it.opacity),
                entry("visible", it.is_visible),
            ];
            about.push(entry("reference", reference));
        }
        about.extend(self.rest.fields.iter().cloned());
        let about = Value::from(about).to_string_pretty();
        let about = about.map_err(|why| format!("can't write what is in the sprite: {why}"))?;
        let mut all =
            vec![(ABOUT.to_owned(), about.into_bytes()), (SHEET.to_owned(), png(&sheet)?)];
        all.append(&mut files);
        all.extend(self.rest.files.iter().cloned());
        Ok(all)
    }

    /// The same for a file that has this as its picture. That is only the sheet if there is one
    /// layer, as a new sprite has it, and nobody chose the colors.
    pub fn picture_files(&self) -> Result<Vec<zip::Entry>, String> {
        let mut files = self.files()?;
        let sprite = &self.sprite;
        let (own, usual) = (&sprite.layers[0], &Sprite::new(1, 1).layers[0]);
        let is_usual = sprite.is_plain()
            && own.name == usual.name
            && [own.is_locked, own.is_linked] == [usual.is_locked, usual.is_linked]
            && !files.iter().any(|it| it.0.starts_with(CELS));
        let is_known = self.rest.fields.is_empty() && self.rest.layers.is_empty();
        let colors = &sprite.palette;
        let has_own_colors = !colors.is_empty() && *colors != colors_of(sprite);
        if is_usual && is_known && self.exports.is_none() && !has_own_colors {
            files.retain(|it| it.0 != ABOUT);
        }
        Ok(files)
    }

    fn layer(&self, layer: &Layer, pictures: &BTreeMap<Id, (String, [i32; 2])>) -> Value {
        let cels = layer.cels.iter().enumerate().filter_map(|(frame, id)| {
            let id = (*id)?;
            let (image, [x, y]) = pictures.get(&id)?;
            let mut cel =
                vec![entry("frame", frame), entry("x", *x), entry("y", *y), entry("image", image)];
            let opacity = self.sprite.cels[&id].opacity;
            if opacity < 255 {
                cel.push(entry("opacity", opacity));
            }
            Some(Value::from(cel))
        });
        let mut all = vec![
            entry("id", layer.id),
            entry("name", &layer.name),
            entry("type", if layer.is_group { "group" } else { "layer" }),
            entry("visible", layer.is_visible),
            entry("locked", layer.is_locked),
            entry("opacity", layer.opacity),
            entry("blend", layer.blend.name()),
        ];
        all.extend(layer.inside.map(|it| entry("parent", it)));
        if layer.is_group {
            all.push(entry("expanded", layer.is_open));
        } else {
            all.push(entry("linked", layer.is_linked));
            all.push(entry("cels", cels.collect::<Vec<_>>()));
        }
        all.extend(self.rest.layers.get(&layer.id).into_iter().flatten().cloned());
        Value::from(all)
    }

    /// Reads a file.
    pub fn read(bytes: &[u8]) -> Result<SpriteFile, String> {
        SpriteFile::of(zip::read(bytes)?)
    }

    /// The sprite that is in some files. What is no part of it stays with it.
    pub fn of(mut files: Vec<zip::Entry>) -> Result<SpriteFile, String> {
        let about = files.iter().position(|it| it.0 == ABOUT);
        let about = about.ok_or_else(|| format!("there is no `{ABOUT}` in it"))?;
        let about = String::from_utf8(files.remove(about).1)
            .map_err(|_| format!("`{ABOUT}` in it is not text"))?;
        let about =
            parse_owned(&about).map_err(|why| format!("`{ABOUT}` in it can't be read: {why}"))?;
        let version = about.get("version").and_then(Value::as_u64);
        match version {
            Some(1..=VERSION) => {}
            Some(_) => {
                return Err("it was made with a newer version of Lumen Studio".to_owned());
            }
            None => return Err(format!("`{ABOUT}` in it has no version")),
        }
        let side = |name: &str| {
            let side = about.get(name).and_then(Value::as_i64);
            let side = side.filter(|it| (1..=i64::from(MOST_SIDE)).contains(it));
            side.map(|it| it as i32).ok_or_else(|| format!("`{name}` in it can't be right"))
        };
        let mut sprite = Sprite::new(side("width")?, side("height")?);
        let frames = list(&about, "frames").iter().map(|it| Frame {
            time: it
                .get("duration")
                .and_then(Value::as_u64)
                .map_or(USUAL_TIME, |it| u32::try_from(it).unwrap_or(USUAL_TIME).max(1)),
        });
        sprite.frames = frames.collect();
        if sprite.frames.is_empty() {
            return Err("there is no frame in it".to_owned());
        }
        let columns = about.get("columns").and_then(Value::as_u64).unwrap_or(0) as usize;
        sprite.columns = if columns >= sprite.frames.len() { 0 } else { columns };
        let colors = list(&about, "palette").iter();
        sprite.palette = colors.filter_map(|it| color(it.as_str()?)).collect();
        sprite.animations = list(&about, "animations")
            .iter()
            .filter_map(|it| animation(it, sprite.frames.len()))
            .collect();
        sprite.slices = list(&about, "slices").iter().filter_map(|it| slice(it, &sprite)).collect();
        sprite.reference = reference(&about, &files)?;
        let mut rest = Rest::default();
        // A game that was built comes without its layers. Then there is one, with all that is seen.
        let has_layers = files.iter().any(|it| it.0.starts_with(CELS));
        let sheet = files.iter().find(|it| it.0 == SHEET).filter(|_| !has_layers);
        match sheet.filter(|_| names_cels(&about)) {
            Some(sheet) => {
                let image = from_png(&sheet.1).map_err(|why| format!("`{SHEET}` in it {why}"))?;
                sprite.take_sheet(&image);
            }
            None => read_layers(&mut sprite, &about, &files, &mut rest)?,
        }
        let is_known = |it: &zip::Entry| {
            [SHEET, REFERENCE].contains(&&*it.0)
                || (it.0.starts_with(CELS) && it.0.ends_with(".png"))
        };
        files.retain(|it| !is_known(it));
        rest.files = files;
        rest.fields = unknown(&about, &KNOWN);
        let exports = about.get("export").and_then(Value::as_str);
        // Only a file right beside it, wherever that says.
        let exports = exports.filter(|it| !it.contains(['/', '\\', ':']) && *it != "..");
        Ok(SpriteFile { sprite, exports: exports.map(str::to_owned), rest })
    }
}

fn list<'a>(of: &'a Value, name: &str) -> &'a [Value] {
    of.get(name).and_then(Value::as_array).unwrap_or_default()
}

fn unknown(of: &Value, known: &[&str]) -> Fields {
    let fields = of.as_object().unwrap_or_default().iter();
    fields.filter(|it| !known.contains(&it.0.as_str())).cloned().collect()
}

fn animation(it: &Value, count: usize) -> Option<Animation> {
    let frame = |name: &str| {
        let frame = it.get(name).and_then(Value::as_u64)? as usize;
        (frame < count).then_some(frame)
    };
    let (from, to) = (frame("from")?, frame("to")?);
    Some(Animation {
        name: it.get("name")?.as_str()?.to_owned(),
        from: from.min(to),
        to: from.max(to),
        way: it.get("direction").and_then(Value::as_str).and_then(Way::of).unwrap_or(Way::Forward),
        color: it.get("color").and_then(Value::as_str).and_then(color).unwrap_or([128; 4]),
    })
}

fn whole(of: &Value, name: &str) -> Option<i32> {
    let most = i64::from(MOST_SIDE) * 2;
    of.get(name).and_then(Value::as_i64).map(|it| it.clamp(-most, most) as i32)
}

fn slice(it: &Value, sprite: &Sprite) -> Option<Slice> {
    let side = |name| whole(it, name);
    let area = Area::new(side("x")?, side("y")?, side("width")?, side("height")?);
    let area = area.and(sprite.area());
    let name = it.get("name")?.as_str()?.to_owned();
    (!area.is_empty()).then_some(Slice { name, area })
}

fn reference(about: &Value, files: &[zip::Entry]) -> Result<Option<Reference>, String> {
    let Some(it) = about.get("reference") else { return Ok(None) };
    let Some(file) = files.iter().find(|it| it.0 == REFERENCE) else { return Ok(None) };
    let image = from_png(&file.1).map_err(|why| format!("`{REFERENCE}` in it {why}"))?;
    Ok(Some(Reference {
        image: Rc::new(image),
        at: [whole(it, "x").unwrap_or(0), whole(it, "y").unwrap_or(0)],
        width: whole(it, "width").unwrap_or(1).max(1),
        opacity: byte(it, "opacity"),
        is_visible: it.get("visible").and_then(Value::as_bool).unwrap_or(true),
    }))
}

/// Whether a sprite has more than the picture of it as a whole.
fn names_cels(about: &Value) -> bool {
    let cels = list(about, "layers").iter().flat_map(|it| list(it, "cels"));
    let mut names = cels.filter_map(|it| it.get("image")?.as_str());
    names.any(|it| it.starts_with(CELS))
}

fn read_layers(
    sprite: &mut Sprite,
    about: &Value,
    files: &[zip::Entry],
    rest: &mut Rest,
) -> Result<(), String> {
    let count = sprite.frames.len();
    (sprite.layers, sprite.next) = (Vec::new(), 1);
    // Layers have to be told apart, and cels get numbers after theirs.
    let number = |it: &Value, name: &str| {
        it.get(name).and_then(Value::as_u64).and_then(|it| Id::try_from(it).ok())
    };
    let layers = list(about, "layers");
    for it in layers {
        let id = number(it, "id").filter(|id| *id < Id::MAX / 2 && sprite.place(*id).is_none());
        let id = id.ok_or("two layers in it can't be told apart")?;
        sprite.next = sprite.next.max(id + 1);
        let is = |name: &str, usual: bool| it.get(name).and_then(Value::as_bool).unwrap_or(usual);
        let is_group = it.get("type").and_then(Value::as_str) == Some("group");
        sprite.layers.push(Layer {
            id,
            name: it.get("name").and_then(Value::as_str).unwrap_or("Layer").to_owned(),
            is_visible: is("visible", true),
            is_locked: is("locked", false),
            is_linked: is("linked", false),
            opacity: byte(it, "opacity"),
            blend: it.get("blend").and_then(Value::as_str).and_then(Blend::of).unwrap_or_default(),
            inside: number(it, "parent"),
            is_group,
            is_open: is("expanded", true),
            cels: vec![None; count],
        });
        let known: Vec<&str> = KNOWN_OF_LAYER.into_iter().chain(["cels"]).collect();
        let more = unknown(it, &known);
        if !more.is_empty() {
            rest.layers.insert(id, more);
        }
    }
    if sprite.layers.iter().all(|it| it.is_group) {
        return Err("there is no layer in it".to_owned());
    }
    // A group comes after what is in it, which also means that none is in itself.
    for at in 0..sprite.layers.len() {
        let inside = sprite.layers[at].inside.and_then(|id| sprite.place(id));
        let is_right = inside.is_some_and(|to| to > at && sprite.layers[to].is_group);
        if !is_right {
            sprite.layers[at].inside = None;
        }
    }
    // The same picture at the same place is the same cel, which several frames show.
    let mut cels: BTreeMap<(usize, String, [i32; 2], u8), Id> = BTreeMap::new();
    for (at, it) in layers.iter().enumerate() {
        if sprite.layers[at].is_group {
            continue;
        }
        for cel in list(it, "cels") {
            let place = |name: &str| cel.get(name).and_then(Value::as_i64).unwrap_or(0) as i32;
            let frame = cel.get("frame").and_then(Value::as_u64).unwrap_or(u64::MAX);
            let picture = cel.get("image").and_then(Value::as_str).unwrap_or_default();
            let Some(slot) = sprite.layers[at].cels.get_mut(frame as usize) else { continue };
            let key = (at, picture.to_owned(), [place("x"), place("y")], byte(cel, "opacity"));
            if let Some(id) = cels.get(&key) {
                *slot = Some(*id);
                continue;
            }
            let file = files.iter().find(|it| it.0 == picture);
            let file = file.ok_or_else(|| format!("the image `{picture}` isn't in it"))?;
            let image = from_png(&file.1).map_err(|why| format!("`{picture}` in it {why}"))?;
            let id = sprite.next;
            sprite.next += 1;
            *slot = Some(id);
            let most = MOST_SIDE * 2;
            let spot = key.2.map(|it| it.clamp(-most, most));
            sprite.cels.insert(id, Rc::new(Cel { at: spot, image, opacity: key.3 }));
            cels.insert(key, id);
        }
    }
    Ok(())
}

fn byte(of: &Value, name: &str) -> u8 {
    of.get(name).and_then(Value::as_u64).map_or(255, |it| it.min(255) as u8)
}

#[cfg(test)]
mod tests {
    use super::super::model::Begin;
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];

    fn hero() -> SpriteFile {
        let mut sprite = Sprite::new(4, 3);
        let dot = |at| Cel { at, image: Image::from_fn(2, 1, |_| RED), opacity: 200 };
        sprite.put(0, 0, dot([1, 1]));
        sprite.add_frame(0, Begin::Copy);
        sprite.add_frame(1, Begin::Link);
        sprite.frames[1].time = 40;
        sprite.add_layer(Some(0));
        sprite.add_group(Some(1));
        sprite.put(1, 2, dot([-1, 2]));
        sprite.layers[1].name = "Hat \"1\"".to_owned();
        sprite.layers[1].blend = Blend::Multiply;
        sprite.layers[0].is_locked = true;
        sprite.palette = vec![RED, [1, 2, 3, 4]];
        sprite.columns = 2;
        let color = [9, 9, 9, 255];
        let run = Animation { name: "run".to_owned(), from: 1, to: 2, way: Way::PingPong, color };
        sprite.animations.push(run);
        sprite.slices.push(Slice { name: "head".to_owned(), area: Area::new(1, 0, 2, 2) });
        let photo = Image::from_fn(3, 5, |[x, _]| [x as u8, 9, 9, 255]);
        sprite.reference = Some(Reference { opacity: 70, ..Reference::new(photo, sprite.area()) });
        SpriteFile { exports: Some("hero.png".to_owned()), ..SpriteFile::new(sprite) }
    }

    /// What is in it, without the numbers of cels, which are other ones after reading.
    fn seen(sprite: &Sprite) -> String {
        let mut all = format!("{:?}{:?}{:?}", sprite.frames, sprite.animations, sprite.palette);
        for (at, layer) in sprite.layers.iter().enumerate() {
            let bare = Layer { cels: Vec::new(), ..layer.clone() };
            all += &format!("{bare:?}");
            for frame in 0..sprite.frames.len() {
                all += &format!("{:?}{}", sprite.cel(at, frame), sprite.is_shared(at, frame));
            }
        }
        all
    }

    #[test]
    fn a_file_has_everything_that_is_in_a_sprite() {
        let file = hero();
        let read = SpriteFile::read(&file.write().unwrap()).unwrap();
        assert_eq!(seen(&read.sprite), seen(&file.sprite));
        assert_eq!(read.sprite.slices, file.sprite.slices);
        assert_eq!(read.sprite.reference, file.sprite.reference);
        assert_eq!(read.exports.as_deref(), Some("hero.png"));
        assert_eq!((read.sprite.width, read.sprite.height, read.sprite.columns), (4, 3, 2));
        assert_eq!(read.write().unwrap(), file.write().unwrap(), "and is the same the next time");
    }

    #[test]
    fn it_is_an_ordinary_archive_with_a_sheet_in_it() {
        let file = hero();
        let files = zip::read(&file.write().unwrap()).unwrap();
        let names: Vec<_> = files.iter().map(|it| it.0.as_str()).collect();
        let cels = ["cels/1.png", "cels/2.png", "cels/3.png"];
        assert_eq!(names, [&["sprite.json", "sheet.png"][..], &cels, &[REFERENCE]].concat());
        assert_eq!(from_png(&files[1].1).unwrap(), file.sprite.sheet());
        let about = std::str::from_utf8(&files[0].1).unwrap();
        assert!(about.contains("\"direction\": \"ping-pong\""), "{about}");
        assert!(about.contains("\"#01020304\""), "{about}");
    }

    fn changed(from: &str, to: &str) -> Result<SpriteFile, String> {
        let mut files = zip::read(&hero().write().unwrap()).unwrap();
        let about = String::from_utf8(files[0].1.clone()).unwrap();
        assert!(about.contains(from), "{about}");
        files[0].1 = about.replacen(from, to, 1).into_bytes();
        files.push(("notes.txt".to_owned(), b"mine".to_vec()));
        SpriteFile::read(&zip::write(&files).unwrap())
    }

    #[test]
    fn what_is_not_known_stays() {
        let file = changed("\"version\": 1,", "\"version\": 1, \"mood\": \"good\",").unwrap();
        let file = SpriteFile::read(&file.write().unwrap()).unwrap();
        let files = zip::read(&file.write().unwrap()).unwrap();
        assert!(std::str::from_utf8(&files[0].1).unwrap().contains("\"mood\": \"good\""));
        assert!(files.contains(&("notes.txt".to_owned(), b"mine".to_vec())));
        let file = changed("\"type\": \"layer\",", "\"type\": \"layer\", \"z\": 4,").unwrap();
        let files = zip::read(&file.write().unwrap()).unwrap();
        assert!(std::str::from_utf8(&files[0].1).unwrap().contains("\"z\": 4"));
    }

    #[test]
    fn a_picture_is_the_same_after_writing_it() {
        for count in [1, 2, 3, 16, 17, 256, 257, 400] {
            // Some are clear in part, and the rows don't end with a byte.
            let color = |at: i32| [at as u8, (at / 256) as u8, 7, (at * 90).min(255) as u8];
            let image = Image::from_fn(21, 23, |[x, y]| color((y * 21 + x) % count));
            assert_eq!(from_png(&png(&image).unwrap()).unwrap(), image, "{count} colors");
        }
        let flat = Image::from_fn(64, 64, |[x, y]| if x > y { RED } else { [0; 4] });
        assert!(png(&flat).unwrap().len() < 300);
    }

    #[test]
    fn what_is_drawn_on_one_layer_is_in_it_once() {
        let mut image = Image::new(6, 5);
        image.set([2, 3], RED);
        let file = SpriteFile::new(Sprite::from_image(image.clone()));
        let names = |it: &SpriteFile| -> Vec<String> {
            it.files().unwrap().into_iter().map(|it| it.0).collect()
        };
        assert_eq!(names(&file), [ABOUT, SHEET]);
        let count = |it: &SpriteFile| it.picture_files().unwrap().len();
        assert_eq!(count(&file), 1, "the sheet says all of it");
        let mut other = file.clone();
        other.sprite.palette = vec![[9; 4]];
        assert_eq!(count(&other), 2);
        let mut other = file.clone();
        other.sprite.layers[0].name = "Grass".to_owned();
        assert_eq!(count(&other), 2);
        let mut again = SpriteFile::read(&file.write().unwrap()).unwrap();
        assert_eq!(seen(&again.sprite), seen(&file.sprite));
        // What is beside the canvas would be lost.
        again.sprite.put(0, 0, Cel { at: [3, 0], image: image.clone(), opacity: 255 });
        again.sprite.put(0, 0, Cel { at: [5, 0], image, opacity: 255 });
        assert_eq!(names(&again), [ABOUT, SHEET, "cels/1.png"]);
    }

    #[test]
    fn a_sprite_without_its_layers_shows_the_same() {
        let whole = hero();
        let mut files = whole.files().unwrap();
        files.retain(|it| !it.0.contains('/'));
        let less = SpriteFile::of(files).unwrap();
        assert_eq!((less.sprite.layers.len(), less.sprite.frames.len()), (1, 3));
        assert_eq!(less.sprite.sheet(), whole.sprite.sheet());
        assert_eq!(less.sprite.animations, whole.sprite.animations);
        assert_eq!(less.sprite.reference, None);
    }

    #[test]
    fn it_says_what_is_wrong_with_a_file() {
        let why = |from, to| changed(from, to).err().unwrap_or_default();
        assert_eq!(
            why("\"version\": 1", "\"version\": 2"),
            "it was made with a newer version of Lumen Studio"
        );
        assert_eq!(why("\"width\": 4", "\"width\": 0"), "`width` in it can't be right");
        assert_eq!(why("cels/2.png", "cels/9.png"), "the image `cels/9.png` isn't in it");
        assert!(why("{", "[").starts_with("`sprite.json` in it can't be read: "));
        assert!(SpriteFile::read(b"nothing").is_err());
        let file = changed("\"export\": \"hero.png\"", "\"export\": \"../../hero.png\"");
        assert_eq!(file.unwrap().exports, None, "it never writes anywhere else");
    }

    #[test]
    fn colors_are_read_as_people_write_them() {
        assert_eq!(color("#ff0000"), Some(RED));
        assert_eq!(color(" f00"), Some(RED));
        assert_eq!(color("FF000080"), Some([255, 0, 0, 128]));
        assert_eq!((color("#ff"), color("#gg0000"), color("ééé")), (None, None, None));
        assert_eq!((hex(RED), hex([1, 2, 3, 4])), ("#ff0000".into(), "#01020304".into()));
    }
}
