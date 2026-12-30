//! The tiles that a terrain is still without, made from quarters of those it has.
//!
//! Whether a border goes through the corner of a tile, and how, only depends on the three tiles
//! beside that corner. There are five ways, so that a border, its middle and the four corners that
//! go inwards have the quarters of all 47 tiles. RPG Maker's sheets have little more than those.
//!
//! Where a border takes up more than its half of a tile, two of them leave nothing between them.
//! There they are moved outwards, by as much as leaves room, wherever a terrain is only one tile
//! wide: see `Wide`.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::patch::Sides;
use super::tiles::{Moving, TileSet};
use crate::sprite::{Area, Image, MOST_SIDE, Rgba};

/// The corners of a tile, as the sides that they are towards.
const CORNERS: [[i32; 2]; 4] = [[-1, -1], [1, -1], [-1, 1], [1, 1]];

/// How a border goes through the corner of a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Way {
    /// Around it from outside.
    Outer,
    /// On its left or right.
    Upright,
    /// Over or under it.
    Level,
    /// Around it from inside.
    Inner,
    /// Not at all.
    Through,
}

impl Way {
    fn of(sides: Sides, [x, y]: [i32; 2]) -> Way {
        match (sides.has([x, 0]), sides.has([0, y]), sides.has([x, y])) {
            (false, false, _) => Way::Outer,
            (false, true, _) => Way::Upright,
            (true, false, _) => Way::Level,
            (true, true, false) => Way::Inner,
            (true, true, true) => Way::Through,
        }
    }

    /// The shape that has it in that corner, and otherwise as little as can be.
    fn only(self, [x, y]: [i32; 2]) -> Sides {
        Sides::from_fn(|it| match self {
            Way::Outer => it[0] != x && it[1] != y,
            Way::Upright => it[0] != x,
            Way::Level => it[1] != y,
            Way::Inner => it != [x, y],
            Way::Through => true,
        })
    }
}

/// Tiles that were made for a terrain, and where they go in the picture of its sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    terrain: usize,
    /// How high the picture has to be for them.
    pub height: i32,
    /// Each tile, with what it is to look like.
    pub tiles: Vec<(u32, Image)>,
    shapes: BTreeMap<u32, Sides>,
    moving: Vec<Moving>,
}

/// The tiles that the quarters of one come from. Each is the same quarter of its own.
type Quarters = [u32; 4];

/// What is known of borders that are too wide for two of them to be in a tile.
struct Wide {
    /// How far the border on each side is moved outwards: left, top, right and bottom.
    by: [i32; 4],
    /// The colours in the middle of the terrain. Whatever has another one is its border.
    middle: HashSet<Rgba>,
    /// The tiles that have one way through a corner, and nothing else.
    only: BTreeMap<Sides, u32>,
}

impl Wide {
    /// Whether a terrain is one tile wide where two tiles meet, towards a side of one of them.
    /// Both of them have the same answer, so that what is drawn goes on from one to the other.
    fn is_narrow(sides: Sides, to: [i32; 2]) -> Option<bool> {
        let corner = |side: i32| if to[0] == 0 { [side, to[1]] } else { [to[0], side] };
        let is_full = |it: [i32; 2]| Way::of(sides, it) == Way::Through;
        sides.has(to).then(|| !is_full(corner(-1)) && !is_full(corner(1)))
    }

    /// How far the borders are moved at a place of a tile, of the most they are, in 256ths:
    /// those on its left and right, and those over and under it.
    fn part(sides: Sides, at: [i32; 2], size: [i32; 2]) -> [i32; 2] {
        [0, 1].map(|axis| {
            let ends =
                [-1, 1].map(|it| Wide::is_narrow(sides, if axis == 0 { [0, it] } else { [it, 0] }));
            let from = ends[0].or(ends[1]).unwrap_or(true);
            let to = ends[1].or(ends[0]).unwrap_or(true);
            let (from, to) = (i32::from(from) * 256, i32::from(to) * 256);
            // It is another one from end to end, and the border goes across.
            from + (to - from) * at[1 - axis] / (size[1 - axis] - 1).max(1)
        })
    }

    /// The colour at a place of a tile, where `look` has those of a tile.
    fn get(
        &self,
        sides: Sides,
        at: [i32; 2],
        size: [i32; 2],
        look: impl Fn(u32, [i32; 2]) -> Rgba,
    ) -> Rgba {
        let part = Wide::part(sides, at, size);
        let mut corners = [0, 1, 2, 3];
        corners.sort_by_key(|it| {
            let to = CORNERS[*it];
            let is_far = |axis: usize| (at[axis] * 2 >= size[axis]) != (to[axis] > 0);
            i32::from(is_far(0)) + i32::from(is_far(1))
        });
        let seen = corners.into_iter().filter_map(|corner| {
            let to = CORNERS[corner];
            let way = Way::of(sides, to);
            // A border that goes straight on isn't moved along itself, but only outwards.
            let is_moved = match way {
                Way::Outer | Way::Inner => [true, true],
                Way::Upright => [true, false],
                Way::Level => [false, true],
                Way::Through => [false, false],
            };
            let from = [0, 1].map(|axis| {
                if !is_moved[axis] {
                    return at[axis];
                }
                let part = if way == Way::Inner {
                    // It is only at the two sides that meet there, and as wide as they have it all
                    // along. Otherwise a way would close where it comes to a wider one.
                    let side = if axis == 0 { [0, to[1]] } else { [to[0], 0] };
                    i32::from(Wide::is_narrow(sides, side) == Some(true)) * 256
                } else {
                    part[axis]
                };
                let by = self.by[axis + if to[axis] > 0 { 2 } else { 0 }];
                at[axis] - to[axis] * (by * part + 128) / 256
            });
            let is_in = (0..2).all(|axis| (0..size[axis]).contains(&from[axis]));
            is_in.then(|| look(self.only[&way.only(to)], from))
        });
        let seen: Vec<Rgba> = seen.collect();
        let border = seen.iter().find(|it| !self.middle.contains(*it));
        border.or(seen.first()).copied().unwrap_or_else(|| look(self.only[&Sides::ALL], at))
    }
}

/// The part of a tile that a corner has. An uneven one has the larger half on the right.
fn part([w, h]: [i32; 2], corner: usize) -> Area {
    let half = [w / 2, h / 2];
    let is_after = CORNERS[corner].map(|it| it > 0);
    let along = |side: usize| {
        if is_after[side] { (half[side], [w, h][side] - half[side]) } else { (0, half[side]) }
    };
    let ((x, w), (y, h)) = (along(0), along(1));
    Area::new(x, y, w, h)
}

impl TileSet {
    /// The shapes that a terrain has no tile for, but for those that were made for it.
    pub fn missing(&self, terrain: usize) -> Vec<Sides> {
        let Some(it) = self.terrains.get(terrain) else { return Vec::new() };
        let drawn = it.tiles.iter().filter(|(tile, _)| !it.made.contains(tile));
        let drawn: Vec<_> = drawn.map(|(_, sides)| sides.plain()).collect();
        Sides::every().filter(|it| !drawn.contains(it)).collect()
    }

    /// Makes the tiles for them. `picture` is that of the sheet.
    pub fn make_missing(&self, terrain: usize, picture: &Image) -> Result<Made, String> {
        let size = self.tile;
        let [columns, rows] = self.grid([picture.width(), picture.height()]);
        let of = self.terrains.get(terrain).filter(|_| columns > 0).ok_or("there are no tiles")?;
        if size[0] < 2 || size[1] < 2 {
            return Err("the tiles are too small to split into quarters".to_owned());
        }
        let quarters = self.quarters(terrain).map_err(|it| format!("paint {it} first"))?;
        let wide = self.wide(terrain, columns, picture);

        let is_free =
            |tile: u32| !self.is_known(tile) && picture.part(self.place(tile, columns)).is_clear();
        let count = (columns * rows) as u32;
        // They go behind everything that is there.
        let mut next = (0..count).rev().find(|it| !is_free(*it)).map_or(0, |it| it + 1);
        let same = |image: &Image, taken: &BTreeSet<u32>| {
            (0..count).find(|it| {
                !self.is_known(*it)
                    && !taken.contains(it)
                    && picture.part(self.place(*it, columns)) == *image
            })
        };

        let (mut tiles, mut taken) = (Vec::new(), BTreeSet::new());
        let (mut shapes, mut moving) = (BTreeMap::new(), Vec::new());
        for (sides, mut of_it) in quarters {
            if let Some(wide) = &wide {
                // They are looked at all over, and not only in their quarter.
                of_it = CORNERS.map(|to| wide.only[&Way::of(sides, to).only(to)]);
            }
            let animation = |it: &u32| self.moving.get(it);
            let frames = of_it.iter().filter_map(animation).map(|it| it.frames.len()).max();
            let time = of_it.iter().filter_map(animation).map(|it| it.time).max().unwrap_or(100);
            let images: Vec<Image> = (0..frames.unwrap_or(1))
                .map(|at| {
                    let shown = |tile: u32| {
                        self.moving.get(&tile).map_or(tile, |it| {
                            it.frames.get(at % it.frames.len().max(1)).copied().unwrap_or(tile)
                        })
                    };
                    Image::from_fn(size[0], size[1], |to| {
                        if let Some(wide) = &wide {
                            return wide.get(sides, to, size, |tile, [x, y]| {
                                let place = self.place(shown(tile), columns);
                                picture.get([place.x + x, place.y + y])
                            });
                        }
                        let corner = (0..4).find(|it| part(size, *it).has(to)).unwrap_or_default();
                        let place = self.place(shown(of_it[corner]), columns);
                        picture.get([place.x + to[0], place.y + to[1]])
                    })
                })
                .collect();
            // The one that was made for the shape before is drawn over.
            let before = of.made.iter().find(|it| of.tiles.get(it).is_some_and(|it| *it == sides));
            let mut before: Vec<u32> = match before.map(|it| (it, self.moving.get(it))) {
                Some((_, Some(it))) => it.frames.clone(),
                Some((tile, None)) => vec![*tile],
                None => Vec::new(),
            };
            before.retain(|it| *it < count);
            let mut before = before.into_iter();
            let mut frames = Vec::new();
            for image in images {
                // After an undo the marks are gone, and the picture still has the tiles.
                let tile = before.next().or_else(|| same(&image, &taken)).unwrap_or_else(|| {
                    next += 1;
                    next - 1
                });
                taken.insert(tile);
                frames.push(tile);
                tiles.push((tile, image));
            }
            shapes.insert(frames[0], sides);
            moving.extend((frames.len() > 1).then_some(Moving { frames, time }));
        }
        let last = tiles.iter().map(|it| it.0).max().unwrap_or_default();
        let height = self.place(last, columns).bottom() + self.margin;
        if height > MOST_SIDE {
            return Err("the image would be too tall".to_owned());
        }
        Ok(Made { terrain, height: height.max(picture.height()), tiles, shapes, moving })
    }

    /// How borders are moved that leave less than a quarter of a tile between two of them.
    fn wide(&self, terrain: usize, columns: i32, picture: &Image) -> Option<Wide> {
        let of = &self.terrains[terrain];
        let drawn = |sides: Sides| {
            let mut all = of.tiles.iter().filter(|it| !of.made.contains(it.0));
            all.find(|it| it.1.plain() == sides).map(|it| *it.0)
        };
        let part = |tile: u32| picture.part(self.place(tile, columns));
        let ways = [Way::Outer, Way::Upright, Way::Level, Way::Inner, Way::Through];
        let only = ways.iter().flat_map(|way| CORNERS.map(|to| way.only(to)));
        let only: Option<BTreeMap<_, _>> = only.map(|it| Some((it, drawn(it)?))).collect();
        let only = only?;
        let first = only[&Sides::ALL];
        let like = of.like(first).into_iter();
        let frames =
            like.flat_map(|it| self.moving.get(&it).map_or(vec![it], |it| it.frames.clone()));
        let middle: HashSet<Rgba> = frames
            .flat_map(|it| {
                let image = part(it);
                image.area().pixels().map(|at| image.get(at)).collect::<Vec<_>>()
            })
            .collect();
        // How wide the border is in most lines of the tile that has it on that side.
        let across = |to: [i32; 2]| {
            let sides = Sides::from_fn(|it| (0..2).all(|at| to[at] == 0 || it[at] != to[at]));
            let image = part(only[&sides]);
            let axis = usize::from(to[0] == 0);
            let mut lines: Vec<i32> = (0..self.tile[1 - axis])
                .map(|line| {
                    let at = |along: i32| if axis == 0 { [along, line] } else { [line, along] };
                    let line =
                        (0..self.tile[axis]).filter(|it| !middle.contains(&image.get(at(*it))));
                    line.count() as i32
                })
                .collect();
            lines.sort_unstable();
            lines[lines.len() / 2]
        };
        let mut by = [0; 4];
        for axis in [0, 1] {
            let size = self.tile[axis];
            let to = |side: i32| if axis == 0 { [side, 0] } else { [0, side] };
            let both = [across(to(-1)), across(to(1))];
            if size - both[0] - both[1] < size / 4 {
                (by[axis], by[axis + 2]) =
                    ((both[0] - size / 4).max(0), (both[1] - size / 4).max(0));
            }
        }
        (by != [0; 4]).then_some(Wide { by, middle, only })
    }

    /// Whether a tile is said to be anything.
    fn is_known(&self, tile: u32) -> bool {
        self.solid.contains(&tile)
            || self.depth.contains_key(&tile)
            || self.values.contains_key(&tile)
            || self.flags.iter().any(|it| it.tiles.contains(&tile))
            || self.moving.values().any(|it| it.frames.contains(&tile))
            || self.terrains.iter().any(|it| it.tiles.contains_key(&tile))
    }

    /// What has to be painted before the missing tiles can be made, such as `the four inner corners`.
    pub fn lacking(&self, terrain: usize) -> Option<&'static str> {
        self.quarters(terrain).err()
    }

    /// For each shape that is missing, where its quarters come from.
    fn quarters(&self, terrain: usize) -> Result<Vec<(Sides, Quarters)>, &'static str> {
        let Some(of) = self.terrains.get(terrain) else { return Ok(Vec::new()) };
        let drawn: Vec<_> = of.tiles.iter().filter(|it| !of.made.contains(it.0)).collect();
        let mut lacks = BTreeSet::new();
        let mut from = |sides: Sides, corner: usize| {
            let way = Way::of(sides, CORNERS[corner]);
            let fits = |it: &&(&u32, &Sides)| Way::of(*it.1, CORNERS[corner]) == way;
            // The one that is the most like it, so that its halves are of the same tile if they
            // can be.
            let best = drawn.iter().filter(fits).min_by_key(|it| (it.1.far(sides), *it.0));
            if best.is_none() {
                lacks.insert(way);
            }
            best.map_or(0, |it| *it.0)
        };
        let missing = self.missing(terrain).into_iter();
        let all = missing.map(|it| (it, [0, 1, 2, 3].map(|corner| from(it, corner)))).collect();
        if lacks.is_empty() {
            return Ok(all);
        }
        Err(match lacks.into_iter().collect::<Vec<_>>()[..] {
            _ if drawn.is_empty() => "the tiles that are already drawn",
            [Way::Inner] => "the four inner corners",
            _ => "a whole border with its middle and the four inner corners",
        })
    }

    /// Has a terrain have the tiles that were made for it. They are in the way, and have the
    /// flags, that all the others have.
    pub fn take_made(&mut self, made: &Made) {
        let Some(of) = self.terrains.get_mut(made.terrain) else { return };
        for tile in std::mem::take(&mut of.made) {
            of.remove(tile);
            self.moving.remove(&tile);
            self.solid.remove(&tile);
            self.flags.iter_mut().for_each(|it| _ = it.tiles.remove(&tile));
        }
        let drawn: Vec<u32> = of.tiles.keys().copied().collect();
        for (tile, sides) in &made.shapes {
            of.tiles.insert(*tile, *sides);
            of.made.insert(*tile);
        }
        let all = made.shapes.keys().copied();
        for it in &made.moving {
            self.moving.insert(it.frames[0], it.clone());
        }
        let is_solid = |it: &u32| self.solid.contains(it) && !self.platforms.contains(it);
        if !drawn.is_empty() && drawn.iter().all(is_solid) {
            self.solid.extend(all.clone());
        }
        for it in &mut self.flags {
            if !drawn.is_empty() && drawn.iter().all(|tile| it.tiles.contains(tile)) {
                it.tiles.extend(all.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::paint::often::{border, corners};
    use super::*;
    use crate::sprite::CLEAR;

    /// A tile of 8 by 8 with a border where the terrain ends, as it is drawn by hand.
    fn drawn(sides: Sides, [x, y]: [i32; 2]) -> [u8; 4] {
        let towards = |it: i32| i32::from(it > 5) - i32::from(it < 2);
        let to = [towards(x), towards(y)];
        let ends = |to: [i32; 2]| to != [0, 0] && !sides.has(to);
        let is_edge = ends([to[0], 0]) || ends([0, to[1]]) || ends(to);
        if is_edge { [20, 90, 40, 255] } else { [200, 160, 90, 255] }
    }

    /// A sheet that is 8 tiles wide, whose tiles are painted and look like it.
    fn sheet(rows: i32, paint: impl FnOnce(&mut TileSet, [i32; 2])) -> (TileSet, Image) {
        let mut set = TileSet::new("a.png", [8, 8]);
        set.terrains.push(super::super::Terrain::new("path", [0; 4]));
        paint(&mut set, [8, rows]);
        let of = set.terrains[0].tiles.clone();
        let picture = Image::from_fn(64, rows * 8, |[x, y]| {
            let sides = of.get(&((y / 8 * 8 + x / 8) as u32));
            sides.map_or([0; 4], |it| drawn(*it, [x % 8, y % 8]))
        });
        (set, picture)
    }

    /// A border, with the corners that go inwards on the right of it.
    fn full([x, y]: [i32; 2]) -> impl FnOnce(&mut TileSet, [i32; 2]) {
        move |set, grid| {
            border(set, [x, y], grid);
            corners(set, [x + 3, y], grid);
        }
    }

    #[test]
    fn the_rest_is_made_from_a_border_and_its_corners() {
        let (mut set, picture) = sheet(4, full([1, 0]));
        assert_eq!(set.missing(0).len(), 47 - 13);
        set.solid.extend(set.terrains[0].tiles.keys().copied().collect::<Vec<_>>());
        let made = set.make_missing(0, &picture).unwrap();
        assert_eq!(made.tiles.len(), 34);
        // The last that is drawn is in the third row, and four across.
        assert_eq!((made.tiles[0].0, made.height), (20, 8 * 7));
        for (tile, image) in &made.tiles {
            let sides = made.shapes[tile];
            let wanted = Image::from_fn(8, 8, |at| drawn(sides, at));
            assert_eq!(*image, wanted, "{}", sides.name());
        }
        set.take_made(&made);
        let all: BTreeSet<_> = set.terrains[0].tiles.values().map(|it| it.name()).collect();
        assert_eq!(all.len(), 47);
        assert!(set.solid.contains(&53));

        // Made again, they are where they were, and one that was drawn since is not made.
        let mut higher = Image::from_fn(64, made.height, |at| picture.get(at));
        for (tile, image) in &made.tiles {
            let at = set.place(*tile, 8);
            higher.change(at, |to, _| image.get([to[0] - at.x, to[1] - at.y]));
        }
        assert_eq!(set.missing(0).len(), 34);
        set.set_sides(0, 7, Some(Sides::default()));
        let again = set.make_missing(0, &higher).unwrap();
        assert_eq!(again.height, made.height);
        assert_eq!(again.tiles.len(), 33);
        assert!(again.tiles.iter().all(|it| made.shapes.contains_key(&it.0)));

        // After an undo, the tiles that are in the picture still are found.
        let (mut set, _) = sheet(4, full([1, 0]));
        set.terrains[0].made.clear();
        let again = set.make_missing(0, &higher).unwrap();
        assert!(again.tiles.iter().all(|it| it.0 < 56), "nothing is added");
    }

    #[test]
    fn says_what_is_still_to_be_drawn() {
        let (set, picture) = sheet(4, |set, grid| border(set, [0, 0], grid));
        assert_eq!(
            set.make_missing(0, &picture).unwrap_err(),
            "paint the four inner corners first"
        );
        let (mut set, picture) = sheet(4, |set, grid| corners(set, [0, 0], grid));
        let why = set.make_missing(0, &picture).unwrap_err();
        assert_eq!(why, "paint a whole border with its middle and the four inner corners first");
        set.terrains[0].tiles.clear();
        let why = set.make_missing(0, &picture).unwrap_err();
        assert_eq!(why, "paint the tiles that are already drawn first");
    }

    #[test]
    fn what_moves_is_made_moving() {
        let (mut set, mut picture) = sheet(8, full([0, 0]));
        // One of the corners has a second picture, and all others stand still.
        set.moving.insert(3, Moving { frames: vec![3, 30], time: 200 });
        picture.change(set.place(30, 8), |_, _| [9, 9, 9, 255]);
        let made = set.make_missing(0, &picture).unwrap();
        set.take_made(&made);
        let both = Sides::ALL.with([1, 1], false).with([-1, -1], false);
        let tile = set.terrains[0].with_shape(both).unwrap();
        let moving = &set.moving[&tile];
        assert_eq!((moving.frames.len(), moving.time), (2, 200));
        let image = |tile| &made.tiles.iter().find(|it| it.0 == tile).unwrap().1;
        let [first, second] = [0, 1].map(|at| image(moving.frames[at]));
        assert_eq!(first.get([1, 1]), second.get([1, 1]));
        assert_eq!((first.get([7, 7])[0], second.get([7, 7])[0]), (20, 9));
    }

    #[test]
    fn quarters_of_rpg_makers_are_put_together() {
        // What each quarter is in such a sheet, by where a border is.
        let mut set = TileSet::new("a.png", [8, 8]);
        set.terrains.push(super::super::Terrain::new("path", [0; 4]));
        let block = |x: i32, y: i32| {
            let on = |at: i32, most: i32| (if at > 0 { -1 } else { 0 })..=i32::from(at < most);
            let (across, down) = (on(x, 1), on(y, 1));
            Sides::from_fn(|to| across.contains(&to[0]) && down.contains(&to[1]))
        };
        let picture = Image::from_fn(16, 24, |[x, y]| {
            let at = [x % 8, y % 8];
            match (x / 8, y / 8) {
                (0, 0) => drawn(Sides::default(), at),
                (1, 0) => {
                    let sides = CORNERS.iter().fold(Sides::ALL, |all, it| all.with(*it, false));
                    drawn(sides, at)
                }
                (x, y) => drawn(block(x, y - 1), at),
            }
        });
        set.terrains[0].maker = Some(0);
        assert!(set.paint_makers(2));
        let made = set.make_missing(0, &picture).unwrap();
        assert_eq!(made.tiles.len(), 42);
        for (tile, image) in &made.tiles {
            let sides = made.shapes[tile];
            assert_eq!(*image, Image::from_fn(8, 8, |at| drawn(sides, at)), "{}", sides.name());
        }
    }

    #[test]
    fn a_wide_border_still_leaves_room_for_a_way() {
        // Grass takes up 10 of the 16 pixels on each side, as in many a drawn sheet.
        const GRASS: Rgba = [40, 160, 60, 255];
        const EARTH: Rgba = [140, 110, 80, 255];
        let (mut set, _) = sheet(3, full([0, 0]));
        set.tile = [16, 16];
        let tiles = set.terrains[0].tiles.clone();
        let columns = 8;
        let picture = |wide: i32| {
            Image::from_fn(columns * 16, 48, |[x, y]| {
                let tile = (y / 16 * columns + x / 16) as u32;
                let Some(sides) = tiles.get(&tile) else { return CLEAR };
                let to = [x % 16, y % 16].map(|it| if it < wide { -1 } else { 0 });
                let far = [x % 16, y % 16].map(|it| if it >= 16 - wide { 1 } else { 0 });
                let is_grass = [to[0], far[0]].into_iter().any(|x| {
                    [to[1], far[1]].into_iter().any(|y| {
                        x != 0 && !sides.has([x, 0])
                            || y != 0 && !sides.has([0, y])
                            || x != 0 && y != 0 && !sides.has([x, y])
                    })
                });
                if is_grass { GRASS } else { EARTH }
            })
        };
        let made = set.make_missing(0, &picture(10)).unwrap();
        let of = |names: &str| {
            let sides = Sides::named(names);
            let tile = made.shapes.iter().find(|it| *it.1 == sides).unwrap().0;
            &made.tiles.iter().find(|it| it.0 == *tile).unwrap().1
        };
        let row = |names: &str, y: i32| -> String {
            (0..16).map(|x| if of(names).get([x, y]) == EARTH { '#' } else { '.' }).collect()
        };
        // Up and down, and the same where it turns and where it ends.
        assert_eq!(row("n s", 0), "....########....");
        assert_eq!(row("n s", 9), "....########....");
        assert_eq!(row("n e", 0), "....########....");
        assert_eq!(row("n", 0), "....########....");
        assert_eq!(row("n", 15), "................");
        assert_eq!(row("", 8), "....########....");
        assert_eq!(row("e w", 3), "................");
        assert_eq!(row("e w", 4), "################");
        // Where a way comes to an edge that was drawn, it is as wide as either of them there.
        let upper = "n e se s sw w";
        assert_eq!(row(upper, 0), "....########....");
        assert_eq!(row(upper, 15), "################");
        let edge: String =
            (0..16).map(|y| if of(upper).get([0, y]) == EARTH { '#' } else { '.' }).collect();
        assert_eq!(edge, "..........######", "as the edge beside it, which was drawn");

        // However wide it is, there are no holes in them.
        let made = set.make_missing(0, &picture(14)).unwrap();
        let sides = Sides::named("e w");
        let tile = made.shapes.iter().find(|it| *it.1 == sides).unwrap().0;
        let image = &made.tiles.iter().find(|it| it.0 == *tile).unwrap().1;
        for at in image.area().pixels() {
            let is_way = (4..12).contains(&at[1]);
            assert_eq!(image.get(at), if is_way { EARTH } else { GRASS }, "{at:?}");
        }
        // One that comes from the left to one that goes up and down is open until it is there.
        let sides = Sides::named("n ne e se s w");
        let tile = made.shapes.iter().find(|it| *it.1 == sides).unwrap().0;
        let image = &made.tiles.iter().find(|it| it.0 == *tile).unwrap().1;
        assert!((0..16).all(|x| (4..12).all(|y| image.get([x, y]) == EARTH)));
        for it in made.tiles {
            assert!(it.1.area().pixels().all(|at| it.1.get(at) != CLEAR));
        }
    }
}
