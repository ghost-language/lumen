//! The output: what the game that runs has printed.

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Span, Tx, col, el, icon, row, text};
use rune_kit::{ScrollBar, TextInput};
use studio_core::End;
use studio_core::print::{Item, Note, NoteKind, Said, place_in};

use super::Inside;
use crate::app::App;
use crate::icons;
use crate::parts::Off;
use crate::theme::*;
use crate::view::report;

pub fn output(app: &App, look: &Look) -> Inside {
    let (state, color) = match (&app.end, app.is_running()) {
        (_, true) => ("Running", look.green.ink),
        (Some(End::Well), _) => ("Finished", look.muted),
        (Some(End::Stopped), _) => ("Stopped", look.muted),
        (Some(End::Failed), _) => ("Stopped with an error", look.red.ink),
        (None, _) => ("", look.muted),
    };
    let has_lines = !app.printed.is_empty();
    let copy = look.icon_button("copy-output", &icons::COPY, "Copy All", |app, tx| {
        tx.copy(app.printed.text());
    });
    let clear = look.icon_button("clear-output", &icons::CLEAR, "Clear", |app, _| {
        app.printed.clear();
    });
    let state = text(state).font(SMALL).color(color).key("run-state").mr(6.0);
    let body =
        col().key("output").w_full().h_full().child(lines(app, look)).children(typed(app, look));
    let buttons = vec![state, copy.off(!has_lines), clear.off(!has_lines)];
    Inside { buttons, wide: 170.0, body }
}

fn lines(app: &App, look: &Look) -> El {
    if app.printed.is_empty() {
        let words =
            if app.is_running() { "No output yet" } else { "Output from the game appears here" };
        let words = text(words).font(BODY).color(look.muted);
        return row().w_full().grow(1.0).px(14.0).pt(10.0).child(words);
    }
    let bar = look.bar();
    let look = Look::of(look.is_dark);
    let rows =
        col().key("printed").w_full().growth(GrowthSpec::default()).instant_changes().virtual_rows(
            app.printed.len(),
            look.output.line_height,
            |app: &App, at| Cow::Owned(name(app.printed.get(at).map_or(0, |it| it.0))),
            move |app: &App, at| match app.printed.get(at) {
                Some((_, Item::Line(said))) => line(said, &look),
                Some((at, Item::Report { report, .. })) => {
                    report::report(at, report, app.chatting.is_there(), &look)
                }
                Some((_, Item::Note(note))) => self::note(note, &look),
                None => el(),
            },
        );
    col()
        .key(LINES)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        // A report is read from its start, so its end isn't followed.
        .scroll(ScrollSpec { stick_bottom: !app.printed.ends_with_report() })
        .child(col().w_full().py(8.0).child(rows))
        .scroll_bar_styled(bar)
}

/// The key of what scrolls.
pub const LINES: &str = "output-lines";

/// The line that is typed for the game to run, while it does.
fn typed(app: &App, look: &Look) -> Option<El> {
    app.live.as_ref().filter(|live| live.has_begun() && !live.has_ended())?;
    let on_key = |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
        match key.key {
            Key::Enter => app.run_line(tx),
            Key::Up => app.turn_line(true),
            Key::Down => app.turn_line(false),
            _ => return false,
        }
        true
    };
    let input = TextInput::new(&app.line)
        .label("Ghost code")
        .placeholder("Run Ghost code in the game")
        .plain()
        .width(None)
        .height(34.0)
        .text_style(look.output)
        .on_edit(|app: &mut App| &mut app.line)
        .on_key_preview(on_key)
        .build(&look.kit)
        .key("line");
    let mark = icon(&icons::CHEVRON_RIGHT, 13.0).color(look.blue.ink).a11y_hidden();
    Some(
        row()
            .key("line-room")
            .w_full()
            .h(35.0)
            .pl(11.0)
            .items_center()
            .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
            .child(mark)
            .child(el().grow(1.0).w(0.0).child(input)),
    )
}

/// Something that is not from the game, with a mark for what it is.
fn note(note: &Note, look: &Look) -> El {
    let (image, color, ink) = match note.kind {
        NoteKind::Good => (&icons::RELOADED, look.green.ink, look.muted),
        NoteKind::Careful => (&icons::HELP, look.amber.ink, look.muted),
        NoteKind::Typed => (&icons::CHEVRON_RIGHT, look.blue.ink, look.ink),
        NoteKind::Answer => (&icons::LEFT, look.muted, look.prose),
    };
    let tall = look.output.line_height;
    let mark = row().w(14.0).h(tall).center().child(icon(image, 11.0).color(color).a11y_hidden());
    let mut words = text(note.words.clone()).font(look.output).color(ink).wrap();
    if let Some(place) = &note.place {
        let link = Span::new(place.words.start, place.words.end)
            .color(look.blue.ink)
            .underline(look.blue.ink);
        words = words.spans(vec![link]);
    } else {
        words = words.selectable(true);
    }
    let it = row()
        .w_full()
        .px(14.0)
        .gap(7.0)
        .child(mark)
        .child(col().grow(1.0).w(0.0).child(words.w_full().min_h(tall)));
    let Some(place) = note.place.clone() else { return it };
    it.role("link")
        .label(format!("Go to {}", &note.words[place.words.clone()]))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(move |app: &mut App, tx: &mut Tx| app.go_to(&place, tx))
}

/// The key of what was printed as the `at`th thing since the app began.
pub fn name(at: usize) -> String {
    format!("said-{at}")
}

/// A line. The place that a plain report speaks of is a link to it.
fn line(said: &Said, look: &Look) -> El {
    let it = row().w_full().px(14.0);
    let words = &said.line.words;
    let place = said.is_error.then(|| place_in(words)).flatten();
    let color = if said.is_error { look.soft } else { look.prose };
    let mut inside = report::code(&said.line, color, look);
    if let Some(place) = &place {
        let link = Span::new(place.words.start, place.words.end)
            .color(look.blue.ink)
            .underline(look.blue.ink);
        inside = text(words.clone()).font(look.output).color(look.muted).spans(vec![link]);
    }
    let inside = inside.wrap().w_full().min_h(look.output.line_height);
    let Some(place) = place else {
        return it.child(col().grow(1.0).w(0.0).child(inside.selectable(true)));
    };
    it.child(col().grow(1.0).w(0.0).child(inside))
        .role("link")
        .label(format!("Go to {}", &words[place.words.clone()]))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(move |app: &mut App, tx: &mut Tx| app.go_to(&place, tx))
}
