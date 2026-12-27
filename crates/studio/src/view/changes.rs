//! The tab with what was changed in the chat: every file as it was and as it is.

use rune::{El, col, el, icon, row, text};
use rune_kit::diff::{DiffLook, DiffView, FileStatus};
use rune_kit::{Button, ButtonVariant};

use super::panels::chat::counts;
use super::panels::files::icon_at;
use crate::app::App;
use crate::chatting::path_of;
use crate::icons;
use crate::parts::line;
use crate::theme::*;

/// How tall the row with the name of a file is.
const HEADER: f32 = 36.0;

pub fn page(app: &App, look: &Look) -> El {
    let talk = app.chatting.talk().filter(|it| !it.changes.is_empty());
    let Some(talk) = talk else {
        let empty =
            look.empty(&icons::CHANGES, "No Changes", "Files edited in the chat appear here.");
        return col().key("no-changes").w_full().h_full().center().pb(HEADER).child(empty);
    };
    let is_idle = talk.running.is_none();
    let (more, less) = talk.counts();
    let count = talk.changes.len();
    let name =
        if count == 1 { "1 file changed".to_owned() } else { format!("{count} files changed") };
    let button = |name: &'static str, variant, act: fn(&mut App)| {
        Button::new(name)
            .variant(variant)
            .on_press(act)
            .build(&look.kit)
            .key(name)
            .disabled(!is_idle)
    };
    let head = row()
        .w_full()
        .h(46.0)
        .px(14.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(text(name).font(TITLE).color(look.ink))
        .child(counts(more, less, look))
        .child(el().grow(1.0))
        .child(button("Undo All", ButtonVariant::Neutral, |app| app.undo_changes(None)))
        .child(button("Keep All", ButtonVariant::Contrast, |app| app.keep_changes(None)));
    let (of_names, of_acts) = (Look::of(look.is_dark), Look::of(look.is_dark));
    let view =
        DiffView::new(|app: &App| &app.chatting.diff, |app: &mut App| &mut app.chatting.diff)
            .key("diff")
            .header_height(HEADER)
            .file_header(move |app: &App, at, is_folded| file(app, at, is_folded, &of_names))
            .header_actions(move |app: &App, at| acts(app, at, &of_acts))
            .look(DiffLook::from_kit(&look.kit))
            .scroll_bar_styled(look.bar())
            .build(app, &look.kit);
    col()
        .key("changes")
        .w_full()
        .h_full()
        .child(head)
        .child(el().w_full().grow(1.0).min_h(0.0).child(view))
}

fn file(app: &App, at: usize, is_folded: bool, look: &Look) -> El {
    let Some(it) = app.chatting.diff.files().get(at) else { return el() };
    let path = path_of(it);
    let image = if is_folded { &icons::CHEVRON_RIGHT } else { &icons::CHEVRON_DOWN };
    let state = match it.status {
        FileStatus::Added => Some(("New", look.green)),
        FileStatus::Deleted => Some(("Deleted", look.red)),
        _ => None,
    };
    let state = state.map(|(name, tint)| {
        let name = text(name).font(BADGE).color(tint.ink);
        row().h(17.0).px(5.0).items_center().radius(4.0).fill(tint.back).child(name)
    });
    row()
        .grow(1.0)
        .w(0.0)
        .h(HEADER)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .child(icon(image, 12.0).color(look.muted).a11y_hidden())
        .child(icon(icon_at(app, path), 14.0).color(look.soft).a11y_hidden())
        .child(line(path, TITLE, look.ink))
        .children(state)
        .child(counts(it.additions(), it.deletions(), look))
}

fn acts(app: &App, at: usize, look: &Look) -> El {
    let Some(it) = app.chatting.diff.files().get(at) else { return el() };
    let (open, undo, keep) =
        (path_of(it).to_owned(), path_of(it).to_owned(), path_of(it).to_owned());
    let is_idle = !app.chatting.is_busy();
    let mut all = row().pr(8.0).items_center();
    if it.status != FileStatus::Deleted {
        all = all.child(look.icon_button(
            "open-changed",
            &icons::OPEN_OUTSIDE,
            "Open File",
            move |app, _| {
                app.open_and_keep(&open);
            },
        ));
    }
    all.child(
        look.icon_button("undo-changed", &icons::UNDO, "Undo", move |app, _| {
            app.undo_changes(Some(&undo));
        })
        .disabled(!is_idle),
    )
    .child(
        look.icon_button("keep-changed", &icons::CHECK, "Keep", move |app, _| {
            app.keep_changes(Some(&keep));
        })
        .disabled(!is_idle),
    )
}
