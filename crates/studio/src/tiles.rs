//! What is known of the tiles in a picture, as it is open, and what a press on one of them says.

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use rune::{Icon, Pixels};
use studio_core::map::{
    CELLS, Cell, Map, Sheet, Sides, Source, TileDocument, TileShape, TilesFile, checksum, draw, fit,
};
use studio_core::sprite::palette::colors_of;
use studio_core::sprite::{Area, Image, Sprite, SpriteFile, line};

use crate::app::App;
use crate::art::{Art, Editor};
use crate::camera::Camera;
use crate::files::Content;
use crate::icons;
use crate::maps::MapArt;
use crate::saving::{Upkeep, Work};

/// What a press on a tile says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Which part of it is in the way.
    Solid,
    /// What else it is, such as water.
    Flags,
    /// That it is of a terrain, and on which sides that goes on.
    Terrain,
    /// Which tiles it shows one after the other.
    Moving,
    /// Which tiles stand, and where their foot is.
    Depth,
    /// What else is to be known of it.
    Values,
}

impl Mark {
    /// Every one, with what it is called and the key that takes it.
    pub const ALL: [(Mark, &'static str, char); 6] = [
        (Mark::Solid, "Collision", '1'),
        (Mark::Flags, "Flags", '2'),
        (Mark::Terrain, "Auto Tiles", '3'),
        (Mark::Moving, "Animations", '4'),
        (Mark::Depth, "Depth", '5'),
        (Mark::Values, "Values", '6'),
    ];
}

/// What a terrain is painted with. A tile has 3 by 3 cells, and the right button erases them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painter {
    /// One cell after the other.
    Brush,
    Eraser,
    /// All cells from one to another.
    Rectangle,
    /// All cells of whole tiles.
    Fill,
}

impl Painter {
    /// Every one, with what it is called and its key, which are those of the tools for maps.
    pub const ALL: [(Painter, &'static str, &'static Icon, char); 4] = [
        (Painter::Brush, "Brush", &icons::PENCIL, 'b'),
        (Painter::Eraser, "Eraser", &icons::CLEAR, 'e'),
        (Painter::Rectangle, "Rectangle", &icons::RECTANGLE, 'u'),
        (Painter::Fill, "Fill Tile", &icons::BUCKET, 'g'),
    ];
}

/// The step that makes tiles, in what is known of them and in the picture.
pub const MADE: &str = "Auto Tiles";
/// The step that takes another picture.
const REPLACED: &str = "Replace Image";
/// The step that takes back what another app has done to the picture.
pub const OUTSIDE: &str = "Edit in Another App";

/// How many places there are to try a terrain, across and down.
pub const TRIAL: [i32; 2] = [13, 9];

/// How large a cell is there. Tiles that are taller than they are wide, such as walls, stand on
/// square ones, as they do in a map.
pub fn trial_cell([wide, tall]: [i32; 2]) -> [i32; 2] {
    [wide, tall.min(wide)]
}

/// What is drawn there at first, which has most of the shapes.
const BEGIN: [&str; 9] = [
    ".............",
    ".#####....#..",
    ".######..###.",
    ".##.###...#..",
    ".##.####.....",
    ".########.#..",
    "....#####.##.",
    ".##......###.",
    ".............",
];

/// Where a terrain is tried out, and its shapes, as they were drawn last.
pub struct Trial {
    /// The places that are of the terrain.
    is_on: Vec<bool>,
    /// Whether the pointer draws there, or erases.
    pub brush: Option<bool>,
    pub seen: Option<Pixels>,
    pub chart: Option<Pixels>,
}

impl Trial {
    fn new() -> Trial {
        let is_on = BEGIN.iter().flat_map(|it| it.bytes()).map(|it| it == b'#').collect();
        Trial { is_on, brush: None, seen: None, chart: None }
    }

    fn at([x, y]: [i32; 2]) -> Option<usize> {
        let is_there = (0..TRIAL[0]).contains(&x) && (0..TRIAL[1]).contains(&y);
        is_there.then_some((y * TRIAL[0] + x) as usize)
    }

    pub fn begin(&mut self, at: [i32; 2], is_away: bool) {
        self.brush = Trial::at(at).map(|it| !is_away && !self.is_on[it]);
        self.go_over(at);
    }

    pub fn go_over(&mut self, at: [i32; 2]) {
        if let Some((is_on, at)) = self.brush.zip(Trial::at(at)) {
            self.is_on[at] = is_on;
        }
    }
}

/// What the pointer is in the middle of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marking {
    /// Tiles get the shape of the brush, or are no more in the way.
    Solid(bool),
    /// Tiles get a flag, or lose it.
    Flag(bool),
    /// Cells are painted with a terrain, or erased.
    Paint { from: [i32; 2], is_away: bool },
    /// A block stands on its bottom, or lies flat again.
    Depth { from: [i32; 2], is_away: bool },
    /// Tiles are gone over that one shows after the other.
    Moving { from: [i32; 2], is_away: bool },
}

/// A tileset that is open: what is known of its tiles, and the picture that they are in.
pub struct TilesEditor {
    pub document: TileDocument,
    /// The picture as it is drawn on, if there is one.
    pub drawing: Option<Box<Editor>>,
    /// Whether the picture is drawn on now, and not said what its tiles are.
    pub is_drawing: bool,
    /// Whether the picture is in the file already. It is beside it in files of Lumen 1.1.
    pub is_whole: bool,
    /// The image it was copied from as it was looked at last, and whether that is another one.
    source: Option<(Source, Option<SystemTime>, bool)>,
    /// How far the drawing was when it was looked at last.
    followed: Option<u64>,
    /// The folder it is in, from which an older file has its picture.
    pub folder: PathBuf,
    /// The picture as large as it is, or why there is none.
    pub picture: Result<([i32; 2], Pixels), String>,
    /// The same to be read from.
    pub image: Image,
    pub trial: Trial,
    /// Whether the next press takes the tile that stands for the terrain.
    pub is_picking: bool,
    /// Where the pointer is, in pixels of the picture.
    pub hover: Option<[f32; 2]>,
    pub marking: Option<Marking>,
    /// The cells that the brush went over since the button went down.
    stroke: Vec<[i32; 2]>,
    /// The terrain that tiles are marked with.
    pub terrain: usize,
    /// The flag that they are.
    pub flag: usize,
    /// The tile whose shape, values or animation is seen.
    pub chosen: Option<u32>,
    /// When it was opened, from which its tiles move.
    pub since: Instant,
    upkeep: Upkeep,
}

impl Work for TilesEditor {
    fn is_changed(&self) -> bool {
        self.document.is_changed() || self.drawing.as_ref().is_some_and(|it| it.is_changed())
    }

    fn revision(&self) -> u64 {
        let drawn = self.drawing.as_ref().map_or(0, |it| it.revision());
        (self.document.revision() << 32) + drawn
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy() || self.drawing.as_ref().is_some_and(|it| it.is_busy())
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        let drawing = self.drawing.as_ref().map(|it| it.file());
        TilesFile::write(self.document.set(), drawing.as_ref())
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

impl TilesEditor {
    pub fn new(file: TilesFile, folder: PathBuf) -> TilesEditor {
        let mut editor = TilesEditor {
            document: TileDocument::new(file.set),
            drawing: None,
            is_drawing: false,
            is_whole: file.is_whole,
            source: None,
            followed: None,
            folder,
            picture: Err(String::new()),
            image: Image::new(0, 0),
            trial: Trial::new(),
            is_picking: false,
            hover: None,
            marking: None,
            stroke: Vec::new(),
            terrain: 0,
            flag: 0,
            chosen: None,
            since: Instant::now(),
            upkeep: Upkeep::default(),
        };
        editor.take_drawing(file.drawing);
        let mut set = editor.document.set().clone();
        if set.paint_makers(editor.grid()[0]) {
            editor.document = TileDocument::new(set);
            editor.try_out();
        }
        editor
    }

    /// Has another picture, which nothing was done to yet.
    fn take_drawing(&mut self, drawing: Result<SpriteFile, String>) {
        match drawing {
            Ok(mut file) => {
                if file.sprite.palette.is_empty() {
                    file.sprite.palette = colors_of(&file.sprite);
                }
                self.drawing = Some(Box::new(Editor::of_file(file)));
                self.followed = None;
                self.follow();
            }
            Err(why) => {
                self.drawing = None;
                self.is_drawing = false;
                self.picture = Err(format!("The image can't be opened: {why}."));
            }
        }
    }

    /// Takes the picture in the place of the one that there is, as one step.
    pub fn replace_picture(&mut self, image: Image, source: Option<Source>) {
        match &mut self.drawing {
            Some(it) => {
                if it.document.edit(REPLACED, |sprite| sprite.replace(image)) {
                    self.document.mark(REPLACED, |set| set.source = source);
                } else {
                    self.document.edit(REPLACED, |set| set.source = source);
                }
                it.refresh(&Art::default());
            }
            None => {
                self.take_drawing(Ok(SpriteFile::new(Sprite::from_image(image))));
                if let Some(it) = &mut self.drawing {
                    it.document.set_unsaved();
                }
                self.document.edit(REPLACED, |set| set.source = source);
            }
        }
        self.follow();
    }

    /// Whether a file is another one than when the picture was copied from it. It is only read
    /// if it has changed since it was looked at last.
    pub fn is_other(&mut self, source: &Source, place: &Path) -> bool {
        let changed = std::fs::metadata(place).ok().and_then(|it| it.modified().ok());
        if let Some((_, _, is_other)) =
            self.source.as_ref().filter(|it| it.0 == *source && it.1 == changed)
        {
            return *is_other;
        }
        let is_other = std::fs::read(place).is_ok_and(|it| checksum(&it) != source.checksum);
        self.source = Some((source.clone(), changed, is_other));
        is_other
    }

    /// Reads the picture of an older file again, which somebody can have changed beside it.
    pub fn read_picture(&mut self) {
        if self.is_whole || self.drawing.as_ref().is_some_and(|it| it.is_changed()) {
            return;
        }
        let read = TilesFile::beside(self.document.set(), &self.folder);
        let flat = |it: &SpriteFile| it.sprite.flatten(0, it.sprite.area());
        // What can be undone in one that is still the same stays.
        let is_same =
            read.as_ref().is_ok_and(|it| self.drawing.is_some() && flat(it) == self.image);
        if !is_same {
            self.take_drawing(read);
        }
    }

    /// Has the tiles be as they are drawn now.
    pub fn follow(&mut self) {
        let Some(drawing) = &self.drawing else { return };
        if self.followed.replace(drawing.revision()) != Some(drawing.revision()) {
            let sprite = drawing.sprite();
            self.take_picture(sprite.flatten(0, sprite.area()));
        }
    }

    /// It as a map has it, though it may not be saved.
    pub fn sheet(&self) -> Option<Sheet> {
        self.drawing.as_ref()?;
        Some(Sheet { set: self.document.set().clone(), picture: self.image.clone() })
    }

    /// Whether the next step back or forth is one of those that are one in what is known of the
    /// tiles and one in the picture.
    fn is_of_both(&self, is_back: bool) -> bool {
        let drawn = self.drawing.as_ref().map(|it| &it.document);
        let (own, drawn) = if is_back {
            (self.document.can_undo(), drawn.and_then(|it| it.can_undo()))
        } else {
            (self.document.can_redo(), drawn.and_then(|it| it.can_redo()))
        };
        own == drawn && own.is_some_and(|it| [MADE, REPLACED, OUTSIDE].contains(&it))
    }

    /// Goes one step back or forth.
    pub fn go(&mut self, is_back: bool) {
        let is_of_both = self.is_of_both(is_back) && !self.document.is_busy();
        self.document.go(is_back);
        if let Some(it) = self.drawing.as_mut().filter(|_| is_of_both) {
            if is_back {
                it.document.undo()
            } else {
                it.document.redo()
            }
            it.refresh(&Art::default());
            self.follow();
        }
    }

    fn take_picture(&mut self, image: Image) {
        let (wide, tall) = (image.width(), image.height());
        let pixels = Pixels::from_rgba(wide as u32, tall as u32, image.bytes());
        self.picture = Ok(([wide, tall], pixels));
        self.image = image;
        self.try_out();
    }

    /// Draws what is tried out, and the shapes that there are, as the terrain is now.
    pub fn try_out(&mut self) {
        let set = self.document.set();
        (self.trial.seen, self.trial.chart) = (None, None);
        let Some(terrain) = set.terrains.get(self.terrain) else { return };
        let Some(first) = terrain.tiles.keys().next() else { return };
        let sheet = Sheet { set: set.clone(), picture: self.image.clone() };
        let path = "trial";
        let mut map = Map::new(TRIAL, trial_cell(set.tile));
        let mut layer = map.tile_layer(path, path);
        let places = map.area().pixels().zip(&self.trial.is_on).filter(|it| *it.1);
        places.for_each(|(at, _)| _ = layer.set(at, Cell::new(*first)));
        fit(&mut layer, set, map.area(), map.area());
        map.layers = vec![layer];

        let mut chart = Map::new([12, 4], set.tile);
        let mut layer = chart.tile_layer(path, path);
        for (at, sides) in Sides::chart() {
            if let Some(tile) = terrain.with_shape(sides) {
                layer.set(at, Cell::new(tile));
            }
        }
        chart.layers = vec![layer];
        let sheets = [(path.to_owned(), Ok(sheet))].into_iter().collect();
        let drawn = |map: &Map| {
            let (size, bytes) = draw(map, &sheets, map.area(), 1, 0);
            Some(Pixels::from_rgba(size[0] as u32, size[1] as u32, bytes))
        };
        (self.trial.seen, self.trial.chart) = (drawn(&map), drawn(&chart));
    }

    pub fn camera(&self) -> Camera {
        let [wide, tall] = self.picture.as_ref().map_or([256, 256], |it| it.0);
        Camera::new(wide as u32, tall as u32)
    }

    /// How many tiles there are across and down.
    pub fn grid(&self) -> [i32; 2] {
        self.picture.as_ref().map_or([0, 0], |it| self.document.set().grid(it.0))
    }

    /// Where a tile is in the picture.
    pub fn area(&self, tile: u32) -> Area {
        self.document.set().place(tile, self.grid()[0])
    }

    /// The place of the tile that is somewhere in the picture, across and down. It is the
    /// nearest one if there is none.
    pub fn place(&self, at: [f32; 2]) -> [i32; 2] {
        let (set, grid) = (self.document.set(), self.grid());
        [0, 1].map(|side| {
            let step = (set.tile[side] + set.spacing) as f32;
            let place = ((at[side] - set.margin as f32) / step).floor() as i32;
            place.clamp(0, (grid[side] - 1).max(0))
        })
    }

    /// The number of the tile at a place.
    pub fn tile(&self, [x, y]: [i32; 2]) -> u32 {
        (y * self.grid()[0] + x).max(0) as u32
    }

    /// The tile that the pointer is on, if it is on one.
    pub fn hovered(&self) -> Option<u32> {
        let at = self.hover?;
        let grid = self.grid();
        let tile = self.tile(self.place(at));
        let area = self.area(tile);
        let is_on = area.has(at.map(|it| it.floor() as i32));
        (is_on && grid[0] > 0 && grid[1] > 0).then_some(tile)
    }

    /// The cell that a place is in, of which each tile has 3 by 3.
    pub fn cell(&self, at: [f32; 2]) -> [i32; 2] {
        let place = self.place(at);
        let area = self.area(self.tile(place));
        let (from, size) = ([area.x, area.y], [area.w, area.h]);
        [0, 1].map(|side| {
            let part = (at[side] - from[side] as f32) * CELLS as f32 / size[side] as f32;
            place[side] * CELLS + (part.floor() as i32).clamp(0, CELLS - 1)
        })
    }

    /// The button goes down on a tile, or what was begun goes on.
    pub fn press(&mut self, tools: &MapArt, at: [f32; 2], is_other: bool) {
        if self.hovered().is_none() {
            return;
        }
        let (place, tile) = (self.place(at), self.tile(self.place(at)));
        self.marking = match tools.mark {
            Mark::Solid => {
                self.chosen = Some(tile);
                self.document.begin("Collision");
                // What has the shape already loses it, as one does with the others.
                let is_it = self.document.set().shape(tile).as_ref() == Some(&tools.shape);
                Some(Marking::Solid(!is_other && !is_it))
            }
            Mark::Flags => {
                if self.document.set().flags.is_empty() {
                    self.flag = self.document.add_flag();
                }
                self.document.begin("Flag");
                let has_it = self
                    .document
                    .set()
                    .flags
                    .get(self.flag)
                    .is_some_and(|it| it.tiles.contains(&tile));
                Some(Marking::Flag(!is_other && !has_it))
            }
            Mark::Terrain if std::mem::take(&mut self.is_picking) => {
                let at = self.terrain;
                self.document.edit("Thumbnail", |set| set.terrains[at].shown = Some(tile));
                None
            }
            Mark::Terrain => {
                self.chosen = Some(tile);
                if self.document.set().terrains.is_empty() {
                    self.terrain = self.document.add_terrain();
                }
                self.document.begin("Paint Auto Tiles");
                self.stroke.clear();
                let is_away = is_other || tools.painter == Painter::Eraser;
                Some(Marking::Paint { from: self.cell(at), is_away })
            }
            Mark::Depth => {
                // A press on what stands already chooses it, and one that goes on is for more.
                self.chosen = Some(tile);
                self.document.begin("Depth");
                Some(Marking::Depth { from: place, is_away: is_other })
            }
            Mark::Moving => {
                self.document.begin("Animation");
                // One press only chooses. A later picture stands for the tile that shows it.
                let moving = &self.document.set().moving;
                let is_in = |it: &&u32| moving[it].frames.contains(&tile);
                let first = moving.keys().find(is_in).filter(|_| !moving.contains_key(&tile));
                self.chosen = Some(first.copied().unwrap_or(tile));
                Some(Marking::Moving { from: place, is_away: is_other })
            }
            Mark::Values => {
                self.chosen = Some(tile);
                None
            }
        };
        self.go_over(tools, at);
    }

    /// The pointer goes over tiles while the button is down.
    pub fn go_over(&mut self, tools: &MapArt, at: [f32; 2]) {
        let (place, columns, terrain) = (self.place(at), self.grid()[0], self.terrain);
        let tile = self.tile(place);
        match self.marking {
            Some(Marking::Solid(is_solid)) => {
                self.chosen = Some(tile);
                self.document.change(|set| set.set_shape(tile, is_solid.then_some(&tools.shape)));
            }
            Some(Marking::Flag(has_it)) => {
                let flag = self.flag;
                self.document.change(|set| {
                    let Some(it) = set.flags.get_mut(flag) else { return };
                    if has_it {
                        it.tiles.insert(tile);
                    } else {
                        it.tiles.remove(&tile);
                    }
                });
            }
            Some(Marking::Paint { from, is_away }) => {
                let (cell, grid) = (self.cell(at), self.grid());
                let last = self.stroke.last().copied();
                if last == Some(cell) {
                    return;
                }
                match tools.painter {
                    // The pointer can be far from where it was, and all between is painted too.
                    Painter::Brush | Painter::Eraser => {
                        self.stroke.extend(line(last.unwrap_or(cell), cell));
                    }
                    Painter::Rectangle | Painter::Fill => {
                        let [from, to] = [from, cell].map(|it| match tools.painter {
                            Painter::Fill => it.map(|it| it.div_euclid(CELLS)),
                            _ => it,
                        });
                        let Area { x, y, w, h } = Area::between(from, to);
                        let by = if tools.painter == Painter::Fill { CELLS } else { 1 };
                        self.stroke = Area::new(x * by, y * by, w * by, h * by).pixels().collect();
                        // Where the pointer is comes last.
                        self.stroke.push(cell);
                    }
                }
                let stroke = &self.stroke;
                self.document.change_anew(|set| {
                    set.paint(terrain, stroke.iter().copied(), grid, is_away);
                });
            }
            Some(Marking::Depth { from, is_away }) => {
                let block = Area::between(from, place);
                self.document.change_anew(|set| {
                    let is_one = block.w * block.h == 1;
                    let stands = set.depth.contains_key(&tile);
                    if is_away && is_one {
                        // All of a tree lies flat again, wherever it is pressed.
                        for it in
                            set.standing_with(tile, columns).map(|it| it.0).unwrap_or_default()
                        {
                            set.depth.remove(&it);
                        }
                    } else if is_away || !(is_one && stands) {
                        set.set_standing(block, columns, is_away);
                    }
                });
            }
            Some(Marking::Moving { is_away: true, .. }) => {
                let tiles = self.together(tools.together);
                self.document.change(|set| set.moving.retain(|it, _| !tiles.contains(it)));
            }
            Some(Marking::Moving { from, .. }) if tools.together != [1, 1] => {
                let size = tools.together;
                // Within one picture, nothing has been said yet.
                let is_one = (0..2).all(|it| place[it] - from[it] < size[it]);
                self.document.change_anew(|set| {
                    if !is_one {
                        set.set_moving_together(from, place, size, columns);
                    }
                });
            }
            Some(Marking::Moving { from, .. }) => {
                let (from, to) = (self.tile(from), tile);
                // Going back over them, the first is still the one that is on the map.
                let frames = if from <= to {
                    (from..=to).collect()
                } else {
                    (to..=from).rev().collect::<Vec<_>>()
                };
                self.document.change_anew(|set| {
                    if frames.len() > 1 {
                        set.set_moving(frames);
                    }
                });
            }
            None => {}
        }
    }

    /// The tile that is seen and those that move together with it.
    pub fn together(&self, size: [i32; 2]) -> Vec<u32> {
        let Some(chosen) = self.chosen else { return Vec::new() };
        let columns = self.grid()[0].max(1);
        let at = [chosen as i32 % columns, chosen as i32 / columns];
        let all = Area::new(at[0], at[1], size[0], size[1]);
        let is_there = |it: &[i32; 2]| it[0] < columns;
        all.pixels().filter(is_there).map(|it| self.tile(it)).collect()
    }

    /// Whether the tile that is seen has the shape of the brush. It then changes with it.
    pub fn is_shaped(&self, shape: &TileShape) -> bool {
        self.chosen.and_then(|it| self.document.set().shape(it)).as_ref() == Some(shape)
    }

    /// The button is lifted, or what was begun is let go of.
    pub fn release(&mut self, is_kept: bool) {
        self.marking = None;
        if is_kept { self.document.settle() } else { self.document.cancel() }
    }
}

impl App {
    /// Has what is known of the tiles go with their picture where a step is of both, before that
    /// goes a step.
    pub fn go_with_tiles(&mut self, is_back: bool) {
        let Some(Content::Tiles(it)) = self.tabs.shown_mut().map(|it| &mut it.opened.content)
        else {
            return;
        };
        let is_busy = it.drawing.as_ref().is_some_and(|it| it.is_busy());
        if it.is_drawing && it.is_of_both(is_back) && !is_busy {
            it.document.go(is_back);
        }
    }

    /// The tileset that is seen, unless its picture is drawn on.
    pub fn tiles(&self) -> Option<&TilesEditor> {
        match &self.opened()?.content {
            Content::Tiles(editor) if !editor.is_drawing => Some(editor),
            _ => None,
        }
    }

    /// Does something to the file of a sheet that is seen.
    pub fn change_tiles<T>(
        &mut self,
        act: impl FnOnce(&mut TilesEditor, &mut MapArt, &mut Art) -> T,
    ) -> Option<T> {
        let shown = self.tabs.shown_mut()?;
        let Content::Tiles(editor) = &mut shown.opened.content else { return None };
        if editor.is_drawing {
            return None;
        }
        let before = (editor.document.revision(), editor.terrain, editor.trial.is_on.clone());
        let answer = act(editor, &mut self.map_art, &mut self.art);
        editor.terrain = editor.terrain.min(editor.document.set().terrains.len().max(1) - 1);
        editor.flag = editor.flag.min(editor.document.set().flags.len().max(1) - 1);
        if before != (editor.document.revision(), editor.terrain, editor.trial.is_on.clone()) {
            editor.try_out();
        }
        shown.is_kept |= editor.is_changed();
        Some(answer)
    }
}
