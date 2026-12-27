//! The tabs of the files that are open, and what can be done with the one that is seen. They are
//! at the top of the page and no wider than it: what has no room is scrolled to.

use rune::{
    El, Icon, PayloadDragOutcome, PointerPress, ScrollFade, TextStyle, Tx, col, el, icon, row,
};
use rune_kit::{MenuItem, SegmentedControl, context_menu};
use studio_core::Edge;

use super::panels::files::icon_of;
use super::{docs, preview};
use crate::app::App;
use crate::commands::Command;
use crate::explorer::{FileAct, Spot};
use crate::icons;
use crate::new_tab;
use crate::parts::{at_once, line};
use crate::playing::PLACE;
use crate::tabs::{Shown, To};
use crate::theme::*;

/// How large the button is that closes one, and how far the name before it can go.
const CLOSE: f32 = 18.0;
const NAME: f32 = 170.0;
/// How far the ends of the band fade where there are more.
const FADE: f32 = 18.0;
/// A page that is less wide than this has fewer controls.
const NARROW: f32 = 460.0;

/// A tab that is held, by the path of its file.
pub struct Held(pub String);

/// The key of a file's tab.
pub fn key(path: &str) -> String {
    format!("tab {path}")
}

/// The key of all tabs of a page.
fn strip(app: &App) -> String {
    format!("tabs of {}", app.tabs.scope())
}

/// The band over the page.
pub fn head(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let mut controls = row().pr(5.0).items_center();
    if let Some(camera) = app.camera() {
        controls =
            controls.child(preview::controls(camera, app.page_width() < NARROW, look).ml(6.0));
    }
    if app.reading().is_some() {
        controls = controls.child(docs::controls(app, look).ml(6.0));
    }
    if app.tabs.shown().is_some_and(Shown::has_page) {
        controls = controls.child(page_or_source(app, look).ml(6.0));
    }
    let controls = at_once(controls.key(format!("controls of {}", app.shown_path())));
    look.head().key("page-head").child(tabs(app, look, layer)).child(controls)
}

fn tabs(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let all = app.tabs.all();
    let tab = |(at, shown): (usize, &Shown)| {
        // Two files can have the same name. Then their folders say which is which.
        let is_alone = |other: &Shown| {
            other.path() == shown.path() || other.opened.name() != shown.opened.name()
        };
        let is_seen = at == app.tabs.at();
        tab(app, shown, is_seen, !all.iter().all(is_alone), at, look)
    };
    let strip_key = strip(app);
    let strip = row()
        .key(strip_key.clone())
        .role("tablist")
        .label("Open files")
        .shrink()
        .h_full()
        .scroll_x()
        .scroll_fade(ScrollFade::strength(FADE))
        .scroll_margin(FADE + 4.0)
        .on_wheel_any(move |mut wheel, tx| {
            // A wheel that only goes up and down goes along them.
            if wheel.dx == 0.0 {
                wheel.dx = std::mem::take(&mut wheel.dy);
            }
            tx.forward_wheel_event_to(strip_key.clone(), wheel);
            true
        })
        .child(row().children(all.iter().enumerate().map(tab)));
    let plus = look.command_button("new-tab", Command::NewTab, app).ml(4.0);
    let plus = row().h_full().items_center().child(plus);
    // Beside the last one is room for the next, as in a browser.
    let rest = el().key("rest-of-tabs").grow(1.0).h_full().on_double_press(
        |app: &mut App, tx: &mut Tx| {
            app.open_new_tab(tx);
        },
    );
    let place = row().grow(1.0).w(0.0).h_full();
    let Some((path, point)) = app.tab_menu.clone().filter(|_| app.tabs.is_here()) else {
        return place.child(strip).child(plus).child(rest);
    };
    let act = |name: &str, act: fn(&mut App, &str, &mut Tx)| {
        let path = path.clone();
        MenuItem::new(name).on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.tab_menu = None;
            act(app, &path, tx);
        })
    };
    let here = app.tabs.here();
    let beside = |name: &str, image, edge| {
        let (path, to) = (path.clone(), To::Own { pane: here, edge });
        MenuItem::new(name).icon(image).disabled(!app.can_put(&path, to)).on_select(
            move |app: &mut App| {
                app.tab_menu = None;
                app.put_at(&path, to);
            },
        )
    };
    let at = all.iter().position(|it| it.path() == path).unwrap_or_default();
    let is_seen = at == app.tabs.at();
    let is_kept = all.get(at).is_some_and(|it| it.is_kept);
    let mut close = act("Close", |app, path, _| app.close_file(path));
    if let Some(keys) = Command::CloseFile.keys().filter(|_| is_seen) {
        close = close.shortcut(keys);
    }
    let is_own = all.get(at).is_some_and(|it| new_tab::is_own(it.path()));
    let mut menu = context_menu("tab-menu", strip, Some(point))
        .label("Tab")
        .min_width(210.0)
        .on_close(|app: &mut App| app.tab_menu = None)
        .item(close)
        .item(act("Close Others", |app, path, _| app.close_others(path)).disabled(all.len() < 2))
        .item(
            act("Close to the Right", |app, path, _| app.close_after(path))
                .disabled(at + 1 >= all.len()),
        )
        .item(act("Close All", |app, _, _| app.close_all()))
        .separator()
        .item(act("Keep Open", |app, path, _| app.tabs.keep(path)).disabled(is_kept))
        .separator()
        .item(beside("Move Right", &icons::COLUMNS, Edge::Right))
        .item(beside("Move Down", &icons::ROWS, Edge::Bottom));
    if path == PLACE {
        menu = menu.item(
            act("Move into New Window", |app, _, _| app.take_out_game(None)).icon(&icons::APP),
        );
    }
    if app.tabs.is_split() {
        menu = menu.item(Command::JoinPages.item(app));
    }
    if !is_own {
        let spot = [Spot::file(&path)];
        menu = menu
            .separator()
            .item(MenuItem::new("Add to Chat").on_select_tx({
                let path = path.clone();
                move |app: &mut App, tx: &mut Tx| app.add_to_chat(std::slice::from_ref(&path), tx)
            }))
            .separator()
            .item(FileAct::CopyPath.item(&spot))
            .item(FileAct::CopyWholePath.item(&spot))
            .separator()
            .item(FileAct::Rename.item(&spot))
            .item(FileAct::Reveal.item(&spot))
            .item(FileAct::Outside.item(&spot));
    }
    place.child(menu.build(&look.kit, layer).shrink()).child(plus).child(rest)
}

fn tab(app: &App, shown: &Shown, is_seen: bool, is_told: bool, at: usize, look: &Look) -> El {
    let (file, title) = (&shown.opened.file, shown.opened.name());
    let next = if shown.is_doc() { "page" } else { "file" };
    // Beside another page, only the one that has the keys has its name in full.
    let color = match (is_seen && app.tabs.is_here(), shown.is_kept) {
        (true, true) => look.ink,
        (true, false) => look.soft,
        (false, _) if is_seen => look.soft,
        (false, _) => look.muted,
    };
    let font = TextStyle { italic: !shown.is_kept, ..BODY };
    let more = if shown.is_kept {
        String::new()
    } else {
        format!("\nPreview: the next {next} you open replaces it. Double-click to keep it open.")
    };
    let path = if new_tab::is_own(&file.path) { title } else { &file.path };
    let mut name = row().gap(6.0).items_center();
    name = name.child(col().max_w(NAME).child(line(title, font, color)));
    if is_told && !shown.is_doc() && !file.folder().is_empty() {
        name = name.child(col().max_w(NAME).child(line(file.folder(), SMALL, look.faint)));
    }
    let closed = file.path.clone();
    let close = row()
        .key("close")
        .role("button")
        .label(format!("Close {title}"))
        .size(CLOSE, CLOSE)
        .center()
        .radius(5.0)
        .hover(look.select)
        .child(icon(&icons::CLOSE, 13.0).color(look.muted))
        .on_press(move |app: &mut App| app.close_file(&closed));
    // Elsewhere it is there only under the pointer, and its room is kept. A dot is there instead
    // while something isn't saved.
    let is_changed = shown.is_changed();
    let close = if is_seen && !is_changed { close } else { close.group_opacity(0.0, 1.0) };
    let dot = is_changed.then(|| {
        let dot = el().size(8.0, 8.0).radius(4.0).fill(look.soft);
        let dot = row().absolute(0.0, 0.0).size(CLOSE, CLOSE).center().child(dot);
        dot.key("unsaved").label("Unsaved").group_opacity(1.0, 0.0)
    });
    let close = el().size(CLOSE, CLOSE).children(dot).child(close);
    let mut it = look
        .tab(icon_of(file), name, color, is_seen, at == 0)
        .key(key(&file.path))
        .label(path.to_owned())
        .help(format!("{path}{more}"))
        .pr(6.0)
        .hover_group_pointer()
        .child(close);
    if is_seen {
        // What is new in the tab that is seen brings all of it into view.
        let (name, page) = (key(&file.path), app.tabs.scope());
        let seen = el().key("seen").absolute(0.0, 0.0).size(0.0, 0.0);
        it = it.child(seen.on_mount_any(move |tx| {
            tx.scroll_into_view_in(page.clone(), name.clone());
        }));
    }
    let is_game = file.path == PLACE;
    let [show, keep, shut, menu] = std::array::from_fn(|_| file.path.clone());
    let (image, title, ghost) = (icon_of(file), title.to_owned(), Look::of(look.is_dark));
    it.on_press(move |app: &mut App| app.go_to_tab(&show))
        .on_double_press(move |app: &mut App| app.tabs.keep(&keep))
        .on_middle_press(move |app: &mut App| app.close_file(&shut))
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.tab_menu = Some((menu.clone(), point));
        })
        .drag_payload(Held(file.path.clone()))
        .drag_preview(move |_: &App| held(image, &title, &ghost))
        .on_payload_drag_end(move |app: &mut App, end, _| {
            app.moving.page = None;
            if let (true, PayloadDragOutcome::ReleasedOutside { screen }) = (is_game, end) {
                app.take_out_game(screen);
            }
        })
}

/// The tab that is held, as it follows the pointer.
fn held(image: &'static Icon, name: &str, look: &Look) -> El {
    let it = row().h(30.0).pl(10.0).pr(12.0).gap(7.0).items_center();
    let it = it.child(icon(image, 14.0).color(look.ink));
    look.raise(it.child(line(name, BODY, look.ink)), CONTROL)
}

/// Whether Markdown is shown as a page or as it was written.
fn page_or_source(app: &App, look: &Look) -> El {
    SegmentedControl::new(&["Preview", "Source"], Some(usize::from(app.is_source())))
        .key("page-or-source")
        .label("View mode")
        .icons(&[Some(&icons::EYE), Some(&icons::SOURCE)])
        .icon_size(14.0)
        .icon_only(true)
        .fit()
        .on_pick(|app: &mut App, at, _| app.show_source(at == 1))
        .build(&look.kit)
        .help_keys(Command::Source.keys())
}
