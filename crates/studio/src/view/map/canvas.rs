//! The canvas: the map, and what is drawn over it to work on it.

use rune::{
    Color, Cursor, Cx, Drag, El, ImageFilter, LineCap, Phase, PointerButton, PointerEvent, Shape,
    Tx, el, row, text,
};
use studio_core::map::{MapLayer, MapObject, MapTool, MapValue};
use studio_core::sprite::Area;

use super::{color_of, grip, is_for_objects, objects};
use crate::app::App;
use crate::camera::Camera;
use crate::maps::{AtMap, MapEditor, Part, press_at};
use crate::objects::Face;
use crate::pages::on_page;
use crate::theme::*;
use crate::view::marks::{Seen, ants, blocker, grid, over, seen_line};
use crate::view::viewport::{self, Sight};

/// From when on tiles have lines between them, and are marked if they are in the way.
const GRID_FROM: f32 = 7.0;
const SOLID_FROM: f32 = 3.0;
/// From when on objects are called by their names.
const NAMES_FROM: f32 = 0.6;
/// How large a point is that something is at.
const POINT: f32 = 5.0;

/// What a press on the canvas has begun, as it is kept in the drag.
const DRAWS: f32 = 0.0;
const PANS: f32 = 1.0;
const PICKS: f32 = 2.0;
const ZOOMS: f32 = 3.0;

pub fn canvas(app: &App, editor: &MapEditor, camera: &Camera, look: &Look, cx: &Cx<App>) -> El {
    let ([left, top, across, down], zoom) = (camera.place(), camera.zoom());
    let room = cx.layout_size_in(&app.tabs.scope(), "stage").unwrap_or_default();
    let (tools, map) = (&app.map_art, editor.map());
    let tile = map.tile.map(|it| it as f32 * zoom);
    let seen = Seen { left, top, zoom: tile, room };
    let pixels = Seen { left, top, zoom: [zoom, zoom], room };
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let picture = |part: &Part| {
        let [x, y] = seen.pixel([part.area.x, part.area.y]);
        let [w, h] = [part.area.w as f32 * tile[0], part.area.h as f32 * tile[1]];
        el().absolute(x, y).size(w, h).pixels(&part.pixels).image_filter(filter)
    };
    let mut stage = el()
        .key("stage")
        .role("image")
        .label("Map")
        .w_full()
        .h_full()
        .fill(look.block)
        .clip_rounded(0.0)
        .cursor(cursor(app, editor, camera))
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_drag(drag)
        .on_pointer_move_local(on_page(app, |app: &mut App, event: PointerEvent, tx: &mut Tx| {
            let mods = tx.mods();
            app.change_map(|it| {
                it.editor.hover = Some(press_at(it.camera, [event.x, event.y], mods).at);
            });
        }))
        .on_hover_change(on_page(app, |app: &mut App, is_over: bool, _: &mut Tx| {
            if let Some(editor) = app.map_mut().filter(|_| !is_over) {
                editor.hover = None;
            }
        }));
    stage = viewport::listen(stage, app, Sight::Page);
    let ground = el().absolute(left, top).size(across, down).fill(look.page);
    stage = stage.child(ground.key("picture").border(1.0, look.edge));
    // Before the canvas was laid out once, there is no telling what is in sight.
    let sight = pixels.part(Area::new(0, 0, map.pixels()[0], map.pixels()[1]));
    if room[0] > 0.0 && !sight.is_empty() {
        let part = editor.part(sight, zoom, tools);
        stage = stage.child(picture(&part).key("tiles"));
    }
    if tools.shows_solid && tile[0].min(tile[1]) >= SOLID_FROM {
        stage = stage.child(over(solid(editor, seen, look)));
    }
    if tools.has_grid && tile[0].min(tile[1]) >= GRID_FROM {
        stage = stage.child(over(grid(seen, map.area(), tile[0] >= 64.0)));
    }
    stage = stage.children(standing(app, editor, pixels));
    if let Some((face, at)) = objects::ghost(app, editor) {
        let area = studio_core::map::standing(face.size, at);
        stage = stage.child(sprite(face, area, pixels).key("ghost").group_opacity(0.6, 0.6));
    }
    let mut marks = Shape::new();
    for (at, layer) in map.layers.iter().enumerate().filter(|it| it.1.is_visible) {
        let is_here = at == editor.document.layer();
        marks = objects(marks, editor, layer, is_here, pixels, look);
        if zoom >= NAMES_FROM {
            stage = stage.children(names(editor, layer, is_here, pixels, look));
        }
    }
    marks = links(marks, editor, pixels, look);
    if let Some(part) = brush(app, editor) {
        stage = stage.child(picture(&part).key("brush").group_opacity(0.8, 0.8));
    }
    if let Some(mask) = editor.document.chosen() {
        marks = ants(marks, mask, seen, app.art.ants);
    }
    marks = held(marks, editor, pixels);
    marks = outline(marks, app, editor, seen);
    stage = stage.child(over(marks));
    el().key(format!("canvas {}", app.shown_path())).w_full().h_full().child(stage)
}

fn cursor(app: &App, editor: &MapEditor, camera: &Camera) -> Cursor {
    let tool = app.map_art.tools.tool;
    match tool {
        _ if camera.is_held() => return Cursor::Grabbing,
        _ if app.art.is_space => return Cursor::Grab,
        MapTool::Hand => return Cursor::Grab,
        MapTool::Zoom => return Cursor::ZoomIn,
        _ => {}
    }
    let document = &editor.document;
    let has_objects = document.at_layer().is_some_and(|it| !it.has_tiles());
    let Some(at) = editor.hover else { return Cursor::Crosshair };
    if has_objects && is_for_objects(tool) {
        let mut press = press_at(camera, [0.0; 2], Default::default());
        press.at = at;
        if document.corner_at(press).is_some() {
            return Cursor::Crosshair;
        }
        return match document.grip_at(press) {
            Some([0, 0]) => Cursor::Move,
            Some([_, 0]) => Cursor::ResizeEw,
            Some([0, _]) => Cursor::ResizeNs,
            Some([x, y]) if x == y => Cursor::ResizeNwse,
            Some(_) => Cursor::ResizeNesw,
            None if document.object_at(press).is_some() => Cursor::Move,
            None => Cursor::Crosshair,
        };
    }
    let is_inside = document.chosen().is_some_and(|it| it.has(document.place(at)));
    if tool == MapTool::Select && is_inside { Cursor::Move } else { Cursor::Crosshair }
}

fn drag(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    let (mods, button) = (tx.mods(), tx.button());
    app.change_map(|it| {
        let AtMap { editor, art, tools, camera } = it;
        let mut press = press_at(camera, [drag.x, drag.y], mods);
        press.is_other = button == PointerButton::Secondary;
        editor.hover = Some(press.at);
        if matches!(drag.phase, Phase::Down) {
            (tools.popup, art.note) = (None, None);
            let tool = tools.tools.tool;
            // Alt takes tiles from the map while something is drawn.
            drag.data = match tool {
                _ if viewport::is_pan(art.is_space, tx) => PANS,
                MapTool::Hand => PANS,
                MapTool::Zoom => ZOOMS,
                MapTool::Pick => PICKS,
                _ if mods.alt && tool.draws() => PICKS,
                _ => DRAWS,
            };
        }
        if drag.data == PANS {
            return viewport::pull(*camera, drag);
        }
        if drag.data == ZOOMS {
            if matches!(drag.phase, Phase::Up) && !drag.cancelled() {
                let at = Some([drag.x, drag.y]);
                if press.is_other || mods.alt { camera.further(at) } else { camera.closer(at) }
            }
            return;
        }
        let kept = tools.tools.tool;
        if drag.data == PICKS {
            // What was picked is put down next, with the tool that was used before.
            tools.tools.tool = MapTool::Pick;
        }
        let document = &mut editor.document;
        match drag.phase {
            Phase::Down => {
                if let Err(why) = document.press(&mut tools.tools, &editor.sheets, press) {
                    art.note = Some(why);
                }
            }
            Phase::Up if drag.cancelled() => document.cancel(),
            Phase::Up => {
                document.drag(&mut tools.tools, &editor.sheets, press);
                document.release(&mut tools.tools);
            }
            _ => document.drag(&mut tools.tools, &editor.sheets, press),
        }
        if drag.data == PICKS {
            let is_over = matches!(drag.phase, Phase::Up);
            tools.tools.tool = if is_over && kept == MapTool::Pick { MapTool::Stamp } else { kept };
        }
    });
}

/// Marks what is in the way, by its shape.
fn solid(editor: &MapEditor, seen: Seen, look: &Look) -> Shape {
    let map = editor.map();
    let part = seen.part(map.area());
    let color = look.red.ink.alpha(0.38);
    let [tw, th] = map.tile.map(|it| it as f32);
    let on = |[x, y]: [f32; 2]| seen.at([x / tw, y / th]);
    let mut shape = Shape::new();
    for y in part.y..part.bottom() {
        // Whole tiles beside each other are a single one.
        let mut from = part.x;
        for x in part.x..=part.right() {
            let all = if x < part.right() { map.blockers(&editor.sheets, [x, y]) } else { vec![] };
            let whole = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]]
                .map(|[x, y]| [x as f32 * tw, y as f32 * th]);
            if all.iter().any(|it| !it.is_platform && it.corners == whole) {
                continue;
            }
            if from < x {
                let [left, top] = seen.pixel([from, y]);
                let wide = (x - from) as f32 * seen.zoom[0];
                shape = shape.rect([left, top, wide, seen.zoom[1]], color);
            }
            from = x + 1;
            for it in all {
                let corners = it.corners.into_iter().map(on).collect();
                shape = blocker(shape, corners, it.is_platform, look);
            }
        }
    }
    shape
}

/// Where an object is on the canvas.
fn place(it: &MapObject, seen: Seen) -> [f32; 4] {
    let [x, y] = seen.pixel(it.at);
    [x, y, it.size[0] as f32 * seen.zoom[0], it.size[1] as f32 * seen.zoom[1]]
}

fn is_in_sight([x, y, w, h]: [f32; 4], seen: Seen) -> bool {
    x + w > -200.0 && y + h > -40.0 && x < seen.room[0] + 40.0 && y < seen.room[1] + 40.0
}

/// What something looks like, where it stands.
fn sprite(face: &Face, area: Area, seen: Seen) -> El {
    let [x, y] = seen.pixel([area.x, area.y]);
    let [wide, tall] = [area.w as f32 * seen.zoom[0], area.h as f32 * seen.zoom[1]];
    let filter = if seen.zoom[0] >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    el().absolute(x, y).size(wide, tall).pixels(&face.pixels).image_filter(filter).a11y_hidden()
}

/// The objects of the map whose class has a sprite, from the back to the front.
fn standing(app: &App, editor: &MapEditor, seen: Seen) -> Vec<El> {
    let mut all = Vec::new();
    for (layer, of) in editor.map().layers.iter().enumerate().filter(|it| it.1.is_visible) {
        let is_here = layer == editor.document.layer();
        for (at, it) in of.objects().iter().enumerate() {
            let Some(area) = editor.document.looks(it) else { continue };
            let Some(face) = app.objects.face(&it.kind) else { continue };
            let [x, y] = seen.pixel([area.x, area.y]);
            let [wide, tall] = [area.w as f32 * seen.zoom[0], area.h as f32 * seen.zoom[1]];
            if is_in_sight([x, y, wide, tall], seen) {
                let it = sprite(face, area, seen).key(format!("sprite {layer} {at}"));
                let strength = if is_here { 1.0 } else { 0.6 };
                all.push((area.bottom(), it.group_opacity(strength, strength)));
            }
        }
    }
    all.sort_by_key(|it| it.0);
    all.into_iter().map(|it| it.1).collect()
}

/// Points and boxes. Those of other layers are quieter.
fn objects(
    mut shape: Shape,
    editor: &MapEditor,
    layer: &MapLayer,
    is_here: bool,
    seen: Seen,
    look: &Look,
) -> Shape {
    let strength = if is_here { 1.0 } else { 0.5 };
    for it in layer.objects() {
        let area = place(it, seen);
        if !is_in_sight(area, seen) {
            continue;
        }
        let color = color_of(if it.kind.is_empty() { &it.name } else { &it.kind }, look);
        let [x, y, ..] = area;
        if it.is_point() {
            if editor.document.looks(it).is_some() {
                // What stands there says enough.
                continue;
            }
            let dot = |size: f32| [x - size, y - size, 2.0 * size, 2.0 * size];
            shape = shape
                .rounded_rect(dot(POINT + 2.0), POINT + 2.0, Color::BLACK.alpha(0.5 * strength))
                .rounded_rect(dot(POINT + 1.0), POINT + 1.0, Color::WHITE.alpha(strength))
                .rounded_rect(dot(POINT - 1.0), POINT - 1.0, color.alpha(strength));
            continue;
        }
        let corners: Vec<_> = it.outline().into_iter().map(|it| seen.pixel(it)).collect();
        shape = shape.fill(corners.clone(), color.alpha(0.18 * strength)).stroke_with(
            corners,
            true,
            1.5,
            LineCap::Butt,
            color.alpha(strength),
        );
    }
    shape
}

/// Where a line to an object goes: to the middle of its corners.
fn middle_of(it: &MapObject, seen: Seen) -> [f32; 2] {
    let corners = it.outline();
    let sum = |side: usize| corners.iter().map(|it| it[side] as f32).sum::<f32>();
    seen.at([0, 1].map(|side| sum(side) / corners.len() as f32))
}

/// Lines with an arrow from objects to those that their values lead to.
fn links(mut shape: Shape, editor: &MapEditor, seen: Seen, look: &Look) -> Shape {
    let map = editor.map();
    // What has a sprite is led to by that, and not by its feet.
    let middle = |it: &MapObject| {
        let middle = |it: Area| [(it.x * 2 + it.w) as f32 / 2.0, (it.y * 2 + it.h) as f32 / 2.0];
        editor.document.looks(it).map_or_else(|| middle_of(it, seen), |it| seen.at(middle(it)))
    };
    let shown = map.layers.iter().filter(|it| it.is_visible).flat_map(MapLayer::objects);
    for it in shown {
        for (_, value) in &it.values {
            let MapValue::Object(name) = value else { continue };
            let Some(other) = map.object_named(name) else { continue };
            let (from, to) = (middle(it), middle(other));
            let far = (to[0] - from[0]).hypot(to[1] - from[1]);
            if far < 12.0 {
                continue;
            }
            let ahead = [(to[0] - from[0]) / far, (to[1] - from[1]) / far];
            // It keeps a little away from both, where a point has its dot and a sprite its edge.
            let edge = |of: &MapObject| {
                editor.document.looks(of).map(|it| {
                    let half = [it.w as f32 * seen.zoom[0] / 2.0, it.h as f32 * seen.zoom[1] / 2.0];
                    let reach = |side: usize| half[side] / ahead[side].abs().max(0.001);
                    reach(0).min(reach(1)) + 4.0
                })
            };
            let (left, right) = (edge(it).unwrap_or(0.0), edge(other).unwrap_or(POINT + 4.0));
            if left + right + 9.0 > far {
                continue;
            }
            let from = [0, 1].map(|side| from[side] + ahead[side] * left);
            let tip = [0, 1].map(|side| to[side] - ahead[side] * right);
            let wing = |by: f32| {
                [tip[0] - ahead[0] * 9.0 - ahead[1] * by, tip[1] - ahead[1] * 9.0 + ahead[0] * by]
            };
            let end = [tip[0] - ahead[0] * 7.0, tip[1] - ahead[1] * 7.0];
            let color = color_of(if it.kind.is_empty() { &it.name } else { &it.kind }, look);
            shape = shape
                .segment(from, end, 4.0, LineCap::Butt, Color::BLACK.alpha(0.35))
                .segment(from, end, 2.0, LineCap::Butt, color)
                .fill(vec![tip, wing(5.0), wing(-5.0)], color);
        }
    }
    shape
}

/// What objects are called, over them.
fn names(editor: &MapEditor, layer: &MapLayer, is_here: bool, seen: Seen, look: &Look) -> Vec<El> {
    let named = layer.objects().iter().enumerate().filter_map(|(at, it)| {
        let area = place(it, seen);
        let words = if it.name.is_empty() { &it.kind } else { &it.name };
        if words.is_empty() || !is_in_sight(area, seen) {
            return None;
        }
        let color = color_of(if it.kind.is_empty() { &it.name } else { &it.kind }, look);
        let [x, y] = match editor.document.looks(it).filter(|_| it.is_point()) {
            Some(it) => {
                let [x, y] = seen.pixel([it.x, it.y]);
                [x, y - 19.0]
            }
            None if it.is_point() => [area[0] + 11.0, area[1] - 8.0],
            None => [area[0], area[1] - 19.0],
        };
        Some(
            row()
                .key(format!("name {} {at}", layer.name))
                .absolute(x, y)
                .h(16.0)
                .px(5.0)
                .items_center()
                .radius(4.0)
                .fill(look.page)
                .border(1.0, color.alpha(0.6))
                .group_opacity(if is_here { 1.0 } else { 0.6 }, 1.0)
                .child(text(words.clone()).font(BADGE).color(color))
                .a11y_hidden(),
        )
    });
    named.collect()
}

/// The object that is chosen, with what its sides are pulled by.
fn held(mut shape: Shape, editor: &MapEditor, seen: Seen) -> Shape {
    let Some(it) = editor.document.at_object() else { return shape };
    let [x, y, w, h] = place(it, seen);
    if let Some(area) = editor.document.looks(it).filter(|_| it.is_point()) {
        let [left, top] = seen.pixel([area.x, area.y]);
        let [right, bottom] = seen.pixel([area.right(), area.bottom()]);
        return seen_line(
            shape,
            vec![[left, top], [right, top], [right, bottom], [left, bottom]],
            true,
        );
    }
    if it.is_point() {
        let far = POINT + 5.0;
        let ring = (0..24).map(|at| {
            let turn = at as f32 / 24.0 * std::f32::consts::TAU;
            [x + far * turn.cos(), y + far * turn.sin()]
        });
        return seen_line(shape, ring.collect(), true);
    }
    let corners: Vec<_> = it.outline().into_iter().map(|it| seen.pixel(it)).collect();
    shape = seen_line(shape, corners.clone(), true);
    if !it.corners.is_empty() {
        let next = corners.iter().cycle().skip(1);
        for (a, b) in corners.iter().zip(next) {
            let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let dot = |size: f32| [at[0] - size, at[1] - size, 2.0 * size, 2.0 * size];
            shape = shape.rounded_rect(dot(3.0), 3.0, Color::BLACK.alpha(0.5)).rounded_rect(
                dot(2.0),
                2.0,
                Color::WHITE,
            );
        }
        return corners.into_iter().fold(shape, grip);
    }
    let sides = [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)];
    sides
        .into_iter()
        .fold(shape, |shape, (a, b)| grip(shape, [x + w * a as f32 / 2.0, y + h * b as f32 / 2.0]))
}

/// Whether something would be put down where the pointer is.
fn is_drawing(app: &App, editor: &MapEditor) -> bool {
    let tool = app.map_art.tools.tool;
    let has_tiles = editor.document.at_layer().is_some_and(MapLayer::has_tiles);
    has_tiles && (tool.draws() || tool == MapTool::Pick) && !app.art.is_space
}

/// What the brush would put down where the pointer is.
fn brush(app: &App, editor: &MapEditor) -> Option<Part> {
    let at = editor.hover.filter(|_| is_drawing(app, editor))?;
    let path = editor.document.at_layer()?.tiles()?;
    let tools = &app.map_art.tools;
    let (_, cells) = editor.document.preview(tools, &editor.sheets, at);
    editor.small(cells, path)
}

/// The places that the brush reaches.
fn outline(shape: Shape, app: &App, editor: &MapEditor, seen: Seen) -> Shape {
    let Some(at) = editor.hover.filter(|_| is_drawing(app, editor)) else { return shape };
    let area = editor.document.preview(&app.map_art.tools, &editor.sheets, at).0;
    let [x, y] = seen.pixel([area.x, area.y]);
    let [right, bottom] = seen.pixel([area.right(), area.bottom()]);
    seen_line(shape, vec![[x, y], [right, y], [right, bottom], [x, bottom]], true)
}
