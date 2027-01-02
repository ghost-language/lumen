//! The editor for maps. What is set about a tool is over the map, the layers are to its left,
//! the tools to its right, and the tiles under it.

mod canvas;
pub mod entities;
pub mod layers;
mod options;
mod sheet;

pub use layers::values;
use rune::{Cx, El, Shape, col, el, icon, row, text};
use rune_kit::{Menu, MenuItem};
use studio_core::File;
use studio_core::map::{MapTool, Stamp};

use super::sprite::{FIELD, bar};
use crate::app::App;
use crate::camera::Camera;
use crate::commands::Command;
use crate::icons;
use crate::map_act::{MapAct, TOOLS};
use crate::maps::{MapEditor, MapPopup, Tiles};
use crate::parts::{Off, is_harmful, line, told};
use crate::theme::*;
use crate::view::keys::roams;

/// The least room that the map needs. The tiles make way for it.
const LEAST: f32 = 180.0;
/// How wide the strip with the tools is, and how large one is.
const WIDE: f32 = 42.0;
const TOOL: f32 = 30.0;
/// A page that is no wider than this has no room for the layers.
const NARROW: f32 = 400.0;

pub fn page(
    app: &App,
    editor: &MapEditor,
    camera: &Camera,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let [wide, tall] = cx.layout_size_in(&app.tabs.scope(), "map").unwrap_or_default();
    // Beside another page it can be so narrow that the map would have no room.
    let has_layers = wide == 0.0 || wide > NARROW;
    let has_room = tall == 0.0 || tall > LEAST + 200.0;
    let tiles = (app.map_art.is_tiles_open && has_room)
        .then(|| sheet::sheet(app, editor, look, cx, (tall - LEAST - 60.0).max(110.0), layer));
    let stage = el()
        .key("canvas-room")
        .grow(1.0)
        .w(0.0)
        .h_full()
        .child(canvas::canvas(app, editor, camera, look, cx))
        .children(layers::asking(app, editor, look));
    col()
        .key("map")
        .w_full()
        .h_full()
        .children(crate::saving::Work::upkeep(editor).bar.as_ref().map(|it| bar(it, look)))
        .child(options::options(app, editor, look, layer))
        .child(
            row()
                .key("map-middle")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .children(has_layers.then(|| layers::layers(app, editor, look, layer)))
                .child(stage)
                .child(strip(app, look)),
        )
        .children(tiles)
        .child(status(app, editor, look))
}

/// The tools.
fn strip(app: &App, look: &Look) -> El {
    let here = TOOLS.iter().find(|it| it.0 == app.map_art.tools.tool);
    let mut strip = roams(col().key("tools"))
        .focus_group_active(here.map_or("", |it| it.1))
        .role("toolbar")
        .label("Tools")
        .w(WIDE)
        .h_full()
        .py(6.0)
        .gap(2.0)
        .items_center()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 0.0, 1.0], look.line)
        .scroll(rune::ScrollSpec::default())
        .scroll_fade(rune::ScrollFade::strength(20.0));
    for (at, (tool, name, image, keys)) in TOOLS.iter().enumerate() {
        // Choosing, drawing and looking are apart.
        if matches!(at, 1 | 7 | 8) {
            strip = strip.child(el().w(18.0).h(1.0).my(3.0).fill(look.line).a11y_hidden());
        }
        let is_taken = app.map_art.tools.tool == *tool;
        let it = row()
            .key(*name)
            .role("button")
            .focusable(true)
            .label(*name)
            .checked(is_taken)
            .help(*name)
            .help_keys(keys.map(|it| it.written()))
            .size(TOOL, TOOL)
            .center()
            .radius(CONTROL)
            .child(icon(image, 16.0).color(if is_taken { look.ink } else { look.soft }))
            .on_press(move |app: &mut App| app.take_map_tool(*tool));
        strip = strip.child(if is_taken { look.raise(it, CONTROL) } else { it.hover(look.hover) });
    }
    strip
}

/// The line at the very bottom: where the pointer is, or why something can't be done.
fn status(app: &App, editor: &MapEditor, look: &Look) -> El {
    let (document, map) = (&editor.document, editor.map());
    let word = |words: String| text(words).font(SMALL).color(look.muted);
    let mut left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    if let Some(note) = &app.art.note {
        left = left.child(line(&told(note), SMALL, look.red.ink).key("note").role("alert"));
    } else if let Some(said) = &app.art.said {
        left = left.child(line(said, SMALL, look.soft).key("said").role("status"));
    } else {
        if let Some(at) = editor.hover.map(|it| document.place(it)).filter(|it| map.area().has(*it))
        {
            left = left.child(word(format!("{}, {}", at[0], at[1])).min_w(48.0));
            let tile = document.at_layer().map(|it| it.cell(at)).and_then(|it| it.tile());
            left = left.children(tile.map(|it| word(format!("Tile {it}"))));
            let flags = map.flags(&editor.sheets, at);
            if !flags.is_empty() {
                left = left.child(word(flags.join(", ")));
            }
            if !map.blockers(&editor.sheets, at).is_empty() {
                left = left.child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(icon(&icons::SOLID, 11.0).color(look.red.ink))
                        .child(word("Collision".to_owned())),
                );
            }
        }
        if let Some(area) = document.chosen().map(|it| it.area()) {
            left = left.child(
                row()
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::SELECT, 11.0).color(look.muted))
                    .child(word(format!("{} × {}", area.w, area.h))),
            );
        }
    }
    let mut right = row().shrink().min_w(0.0).gap(14.0).items_center();
    if let Some(it) = document.at_layer() {
        right = right.child(line(&it.name, SMALL, look.muted));
    }
    let [wide, tall] = map.size;
    right = right.child(word(format!("{wide} × {tall} tiles")));
    let [wide, tall] = map.pixels();
    right = right.child(line(&format!("{wide} × {tall} px"), SMALL, look.muted));
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .child(right)
}

/// A button for something that can be done to the map.
pub fn act_button(app: &App, look: &Look, key: &'static str, act: MapAct, is_on: bool) -> El {
    let name = Command::Map(act).step(app);
    super::sprite::toggle(
        look,
        key,
        act.icon(),
        name.as_deref().unwrap_or(super::sprite::kept(act.title())),
        is_on,
        move |app, tx| {
            act.run(app, tx);
        },
    )
    .help_keys(act.keys())
    .off(!act.can(app))
}

/// Something that can be done, in a menu.
fn act_item(app: &App, act: MapAct) -> MenuItem {
    let item = bare(app, act).disabled(!act.can(app));
    match act.keys() {
        Some(keys) => item.shortcut(keys),
        None => item,
    }
}

/// The same in a context menu: no shortcut, and nothing at all if it can't be done now.
fn offered(app: &App, act: MapAct) -> Option<MenuItem> {
    act.can(app).then(|| bare(app, act))
}

fn bare(app: &App, act: MapAct) -> MenuItem {
    let item = MenuItem::new(act.name(app)).icon(act.icon()).danger(is_harmful(act.icon()));
    item.on_select_tx(move |app: &mut App, tx: &mut rune::Tx| {
        (app.map_art.popup, app.map_art.menu) = (None, None);
        act.run(app, tx);
    })
}

/// A menu that opens from a button.
pub fn popup_menu(app: &App, key: &'static str, popup: MapPopup, trigger: El) -> Menu {
    let turn = move |app: &mut App| {
        let is_open = app.map_art.popup == Some(popup);
        app.map_art.popup = (!is_open).then_some(popup);
    };
    Menu::new(key).trigger(trigger).open(app.map_art.popup == Some(popup)).on_toggle(turn).on_close(
        move |app: &mut App| {
            if app.map_art.popup == Some(popup) {
                app.map_art.popup = None;
            }
        },
    )
}

/// Where tiles can come from, in a menu: what the map has inside, the tilesets of the game, its
/// images, a blank one, and an image from anywhere.
pub fn tile_items(
    app: &App,
    mut menu: Menu,
    act: impl Fn(&mut App, &Tiles) + Clone + 'static,
) -> Menu {
    let [sheets, pictures] = app.tile_files();
    let of_game = |all: Vec<&File>| all.iter().map(|it| Tiles::File(it.path.clone())).collect();
    let own = app.map().filter(|_| app.over.is_none()).map(|it| it.own_sheets());
    let own = own.into_iter().flatten().map(Tiles::Own).collect();
    let groups: [Vec<Tiles>; 4] = [own, of_game(sheets), of_game(pictures), vec![Tiles::Blank]];
    for (at, group) in groups.into_iter().filter(|it| !it.is_empty()).enumerate() {
        if at > 0 {
            menu = menu.separator();
        }
        for tiles in group {
            let image = match &tiles {
                Tiles::Blank => &icons::PLUS,
                it if it.is_copied() && !matches!(it, Tiles::Own(_)) => &icons::PICTURE,
                _ => &icons::EDIT_TILES,
            };
            let (item, act) = (MenuItem::new(tiles.name().to_owned()).icon(image), act.clone());
            menu = menu.item(item.on_select(move |app: &mut App| act(app, &tiles)));
        }
    }
    let item = MenuItem::new("Import Image…").icon(&icons::PICTURE);
    menu.item(item.on_select_tx(move |app: &mut App, tx| {
        app.map_art.popup = None;
        let act = act.clone();
        app.ask_for_image("Choose an Image for the Tiles", tx, move |app, taken| {
            act(app, &Tiles::Image(taken));
        });
    }))
}

/// The tiles that a brush puts down, as large as there is room.
fn swatch(editor: &MapEditor, stamp: &Stamp, look: &Look, side: f32) -> Option<El> {
    let (path, sheet) = editor.sheet()?;
    let sheet = sheet.as_ref().ok()?;
    let [w, h] = sheet.set.tile;
    let cells = (0..stamp.h).flat_map(|y| (0..stamp.w).map(move |x| [x, y]));
    let cells = cells.map(|at| (at, stamp.at(at))).collect();
    let part = editor.small(cells, path)?;
    let size = [(stamp.w * w) as f32, (stamp.h * h) as f32];
    let zoom = (side / size[0].max(size[1])).min(side / 16.0);
    let [wide, tall] = [(part.area.w * w) as f32 * zoom, (part.area.h * h) as f32 * zoom];
    let filter = if zoom >= 1.0 { rune::ImageFilter::Nearest } else { rune::ImageFilter::Linear };
    let it = el().size(wide, tall).pixels(&part.pixels).image_filter(filter).a11y_hidden();
    Some(row().size(side, side).center().radius(4.0).fill(look.block).clip_rounded(4.0).child(it))
}

/// The colour of something by what it is called, which is the same every time.
fn color_of(kind: &str, look: &Look) -> rune::Color {
    let colors = [look.blue, look.green, look.amber, look.purple, look.red, look.cyan];
    let sum = kind.bytes().fold(0_usize, |sum, it| sum.wrapping_mul(31).wrapping_add(it.into()));
    colors[if kind.is_empty() { 0 } else { sum % colors.len() }].ink
}

/// The tools that something can be done with on a layer of objects.
fn is_for_objects(tool: MapTool) -> bool {
    matches!(tool, MapTool::Object | MapTool::Select)
}

/// A square to pull something by.
pub fn grip(shape: Shape, [x, y]: [f32; 2]) -> Shape {
    let square = |size: f32| [x - size / 2.0, y - size / 2.0, size, size];
    shape.rounded_rect(square(9.0), 2.5, rune::Color::BLACK.alpha(0.6)).rounded_rect(
        square(7.0),
        1.5,
        rune::Color::WHITE,
    )
}
