//! The page of a sheet: which of its tiles are in the way, which find their own edges, which
//! move, and what else is to be known of them.

use std::time::Duration;

use rune::{
    Color, Cursor, Cx, Drag, El, ImageFilter, LineCap, Phase, PointerButton, PointerEvent,
    PointerPress, ScrollFade, ScrollSpec, Shape, Tx, col, el, icon, row, text,
};
use rune_kit::{MenuItem, ScrollBar, context_menu};
use studio_core::map::{CELLS, Flag, MOST_CORNERS, Ready, TileSet, TileShape};
use studio_core::sprite::{Area, Rgba};

use super::auto;
use super::field::field;
use super::map::grip;
use super::map::{act_button, values};
use super::marks::{blocker, over, seen_line};
use super::sprite::{FIELD, Number, bar, divider, number, srgb};
use super::viewport::{self, Sight};
use crate::app::App;
use crate::camera::Camera;
use crate::commands::Command;
use crate::icons;
use crate::map_act::MapAct;
use crate::maps::{Listed, MapArt};
use crate::pages::on_page;
use crate::parts::{Off, line, told};
use crate::saving::Work;
use crate::theme::*;
use crate::tiles::{Mark, Marking, Painter, TilesEditor};
use crate::view::keys::roams;

const PAD: f32 = 10.0;
const WIDE: f32 = auto::INNER + 2.0 * PAD + 1.0;
/// From when on tiles have lines between them.
const GRID_FROM: f32 = 7.0;

pub fn page(
    app: &App,
    editor: &TilesEditor,
    camera: &Camera,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let middle = match &editor.picture {
        Ok(_) => canvas(app, editor, camera, look, cx),
        Err(why) => {
            let empty = look.empty(&icons::PICTURE, "No image", why);
            col().key("no-picture").w_full().h_full().center().child(empty)
        }
    };
    col()
        .key("tiles-page")
        .w_full()
        .h_full()
        .children(editor.upkeep().bar.as_ref().map(|it| bar(it, look)))
        .child(options(app, look))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(side(app, editor, look, layer))
                .child(el().key("canvas-room").grow(1.0).w(0.0).h_full().child(middle)),
        )
        .child(status(app, editor, look))
}

/// Whether the tiles are drawn, or it is said what they are. It is in the same place for both.
pub fn modes(app: &App, look: &Look) -> El {
    let is_drawing = app.is_drawing_tiles() == Some(true);
    let mode = |(name, command, is_it): (&'static str, Command, bool)| {
        let it = row()
            .key(format!("mode {name}"))
            .role("tab")
            .focusable(true)
            .label(command.title())
            .a11y_selected(is_it)
            .help(command.title())
            .h(24.0)
            .px(10.0)
            .items_center()
            .radius(6.0)
            .child(text(name).font(SMALL).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| match command {
                Command::DrawTiles => app.draw_tiles(),
                _ => app.set_up_tiles(),
            });
        if is_it { look.raise(it, 6.0) } else { it.hover(look.hover) }
    };
    roams(row().key("tile-modes"))
        .role("tablist")
        .label("Tileset mode")
        .gap(2.0)
        .children([
            mode(("Draw", Command::DrawTiles, is_drawing)),
            mode(("Set Up", Command::SetUpTiles, !is_drawing)),
        ])
        .shrink_by(0.0)
}

fn options(app: &App, look: &Look) -> El {
    // Each is as wide as its name, so that all of them fit beside the buttons.
    let mark = |(mark, name, key): &(Mark, &'static str, char)| {
        let (mark, is_it) = (*mark, *mark == app.map_art.mark);
        let it = row()
            .key(format!("mark {name}"))
            .role("tab")
            .focusable(true)
            .label(*name)
            .a11y_selected(is_it)
            .help(*name)
            .help_keys([key.to_string()])
            .h(24.0)
            .px(8.0)
            .items_center()
            .radius(6.0)
            .child(text(*name).font(SMALL).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| app.map_art.mark = mark);
        if is_it { look.raise(it, 6.0) } else { it.hover(look.hover) }
    };
    let marks = roams(row().key("marks"))
        .role("tablist")
        .label("Tile properties")
        .gap(2.0)
        .children(Mark::ALL.iter().map(mark));
    let right = row()
        .key("options-right")
        .items_center()
        .child(
            look.icon_button("save", &icons::SAVE, "Save", |app, _| app.save_shown())
                .help_keys(Command::Save.keys())
                .off(!app.is_changed()),
        )
        .child(act_button(app, look, "undo", MapAct::Undo, false))
        .child(act_button(app, look, "redo", MapAct::Redo, false))
        .child(divider(look))
        .child(act_button(app, look, "map-grid", MapAct::Grid, app.map_art.has_grid));
    row()
        .key("options")
        .w_full()
        .h(38.0)
        .pl(8.0)
        .pr(5.0)
        .gap(8.0)
        .items_center()
        .fill(look.page)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(modes(app, look))
        .child(divider(look))
        .child(
            row()
                .key("options-left")
                .grow(1.0)
                .w(0.0)
                .scroll_x()
                .scroll_fade(ScrollFade::strength(20.0))
                .child(marks.shrink_by(0.0)),
        )
        .child(right.shrink_by(0.0))
}

pub fn part(look: &Look, name: &str) -> El {
    col()
        .key(name.to_owned())
        .w_full()
        .px(PAD)
        .pt(10.0)
        .pb(PAD)
        .gap(7.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(line(name, HEADING, look.soft).pl(2.0))
}

pub fn words(look: &Look, words: impl Into<String>) -> El {
    text(words.into()).font(SMALL).color(look.muted).wrap().px(2.0)
}

fn side(app: &App, editor: &TilesEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let set = editor.document.set();
    let mark = match app.map_art.mark {
        Mark::Solid => collision(app, editor, look),
        Mark::Flags => flags(app, editor, look, layer),
        Mark::Terrain => auto::terrains(app, editor, look, layer),
        Mark::Depth => depth(app, editor, look),
        Mark::Moving => moving(app, editor, look),
        Mark::Values => of_tile(app, editor, look),
    };
    col()
        .key("tiles-side")
        .w(WIDE)
        .h_full()
        .fill(look.page)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.line)
        .scroll(ScrollSpec::default())
        .child(mark)
        .child(sizes(app, set, look))
        .scroll_bar_styled(look.bar())
}

/// How large the tiles are, and what is between them.
fn sizes(app: &App, set: &TileSet, look: &Look) -> El {
    let side = |key: &'static str,
                name: &'static str,
                value: i32,
                least: i32,
                change: fn(&mut TileSet, i32)| {
        let it = Number { key, name, value, range: [least, 1024], wide: 76.0, unit: "px" };
        let field = number(app, look, it, move |app, value| {
            app.change_tiles(|it, _, _| {
                it.document.edit("Tile Size", |set| change(set, value));
            });
        });
        row()
            .w_full()
            .items_center()
            .child(text(name).font(SMALL).color(look.soft).pl(2.0).grow(1.0))
            .child(field)
    };
    part(look, "Tile size")
        .child(side("tile-width", "Width", set.tile[0], 1, |set, to| set.tile[0] = to))
        .child(side("tile-height", "Height", set.tile[1], 1, |set, to| set.tile[1] = to))
        .child(side("tile-margin", "Margin", set.margin, 0, |set, to| set.margin = to))
        .child(side("tile-spacing", "Spacing", set.spacing, 0, |set, to| set.spacing = to))
}

/// Something with a name and a colour that tiles are marked with.
pub struct Named<'a> {
    pub kind: &'static str,
    pub at: usize,
    pub name: &'a str,
    pub color: Rgba,
    pub count: usize,
    pub is_taken: bool,
}

pub fn named(
    app: &App,
    look: &Look,
    it: &Named,
    take: fn(&mut TilesEditor, usize),
    rename: fn(&mut TileSet, usize, String),
    delete: fn(&mut TilesEditor, usize),
    layer: &mut Vec<El>,
) -> El {
    let Named { kind, at, is_taken, .. } = *it;
    let name =
        field(app, look, &format!("{kind}-name {at}"), "Name", it.name, move |app, words| {
            let words = words.to_owned();
            if !words.is_empty() {
                app.change_tiles(|it, _, _| {
                    it.document.edit("Rename", |set| rename(set, at, words));
                });
            }
        });
    let gone = row()
        .key(format!("{kind}-gone"))
        .role("button")
        .focusable(true)
        .label(format!("Delete {}", it.name))
        .help(format!("Delete {}", it.name))
        .size(20.0, 24.0)
        .center()
        .child(icon(&icons::DELETE, 12.0).color(look.muted))
        .on_press(move |app: &mut App| {
            app.change_tiles(|it, _, _| delete(it, at));
        });
    let count = text(it.count.to_string()).font(SMALL).color(look.muted).px(4.0);
    let line_of = row()
        .key(format!("{kind} {at}"))
        .role("button")
        .focusable(true)
        .label(format!("Mark {}", it.name))
        .checked(is_taken)
        .w_full()
        .h(32.0)
        .pl(8.0)
        .pr(4.0)
        .gap(6.0)
        .items_center()
        .radius(CONTROL)
        .fill(if is_taken { look.select } else { Color::TRANSPARENT })
        .hover(if is_taken { look.select } else { look.hover })
        .child(el().size(12.0, 12.0).radius(3.5).fill(srgb(it.color)))
        .child(if is_taken {
            row().grow(1.0).w(0.0).child(name)
        } else {
            line(it.name, SMALL, look.soft).grow(1.0)
        })
        .child(if is_taken { gone } else { count })
        .on_press(move |app: &mut App| {
            app.change_tiles(|it, _, _| take(it, at));
        })
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.change_tiles(|it, _, _| take(it, at));
            app.map_art.menu = Some((Listed::Mark(kind, at), point));
        });
    let Some((_, point)) = app.map_art.menu.filter(|it| it.0 == Listed::Mark(kind, at)) else {
        return line_of;
    };
    let name = it.name.to_owned();
    context_menu("mark-menu", line_of, Some(point))
        .min_width(170.0)
        .on_close(|app: &mut App| app.map_art.menu = None)
        .item(MenuItem::new("Rename").icon(&icons::PENCIL).on_select_tx(
            move |app: &mut App, tx: &mut Tx| {
                app.map_art.menu = None;
                app.art.begin_typing(&format!("{kind}-name {at}"), &name);
                tx.focus_when_shown("typed-field", true);
            },
        ))
        .separator()
        .item(MenuItem::new("Delete").icon(&icons::DELETE).danger(true).on_select(
            move |app: &mut App| {
                app.map_art.menu = None;
                app.change_tiles(|it, _, _| delete(it, at));
            },
        ))
        .build(&look.kit, layer)
}

/// What adds another of them, whose name can be typed at once. `add` answers which one it is.
pub fn adds(
    look: &Look,
    kind: &'static str,
    name: &'static str,
    add: fn(&mut TilesEditor) -> (usize, String),
) -> El {
    let button = row()
        .key(format!("add-{kind}"))
        .role("button")
        .focusable(true)
        .label(name)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover(look.hover)
        .child(icon(&icons::PLUS, 12.0).color(look.muted))
        .child(text(name).font(SMALL).color(look.soft))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            let mut added = None;
            app.change_tiles(|it, _, _| added = Some(add(it)));
            if let Some((at, name)) = added {
                app.art.begin_typing(&format!("{kind}-name {at}"), &name);
                tx.focus_when_shown("typed-field", true);
            }
        });
    row().child(button)
}

fn flags(app: &App, editor: &TilesEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let entry = |(at, it): (usize, &Flag)| {
        let (kind, is_taken) = ("flag", editor.flag == at);
        let it =
            Named { kind, at, name: &it.name, color: it.color, count: it.tiles.len(), is_taken };
        named(
            app,
            look,
            &it,
            |it, at| it.flag = at,
            |set, at, name| set.flags[at].name = name,
            |it, at| it.document.delete_flag(at),
            layer,
        )
    };
    let all = &editor.document.set().flags;
    let how = match all.get(editor.flag) {
        Some(it) => format!("In a game: map.hasFlag(\"{}\", x, y)", it.name),
        None => "Click a tile to add one.".to_owned(),
    };
    part(look, "Flags")
        .child(words(
            look,
            "Labels that the game can check for, such as water or ladder. Click \
            tiles or drag over them.",
        ))
        .child(col().w_full().gap(1.0).children(all.iter().enumerate().map(entry)))
        .child(adds(look, "flag", "New Flag", |it| {
            it.flag = it.document.add_flag();
            (it.flag, it.document.set().flags[it.flag].name.clone())
        }))
        .child(words(look, how))
}

/// How large the tile is whose shape is changed.
const LARGE: f32 = 168.0;
/// The room around it.
const AROUND: f32 = 8.0;

fn collision(app: &App, editor: &TilesEditor, look: &Look) -> El {
    let set = editor.document.set();
    let shape = &app.map_art.shape;
    let ready = |it: Ready| {
        const SIZE: f32 = 18.0;
        let corners = it.corners(set.tile);
        let is_it = corners == shape.corners;
        let color = if is_it { look.red.ink } else { look.muted };
        let outline = TileShape { corners, is_platform: false }.outline(set.tile);
        let on = |[x, y]: [i32; 2]| {
            [x as f32 / set.tile[0] as f32 * SIZE, y as f32 / set.tile[1] as f32 * SIZE]
        };
        let box_ = vec![[0.5, 0.5], [SIZE - 0.5, 0.5], [SIZE - 0.5, SIZE - 0.5], [0.5, SIZE - 0.5]];
        let drawn = Shape::new()
            .stroke_with(box_, true, 1.0, LineCap::Butt, look.edge)
            .fill(outline.into_iter().map(on).collect::<Vec<_>>(), color);
        el().key(format!("ready {it:?}"))
            .role("radio")
            .focusable(true)
            .label(it.title())
            .help(it.title())
            .checked(is_it)
            .size(30.0, 30.0)
            .center()
            .radius(6.0)
            .fill(if is_it { look.red.back } else { Color::TRANSPARENT })
            .hover(if is_it { look.red.back } else { look.hover })
            .child(el().size(SIZE, SIZE).shape(drawn))
            .on_press(move |app: &mut App| {
                app.change_tiles(|editor, tools, _| {
                    tools.shape.corners = it.corners(editor.document.set().tile);
                });
            })
    };
    let platform = look.switch(shape.is_platform, "One way", |app| {
        app.change_tiles(|editor, tools, _| {
            reshape(editor, tools, |it, _| it.is_platform = !it.is_platform);
        });
    });
    let platform = row()
        .w_full()
        .items_center()
        .help("Can be jumped through from below")
        .child(text("One way").font(SMALL).color(look.soft).pl(2.0).grow(1.0))
        .child(platform.key("platform"));
    let count = match set.solid.len() {
        0 => "No tiles have collision.".to_owned(),
        1 => "1 tile has collision.".to_owned(),
        count => format!("{count} tiles have collision."),
    };
    part(look, "Collision")
        .child(words(look, "Choose a shape, then click tiles or drag over them."))
        .child(
            roams(col().key("ready-shapes"))
                .role("radiogroup")
                .label("Collision shape")
                .gap(7.0)
                .children(
                    Ready::ALL
                        .chunks(5)
                        .map(|some| row().gap(5.0).children(some.iter().copied().map(ready))),
                ),
        )
        .child(large(editor, shape, look))
        .child(words(
            look,
            "Drag corners to move them and the dots between them to add more. Right-click a \
             corner to remove it.",
        ))
        .child(platform)
        .child(words(look, count))
}

/// Changes the shape that tiles get, and the tile that is seen with it if it has that one.
fn reshape(
    editor: &mut TilesEditor,
    tools: &mut MapArt,
    change: impl FnOnce(&mut TileShape, [i32; 2]),
) {
    let is_it = editor.is_shaped(&tools.shape);
    change(&mut tools.shape, editor.document.set().tile);
    if let Some(tile) = editor.chosen.filter(|_| is_it) {
        let shape = &tools.shape;
        if editor.document.is_busy() {
            editor.document.change(|set| set.set_shape(tile, Some(shape)));
        } else {
            editor.document.edit("Collision", |set| set.set_shape(tile, Some(shape)));
        }
    }
}

/// The tile, large, with the shape whose corners are pulled.
fn large(editor: &TilesEditor, shape: &TileShape, look: &Look) -> El {
    let size = editor.document.set().tile;
    let zoom = LARGE / size[0].max(size[1]).max(1) as f32;
    let on = move |[x, y]: [i32; 2]| [x as f32 * zoom, y as f32 * zoom];
    let corners: Vec<_> = shape.outline(size).into_iter().map(on).collect();
    let mut marks = blocker(Shape::new(), corners.clone(), shape.is_platform, look);
    marks = seen_line(marks, corners.clone(), true);
    if corners.len() < MOST_CORNERS {
        for middle in middles(&corners) {
            let dot = |size: f32| [middle[0] - size, middle[1] - size, 2.0 * size, 2.0 * size];
            marks = marks.rounded_rect(dot(3.0), 3.0, Color::BLACK.alpha(0.5)).rounded_rect(
                dot(2.0),
                2.0,
                Color::WHITE,
            );
        }
    }
    marks = corners.iter().fold(marks, |marks, it| grip(marks, *it));
    let picture = editor.chosen.and_then(|it| tile_picture(editor, it, zoom));
    let [wide, tall] = on(size);
    let picture = el()
        .absolute(AROUND, AROUND)
        .size(wide, tall)
        .fill(look.block)
        .children(picture)
        .child(over(marks));
    // Corners at the edge can be taken hold of from outside too.
    let stage = el()
        .key("shape-stage")
        .role("image")
        .label("Collision shape")
        .size(wide + 2.0 * AROUND, tall + 2.0 * AROUND)
        .cursor(Cursor::Crosshair)
        .child(picture)
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            pull(app, drag, zoom, tx.button() == PointerButton::Secondary);
        });
    row().w_full().justify_center().child(stage)
}

fn middles(corners: &[[f32; 2]]) -> impl Iterator<Item = [f32; 2]> {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
}

/// The corner that a place is at.
fn nearest(corners: &[[i32; 2]], at: [f32; 2], zoom: f32) -> Option<usize> {
    let far = |it: &[i32; 2]| (it[0] as f32 * zoom - at[0]).hypot(it[1] as f32 * zoom - at[1]);
    let all = corners.iter().map(far).enumerate().filter(|it| it.1 < 11.0);
    all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|it| it.0)
}

/// Pulls a corner of the shape, or makes one between two.
fn pull(app: &mut App, drag: &mut Drag, zoom: f32, is_other: bool) {
    let to = [drag.x - AROUND, drag.y - AROUND];
    let place = to.map(|it| (it / zoom).round() as i32);
    app.change_tiles(|editor, tools, _| {
        let tile = editor.document.set().tile;
        match drag.phase {
            Phase::Down => {
                editor.document.begin("Collision");
                let corners = tools.shape.outline(tile);
                if is_other {
                    drag.data = -1.0;
                    if let Some(at) = nearest(&corners, to, zoom) {
                        reshape(editor, tools, |it, tile| it.remove_corner(at, tile));
                    }
                    return;
                }
                let on: Vec<_> = corners.iter().map(|it| it.map(|it| it as f32 * zoom)).collect();
                let between = || {
                    let far = |it: [f32; 2]| (it[0] - to[0]).hypot(it[1] - to[1]);
                    middles(&on).position(|it| far(it) < 9.0)
                };
                let at = nearest(&corners, to, zoom).or_else(|| {
                    let after = between()?;
                    let mut is_made = false;
                    reshape(editor, tools, |it, tile| is_made = it.add_corner(after, place, tile));
                    is_made.then_some(after + 1)
                });
                drag.data = at.map_or(-1.0, |it| it as f32);
            }
            Phase::Up => editor.release(!drag.cancelled()),
            _ if drag.data >= 0.0 => {
                let at = drag.data as usize;
                reshape(editor, tools, |it, tile| it.move_corner(at, place, tile));
            }
            _ => {}
        }
    });
}

/// What stands, and where its foot is.
fn depth(app: &App, editor: &TilesEditor, look: &Look) -> El {
    let part = part(look, "Depth")
        .child(words(
            look,
            "Drag over a whole object, such as a tree or a house. Characters in \
            front of its base are drawn over it, and those behind it are hidden by it.",
        ))
        .child(words(look, "In a game: map.drawSorted([{ y: hero.y, draw: drawHero }])"));
    let (set, columns) = (editor.document.set(), editor.grid()[0]);
    let Some((all, over)) = editor.chosen.and_then(|it| set.standing_with(it, columns)) else {
        return part;
    };
    let foot = Number {
        key: "tile-foot",
        name: "Base offset",
        value: over,
        range: [-256, 256],
        wide: 76.0,
        unit: "px",
    };
    let foot = number(app, look, foot, move |app, value| {
        app.change_tiles(|it, _, _| {
            let Some(chosen) = it.chosen else { return };
            it.document.edit("Base Offset", |set| set.set_foot(chosen, columns, value));
        });
    });
    let count = if all.len() == 1 { "1 tile".to_owned() } else { format!("{} tiles", all.len()) };
    part.child(
        row()
            .w_full()
            .items_center()
            .child(text("Base offset").font(SMALL).color(look.soft).pl(2.0).grow(1.0))
            .child(foot),
    )
    .child(words(look, format!("{count} selected.")))
}

/// How large a tile is shown in the column.
const SHOWN: f32 = 72.0;

/// A tile, large.
fn tile(editor: &TilesEditor, tile: u32, look: &Look) -> Option<El> {
    let area = editor.area(tile);
    let zoom = SHOWN / area.w.max(area.h).max(1) as f32;
    Some(tile_picture(editor, tile, zoom)?.fill(look.block).radius(6.0).clip_rounded(6.0))
}

pub fn tile_picture(editor: &TilesEditor, tile: u32, zoom: f32) -> Option<El> {
    let ([wide, tall], pixels) = editor.picture.as_ref().ok()?;
    let area = editor.area(tile);
    let picture = el()
        .absolute(-area.x as f32 * zoom, -area.y as f32 * zoom)
        .size(*wide as f32 * zoom, *tall as f32 * zoom)
        .pixels(pixels)
        .image_filter(ImageFilter::Nearest);
    let size = [area.w, area.h].map(|it| it as f32 * zoom);
    Some(el().size(size[0], size[1]).clip_rounded(0.0).child(picture))
}

fn moving(app: &App, editor: &TilesEditor, look: &Look) -> El {
    let size = app.map_art.together;
    let side = |at: usize| {
        let it = Number {
            key: ["together-across", "together-down"][at],
            name: ["Tiles across", "Tiles down"][at],
            value: size[at],
            range: [1, 16],
            wide: 52.0,
            unit: "",
        };
        number(app, look, it, move |app, value| app.map_art.together[at] = value)
    };
    let sizes = row()
        .w_full()
        .gap(5.0)
        .items_center()
        .child(text("Size").font(SMALL).color(look.soft).pl(2.0).grow(1.0))
        .child(side(0))
        .child(text("×").font(SMALL).color(look.muted))
        .child(side(1));
    let how = if size == [1, 1] {
        "Drag over the tiles of the animation in order. Use the first one to draw."
    } else {
        "Drag from the first frame to the last. Their tiles animate together. Use the first frame \
         to draw."
    };
    let part = part(look, "Animations").child(sizes).child(words(look, how));
    let Some(chosen) = editor.chosen else { return part };
    let set = editor.document.set();
    let time = editor.since.elapsed().as_millis() as u64;
    let shown = together(editor, size, time, look);
    let Some(it) = set.moving.get(&chosen) else {
        return part.children(shown).child(words(look, "Not animated"));
    };
    let time = Number {
        key: "tile-time",
        name: "Frame duration",
        value: it.time as i32,
        range: [10, 10_000],
        wide: 76.0,
        unit: "ms",
    };
    let time = number(app, look, time, move |app, value| {
        app.change_tiles(|editor, tools, _| {
            let tiles = editor.together(tools.together);
            editor.document.edit("Animation Time", |set| {
                for it in tiles {
                    if let Some(it) = set.moving.get_mut(&it) {
                        it.time = value as u32;
                    }
                }
            });
        });
    });
    let gone = row()
        .key("moving-gone")
        .role("button")
        .focusable(true)
        .label("Stop Animation")
        .h(24.0)
        .px(6.0)
        .gap(5.0)
        .items_center()
        .radius(6.0)
        .hover(look.hover)
        .child(icon(&icons::DELETE, 12.0).color(look.muted))
        .child(text("Delete Animation").font(SMALL).color(look.soft))
        .on_press(move |app: &mut App| {
            app.change_tiles(|editor, tools, _| {
                let tiles = editor.together(tools.together);
                editor.document.edit("Animation", |set| {
                    tiles.iter().for_each(|it| _ = set.moving.remove(it));
                });
            });
        });
    part.children(shown)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Frame duration").font(SMALL).color(look.soft).pl(2.0).grow(1.0))
                .child(time),
        )
        .child(words(look, format!("{} frames, from tile {chosen}.", it.frames.len())))
        .child(row().child(gone))
}

/// The tiles that move together as they are at a time, large.
fn together(editor: &TilesEditor, size: [i32; 2], time: u64, look: &Look) -> Option<El> {
    let set = editor.document.set();
    let chosen = editor.chosen?;
    let [wide, tall] = set.tile;
    let most = (wide * size[0]).max(tall * size[1]).max(1) as f32;
    let zoom = if size == [1, 1] { SHOWN } else { LARGE * 0.7 } / most;
    // Whole pixels, or there would be seams between the tiles.
    let zoom = if zoom >= 1.0 { zoom.floor() } else { zoom };
    let [across, down] = [wide as f32 * zoom, tall as f32 * zoom];
    editor.picture.as_ref().ok()?;
    Some(
        el().size(across * size[0] as f32, down * size[1] as f32)
            .fill(look.block)
            .radius(6.0)
            .clip_rounded(6.0)
            .children(block(editor, chosen, size, time, zoom)),
    )
}

/// The pictures of some tiles that are beside each other, from the first one on, at a time.
pub fn block(editor: &TilesEditor, first: u32, size: [i32; 2], time: u64, zoom: f32) -> Vec<El> {
    let (set, columns) = (editor.document.set(), editor.grid()[0].max(1));
    let one = |[x, y]: [i32; 2]| {
        let tile = set.shown((first as i32 + y * columns + x) as u32, time);
        let [left, top] = [x * set.tile[0], y * set.tile[1]].map(|it| it as f32 * zoom);
        Some(tile_picture(editor, tile, zoom)?.absolute(left, top))
    };
    Area::new(0, 0, size[0], size[1]).pixels().filter_map(one).collect()
}

fn of_tile(app: &App, editor: &TilesEditor, look: &Look) -> El {
    let part = part(look, "Values");
    let Some(chosen) = editor.chosen else {
        return part.child(words(
            look,
            "Click a tile to add values, such as damage. Read them in code with tile.values.",
        ));
    };
    let none = Vec::new();
    let all = editor.document.set().values.get(&chosen).unwrap_or(&none);
    let list = values(app, look, &format!("tile {chosen}"), all, None, move |app, edit| {
        app.change_tiles(|editor, _, _| {
            editor.document.edit("Change Values", |set| {
                let all = set.values.entry(chosen).or_default();
                edit(all);
                if all.is_empty() {
                    set.values.remove(&chosen);
                }
            });
        });
    });
    part.children(tile(editor, chosen, look))
        .child(line(&format!("Tile {chosen}"), SMALL, look.soft).pl(2.0))
        .child(list)
}

/// Where something in the picture is on the canvas.
fn on(camera: &Camera, area: Area) -> [f32; 4] {
    let ([left, top, ..], zoom) = (camera.place(), camera.zoom());
    let [x, y, w, h] = [area.x, area.y, area.w, area.h].map(|it| it as f32 * zoom);
    [left + x, top + y, w, h]
}

fn ring(shape: Shape, [x, y, w, h]: [f32; 4]) -> Shape {
    seen_line(shape, vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true)
}

fn canvas(app: &App, editor: &TilesEditor, camera: &Camera, look: &Look, cx: &Cx<App>) -> El {
    let ([left, top, across, down], zoom) = (camera.place(), camera.zoom());
    let room = cx.layout_size_in(&app.tabs.scope(), "stage").unwrap_or_default();
    let (art, set) = (&app.map_art, editor.document.set());
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let picture = editor.picture.as_ref().ok().map(|(_, pixels)| {
        el().absolute(left, top).size(across, down).pixels(pixels).image_filter(filter)
    });
    let [columns, rows] = editor.grid();
    let in_sight =
        |[x, y, w, h]: &[f32; 4]| x + w > 0.0 && y + h > 0.0 && *x < room[0] && *y < room[1];
    let tiles = || 0..(columns * rows).max(0) as u32;
    let place = |tile: u32| on(camera, editor.area(tile));
    let mut marks = Shape::new();
    if art.has_grid && set.tile[0].min(set.tile[1]) as f32 * zoom >= GRID_FROM {
        let color = Color::srgb(0x80_80_88).alpha(0.35);
        for [x, y, w, h] in tiles().map(place).filter(in_sight) {
            let corners = vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
            marks = marks.stroke_with(corners, true, 0.5, LineCap::Butt, color);
        }
    }
    marks = match art.mark {
        Mark::Solid => {
            let all = set.solid.iter().map(|it| (*it, place(*it))).filter(|it| in_sight(&it.1));
            all.fold(marks, |marks, (tile, [x, y, ..])| {
                let Some(it) = set.shape(tile) else { return marks };
                let on = |at: [i32; 2]| [x + at[0] as f32 * zoom, y + at[1] as f32 * zoom];
                let corners = it.outline(set.tile).into_iter().map(on).collect();
                blocker(marks, corners, it.is_platform, look)
            })
        }
        Mark::Flags => flagged(marks, editor, zoom, &place),
        Mark::Terrain => pointed(painted(marks, editor, &place), app, editor, &place),
        Mark::Depth => standing(marks, editor, zoom, &place, look),
        Mark::Moving => {
            let taken = editor.together(art.together);
            for (first, it) in &set.moving {
                let color = look.purple.ink;
                let is_it = taken.contains(first);
                for frame in it.frames.iter().filter(|_| is_it) {
                    marks = marks.rect(place(*frame), color.alpha(0.25));
                }
                marks = marks.rect(place(*first), color.alpha(if is_it { 0.35 } else { 0.5 }));
            }
            taken
                .iter()
                .fold(None, |all: Option<Area>, it| {
                    let area = editor.area(*it);
                    Some(all.map_or(area, |all| all.with(area)))
                })
                .map_or(marks.clone(), |all| ring(marks, on(camera, all)))
        }
        Mark::Values => set.values.keys().fold(marks, |shape, it| {
            let [x, y, w, _] = place(*it);
            let side = (w * 0.3).clamp(4.0, 10.0);
            shape.rounded_rect([x + w - side - 2.0, y + 2.0, side, side], side / 2.0, look.blue.ink)
        }),
    };
    if matches!(art.mark, Mark::Solid | Mark::Values)
        && let Some(it) = editor.chosen
    {
        marks = ring(marks, place(it));
    }
    if let Some(Marking::Moving { from, .. } | Marking::Depth { from, .. }) = editor.marking
        && let Some(at) = editor.hover
    {
        let block = Area::between(from, editor.place(at)).and(Area::new(0, 0, columns, rows));
        let [one, other] = [[block.x, block.y], [block.right() - 1, block.bottom() - 1]];
        let area = editor.area(editor.tile(one)).with(editor.area(editor.tile(other)));
        if !matches!(editor.marking, Some(Marking::Moving { .. })) {
            marks = ring(marks, on(camera, area));
        }
    } else if let Some(tile) = editor.hovered().filter(|_| art.mark != Mark::Terrain) {
        marks = ring(marks, place(tile));
    }
    let ground = el().absolute(left, top).size(across, down).pixels_tile(&look.checks, [16.0; 2]);
    let cursor = if camera.is_held() {
        Cursor::Grabbing
    } else if app.art.is_space {
        Cursor::Grab
    } else {
        Cursor::Crosshair
    };
    let stage = el()
        .key("stage")
        .role("image")
        .label("Tileset")
        .w_full()
        .h_full()
        .fill(look.block)
        .clip_rounded(0.0)
        .cursor(cursor)
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_drag(drag)
        .on_pointer_move_local(on_page(app, |app: &mut App, event: PointerEvent, _: &mut Tx| {
            let at = app.camera().map(|it| at(it, [event.x, event.y]));
            app.change_tiles(|it, _, _| it.hover = at);
        }))
        .on_hover_change(on_page(app, |app: &mut App, is_over: bool, _: &mut Tx| {
            if !is_over {
                app.change_tiles(|it, _, _| it.hover = None);
            }
        }))
        .child(ground.image_filter(ImageFilter::Nearest).key("picture"))
        .children(picture)
        .child(over(marks));
    let stage = viewport::listen(stage, app, Sight::Page);
    el().key(format!("canvas {}", app.shown_path())).w_full().h_full().child(stage)
}

fn at(camera: &Camera, [x, y]: [f32; 2]) -> [f32; 2] {
    let ([left, top, ..], zoom) = (camera.place(), camera.zoom());
    [(x - left) / zoom, (y - top) / zoom]
}

/// Marks the tiles with the flag that is taken, and those of the others with a dot.
fn flagged(
    mut shape: Shape,
    editor: &TilesEditor,
    zoom: f32,
    place: &impl Fn(u32) -> [f32; 4],
) -> Shape {
    let set = editor.document.set();
    if let Some(it) = set.flags.get(editor.flag) {
        for tile in &it.tiles {
            shape = shape.rect(place(*tile), srgb(it.color).alpha(0.4));
        }
    }
    let size = (set.tile[0] as f32 * zoom / 7.0).clamp(3.0, 8.0);
    let mut before = std::collections::BTreeMap::new();
    for it in &set.flags {
        for tile in &it.tiles {
            let [x, y, _, h] = place(*tile);
            let at = before.entry(*tile).or_insert(0.0);
            let dot = |more: f32| {
                let side = size + 2.0 * more;
                [x + 3.0 + *at - more, y + h - size - 3.0 - more, side, side]
            };
            shape = shape
                .rounded_rect(dot(1.0), size / 2.0 + 1.0, Color::BLACK.alpha(0.55))
                .rounded_rect(dot(0.0), size / 2.0, srgb(it.color));
            *at += size + 2.0;
        }
    }
    shape
}

/// Shows what a press would paint: the cell under the pointer, and the others of its tile.
fn pointed(
    mut shape: Shape,
    app: &App,
    editor: &TilesEditor,
    place: &impl Fn(u32) -> [f32; 4],
) -> Shape {
    let painter = app.map_art.painter;
    let cell_place = |cell: [i32; 2]| cell_in(place(editor.tile(cell.map(|it| it / CELLS))), cell);
    if let (Some(Marking::Paint { from, .. }), Painter::Rectangle, Some(at)) =
        (editor.marking, painter, editor.hover)
    {
        let [one, other] = [from, editor.cell(at)].map(cell_place);
        let [left, top] = [one[0].min(other[0]), one[1].min(other[1])];
        let right = (one[0] + one[2]).max(other[0] + other[2]);
        let bottom = (one[1] + one[3]).max(other[1] + other[3]);
        return ring(shape, [left, top, right - left, bottom - top]);
    }
    let (Some(tile), Some(at)) = (editor.hovered(), editor.hover) else { return shape };
    let [x, y, w, h] = place(tile);
    if editor.is_picking || painter == Painter::Fill {
        return ring(shape, [x, y, w, h]);
    }
    // Where the cells are is only of use where they can be told apart.
    if w.min(h) >= 18.0 {
        for at in 0..=CELLS {
            let part = at as f32 / CELLS as f32;
            let color = Color::WHITE.alpha(0.5);
            shape = shape
                .rect([x + w * part - 0.5, y, 1.0, h], color)
                .rect([x, y + h * part - 0.5, w, 1.0], color);
        }
    }
    ring(shape, cell_place(editor.cell(at)))
}

/// Where a cell is, within the place of its tile.
fn cell_in([x, y, w, h]: [f32; 4], cell: [i32; 2]) -> [f32; 4] {
    let [across, down] = cell.map(|it| it.rem_euclid(CELLS) as f32 / CELLS as f32);
    [x + across * w, y + down * h, w / CELLS as f32, h / CELLS as f32]
}

/// Marks what stands, with a line where its foot is.
fn standing(
    mut shape: Shape,
    editor: &TilesEditor,
    zoom: f32,
    place: &impl Fn(u32) -> [f32; 4],
    look: &Look,
) -> Shape {
    let set = editor.document.set();
    let taken = editor.chosen.and_then(|it| set.standing_with(it, editor.grid()[0]));
    let taken = taken.map(|it| it.0).unwrap_or_default();
    for it in set.depth.keys() {
        let alpha = if taken.contains(it) { 0.38 } else { 0.22 };
        shape = shape.rect(place(*it), look.purple.ink.alpha(alpha));
    }
    // The lines are over all of them.
    for (tile, foot) in &set.depth {
        let [x, y, w, h] = place(*tile);
        let y = y + h + *foot as f32 * zoom;
        shape = shape
            .rect([x, y - 2.0, w, 4.0], Color::BLACK.alpha(0.55))
            .rect([x, y - 1.0, w, 2.0], Color::WHITE);
    }
    shape
}

/// Shows where terrains are painted, with a line around the one that is painted with.
fn painted(mut shape: Shape, editor: &TilesEditor, place: &impl Fn(u32) -> [f32; 4]) -> Shape {
    let columns = editor.grid()[0].max(1);
    for (at, terrain) in editor.document.set().terrains.iter().enumerate() {
        let is_taken = at == editor.terrain;
        let color = srgb(terrain.color);
        let is_on = |cell: [i32; 2]| {
            let [x, y] = cell.map(|it| it.div_euclid(CELLS));
            let tile = (0..columns).contains(&x).then(|| u32::try_from(y * columns + x).ok());
            let to = cell.map(|it| it.rem_euclid(CELLS) - 1);
            let sides = tile.flatten().and_then(|it| terrain.tiles.get(&it));
            sides.is_some_and(|it| to == [0, 0] || it.has(to))
        };
        for tile in terrain.tiles.keys() {
            let from = [*tile as i32 % columns, *tile as i32 / columns].map(|it| it * CELLS);
            let whole = place(*tile);
            let cells = Area::new(from[0], from[1], CELLS, CELLS).pixels();
            for cell in cells.filter(|it| is_on(*it)) {
                let [x, y, w, h] = cell_in(whole, cell);
                shape = shape.rect([x, y, w, h], color.alpha(if is_taken { 0.5 } else { 0.25 }));
                // Those that were generated have no line, as nobody has painted them.
                if !is_taken || terrain.made.contains(tile) {
                    continue;
                }
                let thick = (w.min(h) / 12.0).clamp(0.5, 1.5);
                let [right, bottom] = [x + w - thick, y + h - thick];
                for (to, edge) in [
                    ([-1, 0], [x, y, thick, h]),
                    ([1, 0], [right, y, thick, h]),
                    ([0, -1], [x, y, w, thick]),
                    ([0, 1], [x, bottom, w, thick]),
                ] {
                    if !is_on([cell[0] + to[0], cell[1] + to[1]]) {
                        shape = shape.rect(edge, Color::WHITE.alpha(0.9));
                    }
                }
            }
        }
    }
    shape
}

fn drag(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    if viewport::pan(app, Sight::Page, drag, tx) {
        return;
    }
    let button = tx.button();
    let Some(camera) = app.camera() else { return };
    let to = at(camera, [drag.x, drag.y]);
    app.change_tiles(|editor, tools, _| {
        editor.hover = Some(to);
        match drag.phase {
            Phase::Down => editor.press(tools, to, button == PointerButton::Secondary),
            Phase::Up => {
                editor.go_over(tools, to);
                editor.release(!drag.cancelled());
            }
            _ => editor.go_over(tools, to),
        }
    });
}

fn status(app: &App, editor: &TilesEditor, look: &Look) -> El {
    let set = editor.document.set();
    let word = |words: String| text(words).font(SMALL).color(look.muted);
    let mut left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    if let Some(note) = &app.art.note {
        left = left.child(line(&told(note), SMALL, look.red.ink).key("note").role("alert"));
    } else if let Some(tile) = editor.hovered() {
        left = left.child(word(format!("Tile {tile}")));
        if set.solid.contains(&tile) {
            left = left.child(word("Collision".to_owned()));
        }
        left = left.children(set.flags_of(tile).map(|it| word(it.to_owned())));
        let terrain = set.terrain_of(tile).map(|it| set.terrains[it.0].name.clone());
        left = left.children(terrain.map(word));
    }
    let [columns, rows] = editor.grid();
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(14.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .child(word(format!("{columns} × {rows} tiles")))
}

impl App {
    /// Goes on with the tile whose animation is seen.
    pub fn go_on_with_tiles(&self, tx: &mut Tx) -> bool {
        let is_seen = self.map_art.mark == Mark::Moving || self.art.is_previewed;
        let Some(editor) = self.tiles().filter(|_| is_seen) else { return false };
        let set = editor.document.set();
        let is_moving = editor.chosen.is_some_and(|it| set.moving.contains_key(&it));
        if is_moving {
            tx.wake_after(Duration::from_millis(50));
        }
        is_moving
    }
}
