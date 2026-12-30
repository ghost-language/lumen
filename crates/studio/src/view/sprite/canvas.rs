//! The canvas: the sprite, and what is drawn over it to work on it.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{
    Color, Cursor, Cx, Drag, El, ImageFilter, LineCap, Phase, Pixels, PointerButton, PointerEvent,
    Shape, Tx, el, row, text,
};
use studio_core::sprite::{Area, Brush, Grip, Lattice, Mask, Place, Rgba, Slice, Tip, Tool};

use super::srgb;
use crate::app::App;
use crate::art::{Asking, Editor, touch, touch_of};
use crate::camera::Camera;
use crate::pages::on_page;
use crate::theme::*;
use crate::view::keys::{Turn, turns};
use crate::view::marks::{Seen, ants, grid, over, seen_line};
use crate::view::viewport::{self, Sight};

/// From when on the pixels have lines between them.
const GRID_FROM: f32 = 8.0;
/// How large a grip is that a piece is pulled by.
const GRIP: f32 = 7.0;

/// What a press on the canvas has begun, as it is kept in the drag.
const DRAWS: f32 = 0.0;
const PANS: f32 = 1.0;
const PICKS: f32 = 2.0;
const ZOOMS: f32 = 3.0;
const WRITES: f32 = 4.0;
const SHIFTS: f32 = 5.0;

pub fn canvas(app: &App, editor: &Editor, camera: &Camera, look: &Look, cx: &Cx<App>) -> El {
    let ([left, top, across, down], zoom) = (camera.place(), camera.zoom());
    let room = cx.layout_size_in(&app.tabs.scope(), "stage").unwrap_or_default();
    let seen = Seen { left, top, zoom: [zoom, zoom], room };
    let (art, sprite) = (&app.art, editor.sprite());
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let picture = |pixels: &Pixels, x: f32, y: f32| {
        el().absolute(x, y).size(across, down).pixels(pixels).image_filter(filter)
    };
    let ground = el()
        .absolute(left, top)
        .size(across, down)
        .pixels_tile(&look.checks, [16.0, 16.0])
        .image_filter(ImageFilter::Nearest);
    let mut stage = el()
        .key("stage")
        .role("image")
        .label("Canvas")
        .w_full()
        .h_full()
        .fill(look.block)
        .clip_rounded(0.0)
        .cursor(cursor(app, editor, camera))
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_drag(drag)
        .on_pointer_move_local(on_page(app, hover))
        .on_hover_change(on_page(app, |app: &mut App, is_over: bool, _: &mut Tx| {
            if let Some(editor) = app.sprite_mut().filter(|_| !is_over) {
                editor.hover = None;
            }
        }));
    stage = viewport::listen(stage, app, Sight::Page);
    // The tiles around it are the same picture.
    let again = &art.tools.again;
    // In a sheet each tile goes on by itself, which is seen in the corner.
    let by_tile = editor.document.lattice().filter(|_| art.tools.is_in_tile);
    let [wide, tall] = [again.tiles_across, again.tiles_down]
        .map(|it| if it && by_tile.is_none() { 1 } else { 0 });
    for (x, y) in (-tall..=tall).flat_map(|y| (-wide..=wide).map(move |x| (x, y))) {
        if (x, y) != (0, 0) {
            let at = [left + x as f32 * across, top + y as f32 * down];
            stage = stage.child(picture(&editor.pixels, at[0], at[1]).group_opacity(0.55, 0.55));
        }
    }
    stage = stage.child(ground.key("picture"));
    let reference = sprite.reference.as_ref().filter(|it| it.is_visible);
    if let Some((it, (_, pixels))) = reference.zip(editor.reference.as_ref()) {
        let area = it.area();
        let [x, y] = seen.pixel([area.x, area.y]);
        let opacity = f32::from(it.opacity) / 255.0;
        let picture = el()
            .key("reference")
            .absolute(x, y)
            .size(area.w as f32 * zoom, area.h as f32 * zoom)
            .pixels(pixels)
            .image_filter(ImageFilter::Linear)
            .group_opacity(opacity, opacity);
        stage = stage.child(picture);
    }
    if let Some(onion) = &editor.onion {
        stage = stage.child(picture(onion, left, top));
    }
    stage = stage.child(picture(&editor.pixels, left, top));
    let whole = sprite.area();
    if art.has_grid && zoom >= GRID_FROM {
        stage = stage.child(over(grid(seen, whole, zoom >= 16.0)));
    }
    if let Some(lattice) = editor.document.lattice().filter(|_| art.has_grid) {
        stage = stage.child(over(tiles(seen, lattice, whole)));
    }
    let mut marks = Shape::new();
    if let Some((sheet, _)) = editor.sheet.as_ref().zip(by_tile) {
        marks = home(marks, sheet.set.lattice().area(sheet.tile), seen, look);
    }
    if let Some(mask) = editor.document.chosen() {
        marks = ants(marks, mask, seen, art.ants);
    }
    marks = corners(marks, editor, seen);
    let has_slices = art.tools.tool == Tool::Slice;
    if has_slices {
        marks = slices(marks, editor, seen, look);
    }
    marks = held(marks, app, editor, seen);
    if editor.play.is_none() {
        marks = brush(marks, app, editor, seen);
    }
    stage = stage.child(over(marks));
    if has_slices {
        stage = stage.children(names(editor, seen, look));
    }
    if by_tile.is_none() {
        stage = stage.children(axis(app, seen, whole, true, look));
        stage = stage.children(axis(app, seen, whole, false, look));
    }
    el().key(format!("canvas {}", app.shown_path())).w_full().h_full().child(stage)
}

fn cursor(app: &App, editor: &Editor, camera: &Camera) -> Cursor {
    let art = &app.art;
    match art.tools.tool {
        _ if camera.is_held() => return Cursor::Grabbing,
        _ if art.is_space => return Cursor::Grab,
        Tool::Hand => return Cursor::Grab,
        Tool::Zoom => return Cursor::ZoomIn,
        _ => {}
    }
    let Some(at) = editor.hover else { return Cursor::Crosshair };
    let touch = studio_core::sprite::Touch { at, reach: 7.0 / camera.zoom(), ..Default::default() };
    let grip = match art.tools.tool {
        _ if art.asking == Some(Asking::Reference) => return Cursor::Move,
        Tool::Text => return Cursor::Text,
        Tool::Slice => editor.document.slice_grip(touch),
        _ => editor.document.grip_at(&art.tools, touch),
    };
    match grip {
        Some(Grip::Inside) => Cursor::Move,
        Some(Grip::Turn) => Cursor::Alias,
        Some(Grip::Side(_, 0)) => Cursor::ResizeEw,
        Some(Grip::Side(0, _)) => Cursor::ResizeNs,
        Some(Grip::Side(x, y)) if x == y => Cursor::ResizeNwse,
        Some(Grip::Side(..)) => Cursor::ResizeNesw,
        None if art.tools.tool == Tool::Move => Cursor::Move,
        None => Cursor::Crosshair,
    }
}

fn hover(app: &mut App, event: PointerEvent, tx: &mut Tx) {
    let mods = tx.mods();
    let Some((editor, art, camera)) = app.at_work() else { return };
    let touch = touch(camera, [event.x, event.y], mods, art);
    editor.hover = Some(touch.at);
    if editor.document.is_waiting() {
        editor.document.hover(&art.tools, touch);
        editor.refresh(art);
    }
}

fn drag(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    let (mods, button) = (tx.mods(), tx.button());
    let Some((editor, art, camera)) = app.at_work() else { return };
    let touch = touch_of(camera, drag, mods, art);
    editor.hover = Some(touch.at);
    if matches!(drag.phase, Phase::Down) {
        art.popup = None;
        art.note = None;
        let tool = art.tools.tool;
        // Alt takes a colour while something is drawn. It has other work where pixels are chosen.
        let is_picking = tool == Tool::Picker
            || mods.alt && (tool.has_brush() || matches!(tool, Tool::Fill | Tool::Gradient));
        drag.data = match tool {
            _ if viewport::is_pan(art.is_space, tx) => PANS,
            Tool::Hand => PANS,
            _ if art.asking == Some(Asking::Reference) => SHIFTS,
            Tool::Text => WRITES,
            Tool::Zoom => ZOOMS,
            _ if is_picking => PICKS,
            _ => DRAWS,
        };
    }
    let is_back = button == PointerButton::Secondary;
    if drag.data == PANS {
        return viewport::pull(camera, drag);
    }
    if drag.data == ZOOMS {
        if matches!(drag.phase, Phase::Up) && !drag.cancelled() {
            let at = Some([drag.x, drag.y]);
            if is_back || mods.alt { camera.further(at) } else { camera.closer(at) }
        }
        return;
    }
    if drag.data == WRITES {
        if matches!(drag.phase, Phase::Up) && !drag.cancelled() {
            app.begin_text(touch.pixel(), tx);
        }
        return;
    }
    if drag.data == SHIFTS {
        let at = [0, 1].map(|side| touch.at[side].round() as i32);
        if let Some(reference) = &editor.sprite().reference {
            if matches!(drag.phase, Phase::Down) {
                art.shift = [reference.at[0] - at[0], reference.at[1] - at[1]];
            }
            let at = [at[0] + art.shift[0], at[1] + art.shift[1]];
            editor.document.slide("Move Reference Image", |sprite| {
                if let Some(it) = &mut sprite.reference {
                    it.at = at;
                }
            });
            editor.refresh(art);
        }
        return;
    }
    if drag.data == PICKS {
        let color = editor.document.color_at(touch.pixel(), art.tools.is_all_layers || mods.alt);
        if color[3] > 0 {
            art.set_color(color, is_back);
        }
        return;
    }
    let touch = studio_core::sprite::Touch { is_other: is_back, ..touch };
    match drag.phase {
        Phase::Down => {
            if editor.play.is_some() {
                editor.play_or_stop();
            }
            let whole = editor.sprite().area();
            if let Some(sheet) = &mut editor.sheet
                && let Some(tile) = sheet.set.lattice().at(touch.pixel(), whole)
            {
                sheet.tile = tile;
            }
            if let Err(why) = editor.document.press(&art.tools, touch) {
                art.note = Some(why);
            }
        }
        Phase::Up if drag.cancelled() => editor.document.cancel(),
        Phase::Up => {
            editor.document.drag(&art.tools, touch);
            editor.document.release(&art.tools);
        }
        _ => editor.document.drag(&art.tools, touch),
    }
    editor.refresh(art);
    if art.tools.tool == Tool::Spray {
        tx.wake_after(std::time::Duration::from_millis(33));
    }
}

/// The corners of a polygon that is being chosen, and the way of the lasso.
fn corners(shape: Shape, editor: &Editor, seen: Seen) -> Shape {
    let Some(corners) = editor.document.corners() else { return shape };
    let middle = |at: &[i32; 2]| seen.at(at.map(|it| it as f32 + 0.5));
    seen_line(shape, corners.iter().map(middle).collect(), false)
}

/// The slices of the sprite.
fn slices(mut shape: Shape, editor: &Editor, seen: Seen, look: &Look) -> Shape {
    for (at, it) in editor.sprite().slices.iter().enumerate() {
        let is_chosen = editor.document.slice() == Some(at);
        let corners = corners_of(it.area, seen);
        let fill = look.blue.ink.alpha(if is_chosen { 0.22 } else { 0.1 });
        shape = shape
            .fill(corners.clone(), fill)
            .stroke_with(corners.clone(), true, 3.0, LineCap::Butt, Color::BLACK.alpha(0.3))
            .stroke_with(corners, true, 1.5, LineCap::Butt, look.blue.ink);
    }
    shape
}

/// What they are called, over them.
fn names(editor: &Editor, seen: Seen, look: &Look) -> Vec<El> {
    let named = |it: &Slice| {
        let [x, y] = seen.pixel([it.area.x, it.area.y]);
        row()
            .key(format!("slice {}", it.name))
            .absolute(x, y - 19.0)
            .h(16.0)
            .px(5.0)
            .items_center()
            .radius(4.0)
            .fill(look.page)
            .border(1.0, look.blue.ink.alpha(0.6))
            .child(text(it.name.clone()).font(BADGE).color(look.blue.ink))
            .a11y_hidden()
    };
    editor.sprite().slices.iter().map(named).collect()
}

/// The box that a piece or a slice is pulled by.
fn held(mut shape: Shape, app: &App, editor: &Editor, seen: Seen) -> Shape {
    let (document, tool) = (&editor.document, app.art.tools.tool);
    if let Some(it) = document.at_slice().filter(|_| tool == Tool::Slice) {
        return grips(shape, Place::of(it.area), seen);
    }
    let is_held = tool == Tool::Move || tool.selects() && !document.is_busy();
    let Some(place) = document.frame_of_chosen().filter(|_| is_held) else { return shape };
    if document.is_waiting() {
        return shape;
    }
    if document.is_lifted() {
        shape = seen_line(shape, place.corners().map(|it| seen.at(it)).to_vec(), true);
    }
    grips(shape, place, seen)
}

fn grips(mut shape: Shape, place: Place, seen: Seen) -> Shape {
    let sides = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
    for (x, y) in sides {
        let [x, y] = seen.at(place.at([x as f32, y as f32]));
        let square = |size: f32| [x - size / 2.0, y - size / 2.0, size, size];
        shape = shape.rounded_rect(square(GRIP + 2.0), 2.5, Color::BLACK.alpha(0.6)).rounded_rect(
            square(GRIP),
            1.5,
            Color::WHITE,
        );
    }
    shape
}

type Outline = (Brush, Rc<Vec<[[i32; 2]; 2]>>);

thread_local! {
    /// The edges of the brush that was seen last, which is the same for a long time.
    static BRUSH: RefCell<Option<Outline>> = const { RefCell::new(None) };
}

fn edges_of(brush: &Brush) -> Rc<Vec<[[i32; 2]; 2]>> {
    BRUSH.with_borrow_mut(|last| {
        if let Some((it, edges)) = last
            && it == brush
        {
            return Rc::clone(edges);
        }
        let pixels = brush.pixels();
        let area =
            pixels.iter().fold(Area::default(), |area, [x, y]| area.with(Area::new(*x, *y, 1, 1)));
        let all: std::collections::HashSet<[i32; 2]> = pixels.into_iter().collect();
        let edges = Rc::new(Mask::from_fn(area, |at| all.contains(&at)).edges());
        *last = Some((brush.clone(), Rc::clone(&edges)));
        edges
    })
}

/// What the brush would leave where the pointer is.
fn brush(mut shape: Shape, app: &App, editor: &Editor, seen: Seen) -> Shape {
    let tools = &app.art.tools;
    let is_drawing = tools.tool.has_brush() || matches!(tools.tool, Tool::Fill | Tool::Gradient);
    let Some(at) = editor.hover.filter(|_| is_drawing && !app.art.is_space) else {
        return shape;
    };
    let [x, y] = at.map(|it| it.floor() as i32);
    let one = Brush::default();
    let brush = if tools.tool.has_brush() { tools.held() } else { &one };
    let color = |at: [i32; 2]| -> Option<Rgba> {
        if tools.tool.has_ink() { brush.color(at).or(Some(tools.front)) } else { None }
    };
    let is_small = brush.size <= 32 || matches!(brush.tip, Tip::Picture(_));
    if is_small && !editor.document.is_busy() {
        for [dx, dy] in brush.pixels() {
            if let Some(color) = color([dx, dy]) {
                let [left, top] = seen.pixel([x + dx, y + dy]);
                shape = shape.rect([left, top, seen.zoom[0], seen.zoom[1]], srgb(color));
            }
        }
    }
    let lines = edges_of(brush);
    let place = |[dx, dy]: [i32; 2]| seen.pixel([x + dx, y + dy]);
    let shadow = Color::BLACK.alpha(0.5);
    for [from, to] in lines.iter() {
        shape = shape.segment(place(*from), place(*to), 2.5, LineCap::Square, shadow);
    }
    for [from, to] in lines.iter() {
        shape = shape.segment(place(*from), place(*to), 1.0, LineCap::Square, Color::WHITE);
    }
    shape
}

/// The line that strokes are mirrored at, with something to pull it by.
fn axis(app: &App, seen: Seen, whole: Area, is_across: bool, look: &Look) -> Option<El> {
    let again = &app.art.tools.again;
    let sum = if is_across { again.across } else { again.down }?;
    let side = usize::from(!is_across);
    let middle = [0, 1].map(|it| if it == side { (sum + 1) as f32 / 2.0 } else { 0.0 });
    let at = seen.at(middle)[side];
    let most = 2 * [whole.w, whole.h][side] - 2;
    let line = el().fill(look.blue.ink).a11y_hidden();
    let line = if is_across {
        line.absolute(at - 0.5, 0.0).w(1.0).h_full()
    } else {
        line.absolute(0.0, at - 0.5).h(1.0).w_full()
    };
    let grip = row()
        .size(16.0, 16.0)
        .center()
        .child(el().size(12.0, 12.0).radius(6.0).fill(look.blue.ink).border(2.0, Color::WHITE));
    let grip = if is_across {
        grip.absolute(at - 8.0, 4.0).key("mirror-across").cursor(Cursor::ResizeEw)
    } else {
        grip.absolute(4.0, at - 8.0).key("mirror-down").cursor(Cursor::ResizeNs)
    };
    let zoom = seen.zoom[0];
    let grip = grip.role("slider").label("Symmetry axis");
    // The arrows move it by half a pixel, as it can stand between two of them.
    let grip = turns(grip, move |app, turn| {
        let again = &mut app.art.tools.again;
        let sum = if is_across { &mut again.across } else { &mut again.down };
        let now = sum.unwrap_or_default();
        *sum = Some(match turn {
            // Up and right are more to `Turn`, and further down is more here.
            Turn::By(steps) | Turn::Other(steps) if is_across => now + steps as i32,
            Turn::By(steps) | Turn::Other(steps) => now - steps as i32,
            Turn::Start => 0,
            Turn::End => most,
            Turn::Reset => most / 2,
        })
        .map(|it| it.clamp(0, most));
    });
    let grip = grip.on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
        let again = &mut app.art.tools.again;
        let sum = if is_across { &mut again.across } else { &mut again.down };
        if matches!(drag.phase, Phase::Down) {
            drag.data = sum.unwrap_or_default() as f32;
        }
        let by = if is_across { drag.dx } else { drag.dy };
        // It goes from pixel to pixel and stands between two of them, or in one.
        *sum = Some(((drag.data + 2.0 * by / zoom).round() as i32).clamp(0, most));
    });
    Some(
        el().key(if is_across { "axis-across" } else { "axis-down" })
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child(line)
            .child(grip),
    )
}

/// The lines between the tiles of a sheet.
fn tiles(seen: Seen, lattice: Lattice, whole: Area) -> Shape {
    let part = seen.part(whole);
    let count = lattice.count([whole.w, whole.h]);
    let step = lattice.step();
    if part.is_empty() || step.iter().any(|it| *it as f32 * seen.zoom[0] < 5.0) {
        return Shape::new();
    }
    let within = |side: usize, from: i32, to: i32| {
        let at = |pixel: i32| (pixel - lattice.margin).div_euclid(step[side]);
        at(from).max(0)..(at(to) + 1).min(count[side])
    };
    let (across, down) = (within(0, part.x, part.right()), within(1, part.y, part.bottom()));
    let mut shape = Shape::new();
    for (x, y) in down.flat_map(|y| across.clone().map(move |x| (x, y))) {
        let corners = corners_of(lattice.area([x, y]), seen);
        for (wide, color) in [(1.5, Color::BLACK.alpha(0.35)), (0.75, Color::WHITE.alpha(0.5))] {
            shape = shape.stroke_with(corners.clone(), true, wide, LineCap::Butt, color);
        }
    }
    shape
}

fn corners_of(area: Area, seen: Seen) -> Vec<[f32; 2]> {
    let (right, bottom) = (area.right(), area.bottom());
    let corners = [[area.x, area.y], [right, area.y], [right, bottom], [area.x, bottom]];
    corners.map(|it| seen.pixel(it)).to_vec()
}

/// The tile that drawing stays in.
fn home(shape: Shape, area: Area, seen: Seen, look: &Look) -> Shape {
    let corners = corners_of(area, seen);
    shape
        .stroke_with(corners.clone(), true, 3.5, LineCap::Square, Color::WHITE.alpha(0.85))
        .stroke_with(corners, true, 2.0, LineCap::Square, look.blue.ink)
}
