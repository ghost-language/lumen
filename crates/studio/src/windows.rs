//! The windows beside the main one: that of a build, the settings, the game that is played, and the
//! panels that somebody has taken out. They show the same app, so what is changed in one is seen in all.
//!
//! What scrolls and which field has the keys belong to one window alone. So whoever asks for that
//! says where, and it is done by that window as soon as it has its turn.

use std::path::PathBuf;

use rune::{
    ColorScheme, Cx, El, Key, KeyEvent, SharedWindowSpec, TextEdit, Tx, WindowHandle,
    WindowOptions, WindowPlacement,
};
use studio_core::{Frame, Panel, Settings};

use crate::app::App;
use crate::commands::Command;
use crate::docks;
use crate::new_tab;
use crate::tabs::Shown;
use crate::view;
use crate::view::settings::{self, Page};

/// What Rune calls the main window.
const MAIN: &str = "main";

/// One of the windows beside the main one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Build,
    Settings,
    /// The game that is played, in place of its tab.
    Play,
    Panel(Panel),
}

/// One that is open.
pub struct Window {
    pub which: Beside,
    handle: WindowHandle,
    /// Whether it was told to be dark, and nothing before it was.
    scheme: Option<Option<bool>>,
    /// What it was called at last, if that isn't always the same.
    title: Option<&'static str>,
}

/// Something that another window is to do.
type Act = Box<dyn FnOnce(&mut App, &mut Tx)>;

/// What there is to know of the windows.
#[derive(Default)]
pub struct Windows {
    pub open: Vec<Window>,
    /// What is to be done, each by one of them. Nothing is the main one.
    told: std::cell::RefCell<Vec<(Option<Beside>, Act)>>,
    /// The one that has the keys, if it isn't the main one.
    pub front: Option<Beside>,
    /// Whether the settings are open.
    pub has_settings: bool,
    /// Whether the game that is played has a window instead of a tab.
    pub plays: bool,
    /// Where something was let go that now gets a window.
    pub let_go: Option<(i32, i32)>,
    /// Whether everything ends. The windows are there again the next time.
    pub is_ending: bool,
    /// Whether the main window was told to be dark.
    scheme: Option<Option<bool>>,
    /// What the system knows of the main window.
    pub known: Known,
}

/// What the system is told of the main window: its name, whether something in it isn't saved, and
/// the file that it shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    pub title: String,
    pub is_changed: bool,
    pub file: Option<PathBuf>,
}

impl Beside {
    /// What Rune knows it by, which is also its name in the settings.
    pub fn key(self) -> &'static str {
        match self {
            Beside::Build => "build",
            Beside::Settings => "settings",
            Beside::Play => "play",
            Beside::Panel(panel) => panel.word(),
        }
    }

    /// The one with that key.
    pub fn of(key: &str) -> Option<Beside> {
        match key {
            "build" => Some(Beside::Build),
            "settings" => Some(Beside::Settings),
            "play" => Some(Beside::Play),
            _ => Panel::of(key).map(Beside::Panel),
        }
    }

    /// The one that a handler was called in, and nothing for the main one.
    pub fn here(tx: &Tx) -> Option<Beside> {
        Beside::of(tx.window_key()?)
    }

    fn title(self) -> &'static str {
        match self {
            Beside::Build => "Build",
            Beside::Settings => "Settings",
            Beside::Play => "Game",
            Beside::Panel(panel) => docks::name(panel),
        }
    }

    /// How large it is at first.
    fn size(self) -> (f32, f32) {
        match self {
            Beside::Build => (480.0, 432.0),
            Beside::Settings => settings::SIZE.into(),
            Beside::Play => (960.0, 600.0),
            Beside::Panel(panel) => match panel {
                Panel::Output | Panel::Terminal => (760.0, 420.0),
                Panel::Problems => (680.0, 360.0),
                Panel::Preview => (480.0, 420.0),
                Panel::Chat => (440.0, 640.0),
                _ => (320.0, 520.0),
            },
        }
    }

    fn view(self) -> fn(&App, &mut Cx<App>) -> El {
        match self {
            Beside::Build => view::build_window,
            Beside::Settings => settings::window,
            Beside::Play => view::play_window,
            Beside::Panel(_) => view::panel_window,
        }
    }

    /// What Rune is to open.
    pub fn spec(self, app: &App) -> SharedWindowSpec<App> {
        let scheme = match app.settings.is_dark {
            Some(true) => ColorScheme::Dark,
            Some(false) => ColorScheme::Light,
            None => ColorScheme::System,
        };
        // As much is in it, however large that is.
        let (size, large) = (self.size(), app.interface.get());
        let size = (size.0 * large, size.1 * large);
        let spec = SharedWindowSpec::new(self.key(), self.title(), size, self.view())
            .color_scheme(scheme)
            .on_key(on_key)
            .on_ime(App::compose_in_terminal)
            .poll(|app, _, tx| app.follow_beside(tx))
            .on_focus(|app: &mut App, has_focus, tx| app.has_come_to_front(has_focus, tx))
            .on_close(|app: &mut App, tx| app.has_closed(Beside::here(tx)));
        if self == Beside::Build {
            let options = WindowOptions::default().resizable(false);
            return spec.options(options).centered().fit_content_height();
        }
        let spec = match self {
            // On a Mac its list of pages goes up to the edge, as the system's own has it.
            Beside::Settings => spec.min_size(view::LEAST).chrome(view::chrome()),
            _ => spec.min_size((240.0, 160.0)),
        };
        let spec = spec.on_placement(|app: &mut App, it, tx| {
            app.has_moved(Beside::here(tx), it);
            false
        });
        let mut place = app.settings.windows.get(self.key()).map(placement);
        if let Some(at) = app.windows.let_go {
            // It is held at its tab, which isn't its corner.
            let at = (at.0 - 60, at.1 - 16);
            match &mut place {
                Some(place) => place.position = at,
                None => {
                    return spec.options(WindowOptions::default().position(at));
                }
            }
        }
        match place {
            Some(place) => spec.window_placement(place),
            None if self == Beside::Settings => spec.centered(),
            None => spec,
        }
    }
}

/// Where the main window was the last time.
pub fn last_place(settings: &Settings) -> Option<WindowPlacement> {
    let place = settings.windows.get(MAIN).map(placement)?;
    Some(WindowPlacement { maximized: settings.fills_screen, ..place })
}

fn placement(it: &Frame) -> WindowPlacement {
    WindowPlacement {
        position: it.at,
        content_position: it.at,
        content_size: it.size,
        scale: it.scale,
        ..WindowPlacement::default()
    }
}

impl App {
    /// What the main window is called: the file that is seen, and the game.
    fn name_of_window(&self) -> Option<String> {
        let game = &self.project.as_ref()?.name;
        Some(match self.opened() {
            Some(opened) => format!("{} — {game}", opened.name()),
            None => game.clone(),
        })
    }

    /// Opens a window, or comes back to it if it is open.
    pub fn open_window(&mut self, which: Beside, tx: &mut Tx) {
        if self.is_there(which) {
            return tx.focus_window(which.key());
        }
        let handle = tx.open_shared_window(which.spec(self));
        self.windows.open.push(Window { which, handle, scheme: None, title: None });
        self.windows.let_go = None;
    }

    pub fn is_there(&self, which: Beside) -> bool {
        self.windows.open.iter().any(|it| it.which == which)
    }

    /// The window that a panel is in, and nothing if that is the main one.
    pub fn home(&self, panel: Panel) -> Option<Beside> {
        self.panels().is_apart(panel).then_some(Beside::Panel(panel))
    }

    /// Has a window scroll, or give the keys to one of its fields.
    pub fn in_window(&self, to: Option<Beside>, tx: &mut Tx, act: impl FnOnce(&mut Tx) + 'static) {
        if Beside::here(tx) == to {
            act(tx);
        } else {
            self.tell(to, move |_, tx| act(tx));
        }
    }

    /// The same, for the main window, which comes to the front for it.
    pub fn in_main(&self, tx: &mut Tx, act: impl FnOnce(&mut Tx) + 'static) {
        if Beside::here(tx).is_some() {
            tx.focus_window(MAIN);
        }
        self.in_window(None, tx, act);
    }

    fn tell(&self, to: Option<Beside>, act: impl FnOnce(&mut App, &mut Tx) + 'static) {
        self.windows.told.borrow_mut().push((to, Box::new(act)));
        if let Some(waker) = self.waker() {
            waker();
        }
    }

    /// Leaves something to the main window if this is another one. Says whether it does.
    pub fn leaves_to_main(
        &self,
        tx: &mut Tx,
        act: impl FnOnce(&mut App, &mut Tx) + 'static,
    ) -> bool {
        let is_beside = Beside::here(tx).is_some();
        if is_beside {
            tx.focus_window(MAIN);
            self.tell(None, act);
        }
        is_beside
    }

    /// Does what this window was told, and answers whether there was anything.
    fn do_what_was_told(&mut self, tx: &mut Tx) -> bool {
        let here = Beside::here(tx);
        let told = self.windows.told.get_mut();
        if told.is_empty() {
            return false;
        }
        let (own, others) = std::mem::take(told).into_iter().partition(|it| it.0 == here);
        // A window that is gone, or never came, does nothing any more.
        let is_open = |to: Option<Beside>| to.is_none_or(|to| self.is_there(to));
        let mut others: Vec<(Option<Beside>, Act)> = others;
        others.retain(|it| is_open(it.0));
        *self.windows.told.get_mut() = others;
        let own: Vec<(Option<Beside>, Act)> = own;
        let has_done = !own.is_empty();
        own.into_iter().for_each(|(_, act)| act(self, tx));
        has_done
    }

    /// Opens the windows that there are to be, and closes the others.
    pub fn follow_windows(&mut self, tx: &mut Tx) -> bool {
        self.tell_system(tx);
        let mut wanted: Vec<Beside> =
            self.panels().apart().iter().map(|it| Beside::Panel(*it)).collect();
        if self.windows.plays {
            wanted.push(Beside::Play);
        }
        if self.windows.has_settings {
            wanted.push(Beside::Settings);
        }
        self.windows.open.retain(|it| {
            let stays = it.which == Beside::Build || wanted.contains(&it.which);
            if !stays {
                it.handle.close();
            }
            stays
        });
        for which in wanted {
            if !self.is_there(which) {
                self.open_window(which, tx);
            }
        }
        self.do_what_was_told(tx)
    }

    /// What each window beside the main one does on its turn.
    fn follow_beside(&mut self, tx: &mut Tx) -> bool {
        let here = Beside::here(tx);
        // The theme can have changed in another one.
        let is_dark = self.tried_theme().map(|it| it.is_dark).or(self.settings.is_dark);
        let own = self.windows.open.iter_mut().find(|it| Some(it.which) == here);
        let is_new = own.is_some_and(|it| it.scheme.replace(is_dark) != Some(is_dark));
        if is_new {
            self.dress(tx);
        }
        if here == Some(Beside::Settings) {
            self.name_settings(tx);
        }
        let has_heard = here == Some(Beside::Build) && self.watch_build(tx);
        self.do_what_was_told(tx) | has_heard
    }

    /// The window of the settings is called what its page is, as on a Mac. Elsewhere its name stays,
    /// as that of the page is right under it.
    fn name_settings(&mut self, tx: &mut Tx) {
        let name = if cfg!(target_os = "macos") { self.page.name() } else { "Settings" };
        let own = self.windows.open.iter_mut().find(|it| it.which == Beside::Settings);
        if own.is_some_and(|it| it.title.replace(name) != Some(name)) {
            tx.set_title(name);
        }
    }

    /// Has the system know which game and file the main window shows, and whether it is dark.
    fn tell_system(&mut self, tx: &mut Tx) {
        // Somebody can have chosen another theme in the settings.
        let is_dark = self.tried_theme().map(|it| it.is_dark).or(self.settings.is_dark);
        let was = self.windows.scheme.replace(is_dark);
        if was != Some(is_dark) && (was.is_some() || is_dark.is_some()) {
            self.dress(tx);
        }
        let known = self.known();
        if known == self.windows.known {
            return;
        }
        tx.set_title(&*known.title);
        tx.set_document_edited(known.is_changed);
        tx.set_represented_file(known.file.clone());
        self.windows.known = known;
    }

    fn known(&self) -> Known {
        let name = self.name_of_window();
        // On a Mac the menu bar says which app it is.
        let app = (!cfg!(target_os = "macos")).then_some("Lumen Studio");
        let title = name.as_deref().into_iter().chain(app).collect::<Vec<&str>>().join(" — ");
        let shown = self.tabs.shown().filter(|it| !new_tab::is_own(it.path()));
        let folder = self.project.as_ref().map(|it| &it.folder);
        Known {
            title: if title.is_empty() { "Lumen Studio".to_owned() } else { title },
            is_changed: shown.is_some_and(Shown::is_changed),
            file: shown.zip(folder).map(|(it, folder)| folder.join(it.path())),
        }
    }

    fn has_come_to_front(&mut self, has_focus: bool, tx: &Tx) {
        let here = Beside::here(tx);
        if has_focus {
            self.windows.front = here;
            self.catch_up();
        } else if self.windows.front == here {
            self.windows.front = None;
        }
    }

    /// Somebody has closed a window. A panel goes back to where it was, and the game ends.
    pub fn has_closed(&mut self, which: Option<Beside>) {
        let Some(at) = self.windows.open.iter().position(|it| Some(it.which) == which) else {
            return;
        };
        let window = self.windows.open.remove(at);
        if self.windows.front == which {
            self.windows.front = None;
        }
        if self.windows.is_ending {
            return;
        }
        match window.which {
            Beside::Build => self.end_build(),
            Beside::Settings => self.end_settings(),
            Beside::Play => {
                self.windows.plays = false;
                if self.screen.is_some() {
                    self.stop();
                }
            }
            Beside::Panel(panel) => {
                self.settings.panels.join(panel);
                self.keep_settings();
            }
        }
    }

    /// Remembers where a window is, for the next time.
    pub fn has_moved(&mut self, which: Option<Beside>, to: WindowPlacement) {
        if which.is_none() && !to.minimized {
            self.settings.fills_screen = to.maximized;
        }
        if to.minimized || to.maximized || to.full_screen {
            return;
        }
        let key = which.map_or(MAIN, Beside::key);
        let frame = Frame { at: to.position, size: to.content_size, scale: to.scale };
        self.settings.windows.insert(key.to_owned(), frame);
    }

    /// Opens the settings, or comes back to them, and turns to a page if one is meant.
    pub fn open_settings(&mut self, page: Option<Page>, tx: &mut Tx) {
        if Beside::here(tx).is_some() {
            // Only the main window opens others.
            return self.tell(None, move |app, tx| app.open_settings(page, tx));
        }
        if let Some(page) = page {
            self.turn_to(page);
        }
        self.windows.has_settings = true;
        self.open_window(Beside::Settings, tx);
        let key = self.page.key();
        self.in_window(Some(Beside::Settings), tx, |tx| tx.focus_when_shown(key, false));
    }

    /// Forgets what was done in the settings. The page that was seen last is there the next time.
    fn end_settings(&mut self) {
        self.windows.has_settings = false;
        if self.chatting.is_adding(true) {
            self.stop_adding();
        }
        self.asked = TextEdit::new("");
        self.pages_before.clear();
        self.pages_after.clear();
        self.keep_settings();
    }

    /// Gives a panel a window, or comes to it if it has one. It is where it was let go, if it was
    /// pulled out.
    pub fn take_out(&mut self, panel: Panel, at: Option<(i32, i32)>) {
        self.settings.panels.part(panel);
        self.windows.let_go = at;
        self.keep_settings();
    }

    /// Has the game be played in a window that belongs to the editor instead of its tab.
    pub fn take_out_game(&mut self, at: Option<(i32, i32)>) {
        self.windows.plays = true;
        self.windows.let_go = at;
        self.close_file(crate::playing::PLACE);
    }

    /// Does a command, wherever it was asked for. What it shows is mostly in the main window.
    pub fn command(&mut self, command: Command, tx: &mut Tx) {
        let Some(here) = Beside::here(tx).or(self.windows.front) else {
            return command.run(self, tx);
        };
        if command == Command::CloseFile {
            if let Some(it) = self.windows.open.iter().find(|it| it.which == here) {
                it.handle.close();
            }
            return;
        }
        if Beside::here(tx).is_none() {
            // It came from the menu bar, and the main window does it.
            if command.is_seen(self) {
                tx.focus_window(MAIN);
            }
            command.run(self, tx);
        } else if command.is_seen(self) {
            self.leaves_to_main(tx, move |app, tx| command.run(app, tx));
        } else {
            self.tell(None, move |app, tx| command.run(app, tx));
        }
    }
}

/// The keys of the windows beside the main one, once nothing in them has taken them.
fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    if Beside::here(tx) == Some(Beside::Build) {
        match key.key {
            Key::Enter => app.build_game(),
            Key::Escape => tx.close_window(),
            _ if Command::of(key, app, tx) == Some(Command::CloseFile) => tx.close_window(),
            _ => return false,
        }
        return true;
    }
    if Beside::here(tx) == Some(Beside::Settings) && key.key == Key::Escape {
        tx.close_window();
        return true;
    }
    let Some(command) = Command::of(key, app, tx) else { return false };
    app.command(command, tx);
    true
}
