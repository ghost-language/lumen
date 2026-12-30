//! What somebody does to the tiles of a sheet, and how it is undone.

use super::history::History;
use super::patch::Sides;
use super::tiles::{Flag, Moving, Terrain, TileSet};
use crate::sprite::{Area, Rgba};

/// What terrains and flags are marked with, one after the other.
const COLORS: [Rgba; 8] = [
    [35, 121, 234, 255],
    [47, 167, 90, 255],
    [240, 138, 28, 255],
    [138, 85, 221, 255],
    [229, 72, 61, 255],
    [30, 166, 180, 255],
    [214, 88, 160, 255],
    [150, 140, 60, 255],
];

/// What is known of the tiles in a picture, as it is worked on.
#[derive(Debug)]
pub struct TileDocument {
    now: TileSet,
    history: History<TileSet>,
    /// What it was before what isn't done yet, and what that is called.
    busy: Option<(&'static str, TileSet)>,
    revision: u64,
}

impl TileDocument {
    /// One with what was just read or made.
    pub fn new(set: TileSet) -> TileDocument {
        TileDocument { now: set, history: History::default(), busy: None, revision: 0 }
    }

    /// What is known of the tiles.
    pub fn set(&self) -> &TileSet {
        &self.now
    }

    /// Counts up with each change that can be seen.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the pointer is in the middle of something.
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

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
        if self.busy.is_some() {
            return self.cancel();
        }
        self.revision += u64::from(self.history.go(is_back, &mut self.now));
    }

    /// Does something that can be undone.
    pub fn edit(&mut self, name: &'static str, edit: impl FnOnce(&mut TileSet)) {
        self.settle();
        self.begin(name);
        self.change(edit);
        self.settle();
    }

    /// The same for a step that is there to be undone even if nothing is different here, as
    /// something else goes with it.
    pub fn mark(&mut self, name: &'static str, edit: impl FnOnce(&mut TileSet)) {
        self.settle();
        let before = self.now.clone();
        self.change(edit);
        self.history.remember(name, before);
    }

    /// Begins something that is one thing to undo, however often it is changed until it is done.
    pub fn begin(&mut self, name: &'static str) {
        self.settle();
        self.busy = Some((name, self.now.clone()));
    }

    /// Changes something, in the middle of what has begun.
    pub fn change(&mut self, edit: impl FnOnce(&mut TileSet)) {
        edit(&mut self.now);
        self.revision += 1;
    }

    /// The same from how it was when it began, for something that goes from a place to another.
    pub fn change_anew(&mut self, edit: impl FnOnce(&mut TileSet)) {
        if let Some((_, before)) = &self.busy {
            self.now = before.clone();
        }
        self.change(edit);
    }

    /// Ends what has begun, as it is.
    pub fn settle(&mut self) {
        if let Some((name, before)) = self.busy.take()
            && before != self.now
        {
            self.history.remember(name, before);
        }
    }

    /// Ends what has begun, as if it had never.
    pub fn cancel(&mut self) {
        if let Some((_, before)) = self.busy.take() {
            self.now = before;
            self.revision += 1;
        }
    }

    /// Adds a terrain without tiles. Answers its place.
    pub fn add_terrain(&mut self) -> usize {
        let count = self.now.terrains.len();
        let has = |name: &String| self.now.terrains.iter().any(|it| it.name == *name);
        let name = (1..).map(|at| format!("Auto Tiles {at}")).find(|it| !has(it));
        let (name, color) = (name.unwrap_or_default(), COLORS[count % COLORS.len()]);
        self.edit("New Auto Tiles", |set| {
            set.terrains.push(Terrain::new(&name, color));
        });
        count
    }

    /// Adds a flag that no tile has yet. Answers its place.
    pub fn add_flag(&mut self) -> usize {
        let count = self.now.flags.len();
        let has = |name: &String| self.now.flags.iter().any(|it| it.name == *name);
        let name = (1..).map(|at| format!("flag{at}")).find(|it| !has(it)).unwrap_or_default();
        let color = COLORS[count % COLORS.len()];
        self.edit("New Flag", |set| {
            set.flags.push(Flag { name, color, tiles: Default::default() });
        });
        count
    }

    /// Takes a flag away from all tiles.
    pub fn delete_flag(&mut self, at: usize) {
        self.edit("Delete Flag", |set| {
            if at < set.flags.len() {
                set.flags.remove(at);
            }
        });
    }

    /// Forgets a terrain. Its tiles stay.
    pub fn delete_terrain(&mut self, at: usize) {
        self.edit("Delete Auto Tiles", |set| {
            if at < set.terrains.len() {
                let gone = set.terrains.remove(at).name;
                set.terrains.iter_mut().for_each(|it| it.joins.retain(|it| *it != gone));
            }
        });
    }
}

impl TileSet {
    /// Gives a terrain another name.
    pub fn rename_terrain(&mut self, at: usize, name: String) {
        let Some(it) = self.terrains.get_mut(at) else { return };
        let was = std::mem::replace(&mut it.name, name.clone());
        for it in self.terrains.iter_mut().flat_map(|it| &mut it.joins).filter(|it| **it == was) {
            it.clone_from(&name);
        }
    }

    /// Has the tiles of a block stand on the bottom of it, or lie flat again.
    pub fn set_standing(&mut self, block: Area, columns: i32, is_away: bool) {
        for [x, y] in block.pixels() {
            let tile = (y * columns + x) as u32;
            if is_away {
                self.depth.remove(&tile);
            } else {
                self.depth.insert(tile, (block.bottom() - 1 - y) * self.tile[1]);
            }
        }
    }

    /// The tiles that stand together with one, which are those beside it with the same foot, and
    /// how far that is over the bottom of the lowest.
    pub fn standing_with(&self, tile: u32, columns: i32) -> Option<(Vec<u32>, i32)> {
        let columns = columns.max(1);
        let foot =
            |tile: u32| Some((tile as i32 / columns + 1) * self.tile[1] + self.depth.get(&tile)?);
        let wanted = foot(tile)?;
        let (mut all, mut next) = (Vec::new(), vec![tile]);
        while let Some(it) = next.pop() {
            if all.contains(&it) || foot(it) != Some(wanted) {
                continue;
            }
            all.push(it);
            let (x, wide) = (it as i32 % columns, columns as u32);
            next.extend((x > 0).then(|| it - 1));
            next.extend((x + 1 < columns).then_some(it + 1));
            next.extend(it.checked_sub(wide));
            next.push(it + wide);
        }
        all.sort_unstable();
        let last = all.last().map_or(0, |it| *it as i32 / columns);
        Some((all, (last + 1) * self.tile[1] - wanted))
    }

    /// Has the foot of what a tile is a part of be so far over the bottom of it.
    pub fn set_foot(&mut self, tile: u32, columns: i32, over: i32) {
        let Some((all, was)) = self.standing_with(tile, columns) else { return };
        for it in all {
            self.depth.entry(it).and_modify(|it| *it += was - over);
        }
    }

    /// Says on which sides a terrain goes on from a tile, or that the tile is none of its. A tile
    /// is of a single terrain.
    pub fn set_sides(&mut self, terrain: usize, tile: u32, sides: Option<Sides>) {
        if terrain >= self.terrains.len() {
            return;
        }
        match sides {
            Some(sides) => {
                for (_, it) in self.terrains.iter_mut().enumerate().filter(|it| it.0 != terrain) {
                    it.remove(tile);
                }
                self.terrains[terrain].made.remove(&tile);
                self.terrains[terrain].tiles.insert(tile, sides);
            }
            None => self.terrains[terrain].remove(tile),
        }
    }

    /// Has several tiles move together, such as those of a tree. `size` is how many it has across
    /// and down, and its pictures are from one place to the other, beside or under each other.
    pub fn set_moving_together(
        &mut self,
        from: [i32; 2],
        to: [i32; 2],
        size: [i32; 2],
        columns: i32,
    ) {
        let by = [0, 1].map(|side| (to[side] - from[side]).div_euclid(size[side].max(1)).max(0));
        let steps = Area::new(0, 0, by[0] + 1, by[1] + 1);
        for [x, y] in Area::new(from[0], from[1], size[0], size[1]).pixels() {
            let frame = |[i, j]: [i32; 2]| (y + j * size[1]) * columns + x + i * size[0];
            let is_there = |[i, _]: &[i32; 2]| x + i * size[0] < columns;
            let frames = steps.pixels().filter(is_there).map(|it| frame(it) as u32);
            self.set_moving(frames.collect());
        }
    }

    /// Has a tile show others one after the other. With fewer than two it stands still.
    pub fn set_moving(&mut self, frames: Vec<u32>) {
        let Some(first) = frames.first().copied() else { return };
        if frames.len() < 2 {
            self.moving.remove(&first);
            return;
        }
        let time = self.moving.get(&first).map_or(120, |it| it.time);
        self.moving.insert(first, Moving { frames, time });
    }
}

#[cfg(test)]
mod tests {
    use super::super::paint::often;
    use super::*;

    fn document() -> TileDocument {
        TileDocument::new(TileSet::new("a.png", [16, 16]))
    }

    #[test]
    fn tiles_move_together() {
        let mut set = TileSet::new("a.png", [16, 16]);
        set.set_moving_together([1, 1], [6, 2], [2, 2], 8);
        assert_eq!(set.moving[&9].frames, [9, 11, 13]);
        assert_eq!(set.moving[&18].frames, [18, 20, 22]);
        assert_eq!(set.moving.len(), 4);
        set.set_moving_together([1, 1], [2, 2], [2, 2], 8);
        assert!(set.moving.is_empty(), "one picture doesn't move");
    }

    #[test]
    fn a_tree_stands_on_its_trunk() {
        let mut set = TileSet::new("a.png", [16, 16]);
        set.set_standing(Area::new(2, 0, 2, 3), 8, false);
        set.set_standing(Area::new(5, 2, 1, 1), 8, false);
        assert_eq!([set.depth[&2], set.depth[&11], set.depth[&18]], [32, 16, 0]);
        set.set_foot(3, 8, 5);
        assert_eq!([set.depth[&2], set.depth[&11], set.depth[&18]], [27, 11, -5]);
        assert_eq!(set.standing_with(10, 8), Some((vec![2, 3, 10, 11, 18, 19], 5)));
        assert_eq!(set.depth[&21], 0, "the other one stays");
        set.set_standing(Area::new(2, 0, 2, 3), 8, true);
        assert_eq!(set.depth.len(), 1);
        assert_eq!(set.standing_with(2, 8), None);
    }

    #[test]
    fn a_stroke_is_one_thing_to_undo() {
        let mut it = document();
        it.begin("Solid");
        for tile in 0..5 {
            it.change(|set| _ = set.solid.insert(tile));
        }
        it.settle();
        assert!(it.is_changed());
        assert_eq!(it.can_undo(), Some("Solid"));
        it.go(true);
        assert!(it.set().solid.is_empty() && !it.is_changed());
        it.go(false);
        assert_eq!(it.set().solid.len(), 5);
        // What makes no difference is nothing to undo.
        it.edit("Solid", |set| _ = set.solid.insert(3));
        it.go(true);
        assert_eq!(it.can_undo(), None);
        it.begin("Solid");
        it.change(|set| _ = set.solid.insert(9));
        it.go(true);
        assert!(it.set().solid.is_empty() && !it.is_busy());
        it.begin("Solid");
        it.change_anew(|set| set.solid.extend(1..9));
        it.change_anew(|set| set.solid.extend(1..3));
        it.settle();
        assert_eq!(it.set().solid.len(), 2);
    }

    #[test]
    fn a_block_becomes_a_terrain_and_a_tile_is_of_one_only() {
        let mut it = document();
        let (path, wall) = (it.add_terrain(), it.add_terrain());
        assert_eq!(it.set().terrains[wall].name, "Auto Tiles 2");
        it.edit("Terrain", |set| often::border(set, [1, 0], [8, 4]));
        assert_eq!(it.set().terrains[path].tiles[&1].name(), "e se s");
        assert_eq!(it.set().terrain_of(10), Some((path, Sides::ALL)));
        it.edit("Terrain", |set| set.set_sides(wall, 10, Some(Sides::default())));
        assert_eq!(it.set().terrain_of(10), Some((wall, Sides::default())));
        assert_eq!(it.set().terrains[path].tiles.len(), 8);
        it.edit("Terrain", |set| set.paint(path, Area::new(3, 0, 9, 9).pixels(), [8, 4], true));
        assert!(it.set().terrains[path].tiles.is_empty());
        it.edit("Joins", |set| set.terrains[wall].joins.push("Auto Tiles 1".to_owned()));
        it.edit("Rename", |set| set.rename_terrain(path, "Path".to_owned()));
        assert_eq!(it.set().terrains[wall].joins, ["Path"]);
        it.delete_terrain(path);
        assert!(it.set().terrains[0].joins.is_empty());
        assert_eq!(it.set().terrains.len(), 1);
    }

    #[test]
    fn flags_are_made_and_taken_away() {
        let mut it = document();
        assert_eq!([it.add_flag(), it.add_flag()], [0, 1]);
        it.edit("Flag", |set| _ = set.flags[1].tiles.insert(3));
        assert_eq!(it.set().flags_of(3).collect::<Vec<_>>(), ["flag2"]);
        it.delete_flag(0);
        assert_eq!(it.add_flag(), 1);
        assert_eq!(it.set().flags[1].name, "flag1");
        it.go(true);
        it.go(true);
        assert_eq!(it.set().flags.len(), 2);
    }

    #[test]
    fn a_tile_moves_through_others_and_stands_still_again() {
        let mut it = document();
        it.edit("Animation", |set| set.set_moving(vec![4, 5, 6]));
        it.edit("Animation", |set| {
            if let Some(it) = set.moving.get_mut(&4) {
                it.time = 80;
            }
        });
        it.edit("Animation", |set| set.set_moving(vec![4, 5]));
        assert_eq!(it.set().moving[&4], Moving { frames: vec![4, 5], time: 80 });
        it.edit("Animation", |set| set.set_moving(vec![4]));
        assert!(it.set().moving.is_empty());
    }
}
