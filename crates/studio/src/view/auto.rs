//! The part of the page of a sheet that is about tiles that find their own edges: what they are
//! painted with, which shapes there are, and a place to try them.

use rune::{
    Color, Cursor, Drag, El, Icon, ImageFilter, Phase, PointerButton, Shape, Tx, col, el, row, text,
};
use studio_core::map::{CELLS, Sides, Terrain};
use studio_core::sprite::Area;

use super::marks::over;
use super::sprite::{Number, number, one_of, srgb};
use super::tiles::{Named, adds, named, part, tile_picture, words};
use crate::app::App;
use crate::parts::line;
use crate::theme::*;
use crate::tiles::{Painter, TRIAL, TilesEditor, trial_cell};

/// Draws a shape: what goes on, and a border where it ends. `strong` is how much it is seen.
fn sketch(shape: Shape, [x, y, w, h]: [f32; 4], sides: Sides, color: Color, strong: f32) -> Shape {
    let deep = [(w * 0.24).max(1.5), (h * 0.24).max(1.5)];
    let mut shape = shape.rect([x, y, w, h], color.alpha(0.3 * strong));
    let edge = color.alpha(0.85 * strong);
    let has = |to| sides.has(to);
    // The borders on the left and right go all the way, and those between them don't lie on them.
    let (left, right) = (!has([-1, 0]), !has([1, 0]));
    let from = x + if left { deep[0] } else { 0.0 };
    let to = x + w - if right { deep[0] } else { 0.0 };
    if left {
        shape = shape.rect([x, y, deep[0], h], edge);
    }
    if right {
        shape = shape.rect([x + w - deep[0], y, deep[0], h], edge);
    }
    for (side, top) in [(-1, y), (1, y + h - deep[1])] {
        if !has([0, side]) {
            shape = shape.rect([from, top, to - from, deep[1]], edge);
            continue;
        }
        for (across, corner) in [(-1, x), (1, x + w - deep[0])] {
            if has([across, 0]) && !has([across, side]) {
                shape = shape.rect([corner, top, deep[0], deep[1]], edge);
            }
        }
    }
    shape
}

/// How large a tile is in the picture of what to paint.
const EXAMPLE: f32 = 32.0;

/// What to paint: a pond with its edges, and beside it the four corners that go inwards.
fn example(color: Color, look: &Look) -> El {
    // Which cells are painted, 3 for each tile.
    const PAINTED: [&str; 9] = [
        ".........######",
        ".#######.######",
        ".#######.##..##",
        ".#######.##..##",
        ".#######.######",
        ".#######.######",
        ".#######.......",
        ".#######.......",
        "...............",
    ];
    let one = EXAMPLE / CELLS as f32;
    let is_on = |[x, y]: [i32; 2]| PAINTED[y as usize].as_bytes()[x as usize] == b'#';
    let mut shape = Shape::new();
    for tile in Area::new(0, 0, 5, 3).pixels().filter(|it| it[0] < 3 || it[1] < 2) {
        let from = tile.map(|it| it * CELLS);
        let sides = Sides::from_fn(|to| is_on([from[0] + 1 + to[0], from[1] + 1 + to[1]]));
        let [x, y] = tile.map(|it| it as f32 * EXAMPLE);
        shape = sketch(shape, [x, y, EXAMPLE - 1.0, EXAMPLE - 1.0], sides, look.ink, 0.35);
        for cell in Area::new(from[0], from[1], CELLS, CELLS).pixels().filter(|it| is_on(*it)) {
            let [x, y] = cell.map(|it| it as f32 * one);
            shape = shape.rect([x, y, one, one], color.alpha(0.6));
        }
    }
    let picture = el()
        .key("paint-example")
        .role("image")
        .label("A border and its four inner corners, painted inside their edges")
        .size(5.0 * EXAMPLE, 3.0 * EXAMPLE)
        .child(over(shape));
    row().w_full().justify_center().py(3.0).child(picture)
}

/// What a terrain is painted with, and what is to be painted while that isn't enough.
fn paint(app: &App, terrain: Option<&Terrain>, lacks: bool, look: &Look) -> El {
    let tool = |(it, name, image, key): &(Painter, &'static str, &'static Icon, char)| {
        let it = *it;
        one_of(look, name, image, name, app.map_art.painter == it, move |app, _| {
            app.map_art.painter = it;
        })
        .help_keys([key.to_uppercase().to_string()])
    };
    let how = match app.map_art.painter {
        Painter::Brush => {
            "Paint over the tiles in the image and leave out their edges. Each tile needs its \
             center painted. Right-click to erase."
        }
        Painter::Eraser => "Erase the sides and corners where a tile has an edge.",
        Painter::Rectangle => {
            "Drag over the tiles in the image and leave out their edges. Each tile needs its \
             center painted. Right-click to erase."
        }
        Painter::Fill => {
            "Click tiles that have no edges. If there are several, they are used at random. \
             Right-click to erase."
        }
    };
    let color = terrain.map_or(look.blue.ink, |it| srgb(it.color));
    part(look, "Paint")
        .child(row().key("painters").gap(3.0).children(Painter::ALL.iter().map(tool)))
        .child(words(look, how))
        .children(lacks.then(|| example(color, look)))
}

/// Which of the 47 shapes there are, and what makes the others.
fn shapes(editor: &TilesEditor, at: usize, terrain: &Terrain, look: &Look) -> El {
    let missing = editor.document.set().missing(at).len();
    let count = terrain.made.iter().filter(|it| terrain.tiles.contains_key(it)).count();
    let size = [INNER, INNER / 3.0];
    let one = INNER / 12.0;
    let mut marks = Shape::new();
    for (at, sides) in Sides::chart() {
        let place = at.map(|it| it as f32 * one);
        if terrain.with_shape(sides).is_none() {
            let place = [place[0] + 0.5, place[1] + 0.5, one - 1.0, one - 1.0];
            marks = sketch(marks, place, sides, look.ink, 0.3);
        }
    }
    let seen = editor.trial.chart.as_ref().map(|it| {
        el().absolute(0.0, 0.0).size(size[0], size[1]).pixels(it).image_filter(ImageFilter::Nearest)
    });
    let chart = el()
        .key("shapes-chart")
        .role("image")
        .label(format!("{} of 47 shapes", 47 - missing + count))
        .size(size[0], size[1])
        .radius(4.0)
        .clip_rounded(4.0)
        .children(seen)
        .child(over(marks));
    let lacks = editor.document.set().lacking(at);
    let how = match (missing, count, lacks) {
        (0, ..) => "All 47 shapes are painted.".to_owned(),
        (_, _, Some(lacks)) => format!(
            "{} of 47 shapes are painted, and the others use the closest one. To generate them, \
             paint {lacks} too.",
            47 - missing
        ),
        (_, 0, _) => format!(
            "{} of 47 shapes are painted. The others use the closest one, or can be generated from \
             these and added to the image.",
            47 - missing
        ),
        _ => {
            format!("{count} of the 47 are generated. Regenerate them after you change the others.")
        }
    };
    let name = match (missing, count) {
        _ if lacks.is_some() => None,
        (0, _) => None,
        (_, 0) => Some(format!("Generate the Other {missing}")),
        _ => Some("Regenerate".to_owned()),
    };
    let make = name.map(|name| {
        let button = row()
            .key("make-tiles")
            .role("button")
            .focusable(true)
            .label(name.clone())
            .w_full()
            .h(28.0)
            .center()
            .child(text(name).font(SMALL).color(look.ink))
            .on_press(|app: &mut App| app.make_auto_tiles());
        look.raise(button, CONTROL)
    });
    col().w_full().gap(8.0).child(chart).children(make).child(words(look, how))
}

/// How wide what is in the column is.
pub const INNER: f32 = 216.0;

/// Where the terrain is drawn to see how it looks, as wide as there is room.
pub fn tried(editor: &TilesEditor, wide: f32, look: &Look) -> El {
    let [columns, rows] = TRIAL;
    let one = (wide / columns as f32).floor();
    let cell = trial_cell(editor.document.set().tile);
    let tall = one * cell[1] as f32 / cell[0] as f32;
    let size = [one * columns as f32, tall * rows as f32];
    let seen = editor.trial.seen.as_ref().map(|it| {
        el().absolute(0.0, 0.0).size(size[0], size[1]).pixels(it).image_filter(ImageFilter::Nearest)
    });
    let stage = el()
        .key("trial")
        .role("image")
        .label("Test Area")
        .size(size[0], size[1])
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(look.block)
        .cursor(Cursor::Crosshair)
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let is_other = tx.button() == PointerButton::Secondary;
            let at = [(drag.x / one).floor() as i32, (drag.y / tall).floor() as i32];
            app.change_tiles(|editor, _, _| match drag.phase {
                Phase::Down => editor.trial.begin(at, is_other),
                Phase::Up => editor.trial.brush = None,
                _ => editor.trial.go_over(at),
            });
        })
        .children(seen);
    col()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(stage)
        .child(words(look, "Click or drag to draw. Click again to erase."))
}

/// The tile that stands for all of them, and how another one is chosen.
fn face(editor: &TilesEditor, terrain: &Terrain, look: &Look) -> El {
    let is_picking = editor.is_picking;
    let large = editor.document.set().tile;
    let zoom = FACE / large[0].max(large[1]).max(1) as f32;
    let picture = terrain.face().and_then(|it| tile_picture(editor, it, zoom));
    let picture = el()
        .key("face")
        .role("image")
        .label("Thumbnail Tile")
        .size(FACE, FACE)
        .radius(5.0)
        .clip_rounded(5.0)
        .fill(look.block)
        .center()
        .children(picture);
    let button = |key: &'static str, name: &'static str, is_on: bool| {
        let it = row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(name)
            .checked(is_on)
            .h(24.0)
            .px(9.0)
            .center()
            .child(text(name).font(SMALL).color(if is_on { look.blue.ink } else { look.ink }));
        look.raise(it, 6.0)
    };
    let choose = button("choose-face", if is_picking { "Cancel" } else { "Choose…" }, is_picking)
        .on_press(|app: &mut App| {
            app.change_tiles(|it, _, _| it.is_picking = !it.is_picking);
        });
    let back = terrain.shown.is_some().then(|| {
        button("middle-face", "Use Middle Tile", false).on_press(|app: &mut App| {
            app.change_tiles(|it, _, _| {
                let at = it.terrain;
                it.document.edit("Thumbnail", |set| set.terrains[at].shown = None);
            });
        })
    });
    let about = if is_picking {
        "Click a tile in the image."
    } else {
        "Shown at the pointer and in the tile list."
    };
    let buttons = row().gap(6.0).child(choose).children(back);
    let beside = col().grow(1.0).w(0.0).gap(5.0).child(words(look, about)).child(buttons);
    part(look, "Thumbnail")
        .child(row().w_full().gap(10.0).items_start().pl(2.0).child(picture).child(beside))
}

/// How large that is seen.
const FACE: f32 = 48.0;

/// The others that a terrain goes on into.
fn joins(all: &[Terrain], at: usize, look: &Look) -> El {
    let taken = &all[at].joins;
    let chip = |it: &Terrain| {
        let (name, is_on) = (it.name.clone(), taken.contains(&it.name));
        let chip = row()
            .key(format!("joins {name}"))
            .role("checkbox")
            .focusable(true)
            .label(name.clone())
            .checked(is_on)
            .h(24.0)
            .px(7.0)
            .gap(6.0)
            .items_center()
            .radius(6.0)
            .child(el().size(9.0, 9.0).radius(3.0).fill(srgb(it.color)))
            .child(text(name.clone()).font(SMALL).color(if is_on { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| {
                let name = name.clone();
                app.change_tiles(|it, _, _| {
                    let at = it.terrain;
                    it.document.edit("Connects To", |set| {
                        let joins = &mut set.terrains[at].joins;
                        if joins.contains(&name) {
                            joins.retain(|it| *it != name);
                        } else {
                            joins.push(name);
                        }
                    });
                });
            });
        if is_on { look.raise(chip, 6.0) } else { chip.hover(look.hover) }
    };
    let others = all.iter().enumerate().filter(|it| it.0 != at).map(|it| chip(it.1));
    part(look, "Connects to")
        .child(words(look, "Draws no edge where it meets these, such as a path and its bridge."))
        .child(row().w_full().flex_wrap().gap(3.0).children(others))
}

pub fn terrains(app: &App, editor: &TilesEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let set = editor.document.set();
    let entry = |(at, it): (usize, &Terrain)| {
        let (kind, is_taken) = ("terrain", editor.terrain == at);
        let it =
            Named { kind, at, name: &it.name, color: it.color, count: it.tiles.len(), is_taken };
        named(
            app,
            look,
            &it,
            |it, at| (it.terrain, it.is_picking) = (at, false),
            |set, at, name| set.rename_terrain(at, name),
            |it, at| it.document.delete_terrain(at),
            layer,
        )
    };
    let terrain = set.terrains.get(editor.terrain);
    let list = part(look, "Auto tiles")
        .child(words(look, "Tiles that pick their own edges, such as water or a path."))
        .child(col().w_full().gap(1.0).children(set.terrains.iter().enumerate().map(entry)))
        .child(adds(look, "terrain", "New Auto Tiles", |it| {
            it.terrain = it.document.add_terrain();
            (it.terrain, it.document.set().terrains[it.terrain].name.clone())
        }));
    let lacks = terrain.is_none() || set.lacking(editor.terrain).is_some();
    let paint = paint(app, terrain, lacks, look);
    let all = col().w_full().child(list).child(paint);
    let Some(terrain) = terrain.filter(|it| !it.tiles.is_empty()) else { return all };
    let like = editor.chosen.map(|it| (it, terrain.like(it))).filter(|it| it.1.len() > 1);
    let often = like.map(|(tile, like)| {
        let it = Number {
            key: "tile-often",
            name: "Probability",
            value: terrain.often(tile) as i32,
            range: [1, 100],
            wide: 62.0,
            unit: "×",
        };
        let field = number(app, look, it, move |app, value| {
            app.change_tiles(|it, _, _| {
                let at = it.terrain;
                it.document.edit("Probability", |set| {
                    let often = &mut set.terrains[at].often;
                    if value > 1 {
                        often.insert(tile, value as u32);
                    } else {
                        often.remove(&tile);
                    }
                });
            });
        });
        let of: u32 = like.iter().map(|it| terrain.often(*it)).sum();
        let part_of = 100.0 * terrain.often(tile) as f32 / of.max(1) as f32;
        part(look, "Probability")
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(line(&format!("Tile {tile}"), SMALL, look.soft).pl(2.0).grow(1.0))
                    .child(field),
            )
            .child(words(
                look,
                format!(
                    "{} tiles share this shape. This one is used {part_of:.0}% of the time.",
                    like.len()
                ),
            ))
    });
    // It is larger in the preview, if that is seen.
    let is_here = !terrain.tiles.is_empty() && !app.art.is_previewed;
    let drawn = is_here.then(|| part(look, "Test").child(tried(editor, INNER, look)));
    all.children(drawn)
        .child(part(look, "Shapes").child(shapes(editor, editor.terrain, terrain, look)))
        .child(face(editor, terrain, look))
        .children(often)
        .children((set.terrains.len() > 1).then(|| joins(&set.terrains, editor.terrain, look)))
}
