//! The editor of Lumen, an app for making games: `Lumen <folder>`. Lumen itself is a part of it.

// A program with a window has no terminal beside it on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod act;
mod app;
mod app_icon;
mod art;
mod building;
mod camera;
mod chatting;
mod checking;
mod choosing;
mod commands;
mod comparing;
mod docks;
mod docs;
mod document;
mod entities;
mod explorer;
mod files;
mod finding;
mod fixing;
mod font_act;
mod fonts;
mod icons;
mod kinds;
mod lettering;
mod library;
mod live;
mod map_act;
mod maps;
mod menus;
mod new_tab;
mod organizing;
mod outside;
mod page_act;
mod pages;
mod particle_act;
mod particles;
mod parts;
mod picking;
mod pictures;
mod pixel_fonts;
mod playing;
mod previewing;
mod renaming;
mod resources;
mod saving;
mod searching;
mod sheets;
mod song;
mod song_act;
mod sound;
mod specimen;
mod sprites;
mod suggesting;
mod tabs;
mod terminal;
#[cfg(test)]
mod tests;
mod text;
mod text_act;
mod theme;
mod themes;
mod tiles;
mod timeline;
mod undoing;
mod updating;
mod view;
mod windows;
mod writing;

use app::App;
use rune::AppSpec;

/// What the app looks like in the Dock and in the taskbar: the logo, in the colour of the text, on
/// a dark tile. Both were drawn from `lumen.svg`. On a Mac an icon has room around it, as
/// Apple's grid has, which would only make it small elsewhere.
const ICON: &[u8] = if cfg!(target_os = "macos") {
    include_bytes!("../../../resources/app/lumen.icns")
} else {
    include_bytes!("../../../resources/app/window.png")
};

fn main() {
    // To play a game, the editor starts itself once more, and is Lumen then. The game has a
    // process of its own, so one that crashes or never ends takes nothing of the editor with it.
    let mut arguments = std::env::args_os().skip(1);
    let what = arguments.next();
    if what.as_ref().is_some_and(|it| it == app::PLAY) {
        std::process::exit(lumen::cli::run(arguments.collect()));
    }
    // Claude Code starts it to have the tools of Lumen.
    if what.is_some_and(|it| it == chatting::TOOLS) {
        std::process::exit(chatting::offer_tools(arguments));
    }
    if std::env::args_os().nth(1).is_some_and(|it| it == updating::UPDATE) {
        std::process::exit(updating::without_window());
    }
    let spec = AppSpec {
        min_size: Some(view::LEAST),
        fonts: theme::FONTS,
        families: theme::FAMILIES,
        setup: Some(App::set_up),
        poll: Some(App::poll),
        on_key: Some(App::on_key),
        scenes: app::SCENES,
        ..AppSpec::new("Lumen Studio", (1200.0, 760.0), App::start, view::window)
    };
    let settings = studio_core::Settings::place().map(|it| studio_core::Settings::read(&it));
    let settings = settings.unwrap_or_default();
    let chosen = app_icon::chosen(&settings);
    if !chosen.is_standard() {
        chosen.show();
        chosen.keep_again();
    } else if let Err(why) = rune::set_app_icon(ICON) {
        eprintln!("the icon can't be shown: {why}");
    }
    let app = rune::App::new(spec)
        .chrome(view::chrome())
        .on_modifiers(App::hold)
        .on_field_menu(App::ask_field_menu)
        .on_ime(App::compose_in_terminal)
        .on_placement(|app, to, _| {
            app.has_moved(None, to);
            false
        })
        // What is opened with the app in the Finder.
        .on_open_files(App::open_dropped)
        .on_focus(|app, has_focus, _| {
            if has_focus {
                app.windows.front = None;
            }
        })
        .on_close(|app, tx| {
            app.close();
            // The windows beside this one are nothing without it.
            tx.quit();
        })
        // Quitting from the menu closes no window first.
        .on_quit(|app, _| app.close());
    let app = match windows::last_place(&settings) {
        Some(place) => app.window_placement(place),
        None => app.centered(),
    };
    // Elsewhere there is no place for one that isn't in the window.
    if cfg!(target_os = "macos") {
        menus::use_bar(app.handle());
    }
    app.run();
}
