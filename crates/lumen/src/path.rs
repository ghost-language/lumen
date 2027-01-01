//! Finds the way from one place to another: A*, over whatever has places and ways between them.
//!
//! It knows nothing of maps. `PathGrid` is one of cells that a game fills itself, and
//! `tilemap/walk.rs` has the one of a box that walks on a map.

use crate::bind::{self, Bound};
use crate::engine::Engine;
use crate::tilemap::Tilemap;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Kept, Value, nearest};
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;

/// How long the way to a place beside is that is slanted, for a step of 1.
const DIAGONAL: f64 = std::f64::consts::SQRT_2;
/// The most columns and rows, as in a map.
const MOST: i32 = 4096;
/// The eight steps out of a cell. The four that go straight are first.
pub const STEPS: [[i32; 2]; 8] =
    [[1, 0], [0, 1], [-1, 0], [0, -1], [1, 1], [-1, 1], [-1, -1], [1, -1]];

/// What a game can say about a path.
pub struct Options {
    /// Whether it may go slanted.
    pub diagonals: bool,
    /// Whether it goes as near as it can if there is no way.
    pub nearest: bool,
    /// How many places it looks at before it gives up.
    pub limit: usize,
    /// What the game answers about a cell, which is asked once for each.
    pub can_enter: Option<Kept>,
    /// What tiles with a flag cost.
    pub costs: Vec<(String, f64)>,
}

/// Places with ways between them.
pub trait Ground {
    /// How many there are. They are counted from 0.
    fn count(&self) -> usize;
    /// What it costs at least to get from a place to the goal.
    fn left(&self, place: usize) -> f64;
    /// What is left from the open place that is nearest to a goal that nobody can get to, whether
    /// there is a way to it or not.
    fn closest(&mut self) -> Answer<f64>;
    /// Adds the places that can be gone to from one, with what each costs.
    fn ways(&mut self, from: usize, to: &mut Vec<(usize, f64)>) -> Answer<()>;
}

/// A place that is still to be looked at.
struct Open {
    /// What it costs to get there, and with what is left at least.
    cost: f64,
    whole: f64,
    place: usize,
}

impl Ord for Open {
    /// The last one is looked at first: the cheapest, and of those the one that is furthest.
    fn cmp(&self, other: &Open) -> Ordering {
        let whole = other.whole.total_cmp(&self.whole);
        whole.then(self.cost.total_cmp(&other.cost)).then(other.place.cmp(&self.place))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Open) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Open {
    fn eq(&self, other: &Open) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Open {}

/// The places to go through, without the first one. Without a goal, which is one that nobody can
/// get to, it goes as near as it can.
pub fn search(
    ground: &mut impl Ground,
    start: usize,
    goal: Option<usize>,
    options: &Options,
) -> Answer<Option<Vec<usize>>> {
    if goal.is_none() && !options.nearest {
        return Ok(None);
    }
    // Whoever gets that near doesn't have to look at the rest of a map.
    let closest = if goal.is_none() { Some(ground.closest()?) } else { None };
    // Nothing is written to most of these on a large map, so most of it is never asked for.
    let mut costs = vec![0.0f64; ground.count()];
    // The place before each, and one more than that, as 0 is for those that nobody got to.
    let mut before = vec![0u32; ground.count()];
    let mut open = BinaryHeap::new();
    let mut ways = Vec::new();
    let mut looked = 0;
    let mut near = (ground.left(start), start);
    let mut end = None;
    before[start] = start as u32 + 1;
    open.push(Open { cost: 0.0, whole: near.0, place: start });
    while let Some(Open { cost, place, .. }) = open.pop() {
        // There was a cheaper way to it.
        if cost > costs[place] {
            continue;
        }
        if Some(place) == goal {
            end = Some(place);
            break;
        }
        if looked == options.limit {
            break;
        }
        looked += 1;
        let left = ground.left(place);
        if left < near.0 {
            near = (left, place);
        }
        if closest.is_some_and(|it| left <= it) {
            break;
        }
        ways.clear();
        ground.ways(place, &mut ways)?;
        for (to, more) in ways.drain(..) {
            let cost = cost + more;
            if before[to] == 0 || cost < costs[to] {
                costs[to] = cost;
                before[to] = place as u32 + 1;
                open.push(Open { cost, whole: cost + ground.left(to), place: to });
            }
        }
    }
    let Some(mut place) = end.or_else(|| options.nearest.then_some(near.1)) else {
        return Ok(None);
    };
    let mut path = Vec::new();
    while place != start {
        path.push(place);
        place = before[place] as usize - 1;
    }
    path.reverse();
    Ok(Some(path))
}

/// The places that are as many steps away from one, all around it.
pub fn around([x, y]: [i32; 2], reach: i32) -> impl Iterator<Item = [i32; 2]> {
    (-reach..=reach).flat_map(move |down| {
        // Between the first and the last row there is one on each side.
        let step = if down.abs() == reach { 1 } else { 2 * reach };
        (-reach..=reach).step_by(step as usize).map(move |across| [x + across, y + down])
    })
}

/// How far it is from one place to another by steps to the side, down, and slanted if it may be.
pub fn far([across, down]: [f64; 2], diagonals: bool) -> f64 {
    let (across, down) = (across.abs(), down.abs());
    if diagonals { across.max(down) + (DIAGONAL - 1.0) * across.min(down) } else { across + down }
}

impl Options {
    /// Reads the options of an argument. Costs are only known where there are flags.
    pub fn read(call: &Call, index: usize, has_costs: bool) -> Answer<Options> {
        let mut options = Options {
            diagonals: true,
            nearest: false,
            limit: usize::MAX,
            can_enter: None,
            costs: Vec::new(),
        };
        if call.is_null(index) {
            return Ok(options);
        }
        let Value::Map(given) = call.value(index)? else {
            return Err(call.refuse(index, "a map of options"));
        };
        let all = ["diagonals", "nearest", "limit", "canEnter", "costs"];
        let all = if has_costs { &all[..] } else { &all[..4] };
        for (name, value) in given {
            let name = if let Value::String(name) = name { name } else { String::new() };
            let wrong = |takes: &str| {
                let message = format!("can't use this for `{name}`");
                bind::wrong(call, index, message, format!("it takes {takes}"))
            };
            match (name.as_str(), value) {
                ("diagonals", Value::Bool(is)) => options.diagonals = is,
                ("nearest", Value::Bool(is)) => options.nearest = is,
                ("diagonals" | "nearest", _) => return wrong("`true` or `false`"),
                ("limit", Value::Integer(most)) if most > 0 => options.limit = most as usize,
                ("limit", _) => return wrong("a whole number that is at least 1"),
                ("canEnter", Value::Null) => {}
                ("canEnter", Value::Kept(ask)) if ask.is_function() => {
                    options.can_enter = Some(ask);
                }
                ("canEnter", _) => {
                    return wrong("a function that is given a column and a row");
                }
                ("costs", Value::Map(costs)) if has_costs => {
                    for (flag, cost) in costs {
                        let (Value::String(flag), Some(cost)) = (flag, cost_of(&cost)) else {
                            return wrong(
                                "a map with a number for each flag, which is more than 0",
                            );
                        };
                        options.costs.push((flag, cost));
                    }
                }
                ("costs", _) if has_costs => {
                    return wrong("a map with a number for each flag, such as { road: 0.5 }");
                }
                _ => {
                    let help = match nearest(&name, all.iter().copied()) {
                        Some(meant) => format!("did you mean `{meant}`?"),
                        None => format!("there are `{}`", all.join("`, `")),
                    };
                    return bind::wrong(
                        call,
                        index,
                        format!("doesn't know the option `{name}`"),
                        help,
                    );
                }
            }
        }
        Ok(options)
    }
}

/// What something costs, if it is a number that can be used for that.
fn cost_of(value: &Value) -> Option<f64> {
    let cost = match value {
        Value::Integer(cost) => *cost as f64,
        Value::Decimal(cost) => *cost,
        _ => return None,
    };
    (cost > 0.0 && cost.is_finite()).then_some(cost)
}

/// Which cells the game has said something about already.
pub struct Asked {
    /// 0 for those that it wasn't asked about, 1 for those that can be entered, and 2 for others.
    known: Vec<u8>,
    ask: Option<Kept>,
}

impl Asked {
    pub fn new(options: &Options, count: usize) -> Asked {
        let ask = options.can_enter.clone();
        Asked { known: vec![0; if ask.is_some() { count } else { 0 }], ask }
    }

    /// It isn't asked about a cell that somebody is on already.
    pub fn allow(&mut self, index: usize) {
        if let Some(known) = self.known.get_mut(index) {
            *known = 1;
        }
    }

    pub fn can_enter(&mut self, call: &mut Call, index: usize, at: [i32; 2]) -> Answer<bool> {
        let Some(ask) = &self.ask else { return Ok(true) };
        if self.known[index] == 0 {
            let given = at.map(|it| Value::Integer(it.into()));
            self.known[index] = if call.call(ask, &given)?.is_true() { 1 } else { 2 };
        }
        Ok(self.known[index] == 1)
    }
}

/// Cells that a game has said something about: where nobody can go, and what it costs elsewhere.
pub struct PathGrid {
    size: [i32; 2],
    solid: RefCell<Vec<bool>>,
    /// Nothing as long as all of them cost the same.
    costs: RefCell<Vec<f64>>,
    /// The least that any cell has ever cost.
    least: Cell<f64>,
}

impl PathGrid {
    fn new(call: &Call) -> Answer<PathGrid> {
        let empty = |size: [i32; 2]| PathGrid {
            size,
            solid: RefCell::new(vec![false; size[0] as usize * size[1] as usize]),
            costs: RefCell::default(),
            least: Cell::new(1.0),
        };
        if let Some(map) = call.try_object::<Tilemap>(0) {
            let grid = empty(map.cells());
            for (index, solid) in grid.solid.borrow_mut().iter_mut().enumerate() {
                *solid = map.is_solid_cell(grid.place(index));
            }
            return Ok(grid);
        }
        let (Value::Integer(_) | Value::Decimal(_)) = call.value(0)? else {
            return Err(call.refuse(0, "a `Tilemap`, or a number of columns"));
        };
        let size = [bind::pixels(call, 0)?, bind::pixels(call, 1)?];
        for (index, side) in size.into_iter().enumerate() {
            if !(1..=MOST).contains(&side) {
                let of = ["columns", "rows"][index];
                let message = format!("can't make a grid with {side} {of}");
                return bind::wrong(call, index, message, format!("it can have 1 to {MOST}"));
            }
        }
        Ok(empty(size))
    }

    fn place(&self, index: usize) -> [i32; 2] {
        let across = self.size[0] as usize;
        [(index % across) as i32, (index / across) as i32]
    }

    /// Nothing for a cell that is outside.
    fn index(&self, [column, row]: [i32; 2]) -> Option<usize> {
        let is_in = column >= 0 && row >= 0 && column < self.size[0] && row < self.size[1];
        is_in.then(|| row as usize * self.size[0] as usize + column as usize)
    }

    /// The cell of the first two arguments, which is about to be changed.
    fn target(&self, call: &Call) -> Answer<usize> {
        let at = cell(call, 0)?;
        self.index(at).ok_or_else(|| {
            let message = format!("can't change ({}, {}), which is outside the grid", at[0], at[1]);
            let [across, down] = self.size;
            let help = format!("it is {across}x{down} cells, and they are counted from 0");
            Box::new(call.fault_about(0, Kind::Index, message).with_help(help))
        })
    }

    fn cost(&self, index: usize) -> f64 {
        self.costs.borrow().get(index).copied().unwrap_or(1.0)
    }

    fn set_cost(&self, call: &Call) -> Answer<()> {
        let index = self.target(call)?;
        let Some(cost) = cost_of(&call.value(2)?) else {
            call.number(2)?;
            let help = "1 is a cell like any other, and 2 one that is twice as far. `setSolid()` \
                        keeps everybody out";
            return bind::wrong(call, 2, "needs a cost that is more than 0", help);
        };
        let mut costs = self.costs.borrow_mut();
        if costs.is_empty() {
            costs.resize(self.solid.borrow().len(), 1.0);
        }
        costs[index] = cost;
        self.least.set(self.least.get().min(cost));
        Ok(())
    }

    fn find(&self, call: &mut Call) -> Answer {
        let (from, to) = (cell(call, 0)?, cell(call, 2)?);
        let options = Options::read(call, 4, false)?;
        let Some(start) = self.index(from) else { return Ok(Value::Null) };
        let mut asked = Asked::new(&options, self.solid.borrow().len());
        asked.allow(start);
        let mut ways = Ways { grid: self, to, options: &options, asked, call };
        let goal = if ways.is_open(to)? { self.index(to) } else { None };
        // Nobody has to go anywhere, whatever is there.
        let goal = if from == to { Some(start) } else { goal };
        let path = search(&mut ways, start, goal, &options)?;
        let steps =
            |path: Vec<usize>| bind::list(path.into_iter().map(|it| bind::list(self.place(it))));
        Ok(path.map_or(Value::Null, steps))
    }
}

/// The ways over a grid.
struct Ways<'a, 'b> {
    grid: &'a PathGrid,
    to: [i32; 2],
    options: &'a Options,
    asked: Asked,
    call: &'a mut Call<'b>,
}

impl Ways<'_, '_> {
    fn is_solid(&self, at: [i32; 2]) -> bool {
        self.grid.index(at).is_none_or(|it| self.grid.solid.borrow()[it])
    }

    /// Nothing of the grid is held while the game is asked, which may change it.
    fn is_open(&mut self, at: [i32; 2]) -> Answer<bool> {
        let Some(index) = self.grid.index(at).filter(|_| !self.is_solid(at)) else {
            return Ok(false);
        };
        self.asked.can_enter(self.call, index, at)
    }
}

impl Ground for Ways<'_, '_> {
    fn count(&self) -> usize {
        self.grid.solid.borrow().len()
    }

    fn left(&self, place: usize) -> f64 {
        let at = self.grid.place(place);
        let way = [0, 1].map(|side| f64::from(at[side]) - f64::from(self.to[side]));
        far(way, self.options.diagonals) * self.grid.least.get()
    }

    fn closest(&mut self) -> Answer<f64> {
        let [across, down] = self.grid.size;
        let middle = [self.to[0].clamp(0, across - 1), self.to[1].clamp(0, down - 1)];
        let mut least = f64::INFINITY;
        for reach in 0..across.max(down) {
            if f64::from(reach) * self.grid.least.get() >= least {
                break;
            }
            for at in around(middle, reach) {
                let Some(index) = self.grid.index(at) else { continue };
                let left = self.left(index);
                if left < least && self.is_open(at)? {
                    least = left;
                }
            }
        }
        Ok(least)
    }

    fn ways(&mut self, from: usize, to: &mut Vec<(usize, f64)>) -> Answer<()> {
        let [column, row] = self.grid.place(from);
        let mut is_solid = [false; 4];
        for (way, [across, down]) in STEPS.into_iter().enumerate() {
            let length = if way < 4 {
                1.0
            } else if !self.options.diagonals {
                break;
            } else {
                // Nobody cuts the corner of a wall. Whoever stands in a cell can be passed.
                if is_solid[way - 4] || is_solid[(way - 3) % 4] {
                    continue;
                }
                DIAGONAL
            };
            let at = [column + across, row + down];
            if way < 4 {
                is_solid[way] = self.is_solid(at);
            }
            if !self.is_open(at)? {
                continue;
            }
            if let Some(index) = self.grid.index(at) {
                to.push((index, length * self.grid.cost(index)));
            }
        }
        Ok(())
    }
}

fn cell(call: &Call, first: usize) -> Answer<[i32; 2]> {
    Ok([bind::pixels(call, first)?, bind::pixels(call, first + 1)?])
}

/// The class of grids.
pub fn grid_class(engine: &Rc<Engine>) -> Class<PathGrid> {
    let class = Class::<PathGrid>::new("PathGrid", "a path grid").text(|this| {
        let solid = this.solid.borrow().iter().filter(|it| **it).count();
        format!("PathGrid: {}x{} cells, {solid} solid", this.size[0], this.size[1])
    });
    Bound::new(engine, class)
        .made_by(1..=2, |_, call| PathGrid::new(call))
        .getter("getColumns", |this| this.size[0])
        .getter("getRows", |this| this.size[1])
        .method("isSolid", 2, |_, this, call| {
            let index = this.index(cell(call, 0)?);
            Ok(index.is_none_or(|it| this.solid.borrow()[it]))
        })
        .method("setSolid", 3, |_, this, call| {
            let (index, is_solid) = (this.target(call)?, call.boolean(2)?);
            this.solid.borrow_mut()[index] = is_solid;
            Ok(())
        })
        .method("getCost", 2, |_, this, call| {
            let index = this.index(cell(call, 0)?);
            Ok(index.map_or(Value::Null, |it| bind::tidy(this.cost(it))))
        })
        .method("setCost", 3, |_, this, call| this.set_cost(call))
        .method("findPath", 4..=5, |_, this, call| this.find(call))
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options {
            diagonals: true,
            nearest: false,
            limit: usize::MAX,
            can_enter: None,
            costs: Vec::new(),
        }
    }

    /// Places in a row, of which the one in the middle can't be entered.
    struct Row(usize, usize);

    impl Ground for Row {
        fn count(&self) -> usize {
            self.0
        }

        fn left(&self, place: usize) -> f64 {
            (self.0 - 1 - place) as f64
        }

        fn closest(&mut self) -> Answer<f64> {
            Ok(0.0)
        }

        fn ways(&mut self, from: usize, to: &mut Vec<(usize, f64)>) -> Answer<()> {
            let beside = [from.checked_sub(1), Some(from + 1)];
            let is_open = |it: &usize| *it < self.0 && *it != self.1;
            to.extend(beside.into_iter().flatten().filter(is_open).map(|it| (it, 1.0)));
            Ok(())
        }
    }

    #[test]
    fn it_goes_there_or_as_near_as_it_can() {
        let (all, mut near) = (options(), options());
        near.nearest = true;
        let find = |row: &mut Row, goal, options: &Options| search(row, 0, goal, options).unwrap();
        assert_eq!(find(&mut Row(5, 9), Some(4), &all), Some(vec![1, 2, 3, 4]));
        assert_eq!(find(&mut Row(5, 9), Some(0), &all), Some(Vec::new()));
        assert_eq!(find(&mut Row(5, 3), Some(4), &all), None);
        assert_eq!(find(&mut Row(5, 3), Some(4), &near), Some(vec![1, 2]));
        assert_eq!(find(&mut Row(5, 1), None, &near), Some(Vec::new()));
        assert_eq!(find(&mut Row(5, 9), None, &all), None);
        near.limit = 2;
        assert_eq!(find(&mut Row(5, 9), Some(4), &near), Some(vec![1]));
    }

    #[test]
    fn a_ring_has_every_place_once() {
        assert_eq!(around([3, 4], 0).collect::<Vec<_>>(), [[3, 4]]);
        for reach in 1..4 {
            let mut all: Vec<_> = around([3, 4], reach).collect();
            assert!(all.iter().all(|[x, y]| (x - 3).abs().max((y - 4).abs()) == reach));
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), 8 * reach as usize);
        }
    }

    #[test]
    fn a_way_is_as_long_as_its_steps() {
        assert_eq!(far([3.0, -4.0], false), 7.0);
        assert!((far([-3.0, 4.0], true) - (1.0 + 3.0 * DIAGONAL)).abs() < 1e-9);
    }
}
