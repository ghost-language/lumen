//! Pages beside each other, each with tabs of its own: a program and what is written about it,
//! two programs, or a program and a map.

use rune::{KeyEvent, Tx};
use studio_core::Edge;

use crate::app::App;
use crate::commands::Command;
use crate::files::Content;
use crate::new_tab;
use crate::tabs::To;
use crate::view::code::CODE_FIELD;

/// The least that a page is wide or tall, in points.
pub const LEAST: f32 = 180.0;

/// Has something act on the page that it is drawn on, also while another one has the keys. A
/// press gives a page the keys first, and a wheel or a pointer that only passes by doesn't.
pub fn on_page<E, T>(
    app: &App,
    act: impl Fn(&mut App, E, &mut Tx) -> T + 'static,
) -> impl Fn(&mut App, E, &mut Tx) -> T + 'static {
    let pane = app.tabs.here();
    move |app, event, tx| app.within(pane, |app| act(app, event, tx))
}

impl App {
    /// Does something as if a page had the keys.
    pub fn within<T>(&mut self, pane: u32, act: impl FnOnce(&mut App) -> T) -> T {
        let before = self.tabs.mean(Some(pane));
        let answer = act(self);
        self.tabs.mean(before);
        answer
    }

    /// Does something on each page, and answers whether that is true of one of them.
    pub fn on_any(&mut self, mut act: impl FnMut(&mut App) -> bool) -> bool {
        let all = self.tabs.pages().all();
        all.into_iter().fold(false, |is_one, pane| self.within(pane, &mut act) | is_one)
    }

    /// A page was pressed, so it has the keys from now on.
    pub fn press_page(&mut self, pane: u32, tx: &mut Tx) {
        if self.tabs.turn_to(pane) {
            self.turn_to_shown();
            self.follow_page(tx);
        }
    }

    /// Goes to the next page that is beside this one, or to the one before.
    pub fn next_page(&mut self, is_forward: bool) {
        if self.tabs.turn_to(self.tabs.next_page(is_forward)) {
            self.turn_to_shown();
        }
    }

    /// The keys that go to another page. A text would go along a line with them.
    pub fn next_page_on_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let command = Command::of(key, self, tx);
        let command = command.filter(|it| matches!(it, Command::NextPage | Command::LastPage));
        let does = command.filter(|it| it.can(self));
        does.is_some_and(|it| {
            it.run(self, tx);
            true
        })
    }

    /// Once another page has the keys, whoever types writes there.
    pub fn follow_page(&mut self, tx: &mut Tx) {
        if !self.tabs.take_turned() || self.over.is_some() {
            return;
        }
        if self.text().is_some() {
            self.write_here(tx);
        } else if self.opened().is_some_and(|it| !matches!(it.content, Content::New)) {
            tx.blur();
        }
    }

    /// Has the text of the page be written in.
    pub fn write_here(&self, tx: &mut Tx) {
        let page = self.tabs.scope();
        self.in_main(tx, move |tx| tx.focus_in(page, CODE_FIELD, false));
    }

    /// The same, as soon as it is there.
    pub fn write_when_shown(&self, tx: &mut Tx) {
        let page = self.tabs.scope();
        self.in_main(tx, move |tx| tx.focus_when_shown_in(page, CODE_FIELD, false));
    }

    /// Makes a page beside this one, with a new tab that says what could be on it.
    pub fn split(&mut self, edge: Edge, tx: &mut Tx) {
        if let Some(shown) = new_tab::open_own(&self.docs, new_tab::PLACE) {
            let to = To::Own { pane: self.tabs.here(), edge };
            self.change_tabs(|tabs| tabs.open_at(shown, to));
            self.begin_new_tab(tx);
        }
    }

    /// Puts a file at a place, whether it is open or not.
    pub fn put_at(&mut self, path: &str, to: To) {
        if !self.tabs.every().any(|it| it.path() == path) {
            let files = self.project.iter().flat_map(|it| &it.files);
            let file = files.into_iter().find(|it| it.path == path).cloned();
            if let Some(shown) = file.and_then(|it| self.read_file(&it)) {
                self.change_tabs(|tabs| tabs.open_at(shown, to));
            }
        } else if self.tabs.moves(path, to) {
            self.change_tabs(|tabs| tabs.put(path, to));
        }
    }

    /// Whether a file can be put there, and would be somewhere else then.
    pub fn can_put(&self, path: &str, to: To) -> bool {
        self.tabs.moves(path, to)
    }

    /// Puts every tab on one page again.
    pub fn join_pages(&mut self) {
        self.change_tabs(crate::tabs::Tabs::join);
    }

    /// Nothing plays on a page that isn't seen.
    pub fn hold_hidden(&mut self) {
        self.tabs.hidden_mut().for_each(|shown| match &mut shown.opened.content {
            Content::Sound(sound) => sound.hold(),
            Content::Song(editor) => editor.hold(),
            Content::Particles(editor) => editor.settle(),
            _ => {}
        });
    }
}
