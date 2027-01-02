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
pub mod keys;
pub mod library;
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
mod organizing;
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
mod table;
mod tabs;
mod tiles;
mod toolbar;
pub mod viewport;
mod writing;

use std::rc::Rc;

use rune::{Chrome, Color, Cx, El, Key, KeyEvent, col, el, row};
use rune_kit::shell::{PaneMotion, SplitView};
use rune_kit::{Kit, Palette};

use studio_core::{Dock, INTERFACE_SIZES};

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

/// The smallest that the window can be made, and the least room that there is in it.
pub const LEAST: (f32, f32) = (640.0, 420.0);

/// What the system draws of a window whose page goes up to its edge.
pub fn chrome() -> Chrome {
    Chrome {
        // Only a Mac draws its buttons over the sidebar, and only there is room left for them.
        full_size_content: cfg!(target_os = "macos"),
        traffic_lights: cfg!(target_os = "macos").then_some((14.0, 11.0)),
        drag_regions: true,
    }
}

/// How many times as large as usual the window is drawn.
#[derive(Clone, Copy, Default)]
pub struct Zoom {
    /// What was asked for the last time.
    pub asked: f32,
    /// What the window was drawn at the last time, which may be what was asked for before that.
    was: f32,
    /// How many pixels of the screen a point of the window has if it isn't zoomed.
    scale: f32,
}

impl Zoom {
    /// As much as is wanted, but in a small window not more than leaves room for everything.
    ///
    /// Rune says how large the window is in points that are zoomed already, and how many pixels one
    /// of those has. So it has to be found out first how many it would have without.
    fn fits(&mut self, wanted: f32, [wide, tall]: [f32; 2], scale: f32) -> f32 {
        let is = |zoom: f32| (self.scale * zoom - scale).abs() < 0.001 * scale;
        if self.scale == 0.0 {
            // Nothing was zoomed yet.
            (self.scale, self.was) = (scale, 1.0);
        } else if is(self.asked) {
            self.was = self.asked;
        } else if !is(self.was) {
            // It is on another screen.
            (self.scale, self.was) = (scale / self.asked, self.asked);
        }
        let most = (wide * self.was / LEAST.0).min(tall * self.was / LEAST.1);
        self.asked = wanted.min(most.max(1.0));
        self.asked
    }
}

/// How large the interface is to be: as the settings say, or else the system. There are only the
/// sizes of the settings, as that is what is looked at.
pub fn interface_size(app: &App, system: f32) -> u16 {
    let nearest = || {
        let far = |it: &u16| (i32::from(*it) - (system * 100.0).round() as i32).abs();
        INTERFACE_SIZES.into_iter().min_by_key(far).unwrap_or(100)
    };
    app.settings.interface_size.unwrap_or_else(nearest)
}

/// The look that a window has now, drawn as large as the interface is to be.
fn look_of(app: &App, cx: &mut Cx<App>) -> Rc<Look> {
    let size = f32::from(interface_size(app, cx.system_text_scale())) / 100.0;
    app.interface.set(size);
    cx.zoom(size);
    let letters = [Use::Code, Use::Output, Use::Terminal].map(|it| it.style(&app.settings));
    let is_dark = app.settings.is_dark.unwrap_or_else(|| cx.system_dark());
    let theme = app.tried_theme().unwrap_or_else(|| app.theme_of(is_dark));
    let look = Look::with(theme, cx.system_increased_contrast(), letters);
    app.theme.set(look.theme);
    app.is_in_front.set(cx.window_focused());
    look
}

/// The whole window.
pub fn window(app: &App, cx: &mut Cx<App>) -> El {
    // A click doesn't leave the keys with what was clicked: space plays the sound that is open,
    // not the file that was pressed to open it.
    cx.keyboard_focus_only();
    let look = look_of(app, cx);
    let (wide, tall) = (cx.window_width(), cx.window_height());
    app.width.set(wide);
    app.height.set(tall);
    let mut zoom = app.zoom.get();
    cx.zoom(zoom.fits(app.interface.get(), [wide, tall], cx.env().scale));
    app.zoom.set(zoom);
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
    let main = col()
        .key("main")
        .w_full()
        .h_full()
        .child(toolbar::behind(app, toolbar::toolbar(app, &look)))
        .child(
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
        .child(toolbar::behind(app, toolbar::name(app, &look, &mut layer)))
        .child(toolbar::behind(app, toolbar::sidebar_button(app, &look, cx)))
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
        Some(Over::Provider) if app.chatting.is_adding(false) => {
            provider::provider(app, &look, &mut layer);
        }
        Some(Over::Splash) => splash::splash(app, &look, &mut layer),
        Some(Over::Taking) => library::adding(app, &look, &mut layer),
        Some(Over::Organizing) => organizing::dialog(app, &look, &mut layer),
        Some(Over::Provider) | None => {}
    }
    new_sprite::closing(app, &look, &mut layer);
    panels::chat::deleting(app, &look, &mut layer);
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
