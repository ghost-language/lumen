//! What is set about the tool that is taken, over the map.

use rune::{El, row, text};
use studio_core::map::{Cell, MapTool, Stamp};

use super::{act_button, act_item, entities, popup_menu, swatch};
use crate::act;
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::map_act::{JOINS, MOST_SIZE, MapAct};
use crate::maps::{MapEditor, MapPopup};
use crate::parts::Off;
use crate::theme::*;
use crate::view::sprite::{Number, divider, number, one_of, toggle};

/// How tall the band is.
const TALL: f32 = 38.0;

pub fn options(app: &App, editor: &MapEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let art = &app.map_art;
    let (tools, tool) = (&art.tools, art.tools.tool);
    let mut left = row()
        .key("options-left")
        .gap(5.0)
        .items_center()
        .grow(1.0)
        .w(0.0)
        .scroll_x()
        .scroll_fade(rune::ScrollFade::strength(20.0));
    let is_terrain = tools.terrain.is_some();
    let has_stamp =
        matches!(tool, MapTool::Stamp | MapTool::Fill | MapTool::Rectangle | MapTool::Line);
    if has_stamp {
        left = left.child(held(app, editor, look));
    }
    if tool == MapTool::Eraser || has_stamp && is_terrain && tool != MapTool::Fill {
        let it = Number {
            key: "map-size",
            name: "Brush size",
            value: tools.size,
            range: [1, MOST_SIZE],
            wide: 72.0,
            unit: "tiles",
        };
        left = left.child(number(app, look, it, |app, value| {
            app.map_art.tools.size = value;
        }));
    }
    if has_stamp && !is_terrain {
        left = left
            .child(divider(look))
            .child(act_button(app, look, "map-across", MapAct::Across, false))
            .child(act_button(app, look, "map-down", MapAct::Down, false))
            .child(act_button(app, look, "map-turn", MapAct::Turn, false))
            .child(divider(look))
            .child(act_button(app, look, "map-random", MapAct::Random, tools.is_random))
            .child(act_button(app, look, "map-keep", MapAct::KeepBrush, false));
    }
    let words = |words: &'static str| text(words).font(SMALL).color(look.muted).pl(4.0);
    left = match tool {
        MapTool::Fill => left.child(divider(look)).child(toggle(
            look,
            "map-everywhere",
            &icons::JUMBLE,
            "Fill all matching tiles, not only connected ones",
            tools.is_everywhere,
            |app, _| {
                app.map_art.tools.is_everywhere = !app.map_art.tools.is_everywhere;
            },
        )),
        MapTool::Select => left.children(JOINS.map(|(key, name, image, join)| {
            one_of(look, key, image, name, tools.join == join, move |app, _| {
                app.map_art.tools.join = join;
            })
            .help_keys(act::held(join))
        })),
        MapTool::Object => left
            .children(entities::taken(app, look, layer))
            .child(toggle(
                look,
                "map-fitting",
                &icons::GRID,
                "Snap to Grid",
                tools.is_fitting,
                |app, _| {
                    app.map_art.tools.is_fitting = !app.map_art.tools.is_fitting;
                },
            ))
            .child(words(if app.entities.face(&tools.kind).is_some() {
                "Click to place it. Drag to draw a box."
            } else {
                "Drag to draw a box. Click to add a point."
            })),
        MapTool::Pick => left.child(words("Drag over the map to pick up tiles.")),
        MapTool::Hand => left.child(words("Drag to pan. Hold Space to pan with any tool.")),
        MapTool::Zoom => left.child(words("Click to zoom in, right-click to zoom out.")),
        _ => left,
    };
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
        .child(act_button(app, look, "map-solid", MapAct::Solid, art.shows_solid))
        .child(act_button(app, look, "map-grid", MapAct::Grid, art.has_grid))
        .child(act_button(app, look, "map-tiles", MapAct::Tiles, art.is_tiles_open))
        .child(more_menu(app, look, layer));
    row()
        .key("options")
        .w_full()
        .h(TALL)
        .pl(8.0)
        .pr(5.0)
        .gap(8.0)
        .items_center()
        .fill(look.page)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(left)
        .child(right)
}

/// What is put down next: the tiles, or the terrain.
fn held(app: &App, editor: &MapEditor, look: &Look) -> El {
    let tools = &app.map_art.tools;
    let sheet = editor.sheet().and_then(|it| it.1.as_ref().ok());
    let terrain = tools.terrain.and_then(|at| sheet?.set.terrains.get(at));
    let band = row().key("map-held").gap(6.0).items_center().pr(2.0);
    if let Some(it) = terrain {
        let color = crate::view::sprite::srgb(it.color);
        let face = it.face().and_then(|it| swatch(editor, &Stamp::one(Cell::new(it)), look, 24.0));
        return band
            .child(face.unwrap_or_else(|| rune::el().size(10.0, 10.0).radius(3.0).fill(color)))
            .child(text(it.name.clone()).font(SMALL).color(look.soft));
    }
    let size = [tools.stamp.w, tools.stamp.h];
    let words = if tools.stamp.is_empty() {
        "Choose tiles below".to_owned()
    } else if size == [1, 1] {
        tools.stamp.at([0, 0]).tile().map_or_else(String::new, |it| format!("Tile {it}"))
    } else {
        format!("{} × {}", size[0], size[1])
    };
    band.children(swatch(editor, &tools.stamp, look, 24.0))
        .child(text(words).font(SMALL).color(look.muted))
}

fn more_menu(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = look.icon_button("map-more", &icons::MORE, "More Actions", |_, _| {});
    let mut menu = popup_menu(app, "map-more", MapPopup::More, trigger).min_width(240.0);
    let groups: [&[MapAct]; 4] = [
        &[MapAct::Cut, MapAct::Copy, MapAct::Paste, MapAct::Delete],
        &[MapAct::ChooseAll, MapAct::ChooseNone, MapAct::Invert],
        &[MapAct::Moving, MapAct::OpenTiles],
        &[MapAct::Size, MapAct::Export],
    ];
    for (at, group) in groups.into_iter().enumerate() {
        if at > 0 {
            menu = menu.separator();
        }
        for act in group {
            menu = menu.item(act_item(app, *act));
        }
    }
    menu.build(&look.kit, layer)
}
