//! Draws a map, or a part of it.

use std::collections::BTreeMap;

use super::model::{Cell, Map, MapLayer, NO_TINT};
use super::tiles::TileSet;
use crate::sprite::{Area, Image, Rgba};

/// A sheet with its picture.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// What is known of its tiles.
    pub set: TileSet,
    /// The picture that they are in.
    pub picture: Image,
}

/// Why a sheet can't be shown.
pub type SheetError = String;

/// The sheets of a map, by the paths that its layers have.
pub type Sheets = BTreeMap<String, Result<Sheet, SheetError>>;

impl Sheet {
    /// How many tiles there are across and down.
    pub fn grid(&self) -> [i32; 2] {
        self.set.grid([self.picture.width(), self.picture.height()])
    }

    /// How many tiles there are.
    pub fn count(&self) -> u32 {
        let [across, down] = self.grid();
        (across * down) as u32
    }

    /// Where a tile is in the picture, if there is such a one.
    pub fn place(&self, tile: u32) -> Option<Area> {
        (tile < self.count()).then(|| self.set.place(tile, self.grid()[0]))
    }
}

/// The pixels of an area of a map, in tiles: red, green, blue and alpha of each. Only every so
/// many pixels are looked at, for a map that is seen from far away. `milliseconds` is how long
/// its tiles have moved.
pub fn draw(
    map: &Map,
    sheets: &Sheets,
    area: Area,
    step: i32,
    milliseconds: u64,
) -> ([i32; 2], Vec<u8>) {
    let [tw, th] = map.tile;
    let size = [area.w * tw / step, area.h * th / step].map(|it| it.max(1));
    let mut out = vec![0_u8; (size[0] * size[1] * 4) as usize];
    let seen = |it: &&MapLayer| it.is_visible && it.opacity > 0;
    let sheet = |it: &MapLayer| sheets.get(it.tiles()?)?.as_ref().ok();
    let layers: Vec<_> =
        map.layers.iter().filter(seen).filter_map(|it| Some((it, sheet(it)?))).collect();
    // What stands comes from the back to the front, over what lies flat, and under the layers
    // that are over the last one with something standing. A game does the same.
    let stands = |it: &(&MapLayer, &Sheet)| {
        let foot = |at| it.1.set.depth.contains_key(&it.0.cell(at).tile()?).then_some(());
        !it.1.set.depth.is_empty() && map.area().pixels().any(|at| foot(at).is_some())
    };
    let among = layers.iter().rposition(stands).map_or(0, |it| it + 1);
    let mut standing = Vec::new();
    let mut draw = |layer: &MapLayer, sheet: &Sheet, [x, y]: [i32; 2], tile: u32| {
        let Some(place) = sheet.place(sheet.set.shown(tile, milliseconds)) else { return };
        let [w, h] = sheet.set.tile;
        let corner = [(x - area.x) * tw, (y - area.y + 1) * th - h];
        let turn = layer.cell([x, y]).turn();
        put(&mut out, size, corner, step, [w, h], (layer.opacity, layer.tint), |at| {
            let [x, y] = turn.source(at, [w, h]);
            sheet.picture.get([place.x + x, place.y + y])
        });
    };
    for (at, (layer, sheet)) in layers.iter().enumerate() {
        if at == among {
            standing.sort_by_key(|it: &(i32, usize, _, _)| it.0);
            for (_, layer, at, tile) in standing.drain(..) {
                let (layer, sheet) = layers[layer];
                draw(layer, sheet, at, tile);
            }
        }
        // A tile that is larger than its place stands on the bottom of it, and goes over those
        // above and to the right.
        let more = [0, 1].map(|side| (sheet.set.tile[side] - 1) / map.tile[side]);
        for y in area.y..area.bottom() + more[1] {
            for x in area.x - more[0]..area.right() {
                let Some(tile) = layer.cell([x, y]).tile() else { continue };
                match sheet.set.depth.get(&tile).filter(|_| at < among) {
                    Some(foot) => standing.push(((y + 1) * th + foot, at, [x, y], tile)),
                    None => draw(layer, sheet, [x, y], tile),
                }
            }
        }
    }
    standing.sort_by_key(|it| it.0);
    for (_, layer, at, tile) in standing {
        let (layer, sheet) = layers[layer];
        draw(layer, sheet, at, tile);
    }
    (size, out)
}

/// Lays a tile over what is there.
fn put(
    out: &mut [u8],
    [wide, tall]: [i32; 2],
    corner: [i32; 2],
    step: i32,
    [w, h]: [i32; 2],
    (opacity, tint): (u8, Rgba),
    pixel: impl Fn([i32; 2]) -> [u8; 4],
) {
    // The first place that is looked at which is on the tile, and the first after it.
    let first = |at: i32| at.div_euclid(step) + i32::from(at.rem_euclid(step) > 0);
    let across = first(corner[0]).max(0)..first(corner[0] + w).min(wide);
    for y in first(corner[1]).max(0)..first(corner[1] + h).min(tall) {
        for x in across.clone() {
            let mut of_tile = pixel([x * step - corner[0], y * step - corner[1]]);
            if tint != NO_TINT {
                let part = |side: usize| u32::from(of_tile[side]) * u32::from(tint[side]) / 255;
                of_tile = std::array::from_fn(|side| part(side) as u8);
            }
            let [r, g, b, a] = of_tile;
            let alpha = u32::from(a) * u32::from(opacity) / 255;
            if alpha == 0 {
                continue;
            }
            let at = ((y * wide + x) * 4) as usize;
            let under = &mut out[at..at + 4];
            if alpha == 255 || under[3] == 0 {
                under.copy_from_slice(&[r, g, b, alpha as u8]);
                continue;
            }
            let below = u32::from(under[3]) * (255 - alpha) / 255;
            let sum = alpha + below;
            for (it, over) in under.iter_mut().zip([r, g, b]) {
                *it = ((u32::from(over) * alpha + u32::from(*it) * below) / sum) as u8;
            }
            under[3] = sum as u8;
        }
    }
}

/// A tile by itself, as it is turned.
pub fn tile_image(sheet: &Sheet, cell: Cell) -> Option<Image> {
    let place = sheet.place(cell.tile()?)?;
    let turn = cell.turn();
    Some(Image::from_fn(place.w, place.h, |at| {
        let [x, y] = turn.source(at, [place.w, place.h]);
        sheet.picture.get([place.x + x, place.y + y])
    }))
}

#[cfg(test)]
mod tests {
    use super::super::model::{Collision, Content, Turn};
    use super::super::tiles::Moving;
    use super::*;

    /// Two tiles of 2 by 2, whose red says which pixel it is.
    fn sheets() -> Sheets {
        let picture = Image::from_fn(4, 2, |[x, y]| [(y * 4 + x + 1) as u8, 0, 0, 255]);
        let sheet = Sheet { set: TileSet::new("a.png", [2, 2]), picture };
        [("a.tiles".to_owned(), Ok(sheet))].into_iter().collect()
    }

    #[test]
    fn says_what_is_in_the_way_as_a_game_does() {
        let mut sheets = sheets();
        if let Some(Ok(sheet)) = sheets.get_mut("a.tiles") {
            sheet.set.solid.insert(1);
        }
        let mut map = Map::new([3, 1], [2, 2]);
        for (name, collision) in [("Ground", Collision::Tiles), ("Bridge", Collision::Open)] {
            let mut layer = map.tile_layer(name, "a.tiles");
            if let Content::Tiles { collision: it, .. } = &mut layer.content {
                *it = collision;
            }
            map.layers.push(layer);
        }
        map.layers[0].set([0, 0], Cell::new(0));
        map.layers[0].set([1, 0], Cell::new(1));
        map.layers[0].set([2, 0], Cell::new(1));
        map.layers[1].set([2, 0], Cell::new(0));
        let is_solid = [-1, 0, 1, 2, 3].map(|x| !map.blockers(&sheets, [x, 0]).is_empty());
        assert_eq!(is_solid, [false, false, true, false, false]);
    }

    #[test]
    fn reads_a_sheet_beside_a_map_or_says_what_is_missing() {
        let folder = std::env::temp_dir().join(format!("lumen-sheet-{}", std::process::id()));
        let tiles = folder.join("tiles");
        std::fs::create_dir_all(&tiles).expect("a folder");
        std::fs::create_dir_all(folder.join("maps")).expect("another");
        let read = || Sheet::read(&folder.join("maps"), "../tiles/a.tiles");
        assert_eq!(read().unwrap_err(), "there is no `../tiles/a.tiles`");
        let text = TileSet::new("a.png", [2, 2]).write();
        std::fs::write(tiles.join("a.tiles"), text).expect("the sheet is written");
        assert_eq!(read().unwrap_err(), "there is no `a.png`");
        let png = crate::sprite::png(&Image::new(4, 2)).expect("a picture");
        std::fs::write(tiles.join("a.png"), png).expect("it is written");
        assert_eq!(read().map(|it| it.count()), Ok(2));
        std::fs::write(tiles.join("a.tiles"), "{").expect("it is broken");
        assert!(read().unwrap_err().starts_with("can't read `../tiles/a.tiles`: "));
        std::fs::remove_dir_all(folder).expect("it is gone");
    }

    fn reds((size, bytes): ([i32; 2], Vec<u8>)) -> Vec<Vec<u8>> {
        let reds: Vec<u8> = bytes.as_chunks::<4>().0.iter().map(|it| it[0]).collect();
        reds.chunks(size[0] as usize).map(<[u8]>::to_vec).collect()
    }

    #[test]
    fn tiles_are_where_they_are_put() {
        let mut map = Map::new([2, 2], [2, 2]);
        let mut layer = map.tile_layer("a", "a.tiles");
        layer.set([0, 0], Cell::new(1));
        layer.set([1, 1], Cell::new(0).turned(Turn { x: true, ..Turn::default() }));
        // The sheet has no such tile.
        layer.set([1, 0], Cell::new(7));
        map.layers.push(layer);
        let all = reds(draw(&map, &sheets(), map.area(), 1, 0));
        assert_eq!(all, [[3, 4, 0, 0], [7, 8, 0, 0], [0, 0, 2, 1], [0, 0, 6, 5]]);
        let part = reds(draw(&map, &sheets(), Area::new(1, 1, 1, 1), 1, 0));
        assert_eq!(part, [[2, 1], [6, 5]]);
        assert_eq!(reds(draw(&map, &sheets(), map.area(), 2, 0)), [[3, 0], [0, 2]]);
        map.layers[0].is_visible = false;
        assert_eq!(reds(draw(&map, &sheets(), map.area(), 2, 0)), [[0, 0], [0, 0]]);
    }

    #[test]
    fn a_layer_is_tinted() {
        let mut map = Map::new([1, 1], [2, 2]);
        let mut layer = map.tile_layer("a", "a.tiles");
        (layer.tint, layer.parallax) = ([128, 0, 255, 255], [50, 125]);
        layer.set([0, 0], Cell::new(1));
        map.layers.push(layer);
        assert_eq!(reds(draw(&map, &sheets(), map.area(), 1, 0)), [[1, 2], [3, 4]]);
        let text = map.write();
        assert!(text.contains(r##""tint": "#8000ff""##) && text.contains("[0.5, 1.25]"));
        assert_eq!(Map::read(&text), Ok(map));
    }

    #[test]
    fn layers_are_seen_through_and_tiles_move() {
        let mut map = Map::new([1, 1], [2, 2]);
        for opacity in [255, 127] {
            let mut layer = map.tile_layer("a", "a.tiles");
            layer.opacity = opacity;
            layer.set([0, 0], Cell::new(u32::from(opacity < 255)));
            map.layers.push(layer);
        }
        let mut sheets = sheets();
        assert_eq!(reds(draw(&map, &sheets, map.area(), 1, 0)), [[1, 2], [5, 6]]);
        if let Some(Ok(sheet)) = sheets.get_mut("a.tiles") {
            sheet.set.moving.insert(0, Moving { frames: vec![0, 1], time: 50 });
        }
        assert_eq!(reds(draw(&map, &sheets, map.area(), 1, 60)), [[3, 4], [7, 8]]);
    }

    #[test]
    fn large_tiles_stand_on_their_place() {
        let mut map = Map::new([3, 3], [1, 1]);
        let mut layer = map.tile_layer("a", "a.tiles");
        layer.set([0, 2], Cell::new(0));
        map.layers.push(layer);
        let all = reds(draw(&map, &sheets(), map.area(), 1, 0));
        assert_eq!(all, [[0, 0, 0], [1, 2, 0], [5, 6, 0]]);
        // Wherever somebody looks, and also where only a part of it is.
        assert_eq!(reds(draw(&map, &sheets(), Area::new(1, 1, 1, 1), 1, 0)), [[2]]);
    }

    #[test]
    fn what_stands_is_drawn_from_the_back() {
        // A crown on the upper layer is behind the trunk that stands further down on the lower.
        let mut sheets = sheets();
        let Ok(sheet) = sheets.values_mut().next().unwrap() else { unreachable!() };
        sheet.set.depth.extend([(0, 0), (1, 2)]);
        let path = sheets.keys().next().unwrap().clone();
        let mut map = Map::new([1, 2], [2, 2]);
        let (mut low, mut high) = (map.tile_layer("a", &path), map.tile_layer("b", &path));
        low.set([0, 0], Cell::new(1));
        high.set([0, 0], Cell::new(0));
        map.layers = vec![low, high];
        let drawn = |map: &Map, sheets: &Sheets| draw(map, sheets, map.area(), 1, 0).1;
        let seen = drawn(&map, &sheets);
        map.layers.swap(0, 1);
        assert_eq!(drawn(&map, &sheets), seen, "the order of the layers doesn't matter");
        let Ok(sheet) = sheets.values_mut().next().unwrap() else { unreachable!() };
        sheet.set.depth.clear();
        assert_eq!(drawn(&map, &sheets), seen);
        map.layers.swap(0, 1);
        assert_ne!(drawn(&map, &sheets), seen);
    }
}
