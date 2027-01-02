//! A map that somebody works on: what is chosen, what the pointer is doing, and all that can be
//! undone.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::draw::Sheets;
use super::history::History;
use super::model::{Brush, Cell, Content, Map, MapLayer, Stamp};
use super::object::{MOST_POINTS, MapObject};
use super::patch::{chance, fit};
use super::tiles::TileSet;
use crate::sprite::{Area, Join, Mask, draw};

/// What the pointer does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MapTool {
    /// Puts tiles down.
    #[default]
    Stamp,
    /// Takes them away.
    Eraser,
    /// Fills what hangs together.
    Fill,
    /// Fills a rectangle.
    Rectangle,
    /// Draws a line.
    Line,
    /// Takes tiles from the map.
    Pick,
    /// Chooses places, moves what is chosen, and works on objects.
    Select,
    /// Makes objects.
    Object,
    /// Moves what is seen.
    Hand,
    /// Looks closer.
    Zoom,
}

impl MapTool {
    /// Whether it puts down what the brush has.
    pub fn draws(self) -> bool {
        matches!(self, MapTool::Stamp | MapTool::Fill | MapTool::Rectangle | MapTool::Line)
    }
}

/// How somebody works, whichever map it is on.
#[derive(Clone, Debug)]
pub struct MapTools {
    /// What the pointer does.
    pub tool: MapTool,
    /// What is put down.
    pub stamp: Stamp,
    /// The terrain that is put down instead, by its place among those of the sheet.
    pub terrain: Option<usize>,
    /// How many places the eraser has on a side, and a terrain.
    pub size: i32,
    /// Whether one of the brush's tiles is put on each place, as if by chance.
    pub is_random: bool,
    /// Whether every place like the one that is pressed is filled, and not only what hangs
    /// together.
    pub is_everywhere: bool,
    /// Whether terrains find their edges again where something beside them changes.
    pub is_fitting: bool,
    /// How what is chosen is joined with what was.
    pub join: Join,
    /// The kind of an object that is made.
    pub kind: String,
}

impl Default for MapTools {
    fn default() -> MapTools {
        MapTools {
            tool: MapTool::default(),
            stamp: Stamp::one(Cell::new(0)),
            terrain: None,
            size: 1,
            is_random: false,
            is_everywhere: false,
            is_fitting: true,
            join: Join::Replace,
            kind: String::new(),
        }
    }
}

/// Where the pointer is, and what is held with it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Press {
    /// Where on the map, in pixels.
    pub at: [f32; 2],
    /// Shift is held.
    pub shift: bool,
    /// Alt is held.
    pub alt: bool,
    /// It is the other button, which takes away.
    pub is_other: bool,
    /// How near is near enough to take hold of something, in pixels of the map.
    pub reach: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct State {
    map: Map,
    chosen: Option<Mask>,
    layer: usize,
    object: Option<usize>,
}

#[derive(Debug)]
enum Busy {
    /// Places are covered, one after the other.
    Draws { from: [i32; 2], last: [i32; 2], is_away: bool },
    /// Something between where it began and where it is.
    Spans { from: [i32; 2], is_away: bool },
    /// Tiles are taken from the map.
    Picks { from: [i32; 2] },
    /// Places are chosen.
    Chooses { from: [i32; 2], join: Join },
    /// What is chosen moves.
    Moves { from: [i32; 2], is_copy: bool },
    /// An object moves, or one of its sides does. Both numbers are 0 for all of it.
    Pulls { from: [f32; 2], sides: [i32; 2] },
    /// A corner of a polygon moves.
    Bends { corner: usize, from: [f32; 2], was: [i32; 2] },
    /// An object is made.
    Makes { from: [f32; 2] },
}

/// A map that is worked on.
#[derive(Debug)]
pub struct MapDocument {
    now: State,
    history: History<State>,
    busy: Option<(State, Busy)>,
    /// Where something was put last, from which Shift draws a line.
    last: Option<[i32; 2]>,
    revision: u64,
    /// How large the sprite of each kind of object is, for those that have one.
    sprites: Rc<BTreeMap<String, [i32; 2]>>,
}

impl MapDocument {
    /// One with a map that was just read or made.
    pub fn new(map: Map) -> MapDocument {
        let layer = map.layers.len().saturating_sub(1);
        // Whoever opens a map mostly wants to draw on it.
        let layer = map.layers.iter().position(MapLayer::has_tiles).unwrap_or(layer);
        let now = State { map, chosen: None, layer, object: None };
        MapDocument {
            now,
            history: History::default(),
            busy: None,
            last: None,
            revision: 1,
            sprites: Rc::default(),
        }
    }

    /// Says how large the sprite of each kind is, which is where an object can be pressed.
    pub fn set_sprites(&mut self, sprites: &Rc<BTreeMap<String, [i32; 2]>>) {
        self.sprites = Rc::clone(sprites);
    }

    /// The map as it is seen.
    pub fn map(&self) -> &Map {
        &self.now.map
    }

    /// Where the layer is that is worked on.
    pub fn layer(&self) -> usize {
        self.now.layer
    }

    /// The layer that is worked on. A map can be without one.
    pub fn at_layer(&self) -> Option<&MapLayer> {
        self.now.map.layers.get(self.now.layer)
    }

    /// The places that are chosen, if any are.
    pub fn chosen(&self) -> Option<&Mask> {
        self.now.chosen.as_ref()
    }

    /// Where the object is among those of its layer that is chosen.
    pub fn object(&self) -> Option<usize> {
        self.now.object
    }

    /// The object that is chosen.
    pub fn at_object(&self) -> Option<&MapObject> {
        self.at_layer()?.objects().get(self.now.object?)
    }

    /// Counts up with each change that can be seen.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the pointer is in the middle of something.
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    /// Goes to a layer.
    pub fn go_to_layer(&mut self, layer: usize) {
        if layer < self.now.map.layers.len() && layer != self.now.layer {
            self.settle();
            (self.now.layer, self.now.object) = (layer, None);
            self.revision += 1;
        }
    }

    /// Chooses an object, or none.
    pub fn choose_object(&mut self, object: Option<usize>) {
        self.settle();
        self.now.object = object;
        self.revision += 1;
    }

    // Undo.

    /// Whether something was done since it was saved.
    pub fn is_changed(&self) -> bool {
        self.history.is_changed()
    }

    /// Says that it is saved as it is now, or that it isn't however much is undone.
    pub fn set_saved(&mut self, is_saved: bool) {
        self.history.set_saved(is_saved);
    }

    /// What undo would undo.
    pub fn can_undo(&self) -> Option<&'static str> {
        self.history.name(true)
    }

    /// What redo would do again.
    pub fn can_redo(&self) -> Option<&'static str> {
        self.history.name(false)
    }

    /// Takes back what was done last, or does it again.
    pub fn go(&mut self, is_back: bool) {
        // Something that isn't done yet is what somebody wants to have back.
        if self.busy.is_some() {
            return self.cancel();
        }
        self.history.go(is_back, &mut self.now);
        self.after_change();
    }

    fn after_change(&mut self) {
        self.now.layer = self.now.layer.min(self.now.map.layers.len().saturating_sub(1));
        let count = self.at_layer().map_or(0, |it| it.objects().len());
        self.now.object = self.now.object.filter(|it| *it < count);
        self.revision += 1;
    }

    /// Remembers what was before, if it is another now. Says whether it is.
    fn remember(&mut self, name: &'static str, before: State) -> bool {
        self.after_change();
        // Which object is chosen is nothing to undo by itself.
        let is_same = before.map == self.now.map && before.chosen == self.now.chosen;
        if !is_same {
            self.history.remember(name, before);
        }
        !is_same
    }

    /// Does something to the map that can be undone. Says whether it made a difference.
    pub fn edit(&mut self, name: &'static str, edit: impl FnOnce(&mut Map)) -> bool {
        self.settle();
        let before = self.now.clone();
        edit(&mut self.now.map);
        self.remember(name, before)
    }

    /// Changes a value while it is pulled, which is undone all at once.
    pub fn slide(&mut self, name: &'static str, edit: impl FnOnce(&mut Map)) {
        self.settle();
        let before = self.now.clone();
        edit(&mut self.now.map);
        self.after_change();
        if before.map != self.now.map {
            self.history.slide(name, before);
        }
    }

    /// The same for the object that is chosen.
    pub fn slide_object(&mut self, name: &'static str, edit: impl FnOnce(&mut MapObject)) {
        let (layer, Some(object)) = (self.now.layer, self.now.object) else { return };
        self.slide(name, |map| {
            let objects = map.layers.get_mut(layer).and_then(MapLayer::objects_mut);
            if let Some(it) = objects.and_then(|it| it.get_mut(object)) {
                edit(it);
            }
        });
    }

    /// The same for the layer that is worked on.
    pub fn slide_layer(&mut self, name: &'static str, edit: impl FnOnce(&mut MapLayer)) {
        let layer = self.now.layer;
        self.slide(name, |map| {
            if let Some(layer) = map.layers.get_mut(layer) {
                edit(layer);
            }
        });
    }

    /// Does something to the object that is chosen.
    pub fn edit_object(&mut self, name: &'static str, edit: impl FnOnce(&mut MapObject)) {
        let (layer, Some(object)) = (self.now.layer, self.now.object) else { return };
        self.edit(name, |map| {
            let objects = map.layers.get_mut(layer).and_then(MapLayer::objects_mut);
            if let Some(it) = objects.and_then(|it| it.get_mut(object)) {
                edit(it);
            }
        });
    }

    /// Ends what isn't done yet, as it is.
    pub fn settle(&mut self) {
        if let Some((before, busy)) = self.busy.take() {
            self.remember(name_of(&busy), before);
        }
    }

    /// Ends what isn't done yet, as if it had never begun.
    pub fn cancel(&mut self) {
        if let Some((before, _)) = self.busy.take() {
            self.now = before;
            self.after_change();
        }
    }

    // Layers.

    /// Puts a layer above the one that is worked on, and goes to it.
    pub fn add_layer(&mut self, layer: MapLayer) {
        self.put_layer("New Layer", layer);
    }

    /// Puts another one like the layer that is worked on above it.
    pub fn copy_layer(&mut self) {
        if let Some(mut layer) = self.at_layer().cloned() {
            layer.name = self.map().free_name(&format!("{} copy", layer.name));
            self.put_layer("Duplicate Layer", layer);
        }
    }

    fn put_layer(&mut self, step: &'static str, layer: MapLayer) {
        let at = (self.now.layer + 1).min(self.now.map.layers.len());
        self.edit(step, |map| {
            let name = map.free_name(&layer.name);
            map.layers.insert(at, MapLayer { name, ..layer });
        });
        self.go_to_layer(at);
    }

    /// Takes away the layer that is worked on.
    pub fn delete_layer(&mut self) {
        let at = self.now.layer;
        if at < self.now.map.layers.len() {
            self.edit("Delete Layer", |map| drop(map.layers.remove(at)));
        }
    }

    /// Puts a layer at the place of another, and goes to it.
    pub fn move_layer(&mut self, from: usize, to: usize) {
        let count = self.now.map.layers.len();
        if from != to && from < count && to < count {
            self.edit("Move Layer", |map| {
                let layer = map.layers.remove(from);
                map.layers.insert(to, layer);
            });
            self.go_to_layer(to);
        }
    }

    /// Does something to a layer that can be undone.
    pub fn edit_layer(&mut self, name: &'static str, at: usize, edit: impl FnOnce(&mut MapLayer)) {
        self.edit(name, |map| {
            if let Some(layer) = map.layers.get_mut(at) {
                edit(layer);
            }
        });
    }

    // What is chosen.

    /// Chooses places, or none.
    pub fn choose(&mut self, mask: Option<Mask>) {
        let step = if mask.is_some() { "Selection" } else { "Deselect" };
        self.choose_as(step, mask);
    }

    fn choose_as(&mut self, step: &'static str, mask: Option<Mask>) {
        self.settle();
        let before = self.now.clone();
        self.now.chosen = mask.filter(|it| !it.is_empty());
        self.remember(step, before);
    }

    /// Chooses the whole map.
    pub fn choose_all(&mut self) {
        self.choose_as("Select All", Some(Mask::all(self.now.map.area())));
    }

    /// Chooses the places that aren't.
    pub fn invert(&mut self) {
        let whole = self.now.map.area();
        let mask = self.now.chosen.as_ref().map_or(Mask::all(whole), |it| it.inverted(whole));
        self.choose_as("Invert Selection", Some(mask));
    }

    /// The tiles that are chosen, to put them down somewhere else.
    pub fn copy(&self) -> Option<Stamp> {
        let (mask, layer) = (self.now.chosen.as_ref()?, self.at_layer()?);
        let area = mask.area();
        let cell = |at| if mask.has(at) { layer.cell(at) } else { Cell::EMPTY };
        let stamp = Stamp { w: area.w, h: area.h, cells: area.pixels().map(cell).collect() };
        (!stamp.is_empty()).then_some(stamp)
    }

    /// Takes away what is chosen: an object, or the tiles.
    pub fn delete(&mut self, tools: &MapTools, sheets: &Sheets) {
        self.take_away(["Delete", "Delete Object"], tools, sheets);
    }

    /// The same, for what was copied before.
    pub fn cut(&mut self, tools: &MapTools, sheets: &Sheets) {
        self.take_away(["Cut", "Cut Object"], tools, sheets);
    }

    fn take_away(&mut self, steps: [&'static str; 2], tools: &MapTools, sheets: &Sheets) {
        let layer = self.now.layer;
        if let Some(object) = self.now.object {
            self.edit(steps[1], |map| {
                if let Some(objects) = map.layers[layer].objects_mut() {
                    objects.remove(object);
                }
            });
            return self.choose_object(None);
        }
        let Some(mask) = self.now.chosen.clone().filter(|_| self.why_not().is_none()) else {
            return;
        };
        self.settle();
        let before = self.now.clone();
        self.cover(tools, sheets, mask.area().pixels().map(|at| (at, Cell::EMPTY)).collect());
        self.remember(steps[0], before);
    }

    // The pointer.

    /// Which place on the map something is at.
    pub fn place(&self, at: [f32; 2]) -> [i32; 2] {
        [0, 1].map(|side| (at[side] / self.now.map.tile[side] as f32).floor() as i32)
    }

    /// Why nothing can be put on the layer that is worked on, if it can't.
    pub fn why_not(&self) -> Option<String> {
        let Some(layer) = self.at_layer() else {
            return Some("the map has no layers".to_owned());
        };
        if layer.is_locked {
            return Some(format!("`{}` is locked", layer.name));
        }
        (!layer.is_visible).then(|| format!("`{}` is hidden", layer.name))
    }

    /// Which part of the object that is chosen is at a place: its sides, both 0 for its middle.
    pub fn grip_at(&self, press: Press) -> Option<[i32; 2]> {
        let object = self.at_object()?;
        // The corners of a polygon are pulled one by one.
        if object.is_point() || !object.corners.is_empty() {
            return None;
        }
        let near = |side: usize| {
            let (from, to) = (object.at[side], object.at[side] + object.size[side]);
            let far = |it: i32| (press.at[side] - it as f32).abs();
            let is_in = press.at[side] > from as f32 - press.reach
                && press.at[side] < to as f32 + press.reach;
            if !is_in {
                return None;
            }
            let (one, other) = (far(from), far(to));
            Some(if one.min(other) > press.reach {
                0
            } else if one < other {
                -1
            } else {
                1
            })
        };
        Some([near(0)?, near(1)?])
    }

    /// The corner of the polygon that is chosen at a place, or the line there on which another can
    /// be made, by the corner before it.
    pub fn corner_at(&self, press: Press) -> Option<Result<usize, usize>> {
        let object = self.at_object().filter(|it| !it.corners.is_empty())?;
        let corners = object.outline();
        let far = |it: [f32; 2]| (it[0] - press.at[0]).hypot(it[1] - press.at[1]);
        let near = |all: Vec<[f32; 2]>| {
            let all = all.into_iter().map(far).enumerate().filter(|it| it.1 <= press.reach * 1.5);
            all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|it| it.0)
        };
        let places = corners.iter().map(|it| it.map(|it| it as f32)).collect();
        let next = corners.iter().cycle().skip(1);
        let middle = |(a, b): (&[i32; 2], &[i32; 2])| [0, 1].map(|at| (a[at] + b[at]) as f32 / 2.0);
        let middles = || corners.iter().zip(next).map(middle).collect();
        let has_room = corners.len() < MOST_POINTS;
        near(places).map(Ok).or_else(|| near(middles()).filter(|_| has_room).map(Err))
    }

    /// The part of the map that the sprite of an object covers: it stands on its point, or in the
    /// middle of the lower side of its box. `None` if its kind has no sprite, or if it is a polygon.
    pub fn looks(&self, it: &MapObject) -> Option<Area> {
        let size = self.sprites.get(&it.kind).filter(|_| it.corners.is_empty())?;
        Some(standing(*size, [it.at[0] + it.size[0] / 2, it.at[1] + it.size[1]]))
    }

    /// Where an object would be made by a click.
    pub fn stand(&self, at: [f32; 2]) -> [i32; 2] {
        self.near(at, Press::default(), 2)
    }

    /// The object that is at a place. The last is on top.
    pub fn object_at(&self, press: Press) -> Option<usize> {
        let [x, y] = press.at;
        self.at_layer()?.objects().iter().rposition(|it| {
            if !it.corners.is_empty() {
                return it.has(press.at);
            }
            if it.is_point() && self.looks(it).is_some_and(|it| it.has([x as i32, y as i32])) {
                return true;
            }
            let area = it.area();
            let reach = if it.is_point() { press.reach.max(4.0) } else { 0.0 };
            x >= area.x as f32 - reach
                && x <= area.right() as f32 + reach
                && y >= area.y as f32 - reach
                && y <= area.bottom() as f32 + reach
        })
    }

    /// The button goes down. Answers why nothing can be done, if that is so.
    pub fn press(
        &mut self,
        tools: &mut MapTools,
        sheets: &Sheets,
        press: Press,
    ) -> Result<(), String> {
        self.settle();
        let at = self.place(press.at);
        let has_tiles = self.at_layer().is_some_and(MapLayer::has_tiles);
        let tool = tools.tool;
        let busy = match tool {
            MapTool::Pick => Busy::Picks { from: at },
            MapTool::Object | MapTool::Select if !has_tiles => {
                self.why_not().map_or(Ok(()), Err)?;
                return self.press_object(tools, press);
            }
            MapTool::Object => return Err("objects need an object layer".to_owned()),
            MapTool::Select => {
                let is_inside = self.now.chosen.as_ref().is_some_and(|it| it.has(at));
                if is_inside && tools.join == Join::Replace && !press.shift && !press.is_other {
                    self.why_not().map_or(Ok(()), Err)?;
                    Busy::Moves { from: at, is_copy: press.alt }
                } else {
                    let join = match () {
                        () if press.shift => Join::Add,
                        () if press.alt || press.is_other => Join::Take,
                        () => tools.join,
                    };
                    Busy::Chooses { from: at, join }
                }
            }
            MapTool::Hand | MapTool::Zoom => return Ok(()),
            _ if !has_tiles => {
                let why = "this is an object layer. Tiles need a tile layer";
                return Err(self.at_layer().map_or("the map has no layers", |_| why).to_owned());
            }
            _ => {
                self.why_not().map_or(Ok(()), Err)?;
                let is_away = tool == MapTool::Eraser || press.is_other;
                match tool {
                    MapTool::Rectangle | MapTool::Line => Busy::Spans { from: at, is_away },
                    _ => {
                        // Shift goes on from where something was put last.
                        let last = self.last.filter(|_| press.shift).unwrap_or(at);
                        Busy::Draws { from: at, last, is_away }
                    }
                }
            }
        };
        self.busy = Some((self.now.clone(), busy));
        if tool == MapTool::Fill {
            self.fill(tools, sheets, at, press.is_other);
        } else {
            self.drag(tools, sheets, press);
        }
        Ok(())
    }

    /// The pointer moves while the button is down.
    pub fn drag(&mut self, tools: &mut MapTools, sheets: &Sheets, press: Press) {
        let at = self.place(press.at);
        let Some((before, busy)) = self.busy.take() else { return };
        let busy = match busy {
            Busy::Draws { .. } if tools.tool == MapTool::Fill => busy,
            Busy::Draws { from, last, is_away } => {
                let mut all = Vec::new();
                for step in draw::line(last, at) {
                    let foot = foot_of(tools, step, is_away);
                    all.extend(
                        foot.pixels()
                            .map(|it| (it, self.cell_for(tools, sheets, from, it, is_away))),
                    );
                }
                self.cover(tools, sheets, all);
                self.last = Some(at);
                Busy::Draws { from, last: at, is_away }
            }
            Busy::Spans { from, is_away } => {
                self.now = before.clone();
                let mut to = at;
                let places: Vec<[i32; 2]> = if tools.tool == MapTool::Line {
                    if press.shift {
                        to = draw::even(from, at);
                    }
                    let foot = |it| foot_of(tools, it, is_away).pixels();
                    draw::line(from, to).into_iter().flat_map(foot).collect()
                } else {
                    if press.shift {
                        let far = (at[0] - from[0]).abs().max((at[1] - from[1]).abs());
                        let side = |side: usize| {
                            from[side] + if at[side] < from[side] { -far } else { far }
                        };
                        to = [side(0), side(1)];
                    }
                    Area::between(from, to).pixels().collect()
                };
                let start = if tools.tool == MapTool::Line {
                    from
                } else {
                    [from[0].min(to[0]), from[1].min(to[1])]
                };
                let cell = |it: [i32; 2]| (it, self.cell_for(tools, sheets, start, it, is_away));
                let all = places.into_iter().map(cell).collect();
                self.cover(tools, sheets, all);
                self.last = Some(to);
                Busy::Spans { from, is_away }
            }
            Busy::Picks { from } => {
                self.pick(tools, from, at);
                Busy::Picks { from }
            }
            Busy::Chooses { from, join } => {
                let area = Area::between(from, at).and(self.now.map.area());
                let mask = Mask::all(area);
                let old = before.chosen.as_ref();
                self.now.chosen = match old {
                    Some(old) => Some(old.joined(&mask, join)),
                    None if matches!(join, Join::Replace | Join::Add) => Some(mask),
                    None => None,
                };
                self.now.chosen = self.now.chosen.take().filter(|it| !it.is_empty());
                Busy::Chooses { from, join }
            }
            Busy::Moves { from, is_copy } => {
                self.now = before.clone();
                self.move_chosen(tools, sheets, [at[0] - from[0], at[1] - from[1]], is_copy);
                Busy::Moves { from, is_copy }
            }
            Busy::Pulls { from, sides } => {
                self.now = before.clone();
                self.pull(from, sides, press);
                Busy::Pulls { from, sides }
            }
            Busy::Bends { corner, from, was } => {
                let by = [press.at[0] - from[0], press.at[1] - from[1]];
                if by != [0.0, 0.0] {
                    let to = [0, 1].map(|side| was[side] as f32 + by[side]);
                    let to = self.near(to, press, 2);
                    self.bend(|corners| corners[corner] = to);
                }
                Busy::Bends { corner, from, was }
            }
            Busy::Makes { from } => {
                self.now = before.clone();
                self.make(from, press, &tools.kind);
                Busy::Makes { from }
            }
        };
        self.busy = Some((before, busy));
        self.revision += 1;
    }

    /// The button is lifted.
    pub fn release(&mut self, tools: &mut MapTools) {
        if let Some((before, Busy::Chooses { from, join: Join::Replace })) = &self.busy {
            // A press without moving lets go of what was chosen, or chooses a single place.
            let is_one = self.now.chosen.as_ref().is_some_and(|it| it.count() == 1);
            if is_one && before.chosen.as_ref().is_some_and(|it| !it.has(*from)) {
                self.now.chosen = None;
            }
        }
        if matches!(self.busy, Some((_, Busy::Picks { .. }))) {
            tools.tool = MapTool::Stamp;
        }
        self.settle();
    }

    /// What is seen at the pointer before anything is pressed: the places that would change.
    pub fn preview(
        &self,
        tools: &MapTools,
        sheets: &Sheets,
        at: [f32; 2],
    ) -> (Area, Vec<([i32; 2], Cell)>) {
        let at = self.place(at);
        let is_away = tools.tool == MapTool::Eraser;
        let foot = match tools.tool {
            MapTool::Stamp | MapTool::Line | MapTool::Eraser => foot_of(tools, at, is_away),
            _ => Area::new(at[0], at[1], 1, 1),
        };
        if !matches!(tools.tool, MapTool::Stamp | MapTool::Line) || self.is_busy() {
            return (foot, Vec::new());
        }
        // Which tiles a terrain gets is only known once it is there. Until then one stands for it.
        let of = tools.terrain.and_then(|it| self.set(sheets)?.terrains.get(it));
        let face = of.and_then(|it| it.face().filter(|_| !it.tiles.is_empty())).map(Cell::new);
        let cell = |it| face.unwrap_or_else(|| self.cell_for(tools, sheets, at, it, false));
        let cells = foot.pixels().map(|it| (it, cell(it)));
        (foot, cells.filter(|it| !it.1.is_empty()).collect())
    }

    // What the tools do.

    /// What the brush puts at a place, when it began at another.
    fn cell_for(
        &self,
        tools: &MapTools,
        sheets: &Sheets,
        from: [i32; 2],
        at: [i32; 2],
        is_away: bool,
    ) -> Cell {
        if is_away {
            return Cell::EMPTY;
        }
        if let Some(terrain) = tools.terrain {
            let set = self.set(sheets).and_then(|it| it.terrains.get(terrain));
            // Any of its tiles will do, as each place gets the one that fits.
            return set
                .and_then(|it| it.tiles.keys().next())
                .map_or(Cell::EMPTY, |it| Cell::new(*it));
        }
        if tools.is_random {
            let some: Vec<Cell> =
                tools.stamp.cells.iter().copied().filter(|it| !it.is_empty()).collect();
            return some.get(chance(at) as usize % some.len().max(1)).copied().unwrap_or_default();
        }
        tools.stamp.at([at[0] - from[0], at[1] - from[1]])
    }

    fn set<'a>(&self, sheets: &'a Sheets) -> Option<&'a TileSet> {
        sheets.get(self.at_layer()?.tiles()?)?.as_ref().ok().map(|it| &it.set)
    }

    /// Puts something at places that may be changed. A brush leaves what is under its empty
    /// places as it is, which is never asked here for anything but taking away.
    fn cover(&mut self, tools: &MapTools, sheets: &Sheets, all: Vec<([i32; 2], Cell)>) {
        let whole = self.now.map.area();
        let is_away = all.iter().all(|it| it.1.is_empty());
        let mask = self.now.chosen.clone();
        let set = self.set(sheets).cloned();
        let Some(layer) = self.now.map.layers.get_mut(self.now.layer) else { return };
        let mut changed = Area::default();
        for (at, cell) in all {
            let is_free = whole.has(at) && mask.as_ref().is_none_or(|it| it.has(at));
            if !is_free || cell.is_empty() && !is_away {
                continue;
            }
            let was = layer.cell(at).tile();
            // A terrain on itself stays as it is, or every look that was chosen would be lost.
            let of = |tile: Option<u32>| set.as_ref()?.terrain_of(tile?).map(|it| it.0);
            if tools.terrain.is_some() && !is_away && of(was) == tools.terrain {
                continue;
            }
            if layer.set(at, cell) {
                changed = changed.with(Area::new(at[0], at[1], 1, 1));
            }
        }
        if let Some(set) = set
            && !changed.is_empty()
            && (tools.is_fitting || tools.terrain.is_some())
            && !set.terrains.is_empty()
        {
            fit(layer, &set, changed.grown(1), whole);
        }
    }

    fn fill(&mut self, tools: &MapTools, sheets: &Sheets, at: [i32; 2], is_away: bool) {
        let whole = self.now.map.area();
        let Some(layer) = self.at_layer().filter(|_| whole.has(at)) else { return };
        let set = self.set(sheets);
        // All the tiles of a terrain are the same to somebody who fills it.
        let kind = |at: [i32; 2]| {
            let cell = layer.cell(at);
            let terrain = cell.tile().and_then(|it| set?.terrain_of(it)).map(|it| it.0);
            terrain.map_or(Ok(cell), Err)
        };
        let wanted = kind(at);
        let is_free = |at: [i32; 2]| {
            whole.has(at)
                && self.now.chosen.as_ref().is_none_or(|it| it.has(at))
                && kind(at) == wanted
        };
        let mut all = Vec::new();
        if tools.is_everywhere {
            all.extend(whole.pixels().filter(|it| is_free(*it)));
        } else {
            let mut seen = vec![false; (whole.w * whole.h) as usize];
            let mut next = vec![at];
            while let Some([x, y]) = next.pop() {
                let is_new = is_free([x, y])
                    && !std::mem::replace(&mut seen[(y * whole.w + x) as usize], true);
                if is_new {
                    all.push([x, y]);
                    next.extend([[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]]);
                }
            }
        }
        let cell = |it: [i32; 2]| (it, self.cell_for(tools, sheets, at, it, is_away));
        let all = all.into_iter().map(cell).collect();
        self.cover(tools, sheets, all);
    }

    /// Takes tiles from the map. A single one is that which is seen there, on whichever layer.
    fn pick(&mut self, tools: &mut MapTools, from: [i32; 2], to: [i32; 2]) {
        let area = Area::between(from, to).and(self.now.map.area());
        if area.is_empty() {
            return;
        }
        if from == to {
            let is_here = |it: &MapLayer| it.is_visible && !it.cell(at_of(area)).is_empty();
            if let Some(layer) = self.now.map.layers.iter().rposition(is_here) {
                self.now.layer = layer;
            }
        }
        let Some(layer) = self.at_layer() else { return };
        let cells = area.pixels().map(|at| layer.cell(at)).collect();
        let stamp = Stamp { w: area.w, h: area.h, cells };
        if !stamp.is_empty() {
            (tools.stamp, tools.terrain) = (stamp, None);
        }
    }

    fn move_chosen(&mut self, tools: &MapTools, sheets: &Sheets, by: [i32; 2], is_copy: bool) {
        let Some(mask) = self.now.chosen.take() else { return };
        let whole = self.now.map.area();
        let Some(layer) = self.now.map.layers.get(self.now.layer).cloned() else { return };
        let places: Vec<[i32; 2]> = mask.area().pixels().filter(|it| mask.has(*it)).collect();
        // Tiles that are moved keep how they look.
        let tools = MapTools { is_fitting: false, terrain: None, ..tools.clone() };
        if !is_copy {
            self.cover(&tools, sheets, places.iter().map(|at| (*at, Cell::EMPTY)).collect());
        }
        let to = |at: [i32; 2]| [at[0] + by[0], at[1] + by[1]];
        let moved: Vec<_> = places.iter().map(|at| (to(*at), layer.cell(*at))).collect();
        if moved.iter().any(|it| !it.1.is_empty()) {
            self.cover(&tools, sheets, moved);
        }
        let mask = mask.moved(by).joined(&Mask::all(whole), Join::Both);
        self.now.chosen = Some(mask).filter(|it| !it.is_empty());
    }

    // Objects.

    fn press_object(&mut self, tools: &MapTools, press: Press) -> Result<(), String> {
        let before = self.now.clone();
        let busy = if let Some(found) = self.corner_at(press) {
            if press.is_other {
                if let Ok(corner) = found {
                    self.remove_corner(corner);
                }
                return Ok(());
            }
            let mut was = self.near(press.at, press, 2);
            let corner = found.unwrap_or_else(|after| {
                self.bend(|corners| corners.insert(after + 1, was));
                after + 1
            });
            self.bend(|corners| was = corners[corner]);
            self.revision += 1;
            self.busy = Some((before, Busy::Bends { corner, from: press.at, was }));
            return Ok(());
        } else if let Some(sides) = self.grip_at(press).filter(|it| *it != [0, 0]) {
            Busy::Pulls { from: press.at, sides }
        } else if let Some(object) = self.object_at(press) {
            self.now.object = Some(object);
            if press.alt {
                self.copy_object(object);
            }
            Busy::Pulls { from: press.at, sides: [0, 0] }
        } else if tools.tool == MapTool::Object {
            let mut before = self.now.clone();
            before.object = None;
            self.busy = Some((before, Busy::Makes { from: press.at }));
            let (mut tools, sheets) = (tools.clone(), Sheets::new());
            self.drag(&mut tools, &sheets, press);
            return Ok(());
        } else {
            self.choose_object(None);
            return Ok(());
        };
        // What it is pulled from has the object chosen already.
        let was = State { object: self.now.object, ..self.now.clone() };
        self.revision += 1;
        if press.alt && was.map != before.map {
            self.history.remember("Duplicate Object", before);
        }
        self.busy = Some((was, busy));
        Ok(())
    }

    fn bend(&mut self, change: impl FnOnce(&mut Vec<[i32; 2]>)) {
        let (layer, Some(object)) = (self.now.layer, self.now.object) else { return };
        let objects = self.now.map.layers.get_mut(layer).and_then(MapLayer::objects_mut);
        if let Some(it) = objects.and_then(|it| it.get_mut(object)) {
            let mut corners = it.outline();
            change(&mut corners);
            it.set_outline(&corners);
        }
    }

    /// Takes a corner of the polygon that is chosen away. A triangle keeps its three.
    fn remove_corner(&mut self, corner: usize) {
        let before = self.now.clone();
        self.bend(|corners| {
            if corners.len() > 3 {
                corners.remove(corner);
            }
        });
        self.remember("Delete Corner", before);
    }

    /// Gives the object that is chosen another name. What leads to it still does.
    pub fn rename_object(&mut self, name: &str) {
        let (layer, Some(object)) = (self.now.layer, self.now.object) else { return };
        self.edit("Rename Object", |map| map.rename_object(layer, object, name));
    }

    // Brushes.

    /// Keeps tiles of the layer's sheet with the map. Says whether they weren't kept before.
    pub fn keep_brush(&mut self, stamp: &Stamp) -> bool {
        let Some(tiles) = self.at_layer().and_then(MapLayer::tiles) else { return false };
        let brush = Brush { tiles: tiles.to_owned(), stamp: stamp.clone() };
        if stamp.is_empty() || self.now.map.brushes.contains(&brush) {
            return false;
        }
        self.edit("Save Brush", |map| map.brushes.push(brush))
    }

    /// Forgets a brush.
    pub fn delete_brush(&mut self, at: usize) {
        self.edit("Delete Brush", |map| {
            if at < map.brushes.len() {
                map.brushes.remove(at);
            }
        });
    }

    fn copy_object(&mut self, object: usize) {
        let layer = self.now.layer;
        if let Some(objects) = self.now.map.layers[layer].objects_mut() {
            let copy = objects[object].clone();
            objects.push(copy);
            self.now.object = Some(objects.len() - 1);
        }
    }

    /// Puts a copy of the object that is chosen beside it.
    pub fn duplicate_object(&mut self) {
        let Some(object) = self.now.object else { return };
        self.settle();
        let (before, tile) = (self.now.clone(), self.now.map.tile);
        self.copy_object(object);
        let layer = self.now.layer;
        if let Some(it) = self.now.map.layers[layer].objects_mut().and_then(|it| it.last_mut()) {
            it.at = [it.at[0] + tile[0], it.at[1] + tile[1]];
        }
        self.remember("Duplicate Object", before);
    }

    /// Moves what is chosen a little: an object by pixels, or by whole tiles, as tiles are.
    pub fn nudge(&mut self, tools: &MapTools, sheets: &Sheets, by: [i32; 2], is_far: bool) {
        self.settle();
        let tile = self.now.map.tile;
        if self.now.object.is_some() {
            let by = [0, 1].map(|side| by[side] * if is_far { tile[side] } else { 1 });
            return self.edit_object("Move Object", |it| {
                it.at = [it.at[0] + by[0], it.at[1] + by[1]];
            });
        }
        if self.why_not().is_none() && self.now.chosen.is_some() {
            let before = self.now.clone();
            self.move_chosen(tools, sheets, by, false);
            self.revision += 1;
            self.remember("Move", before);
        }
    }

    /// The nearest place that things stand at. Alt puts them anywhere.
    fn near(&self, at: [f32; 2], press: Press, parts: i32) -> [i32; 2] {
        [0, 1].map(|side| {
            let step = if press.alt { 1 } else { (self.now.map.tile[side] / parts).max(1) };
            (at[side] / step as f32).round() as i32 * step
        })
    }

    fn pull(&mut self, from: [f32; 2], sides: [i32; 2], press: Press) {
        let Some(was) = self.at_object().cloned() else { return };
        let by = [press.at[0] - from[0], press.at[1] - from[1]];
        if by == [0.0, 0.0] {
            return;
        }
        let far = |at: [i32; 2]| [at[0] as f32 + by[0], at[1] as f32 + by[1]];
        let mut to = was.clone();
        if sides == [0, 0] {
            to.at = self.near(far(was.at), press, 2);
        } else {
            let end = [was.at[0] + was.size[0], was.at[1] + was.size[1]];
            let (one, other) = (self.near(far(was.at), press, 2), self.near(far(end), press, 2));
            for side in 0..2 {
                match sides[side] {
                    -1 => {
                        to.at[side] = one[side].min(end[side] - 1);
                        to.size[side] = end[side] - to.at[side];
                    }
                    1 => to.size[side] = (other[side] - was.at[side]).max(1),
                    _ => {}
                }
            }
        }
        let layer = self.now.layer;
        if let Some(objects) = self.now.map.layers[layer].objects_mut()
            && let Some(it) = self.now.object.and_then(|it| objects.get_mut(it))
        {
            *it = to;
        }
    }

    /// Makes an object: a box between two places, or a point where it was only pressed.
    fn make(&mut self, from: [f32; 2], press: Press, kind: &str) {
        let tile = self.now.map.tile;
        let is_far = [0, 1].map(|it| (press.at[it] - from[it]).abs() > tile[it] as f32 / 4.0);
        let mut object = MapObject { kind: kind.to_owned(), ..MapObject::default() };
        if is_far[0] || is_far[1] {
            // A box covers the places it goes over.
            let step = if press.alt { [1, 1] } else { tile };
            let span = |side: usize| {
                let (from, to, step) = (from[side], press.at[side], step[side] as f32);
                let start = (from.min(to) / step).floor() * step;
                (start as i32, ((from.max(to) / step).ceil() * step - start).max(1.0) as i32)
            };
            let [(x, w), (y, h)] = [span(0), span(1)];
            (object.at, object.size) = ([x, y], [w, h]);
        } else {
            object.at = self.near(from, press, 2);
        }
        let layer = self.now.layer;
        let Some(objects) = self.now.map.layers[layer].objects_mut() else { return };
        let is_free = |name: &String| objects.iter().all(|it| it.name != *name);
        let of = if kind.is_empty() { "object" } else { kind };
        let names = (1..).map(|at| format!("{of} {at}"));
        object.name = names.into_iter().find(is_free).unwrap_or_default();
        objects.push(object);
        self.now.object = Some(objects.len() - 1);
    }
}

/// What a sprite covers that stands at a place, with the middle of its lower side.
pub fn standing([w, h]: [i32; 2], [x, y]: [i32; 2]) -> Area {
    Area::new(x - w / 2, y - h, w, h)
}

fn at_of(area: Area) -> [i32; 2] {
    [area.x, area.y]
}

/// The places that the brush covers when the pointer is at one.
fn foot_of(tools: &MapTools, [x, y]: [i32; 2], is_away: bool) -> Area {
    let is_stamp = tools.tool != MapTool::Eraser && tools.terrain.is_none();
    if is_stamp && !tools.is_random && !is_away {
        return Area::new(x, y, tools.stamp.w, tools.stamp.h);
    }
    let size = tools.size.max(1);
    Area::new(x - (size - 1) / 2, y - (size - 1) / 2, size, size)
}

fn name_of(busy: &Busy) -> &'static str {
    match busy {
        Busy::Draws { is_away: true, .. } | Busy::Spans { is_away: true, .. } => "Erase",
        Busy::Draws { .. } | Busy::Spans { .. } => "Draw",
        Busy::Picks { .. } => "Pick",
        Busy::Chooses { .. } => "Selection",
        Busy::Moves { .. } => "Move",
        Busy::Pulls { sides: [0, 0], .. } => "Move Object",
        Busy::Pulls { .. } => "Resize Object",
        Busy::Bends { .. } => "Move Corner",
        Busy::Makes { .. } => "New Object",
    }
}

impl Map {
    /// The paths of the sheets it uses, each once.
    pub fn sheets(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.layers.iter().filter_map(MapLayer::tiles).collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|it| !it.is_empty());
        all
    }

    /// The paths of the sheets that it uses or has a brush of, each once.
    pub fn named_sheets(&self) -> Vec<&str> {
        let mut all = self.sheets();
        all.extend(self.brushes.iter().map(|it| &*it.tiles).filter(|it| !it.is_empty()));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Has everything that names a sheet name another one.
    pub fn rename_sheet(&mut self, from: &str, to: &str) {
        let layers = self.layers.iter_mut().filter_map(|it| match &mut it.content {
            Content::Tiles { tiles, .. } => Some(tiles),
            Content::Objects(_) => None,
        });
        let brushes = self.brushes.iter_mut().map(|it| &mut it.tiles);
        layers.chain(brushes).filter(|it| *it == from).for_each(|it| *it = to.to_owned());
    }

    /// How many tiles there are on a layer.
    pub fn count(layer: &MapLayer) -> usize {
        match &layer.content {
            Content::Tiles { rows, .. } => {
                rows.iter().map(|row| row.iter().filter(|it| !it.is_empty()).count()).sum()
            }
            Content::Objects(objects) => objects.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::draw::Sheet;
    use super::super::paint::often;
    use super::super::tiles::Terrain;
    use super::*;
    use crate::sprite::Image;

    /// A sheet of 10 by 10 tiles, with a terrain in the block at its top left.
    fn sheets() -> Sheets {
        let mut set = TileSet::new("a.png", [8, 8]);
        set.terrains.push(Terrain::new("path", [0; 4]));
        often::lines(&mut set, [0, 0], [10, 10]);
        let sheet = Sheet { set, picture: Image::new(80, 80) };
        [("a.tiles".to_owned(), Ok(sheet))].into_iter().collect()
    }

    struct Table {
        document: MapDocument,
        tools: MapTools,
        sheets: Sheets,
    }

    impl Table {
        fn new(w: i32, h: i32) -> Table {
            let mut map = Map::new([w, h], [8, 8]);
            map.layers.push(map.tile_layer("ground", "a.tiles"));
            map.layers.push(Map::object_layer("things"));
            let stamp = Stamp::one(Cell::new(50));
            let tools = MapTools { stamp, ..MapTools::default() };
            Table { document: MapDocument::new(map), tools, sheets: sheets() }
        }

        fn stroke_with(
            &mut self,
            tool: MapTool,
            at: &[[f32; 2]],
            press: Press,
        ) -> Result<(), String> {
            self.tools.tool = tool;
            let mut at = at.iter().map(|at| Press { at: *at, reach: 1.0, ..press });
            let first = at.next().unwrap();
            self.document.press(&mut self.tools, &self.sheets, first)?;
            at.for_each(|it| self.document.drag(&mut self.tools, &self.sheets, it));
            self.document.release(&mut self.tools);
            Ok(())
        }

        /// Goes from tile to tile.
        fn stroke(&mut self, tool: MapTool, at: &[[i32; 2]]) {
            let at: Vec<_> = at.iter().map(|it| it.map(|it| it as f32 * 8.0 + 4.0)).collect();
            self.stroke_with(tool, &at, Press::default()).unwrap();
        }

        /// The tiles as they lie there.
        fn seen(&self) -> Vec<String> {
            let (map, layer) = (self.document.map(), &self.document.map().layers[0]);
            let cell = |at| layer.cell(at).tile().map_or(".".to_owned(), |it| it.to_string());
            let row = |y| (0..map.size[0]).map(|x| cell([x, y])).collect::<Vec<_>>().join(" ");
            (0..map.size[1]).map(row).collect()
        }
    }

    fn block(w: i32, h: i32, first: u32) -> Stamp {
        Stamp { w, h, cells: (0..(w * h) as u32).map(|it| Cell::new(first + it)).collect() }
    }

    #[test]
    fn a_stamp_goes_on_with_its_pattern() {
        let mut table = Table::new(5, 2);
        table.tools.stamp = block(2, 1, 60);
        table.stroke(MapTool::Stamp, &[[0, 0], [3, 0]]);
        assert_eq!(table.seen()[0], "60 61 60 61 60");
        assert_eq!(table.document.can_undo(), Some("Draw"));
        table.document.go(true);
        assert_eq!(table.seen()[0], ". . . . .");
        table.document.go(false);
        assert_eq!(table.seen()[0], "60 61 60 61 60");
    }

    #[test]
    fn what_is_chosen_goes_a_little_further() {
        let mut table = Table::new(4, 1);
        table.stroke(MapTool::Stamp, &[[0, 0]]);
        table.stroke(MapTool::Select, &[[0, 0]]);
        for by in [[1, 0], [1, 0]] {
            table.document.nudge(&table.tools, &table.sheets, by, false);
        }
        assert_eq!(table.seen()[0], ". . 50 .");
        table.document.go(true);
        assert_eq!(table.seen()[0], ". 50 . .");
        table.document.go_to_layer(1);
        table.stroke(MapTool::Object, &[[0, 0]]);
        let at = table.document.at_object().map(|it| it.at).unwrap();
        table.document.nudge(&table.tools, &table.sheets, [1, 0], false);
        table.document.nudge(&table.tools, &table.sheets, [0, 1], true);
        assert_eq!(table.document.at_object().map(|it| it.at), Some([at[0] + 1, at[1] + 8]));
    }

    #[test]
    fn empty_places_of_a_stamp_leave_what_is_there() {
        let mut table = Table::new(3, 1);
        table.stroke(MapTool::Rectangle, &[[0, 0], [2, 0]]);
        table.tools.stamp =
            Stamp { w: 3, h: 1, cells: vec![Cell::new(1), Cell::EMPTY, Cell::new(3)] };
        table.tools.is_fitting = false;
        table.stroke(MapTool::Stamp, &[[0, 0]]);
        assert_eq!(table.seen()[0], "1 50 3");
    }

    #[test]
    fn the_other_button_and_the_eraser_take_away() {
        let mut table = Table::new(4, 1);
        table.stroke(MapTool::Rectangle, &[[0, 0], [3, 0]]);
        let other = Press { is_other: true, ..Press::default() };
        table.stroke_with(MapTool::Stamp, &[[4.0, 4.0]], other).unwrap();
        assert_eq!(table.seen()[0], ". 50 50 50");
        table.tools.size = 2;
        table.stroke(MapTool::Eraser, &[[2, 0]]);
        assert_eq!(table.seen()[0], ". 50 . .");
        assert_eq!(table.document.can_undo(), Some("Erase"));
    }

    #[test]
    fn rectangles_and_lines_follow_the_pointer_until_it_is_lifted() {
        let mut table = Table::new(4, 3);
        table.stroke(MapTool::Rectangle, &[[0, 0], [3, 2], [1, 1]]);
        assert_eq!(table.seen(), ["50 50 . .", "50 50 . .", ". . . ."]);
        table.stroke(MapTool::Line, &[[3, 0], [0, 0], [3, 2]]);
        assert_eq!(table.seen(), ["50 50 . 50", "50 50 . 50", ". . . 50"]);
        // Shift goes on from the end of it.
        let shift = Press { shift: true, ..Press::default() };
        table.stroke_with(MapTool::Stamp, &[[4.0, 20.0]], shift).unwrap();
        assert_eq!(table.seen()[2], "50 50 50 50");
    }

    #[test]
    fn filling_stays_inside_or_goes_everywhere() {
        let mut table = Table::new(5, 3);
        table.stroke(MapTool::Line, &[[2, 0], [2, 2]]);
        table.tools.stamp = block(2, 1, 60);
        table.stroke(MapTool::Fill, &[[0, 1]]);
        assert_eq!(table.seen()[0], "60 61 50 . .");
        table.document.go(true);
        table.tools.is_everywhere = true;
        table.stroke(MapTool::Fill, &[[0, 1]]);
        assert_eq!(table.seen()[2], "60 61 50 61 60");
    }

    #[test]
    fn a_terrain_finds_its_edges_while_it_is_drawn_and_taken_away() {
        let mut table = Table::new(5, 5);
        table.tools.terrain = Some(0);
        table.stroke(MapTool::Rectangle, &[[1, 1], [3, 3]]);
        assert_eq!(
            table.seen(),
            [". . . . .", ". 0 1 2 .", ". 10 11 12 .", ". 20 21 22 .", ". . . . ."]
        );
        table.stroke(MapTool::Line, &[[1, 3], [3, 3]]);
        assert_eq!(table.seen()[3], ". 20 21 22 .", "it is there already");
        table.stroke(MapTool::Eraser, &[[1, 3], [3, 3]]);
        assert_eq!(table.seen()[2], ". 20 21 22 .");
        table.document.go(true);
        table.tools.is_fitting = false;
        table.tools.terrain = None;
        table.stroke(MapTool::Eraser, &[[1, 3], [3, 3]]);
        assert_eq!(table.seen()[2], ". 10 11 12 .");
        // Filling takes all of it, whichever tiles it has.
        table.stroke(MapTool::Fill, &[[1, 1]]);
        assert_eq!(table.seen()[1], ". 50 50 50 .");
    }

    #[test]
    fn tiles_are_picked_from_the_map_with_their_layer() {
        let mut table = Table::new(4, 2);
        table.tools.stamp = block(2, 2, 60);
        table.stroke(MapTool::Stamp, &[[1, 0]]);
        let above = table.document.map().tile_layer("ground", "a.tiles");
        table.document.add_layer(above);
        assert_eq!(table.document.at_layer().unwrap().name, "ground 2");
        table.stroke(MapTool::Pick, &[[2, 1]]);
        assert_eq!((table.document.layer(), table.tools.tool), (0, MapTool::Stamp));
        assert_eq!(table.tools.stamp, Stamp::one(Cell::new(63)));
        table.stroke(MapTool::Pick, &[[2, 1], [1, 0]]);
        assert_eq!(table.tools.stamp, block(2, 2, 60));
        assert_eq!(table.document.can_undo(), Some("New Layer"), "picking changes nothing");
    }

    #[test]
    fn what_is_chosen_is_all_that_changes_and_can_be_moved() {
        let mut table = Table::new(5, 2);
        table.stroke(MapTool::Select, &[[0, 0], [1, 1]]);
        table.stroke(MapTool::Rectangle, &[[0, 0], [4, 1]]);
        assert_eq!(table.seen()[0], "50 50 . . .");
        assert_eq!(table.document.copy().unwrap().cells.len(), 4);
        table.stroke(MapTool::Select, &[[1, 0], [2, 0], [4, 0]]);
        assert_eq!(table.seen()[0], ". . . 50 50");
        assert!(table.document.chosen().unwrap().has([4, 1]));
        table.document.go(true);
        let alt = Press { alt: true, ..Press::default() };
        table.stroke_with(MapTool::Select, &[[12.0, 4.0], [28.0, 4.0]], alt).unwrap();
        assert_eq!(table.seen()[0], "50 50 50 50 .");
        table.document.delete(&table.tools, &table.sheets);
        assert_eq!(table.seen()[0], "50 50 . . .");
        // A press beside it lets go of it.
        table.stroke(MapTool::Select, &[[0, 0]]);
        assert_eq!(table.document.chosen(), None);
    }

    #[test]
    fn objects_are_made_moved_and_pulled_larger() {
        let mut table = Table::new(10, 10);
        table.document.go_to_layer(1);
        table
            .stroke_with(MapTool::Object, &[[10.0, 10.0], [20.0, 15.0]], Press::default())
            .unwrap();
        let at = |table: &Table| table.document.at_object().map(|it| (it.at, it.size));
        assert_eq!(at(&table), Some(([8, 8], [16, 8])));
        assert_eq!(table.document.can_undo(), Some("New Object"));
        // By its lower right corner, and then as a whole.
        table
            .stroke_with(MapTool::Object, &[[24.0, 16.0], [41.0, 30.0]], Press::default())
            .unwrap();
        assert_eq!(at(&table), Some(([8, 8], [32, 24])));
        table
            .stroke_with(MapTool::Select, &[[20.0, 20.0], [25.0, 24.0]], Press::default())
            .unwrap();
        assert_eq!(at(&table), Some(([12, 12], [32, 24])));
        assert_eq!(table.document.can_undo(), Some("Move Object"));
        table.document.edit_object("Name", |it| it.name = "door".to_owned());
        // A press makes a point.
        table.stroke_with(MapTool::Object, &[[61.0, 62.0]], Press::default()).unwrap();
        assert_eq!(at(&table), Some(([60, 64], [0, 0])));
        table.stroke_with(MapTool::Select, &[[20.0, 20.0]], Press::default()).unwrap();
        assert_eq!(table.document.at_object().unwrap().name, "door");
        table.document.duplicate_object();
        assert_eq!(at(&table), Some(([20, 20], [32, 24])));
        table.document.delete(&table.tools, &table.sheets);
        assert_eq!(table.document.map().layers[1].objects().len(), 2);
        table.document.go(true);
        assert_eq!(table.document.map().layers[1].objects().len(), 3);
    }

    #[test]
    fn the_corners_of_a_polygon_are_pulled() {
        let mut table = Table::new(6, 6);
        table.document.add_layer(Map::object_layer("things"));
        table.tools.tool = MapTool::Object;
        table.stroke(MapTool::Object, &[[1, 1], [3, 3]]);
        let document = &mut table.document;
        document.edit_object("Shape", |it| it.set_outline(&it.outline()));
        let mut tools = table.tools.clone();
        let sheets = sheets();
        let at = |x: f32, y: f32| Press { at: [x, y], reach: 1.0, alt: true, ..Press::default() };
        let mut pull = |document: &mut MapDocument, from: Press, to: Press| {
            document.press(&mut tools, &sheets, from).unwrap();
            document.drag(&mut tools, &sheets, to);
            document.release(&mut tools);
        };
        let outline = |document: &MapDocument| document.at_object().unwrap().outline();
        let [first, _, last, _] = outline(document)[..] else { panic!() };
        let end = last.map(|it| it as f32);
        pull(document, at(end[0], end[1]), at(end[0] + 3.0, end[1] + 2.0));
        assert_eq!(outline(document)[2], [last[0] + 3, last[1] + 2]);
        // One more is made between two, and the other button takes it away.
        let middle = [(first[0] + last[0]) as f32 / 2.0, first[1] as f32];
        pull(document, at(middle[0], middle[1]), at(middle[0], middle[1] - 1.0));
        assert_eq!(outline(document).len(), 5);
        assert_eq!(outline(document)[1][1], first[1] - 1);
        let press = Press { is_other: true, ..at(middle[0], middle[1] - 1.0) };
        document.press(&mut tools, &sheets, press).unwrap();
        assert_eq!(outline(document).len(), 4);
        [(); 3].iter().for_each(|()| document.go(true));
        assert_eq!(outline(document)[2], last);
    }

    #[test]
    fn a_value_that_is_pulled_is_undone_at_once() {
        let mut table = Table::new(4, 4);
        let document = &mut table.document;
        let opacity = |document: &MapDocument| document.map().layers[0].opacity;
        for to in [200, 150, 100] {
            document.slide_layer("Opacity", |it| it.opacity = to);
        }
        document.set_saved(true);
        document.slide_layer("Opacity", |it| it.opacity = 90);
        assert!(document.is_changed(), "it goes on after it was saved");
        document.slide_layer("Tint", |it| it.tint = [0, 0, 0, 255]);
        document.go(true);
        assert_eq!(opacity(document), 90);
        document.go(true);
        assert_eq!((opacity(document), document.can_undo()), (255, None));
    }

    #[test]
    fn brushes_are_kept_once() {
        let mut table = Table::new(4, 4);
        let stamp = Stamp { w: 2, h: 1, cells: vec![Cell::new(1), Cell::EMPTY] };
        let document = &mut table.document;
        assert!(document.keep_brush(&stamp) && !document.keep_brush(&stamp));
        assert!(!document.keep_brush(&Stamp::one(Cell::EMPTY)));
        assert_eq!(document.map().brushes[0].stamp, stamp);
        assert_eq!(Map::read(&document.map().write()).as_ref(), Ok(document.map()));
        document.delete_brush(0);
        assert!(document.map().brushes.is_empty());
    }

    #[test]
    fn it_says_why_nothing_can_be_done() {
        let mut table = Table::new(4, 4);
        let why = |table: &mut Table, tool| {
            table.stroke_with(tool, &[[1.0, 1.0]], Press::default()).unwrap_err()
        };
        assert_eq!(why(&mut table, MapTool::Object), "objects need an object layer");
        table.document.edit_layer("Lock", 0, |it| it.is_locked = true);
        assert_eq!(why(&mut table, MapTool::Stamp), "`ground` is locked");
        table.document.go_to_layer(1);
        assert_eq!(
            why(&mut table, MapTool::Fill),
            "this is an object layer. Tiles need a tile layer"
        );
        table.document.delete_layer();
        table.document.delete_layer();
        assert_eq!(why(&mut table, MapTool::Stamp), "the map has no layers");
    }

    #[test]
    fn layers_change_places_and_what_is_saved_is_known() {
        let mut table = Table::new(2, 2);
        assert!(!table.document.is_changed());
        table.document.move_layer(0, 1);
        assert_eq!((table.document.layer(), &*table.document.map().layers[0].name), (1, "things"));
        table.document.set_saved(true);
        table.document.go(true);
        assert!(table.document.is_changed());
        table.document.go(false);
        assert!(!table.document.is_changed());
        table.document.set_saved(false);
        assert!(table.document.is_changed());
        assert_eq!(table.document.map().sheets(), ["a.tiles"]);
    }

    #[test]
    fn a_stroke_can_be_given_up() {
        let mut table = Table::new(3, 1);
        table.tools.tool = MapTool::Stamp;
        let press = Press { at: [1.0, 1.0], ..Press::default() };
        table.document.press(&mut table.tools, &table.sheets, press).unwrap();
        table.document.cancel();
        assert_eq!((table.seen()[0].as_str(), table.document.can_undo()), (". . .", None));
        let (foot, cells) = table.document.preview(&table.tools, &table.sheets, [9.0, 1.0]);
        assert_eq!((foot, cells), (Area::new(1, 0, 1, 1), vec![([1, 0], Cell::new(50))]));
    }
}
