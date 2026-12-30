//! Something that is turned: a knob, with what it is on around it.

use lumen::synth::Unit;
use rune::{Color, Cursor, Drag, El, LineCap, Phase, Shape, TextStyle, Tx, el};

use super::screen::arc;
use crate::app::App;
use crate::song::{SongEditor, Turned};
use crate::theme::*;
use crate::themes::mix;
use crate::view::keys::{Turn, turns};

/// The smallest letters, for names on something that is small itself.
pub const TINY: TextStyle = TextStyle::new(10.0, 500.0).lh(12.0);

/// How far a knob goes, in turns from the top.
const FROM: f32 = -0.375;
const TO: f32 = 0.375;
/// How far the pointer goes for all of its way, and when it is to be fine.
const WAY: f32 = 170.0;
const FINE: f32 = 1_300.0;

/// Hears a knob being pulled.
fn pulls(it: El, turned: Turned) -> El {
    it.on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
        let mods = tx.mods();
        app.change_song(|editor| {
            let dial = editor.dial(turned);
            match drag.phase {
                Phase::Down if drag.clicks >= 2 => {
                    editor.turn(turned, dial.start);
                    editor.settle();
                    editor.pulled = [f32::NAN, drag.y];
                }
                Phase::Down => editor.pulled = [dial.part(editor.value(turned)), drag.y],
                Phase::Move if editor.pulled[0].is_finite() => {
                    let way = if mods.shift || mods.alt { FINE } else { WAY };
                    let part = editor.pulled[0] + (editor.pulled[1] - drag.y) / way;
                    editor.pulled = [part.clamp(0.0, 1.0), drag.y];
                    editor.turn(turned, dial.at(editor.pulled[0]));
                }
                Phase::Up => editor.settle(),
                Phase::Move => {}
            }
        });
    })
    .cursor(Cursor::ResizeNs)
}

fn draw(size: f32, color: Color, [part, middle]: [f32; 2], look: &Look) -> Shape {
    let at = [size / 2.0, size / 2.0];
    let turn = |part: f32| FROM + (TO - FROM) * part.clamp(0.0, 1.0);
    let width = (size * 0.075).max(2.0);
    let ring = size / 2.0 - width / 2.0;
    let mut shape = Shape::new().stroke(arc(at, ring, [FROM, TO]), width, look.edge);
    if (part - middle).abs() > 0.004 {
        shape = shape.stroke(arc(at, ring, [turn(middle), turn(part)]), width, color);
    }
    let cap = ring - width / 2.0 - size * 0.055;
    let [_, _, raised, _] = look.theme.grounds;
    let body = mix(raised, look.theme.ink, if look.is_dark { 0.075 } else { 0.0 });
    let edge = if look.is_dark { Color::WHITE.alpha(0.12) } else { Color::BLACK.alpha(0.16) };
    shape = shape
        .rounded_rect([at[0] - cap, at[1] - cap, cap * 2.0, cap * 2.0], cap, Color::srgb(body))
        .stroke(arc(at, cap, [0.0, 1.0]), 1.0, edge);
    let angle = turn(part) * std::f32::consts::TAU;
    let point = |far: f32| [at[0] + angle.sin() * far, at[1] - angle.cos() * far];
    shape.line(point(cap * 0.38), point(cap - width * 0.9), width * 0.9, LineCap::Round, color)
}

/// A knob without a word beside it.
pub fn knob(editor: &SongEditor, turned: Turned, color: Color, size: f32, look: &Look) -> El {
    let dial = editor.dial(turned);
    let value = editor.value(turned);
    // What can go both ways is drawn from the middle.
    let is_both = dial.low < 0.0 && dial.high > 0.0 && dial.unit != Unit::Decibels;
    let middle = if is_both { dial.part(0.0) } else { 0.0 };
    let written = dial.write(value);
    let it = el()
        .key(format!("knob-{turned:?}"))
        .role("slider")
        .label(format!("{}: {written}", dial.name))
        .help(format!("{written}. {} Double-click to reset.", dial.does))
        .size(size, size)
        .radius(size / 2.0)
        .shape(draw(size, color, [dial.part(value), middle], look));
    turns(pulls(it, turned), move |app, turn| {
        app.change_song(|editor| {
            let (dial, now) = (editor.dial(turned), editor.value(turned));
            let part = dial.part(now);
            // As far as it takes to be on something else: some have only a few places.
            let go = |by: f32| {
                let places = (1..=200).map(|it| dial.keep(dial.at(part + by * it as f32)));
                let mut others = places.filter(|it| (it - now).abs() > f32::EPSILON);
                others.next().unwrap_or(now)
            };
            let value = match turn {
                Turn::By(steps) => go(steps * 0.02),
                Turn::Other(steps) => go(steps * 0.004),
                Turn::Start => dial.low,
                Turn::End => dial.high,
                Turn::Reset => dial.start,
            };
            editor.turn(turned, value);
            editor.settle();
        });
    })
}
