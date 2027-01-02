//! The page of a new tab, which says what could be opened or made and has a field to find it with.

use rune::{TextEdit, Tx};
use studio_core::docs::Docs;
use studio_core::library::is_pack;
use studio_core::{File, Kind};

use crate::app::App;
use crate::chatting::CHANGES;
use crate::docs;
use crate::files::{Content, Opened};
use crate::library;
use crate::playing;
use crate::tabs::Shown;

/// What stands for a path in its tab. No file is called that, as files have no space at the end.
pub const PLACE: &str = "new tab ";
/// The field that something is found with.
pub const FIND: &str = "find-in-new-tab";
/// How many files are listed before somebody types.
const LATELY: usize = 6;

/// What is typed there.
#[derive(Default)]
pub struct NewTab {
    pub typed: TextEdit,
    /// The one that Enter opens, among those that were found.
    pub chosen: usize,
}

/// Whether a path is that of a page of the app, and no file of a game.
pub fn is_own(path: &str) -> bool {
    [PLACE, playing::PLACE, CHANGES].contains(&path) || docs::is_doc(path) || is_pack(path)
}

/// What the tab of such a page has for a file.
pub fn own_file(docs: &Docs, path: &str) -> Option<File> {
    let file = || File { path: path.to_owned(), kind: Kind::Other, size: 0, changed: None };
    if [PLACE, playing::PLACE, CHANGES].contains(&path) {
        Some(file())
    } else {
        library::file(path).or_else(|| docs::file(docs, path))
    }
}

/// Opens such a page.
pub fn open_own(docs: &Docs, path: &str) -> Option<Shown> {
    let content = match path {
        PLACE => Content::New,
        playing::PLACE => Content::Game,
        CHANGES => Content::Changes,
        _ if is_pack(path) => return library::open(path),
        _ => return docs::open(docs, path),
    };
    let mut shown = Shown::new(Opened { file: own_file(docs, path)?, content });
    shown.is_kept = true;
    Some(shown)
}

impl App {
    /// Shows a new tab. There is only one on each page, as nothing is in it.
    pub fn open_new_tab(&mut self, tx: &mut Tx) {
        if let Some(shown) = open_own(&self.docs, PLACE) {
            self.show_tab(shown);
        }
        self.begin_new_tab(tx);
    }

    /// Has its field be typed in.
    pub fn begin_new_tab(&mut self, tx: &mut Tx) {
        self.new_tab = NewTab::default();
        tx.focus_when_shown_in(self.tabs.scope(), FIND, false);
    }

    /// The files that were changed last, the newest first, without those that have a tab.
    pub fn lately(&self) -> Vec<&File> {
        let is_open = |file: &File| self.tabs.every().any(|it| it.path() == file.path);
        let files = self.project.iter().flat_map(|it| &it.files);
        let mut files: Vec<&File> = files.filter(|it| !is_open(it)).collect();
        files.sort_by_key(|it| std::cmp::Reverse(it.changed));
        files.truncate(LATELY);
        files
    }
}
