//! The map that is open, how somebody has set the tools to work on it, and what the app does
//! with it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use rune::{Pixels, PointerPress, Tx};
use rune_kit::Hsv;
use studio_core::map::{
    Cell, MAP_ENDING, Map, MapDocument, MapLayer, MapTools, Press, Sheet, Sheets, TILES_ENDING,
    TileShape, TilesFile, draw, from_tiled, name_of, path_from, path_in,
};
use studio_core::pack::{self, Pack};
use studio_core::sprite::{Area, Image, png};
use studio_core::zip::Entry;
use studio_core::{File, write_file};

use crate::app::App;
use crate::art::Art;
use crate::camera::{Camera, Looking};
use crate::files::Content;
use crate::saving::{Upkeep, Work, file_at, why_no_name};
use crate::sheets::{Lent, Taken};
use crate::tiles::{Mark, Painter};

/// How often tiles that move are looked at.
const MOVING: Duration = Duration::from_millis(50);
/// How often the line around what is chosen goes on.
const ANTS: Duration = Duration::from_millis(120);
/// How near a side of an object has to be to be taken, on the screen.
const REACH: f32 = 6.0;
/// A picture of a map with a longer side than this is too large to make.
const MOST_SIDE: i32 = 16_384;
/// How many tiles are drawn at once on each side at least. What is drawn already can be moved.
const BLOCK: i32 = 8;

/// Something that opens from a button, until something else is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapPopup {
    NewLayer,
    /// What a layer says about where a player can go.
    Collision,
    /// Which sheet a layer has its tiles from.
    Sheet,
    /// What the tiles of a layer are tinted with.
    Tint,
    /// Which class the objects have that the Object tool puts down.
    Class,
    /// What the object that is chosen is.
    Kind,
    /// Which object a value of another leads to.
    Link(usize),
    More,
    /// Which tiles a new map begins with.
    First,
    /// Which picture a new tileset begins with.
    Image,
}

/// What is in a list and has a menu there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    Layer,
    Object,
    /// The same two in the outline.
    OutlinedLayer,
    OutlinedObject,
    /// What tiles are marked with: its kind, and which of them it is.
    Mark(&'static str, usize),
}

/// Where the tiles of a layer are from.
#[derive(Clone, Debug)]
pub enum Tiles {
    /// A blank picture in the map, to be drawn.
    Blank,
    /// A picture from anywhere, which is copied into the map.
    Image(Taken),
    /// A file of the game: a tileset, which other maps can use too, or a picture, which is copied
    /// into the map.
    File(String),
    /// A tileset that the map has inside.
    Own(String),
}

impl Tiles {
    /// What it is called where it is chosen.
    pub fn name(&self) -> &str {
        match self {
            Tiles::Blank => "Blank Tileset",
            Tiles::Image(it) => &it.name,
            Tiles::File(it) | Tiles::Own(it) => it.rsplit_once('/').map_or(it, |it| it.1),
        }
    }

    /// Whether it becomes a part of the map.
    pub fn is_copied(&self) -> bool {
        !matches!(self, Tiles::File(it) if it.ends_with(TILES_ENDING))
    }
}

/// How a new map is to be.
#[derive(Clone, Debug)]
pub struct NewMap {
    /// How large it is, in tiles, and how large a tile is.
    pub size: [i32; 2],
    pub tile: [i32; 2],
    /// The tiles that its first layers are drawn with.
    pub tiles: Option<Tiles>,
}

/// How the tools are set. It belongs to the app, and is the same for every map.
pub struct MapArt {
    pub tools: MapTools,
    /// Whether tiles have lines between them, what is in the way is marked, and tiles move.
    pub has_grid: bool,
    pub shows_solid: bool,
    /// The part of a tile that is said to be in the way.
    pub shape: TileShape,
    pub is_moving: bool,
    pub is_tiles_open: bool,
    /// How tall the tiles are under the map, and how they are looked at.
    pub tall: f32,
    pub looking: Looking,
    pub popup: Option<MapPopup>,
    /// What the menu is open for, and where.
    pub menu: Option<(Listed, PointerPress)>,
    /// The saved brush that the menu is open for, and where.
    pub brush_menu: Option<(usize, PointerPress)>,
    /// The tint as it is picked, as the hue of gray would be lost otherwise.
    pub tint: Hsv,
    /// How large the map is to be, and where what is on it goes: 0 to 2 for each side.
    pub asking: Option<([i32; 2], [i32; 2])>,
    pub new: NewMap,
    /// What a press on a tile says, in the file of a sheet.
    pub mark: Mark,
    /// What a terrain is painted with on a sheet.
    pub painter: Painter,
    /// How many tiles move together, across and down.
    pub together: [i32; 2],
}

impl Default for MapArt {
    fn default() -> MapArt {
        MapArt {
            tools: MapTools::default(),
            has_grid: true,
            shows_solid: false,
            shape: TileShape::default(),
            is_moving: true,
            is_tiles_open: true,
            tall: 218.0,
            looking: Looking::default(),
            popup: None,
            menu: None,
            brush_menu: None,
            tint: Hsv::from_srgb8([255; 3]),
            asking: None,
            new: NewMap { size: [40, 30], tile: [16, 16], tiles: None },
            mark: Mark::Solid,
            painter: Painter::Brush,
            together: [1, 1],
        }
    }
}

/// When a sheet and its picture were changed last.
type Stamp = [Option<SystemTime>; 2];

/// A part of a map as it was drawn.
struct Drawn {
    of: (u64, u64, Area, i32, Vec<u32>),
    pixels: Pixels,
}

/// A few tiles that were drawn, with the sheet they are of and how often that was read.
struct Small {
    of: (Vec<([i32; 2], Cell)>, String, u64),
    pixels: Pixels,
}

/// About how many pixels the longer side has of a map that is seen whole.
const OVERVIEW: i32 = 640;
/// How many of them are kept.
const MOST_SMALL: usize = 24;

/// What is seen of a map: the pixels of a part of it, which part that is in tiles, and how many
/// pixels of the map one of them is.
pub struct Part {
    pub pixels: Pixels,
    pub area: Area,
}

/// A map that is open.
pub struct MapEditor {
    pub document: MapDocument,
    /// Where its file is, from which its sheets are found.
    pub place: PathBuf,
    /// The files that are inside of it, which are its own tilesets.
    pub inside: Vec<Entry>,
    pub sheets: Sheets,
    stamps: BTreeMap<String, Stamp>,
    /// The pictures of the sheets, to be shown whole.
    pub pictures: BTreeMap<String, Pixels>,
    /// Counts up when a sheet was read again.
    read: u64,
    /// Those that are seen as they are worked on, and not as they are saved.
    lent: Vec<String>,
    /// Where the pointer is, in pixels of the map.
    pub hover: Option<[f32; 2]>,
    /// When it was opened, from which its tiles move.
    since: Instant,
    drawn: RefCell<Option<Drawn>>,
    /// All of it, small, and which revisions that is of.
    whole: RefCell<Option<((u64, u64), Pixels)>>,
    /// Small pieces that were drawn: what the brush would put down, and what is on buttons.
    small: RefCell<Vec<Small>>,
    upkeep: Upkeep,
}

impl Work for MapEditor {
    fn is_changed(&self) -> bool {
        self.document.is_changed()
    }

    fn revision(&self) -> u64 {
        self.document.revision()
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy()
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        let map = self.document.map();
        // What no layer names any more could only be undone while it is open.
        let named = map.named_sheets();
        let is_used = |it: &&Entry| !it.0.ends_with(TILES_ENDING) || named.contains(&it.0.as_str());
        let inside = self.inside.iter().filter(is_used).cloned().collect();
        Pack { text: map.write(), inside }.write()
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

/// When a file was changed last.
fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

impl MapEditor {
    pub fn new(map: Map, inside: Vec<Entry>, place: PathBuf) -> MapEditor {
        let mut editor = MapEditor {
            document: MapDocument::new(map),
            place,
            inside,
            sheets: Sheets::new(),
            stamps: BTreeMap::new(),
            pictures: BTreeMap::new(),
            read: 0,
            lent: Vec::new(),
            hover: None,
            since: Instant::now(),
            drawn: RefCell::default(),
            whole: RefCell::default(),
            small: RefCell::default(),
            upkeep: Upkeep::default(),
        };
        editor.read_sheets();
        editor
    }

    pub fn map(&self) -> &Map {
        self.document.map()
    }

    pub fn camera(&self) -> Camera {
        let [wide, tall] = self.map().pixels().map(|it| it as u32);
        Camera::new(wide, tall)
    }

    /// The folder it is in.
    pub fn folder(&self) -> &Path {
        self.place.parent().unwrap_or(&self.place)
    }

    /// The sheets that it has inside.
    pub fn own_sheets(&self) -> Vec<String> {
        let names = self.inside.iter().map(|it| it.0.clone());
        names.filter(|it| it.ends_with(TILES_ENDING)).collect()
    }

    /// A name for a sheet that is to be inside, which no other has, nor a file that it names.
    fn free_name(&self, name: &str) -> String {
        let named = self.map().named_sheets();
        let mut taken = self.inside.clone();
        taken.extend(named.into_iter().map(|it| (it.to_owned(), Vec::new())));
        pack::free_name(&taken, &inner(name))
    }

    /// Whether it has a sheet inside.
    pub fn has_inside(&self, path: &str) -> bool {
        pack::get(&self.inside, path).is_some()
    }

    /// Puts a sheet inside, in the place of the one that has the name.
    pub fn put_inside(&mut self, name: &str, bytes: Vec<u8>) {
        pack::put(&mut self.inside, name, bytes);
        self.stamps.remove(name);
        self.read_sheets();
    }

    /// Where a sheet is that it names.
    fn place_of(&self, path: &str) -> PathBuf {
        if self.has_inside(path) {
            return self.place.join(path);
        }
        lumen::assets::tidy(&self.folder().join(path))
    }

    /// Reads the sheets that have changed, or that weren't there. Says whether any was.
    pub fn read_sheets(&mut self) -> bool {
        let before = self.read;
        let paths = self.map().layers.iter().filter_map(|it| it.tiles().map(str::to_owned));
        let paths: std::collections::BTreeSet<String> = paths.collect();
        for path in &paths {
            let own = pack::get(&self.inside, path);
            let file = self.folder().join(path);
            let picture = |sheets: &Sheets| {
                let sheet = sheets.get(path)?.as_ref().ok()?;
                changed(&file.parent()?.join(&sheet.set.picture))
            };
            let picture = |sheets| if own.is_some() { None } else { picture(sheets) };
            let now = [own.map_or_else(|| changed(&file), |_| None), picture(&self.sheets)];
            let is_known = self.sheets.get(path).is_some_and(Result::is_ok);
            if is_known && self.stamps.get(path) == Some(&now) {
                continue;
            }
            let sheet = match own {
                Some(bytes) => Sheet::of(bytes, self.folder(), path),
                None => Sheet::read(self.folder(), path),
            };
            let stamp = [
                now[0],
                sheet.as_ref().ok().and_then(|it| {
                    let is_older = own.is_none();
                    is_older.then(|| changed(&file.parent()?.join(&it.set.picture))).flatten()
                }),
            ];
            if let Ok(sheet) = &sheet {
                let [wide, tall] = [sheet.picture.width(), sheet.picture.height()];
                let pixels = Pixels::from_rgba(wide as u32, tall as u32, sheet.picture.bytes());
                self.pictures.insert(path.clone(), pixels);
            }
            self.sheets.insert(path.clone(), sheet);
            self.stamps.insert(path.clone(), stamp);
            self.read += 1;
        }
        self.read != before
    }

    /// Shows sheets as they are worked on now, though they aren't saved.
    pub fn borrow_sheets(&mut self, lent: &Lent) {
        for path in std::mem::take(&mut self.lent) {
            // It is read again, as it can have become what it was before.
            self.stamps.remove(&path);
        }
        self.read_sheets();
        let paths: Vec<String> = self.sheets.keys().cloned().collect();
        for path in paths {
            let Some(sheet) = lent.get(&self.place_of(&path)) else { continue };
            let (wide, tall) = (sheet.picture.width() as u32, sheet.picture.height() as u32);
            let pixels = Pixels::from_rgba(wide, tall, sheet.picture.bytes());
            self.pictures.insert(path.clone(), pixels);
            self.sheets.insert(path.clone(), Ok(sheet.clone()));
            self.lent.push(path);
            self.read += 1;
        }
    }

    /// The sheet of the layer that is worked on, and its path.
    pub fn sheet(&self) -> Option<(&str, &Result<Sheet, String>)> {
        let path = self.document.at_layer()?.tiles()?;
        Some((path, self.sheets.get(path)?))
    }

    /// Whether some of its tiles move.
    fn has_moving(&self) -> bool {
        self.sheets.values().flatten().any(|it| !it.set.moving.is_empty())
    }

    /// How long its tiles have moved.
    fn time(&self, art: &MapArt) -> u64 {
        if art.is_moving { self.since.elapsed().as_millis() as u64 } else { 0 }
    }

    /// Which tile each of those that move shows now.
    fn frames(&self, time: u64) -> Vec<u32> {
        let sets = self.sheets.values().flatten().map(|it| &it.set);
        sets.flat_map(|set| set.moving.keys().map(move |it| set.shown(*it, time))).collect()
    }

    /// Draws the part that is in sight, which is in pixels of the map. It is only drawn again
    /// when it is another.
    pub fn part(&self, sight: Area, zoom: f32, art: &MapArt) -> Part {
        let (map, time) = (self.map(), self.time(art));
        let step = (1.0 / zoom).floor().max(1.0) as i32;
        // In blocks, so that most of the way nothing has to be drawn while it is moved, and so
        // that the pixels that are left out are the same ones everywhere.
        let block = step * (BLOCK + step - 1).div_euclid(step);
        let side = |from: i32, to: i32, tile: i32| {
            let block = block * tile;
            let from = from.div_euclid(block);
            [from * block / tile, ((to + block - 1).div_euclid(block) - from).max(1) * block / tile]
        };
        let [x, w] = side(sight.x, sight.right(), map.tile[0]);
        let [y, h] = side(sight.y, sight.bottom(), map.tile[1]);
        let area = Area::new(x, y, w, h);
        let of = (self.document.revision(), self.read, area, step, self.frames(time));
        let mut drawn = self.drawn.borrow_mut();
        if let Some(it) = drawn.as_ref().filter(|it| it.of == of) {
            return Part { pixels: it.pixels.clone(), area };
        }
        let ([wide, tall], bytes) = draw(map, &self.sheets, area, step, time);
        let pixels = Pixels::from_rgba(wide as u32, tall as u32, bytes);
        *drawn = Some(Drawn { of, pixels: pixels.clone() });
        Part { pixels, area }
    }

    /// All of it as it stands still, no larger than what is needed to see it whole.
    pub fn overview(&self) -> Pixels {
        let of = (self.document.revision(), self.read);
        let mut whole = self.whole.borrow_mut();
        if let Some((_, pixels)) = whole.as_ref().filter(|it| it.0 == of) {
            return pixels.clone();
        }
        let map = self.map();
        let [wide, tall] = map.pixels();
        let step = (wide.max(tall) / OVERVIEW).max(1);
        let ([wide, tall], bytes) = draw(map, &self.sheets, map.area(), step, 0);
        let pixels = Pixels::from_rgba(wide as u32, tall as u32, bytes);
        *whole = Some((of, pixels.clone()));
        pixels
    }

    /// Draws a few tiles of a sheet, in the area that they cover.
    pub fn small(&self, cells: Vec<([i32; 2], Cell)>, tiles: &str) -> Option<Part> {
        let of = cells.iter().map(|(at, _)| Area::new(at[0], at[1], 1, 1));
        let area = of.reduce(Area::with)?;
        let here = |([x, y], it): ([i32; 2], Cell)| ([x - area.x, y - area.y], it);
        let of = (cells.into_iter().map(here).collect::<Vec<_>>(), tiles.to_owned(), self.read);
        let mut all = self.small.borrow_mut();
        if let Some(at) = all.iter().position(|it| it.of == of) {
            // The one that was used last goes last.
            let it = all.remove(at);
            let pixels = it.pixels.clone();
            all.push(it);
            return Some(Part { pixels, area });
        }
        let mut map = Map::new([area.w, area.h], self.map().tile);
        let mut layer = map.tile_layer("", tiles);
        for (at, cell) in &of.0 {
            layer.set(*at, *cell);
        }
        map.layers.push(layer);
        let ([wide, tall], bytes) = draw(&map, &self.sheets, map.area(), 1, 0);
        let pixels = Pixels::from_rgba(wide as u32, tall as u32, bytes);
        if all.len() >= MOST_SMALL {
            all.remove(0);
        }
        all.push(Small { of, pixels: pixels.clone() });
        Some(Part { pixels, area })
    }

    /// Goes on with the tiles that move. Answers when it wants to be asked again.
    fn go_on(&self, art: &MapArt) -> Option<Duration> {
        (art.is_moving && self.has_moving()).then_some(MOVING)
    }

    /// Whether tiles that move show others than when it was drawn last.
    fn is_past(&self, art: &MapArt) -> bool {
        let now = self.frames(self.time(art));
        self.drawn.borrow().as_ref().is_some_and(|it| it.of.4 != now)
    }
}

/// Where the pointer is on a map that is seen through a camera.
pub fn press_at(camera: &Camera, [x, y]: [f32; 2], mods: rune::Mods) -> Press {
    let ([left, top, ..], zoom) = (camera.place(), camera.zoom());
    Press {
        at: [(x - left) / zoom, (y - top) / zoom],
        shift: mods.shift,
        alt: mods.alt,
        is_other: false,
        reach: REACH / zoom,
    }
}

/// What is worked on, with what it is worked on with.
pub struct AtMap<'a> {
    pub editor: &'a mut MapEditor,
    pub art: &'a mut Art,
    pub tools: &'a mut MapArt,
    pub camera: &'a mut Camera,
}

impl App {
    /// The map that is seen.
    pub fn map(&self) -> Option<&MapEditor> {
        match &self.opened()?.content {
            Content::Map(editor) => Some(editor),
            _ => None,
        }
    }

    pub fn map_mut(&mut self) -> Option<&mut MapEditor> {
        match &mut self.tabs.shown_mut()?.opened.content {
            Content::Map(editor) => Some(editor),
            _ => None,
        }
    }

    /// Does something to the map that is seen.
    pub fn change_map<T>(&mut self, act: impl FnOnce(&mut AtMap) -> T) -> Option<T> {
        let shown = self.tabs.shown_mut()?;
        let Content::Map(editor) = &mut shown.opened.content else { return None };
        let (art, tools) = (&mut self.art, &mut self.map_art);
        let camera = shown.camera.as_mut()?;
        editor.document.set_sprites(&self.objects.sizes);
        let answer = act(&mut AtMap { editor, art, tools, camera });
        let has_new = |it: &MapLayer| it.tiles().is_some_and(|it| !editor.sheets.contains_key(it));
        if editor.map().layers.iter().any(has_new) {
            editor.read_sheets();
        }
        let [wide, tall] = editor.map().pixels();
        if let Some(camera) = &mut shown.camera {
            camera.resize(wide as u32, tall as u32);
        }
        // What somebody works on doesn't make way for the next file.
        shown.is_kept |= editor.document.is_changed();
        Some(answer)
    }

    /// Goes on with what moves by itself on the map. Says whether something did.
    pub fn go_on_with_map(&mut self, tx: &mut Tx) -> bool {
        let Some(editor) = self.map() else { return false };
        let has_ants = editor.document.chosen().is_some();
        let moving = editor.go_on(&self.map_art);
        let is_past = editor.is_past(&self.map_art);
        let soon = [moving, has_ants.then_some(ANTS)].into_iter().flatten().min();
        if has_ants {
            self.art.ants = (self.art.ants + 1) % 8;
        }
        if let Some(soon) = soon {
            tx.wake_after(soon);
        }
        has_ants || is_past
    }

    // Sheets.

    /// The files that a layer can have its tiles from: the sheets of the game first, and then
    /// the pictures that none is there for.
    pub fn tile_files(&self) -> [Vec<&File>; 2] {
        let files = || self.project.iter().flat_map(|it| &it.files);
        let sheets: Vec<&File> = files().filter(|it| it.is_tiles()).collect();
        let stem = |it: &File| it.path.rsplit_once('.').map(|it| it.0.to_owned());
        let known: Vec<_> = sheets.iter().map(|it| stem(it)).collect();
        [sheets, files().filter(|it| it.is_png() && !known.contains(&stem(it))).collect()]
    }

    /// What a layer names to have its tiles from there, and the file that the map gets for that.
    fn tiles_from(
        &self,
        tiles: &Tiles,
        folder: &str,
        first: &str,
        tile: [i32; 2],
    ) -> Result<(String, Option<Vec<u8>>), String> {
        let own = |stem: &str, file: TilesFile| {
            Ok((inner(&format!("{stem}.{TILES_ENDING}")), Some(file.bytes()?)))
        };
        match tiles {
            Tiles::Own(name) => Ok((name.clone(), None)),
            Tiles::File(path) if path.ends_with(TILES_ENDING) => {
                Ok((path_from(folder, path), None))
            }
            Tiles::File(path) => {
                let it = self.take_image(path)?;
                own(it.stem(), it.tiles(tile, folder))
            }
            Tiles::Image(it) => own(it.stem(), it.tiles(tile, folder)),
            Tiles::Blank => {
                let [_, count] = self.art.new_tiles;
                let image = Image::new(tile[0] * count[0], tile[1] * count[1]);
                own(first, TilesFile::new(tile, image))
            }
        }
    }

    /// The same for the map that is seen, which has the file inside then.
    fn tiles_for_map(&mut self, tiles: &Tiles) -> Option<String> {
        self.map_art.popup = None;
        self.art.note = None;
        let folder = self.opened()?.file.folder().to_owned();
        let tile = self.map()?.map().tile;
        match self.tiles_from(tiles, &folder, "tiles", tile) {
            Ok((path, None)) => Some(path),
            Ok((name, Some(bytes))) => {
                let editor = self.map_mut()?;
                let name = editor.free_name(name_in(&name));
                editor.put_inside(&name, bytes);
                Some(name)
            }
            Err(why) => {
                self.art.note = Some(why);
                None
            }
        }
    }

    /// Opens the sheet of the layer that is worked on.
    pub fn open_sheet(&mut self) {
        let Some(map) = self.opened().map(|it| it.file.clone()) else { return };
        let Some(editor) = self.map() else { return };
        let Some(path) = editor.sheet().map(|it| it.0.to_owned()) else { return };
        let path = if editor.has_inside(&path) {
            Some(format!("{}/{path}", map.path))
        } else {
            path_in(map.folder(), &path)
        };
        let folder = self.project.as_ref().map(|it| it.folder.clone());
        if let Some((folder, path)) = folder.zip(path) {
            // Whoever goes there comes back to the map.
            self.tabs.keep(&map.path);
            self.open_file(&file_at(&folder, &path));
        }
    }

    /// Adds a layer above the one that is worked on: for tiles, or for objects.
    pub fn add_layer(&mut self, tiles: Option<&Tiles>) {
        self.map_art.popup = None;
        let tiles = match tiles {
            Some(tiles) => match self.tiles_for_map(tiles) {
                Some(path) => Some(path),
                None => return,
            },
            None => None,
        };
        self.change_map(|it| {
            let map = it.editor.map();
            let layer = match &tiles {
                Some(tiles) => map.tile_layer(&map.free_name("Layer"), tiles),
                None => Map::object_layer(&map.free_name("Objects")),
            };
            it.editor.document.add_layer(layer);
        });
    }

    /// Takes the tiles of the layer from another sheet, or from a picture.
    pub fn change_sheet(&mut self, tiles: &Tiles) {
        let Some(path) = self.tiles_for_map(tiles) else { return };
        self.change_map(|it| {
            let at = it.editor.document.layer();
            it.editor.document.edit_layer("Layer Tileset", at, |layer| {
                if let studio_core::map::Content::Tiles { tiles, .. } = &mut layer.content {
                    *tiles = path;
                }
            });
        });
    }

    /// Gives the tileset of the layer a file of its own, for other maps to use too.
    pub fn share_sheet(&mut self) {
        self.map_art.popup = None;
        let Some(map) = self.opened().map(|it| it.file.clone()) else { return };
        let Some(editor) = self.map() else { return };
        let Some(name) = editor.sheet().map(|it| it.0.to_owned()) else { return };
        let Some(bytes) = pack::get(&editor.inside, &name).map(<[u8]>::to_vec) else { return };
        let Some(project) = &self.project else { return };
        let (root, folder) = (project.folder.clone(), map.folder());
        let own = name_in(&name);
        let path = if folder.is_empty() { own.to_owned() } else { format!("{folder}/{own}") };
        let path = project.free_path(&path);
        if let Err(why) = write_file(&root.join(&path), &bytes) {
            return self.art.note = Some(format!("can't write `{path}`: {why}"));
        }
        let new = path_from(folder, &path);
        self.change_map(|it| {
            it.editor.document.edit("Share Tileset", |map| map.rename_sheet(&name, &new));
        });
        // Where it is open, that is the shared one now.
        if let Some(shown) = self.tabs.find_mut(&format!("{}/{name}", map.path)) {
            shown.goes_to(&root, file_at(&root, &path));
        }
        self.catch_up();
        self.art.said = Some(format!("Other maps can use {} now.", name_in(&path)));
    }

    /// Copies the tileset of the layer into the map, which has one of its own then.
    pub fn keep_sheet(&mut self) {
        self.map_art.popup = None;
        let Some(editor) = self.map() else { return };
        let Some(path) = editor.sheet().map(|it| it.0.to_owned()) else { return };
        if editor.has_inside(&path) {
            return;
        }
        let place = editor.folder().join(&path);
        let bytes = pack::read(&place).map_err(|why| why.to_string()).and_then(|it| {
            // One of Lumen 1.1 has its picture beside it.
            let mut file = TilesFile::read(&it, place.parent().unwrap_or(&place))?;
            // The image it was copied from is somewhere else, seen from here.
            if let Some(source) = &mut file.set.source {
                let from = path.rsplit_once('/').map_or("", |it| it.0);
                source.file = studio_core::map::path_beside(from, &source.file);
            }
            file.bytes()
        });
        match bytes {
            Ok(bytes) => {
                let name = editor.free_name(name_in(&path));
                self.change_map(|it| {
                    it.editor.put_inside(&name, bytes);
                    let document = &mut it.editor.document;
                    document.edit("Copy Tileset into Map", |map| map.rename_sheet(&path, &name));
                });
            }
            Err(why) => self.art.note = Some(format!("can't read `{path}`: {why}")),
        }
    }

    // New ones.

    /// The folder that a new map goes to: where the others are, or the tiles.
    pub fn maps_folder(&self) -> String {
        if let Some(folder) = &self.explorer.new_in {
            return folder.clone();
        }
        if let Some(home) = self.home_for("scenes") {
            return home;
        }
        let files = || self.project.iter().flat_map(|it| &it.files);
        let other = files().find(|it| it.is_map());
        let beside = match &self.map_art.new.tiles {
            Some(Tiles::File(path)) => files().find(|it| it.path == *path),
            _ => None,
        };
        match other.or(beside) {
            Some(it) => it.folder().to_owned(),
            None => self.resources_folder(),
        }
    }

    /// Gets ready to ask how a new map is to be. Its tiles are those of the game, or blank ones.
    pub fn begin_map(&mut self) {
        let [sheets, _] = self.tile_files();
        let is_there = |it: &Tiles| match it {
            Tiles::File(path) => self.project.as_ref().is_some_and(|game| game.has(path)),
            _ => false,
        };
        let first = sheets.first().map_or(Tiles::Blank, |it| Tiles::File(it.path.clone()));
        let tiles = self.map_art.new.tiles.clone().filter(is_there).unwrap_or(first);
        self.choose_first_tiles(Some(tiles));
    }

    /// Takes the tiles that a new map begins with, whose size it has too.
    pub fn choose_first_tiles(&mut self, tiles: Option<Tiles>) {
        (self.map_art.popup, self.no_game) = (None, None);
        let tile = match &tiles {
            Some(Tiles::File(path)) if path.ends_with(TILES_ENDING) => self
                .project
                .as_ref()
                .and_then(|it| Sheet::read(&it.folder, path).ok())
                .map(|it| it.set.tile),
            _ => None,
        };
        let new = &mut self.map_art.new;
        new.tile = tile.unwrap_or(new.tile);
        new.tiles = tiles;
    }

    /// Why a map can't have the name that is typed.
    pub fn why_no_map(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let folder = self.project.as_ref()?.folder.join(self.maps_folder());
        let is_there = folder.join(format!("{name}.{MAP_ENDING}")).exists();
        why_no_name(name).or_else(|| is_there.then(|| format!("`{name}` already exists.")))
    }

    pub fn make_map(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_map();
        if self.no_game.is_some() {
            return;
        }
        let new = self.map_art.new.clone();
        let (name, folder) = (self.typed.text.trim().to_owned(), self.maps_folder());
        let tiles = new.tiles.as_ref().map(|it| self.tiles_from(it, &folder, &name, new.tile));
        let tiles = match tiles.transpose() {
            Ok(tiles) => tiles,
            Err(why) => return self.no_game = Some(why),
        };
        let mut inside = Vec::new();
        let mut map = Map::new(new.size, new.tile);
        if let Some((tiles, own)) = tiles {
            inside.extend(own.map(|it| (tiles.clone(), it)));
            map.layers.push(map.tile_layer("Ground", &tiles));
            map.layers.push(map.tile_layer("Above", &tiles));
        }
        map.layers.push(Map::object_layer("Objects"));
        match self.put_map(&path_in_folder(&folder, &name), &map, inside) {
            Ok(file) => {
                self.show_over(None, tx);
                self.open_map(&file);
                self.change_map(|it| it.editor.document.go_to_layer(0));
            }
            Err(why) => self.no_game = Some(why),
        }
    }

    /// Writes a new map.
    fn put_map(&mut self, path: &str, map: &Map, inside: Vec<Entry>) -> Result<File, String> {
        let folder = self.project.as_ref().map(|it| it.folder.clone()).ok_or("no game is open")?;
        let bytes = Pack { text: map.write(), inside }.write()?;
        write_file(&folder.join(path), &bytes)
            .map_err(|why| format!("can't write `{path}`: {why}"))?;
        // A scene is a map and a class, and both are made at once.
        let class = self.make_scene_class(path)?;
        self.catch_up();
        let name = if class.is_some() { "New Scene" } else { "New Map" };
        let made: Vec<String> = [path.to_owned()].into_iter().chain(class).collect();
        self.note_made(&made, name);
        Ok(file_at(&folder, path))
    }

    fn open_map(&mut self, file: &File) {
        self.open_file(file);
        self.tabs.keep(&file.path);
    }

    /// Whether what is seen is a map of Tiled.
    pub fn is_tiled(&self) -> bool {
        self.opened()
            .is_some_and(|it| matches!(&it.content, Content::Text(editor) if editor.is_tiled))
    }

    /// Makes a map of the one of Tiled that is seen, with its sheets. The old one stays.
    pub fn take_from_tiled(&mut self) {
        match self.made_from_tiled() {
            Ok(file) => self.open_map(&file),
            Err(why) => self.problem = Some(format!("can't convert the map: {why}")),
        }
    }

    fn made_from_tiled(&mut self) -> Result<File, String> {
        let path = self.shown_path().to_owned();
        let root = self.project.as_ref().map(|it| it.folder.clone()).ok_or("no game is open")?;
        let place = root.join(&path);
        let beside = place.parent().unwrap_or(&root).to_owned();
        let text = fs::read_to_string(&place).map_err(|why| why.to_string())?;
        let read = |path: &str| fs::read_to_string(beside.join(path)).ok();
        let (map, sheets) = from_tiled(&text, read)?;
        for (path, set) in sheets {
            let place = beside.join(&path);
            // One that somebody has made better since is not written over.
            if !place.exists() {
                let drawing = TilesFile::beside(&set, place.parent().unwrap_or(&beside));
                write_file(&place, &TilesFile { set, drawing, is_whole: true }.bytes()?)
                    .map_err(|why| format!("can't write `{path}`: {why}"))?;
            }
        }
        let first = name_of(&path);
        let stem = first.strip_suffix(&format!(".{MAP_ENDING}")).unwrap_or(&first);
        let others = (2..).map(|at| format!("{stem}-{at}.{MAP_ENDING}"));
        let mut paths = std::iter::once(first.clone()).chain(others);
        let path = paths.find(|it| !root.join(it).exists()).unwrap_or_default();
        self.put_map(&path, &map, Vec::new())
    }

    /// Writes the whole map into a picture.
    pub fn export_map(&mut self, tx: &mut Tx) {
        let Some(editor) = self.map() else { return };
        let (map, [wide, tall]) = (editor.map(), editor.map().pixels());
        if wide.max(tall) > MOST_SIDE {
            let why = format!(
                "can't export the map: an image of {wide} × {tall} pixels is too \
                large"
            );
            return self.art.note = Some(why);
        }
        let (_, bytes) = draw(map, &editor.sheets, map.area(), 1, 0);
        let bytes = png(&Image::from_bytes(wide as u32, tall as u32, &bytes));
        self.export(bytes, "png", tx);
    }
}

/// What a sheet inside of a map is called there. They are in a folder of their own, so that none
/// has the name of a file that is beside the map.
fn inner(name: &str) -> String {
    format!("tilesets/{name}")
}

fn name_in(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |it| it.1)
}

fn path_in_folder(folder: &str, name: &str) -> String {
    let name = format!("{name}.{MAP_ENDING}");
    if folder.is_empty() { name } else { format!("{folder}/{name}") }
}
