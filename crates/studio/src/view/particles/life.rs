//! What changes over the life of a particle: a curve of its size, filled with its colors, and
//! those by themselves under it. Both have points that can be pulled.

use lumen::particles::{Stop, along, mix_colors};
use rune::{
    Color, Cursor, Drag, El, ImageFilter, Key, KeyEvent, LineCap, Phase, Pixels, PointerButton,
    Shape, ShapeGradient, Tx, col, el, icon, row, text,
};
use rune_kit::{ColorPicker, Hsv, Placement, Popover};
use studio_core::sprite::{color, hex};

use super::inspect::{Value, value};
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::particle_act::ParticleAct;
use crate::particles::{ParticleEditor, Point};
use crate::theme::*;
use crate::view::field::field;
use crate::view::song::knob::TINY;
use crate::view::sprite::{FIELD, srgb};

/// How far everything stays away from the sides.
const SIDE: f32 = 14.0;
/// How tall the curve is, and the colors under it.
const CURVE: f32 = 96.0;
const COLORS: f32 = 18.0;
const STOPS: f32 = 20.0;
/// How near the pointer has to be to a point.
const NEAR: f32 = 11.0;
/// How many steps the colors have on their way. None of them is a round part of the way, as a
/// pixel that is just where one begins may be left out.
const STEPS: usize = 29;
/// The key of the card with the color.
const PICKER: &str = "point-color";

/// How large a size is at the top of the curve.
fn top_of(sizes: &[Stop<f32>]) -> f32 {
    let most = sizes.iter().map(|it| it.value).fold(0.0, f32::max) * 1.15;
    let steps = [4.0, 8.0, 16.0, 32.0, 48.0, 64.0, 96.0, 128.0, 192.0, 256.0, 384.0, 512.0];
    steps.into_iter().find(|it| *it >= most).unwrap_or(most.ceil())
}

/// Where a moment and a size are on the curve.
fn place(at: f32, size: f32, top: f32, [w, h]: [f32; 2]) -> [f32; 2] {
    [SIDE + at * (w - 2.0 * SIDE), h - 6.0 - size / top * (h - 18.0)]
}

fn moment(x: f32, w: f32) -> f32 {
    ((x - SIDE) / (w - 2.0 * SIDE).max(1.0)).clamp(0.0, 1.0)
}

pub fn life(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    col()
        .key("life")
        .w_full()
        .pb(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(head(app, editor, look, layer))
        .child(curve(editor, look))
        .child(colors(editor, look))
}

/// What the chosen point is.
fn head(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let time = Value {
        key: "point-time",
        name: "Time",
        value: editor.moment() * 100.0,
        range: [0.0, 100.0],
        wide: 62.0,
        unit: "%",
        ..Value::default()
    };
    let time = value(app, look, time, |it, to| it.move_point(to / 100.0));
    let word = |words: &'static str| text(words).font(SMALL).color(look.muted);
    let it = row()
        .w_full()
        .h(36.0)
        .pl(SIDE)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .child(text("Over Lifetime").font(HEADING).color(look.soft))
        .child(el().grow(1.0));
    let it = match editor.point {
        Point::Size(at) => {
            let size = Value {
                key: "point-size",
                name: "Size",
                value: editor.sizes().get(at).map_or(0.0, |it| it.value),
                range: [0.0, 4_096.0],
                wide: 70.0,
                unit: " px",
                decimals: 1,
                ..Value::default()
            };
            it.child(word("Size")).child(value(app, look, size, ParticleEditor::set_size))
        }
        Point::Color(_) => {
            let [.., alpha] = editor.color().unwrap_or(lumen::color::Color::WHITE).0;
            let opacity = Value {
                key: "point-opacity",
                name: "Opacity",
                value: (f32::from(alpha) / 2.55).round(),
                range: [0.0, 100.0],
                wide: 62.0,
                unit: "%",
                ..Value::default()
            };
            it.child(word("Color")).child(swatch(app, editor, look, layer)).child(value(
                app,
                look,
                opacity,
                |it, to| {
                    it.change_color(|color| color.0[3] = (to * 2.55).round() as u8);
                },
            ))
        }
    };
    it.child(word("at")).child(time).child(look.command_button(
        "delete-point",
        Command::Particles(ParticleAct::Delete),
        app,
    ))
}

/// The chosen color, which is picked in a card.
fn swatch(app: &App, editor: &ParticleEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let now = editor.color().unwrap_or(lumen::color::Color::WHITE).0;
    let is_open = app.particle_art.popup == Some(PICKER);
    let trigger = row()
        .key("point-swatch")
        .role("button")
        .focusable(true)
        .label("Color")
        .help("Color")
        .h(FIELD)
        .pl(4.0)
        .pr(5.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .border(1.0, look.line)
        .hover(look.hover)
        .child(
            el().size(26.0, 14.0)
                .radius(4.0)
                .fill(srgb([now[0], now[1], now[2], 255]))
                .border(1.0, look.edge),
        )
        .child(icon(&icons::CHEVRON_DOWN, 11.0).color(look.faint).a11y_hidden())
        .on_press(move |app: &mut App| app.particle_art.popup = (!is_open).then_some(PICKER));
    if !is_open {
        return trigger;
    }
    let picker = ColorPicker::new(editor.picked)
        .size(218.0, 130.0)
        .on_change(|app: &mut App, picked: Hsv, _: &mut Tx| {
            app.change_particles(|it| {
                it.set_color(picked.to_srgb8());
                it.picked = picked;
            });
        })
        .build(&look.kit)
        .key("point-picker")
        .label("Color");
    let words = hex([now[0], now[1], now[2], 255]);
    let figures = field(app, look, "point-hex", "Hex", &words, |app, words| {
        if let Some([r, g, b, _]) = color(words) {
            app.change_particles(|it| {
                it.set_color([r, g, b]);
                it.settle();
            });
        }
    });
    Popover::new(PICKER)
        .label("Color")
        .trigger(trigger)
        .placement(Placement::TopEnd)
        .padding(10.0)
        .open(true)
        .on_close(|app: &mut App| {
            app.particle_art.popup = None;
            app.change_particles(ParticleEditor::settle);
        })
        .child(col().w(218.0).gap(10.0).child(picker).child(row().w(92.0).child(figures)))
        .build(&look.kit, layer)
}

/// A dot on something, larger while it is chosen.
fn dot(shape: Shape, [x, y]: [f32; 2], fill: Color, is_it: bool, look: &Ink) -> Shape {
    let ring = |shape: Shape, by: f32, color| {
        shape.rounded_rect([x - by, y - by, by * 2.0, by * 2.0], by, color)
    };
    if is_it {
        ring(ring(ring(shape, 7.5, look.accent), 5.5, look.page), 4.0, fill)
    } else {
        ring(ring(ring(shape, 5.5, look.edge), 4.5, look.page), 3.5, fill)
    }
}

/// The colors that both are drawn with.
#[derive(Clone, Copy)]
struct Ink {
    accent: Color,
    page: Color,
    edge: Color,
    ink: Color,
    line: Color,
}

impl Ink {
    fn of(look: &Look) -> Ink {
        let (page, edge) = (look.page, look.faint);
        Ink { accent: look.blue.ink, page, edge, ink: look.ink, line: look.line }
    }
}

/// The sizes, as a curve that is filled with the colors.
fn curve(editor: &ParticleEditor, look: &Look) -> El {
    let (sizes, ink) = (editor.sizes(), Ink::of(look));
    let top = editor.top.unwrap_or_else(|| top_of(&sizes));
    let colors = editor.settings().colors.clone();
    let chosen = match editor.point {
        Point::Size(at) => Some(at),
        Point::Color(_) => None,
    };
    // The curve is level before its first point and after its last one.
    let (starts, first) = sizes.first().map_or((0.0, 0.0), |it| (it.at, it.value));
    let (ends, last) = sizes.last().map_or((1.0, 0.0), |it| (it.at, it.value));
    let paints: Vec<(f32, Color)> = (0..=STEPS)
        .map(|step| {
            let at = step as f32 / STEPS as f32;
            let mut color = along(&colors, at, mix_colors).unwrap_or(lumen::color::Color::WHITE).0;
            // Seen a little even where the particles aren't, as the curve goes on there.
            color[3] = color[3].max(18);
            // Quieter than the gradient under it, which has the colors as they are.
            (at, srgb(color).alpha(0.7 * f32::from(color[3]) / 255.0))
        })
        .collect();
    let shape = {
        let sizes = sizes.clone();
        move |[w, h]: [f32; 2], _| {
            let size = [w, h];
            let foot = place(0.0, 0.0, top, size)[1];
            let mut shape = Shape::new();
            for part in [0.5, 1.0] {
                let [left, y] = place(0.0, top * part, top, size);
                shape = shape.rect([left, y, w - 2.0 * SIDE, 1.0], ink.line);
            }
            let before = (starts > 0.0).then_some((0.0, first));
            let after = (ends < 1.0).then_some((1.0, last));
            let points = sizes.iter().map(|it| (it.at, it.value));
            let line: Vec<[f32; 2]> = (before.into_iter().chain(points).chain(after))
                .map(|(at, value)| place(at, value, top, size))
                .collect();
            let mut area = line.clone();
            area.extend([[w - SIDE, foot], [SIDE, foot]]);
            let fill = ShapeGradient::linear([SIDE, 0.0], [w - SIDE, 0.0], paints.clone());
            shape = shape.fill_gradient(area, fill).stroke(line, 1.5, ink.ink.alpha(0.8));
            let [left, _] = place(0.0, 0.0, top, size);
            shape =
                shape.line([left, foot], [w - SIDE, foot], 1.0, LineCap::Butt, ink.edge.alpha(0.6));
            for (at, stop) in sizes.iter().enumerate() {
                let it = place(stop.at, stop.value, top, size);
                shape = dot(shape, it, ink.ink, chosen == Some(at), &ink);
            }
            shape
        }
    };
    let label = text(format!("{top:.0} px")).font(TINY).color(look.muted).absolute(SIDE, 0.0);
    let it = el()
        .key("size-curve")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("slider")
        .label("Size over lifetime")
        .w_full()
        .h(CURVE)
        .cursor(Cursor::Pointer)
        .shape_with(shape)
        .child(label)
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let is_other = tx.button() == PointerButton::Secondary;
            app.change_particles(|it| {
                let (sizes, size) = (it.sizes(), [drag.w, drag.h]);
                let top = it.top.unwrap_or_else(|| top_of(&sizes));
                if drag.phase == Phase::Down {
                    let far = |it: &Stop<f32>| {
                        let [x, y] = place(it.at, it.value, top, size);
                        (x - drag.x).hypot(y - drag.y)
                    };
                    it.is_pulling = take(it, &sizes, far, drag, is_other, Point::Size);
                    it.top = it.is_pulling.then_some(top);
                    return;
                }
                if !it.is_pulling {
                    return;
                }
                if [drag.dx, drag.dy].iter().any(|it| it.abs() > 1.0) {
                    let size = (drag.h - 6.0 - drag.y) / (drag.h - 18.0) * top;
                    // Whole pixels, and halves of small ones.
                    let step = if top <= 32.0 { 0.5 } else { 1.0 };
                    it.set_size((size / step).round() * step);
                    it.move_point(moment(drag.x, drag.w));
                }
                if drag.phase == Phase::Up {
                    it.settle();
                }
            });
        });
    points(it, Point::Size)
}

/// What a press does: it takes the nearest point, deletes it, or adds one with two of them. Says
/// whether one is held now.
fn take<T>(
    editor: &mut ParticleEditor,
    stops: &[Stop<T>],
    far: impl Fn(&Stop<T>) -> f32,
    drag: &Drag,
    is_other: bool,
    point: fn(usize) -> Point,
) -> bool {
    let near = stops.iter().enumerate().map(|(at, it)| (at, far(it)));
    // Of two in the same place it is the one that can still go on.
    let near =
        near.filter(|it| it.1 <= NEAR).min_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    match near {
        Some((at, _)) => {
            editor.choose(point(at));
            if is_other {
                editor.delete_point();
            }
            !is_other
        }
        None if drag.clicks >= 2 && !is_other => {
            let at = moment(drag.x, drag.w);
            match point(0) {
                Point::Size(_) => editor.add_size(at),
                Point::Color(_) => editor.add_color(at),
            }
            true
        }
        None => false,
    }
}

/// The colors by themselves, each with a handle under it.
fn colors(editor: &ParticleEditor, look: &Look) -> El {
    let (stops, ink) = (editor.settings().colors.clone(), Ink::of(look));
    let bytes: Vec<u8> = (0..256)
        .flat_map(|at| {
            let color = along(&stops, at as f32 / 255.0, mix_colors);
            color.unwrap_or(lumen::color::Color::WHITE).0
        })
        .collect();
    let chosen = match editor.point {
        Point::Color(at) => Some(at),
        Point::Size(_) => None,
    };
    let band = el()
        .pin(Some(SIDE), Some(2.0), Some(SIDE), None)
        .h(COLORS)
        .radius(5.0)
        .clip_rounded(5.0)
        .pixels_tile(&look.checks, [10.0, 10.0])
        .image_filter(ImageFilter::Nearest)
        .border(1.0, look.edge)
        .child(
            el().w_full()
                .h_full()
                .pixels(&Pixels::from_rgba(256, 1, bytes))
                .image_filter(ImageFilter::Linear),
        );
    let shape = {
        let stops = stops.clone();
        move |[w, _]: [f32; 2], _| {
            let mut shape = Shape::new();
            for (at, stop) in stops.iter().enumerate() {
                let [r, g, b, _] = stop.value.0;
                let x = place(stop.at, 0.0, 1.0, [w, 0.0])[0];
                let y = COLORS + 11.0;
                shape = dot(shape, [x, y], srgb([r, g, b, 255]), chosen == Some(at), &ink);
            }
            shape
        }
    };
    let it = el()
        .key("color-stops")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("slider")
        .label("Color over lifetime")
        .w_full()
        .h(COLORS + STOPS)
        .cursor(Cursor::Pointer)
        .child(band)
        .child(el().w_full().h_full().shape_with(shape))
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let is_other = tx.button() == PointerButton::Secondary;
            let mut is_press = false;
            app.change_particles(|it| {
                let colors = it.settings().colors.clone();
                if drag.phase == Phase::Down {
                    let far =
                        |it: &Stop<_>| (place(it.at, 0.0, 1.0, [drag.w, 0.0])[0] - drag.x).abs();
                    it.is_pulling = take(it, &colors, far, drag, is_other, Point::Color);
                    return;
                }
                if !it.is_pulling {
                    return;
                }
                let is_moved = drag.dx.abs() > 2.0;
                if is_moved {
                    it.move_point(moment(drag.x, drag.w));
                }
                if drag.phase == Phase::Up {
                    it.settle();
                    is_press = !is_moved && !drag.cancelled();
                }
            });
            // A press alone wants another color.
            if is_press {
                app.particle_art.popup = Some(PICKER);
            }
        });
    points(it, Point::Color)
}

/// What the keys do to points: Left and Right go to the one beside it, or move it with Shift, Up
/// and Down change a size, Return adds one after it, and Delete takes it away.
fn points(it: El, point: fn(usize) -> Point) -> El {
    it.focusable(true).on_key(move |app: &mut App, key: &KeyEvent, _: &mut Tx| {
        if key.mods.cmd || key.mods.alt || key.mods.ctrl {
            return false;
        }
        let Some(editor) = app.particles() else { return false };
        let sizes = editor.sizes();
        let places: Vec<f32> = match point(0) {
            Point::Size(_) => sizes.iter().map(|it| it.at).collect(),
            Point::Color(_) => editor.settings().colors.iter().map(|it| it.at).collect(),
        };
        // The first press of a key takes the first one, if one of the others is chosen.
        let chosen = match (editor.point, point(0)) {
            (Point::Size(at), Point::Size(_)) | (Point::Color(at), Point::Color(_)) => Some(at),
            _ => None,
        };
        let at = chosen.unwrap_or(0).min(places.len().saturating_sub(1));
        let Some(here) = places.get(at).copied() else { return false };
        let beside = |by: isize| at.saturating_add_signed(by).min(places.len() - 1);
        let step = if top_of(&sizes) <= 32.0 { 0.5 } else { 1.0 };
        let is_size = matches!(point(0), Point::Size(_));
        let by = match key.key {
            Key::Left | Key::Down => -1,
            Key::Right | Key::Up => 1,
            Key::Enter | Key::Backspace | Key::Delete => 0,
            _ => return false,
        };
        app.change_particles(|it| match key.key {
            _ if chosen.is_none() => it.choose(point(at)),
            Key::Left | Key::Right if key.mods.shift => {
                it.move_point(here + by as f32 * 0.01);
                it.settle();
            }
            Key::Left | Key::Right => it.choose(point(beside(by))),
            Key::Up | Key::Down if is_size => {
                it.set_size(sizes[at].value + by as f32 * step);
                it.settle();
            }
            Key::Enter => {
                let next = places.get(at + 1).copied().unwrap_or(1.0);
                let between = f32::midpoint(here, next);
                if is_size { it.add_size(between) } else { it.add_color(between) }
            }
            Key::Backspace | Key::Delete => it.delete_point(),
            _ => {}
        });
        true
    })
}
