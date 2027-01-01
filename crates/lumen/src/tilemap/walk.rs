//! The way of a box over a map, such as of somebody who walks to where the player clicked.
//!
//! It is looked for from tile to tile, with the box in the middle of as many as it needs, or from
//! half to half where the tileset has shapes that are smaller than a tile. Afterwards whatever can be walked
//! straight is straightened, so that nobody walks in steps over an open field.

use super::{Collision, Map, Tilemap};
use crate::collide::{Mover, Shape, is_crossed};
use crate::path::{self, Asked, Ground, Options, STEPS};
use crate::quick::QuickMap;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Value, nearest};
use std::rc::Rc;

/// How many places around somebody are tried to get on and off the lattice, and then how many if
/// there is none among them.
const REACHES: [i32; 2] = [2, 4];
/// The most times that a path is straightened.
const ROUNDS: usize = 4;
/// What is as good as the same.
const NEAR: f64 = 1e-6;

/// What is known of the cells of a map: whether anything there is in the way.
#[derive(Default)]
pub(super) struct Solids {
    /// The map as it was when this was found out.
    map: Option<Rc<Map>>,
    cells: Vec<u8>,
    /// What is in those that are only solid in parts.
    parts: QuickMap<u32, Rc<[Shape]>>,
}

const UNKNOWN: u8 = 0;
const FREE: u8 = 1;
const WHOLE: u8 = 2;
const PARTS: u8 = 3;

impl Solids {
    /// A tile there is another one now.
    pub(super) fn forget(&mut self, [x, y]: [i32; 2]) {
        let Some(map) = &self.map else { return };
        if let Some(cell) = self.cells.get_mut((y * map.size[0] + x) as usize) {
            *cell = UNKNOWN;
        }
    }
}

/// A search on a map.
struct Walk<'a, 'b> {
    of: &'a Tilemap,
    map: &'a Map,
    options: &'a Options,
    asked: Asked,
    call: &'a mut Call<'b>,
    /// What a cell costs, or 0 as long as nobody wanted to know.
    costs: Vec<f64>,
    least: f64,
    from: Mover,
    to: [f64; 2],
    /// How many places there are on the lattice across and down, how far they are from each other,
    /// and where the first one is.
    places: [i32; 2],
    step: [f64; 2],
    first: [f64; 2],
    /// How many more cells left and below have to be looked at, for tiles that are larger than one.
    more: [i32; 2],
    /// The places that somebody gets to from where they are, and those that lead to the goal.
    begins: Vec<(usize, f64)>,
    ends: QuickMap<usize, f64>,
}

impl Tilemap {
    /// How many tiles it has across and down.
    pub fn cells(&self) -> [i32; 2] {
        self.map().size
    }

    /// Whether the middle of a cell is solid.
    pub fn is_solid_cell(&self, cell: [i32; 2]) -> bool {
        let map = self.map();
        let at = [0, 1].map(|side| (f64::from(cell[side]) + 0.5) * f64::from(map.tile[side]));
        let it = Mover { at, size: [0.0; 2] };
        crate::collide::is_blocked(&self.shapes(&map, it), it)
    }

    /// Where a box goes to get somewhere, as places to go to one after the other.
    pub(super) fn find_path(&self, call: &mut Call, from: Mover, to: [f64; 2]) -> Answer {
        let map = self.map();
        let options = Options::read(call, 6, true)?;
        for (flag, _) in &options.costs {
            self.check_flag(call, &map, flag)?;
        }
        if !from.at.into_iter().chain(from.size).chain(to).all(f64::is_finite) {
            return Ok(Value::Null);
        }
        let is_known = self.solids.borrow().map.as_ref().is_some_and(|it| Rc::ptr_eq(it, &map));
        if !is_known {
            let cells = vec![UNKNOWN; (map.size[0] * map.size[1]) as usize];
            let parts = QuickMap::default();
            *self.solids.borrow_mut() = Solids { map: Some(map.clone()), cells, parts };
        }
        // A point is a very small box, as it is for whatever is in the way.
        let from = Mover { at: from.at, size: from.size.map(|it| it.max(0.01)) };
        let path = Walk::new(self, &map, call, &options, from, to).find()?;
        let Some(path) = path else { return Ok(Value::Null) };
        let place = |at: [f64; 2]| {
            let pairs = [("x", at[0]), ("y", at[1])];
            let pair = |(name, it): (&str, f64)| (name.to_owned().into(), crate::bind::tidy(it));
            Value::Map(pairs.into_iter().map(pair).collect())
        };
        Ok(crate::bind::list(path.into_iter().map(place)))
    }

    /// Refuses a flag that none of the map's tilesets has.
    fn check_flag(&self, call: &Call, map: &Map, flag: &str) -> Answer<()> {
        let names = || map.sheets.iter().flat_map(|it| &it.flags).map(|it| it.0.as_str());
        if names().any(|it| it == flag) {
            return Ok(());
        }
        let message = format!("can't find the flag `{flag}` in the tiles of `{}`", self.path);
        let fault = call.fault_about(6, Kind::Argument, message);
        Err(Box::new(match nearest(flag, names()) {
            Some(meant) => fault.with_help(format!("did you mean \"{meant}\"?")),
            None => fault.with_help("flags are made in the editor, on the page of the tiles"),
        }))
    }

    /// What is in the way in a cell, apart from what only holds somebody who falls on it.
    fn solid(&self, map: &Map, at: [i32; 2]) -> u8 {
        let index = (at[1] * map.size[0] + at[0]) as usize;
        let known = self.solids.borrow().cells[index];
        if known != UNKNOWN {
            return known;
        }
        let mut shapes = Vec::new();
        self.shapes_at(map, at, &mut shapes);
        shapes.retain(|it| !it.is_platform());
        let whole = area(map, at);
        let mut solids = self.solids.borrow_mut();
        solids.cells[index] = if shapes.is_empty() {
            FREE
        } else if shapes.iter().any(|it| it.as_box() == Some(whole)) {
            WHOLE
        } else {
            solids.parts.insert(index as u32, shapes.into());
            PARTS
        };
        solids.cells[index]
    }
}

/// Where a cell is: its left, top, right and bottom.
fn area(map: &Map, at: [i32; 2]) -> [f64; 4] {
    let edge = |side: usize, more: i32| f64::from((at[side] + more) * map.tile[side]);
    [edge(0, 0), edge(1, 0), edge(0, 1), edge(1, 1)]
}

impl<'a, 'b> Walk<'a, 'b> {
    fn new(
        of: &'a Tilemap,
        map: &'a Map,
        call: &'a mut Call<'b>,
        options: &'a Options,
        from: Mover,
        to: [f64; 2],
    ) -> Walk<'a, 'b> {
        let shaped = || map.sheets.iter().filter(|it| !it.shapes.is_empty());
        let parts = if shaped().next().is_some() { 2 } else { 1 };
        let step = map.tile.map(|it| f64::from(it) / f64::from(parts));
        // It stands in the middle of as many of them as it needs.
        let needs = [0, 1].map(|side| (from.size[side] / step[side] - NEAR).ceil().max(1.0));
        let places = [0, 1].map(|side| {
            let more = f64::from(map.size[side] * parts) - needs[side];
            if more < 0.0 { 0 } else { more as i32 + 1 }
        });
        let places = if places.contains(&0) { [0; 2] } else { places };
        let mut asked = Asked::new(options, (map.size[0] * map.size[1]) as usize);
        // Somebody may be where others can't go, as it is them who are there.
        for at in cells(map, from, [0; 2]) {
            asked.allow((at[1] * map.size[0] + at[0]) as usize);
        }
        Walk {
            of,
            map,
            options,
            asked,
            call,
            costs: Vec::new(),
            least: options.costs.iter().map(|it| it.1).fold(1.0, f64::min),
            from,
            to,
            places,
            step,
            first: [0, 1].map(|side| (needs[side] * step[side] - from.size[side]) / 2.0),
            more: [0, 1].map(|side| {
                let most = shaped().map(|it| it.size[side]).max().unwrap_or(0);
                (most - 1).max(0) / map.tile[side]
            }),
            begins: Vec::new(),
            ends: QuickMap::default(),
        }
    }

    fn find(mut self) -> Answer<Option<Vec<[f64; 2]>>> {
        let (from, to) = (self.from.at, self.to);
        if (from[0] - to[0]).abs() < NEAR && (from[1] - to[1]).abs() < NEAR {
            return Ok(Some(Vec::new()));
        }
        let goal = Mover { at: to, size: self.from.size };
        let has_goal = self.is_free(goal, [0.0; 2])?;
        if !has_goal && !self.options.nearest {
            return Ok(None);
        }
        // Most of the time nothing is in the way.
        if has_goal
            && self.options.costs.is_empty()
            && let Some(corner) = self.link(from, to)?
        {
            return Ok(Some(corner.into_iter().chain([to]).collect()));
        }
        self.begins = self.around(from, true)?;
        if has_goal {
            self.ends = self.around(to, false)?.into_iter().collect();
        }
        let (start, end) = (self.start(), self.start() + 1);
        let goal = (!self.ends.is_empty()).then_some(end);
        let options = self.options;
        let Some(path) = path::search(&mut self, start, goal, options)? else { return Ok(None) };
        let mut points = vec![from];
        for place in path {
            let at = self.at(place);
            let before = points[points.len() - 1];
            // Only on and off the lattice it has to go around a corner.
            if let Some(Some(corner)) = self.link(before, at)? {
                points.push(corner);
            }
            points.push(at);
        }
        self.straighten(points).map(Some)
    }

    /// The place for where somebody is now. The one after it is where they want to go.
    fn start(&self) -> usize {
        self.places[0] as usize * self.places[1] as usize
    }

    /// Where the box is in a place.
    fn at(&self, place: usize) -> [f64; 2] {
        match place.checked_sub(self.start()) {
            Some(0) => self.from.at,
            Some(_) => self.to,
            None => {
                let across = self.places[0] as usize;
                let at = [place % across, place / across];
                [0, 1].map(|side| self.first[side] + at[side] as f64 * self.step[side])
            }
        }
    }

    fn place(&self, at: [i32; 2]) -> Option<usize> {
        let is_in = (0..2).all(|side| at[side] >= 0 && at[side] < self.places[side]);
        is_in.then(|| at[1] as usize * self.places[0] as usize + at[0] as usize)
    }

    /// The places near somewhere that can be walked to from there, with what that costs.
    fn around(&mut self, at: [f64; 2], is_start: bool) -> Answer<Vec<(usize, f64)>> {
        let middle = [0, 1].map(|side| ((at[side] - self.first[side]) / self.step[side]).floor());
        let middle = middle.map(|it| it as i32);
        let mut found = Vec::new();
        for reach in REACHES {
            for down in 1 - reach..=reach {
                for across in 1 - reach..=reach {
                    let beside = [middle[0].saturating_add(across), middle[1].saturating_add(down)];
                    let Some(place) = self.place(beside) else { continue };
                    let other = self.at(place);
                    let (from, to) = if is_start { (at, other) } else { (other, at) };
                    if self.link(from, to)?.is_some() {
                        found.push((place, self.cost(from, to)));
                    }
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        Ok(found)
    }

    /// Whether a box can go straight somewhere, and if not slanted, the corner it goes around.
    /// What it is in where it starts doesn't hold it.
    fn link(&mut self, from: [f64; 2], to: [f64; 2]) -> Answer<Option<Option<[f64; 2]>>> {
        let is_straight = (from[0] - to[0]).abs() < NEAR || (from[1] - to[1]).abs() < NEAR;
        if self.options.diagonals || is_straight {
            return Ok(self.is_straight_free(from, to)?.then_some(None));
        }
        for corner in [[to[0], from[1]], [from[0], to[1]]] {
            if self.is_straight_free(from, corner)? && self.is_straight_free(corner, to)? {
                return Ok(Some(Some(corner)));
            }
        }
        Ok(None)
    }

    /// Whether a box gets somewhere straight when a game moves it there with `move()`. That goes to
    /// the side first and then up or down, a pixel at a time, so a box that is slanted past a corner
    /// has to have that pixel as well, or it is held there.
    fn is_straight_free(&mut self, from: [f64; 2], to: [f64; 2]) -> Answer<bool> {
        let way = [0, 1].map(|side| to[side] - from[side]);
        if !self.is_line_free(from, to)? {
            return Ok(false);
        }
        if way.iter().any(|it| it.abs() < NEAR) {
            return Ok(true);
        }
        let ahead = way[0].clamp(-1.0, 1.0);
        let last = way[1] * ahead / way[0];
        self.is_line_free([from[0] + ahead, from[1]], [to[0], to[1] - last])
    }

    fn is_line_free(&mut self, from: [f64; 2], to: [f64; 2]) -> Answer<bool> {
        let way = [0, 1].map(|side| to[side] - from[side]);
        let tile = self.map.tile.map(f64::from);
        // A piece at a time, so that only what is near the way is looked at.
        let pieces = (way[0].abs() / tile[0]).max(way[1].abs() / tile[1]).ceil().max(1.0);
        let by = way.map(|it| it / pieces);
        for piece in 0..pieces as u32 {
            let at = [0, 1].map(|side| from[side] + by[side] * f64::from(piece));
            if !self.is_free(Mover { at, size: self.from.size }, by)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether nothing is in the way of a box that goes a little further, on the map and for the
    /// game. What somebody is in already where they start isn't.
    fn is_free(&mut self, it: Mover, by: [f64; 2]) -> Answer<bool> {
        let map = self.map;
        for (side, by) in by.into_iter().enumerate() {
            let end = f64::from(map.size[side] * map.tile[side]);
            let low = it.at[side].min(it.at[side] + by);
            let high = it.at[side].max(it.at[side] + by) + it.size[side];
            let start = self.from.at[side];
            // Somebody who is outside of the map may come in.
            if low < start.min(0.0) - NEAR || high > end.max(start + it.size[side]) + NEAR {
                return Ok(false);
            }
        }
        let over = Mover {
            at: [0, 1].map(|side| it.at[side] + by[side].min(0.0)),
            size: [0, 1].map(|side| it.size[side] + by[side].abs()),
        };
        for at in cells(map, over, self.more) {
            let solid = self.of.solid(map, at);
            if solid == PARTS {
                let index = (at[1] * map.size[0] + at[0]) as u32;
                let shapes = self.of.solids.borrow().parts[&index].clone();
                if shapes.iter().any(|shape| shape.is_hit(it, by) && !shape.holds(self.from)) {
                    return Ok(false);
                }
            }
            let has_to_ask = self.options.can_enter.is_some();
            if solid != WHOLE && !has_to_ask || !is_crossed(area(map, at), it, by) {
                continue;
            }
            if solid == WHOLE && !is_crossed(area(map, at), self.from, [0.0; 2]) {
                return Ok(false);
            }
            let index = (at[1] * map.size[0] + at[0]) as usize;
            if !self.asked.can_enter(self.call, index, at)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// What it costs to go straight somewhere: how far it is, and more or less where the ground
    /// under the middle of the box has a flag with a cost.
    fn cost(&mut self, from: [f64; 2], to: [f64; 2]) -> f64 {
        let way = [0, 1].map(|side| to[side] - from[side]);
        let far = path::far(way, self.options.diagonals);
        if self.options.costs.is_empty() { far } else { far * self.ground(from, way) }
    }

    /// What the ground costs on the way, for each pixel of it.
    fn ground(&mut self, from: [f64; 2], way: [f64; 2]) -> f64 {
        let tile = self.map.tile.map(f64::from);
        let pieces = (way[0].abs() / tile[0]).max(way[1].abs() / tile[1]) * 2.0;
        let pieces = pieces.ceil().max(1.0);
        let middle = |piece: u32, side: usize| {
            let at = from[side] + way[side] * (f64::from(piece) + 0.5) / pieces;
            ((at + self.from.size[side] / 2.0) / tile[side]).floor() as i32
        };
        let all = (0..pieces as u32).map(|piece| [middle(piece, 0), middle(piece, 1)]);
        let all: Vec<_> = all.collect();
        all.into_iter().map(|at| self.cost_at(at)).sum::<f64>() / pieces
    }

    /// What a cell costs. The topmost tile with a flag that the game named says it, as somebody on
    /// a bridge isn't in the water.
    fn cost_at(&mut self, at: [i32; 2]) -> f64 {
        let at = [0, 1].map(|side| at[side].clamp(0, self.map.size[side] - 1));
        if self.costs.is_empty() {
            self.costs = vec![0.0; (self.map.size[0] * self.map.size[1]) as usize];
        }
        let index = (at[1] * self.map.size[0] + at[0]) as usize;
        if self.costs[index] == 0.0 {
            self.costs[index] = self.flagged(at).unwrap_or(1.0);
        }
        self.costs[index]
    }

    fn flagged(&self, at: [i32; 2]) -> Option<f64> {
        for layer in self.map.layers.iter().rev() {
            let Some(tile) = self.of.tile(self.map, layer, at).number() else { continue };
            let Some(sheet) = layer.sheet.map(|it| &self.map.sheets[it]) else { continue };
            let costs = self.options.costs.iter();
            let has = |flag: &str| sheet.flags_of(tile).any(|it| it == flag);
            let cost = costs.filter(|it| has(&it.0)).map(|it| it.1).max_by(f64::total_cmp);
            if cost.is_some() || layer.collision == Collision::Open {
                return cost;
            }
        }
        None
    }

    /// Leaves out every place that somebody can go by straight, unless that costs more.
    fn straighten(&mut self, points: Vec<[f64; 2]>) -> Answer<Vec<[f64; 2]>> {
        let mut points = in_a_line(points);
        for _ in 0..if self.options.diagonals { ROUNDS } else { 0 } {
            let before = points.len();
            let mut kept = vec![points[0]];
            let mut at = 0;
            while at + 1 < points.len() {
                // What it costs along the path, and the last place that it can go to instead.
                let mut along = self.length(points[at], points[at + 1]);
                let mut last = at + 1;
                for next in at + 2..points.len() {
                    along += self.length(points[next - 1], points[next]);
                    let is_cheap = self.length(points[at], points[next]) <= along + NEAR;
                    if !is_cheap || !self.is_straight_free(points[at], points[next])? {
                        break;
                    }
                    last = next;
                }
                kept.push(points[last]);
                at = last;
            }
            points = in_a_line(kept);
            if points.len() == before {
                break;
            }
        }
        points.remove(0);
        Ok(points)
    }

    /// What it costs to go straight somewhere, in any direction.
    fn length(&mut self, from: [f64; 2], to: [f64; 2]) -> f64 {
        let way = [0, 1].map(|side| to[side] - from[side]);
        let far = way[0].hypot(way[1]);
        if self.options.costs.is_empty() { far } else { far * self.ground(from, way) }
    }
}

impl Ground for Walk<'_, '_> {
    fn count(&self) -> usize {
        self.start() + 2
    }

    fn left(&self, place: usize) -> f64 {
        let at = self.at(place);
        let way = [0, 1].map(|side| self.to[side] - at[side]);
        path::far(way, self.options.diagonals) * self.least
    }

    fn closest(&mut self) -> Answer<f64> {
        let middle = [0, 1].map(|side| {
            let at = ((self.to[side] - self.first[side]) / self.step[side]).round() as i32;
            at.clamp(0, (self.places[side] - 1).max(0))
        });
        let step = self.step[0].min(self.step[1]) * self.least;
        let mut least = f64::INFINITY;
        for reach in 0..self.places[0].max(self.places[1]) {
            // It may be half a step off the lattice.
            if (f64::from(reach) - 0.5) * step >= least {
                break;
            }
            for at in path::around(middle, reach) {
                let Some(place) = self.place(at) else { continue };
                let left = self.left(place);
                let it = Mover { at: self.at(place), size: self.from.size };
                if left < least && self.is_free(it, [0.0; 2])? {
                    least = left;
                }
            }
        }
        Ok(least)
    }

    fn ways(&mut self, from: usize, to: &mut Vec<(usize, f64)>) -> Answer<()> {
        if from == self.start() {
            to.append(&mut self.begins);
            return Ok(());
        }
        to.extend(self.ends.get(&from).map(|cost| (self.start() + 1, *cost)));
        let across = self.places[0] as usize;
        let here = [(from % across) as i32, (from / across) as i32];
        let at = self.at(from);
        let mut is_open = [false; 4];
        for (way, step) in STEPS.into_iter().enumerate() {
            let is_slanted = way >= 4;
            if is_slanted && !self.options.diagonals {
                break;
            }
            // Nobody squeezes through between two corners.
            if is_slanted && !(is_open[way - 4] && is_open[(way - 3) % 4]) {
                continue;
            }
            let Some(place) = self.place([here[0] + step[0], here[1] + step[1]]) else { continue };
            let by = [0, 1].map(|side| f64::from(step[side]) * self.step[side]);
            if !self.is_free(Mover { at, size: self.from.size }, by)? {
                continue;
            }
            if !is_slanted {
                is_open[way] = true;
            }
            let other = [at[0] + by[0], at[1] + by[1]];
            to.push((place, self.cost(at, other)));
        }
        Ok(())
    }
}

/// The cells of a map that a box is over, and more to the left and below.
fn cells(map: &Map, it: Mover, more: [i32; 2]) -> impl Iterator<Item = [i32; 2]> + use<> {
    let [across, down] = Tilemap::places(map, it.at, it.size);
    let [wide, tall] = map.size;
    let across = across.start().saturating_sub(more[0]).max(0)..=(*across.end()).min(wide - 1);
    let down = (*down.start()).max(0)..=down.end().saturating_add(more[1]).min(tall - 1);
    down.flat_map(move |y| across.clone().map(move |x| [x, y]))
}

/// Leaves out places that are on the way to the one after them.
fn in_a_line(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut kept: Vec<[f64; 2]> = Vec::with_capacity(points.len());
    for point in points {
        if let Some(last) = kept.last()
            && (last[0] - point[0]).abs() < NEAR
            && (last[1] - point[1]).abs() < NEAR
        {
            continue;
        }
        if let [.., before, last] = kept[..] {
            let (one, other) = (
                [last[0] - before[0], last[1] - before[1]],
                [point[0] - last[0], point[1] - last[1]],
            );
            let turns = one[0] * other[1] - one[1] * other[0];
            let goes_on = one[0] * other[0] + one[1] * other[1] > 0.0;
            if turns.abs() < NEAR && goes_on {
                kept.pop();
            }
        }
        kept.push(point);
    }
    kept
}
