//! The whole text as small as it can be, beside itself: what its lines look like, where
//! something was found or is wrong, and which part is seen. A press goes there, and the part
//! that is seen can be pulled.

use rune::{Color, Cursor, Drag, El, Phase, Shape, Tx, el};

use super::code::PAD;
use crate::app::App;
use crate::finding::Found;
use crate::tabs::Shown;
use crate::text::{Known, TextEditor};
use crate::theme::*;

/// How wide it is, and how far its letters are from its left edge.
pub const WIDE: f32 = 88.0;
const INSET: f32 = 8.0;
/// How far two lines are from each other, and how tall and wide a letter is.
const ROW: f32 = 3.0;
const LETTER: [f32; 2] = [1.0, 2.0];
/// How many letters of a line are in it.
const MOST: usize = 78;

type Layout = rune_kit::CodeLayoutSnapshot;

/// Which part of a text is in it, if all of it is too tall.
#[derive(Clone, Copy)]
struct Reach {
    rows: usize,
    /// How many rows are seen in the text itself.
    seen: f32,
    room: f32,
}

impl Reach {
    /// The last row that the text can begin with.
    fn last(self) -> f32 {
        self.rows.saturating_sub(4).max(1) as f32
    }

    /// How far down the part that is seen goes for each row.
    fn step(self) -> f32 {
        let over = (self.rows as f32 * ROW - self.room).max(0.0);
        (ROW - over / self.last()).max(0.001)
    }

    /// How far it is moved up, if the text begins with a row.
    fn offset(self, top: f32) -> f32 {
        top * (ROW - self.step())
    }
}

pub fn minimap(
    shown: &Shown,
    editor: &TextEditor,
    known: &Known,
    found: &Found,
    layout: &Layout,
    room: f32,
    look: &Look,
) -> El {
    let tall = look.code.line_height;
    let reach = Reach { rows: layout.visual_row_count(), seen: room / tall, room };
    let top = editor.top.get() as f32;
    let offset = reach.offset(top);
    let shape = drawing(editor, known, found, layout, [offset, room], look);
    let window = [top * reach.step(), reach.seen * ROW];
    let slab = el()
        .key("seen")
        .pin(Some(0.0), Some(window[0]), Some(0.0), None)
        .h(window[1].min(room))
        .fill(look.ink.alpha(0.07))
        .inert();
    let key = shown.key();
    el().key("minimap")
        .role("scrollbar")
        .label("Minimap")
        .pin(None, Some(0.0), Some(super::code::BAR), Some(0.0))
        .w(WIDE)
        .clip_rounded(0.0)
        .cursor(Cursor::Default)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).shape(shape).inert().a11y_hidden(),
        )
        .child(slab)
        .on_drag(move |_: &mut App, drag: &mut Drag, tx: &mut Tx| {
            match drag.phase {
                Phase::Down if (window[0]..window[0] + window[1]).contains(&drag.y) => {
                    drag.data = drag.y - window[0];
                    return;
                }
                Phase::Down => {
                    // What was pressed is in the middle, and is held there.
                    let row = (drag.y + offset) / ROW - reach.seen / 2.0;
                    drag.data = drag.y - row.clamp(0.0, reach.last()) * reach.step();
                }
                Phase::Up => return,
                _ => {}
            }
            let row = ((drag.y - drag.data) / reach.step()).clamp(0.0, reach.last());
            tx.scroll_to_instant(key.clone(), 0.0, (row * tall + PAD[1] * row.min(1.0)).round());
        })
}

/// The rows from `offset` on, and what is marked in them.
fn drawing(
    editor: &TextEditor,
    known: &Known,
    found: &Found,
    layout: &Layout,
    [offset, room]: [f32; 2],
    look: &Look,
) -> Shape {
    let (text, tall) = (editor.text(), look.code.line_height);
    let first = (offset / ROW) as usize;
    let count = layout.visual_row_count().min(first + (room / ROW) as usize + 2);
    let mut shape = Shape::new();
    let y_of = |at: usize| at as f32 * ROW - offset;
    let row_of = |at: usize| (layout.y_for_byte(at) / tall).round() as usize;
    let mark = |shape: &mut Shape, at: usize, color: Color| {
        let row = row_of(at);
        if (first..count).contains(&row) {
            let it = std::mem::take(shape);
            *shape = it.rect([0.0, y_of(row) - 0.5, WIDE, ROW], color);
        }
    };
    let caret = editor.edit.focus.min(text.len());
    mark(&mut shape, caret, look.ink.alpha(0.12));
    for problem in &known.problems {
        mark(
            &mut shape,
            problem.range.start.min(text.len()),
            look.of_problem(problem).ink.alpha(0.45),
        );
    }
    for at in first..count {
        let Some(row) = layout.visual_row_at_y((at as f32 + 0.5) * tall) else { break };
        let y = y_of(at);
        let mut parts = known.colors
            [known.colors.partition_point(|it| it.0.end <= row.byte_start)..]
            .iter()
            .peekable();
        // Letters beside each other that look the same are one piece.
        let mut piece: Option<([usize; 2], Color)> = None;
        let mut draw = |piece: ([usize; 2], Color)| {
            let ([from, to], color) = piece;
            let wide = (to - from) as f32 * LETTER[0];
            let at = [INSET + from as f32 * LETTER[0], y, wide, LETTER[1]];
            shape = std::mem::take(&mut shape).rect(at, color.alpha(color.a * 0.6));
        };
        let end = row.byte_end.min(text.len());
        for (column, (byte, letter)) in text[row.byte_start..end].char_indices().enumerate() {
            if column >= MOST || letter == '\n' {
                break;
            }
            let byte = row.byte_start + byte;
            while parts.next_if(|it| it.0.end <= byte).is_some() {}
            if letter.is_whitespace() {
                piece.take().into_iter().for_each(&mut draw);
                continue;
            }
            let part = parts.peek().filter(|it| it.0.start <= byte);
            let color = part.map_or(look.ink, |it| look.syntax.color(it.1));
            match &mut piece {
                Some((range, before)) if *before == color => range[1] = column + 1,
                _ => piece.replace(([column, column + 1], color)).into_iter().for_each(&mut draw),
            }
        }
        piece.into_iter().for_each(&mut draw);
    }
    let from = layout.visual_row_at_y((first as f32 + 0.5) * tall).map_or(0, |it| it.byte_start);
    for range in &found.all[found.all.partition_point(|it| it.end < from)..] {
        let row = row_of(range.start);
        if row >= count {
            break;
        }
        let start = layout.position_for_byte(range.start)[0] / look.letter_of_code();
        let wide = text[range.clone()].chars().count().clamp(2, MOST) as f32;
        let x = (INSET + start * LETTER[0]).min(WIDE - 4.0);
        let at = [x, y_of(row) - 0.5, wide * LETTER[0], ROW];
        shape = shape.rect(at, look.amber.ink);
    }
    shape
}
