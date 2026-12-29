//! What is in the window.

pub mod across;
mod auto;
mod building;
mod changes;
pub mod code;
pub mod docs;
pub mod document;
mod field;
mod finding;
mod fixing;
mod font;
mod making;
mod map;
mod marks;
mod minimap;
mod new_font;
mod new_game;
mod new_map;
mod new_particles;
mod new_song;
mod new_sprite;
mod new_tab;
mod open_package;
mod page;
mod pages;
pub mod palette;
pub mod panels;
pub mod particles;
mod picking;
mod playing;
pub mod preview;
mod provider;
mod renaming;
mod report;
pub mod settings;
pub mod song;
mod sound;
pub mod specimen;
pub mod splash;
mod sprite;
mod suggesting;
mod tabs;
mod tiles;
mod toolbar;
pub mod viewport;

use std::rc::Rc;

use rune::{Color, Cx, El, Key, KeyEvent, col, el, row};
use rune_kit::shell::{PaneMotion, SplitView};
use rune_kit::{Kit, Palette};

use studio_core::Dock;

use crate::app::{App, Over};
use crate::fonts::Use;
use crate::menus;
use crate::theme::{Look, SLIDE};

/// How far a page is from the window's edge and from a panel.
pub const EDGE: f32 = 6.0;

pub use building::window as build_window;
#[cfg(test)]
pub use panels::alone as panel_alone;
pub use panels::window as panel_window;
pub use playing::window as play_window;

/// The look that a window has now.
fn look_of(app: &App, cx: &Cx<App>) -> Rc<Look> {
    let letters = [Use::Code, Use::Output, Use::Terminal].map(|it| it.style(&app.settings));
    let is_dark = app.settings.is_dark.unwrap_or_else(|| cx.system_dark());
    let theme = app.tried_theme().unwrap_or_else(|| app.theme_of(is_dark));
    Look::with(theme, cx.system_increased_contrast(), letters)
}

/// The whole window.
pub fn window(app: &App, cx: &mut Cx<App>) -> El {
    // A click doesn't leave the keys with what was clicked: space plays the sound that is open,
    // not the file that was pressed to open it.
    cx.keyboard_focus_only();
    let look = look_of(app, cx);
    app.theme.set(look.theme);
    app.width.set(cx.window_width());
    app.height.set(cx.window_height());
    let mut layer = Vec::new();
    // The page draws its own card, so the one of the split view is not to be seen.
    let split = Kit {
        c: Palette { bg_base: Color::TRANSPARENT, border_muted: Color::TRANSPARENT, ..look.kit.c },
        ..look.kit.clone()
    };
    let is_still = cx.is_reduced_motion();
    let motion = |split: SplitView| {
        split
            .titlebar(false)
            .hide_sidebar_toggle()
            .flat_main(true)
            .pane_motion(PaneMotion::new().spring(SLIDE))
            .reduced_motion(is_still)
            .region_labels("Left sidebar", "Right sidebar")
    };
    // What is under the page is only under that, so the right side stays as tall as it is.
    let is_under = app.is_open(Dock::Bottom);
    let under = is_under.then(|| panels::bottom(app, &look, cx, &mut layer));
    // It comes up from the edge as the page makes room for it, and is never seen over that.
    let under = el()
        .key("under")
        .w_full()
        .h(if is_under { app.output } else { 0.0 })
        .clip_rounded(0.0)
        .children(under);
    let left = if app.is_open(Dock::Left) { 0.0 } else { EDGE };
    let right = if app.is_open(Dock::Right) { 0.0 } else { EDGE };
    let room = pages::pages(app, &look, cx, &mut layer);
    let room = row().w_full().h_full().pb(EDGE).pl(left).pr(right).child(room);
    let page = col()
        .w_full()
        .h_full()
        .child(el().w_full().grow(1.0).min_h(0.0).child(room))
        .child(under)
        .children(panels::edges(app, &look, true));
    // The toolbar goes over the panel too, so what is in it stays where it is when that opens.
    let desk = SplitView::new(page)
        .key("desk")
        .pane_keys("no-files", "page-pane", "panel-pane")
        .grip_keys("no-grip", "panel-grip")
        .inspector(
            &app.right(),
            |app: &mut App| &mut app.panel,
            panels::right(app, &look, cx, &mut layer),
        );
    let main = col().key("main").w_full().h_full().child(toolbar::toolbar(app, &look)).child(
        el().key("desk-room")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(motion(desk).build(&split))
            .children(panels::edges(app, &look, false)),
    );
    let whole = SplitView::new(main).sidebar(
        &app.left(),
        |app: &mut App| &mut app.sidebar,
        panels::left(app, &look, cx, &mut layer),
    );
    let whole = el().w_full().h_full().child(motion(whole).build(&split));
    let whole = if app.sides_change_by_themselves() { whole.instant_changes() } else { whole };
    let body = el()
        .w_full()
        .h_full()
        .child(whole)
        .children(toolbar::name(app, &look))
        .child(toolbar::sidebar_button(app, &look, cx))
        .children(menus::drawn(app, &look, &mut layer))
        .child(suggesting::layer())
        .on_drop_files(|app: &mut App, paths, tx| app.open_dropped(paths, tx));
    match app.over {
        Some(Over::Palette | Over::Themes) => palette::palette(app, &look, &mut layer),
        Some(Over::NewGame) => new_game::new_game(app, &look, &mut layer),
        Some(Over::Package) => open_package::open_package(app, &look, &mut layer),
        Some(Over::NewMap) => new_map::new_map(app, &look, &mut layer),
        Some(Over::NewSound) => new_song::new_song(app, &look, &mut layer, true),
        Some(Over::NewSong) => new_song::new_song(app, &look, &mut layer, false),
        Some(Over::NewParticles) => new_particles::new_particles(app, &look, &mut layer),
        Some(Over::NewFont) => new_font::new_font(app, &look, &mut layer),
        Some(Over::NewSprite) => new_sprite::new_sprite(app, &look, &mut layer, false),
        Some(Over::NewTiles) => new_sprite::new_sprite(app, &look, &mut layer, true),
        Some(Over::Provider) => provider::provider(app, &look, &mut layer),
        Some(Over::Settings) => settings::settings(app, &look, &mut layer),
        Some(Over::Splash) => splash::splash(app, &look, &mut layer),
        None => {}
    }
    new_sprite::closing(app, &look, &mut layer);
    new_sprite::throwing(app, &look, &mut layer);
    rune_kit::root(body, layer)
        .font(crate::theme::BODY)
        .color(look.ink)
        .on_window_focus(|app: &mut App, is_here, _| {
            app.art.is_space = false;
            // A key that is let go in another window is never heard of.
            app.change_song(crate::song::SongEditor::lift_all);
            if is_here {
                app.catch_up();
            }
        })
        .on_key_up(|app: &mut App, key: &KeyEvent, _| {
            // Space moves the canvas for as long as it is held.
            if matches!(&key.key, Key::Text(it) if it == " ") {
                app.art.is_space = false;
            }
            if let Key::Text(typed) = &key.key
                && let Some(editor) = app.song_mut()
            {
                typed.chars().flat_map(char::to_lowercase).for_each(|it| editor.lift(it));
            }
            false
        })
}
