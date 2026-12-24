//! Maps that were made in Lumen's editor: layers of tiles, and objects over them.
//!
//! A `.map` is JSON, and so is the `.tiles` beside each of its pictures, which says what is known
//! of the tiles in it.

use crate::bind::{self, Bound};
use crate::canvas::{Canvas, Picture, Place};
use crate::collide::{self, Mover, Shape};
use crate::engine::Engine;
use crate::json::{self, Value as Json};
use crate::paint::Area;
use crate::{assets, picture};
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Kept, Value, nearest};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::FRAC_PI_2;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The version of both formats that is known here.
const VERSION: i64 = 1;

/// A tile and how it is turned. 0 is nothing, and else there is one more than its number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tile(u32);

/// Mirrored across, mirrored down, and turned to the right after that.
const TURNS: [(char, u32); 3] = [('x', 1 << 31), ('y', 1 << 30), ('z', 1 << 29)];

/// What the tiles of a picture are.
struct Sheet {
    path: PathBuf,
    picture: Rc<Picture>,
    size: [i32; 2],
    margin: i32,
    spacing: i32,
    solid: HashSet<u32>,
    /// The corners of those that aren't all solid, in pixels of the tile.
    shapes: HashMap<u32, Vec<[f64; 2]>>,
    /// Those that only hold what comes from above.
    platforms: HashSet<u32>,
    flags: Vec<(String, HashSet<u32>)>,
    /// What is shown for a tile, and for how many seconds each.
    moving: HashMap<u32, (Vec<u32>, f64)>,
    /// How far under the bottom of a tile the foot of what it is a part of is, for those that stand.
    depth: HashMap<u32, i32>,
    values: HashMap<u32, Value>,
}

/// What a layer says about where somebody can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Collision {
    /// Its solid tiles are in the way.
    Tiles,
    /// All of them are.
    All,
    Nothing,
    /// None is, nor what is under them.
    Open,
}

struct Layer {
    name: String,
    is_visible: bool,
    opacity: u8,
    collision: Collision,
    /// Its place among the sheets of the map. A layer of objects has none.
    sheet: Option<usize>,
    tiles: Vec<Tile>,
    /// Whether one of its tiles stands.
    stands: bool,
    objects: Vec<Object>,
}

struct Object {
    name: String,
    kind: String,
    /// What a game gets.
    value: Value,
}

/// What is in a file.
struct Map {
    size: [i32; 2],
    tile: [i32; 2],
    layers: Vec<Layer>,
    sheets: Vec<Sheet>,
}

/// A file that was loaded, which every map made from it shares.
pub struct Loaded(RefCell<Rc<Map>>);

/// A map of a game, with what the game has changed on it.
pub struct Tilemap {
    path: String,
    loaded: Rc<Loaded>,
    /// The tiles that the game has put somewhere, by layer and place.
    changed: RefCell<HashMap<String, HashMap<[i32; 2], Tile>>>,
    /// The layers that the game has shown or hidden.
    shown: RefCell<HashMap<String, bool>>,
}

/// What is drawn when its turn comes: a tile that stands, or something that a game draws.
#[derive(Debug, PartialEq)]
enum Turn<Tile, Thing> {
    Tile(Tile),
    Thing(Thing),
}

/// A tile that is seen: its place, what it is, and which part of the picture shows it.
type Seen = ([i32; 2], Tile, Area);

// Files

impl Tile {
    fn new(number: u32) -> Tile {
        Tile((number + 1).min(TURNS[2].1 - 1))
    }

    fn number(self) -> Option<u32> {
        (self.0 & (TURNS[2].1 - 1)).checked_sub(1)
    }

    fn is_turned(self, how: usize) -> bool {
        self.0 & TURNS[how].1 != 0
    }

    /// Where a point of the tile is once it is turned: mirrored, and then to the right.
    fn place(self, [x, y]: [f64; 2], [wide, tall]: [f64; 2]) -> [f64; 2] {
        let x = if self.is_turned(0) { wide - x } else { x };
        let y = if self.is_turned(1) { tall - y } else { y };
        let middle = [wide / 2.0, tall / 2.0];
        if self.is_turned(2) {
            [middle[0] + middle[1] - y, middle[1] + x - middle[0]]
        } else {
            [x, y]
        }
    }

    /// Reads `12`, `12xz` or a `.` for nothing.
    fn read(from: &str) -> Option<Tile> {
        if from == "." {
            return Some(Tile::default());
        }
        let number = from.trim_end_matches(TURNS.map(|it| it.0));
        let turns = TURNS.iter().filter(|it| from[number.len()..].contains(it.0));
        Some(Tile(turns.fold(Tile::new(number.parse().ok()?).0, |all, it| all | it.1)))
    }
}

/// Reads JSON whose version is known.
fn open(path: &Path) -> Result<Json, String> {
    let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
    let from = json::read(&bytes)?;
    match json::whole(&from, "version") {
        Some(1..=VERSION) => Ok(from),
        Some(_) => Err("it was made with a newer version of Lumen".to_owned()),
        None => Err("it doesn't say its version".to_owned()),
    }
}

fn side(from: &Json, name: &str) -> Result<i32, String> {
    let side = json::whole(from, name).and_then(|side| i32::try_from(side).ok());
    side.filter(|side| (1..=4096).contains(side))
        .ok_or_else(|| format!("its `{name}` can't be right"))
}

/// Reads `0,8 16,8 16,16`, which are the corners of a shape.
fn corners(from: &Json) -> Option<Vec<[f64; 2]>> {
    let corner = |it: &str| {
        let (x, y) = it.split_once(',')?;
        Some([x.parse::<i32>().ok()?.into(), y.parse::<i32>().ok()?.into()])
    };
    let all: Option<Vec<_>> = from.as_str()?.split_whitespace().map(corner).collect();
    all.filter(|it| it.len() > 2)
}

fn tile_number(from: &Json) -> Option<u32> {
    from.as_i64().and_then(|it| u32::try_from(it).ok())
}

/// What a game gets for something that JSON has.
fn value(from: &Json) -> Value {
    if let Some(is) = from.as_bool() {
        Value::Bool(is)
    } else if let Some(number) = from.as_i64() {
        Value::Integer(number)
    } else if let Some(number) = from.as_f64() {
        Value::Decimal(number)
    } else if let Some(text) = from.as_str() {
        text.to_owned().into()
    } else {
        Value::Null
    }
}

fn values(from: Option<&Json>) -> Value {
    let fields = from.and_then(Json::as_object).unwrap_or_default().iter();
    Value::Map(fields.map(|(name, it)| (name.clone().into(), value(it))).collect())
}

impl Map {
    fn read(canvas: &mut Canvas, path: &Path) -> Result<Map, String> {
        let from = open(path)?;
        let size = [side(&from, "width")?, side(&from, "height")?];
        let mut map = Map {
            size,
            tile: [side(&from, "tileWidth")?, side(&from, "tileHeight")?],
            layers: Vec::new(),
            sheets: Vec::new(),
        };
        let folder = path.parent().unwrap_or(Path::new(""));
        for it in json::list(&from, "layers") {
            let name = json::text(it, "name").unwrap_or_default().to_owned();
            let mut layer = Layer {
                is_visible: it.get("visible").and_then(Json::as_bool).unwrap_or(true),
                opacity: json::whole(it, "opacity").unwrap_or(255).clamp(0, 255) as u8,
                collision: match json::text(it, "collision") {
                    Some("all") => Collision::All,
                    Some("nothing") => Collision::Nothing,
                    Some("open") => Collision::Open,
                    _ => Collision::Tiles,
                },
                sheet: None,
                tiles: Vec::new(),
                stands: false,
                objects: json::list(it, "objects").iter().map(Object::read).collect(),
                name,
            };
            if json::text(it, "kind") == Some("tiles") {
                layer.read_tiles(it, size)?;
                let sheet = json::text(it, "tiles").unwrap_or_default();
                // One that nothing was drawn on yet may be without.
                if !sheet.is_empty() {
                    let at = map.sheet(canvas, &folder.join(sheet), sheet)?;
                    layer.stands = layer.tiles.iter().any(|it| map.sheets[at].foot(*it).is_some());
                    layer.sheet = Some(at);
                }
            }
            map.layers.push(layer);
        }
        Ok(map)
    }

    fn sheet(&mut self, canvas: &mut Canvas, path: &Path, name: &str) -> Result<usize, String> {
        if let Some(at) = self.sheets.iter().position(|it| it.path == path) {
            return Ok(at);
        }
        let wrong = |why: String| format!("`{name}`, which it uses, can't be read: {why}");
        self.sheets.push(Sheet::read(canvas, path).map_err(wrong)?);
        Ok(self.sheets.len() - 1)
    }
}

impl Sheet {
    fn read(canvas: &mut Canvas, path: &Path) -> Result<Sheet, String> {
        let from = open(path)?;
        let name = json::text(&from, "picture").ok_or("it doesn't say which picture it is for")?;
        let place = path.parent().unwrap_or(Path::new("")).join(name);
        let load = |place: &PathBuf| {
            let bytes = std::fs::read(place).map_err(|why| assets::reason(&why));
            let decoded = bytes.and_then(|it| picture::decode(&it));
            decoded.map_err(|why| format!("its picture `{name}`: {why}"))
        };
        let moving = json::list(&from, "animations").iter().filter_map(|it| {
            let frames: Vec<u32> =
                json::list(it, "frames").iter().filter_map(tile_number).collect();
            let time = json::whole(it, "time").unwrap_or(100).max(1) as f64 / 1000.0;
            let tile = it.get("tile").and_then(tile_number).filter(|_| !frames.is_empty());
            Some((tile?, (frames, time)))
        });
        let tiles = |of: &Json, name| -> HashSet<u32> {
            json::list(of, name).iter().filter_map(tile_number).collect()
        };
        let shapes = from.get("shapes").and_then(Json::as_object).unwrap_or_default().iter();
        let flags = json::list(&from, "flags")
            .iter()
            .filter_map(|it| Some((json::text(it, "name")?.to_owned(), tiles(it, "tiles"))));
        let depth = from.get("depth").and_then(Json::as_object).unwrap_or_default().iter();
        let known = from.get("values").and_then(Json::as_object).unwrap_or_default().iter();
        let gap = |name| json::whole(&from, name).unwrap_or(0).clamp(0, 4096) as i32;
        Ok(Sheet {
            path: path.to_owned(),
            picture: canvas.picture(place, load)?,
            size: [side(&from, "width")?, side(&from, "height")?],
            margin: gap("margin"),
            spacing: gap("spacing"),
            solid: tiles(&from, "solid"),
            shapes: shapes.filter_map(|(it, of)| Some((it.parse().ok()?, corners(of)?))).collect(),
            platforms: tiles(&from, "platforms"),
            flags: flags.collect(),
            moving: moving.collect(),
            depth: depth
                .filter_map(|(tile, it)| {
                    Some((tile.parse().ok()?, i32::try_from(it.as_i64()?).ok()?))
                })
                .collect(),
            values: known
                .filter_map(|(tile, it)| Some((tile.parse().ok()?, values(Some(it)))))
                .collect(),
        })
    }

    fn flags_of(&self, tile: u32) -> impl Iterator<Item = &str> {
        self.flags.iter().filter(move |it| it.1.contains(&tile)).map(|it| it.0.as_str())
    }

    /// How far under the bottom of a tile its foot is, if it stands.
    fn foot(&self, tile: Tile) -> Option<i32> {
        self.depth.get(&tile.number()?).copied()
    }

    /// Which part of the picture shows a tile after some seconds, if there is such a one.
    fn part(&self, tile: u32, seconds: f64) -> Option<Area> {
        let tile = match self.moving.get(&tile) {
            Some((frames, time)) => frames[(seconds / time) as usize % frames.len()],
            None => tile,
        };
        // The picture can change while a game is being made.
        let picture = self.picture.size().map(|it| it as i32);
        let [columns, rows] = [0, 1].map(|side| {
            let room = picture[side] - 2 * self.margin + self.spacing;
            (room / (self.size[side] + self.spacing)).max(0)
        });
        let tile = i32::try_from(tile).ok().filter(|it| *it < columns * rows)?;
        let at = |it: i32, side: usize| self.margin + it * (self.size[side] + self.spacing);
        let [width, height] = self.size;
        Some(Area { x: at(tile % columns, 0), y: at(tile / columns, 1), width, height })
    }
}

impl Layer {
    fn read_tiles(&mut self, from: &Json, [across, down]: [i32; 2]) -> Result<(), String> {
        let rows = json::list(from, "rows");
        for y in 0..down as usize {
            let row = rows.get(y).and_then(Json::as_str).unwrap_or_default();
            for tile in row.split_whitespace().take(across as usize) {
                let wrong = || format!("`{tile}` in row {} of `{}` is no tile", y + 1, self.name);
                self.tiles.push(Tile::read(tile).ok_or_else(wrong)?);
            }
            self.tiles.resize((y + 1) * across as usize, Tile::default());
        }
        Ok(())
    }
}

impl Object {
    fn read(from: &Json) -> Object {
        let text = |name| json::text(from, name).unwrap_or_default().to_owned();
        let number = |name| from.get(name).map_or(Value::Integer(0), value);
        let (name, kind) = (text("name"), text("kind"));
        let pairs = [
            ("name", name.clone().into()),
            ("kind", kind.clone().into()),
            ("x", number("x")),
            ("y", number("y")),
            ("width", number("width")),
            ("height", number("height")),
            ("values", values(from.get("values"))),
        ];
        let value =
            Value::Map(pairs.map(|(name, it)| (name.to_owned().into(), it)).into_iter().collect());
        Object { name, kind, value }
    }
}

/// Reads the maps again that are made of a file, and answers whether there are any.
pub fn reread(engine: &Engine, path: &Path) -> Result<bool, String> {
    let maps = engine.maps.borrow();
    let mut is_known = false;
    for (known, loaded) in maps.iter() {
        let is_used = assets::is_same(known, path)
            || loaded.0.borrow().sheets.iter().any(|it| assets::is_same(&it.path, path));
        if is_used {
            is_known = true;
            let map = Map::read(&mut engine.canvas.borrow_mut(), known)?;
            *loaded.0.borrow_mut() = Rc::new(map);
        }
    }
    Ok(is_known)
}

// In a game

impl Tilemap {
    fn load(engine: &Engine, call: &Call) -> Answer<Tilemap> {
        let path = assets::path(engine, call, 0)?;
        let known = engine.maps.borrow().get(&path).cloned();
        let loaded = match known {
            Some(loaded) => loaded,
            None => {
                let map = Map::read(&mut engine.canvas.borrow_mut(), &path);
                let map = map.map_err(|why| assets::failure(call, 0, &path, &why))?;
                let loaded = Rc::new(Loaded(RefCell::new(Rc::new(map))));
                engine.maps.borrow_mut().insert(path, loaded.clone());
                loaded
            }
        };
        let path = call.string(0)?.to_owned();
        Ok(Tilemap { path, loaded, changed: RefCell::default(), shown: RefCell::default() })
    }

    fn map(&self) -> Rc<Map> {
        self.loaded.0.borrow().clone()
    }

    /// The layer that an argument names.
    fn layer(&self, call: &Call, map: &Map, index: usize) -> Answer<usize> {
        let name = call.string(index)?;
        if let Some(at) = map.layers.iter().position(|it| it.name == name) {
            return Ok(at);
        }
        let message = format!("can't find the layer `{name}` in `{}`", self.path);
        let names: Vec<&str> = map.layers.iter().map(|it| it.name.as_str()).collect();
        let help = match nearest(name, names.iter().copied()) {
            Some(meant) => format!("did you mean \"{meant}\"?"),
            None if names.is_empty() => "it has no layers yet".to_owned(),
            None => format!("it has {}", names.join(", ")),
        };
        Err(Box::new(call.fault_about(index, Kind::Argument, message).with_help(help)))
    }

    /// What is at a place on a layer. Nothing is outside of the map.
    fn tile(&self, map: &Map, layer: &Layer, at: [i32; 2]) -> Tile {
        let [x, y] = at;
        if x < 0 || y < 0 || x >= map.size[0] || y >= map.size[1] {
            return Tile::default();
        }
        let changed = self.changed.borrow();
        let changed = changed.get(&layer.name).and_then(|it| it.get(&at)).copied();
        let written = || layer.tiles.get((y * map.size[0] + x) as usize).copied();
        changed.or_else(written).unwrap_or_default()
    }

    fn is_shown(&self, layer: &Layer) -> bool {
        self.shown.borrow().get(&layer.name).copied().unwrap_or(layer.is_visible)
    }

    /// Draws layers. What lies flat comes first, and then what stands, from the back to the front.
    /// The layers over the last one that has something standing come after that.
    fn draw(
        &self,
        engine: &Engine,
        map: &Map,
        layers: Range<usize>,
        at: [f64; 2],
        things: Vec<(f64, Kept)>,
        call: &mut Call,
    ) -> Answer<()> {
        let is_shown = |it: &usize| self.is_shown(&map.layers[*it]) && map.layers[*it].opacity > 0;
        let all: Vec<usize> = layers.filter(is_shown).collect();
        let last = all.iter().rposition(|it| self.stands(map, &map.layers[*it]));
        let among = last.map_or(0, |it| it + 1);
        // Where nothing stands, what the game has is over everything.
        let (under, over) = all.split_at(if last.is_some() { among } else { all.len() });

        let mut standing = Vec::new();
        for (place, it) in under.iter().enumerate() {
            let layer = &map.layers[*it];
            let Some(sheet) = layer.sheet.map(|it| &map.sheets[it]) else { continue };
            let mut seen = self.seen(engine, map, layer, sheet, at);
            if place < among {
                let foot = |it: &Seen| sheet.foot(it.1);
                standing.extend(seen.iter().filter_map(|it| {
                    let foot = (it.0[1] + 1) * map.tile[1] + foot(it)?;
                    Some((at[1] + f64::from(foot), (layer, sheet, *it)))
                }));
                seen.retain(|it| foot(it).is_none());
            }
            draw_tiles(engine, map, layer, sheet, at, &seen);
        }
        for it in from_the_back(standing, things) {
            match it {
                Turn::Tile((layer, sheet, tile)) => {
                    draw_tiles(engine, map, layer, sheet, at, &[tile]);
                }
                // Nothing of the engine is held here, as the game draws with it.
                Turn::Thing(draw) => _ = call.call(&draw, &[])?,
            }
        }
        for it in over {
            let layer = &map.layers[*it];
            let Some(sheet) = layer.sheet.map(|it| &map.sheets[it]) else { continue };
            draw_tiles(engine, map, layer, sheet, at, &self.seen(engine, map, layer, sheet, at));
        }
        Ok(())
    }

    /// Whether something on a layer stands, though it may not be seen.
    fn stands(&self, map: &Map, layer: &Layer) -> bool {
        let Some(sheet) = layer.sheet.map(|it| &map.sheets[it]) else { return false };
        let changed = self.changed.borrow();
        let mut changed = changed.get(&layer.name).into_iter().flat_map(HashMap::values);
        layer.stands || !sheet.depth.is_empty() && changed.any(|it| sheet.foot(*it).is_some())
    }

    /// The tiles of a layer that are to be seen.
    fn seen(
        &self,
        engine: &Engine,
        map: &Map,
        layer: &Layer,
        sheet: &Sheet,
        at: [f64; 2],
    ) -> Vec<Seen> {
        let seconds = engine.clock.elapsed.get();
        let Some([left, top, width, height]) = engine.canvas.borrow().visible() else {
            return Vec::new();
        };
        let (tile, size) = (map.tile, sheet.size);
        // Tiles that are larger than their place reach over those above and to the right.
        let more = [0, 1].map(|side| f64::from((size[side] - tile[side]).max(0)));
        let within = |from: f64, to: f64, side: usize| {
            let place = |it: f64| (it - at[side]) / f64::from(tile[side]);
            let last = f64::from(map.size[side]);
            (place(from).floor().clamp(0.0, last) as i32)
                ..(place(to).ceil().clamp(0.0, last) as i32)
        };
        let across = within(left - more[0], left + width, 0);
        let down = within(top, top + height + more[1], 1);
        let places = down.flat_map(|y| across.clone().map(move |x| [x, y]));
        places
            .filter_map(|place| {
                let tile = self.tile(map, layer, place);
                Some((place, tile, sheet.part(tile.number()?, seconds)?))
            })
            .collect()
    }

    /// What is in the way around a box: the edges of the map, as nobody walks out of it, and the
    /// solid tiles near it.
    fn shapes(&self, map: &Map, it: Mover) -> Vec<Shape> {
        let end = [0, 1].map(|side| f64::from(map.size[side] * map.tile[side]));
        let far = 1e9;
        let mut shapes = Vec::new();
        for (is_near, edge) in [
            (it.at[0] < 0.0, [-far, -far, 0.0, far]),
            (it.at[1] < 0.0, [-far, -far, far, 0.0]),
            (it.at[0] + it.size[0] >= end[0], [end[0], -far, far, far]),
            (it.at[1] + it.size[1] >= end[1], [-far, end[1], far, far]),
        ] {
            shapes.extend(is_near.then(|| Shape::block(edge, false)));
        }
        // A tile that is larger than its place reaches over those above and to the right.
        let more = [0, 1].map(|side| {
            let more = map.sheets.iter().filter(|it| !it.shapes.is_empty()).map(|it| it.size[side]);
            (more.max().unwrap_or(0) - 1).max(0) / map.tile[side]
        });
        let [across, down] = Tilemap::places(map, it.at, it.size);
        let within = |from: i32, to: i32, side: usize| from.max(0)..=to.min(map.size[side] - 1);
        let across = within(across.start().saturating_sub(more[0]), *across.end(), 0);
        for y in within(*down.start(), down.end().saturating_add(more[1]), 1) {
            for x in across.clone() {
                self.shapes_at(map, [x, y], &mut shapes);
            }
        }
        shapes
    }

    fn shapes_at(&self, map: &Map, at: [i32; 2], shapes: &mut Vec<Shape>) {
        let before = shapes.len();
        for layer in &map.layers {
            let tile = self.tile(map, layer, at);
            let Some(number) = tile.number() else { continue };
            let sheet = layer.sheet.map(|it| &map.sheets[it]);
            match layer.collision {
                // It is free here whatever else there is.
                Collision::Open => return shapes.truncate(before),
                Collision::Nothing => continue,
                Collision::Tiles if !sheet.is_some_and(|it| it.solid.contains(&number)) => continue,
                Collision::Tiles | Collision::All => {}
            }
            let is_platform = sheet.is_some_and(|it| it.platforms.contains(&number));
            let [left, top] = [0, 1].map(|side| f64::from(at[side] * map.tile[side]));
            let [wide, tall] = map.tile.map(f64::from);
            let shape = sheet.and_then(|it| Some((it, it.shapes.get(&number)?)));
            let Some((sheet, corners)) = shape else {
                shapes.push(Shape::block([left, top, left + wide, top + tall], is_platform));
                continue;
            };
            let size = sheet.size.map(f64::from);
            let from = [left, top + tall - size[1]];
            let corners = corners.iter().map(|it| {
                let it = tile.place(*it, size);
                [from[0] + it[0], from[1] + it[1]]
            });
            shapes.push(Shape::new(corners.collect(), is_platform));
        }
    }

    /// Whether a tile that a box is over has a flag. What is under a bridge doesn't count.
    fn has_flag(&self, map: &Map, flag: &str, it: Mover) -> bool {
        let [across, down] = Tilemap::places(map, it.at, it.size);
        let within = |of: &std::ops::RangeInclusive<i32>, side: usize| {
            (*of.start()).max(0)..=(*of.end()).min(map.size[side] - 1)
        };
        let across = within(&across, 0);
        within(&down, 1).flat_map(|y| across.clone().map(move |x| [x, y])).any(|at| {
            for layer in map.layers.iter().rev() {
                let Some(tile) = self.tile(map, layer, at).number() else { continue };
                let sheet = layer.sheet.map(|it| &map.sheets[it]);
                if sheet.is_some_and(|it| it.flags_of(tile).any(|name| name == flag)) {
                    return true;
                }
                if layer.collision == Collision::Open {
                    break;
                }
            }
            false
        })
    }

    /// The flag that an argument names, which one of the map's sheets has to know.
    fn flag<'a>(&self, call: &'a Call, map: &Map, index: usize) -> Answer<&'a str> {
        let name = call.string(index)?;
        let mut names: Vec<&str> =
            map.sheets.iter().flat_map(|it| &it.flags).map(|it| it.0.as_str()).collect();
        if names.contains(&name) {
            return Ok(name);
        }
        names.sort_unstable();
        names.dedup();
        let message = format!("can't find the flag `{name}` in the tiles of `{}`", self.path);
        let help = match nearest(name, names.iter().copied()) {
            Some(meant) => format!("did you mean \"{meant}\"?"),
            None if names.is_empty() => {
                "they have none yet. Flags are made in the editor, on the page of the tiles"
                    .to_owned()
            }
            None => format!("they have {}", names.join(", ")),
        };
        Err(Box::new(call.fault_about(index, Kind::Argument, message).with_help(help)))
    }

    /// The places that a box is over.
    fn places(map: &Map, from: [f64; 2], size: [f64; 2]) -> [std::ops::RangeInclusive<i32>; 2] {
        [0, 1].map(|side| {
            let tile = f64::from(map.tile[side]);
            let first = (from[side] / tile).floor() as i32;
            // Its far edge is only beside what it touches.
            let last = ((from[side] + size[side].max(0.0)) / tile - 1e-7).ceil() as i32 - 1;
            first..=last.max(first)
        })
    }
}

/// What stands and what a game draws, by where their feet are. What is as far to the front as
/// something else stays in the order it came in, with tiles behind.
fn from_the_back<A, B>(tiles: Vec<(f64, A)>, things: Vec<(f64, B)>) -> Vec<Turn<A, B>> {
    let tiles = tiles.into_iter().map(|(foot, it)| (foot, Turn::Tile(it)));
    let things = things.into_iter().map(|(foot, it)| (foot, Turn::Thing(it)));
    let mut all: Vec<_> = tiles.chain(things).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|it| it.1).collect()
}

/// Draws tiles of a layer where they are on the map.
fn draw_tiles(
    engine: &Engine,
    map: &Map,
    layer: &Layer,
    sheet: &Sheet,
    at: [f64; 2],
    tiles: &[Seen],
) {
    let mut canvas = engine.canvas.borrow_mut();
    let size = sheet.size;
    let color = canvas.color;
    canvas.color.0[3] = (u32::from(color.0[3]) * u32::from(layer.opacity) / 255) as u8;
    for ([x, y], tile, part) in tiles {
        let corner = [x * map.tile[0], (y + 1) * map.tile[1] - size[1]];
        let corner = [0, 1].map(|side| at[side] + f64::from(corner[side]));
        let mut place = Place::at(corner[0], corner[1]);
        if tile.0 >= TURNS[2].1 {
            // It turns around its middle.
            let middle = size.map(|it| f64::from(it) / 2.0);
            let turned = |how| tile.is_turned(how);
            place = Place {
                x: corner[0] + middle[0],
                y: corner[1] + middle[1],
                turn: if turned(2) { FRAC_PI_2 } else { 0.0 },
                scale: [0, 1].map(|how| if turned(how) { -1.0 } else { 1.0 }),
                origin: middle,
            };
        }
        canvas.draw_picture(&sheet.picture, Some(*part), place);
    }
    canvas.color = color;
}

/// What a game gives to be drawn among what stands: a list of maps with a `y` and a `draw`.
fn things(call: &Call, index: usize) -> Answer<Vec<(f64, Kept)>> {
    let wanted = "a list of maps such as { y: hero.y, draw: drawHero }";
    let Value::List(all) = call.value(index)? else { return Err(call.refuse(index, wanted)) };
    let thing = |it: Value| {
        let Value::Map(pairs) = it else { return None };
        let of = |name: &str| pairs.iter().find(|it| it.0 == name.into()).map(|it| &it.1);
        let foot = match of("y")? {
            Value::Integer(it) => *it as f64,
            Value::Decimal(it) => *it,
            _ => return None,
        };
        match of("draw")? {
            Value::Kept(draw) if draw.is_function() => Some((foot, draw.clone())),
            _ => None,
        }
    };
    all.into_iter().map(|it| thing(it).ok_or_else(|| call.refuse(index, wanted))).collect()
}

/// Where a map is drawn, which is at the start of everything unless a game says it.
fn corner(call: &Call, first: usize) -> Answer<[f64; 2]> {
    Ok([call.number_or(first, 0.0)?, call.number_or(first + 1, 0.0)?])
}

fn cell(call: &Call, first: usize) -> Answer<[i32; 2]> {
    Ok([bind::pixels(call, first)?, bind::pixels(call, first + 1)?])
}

/// A box, of which the size can be left out for a point, or the height for a square.
fn mover(call: &Call, first: usize) -> Answer<Mover> {
    let at = [call.number(first)?, call.number(first + 1)?];
    let wide = call.number_or(first + 2, 0.0)?;
    let tall = call.number_or(first + 3, wide)?;
    Ok(Mover { at, size: [wide.max(0.0), tall.max(0.0)] })
}

/// The class of maps.
pub fn tilemap_class(engine: &Rc<Engine>) -> Class<Tilemap> {
    let class = Class::<Tilemap>::new("Tilemap", "a tilemap").text(|this| {
        let map = this.map();
        let [across, down] = map.size;
        format!("Tilemap: {}, {across}x{down} tiles, {} layers", this.path, map.layers.len())
    });
    let class = Bound::new(engine, class)
        .made_by(1, |engine, call| Tilemap::load(engine, call))
        .method("draw", 0..=2, |engine, this, call| {
            let map = this.map();
            let (layers, at) = (0..map.layers.len(), corner(call, 0)?);
            this.draw(engine, &map, layers, at, Vec::new(), call)
        })
        .method("drawSorted", 1, |engine, this, call| {
            let (map, things) = (this.map(), things(call, 0)?);
            this.draw(engine, &map, 0..map.layers.len(), [0.0; 2], things, call)
        })
        .method("drawLayer", 1..=3, |engine, this, call| {
            let map = this.map();
            let at = this.layer(call, &map, 0)?;
            let (layers, at) = (at..at + 1, corner(call, 1)?);
            this.draw(engine, &map, layers, at, Vec::new(), call)
        })
        .method("drawBelow", 1..=3, |engine, this, call| {
            let map = this.map();
            let (layers, at) = (0..this.layer(call, &map, 0)?, corner(call, 1)?);
            this.draw(engine, &map, layers, at, Vec::new(), call)
        })
        .method("drawAbove", 1..=3, |engine, this, call| {
            let map = this.map();
            let from = this.layer(call, &map, 0)? + 1;
            let (layers, at) = (from..map.layers.len(), corner(call, 1)?);
            this.draw(engine, &map, layers, at, Vec::new(), call)
        })
        .getter("getWidth", |this| this.map().size[0] * this.map().tile[0])
        .getter("getHeight", |this| this.map().size[1] * this.map().tile[1])
        .getter("getDimensions", |this| {
            let map = this.map();
            bind::list([0, 1].map(|side| map.size[side] * map.tile[side]))
        })
        .getter("getColumns", |this| this.map().size[0])
        .getter("getRows", |this| this.map().size[1])
        .getter("getTileWidth", |this| this.map().tile[0])
        .getter("getTileHeight", |this| this.map().tile[1]);
    with_tiles(class).done()
}

fn with_tiles(class: Bound<Class<Tilemap>>) -> Bound<Class<Tilemap>> {
    class
        .getter("getLayers", |this| {
            let map = this.map();
            bind::list(map.layers.iter().map(|it| it.name.clone()))
        })
        .method("isVisible", 1, |_, this, call| {
            let map = this.map();
            Ok(this.is_shown(&map.layers[this.layer(call, &map, 0)?]))
        })
        .method("setVisible", 2, |_, this, call| {
            let map = this.map();
            let name = map.layers[this.layer(call, &map, 0)?].name.clone();
            this.shown.borrow_mut().insert(name, call.boolean(1)?);
            Ok(())
        })
        .method("getTile", 3, |_, this, call| {
            let map = this.map();
            let layer = &map.layers[this.layer(call, &map, 0)?];
            let tile = this.tile(&map, layer, cell(call, 1)?).number();
            Ok(tile.map_or(Value::Null, |it| Value::Integer(it.into())))
        })
        .method("setTile", 4, |_, this, call| {
            let map = this.map();
            let layer = &map.layers[this.layer(call, &map, 0)?];
            let at = cell(call, 1)?;
            let [across, down] = map.size;
            if at[0] < 0 || at[1] < 0 || at[0] >= across || at[1] >= down {
                let message =
                    format!("can't change ({}, {}), which is outside the map", at[0], at[1]);
                let help = format!(
                    "it is {across}x{down} tiles, and they are counted from 0. `toTile(x, y)` \
                     answers which one is at a position"
                );
                return Err(Box::new(call.fault_about(1, Kind::Index, message).with_help(help)));
            }
            let Some(sheet) = layer.sheet.map(|it| &map.sheets[it]) else {
                let message = format!("can't put a tile on `{}`, which has none", layer.name);
                return bind::wrong(call, 0, message, "it has objects, or no picture yet");
            };
            let mut tile = Tile::default();
            if !call.is_null(3) {
                let number = bind::pixels(call, 3)?;
                let is_there = |it: &u32| sheet.part(*it, 0.0).is_some();
                let Some(number) = u32::try_from(number).ok().filter(is_there) else {
                    let message = format!("can't use tile {number}, which the sheet doesn't have");
                    let help = "tiles are numbered from 0, from left to right and top to bottom, \
                                and `null` takes away what is there";
                    let fault = call.fault_about(3, Kind::Index, message);
                    return Err(Box::new(fault.with_help(help)));
                };
                tile = Tile::new(number);
            }
            this.changed.borrow_mut().entry(layer.name.clone()).or_default().insert(at, tile);
            Ok(())
        })
        .method("getValues", 3, |_, this, call| {
            let map = this.map();
            let layer = &map.layers[this.layer(call, &map, 0)?];
            let Some(tile) = this.tile(&map, layer, cell(call, 1)?).number() else {
                return Ok(Value::Null);
            };
            let known = layer.sheet.and_then(|it| map.sheets[it].values.get(&tile).cloned());
            Ok(known.unwrap_or(Value::Map(Vec::new())))
        })
        .method("toTile", 2, |_, this, call| {
            let tile = this.map().tile;
            let [x, y] = call.numbers()?;
            let place = |it: f64, side: usize| (it / f64::from(tile[side])).floor() as i64;
            Ok(bind::list([place(x, 0), place(y, 1)]))
        })
        .method("isSolid", 2..=4, |_, this, call| {
            let map = this.map();
            let it = mover(call, 0)?;
            Ok(collide::is_blocked(&this.shapes(&map, it), it))
        })
        .method("move", 6, |_, this, call| {
            let map = this.map();
            let it = mover(call, 0)?;
            let by = [call.number(4)?, call.number(5)?];
            // What is around it all the way, and a little more for the slopes on it.
            let more = by[0].abs().max(1.0) * 2.0 + 1.0;
            let around = Mover {
                at: [it.at[0] + by[0].min(0.0) - 1.0, it.at[1] + by[1].min(0.0) - more],
                size: [it.size[0] + by[0].abs() + 2.0, it.size[1] + by[1].abs() + more * 2.0],
            };
            let moved = collide::go(&this.shapes(&map, around), it, by);
            let fields = [
                ("x", Value::Decimal(moved.at[0])),
                ("y", Value::Decimal(moved.at[1])),
                ("left", Value::Bool(moved.left)),
                ("right", Value::Bool(moved.right)),
                ("above", Value::Bool(moved.above)),
                ("below", Value::Bool(moved.below)),
            ];
            let fields = fields.into_iter().map(|(name, it)| (name.to_owned().into(), it));
            Ok(Value::Map(fields.collect()))
        })
        .method("hasFlag", 3..=5, |_, this, call| {
            let map = this.map();
            let flag = this.flag(call, &map, 0)?;
            Ok(this.has_flag(&map, flag, mover(call, 1)?))
        })
        .method("getFlags", 3, |_, this, call| {
            let map = this.map();
            let layer = &map.layers[this.layer(call, &map, 0)?];
            let tile = this.tile(&map, layer, cell(call, 1)?).number();
            let flags = tile
                .zip(layer.sheet)
                .into_iter()
                .flat_map(|(tile, sheet)| map.sheets[sheet].flags_of(tile).map(str::to_owned));
            Ok(bind::list(flags))
        })
        .method("getObjects", 0..=1, |_, this, call| {
            let kind = if call.count() == 1 { Some(call.string(0)?) } else { None };
            let map = this.map();
            let all = map.layers.iter().flat_map(|it| &it.objects);
            let all = all.filter(|it| kind.is_none_or(|kind| it.kind == kind));
            Ok(bind::list(all.map(|it| it.value.clone())))
        })
        .method("getObject", 1, |_, this, call| {
            let (name, map) = (call.string(0)?, this.map());
            let found = map.layers.iter().flat_map(|it| &it.objects).find(|it| it.name == name);
            Ok(found.map_or(Value::Null, |it| it.value.clone()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tiles_and_how_they_are_turned() {
        let read = |from: &str| {
            let tile = Tile::read(from).unwrap();
            (tile.number(), [0, 1, 2].map(|how| tile.is_turned(how)))
        };
        assert_eq!(read("."), (None, [false; 3]));
        assert_eq!(read("0"), (Some(0), [false; 3]));
        assert_eq!(read("120xz"), (Some(120), [true, false, true]));
        assert_eq!(read("7y"), (Some(7), [false, true, false]));
        assert!(Tile::read("x").is_none() && Tile::read("-1").is_none());
    }

    #[test]
    fn what_stands_further_down_is_in_front() {
        let trees = vec![(32.0, "small tree"), (16.0, "tree"), (16.0, "bush")];
        let people = vec![(40.0, "guard"), (15.5, "cat"), (16.0, "hero")];
        let all = from_the_back(trees, people).into_iter().map(|it| match it {
            Turn::Tile(it) | Turn::Thing(it) => it,
        });
        let wanted = ["cat", "tree", "bush", "hero", "small tree", "guard"];
        assert_eq!(all.collect::<Vec<_>>(), wanted);
    }

    #[test]
    fn a_box_is_over_the_places_it_covers() {
        let map = Map { size: [9, 9], tile: [16, 16], layers: Vec::new(), sheets: Vec::new() };
        let places = |from, size| Tilemap::places(&map, from, size);
        assert_eq!(places([16.0, 0.0], [16.0, 17.0]), [1..=1, 0..=1]);
        assert_eq!(places([15.5, -1.0], [1.0, 0.0]), [0..=1, -1..=-1]);
        assert_eq!(places([32.0, 32.0], [0.0, 0.0]), [2..=2, 2..=2]);
        assert_eq!(places([19.7, 0.0], [12.3, 16.0]), [1..=1, 0..=0], "it is a little over 32");
    }
}
