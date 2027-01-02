//! What is in the file that is open: what a program declares, or the headings of a page.

use rune::{El, PointerPress, TextStyle, Tx, col, icon, row, text};
use studio_core::code::Entry;
use studio_core::{Heading, headings};

use crate::act::seen;
use crate::app::App;
use crate::files::Content;
use crate::icons;
use crate::maps::{Listed, MapEditor};
use crate::parts::line;
use crate::text::TextEditor;
use crate::theme::*;
use crate::view::document::heading_key;
use crate::view::map::layers::{called, menu};
use crate::view::map::objects::mark;
use crate::view::{docs, suggesting};

/// How tall a row is, and how far one is in for each that it is in.
const ROW: f32 = 25.0;
const STEP: f32 = 13.0;

pub fn outline(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    if let Some(reading) = app.reading() {
        return docs::contents(reading, app, look);
    }
    if let Some(editor) = app.map() {
        return of_map(app, editor, look, layer);
    }
    let Some(Content::Text(editor)) = app.opened().map(|it| &it.content) else {
        return col();
    };
    let is_page = app.tabs.shown().is_some_and(|it| it.is_page());
    let line = editor.known().line_of(editor.edit.focus);
    let rows: Vec<El> = if editor.is_ghost() {
        let all = editor.outline();
        // The innermost one that the caret is in.
        let caret = editor.edit.focus;
        let here = all.iter().rposition(|it| it.whole.start <= caret && caret <= it.whole.end);
        all.iter().enumerate().map(|(at, it)| declared(at, it, Some(at) == here, look)).collect()
    } else {
        let all = headings(editor.text());
        let above = |it: &Heading| editor.known().line_of(it.at) <= line;
        let here = all.iter().rposition(above).filter(|_| !is_page);
        all.iter().enumerate().map(|(at, it)| headed(it, is_page, Some(at) == here, look)).collect()
    };
    if rows.is_empty() {
        let nothing = if editor.is_ghost() { "No symbols" } else { "No headings" };
        return col().px(super::ROW).child(text(nothing).font(BODY).color(look.muted).wrap());
    }
    col().key("outline").role("tree").label("Outline").focus_group().w_full().children(rows)
}

fn entry(key: String, name: &str, depth: usize, is_here: bool, look: &Look) -> El {
    let it = row()
        .key(key)
        .role("treeitem")
        .label(name.to_owned())
        .level(depth as u32 + 1)
        .checked(is_here)
        .w_full()
        .h(ROW)
        .pl(8.0 + depth as f32 * STEP)
        .pr(8.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .focusable(true);
    if is_here { it.fill(look.select) } else { it.hover(look.hover) }
}

/// The objects of a map under the layers they are on, the uppermost first. What has tiles is
/// beside the map.
fn of_map(app: &App, editor: &MapEditor, look: &Look, over: &mut Vec<El>) -> El {
    let (document, map) = (&editor.document, editor.map());
    let mut rows = Vec::new();
    for (at, layer) in map.layers.iter().enumerate().rev().filter(|it| !it.1.has_tiles()) {
        let is_here = document.layer() == at;
        let ink = if layer.is_visible { look.ink } else { look.muted };
        let (eye, name) = if layer.is_visible {
            (icon(&icons::EYE, 14.0).color(look.muted), "Hide Layer")
        } else {
            (icon(&icons::EYE_OFF, 14.0).color(look.faint), "Show Layer")
        };
        let is_seen = layer.is_visible;
        let eye = row()
            .key("eye")
            .role("button")
            .focusable(true)
            .label(name)
            .help(name)
            .size(20.0, 20.0)
            .center()
            .radius(5.0)
            .hover(look.select)
            .child(eye)
            .on_press(move |app: &mut App| {
                app.change_map(|it| {
                    let document = &mut it.editor.document;
                    document.edit_layer(seen(!is_seen), at, |it| it.is_visible = !is_seen);
                });
            });
        let is_it = is_here && document.object().is_none();
        rows.push(
            entry(format!("outline layer {at}"), &layer.name, 0, is_it, look)
                .child(icon(&icons::OBJECTS, 14.0).color(look.muted).a11y_hidden())
                .child(line(&layer.name, BODY, ink).grow(1.0))
                .child(eye)
                .on_press(move |app: &mut App| {
                    app.change_map(|it| {
                        it.editor.document.settle();
                        it.editor.document.go_to_layer(at);
                    });
                })
                .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
                    app.change_map(|it| {
                        it.editor.document.settle();
                        it.editor.document.go_to_layer(at);
                    });
                    app.map_art.menu = Some((Listed::OutlinedLayer, point));
                }),
        );
        for (object, it) in layer.objects().iter().enumerate() {
            let is_it = is_here && document.object() == Some(object);
            let ink = if layer.is_visible { look.soft } else { look.muted };
            let has_both = !it.name.is_empty() && !it.kind.is_empty();
            let kind = has_both.then(|| line(&it.kind, SMALL, look.quiet(is_it)));
            rows.push(
                entry(format!("outline object {at} {object}"), called(it), 1, is_it, look)
                    .child(mark(app, it, 18.0, look))
                    .child(line(called(it), BODY, ink).grow(1.0))
                    .children(kind)
                    .on_press(move |app: &mut App| {
                        app.change_map(|it| {
                            it.editor.document.settle();
                            it.editor.document.go_to_layer(at);
                        });
                        app.go_to_object(object);
                    })
                    .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
                        app.change_map(|it| {
                            it.editor.document.settle();
                            it.editor.document.go_to_layer(at);
                            it.editor.document.choose_object(Some(object));
                        });
                        app.map_art.menu = Some((Listed::OutlinedObject, point));
                    }),
            );
        }
    }
    let list =
        col().key("outline").role("tree").label("Outline").focus_group().w_full().children(rows);
    let list = menu(app, look, Listed::OutlinedLayer, list, over);
    menu(app, look, Listed::OutlinedObject, list, over)
}

/// Something that a program declares, with what it takes.
fn declared(at: usize, it: &Entry, is_here: bool, look: &Look) -> El {
    let meaning = &it.meaning;
    let (image, color) = suggesting::kind(meaning.sort, look);
    let (path, range) = meaning.at.clone().unwrap_or_default();
    // What a function takes is quieter than its name, and so is what a field begins with.
    let after = meaning.written.find(&meaning.name).map(|it| it + meaning.name.len());
    let rest = after.and_then(|it| meaning.written.get(it..)).unwrap_or_default().trim_end();
    let is_told = rest.starts_with('(') || rest.starts_with(" = ");
    let rest = if is_told { rest } else { "" };
    let ink = if is_here || it.depth == 0 { look.ink } else { look.soft };
    let small = TextStyle { size: 11.5, ..CODE };
    entry(format!("outline {at}"), &meaning.name, it.depth, is_here, look)
        .child(icon(image, 14.0).color(color).a11y_hidden())
        .child(
            row()
                .grow(1.0)
                .w(0.0)
                .child(text(meaning.name.clone()).font(CODE).color(ink))
                .child(line(rest, small, look.quiet(is_here))),
        )
        .on_press(move |app: &mut App, tx: &mut Tx| {
            app.go_and_remember(&path, range.clone(), tx);
        })
}

/// A heading. On the page that somebody reads it is scrolled to, and in its source the caret goes
/// there.
fn headed(it: &Heading, is_page: bool, is_here: bool, look: &Look) -> El {
    let (font, color) = match it.depth {
        0 => (TITLE, look.ink),
        1 => (BODY, look.ink),
        _ => (BODY, look.muted),
    };
    let at = it.at;
    entry(format!("outline {at}"), &it.words, it.depth.saturating_sub(1), is_here, look)
        .child(line(&it.words, font, color))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            if is_page {
                return app.in_main(tx, move |tx| tx.scroll_key_to(heading_key(at), 24.0));
            }
            let path = app.text().map(|it: &TextEditor| it.path.clone());
            if let Some(path) = path {
                app.go_and_remember(&path, at..at, tx);
            }
        })
}
