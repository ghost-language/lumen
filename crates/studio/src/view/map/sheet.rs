//! The tiles, under the map. A drag over them takes a block of them.

use rune::{
    Color, Cursor, Cx, Drag, El, ImageFilter, LineCap, Phase, PointerButton, PointerPress,
    ScrollSpec, Shape, Tx, col, el, icon, row, text,
};
use rune_kit::{MenuItem, ScrollBar, context_menu};
use studio_core::map::{Brush, Cell, MapTool, Sheet, Stamp};
use studio_core::sprite::{Area, Mask};

use super::layers::of_object;
use super::{act_button, popup_menu, swatch, tile_items};
use crate::app::App;
use crate::camera::Camera;
use crate::icons;
use crate::map_act::MapAct;
use crate::maps::{MapEditor, MapPopup};
use crate::parts::line;
use crate::theme::*;
use crate::view::keys::roams;
use crate::view::marks::{Seen, blocker, grid, over};
use crate::view::sprite::{divider, drop_down, srgb};
use crate::view::viewport::{self, Sight};

/// How tall the band with the buttons is.
const HEAD: f32 = 34.0;
/// How tall it is at least, and how far what is said over the tiles is from its edge.
const LEAST: f32 = 110.0;
const PAD: f32 = 10.0;

pub fn sheet(
    app: &App,
    editor: &MapEditor,
    look: &Look,
    cx: &Cx<App>,
    most: f32,
    layer: &mut Vec<El>,
) -> El {
    let body = match editor.sheet() {
        Some((path, Ok(sheet))) => tiles(app, editor, path, sheet, look, cx),
        Some((_, Err(why))) => empty("Can't load the tileset", why, look),
        None if editor.map().layers.is_empty() => {
            empty("No layers yet", "Click + in Layers to add a tile or object layer.", look)
        }
        None => empty("This is an object layer", "Select a tile layer to draw with tiles.", look),
    };
    let objects = editor.document.at_layer().filter(|it| !it.has_tiles());
    let body = match brushes(app, editor, look, layer) {
        Some(brushes) if objects.is_none() => {
            row().w_full().grow(1.0).min_h(0.0).child(body.w(0.0)).child(brushes)
        }
        _ => body,
    };
    let body = match (objects, editor.document.at_object()) {
        (None, _) => body,
        (_, Some(it)) => of_object(app, editor, look, it, layer),
        (Some(_), None) => empty(
            "No object selected",
            "Click an object on the map, or drag with the Object tool to create one.",
            look,
        ),
    };
    col()
        .key("tiles-dock")
        .w_full()
        .h(app.map_art.tall.clamp(LEAST, most.max(LEAST)))
        .fill(look.page)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(head(app, editor, look, layer))
        .child(body)
        .child(edge(most))
}

fn empty(title: &str, more: &str, look: &Look) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(3.0)
        .child(text(title.to_owned()).font(HEADING).color(look.soft))
        .child(text(more.to_owned()).font(SMALL).color(look.muted))
}

/// Its upper edge, which makes it taller.
fn edge(most: f32) -> El {
    el().key("tiles-edge")
        .pin(Some(0.0), Some(-3.0), Some(0.0), None)
        .h(6.0)
        .cursor(Cursor::ResizeNs)
        .hit()
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            let tall = &mut app.map_art.tall;
            if matches!(drag.phase, Phase::Down) {
                drag.data = *tall;
            }
            *tall = (drag.data - drag.dy).clamp(LEAST, most.max(LEAST));
        })
}

fn head(app: &App, editor: &MapEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let mut left = row()
        .key("sheet-tools")
        .gap(6.0)
        .items_center()
        .grow(1.0)
        .w(0.0)
        .scroll_x()
        .scroll_fade(rune::ScrollFade::strength(20.0));
    let close = look.icon_button("tiles-close", &icons::CLOSE, "Hide Tileset", |app, tx| {
        MapAct::Tiles.run(app, tx);
    });
    let band = row()
        .w_full()
        .h(HEAD)
        .px(6.0)
        .gap(6.0)
        .items_center()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line);
    if editor.document.at_layer().is_some_and(|it| !it.has_tiles()) {
        let name = text("Object").font(HEADING).color(look.muted).pl(4.0).grow(1.0);
        return band
            .child(name)
            .child(act_button(app, look, "copy-object", MapAct::CopyObject, false))
            .child(act_button(app, look, "delete-object", MapAct::Delete, false))
            .child(divider(look))
            .child(close);
    }
    left = left.child(text("Tileset").font(HEADING).color(look.muted).pl(4.0).pr(2.0));
    if let Some((path, sheet)) = editor.sheet() {
        let name = path.rsplit_once('/').map_or(path, |it| it.1);
        let trigger = drop_down(look, name, "Layer tileset").key("sheet");
        let menu = popup_menu(app, "sheet-menu", MapPopup::Sheet, trigger).min_width(200.0);
        let menu = tile_items(app, menu, App::change_sheet);
        left = left.child(menu.build(&look.kit, layer));
        if let Ok(sheet) = sheet {
            left = left.children(terrains(app, editor, sheet, look));
        }
    }
    let zoom =
        editor.sheet().and_then(|it| Some((it.0, it.1.as_ref().ok()?))).map(|(path, sheet)| {
            look_at(app, path, sheet, |camera| {
                viewport::controls(camera, Sight::Tiles, false, look)
            })
        });
    let right = row()
        .items_center()
        .child(act_button(app, look, "open-tiles", MapAct::OpenTiles, false))
        .child(divider(look))
        .children(zoom)
        .child(divider(look))
        .child(close);
    band.child(left).child(right)
}

/// What finds its own edges, to be drawn with.
fn terrains(app: &App, editor: &MapEditor, sheet: &Sheet, look: &Look) -> Option<El> {
    let all = &sheet.set.terrains;
    let chip = |(at, it): (usize, &studio_core::map::Terrain)| {
        let is_taken = app.map_art.tools.terrain == Some(at);
        let shown = it.face().and_then(|it| swatch(editor, &Stamp::one(Cell::new(it)), look, 16.0));
        let spot = shown.unwrap_or_else(|| el().size(10.0, 10.0).radius(3.0).fill(srgb(it.color)));
        let chip = row()
            .key(format!("terrain {at}"))
            .role("button")
            .focusable(true)
            .label(format!("Draw with {}", it.name))
            .help(format!("Draw with {} (auto tiles)", it.name))
            .checked(is_taken)
            .h(24.0)
            .px(6.0)
            .gap(5.0)
            .items_center()
            .radius(6.0)
            .child(spot)
            .child(text(it.name.clone()).font(SMALL).color(if is_taken {
                look.ink
            } else {
                look.soft
            }))
            .on_press(move |app: &mut App| {
                let tools = &mut app.map_art.tools;
                tools.terrain = (tools.terrain != Some(at)).then_some(at);
                if !tools.tool.draws() || tools.tool == MapTool::Eraser {
                    app.take_map_tool(MapTool::Stamp);
                }
            });
        if is_taken { look.raise(chip, 6.0) } else { chip.hover(look.hover) }
    };
    (!all.is_empty()).then(|| {
        row()
            .key("terrains")
            .items_center()
            .gap(2.0)
            .child(divider(look))
            .children(all.iter().enumerate().map(chip))
    })
}

/// The brushes that are kept with the map, for the sheet of the layer.
fn brushes(app: &App, editor: &MapEditor, look: &Look, layer: &mut Vec<El>) -> Option<El> {
    let path = editor.sheet()?.0;
    let all = editor.map().brushes.iter().enumerate().filter(|it| it.1.tiles == path);
    let button = |(at, it): (usize, &Brush)| {
        let tools = &app.map_art.tools;
        let is_taken = tools.terrain.is_none() && tools.stamp == it.stamp;
        let name = format!("Brush of {} × {} tiles", it.stamp.w, it.stamp.h);
        let stamp = it.stamp.clone();
        let button = row()
            .key(format!("brush {at}"))
            .role("button")
            .focusable(true)
            .label(name.clone())
            .help(name)
            .checked(is_taken)
            .size(44.0, 44.0)
            .center()
            .radius(CONTROL)
            .children(swatch(editor, &it.stamp, look, 34.0))
            .on_press(move |app: &mut App| {
                let tools = &mut app.map_art.tools;
                (tools.stamp, tools.terrain) = (stamp.clone(), None);
                if !tools.tool.draws() {
                    app.take_map_tool(MapTool::Stamp);
                }
            })
            .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
                app.map_art.brush_menu = Some((at, point));
            });
        if is_taken { look.raise(button, CONTROL) } else { button.hover(look.hover) }
    };
    let all: Vec<El> = all.map(button).collect();
    if all.is_empty() {
        return None;
    }
    let list =
        roams(row().key("brush-list")).w_full().px(6.0).pb(8.0).gap(2.0).flex_wrap().children(all);
    let list = match app.map_art.brush_menu {
        None => list,
        Some((at, point)) => {
            let delete = MenuItem::new("Delete Brush").icon(&icons::DELETE).danger(true);
            context_menu("brush-menu", list, Some(point))
                .min_width(170.0)
                .on_close(|app: &mut App| app.map_art.brush_menu = None)
                .item(delete.on_select(move |app: &mut App| {
                    app.map_art.brush_menu = None;
                    app.change_map(|it| it.editor.document.delete_brush(at));
                }))
                .build(&look.kit, layer)
        }
    };
    Some(
        col()
            .key("brushes")
            .w(154.0)
            .h_full()
            .border_sides([0.0, 0.0, 0.0, 1.0], look.line)
            .scroll(ScrollSpec::default())
            .child(line("Brushes", HEADING, look.muted).px(12.0).pt(9.0).pb(4.0))
            .child(list)
            .scroll_bar_styled(look.bar()),
    )
}

fn tiles(
    app: &App,
    editor: &MapEditor,
    path: &str,
    sheet: &Sheet,
    look: &Look,
    cx: &Cx<App>,
) -> El {
    let (art, set) = (&app.map_art, &sheet.set);
    let room = cx.layout_size_in(&app.tabs.scope(), "tiles-stage").unwrap_or_default();
    let ([left, top, ..], zoom, is_held) = look_at(app, path, sheet, |camera| {
        camera.set_room(room);
        (camera.place(), camera.zoom(), camera.is_held())
    });
    let cursor = match app.art.is_space {
        _ if is_held => Cursor::Grabbing,
        true => Cursor::Grab,
        false => Cursor::Crosshair,
    };
    let [wide, tall] = [sheet.picture.width(), sheet.picture.height()].map(|it| it as f32 * zoom);
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let columns = sheet.grid();
    let step = [set.tile[0] + set.spacing, set.tile[1] + set.spacing].map(|it| it as f32 * zoom);
    let margin = set.margin as f32 * zoom;
    let seen = Seen { left: margin, top: margin, zoom: step, room: [wide, tall] };
    let mut picture =
        el().key(format!("sheet {path}"))
            .role("image")
            .label("Tileset")
            .absolute(left, top)
            .size(wide, tall)
            .fill(look.block)
            .children(editor.pictures.get(path).map(|it| {
                el().absolute(0.0, 0.0).size(wide, tall).pixels(it).image_filter(filter)
            }));
    if art.shows_solid {
        let marks = set.solid.iter().fold(Shape::new(), |shape, tile| {
            let place = set.place(*tile, columns[0]);
            let Some(it) = set.shape(*tile) else { return shape };
            let on = |[x, y]: [i32; 2]| [place.x + x, place.y + y].map(|it| it as f32 * zoom);
            blocker(shape, it.outline(set.tile).into_iter().map(on).collect(), it.is_platform, look)
        });
        picture = picture.child(over(marks));
    }
    if set.spacing == 0 && step[0] >= 8.0 {
        picture = picture.child(over(grid(seen, Area::new(0, 0, columns[0], columns[1]), false)));
    }
    let chosen = &art.tools.stamp;
    let is_in = |[x, y]: [i32; 2]| {
        let tile = (y * columns[0] + x) as u32;
        chosen.cells.iter().any(|it| it.tile() == Some(tile))
    };
    let has_stamp = art.tools.terrain.is_none() && chosen.cells.len() <= 1024;
    if has_stamp && !chosen.is_empty() {
        // Only the rows that something is in have to be looked at.
        let places = chosen.cells.iter().filter_map(|it| it.tile()).map(|it| {
            Area::new(it as i32 % columns[0].max(1), it as i32 / columns[0].max(1), 1, 1)
        });
        let area = places.reduce(Area::with).unwrap_or_default();
        let edges = Mask::from_fn(area, is_in).edges();
        let mut marks = Shape::new();
        for [from, to] in &edges {
            let (from, to) = (seen.pixel(*from), seen.pixel(*to));
            marks = marks.segment(from, to, 4.0, LineCap::Square, Color::BLACK.alpha(0.55));
        }
        for [from, to] in &edges {
            let (from, to) = (seen.pixel(*from), seen.pixel(*to));
            marks = marks.segment(from, to, 2.0, LineCap::Square, look.blue.ink);
        }
        picture = picture.child(over(marks));
    }
    let place = move |[x, y]: [f32; 2]| {
        let part = |at: f32, side: usize| {
            (((at - margin) / step[side]).floor() as i32).clamp(0, (columns[side] - 1).max(0))
        };
        [part(x, 0), part(y, 1)]
    };
    let drag = move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
        if viewport::pan(app, Sight::Tiles, drag, tx) || columns[0] == 0 || columns[1] == 0 {
            return;
        }
        let to = [drag.x - left, drag.y - top];
        let from = [to[0] - drag.dx, to[1] - drag.dy];
        if !(0.0..wide).contains(&from[0]) || !(0.0..tall).contains(&from[1]) {
            return;
        }
        let (from, to) = (place(from), place(to));
        let area = Area::between(from, to);
        let cells = area.pixels().map(|[x, y]| Cell::new((y * columns[0] + x) as u32)).collect();
        let tools = &mut app.map_art.tools;
        (tools.stamp, tools.terrain) = (Stamp { w: area.w, h: area.h, cells }, None);
        if matches!(drag.phase, Phase::Down)
            && matches!(
                tools.tool,
                MapTool::Eraser
                    | MapTool::Pick
                    | MapTool::Select
                    | MapTool::Hand
                    | MapTool::Zoom
                    | MapTool::Object
            )
        {
            app.take_map_tool(MapTool::Stamp);
        }
    };
    let none = (columns[0] == 0 || columns[1] == 0).then(|| {
        row().gap(6.0).items_center().child(icon(&icons::HELP, 12.0).color(look.red.ink)).child(
            line(
                "The image is smaller than one tile. Edit the tileset to change the tile size.",
                SMALL,
                look.muted,
            ),
        )
    });
    let stage = el()
        .key("tiles-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .cursor(cursor)
        .pointer_buttons([PointerButton::Middle])
        .on_drag(drag)
        .child(picture);
    let stage = viewport::listen(stage, app, Sight::Tiles);
    let none = none.map(|it| it.padding(PAD));
    col().w_full().grow(1.0).min_h(0.0).children(none).child(stage)
}

/// The sheet is seen from where it was, and another one as large as the last.
fn look_at<T>(app: &App, path: &str, sheet: &Sheet, see: impl FnOnce(&Camera) -> T) -> T {
    let size = [sheet.picture.width(), sheet.picture.height()];
    let new =
        |[wide, tall]: [u32; 2], zoom: Option<f32>| Camera::list(wide, tall, zoom.unwrap_or(2.0));
    app.map_art.looking.at(path, size, new, see)
}

impl App {
    /// Takes the tiles of the layer from another sheet, or from a picture.
    fn change_sheet(&mut self, path: &str) {
        self.map_art.popup = None;
        let tile = self.map().map_or([16, 16], |it| it.map().tile);
        let folder = self.opened().map(|it| it.file.folder().to_owned()).unwrap_or_default();
        let path = match self.sheet_for(path, tile) {
            Ok(path) => studio_core::map::path_from(&folder, &path),
            Err(why) => return self.art.note = Some(why),
        };
        self.change_map(|it| {
            let at = it.editor.document.layer();
            it.editor.document.edit_layer("Tiles", at, |layer| {
                if let studio_core::map::Content::Tiles { tiles, .. } = &mut layer.content {
                    *tiles = path;
                }
            });
        });
    }
}
