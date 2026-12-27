//! The windows beside the main one. They show the same app, so what is changed in one is seen in
//! all of them.

use rune::{ColorScheme, Cx, El, Key, KeyEvent, SharedWindowSpec, Tx, WindowOptions};

use crate::app::App;
use crate::commands::Command;
use crate::view;

/// Which of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Build,
}

impl Beside {
    /// What Rune knows it by.
    pub fn key(self) -> &'static str {
        match self {
            Beside::Build => "build",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Beside::Build => "Build",
        }
    }

    fn view(self) -> fn(&App, &mut Cx<App>) -> El {
        match self {
            Beside::Build => view::build_window,
        }
    }

    /// What is done once it is closed.
    fn closed(self) -> fn(&mut App, &mut Tx) {
        match self {
            Beside::Build => |app, _| {
                app.beside.retain(|it| *it != Beside::Build);
                app.end_build();
            },
        }
    }

    /// What Rune is to open.
    pub fn spec(self, app: &App) -> SharedWindowSpec<App> {
        let scheme = match app.settings.is_dark {
            Some(true) => ColorScheme::Dark,
            Some(false) => ColorScheme::Light,
            None => ColorScheme::System,
        };
        let spec = SharedWindowSpec::new(self.key(), self.title(), (480.0, 432.0), self.view())
            .options(WindowOptions::default().resizable(false))
            .chrome(crate::chrome())
            .centered()
            .color_scheme(scheme)
            .fit_content_height()
            // The theme may be another by the time that somebody comes back to it.
            .on_focus(|app, _, tx| app.dress(tx))
            .on_close(self.closed());
        match self {
            Beside::Build => spec.on_key(on_key).poll(|app, _, tx| app.watch_build(tx)),
        }
    }
}

impl App {
    /// Opens a window, or comes back to it if it is open.
    pub fn open_window(&mut self, which: Beside, tx: &mut Tx) {
        if self.beside.contains(&which) {
            tx.focus_window(which.key());
        } else {
            self.beside.push(which);
            tx.open_shared_window(which.spec(self));
        }
    }
}

/// The keys of a window that is there to do one thing.
fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    let is_close = Command::of(key, app, tx) == Some(Command::CloseFile);
    match key.key {
        Key::Enter => app.build_game(),
        Key::Escape => tx.close_window(),
        _ if is_close => tx.close_window(),
        _ => return false,
    }
    true
}
