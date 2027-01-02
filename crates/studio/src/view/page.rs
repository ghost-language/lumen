//! The page: the file that is open.

use rune::{Cx, El, col, el, row, text};
use rune_kit::ScrollBar;

use super::toolbar::TALL;
use super::{
    changes, code, docs, document, font, library, map, new_tab, particles, playing, preview, song,
    sound, specimen, splash, sprite, table, tabs, tiles, writing,
};
use crate::app::App;
use crate::commands::Command;
use crate::files::Content;
use crate::kinds;
use crate::parts::{at_once, told};
use crate::tabs::Shown;
use crate::theme::*;

/// How far what is on a page is from its edge.
const PAD: f32 = 14.0;

pub fn page(app: &App, look: &Look, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    if let Some(camera) = app.camera() {
        camera.set_room(cx.layout_size_in(&app.tabs.scope(), "stage").unwrap_or_default());
    }
    let mut card = col().key("page").grow(1.0).min_h(0.0).w_full().padding(1.0);
    if app.opened().is_some() {
        card = card.child(tabs::head(app, look, layer));
    }
    if let Some(why) = app.problem.as_ref().filter(|_| app.tabs.is_here()) {
        card = card.child(problem(why, look));
    }
    card = card.child(match app.tabs.shown() {
        Some(shown) => body(app, shown, look, cx, layer),
        None => at_once(welcome(app, look)),
    });
    look.card(card).h_full()
}

/// What didn't work, until something does.
fn problem(why: &str, look: &Look) -> El {
    let words = text(told(why)).font(BODY).color(look.red.ink).wrap().selectable(true);
    el().w_full().padding(PAD).child(
        row()
            .key("problem")
            .role("alert")
            .w_full()
            .px(14.0)
            .py(10.0)
            .radius(BLOCK)
            .fill(look.red.back)
            .child(words),
    )
}

/// The page before there is a game.
fn welcome(app: &App, look: &Look) -> El {
    if app.project.is_some() {
        let page = col().key("no-file").w_full().grow(1.0).min_h(0.0);
        return page.child(new_tab::page(app, look));
    }
    splash::page(app, look)
}

fn body(app: &App, shown: &Shown, look: &Look, cx: &Cx<App>, layer: &mut Vec<El>) -> El {
    let opened = &shown.opened;
    let inside = match &opened.content {
        Content::Text(editor) if shown.is_page() && editor.has_page() => match &editor.known().page
        {
            _ if editor.is_written() => writing::page(app, shown, editor, look, layer),
            Some(page) => document::page(page, app, look)
                .key(shown.key())
                .on_scroll_offset(shown.hears_scroll())
                .on_mount_any(shown.goes_back())
                .scroll_bar_styled(look.bar()),
            None => el(),
        },
        Content::Text(editor) if let Some(table) = editor.table().filter(|_| shown.is_page()) => {
            table::page(app, shown, editor, &table, look, layer)
        }
        Content::Text(editor) => {
            let code = code::page(app, shown, editor, look, cx, layer);
            if editor.is_tiled {
                col()
                    .w_full()
                    .h_full()
                    .child(sprite::offer(
                        "This map was made with Tiled. Convert it to edit it here.",
                        Command::FromTiled,
                        "Convert",
                        look,
                    ))
                    .child(col().w_full().grow(1.0).min_h(0.0).child(code))
            } else {
                code
            }
        }
        Content::Picture { pixels, .. } => match &shown.camera {
            Some(camera) => {
                let picture = preview::picture(app, pixels, camera, look);
                el().key(opened.file.path.clone()).w_full().h_full().child(picture)
            }
            None => el(),
        },
        Content::Sprite(editor) => match &shown.camera {
            Some(camera) => sprite::page(app, editor, camera, look, cx, layer),
            None => el(),
        },
        Content::Map(editor) => match &shown.camera {
            Some(camera) => map::page(app, editor, camera, look, cx, layer),
            None => el(),
        },
        Content::Tiles(it) if it.is_drawing => match shown.camera.as_ref().zip(it.drawing.as_ref())
        {
            Some((camera, drawing)) => sprite::page(app, drawing, camera, look, cx, layer),
            None => el(),
        },
        Content::Tiles(editor) => match &shown.camera {
            Some(camera) => tiles::page(app, editor, camera, look, cx, layer),
            None => el(),
        },
        Content::Sound(sound) => sound::page(app, sound, look, cx).key(opened.file.path.clone()),
        Content::Font(font) => specimen::page(app, font, &opened.file.path, look, cx),
        Content::Song(editor) => song::page(app, editor, look, cx, layer),
        Content::PixelFont(editor) => font::page(app, editor, &opened.file.path, look, cx, layer),
        Content::Particles(editor) => match &shown.camera {
            Some(camera) => particles::page(app, editor, camera, look, cx, layer),
            None => el(),
        },
        Content::Doc(reading) => docs::page(*reading, app, look)
            .key(shown.key())
            .on_scroll_offset(shown.hears_scroll())
            .on_mount_any(shown.goes_back())
            .on_mount_any(docs::goes_to(*reading))
            .scroll_bar_styled(look.bar()),
        Content::New => new_tab::page(app, look),
        Content::Game => playing::page(app, look, cx),
        Content::Changes => changes::page(app, look),
        Content::Pack(_) => library::page(app, &opened.file.path, look, cx),
        Content::Nothing(why) => {
            let empty =
                look.empty(kinds::of(&opened.file).image, "Can't show this file", &told(why));
            col().key("nothing").w_full().h_full().center().pb(TALL).child(empty)
        }
    };
    let page = col().key(format!("page of {}", shown.path())).w_full().h_full().child(inside);
    // Nothing in a page slides or fades to where it belongs: a picture would be on its way still while
    // the grid over it is there already.
    row().key("body").w_full().grow(1.0).min_h(0.0).instant_changes().child(at_once(page))
}
