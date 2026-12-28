//! Painting over a sheet to say which tiles are of a terrain, and where it goes on.
//!
//! Each tile has 3 by 3 cells: its middle, its four sides and its four corners. Somebody paints
//! over what is inside of the edges in the picture, across as many tiles as they like, and each tile
//! gets the shape that was painted on it.

use std::collections::{BTreeMap, BTreeSet};

use super::patch::Sides;
use super::tiles::TileSet;

/// How many cells a tile has on a side.
pub const CELLS: i32 = 3;

/// The tile that a cell is in, across and down, and which of its sides that is.
fn split(cell: [i32; 2]) -> ([i32; 2], [i32; 2]) {
    (cell.map(|it| it.div_euclid(CELLS)), cell.map(|it| it.rem_euclid(CELLS) - 1))
}

impl TileSet {
    /// Paints cells with a terrain, or erases them. `grid` is how many tiles the picture has.
    ///
    /// A tile is of the terrain once its middle is painted. A stroke that only slips over the edge of
    /// one leaves it as it is, but one that is in a single tile always means that tile. Without its
    /// middle, a tile is no more of the terrain.
    pub fn paint(
        &mut self,
        terrain: usize,
        cells: impl IntoIterator<Item = [i32; 2]>,
        [columns, rows]: [i32; 2],
        is_away: bool,
    ) {
        let mut painted: BTreeMap<u32, BTreeSet<[i32; 2]>> = BTreeMap::new();
        for (at, side) in cells.into_iter().map(split) {
            if (0..columns).contains(&at[0]) && (0..rows).contains(&at[1]) {
                painted.entry((at[1] * columns + at[0]) as u32).or_default().insert(side);
            }
        }
        let is_one = painted.len() == 1;
        for (tile, cells) in painted {
            let was = self.terrain_of(tile).filter(|it| it.0 == terrain).map(|it| it.1);
            let has_middle = cells.contains(&[0, 0]);
            let sides = |was: Sides| cells.iter().fold(was, |all, side| all.with(*side, !is_away));
            match was {
                Some(_) if is_away && has_middle => self.set_sides(terrain, tile, None),
                Some(was) if sides(was) != was => {
                    self.set_sides(terrain, tile, Some(sides(was)));
                }
                None if !is_away && (has_middle || is_one) => {
                    self.set_sides(terrain, tile, Some(sides(Sides::default())));
                }
                _ => {}
            }
        }
    }

    /// Paints the tiles of terrains that Lumen 1.0 only knew by the first of RPG Maker's 2 by 3
    /// tiles. Answers whether there were any.
    pub fn paint_makers(&mut self, columns: i32) -> bool {
        let mut is_any = false;
        for at in 0..self.terrains.len() {
            let Some(first) = self.terrains[at].maker.filter(|_| columns > 0) else { continue };
            is_any = true;
            self.terrains[at].maker = None;
            // The first is only a picture of it. Beside that are the corners that go inwards, and
            // under both is a border.
            let tiles = [
                ([1, 0], "n e s w"),
                ([0, 1], "e se s"),
                ([1, 1], "s sw w"),
                ([0, 2], "n ne e"),
                ([1, 2], "n w nw"),
            ];
            for ([x, y], sides) in tiles {
                let tile = first + (y * columns + x) as u32;
                self.set_sides(at, tile, Some(Sides::named(sides)));
            }
        }
        is_any
    }
}

/// Paints what sheets often have, for tests.
#[cfg(test)]
pub mod often {
    use super::*;
    use crate::sprite::Area;

    fn inside([x, y]: [i32; 2], [w, h]: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
        Area::new(x * CELLS + 1, y * CELLS + 1, w * CELLS - 2, h * CELLS - 2).pixels()
    }

    /// A border around a middle, 3 by 3.
    pub fn border(set: &mut TileSet, at: [i32; 2], grid: [i32; 2]) {
        set.paint(0, inside(at, [3, 3]), grid, false);
    }

    /// The four corners that go inwards, 2 by 2.
    pub fn corners(set: &mut TileSet, [x, y]: [i32; 2], grid: [i32; 2]) {
        set.paint(0, Area::new(x * CELLS, y * CELLS, 6, 6).pixels(), grid, false);
        // Something else is in the middle of the four.
        set.paint(0, Area::new(x * CELLS + 2, y * CELLS + 2, 2, 2).pixels(), grid, true);
    }

    /// A border with single rows and columns too, 4 by 4.
    pub fn lines(set: &mut TileSet, [x, y]: [i32; 2], grid: [i32; 2]) {
        border(set, [x, y], grid);
        set.paint(0, inside([x + 3, y], [1, 3]), grid, false);
        set.paint(0, inside([x, y + 3], [3, 1]), grid, false);
        set.paint(0, inside([x + 3, y + 3], [1, 1]), grid, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Terrain;
    use crate::sprite::Area;

    fn sheet() -> TileSet {
        let mut set = TileSet::new("a.png", [16, 16]);
        set.terrains.push(Terrain::new("pond", [0; 4]));
        set.terrains.push(Terrain::new("wall", [0; 4]));
        set
    }

    fn name(set: &TileSet, terrain: usize, tile: u32) -> Option<String> {
        set.terrains[terrain].tiles.get(&tile).map(|it| it.name())
    }

    #[test]
    fn what_is_inside_of_the_edges_is_painted_at_once() {
        let mut set = sheet();
        often::border(&mut set, [1, 0], [8, 4]);
        assert_eq!(set.terrains[0].tiles.len(), 9);
        assert_eq!(name(&set, 0, 1).unwrap(), "e se s");
        assert_eq!(name(&set, 0, 2).unwrap(), "e se s sw w");
        assert_eq!(set.terrain_of(10), Some((0, Sides::ALL)));
        assert_eq!(name(&set, 0, 19).unwrap(), "n w nw");
        often::corners(&mut set, [5, 0], [8, 4]);
        assert_eq!(name(&set, 0, 5).unwrap(), "n ne e s sw w nw");
        assert_eq!(name(&set, 0, 14).unwrap(), "n ne e se s sw w");
    }

    #[test]
    fn a_stroke_that_slips_leaves_the_tile_beside_it() {
        let mut set = sheet();
        set.paint(0, [[1, 1], [2, 1], [3, 1]], [4, 4], false);
        assert_eq!(set.terrains[0].tiles.len(), 1);
        assert_eq!(name(&set, 0, 0).unwrap(), "e");
        // The next one goes on in it, and what is outside of the picture is nothing.
        set.paint(0, [[2, 2], [3, 1], [4, 1], [4, -1], [40, 1]], [4, 4], false);
        assert_eq!(name(&set, 0, 0).unwrap(), "e se");
        assert_eq!(name(&set, 0, 1).unwrap(), "w");
        // A single side is meant, though its middle isn't painted.
        set.paint(0, [[7, 0]], [4, 4], false);
        assert_eq!(name(&set, 0, 2).unwrap(), "n");
    }

    #[test]
    fn a_tile_without_its_middle_is_none_of_them() {
        let mut set = sheet();
        set.paint(0, Area::new(0, 0, 6, 3).pixels(), [4, 4], false);
        set.paint(0, [[0, 0]], [4, 4], true);
        assert_eq!(name(&set, 0, 0).unwrap(), "n ne e se s sw w");
        set.paint(0, [[0, 1], [1, 1]], [4, 4], true);
        assert_eq!(name(&set, 0, 0), None);
        set.paint(0, [[0, 1]], [4, 4], true);
        assert_eq!(set.terrains[0].tiles.len(), 1, "nothing is added by erasing");
        // Another terrain takes a tile over, and begins it anew.
        set.paint(1, [[4, 1]], [4, 4], true);
        assert_eq!(set.terrain_of(1), Some((0, Sides::ALL)));
        set.paint(1, [[4, 1]], [4, 4], false);
        assert_eq!(set.terrain_of(1), Some((1, Sides::default())));
    }

    #[test]
    fn rpg_makers_tiles_of_older_files_are_painted() {
        let mut set = sheet();
        set.terrains[1].maker = Some(2);
        assert!(set.paint_makers(8) && !set.paint_makers(8));
        let tiles: Vec<u32> = set.terrains[1].tiles.keys().copied().collect();
        assert_eq!(tiles, [3, 10, 11, 18, 19]);
        assert_eq!(name(&set, 1, 19).unwrap(), "n w nw");
        assert_eq!(set.missing(1).len(), 42);
        assert_eq!(set.lacking(1), None);
    }
}
