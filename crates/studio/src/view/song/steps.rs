//! The steps of a sound, which are painted: how high each one is, and how loud.

use lumen::synth::{Note, Pattern};
use rune::{Color, Drag, El, Phase, Shape, Tx, el, text};

use super::knob::TINY;
use super::screen::Pen;
use crate::app::App;
use crate::song::{SongEditor, name_of};
use crate::theme::*;

const TALL: f32 = 132.0;
/// How many steps there are, and how many ticks one has.
const STEPS: usize = 32;
const STEP: u32 = 12;
/// The lowest and the highest key that can be painted.
const LOW: f32 = 30.0;
const HIGH: f32 = 102.0;
/// How wide the names of the octaves are at the left.
const SIDE: f32 = 30.0;
/// How much of it is for how loud they are.
const LOUD: f32 = 30.0;

/// The note that sounds at a step.
fn at_step(pattern: &Pattern, step: usize) -> Option<usize> {
    let tick = step as u32 * STEP;
    pattern.notes.iter().position(|it| it.at <= tick && tick < it.end())
}

fn paint(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    let is_out = tx.mods().alt;
    app.change_song(|editor| {
        if drag.phase == Phase::Up {
            return editor.settle();
        }
        if drag.phase == Phase::Down {
            // Where it begins says whether it is about how high or how loud.
            editor.pulled = [if drag.y > drag.h - LOUD - 4.0 { 1.0 } else { 0.0 }, 0.0];
        }
        let is_loud = editor.pulled[0] > 0.5;
        let step = ((drag.x - SIDE) / (drag.w - SIDE).max(1.0) * STEPS as f32)
            .clamp(0.0, STEPS as f32 - 1.0) as usize;
        let up = 1.0 - (drag.y - 8.0) / (drag.h - LOUD - 16.0);
        let key = (LOW + up.clamp(0.0, 1.0) * (HIGH - LOW)).round() as u8;
        let touch = (1.0 - (drag.y - (drag.h - LOUD)) / (LOUD - 6.0)).clamp(0.05, 1.0);
        let name = if is_loud { "Volume" } else { "Draw Notes" };
        editor.change_notes(name, true, |pattern| match at_step(pattern, step) {
            Some(at) if is_out => _ = pattern.notes.remove(at),
            Some(at) if is_loud => pattern.notes[at].touch = touch,
            Some(at) => pattern.notes[at].key = key,
            None if !is_out && !is_loud => {
                pattern.notes.push(Note::new(step as u32 * STEP, STEP, key));
            }
            None => {}
        });
    });
}

pub fn steps(editor: &SongEditor, look: &Look, accent: Color) -> El {
    let notes = editor.pattern().map(|it| it.notes.clone()).unwrap_or_default();
    let seen = &editor.desk.seen;
    let here = seen.is_playing.then_some(seen.tick as u32 / STEP);
    let ink = [accent, look.line, look.edge, look.hover];
    // The octaves are named at the side.
    let names = (3..=8).map(|octave| {
        let key = octave * 12;
        let y = y_of(key as f32, TALL);
        text(name_of(key)).font(TINY).color(look.muted).absolute(9.0, y - 6.0)
    });
    el().key("steps")
        .role("img")
        .label("Draw the pitch of each step, and its volume below")
        .w_full()
        .h(TALL)
        .clip_rounded(0.0)
        .cursor(rune::Cursor::Pointer)
        .border_sides([1.0, 0.0, 1.0, 0.0], look.line)
        .shape_with(move |size, _| draw(&notes, here, ink, size))
        .on_drag(paint)
        .children(names)
}

/// Where a key is, if all of it is so tall.
fn y_of(key: f32, h: f32) -> f32 {
    let (top, bottom) = (8.0, h - LOUD - 8.0);
    bottom - (key - LOW) / (HIGH - LOW) * (bottom - top)
}

fn draw(notes: &[Note], here: Option<u32>, ink: [Color; 4], [w, h]: [f32; 2]) -> Shape {
    let [accent, line, edge, hover] = ink;
    let mut pen = Pen::new([w, h]);
    let wide = (w - SIDE) / STEPS as f32;
    for octave in 3..=8 {
        pen = pen.rect([SIDE, y_of(octave as f32 * 12.0, h), w - SIDE, 1.0], line);
    }
    for step in 0..STEPS {
        let x = SIDE + step as f32 * wide;
        pen = pen.rect([x, 0.0, 1.0, h], if step % 4 == 0 { edge } else { line.alpha(0.03) });
        if here == Some(step as u32) {
            pen = pen.rect([x, 0.0, wide, h], hover);
        }
    }
    pen = pen.rect([SIDE, h - LOUD - 3.0, w - SIDE, 1.0], edge);
    for note in notes {
        let from = SIDE + note.at as f32 / STEP as f32 * wide;
        let long = note.length as f32 / STEP as f32 * wide;
        let y = y_of(f32::from(note.key), h);
        let points = vec![[from + 1.0, y], [from + long - 1.0, y]];
        pen = pen.under(&points, h - LOUD - 4.0, accent, 0.20);
        pen = pen.block([from + 1.0, y - 2.0, (long - 2.0).max(2.0), 4.0], 2.0, accent);
        let tall = note.touch * (LOUD - 6.0);
        let color = accent.alpha(0.5);
        pen = pen.block([from + 2.0, h - 2.0 - tall, (long - 3.0).max(1.0), tall], 2.0, color);
    }
    pen.shape
}
