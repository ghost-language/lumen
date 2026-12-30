//! What is known of the tiles in a picture, and its file.
//!
//! A `.tiles` is JSON beside the picture. Every map that uses the picture shares it, so a tile is
//! made solid once and not in each level.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use rune_json::Value;

use super::object::MapValue;
use super::patch::Sides;
use super::shape::TileShape;
use super::text::{self, entry, list, unknown, whole, word};
use crate::sprite::{Area, Lattice, Rgba, color, hex};

/// How the files of sheets end.
pub const TILES_ENDING: &str = "tiles";

const VERSION: i64 = 1;
const KNOWN: [&str; 15] = [
    "version",
    "image",
    "source",
    "tileWidth",
    "tileHeight",
    "margin",
    "spacing",
    "solid",
    "shapes",
    "oneWay",
    "flags",
    "animations",
    "autoTiles",
    "depth",
    "values",
];

/// A file that a picture was copied from. Whoever changes that later in another app is told, and can
/// copy it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// Its path, from the folder of the file that has the copy.
    pub file: String,
    /// What the file was then.
    pub checksum: String,
}

/// Tells one file from another.
pub fn checksum(bytes: &[u8]) -> String {
    format!("{:08x}", rune_deflate::crc32(bytes))
}

/// A tile that shows others, one after the other, such as water.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    /// The tiles that are shown.
    pub frames: Vec<u32>,
    /// How long each is, in milliseconds.
    pub time: u32,
}

/// Tiles that belong together and have edges, such as those of a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    /// What it is called.
    pub name: String,
    /// What it is marked with.
    pub color: Rgba,
    /// Its tiles, and on which sides each goes on.
    pub tiles: BTreeMap<u32, Sides>,
    /// Those that come up more often than once where several fit.
    pub often: BTreeMap<u32, u32>,
    /// The names of others that it goes on into, such as a path into a bridge.
    pub joins: Vec<String>,
    /// Those that were made from quarters of the others.
    pub made: BTreeSet<u32>,
    /// The first of RPG Maker's tiles, in files of Lumen 1.0. They are painted like all others once
    /// it is known where they are: see [`TileSet::paint_makers`].
    pub maker: Option<u32>,
    /// The tile that stands for all of them where they are chosen, if somebody said which.
    pub shown: Option<u32>,
}

impl Terrain {
    /// One without tiles.
    pub fn new(name: &str, color: Rgba) -> Terrain {
        Terrain {
            name: name.to_owned(),
            color,
            tiles: BTreeMap::new(),
            often: BTreeMap::new(),
            joins: Vec::new(),
            made: BTreeSet::new(),
            maker: None,
            shown: None,
        }
    }

    /// How often a tile comes up, beside others that fit as well.
    pub fn often(&self, tile: u32) -> u32 {
        self.often.get(&tile).copied().unwrap_or(1)
    }

    /// The tiles that have the same shape as one of them, and that one.
    pub fn like(&self, tile: u32) -> Vec<u32> {
        let Some(sides) = self.tiles.get(&tile).map(|it| it.plain()) else { return Vec::new() };
        self.tiles.iter().filter(|it| it.1.plain() == sides).map(|it| *it.0).collect()
    }

    /// The tile that stands for all of them, at the pointer and in lists: the one that somebody
    /// chose, or one from the middle, which is the one that comes up the most.
    pub fn face(&self) -> Option<u32> {
        let first = |it: &(&u32, &Sides)| (it.1.count(), self.often(*it.0), Reverse(*it.0));
        self.shown.or_else(|| self.tiles.iter().max_by_key(first).map(|it| *it.0))
    }

    /// The tile that shows a shape, if there is such a one.
    pub fn with_shape(&self, sides: Sides) -> Option<u32> {
        self.tiles.iter().find(|it| it.1.plain() == sides).map(|it| *it.0)
    }

    /// Forgets a tile.
    pub fn remove(&mut self, tile: u32) {
        self.tiles.remove(&tile);
        self.often.remove(&tile);
        self.made.remove(&tile);
    }
}

/// Something that tiles are or aren't, such as `ladder` or `water`, which a game asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Flag {
    /// What it is called.
    pub name: String,
    /// What it is marked with.
    pub color: Rgba,
    /// The tiles that have it.
    pub tiles: BTreeSet<u32>,
}

/// What is known of the tiles in a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct TileSet {
    /// The path of the picture, from the folder of the file.
    pub picture: String,
    /// The image of the game that the picture was copied from, if it was from one.
    pub source: Option<Source>,
    /// How large a tile is.
    pub tile: [i32; 2],
    /// How much is around all of them.
    pub margin: i32,
    /// How much is between two.
    pub spacing: i32,
    /// Those that are in the way.
    pub solid: BTreeSet<u32>,
    /// The corners of those that aren't in the way with all of the tile.
    pub shapes: BTreeMap<u32, Vec<[i32; 2]>>,
    /// Those that only hold what comes from above.
    pub platforms: BTreeSet<u32>,
    /// What else tiles are or aren't.
    pub flags: Vec<Flag>,
    /// Those that move.
    pub moving: BTreeMap<u32, Moving>,
    /// Those that find their own edges.
    pub terrains: Vec<Terrain>,
    /// Those that stand, such as the ones of a tree, and how far under the bottom of each the foot
    /// of what it is a part of is. A game draws them in the order of their feet.
    pub depth: BTreeMap<u32, i32>,
    /// What else is to be known of a tile.
    pub values: BTreeMap<u32, Vec<(String, MapValue)>>,
    /// What this version doesn't know of it, which stays in the file.
    pub rest: Vec<(String, Value)>,
}

impl TileSet {
    /// One for a picture of which nothing is known yet.
    pub fn new(picture: &str, tile: [i32; 2]) -> TileSet {
        TileSet {
            picture: picture.to_owned(),
            source: None,
            tile: tile.map(|it| it.clamp(1, 1024)),
            margin: 0,
            spacing: 0,
            solid: BTreeSet::new(),
            shapes: BTreeMap::new(),
            platforms: BTreeSet::new(),
            flags: Vec::new(),
            moving: BTreeMap::new(),
            terrains: Vec::new(),
            depth: BTreeMap::new(),
            values: BTreeMap::new(),
            rest: Vec::new(),
        }
    }

    /// Where its tiles are in the picture.
    pub fn lattice(&self) -> Lattice {
        Lattice { tile: self.tile, margin: self.margin, spacing: self.spacing }
    }

    /// How many tiles a picture of a size has across and down.
    pub fn grid(&self, picture: [i32; 2]) -> [i32; 2] {
        self.lattice().count(picture)
    }

    /// Where a tile is in a picture with so many across.
    pub fn place(&self, tile: u32, columns: i32) -> Area {
        let (tile, columns) = (tile as i32, columns.max(1));
        self.lattice().area([tile % columns, tile / columns])
    }

    /// The terrain that a tile is of, and on which sides it goes on.
    pub fn terrain_of(&self, tile: u32) -> Option<(usize, Sides)> {
        let of = |(at, it): (usize, &Terrain)| Some((at, *it.tiles.get(&tile)?));
        self.terrains.iter().enumerate().find_map(of)
    }

    /// The tile that is shown for another after some time.
    pub fn shown(&self, tile: u32, milliseconds: u64) -> u32 {
        let Some(moving) = self.moving.get(&tile).filter(|it| !it.frames.is_empty()) else {
            return tile;
        };
        let at = milliseconds / u64::from(moving.time.max(1));
        moving.frames[(at % moving.frames.len() as u64) as usize]
    }

    // Its file.

    /// The text of its file.
    pub fn write(&self) -> String {
        let mut all = vec![
            entry("version", VERSION),
            entry("image", self.picture.as_str()),
            entry("tileWidth", self.tile[0]),
            entry("tileHeight", self.tile[1]),
        ];
        if let Some(it) = &self.source {
            let source =
                vec![entry("file", it.file.as_str()), entry("checksum", it.checksum.as_str())];
            all.insert(2, entry("source", source));
        }
        for (name, it) in [("margin", self.margin), ("spacing", self.spacing)] {
            all.extend((it > 0).then(|| entry(name, it)));
        }
        if !self.solid.is_empty() {
            all.push(entry("solid", numbers(self.solid.iter())));
        }
        if !self.shapes.is_empty() {
            let shapes = self.shapes.iter().map(|(tile, corners)| {
                let shape = TileShape { corners: corners.clone(), is_platform: false };
                entry(&tile.to_string(), shape.written())
            });
            all.push(entry("shapes", shapes.collect::<Vec<_>>()));
        }
        if !self.platforms.is_empty() {
            all.push(entry("oneWay", numbers(self.platforms.iter())));
        }
        if !self.flags.is_empty() {
            let flags = self.flags.iter().map(|it| {
                Value::from(vec![
                    entry("name", it.name.as_str()),
                    entry("color", hex(it.color)),
                    entry("tiles", numbers(it.tiles.iter())),
                ])
            });
            all.push(entry("flags", flags.collect::<Vec<_>>()));
        }
        if !self.moving.is_empty() {
            let moving = self.moving.iter().map(|(tile, it)| {
                Value::from(vec![
                    entry("tile", *tile),
                    entry("frames", numbers(it.frames.iter())),
                    entry("duration", it.time),
                ])
            });
            all.push(entry("animations", moving.collect::<Vec<_>>()));
        }
        if !self.terrains.is_empty() {
            let terrains = self.terrains.iter().map(|it| {
                let tiles =
                    it.tiles.iter().map(|(tile, sides)| entry(&tile.to_string(), sides.name()));
                let mut all = vec![
                    entry("name", it.name.as_str()),
                    entry("color", hex(it.color)),
                    entry("tiles", tiles.collect::<Vec<_>>()),
                ];
                if !it.often.is_empty() {
                    all.push(entry("probability", by_tile(&it.often)));
                }
                if !it.joins.is_empty() {
                    let names = it.joins.iter().map(|it| Value::from(it.as_str()));
                    all.push(entry("connectsTo", names.collect::<Vec<_>>()));
                }
                if !it.made.is_empty() {
                    all.push(entry("generated", numbers(it.made.iter())));
                }
                all.extend(it.maker.map(|it| entry("rpgMaker", it)));
                all.extend(it.shown.map(|it| entry("thumbnail", it)));
                Value::from(all)
            });
            all.push(entry("autoTiles", terrains.collect::<Vec<_>>()));
        }
        if !self.depth.is_empty() {
            all.push(entry("depth", by_tile(&self.depth)));
        }
        if !self.values.is_empty() {
            let values = self.values.iter().map(|(tile, values)| {
                let values = values.iter().map(|(name, it)| (name.clone(), it.json()));
                entry(&tile.to_string(), values.collect::<Vec<_>>())
            });
            all.push(entry("values", values.collect::<Vec<_>>()));
        }
        all.extend(self.rest.iter().cloned());
        text::write(&all.into())
    }

    /// Reads a file.
    pub fn read(text: &str) -> Result<TileSet, String> {
        let from = text::read(text, VERSION)?;
        let side = |name: &str| {
            whole(&from, name, 1..=1024).ok_or_else(|| format!("its `{name}` can't be right"))
        };
        let picture = word(&from, "image").ok_or("it doesn't name its image")?;
        let mut set = TileSet::new(picture, [side("tileWidth")?, side("tileHeight")?]);
        set.source = from.get("source").and_then(|it| {
            let [file, checksum] = ["file", "checksum"].map(|name| word(it, name));
            Some(Source { file: file?.to_owned(), checksum: checksum?.to_owned() })
        });
        set.margin = whole(&from, "margin", 0..=1024).unwrap_or(0);
        set.spacing = whole(&from, "spacing", 0..=1024).unwrap_or(0);
        set.solid = tiles(list(&from, "solid")).collect();
        set.platforms = tiles(list(&from, "oneWay")).collect();
        for it in list(&from, "flags") {
            set.flags.push(Flag {
                name: word(it, "name").unwrap_or("flag").to_owned(),
                color: word(it, "color").and_then(color).unwrap_or([128, 128, 128, 255]),
                tiles: tiles(list(it, "tiles")).collect(),
            });
        }
        for it in list(&from, "animations") {
            let frames: Vec<u32> = tiles(list(it, "frames")).collect();
            let time = whole(it, "duration", 1..=i32::MAX).unwrap_or(100) as u32;
            if let Some(tile) = it.get("tile").and_then(tile_of).filter(|_| !frames.is_empty()) {
                set.moving.insert(tile, Moving { frames, time });
            }
        }
        let named = |of: Option<&Value>| -> Vec<(u32, Value)> {
            let fields = of.and_then(Value::as_object).unwrap_or_default().iter();
            fields.filter_map(|(name, it)| Some((name.parse().ok()?, it.clone()))).collect()
        };
        for (tile, it) in named(from.get("shapes")) {
            if let Some(corners) = it.as_str().and_then(super::shape::corners_in) {
                set.shapes.insert(tile, corners);
            }
        }
        for it in list(&from, "autoTiles") {
            let color = word(it, "color").and_then(color).unwrap_or([128, 128, 128, 255]);
            let mut terrain = Terrain::new(word(it, "name").unwrap_or("Auto Tiles"), color);
            let sides = |it: &Value| Sides::named(it.as_str().unwrap_or_default());
            terrain.tiles =
                named(it.get("tiles")).into_iter().map(|(tile, it)| (tile, sides(&it))).collect();
            let often = |it: Value| it.as_i64().map(|it| it.clamp(1, 1000) as u32);
            let all = named(it.get("probability")).into_iter();
            terrain.often = all.filter_map(|(tile, it)| Some((tile, often(it)?))).collect();
            let names = list(it, "connectsTo").iter().filter_map(Value::as_str);
            terrain.joins = names.map(str::to_owned).collect();
            terrain.made = tiles(list(it, "generated")).collect();
            terrain.maker = it.get("rpgMaker").and_then(tile_of);
            terrain.shown = it.get("thumbnail").and_then(tile_of);
            set.terrains.push(terrain);
        }
        for (tile, it) in named(from.get("depth")) {
            if let Some(foot) = it.as_i64().and_then(|it| i32::try_from(it).ok()) {
                set.depth.insert(tile, foot);
            }
        }
        for (tile, it) in named(from.get("values")) {
            let values = it.as_object().unwrap_or_default().iter();
            let values = values.filter_map(|(name, it)| Some((name.clone(), MapValue::of(it)?)));
            set.values.insert(tile, values.collect());
        }
        set.rest = unknown(&from, &KNOWN);
        Ok(set)
    }
}

fn numbers<'a>(of: impl Iterator<Item = &'a u32>) -> Vec<Value> {
    of.map(|it| Value::from(*it)).collect()
}

fn by_tile<T: Copy + Into<Value>>(of: &BTreeMap<u32, T>) -> Vec<(String, Value)> {
    of.iter().map(|(tile, it)| entry(&tile.to_string(), *it)).collect()
}

fn tile_of(value: &Value) -> Option<u32> {
    value.as_i64().and_then(|it| u32::try_from(it).ok())
}

fn tiles(from: &[Value]) -> impl Iterator<Item = u32> {
    from.iter().filter_map(tile_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_everything() {
        let mut set = TileSet::new("town.png", [16, 16]);
        (set.margin, set.spacing) = (1, 2);
        set.source = Some(Source { file: "../art/a.png".to_owned(), checksum: checksum(b"a") });
        set.solid.extend([3, 4, 9]);
        set.shapes.insert(4, vec![[0, 8], [16, 8], [16, 16]]);
        set.platforms.insert(9);
        let wet = [5, 6].into_iter().collect();
        set.flags.push(Flag { name: "wet".to_owned(), color: [35, 121, 234, 255], tiles: wet });
        set.moving.insert(7, Moving { frames: vec![7, 8], time: 150 });
        set.values.insert(3, vec![("kind".to_owned(), MapValue::Text("wall".to_owned()))]);
        let mut path = Terrain::new("path", [47, 167, 90, 255]);
        path.tiles.extend([(20, Sides::ALL), (21, Sides::named("n ne e"))]);
        path.often.insert(20, 5);
        path.joins.push("bridge".to_owned());
        path.made.insert(21);
        path.maker = Some(2);
        assert_eq!(path.face(), Some(20));
        path.shown = Some(21);
        assert_eq!(path.face(), Some(21));
        set.terrains.push(path);
        set.depth.extend([(3, 16), (4, -2)]);
        let text = set.write();
        assert_eq!(TileSet::read(&text).unwrap(), set);
        let source = "\"source\": { \"file\": \"../art/a.png\", \"checksum\": \"e8b7be43\" },\n";
        assert!(text.contains(source), "{text}");
        assert!(text.contains("\"solid\": [3, 4, 9],\n"), "{text}");
        assert!(text.contains("\"shapes\": { \"4\": \"0,8 16,8 16,16\" },\n"), "{text}");
        assert!(text.contains("\"21\": \"n ne e\""), "{text}");
        assert!(text.contains("\"depth\": { \"3\": 16, \"4\": -2 },\n"), "{text}");
        let more = text.replacen("\"solid\"", "\"weather\": 1, \"solid\"", 1);
        assert!(TileSet::read(&more).unwrap().write().contains("\"weather\": 1"));
        assert_eq!(TileSet::read("{ \"version\": 1 }").unwrap_err(), "it doesn't name its image");
    }

    #[test]
    fn tiles_are_found_between_their_gaps() {
        let mut set = TileSet::new("a.png", [16, 8]);
        assert_eq!(set.grid([64, 32]), [4, 4]);
        assert_eq!(set.place(5, 4), Area::new(16, 8, 16, 8));
        (set.margin, set.spacing) = (2, 1);
        assert_eq!(set.grid([2 + 16 + 1 + 16 + 2, 12]), [2, 1]);
        assert_eq!(set.place(3, 2), Area::new(19, 11, 16, 8));
        assert_eq!(set.grid([3, 3]), [0, 0]);
    }

    #[test]
    fn what_moves_shows_its_frames() {
        let mut set = TileSet::new("a.png", [8, 8]);
        set.moving.insert(1, Moving { frames: vec![1, 5, 6], time: 100 });
        assert_eq!([0, 99, 100, 250, 300].map(|at| set.shown(1, at)), [1, 1, 5, 6, 1]);
        assert_eq!(set.shown(2, 500), 2);
    }
}
