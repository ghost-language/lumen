//! The card for the number of a frame to go to. It has the place that the one for a line of a program has.

use rune::{El, Key, KeyEvent, Tx, el};

use super::strip::WIDE as WIDE_TOOLS;
use crate::app::App;
use crate::art::Editor;
use crate::sprites::FRAME;
use crate::theme::Look;

pub fn going(app: &App, editor: &Editor, look: &Look) -> Option<El> {
    // The same sprite can be on two pages, and one of them has the keys.
    let going = app.art.going.as_ref().filter(|_| app.tabs.is_here())?;
    let field = look
        .place_field("Frame", &going.typed)
        .on_edit_opt(|app: &mut App| app.art.going.as_mut().map(|it| &mut it.typed))
        .on_change(|app: &mut App, _: &mut Tx| app.go_to_typed_frame())
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => app.end_going(true),
                Key::Escape => app.end_going(false),
                _ => return false,
            }
            // The keys are the canvas's again.
            tx.blur();
            true
        })
        .build(&look.kit)
        .key(FRAME)
        // A press somewhere else takes it, as in every field of the editor.
        .on_focus_within_change(|app: &mut App, is_in, _: &mut Tx| {
            if !is_in {
                app.end_going(true);
            }
        });
    // As narrow as it can be, since a small window has a narrow canvas.
    let field = el().w(56.0).child(field);
    let card = look.place_card("Go to Frame", "Frame", field, editor.sprite().frames.len());
    // It is over the canvas, beside the tools.
    Some(card.key("to-frame").pin(None, Some(8.0), Some(WIDE_TOOLS + 8.0), None))
}
