//! What is chosen in the list of files, with the pointer or with the keys. It works as in VS Code:
//! Shift and ⌘ choose several. The arrows show each file that they come to in the tab that makes way
//! for the next one, as a press does.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::{Chord, ClipboardContent, Key, KeyEvent, Tx};
use studio_core::resources::{OTHER, Part};
use studio_core::{Moves, Panel, Row, folders_of};

use crate::app::App;
use crate::explorer::{FileAct, Place, Spot};
use crate::tabs::Shown;

/// The part of the list that has the rows in it.
pub const ROWS: &str = "files";

/// How far Page Up and Page Down go.
const PAGE: usize = 10;

/// Arrows that are held come to the next file in about this time, in seconds. One that takes longer
/// to open would hold them up.
const SLOW: f64 = 0.025;
/// After one of those the next is opened once the arrows have been still for so long.
const REST: f64 = 0.12;

/// What is chosen in the list of files.
#[derive(Default)]
pub struct Choice {
    /// All of them, in the order in which they were chosen.
    pub all: Vec<Spot>,
    /// Where a range begins that is chosen with Shift.
    from: Option<Spot>,
    /// The one that the arrows go on from.
    pub at: Option<Spot>,
    /// Whether the list has the keys.
    pub has_keys: bool,
    /// Whether a key came to the one that the arrows go on from, and not a click.
    pub is_by_keys: bool,
    /// Whether what is opened leaves them there.
    pub keeps_keys: bool,
    /// The file that was seen when it was last looked, so that another one is chosen by itself.
    seen: Option<String>,
    /// Whether the arrows came to the file that is seen. They go on through the list then, also where
    /// a sound that was pressed would hear them.
    is_passed: bool,
    /// The file that the arrows have come to and that isn't open yet, and since when.
    comes: Option<(String, f64)>,
    /// How long the last of them took to open.
    pub took: f64,
    /// What is to be moved when it is pasted.
    pub cut: Vec<Spot>,
}

/// How something is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Instead of what was.
    Alone,
    /// Besides what was, or no longer.
    Too,
    /// With everything between it and where the range begins.
    Through,
}

impl Choice {
    pub fn has(&self, spot: &Spot) -> bool {
        self.all.contains(spot)
    }

    /// Whether it is the one the arrows go on from, and that has to be seen: several are chosen, or
    /// it isn't. Whoever clicks knows where that was.
    pub fn is_marked(&self, spot: &Spot) -> bool {
        self.has_keys
            && self.is_by_keys
            && self.at.as_ref() == Some(spot)
            && (self.all.len() > 1 || !self.has(spot))
    }

    fn choose(&mut self, spot: &Spot, how: How, listed: &[Spot]) {
        self.at = Some(spot.clone());
        if how == How::Through {
            let place = |it: &Spot| listed.iter().position(|other| other == it);
            let from = self.from.as_ref().and_then(place);
            if let Some((from, to)) = from.zip(place(spot)) {
                self.all = listed[from.min(to)..=from.max(to)].to_vec();
                return;
            }
        }
        self.from = Some(spot.clone());
        if how != How::Too {
            self.all = vec![spot.clone()];
        } else if let Some(at) = self.all.iter().position(|it| it == spot) {
            self.all.remove(at);
        } else {
            self.all.push(spot.clone());
        }
    }

    fn every(&mut self) -> impl Iterator<Item = &mut Spot> {
        self.all.iter_mut().chain(&mut self.from).chain(&mut self.at).chain(&mut self.cut)
    }

    /// Something has another path now.
    pub fn moved(&mut self, it: &Moves) {
        for spot in self.every() {
            if let Some(now) = it.of(&spot.path) {
                spot.path = now;
            }
            if let Place::Under(of) = &mut spot.place
                && let Some(now) = it.of(of)
            {
                *of = now;
            }
        }
        if let Some(now) = self.seen.as_deref().and_then(|path| it.of(path)) {
            self.seen = Some(now);
        }
    }

    /// Forgets what isn't there any more.
    pub fn keep(&mut self, is_there: impl Fn(&Spot) -> bool) {
        self.all.retain(&is_there);
        self.cut.retain(&is_there);
        self.from.take_if(|it| !is_there(it));
        self.at.take_if(|it| !is_there(it));
    }
}

impl App {
    /// Everything that is in the list now, from its top to its bottom.
    pub fn listed(&self) -> Vec<Spot> {
        let Some(project) = &self.project else { return Vec::new() };
        if let Some(parts) = self.parts() {
            return parts.iter().map(Spot::of).collect();
        }
        let spot = |row: &Row| match row {
            Row::Folder { path, .. } => Spot::folder(path),
            Row::File { file, .. } => Spot::file(&file.path),
        };
        project.tree(&self.folders).iter().map(spot).collect()
    }

    pub fn choose_file(&mut self, spot: &Spot, how: How) {
        let listed = if how == How::Through { self.listed() } else { Vec::new() };
        self.explorer.choice.choose(spot, how, &listed);
    }

    /// Everything that is meant with something in the list: all that is chosen, if it is too.
    pub fn meant_with(&self, spot: &Spot) -> Vec<Spot> {
        if self.explorer.choice.has(spot) { self.all_chosen() } else { vec![spot.clone()] }
    }

    /// What is chosen, in the order of the list. What is in a folder that is chosen comes with that.
    pub fn all_chosen(&self) -> Vec<Spot> {
        let choice = &self.explorer.choice;
        let is_folder = |path: &str| choice.all.iter().any(|it| it.is_folder && it.path == path);
        let is_alone = |it: &Spot| choice.has(it) && !folders_of(&it.path).any(is_folder);
        let mut all: Vec<Spot> = Vec::new();
        for it in self.listed().into_iter().filter(is_alone) {
            // Something can be seen below each that uses it.
            if all.iter().all(|other| other.path != it.path) {
                all.push(it);
            }
        }
        all
    }

    /// The files that a command from a menu is about: those that are chosen while the list has the
    /// keys, and otherwise the one that is seen.
    pub fn meant_files(&self) -> Vec<Spot> {
        let chosen = if self.explorer.choice.has_keys { self.all_chosen() } else { Vec::new() };
        if chosen.is_empty() { self.seen_file().into_iter().collect() } else { chosen }
    }

    /// Gives the list the keys, with the one that they go on from.
    pub fn go_to_files(&mut self, tx: &mut Tx) {
        if !self.is_in_sight(Panel::Files) {
            self.show_or_hide(Panel::Files);
        }
        if self.explorer.choice.at.is_none()
            && let Some(first) = self.listed().first()
        {
            self.choose_file(first, How::Alone);
        }
        if let Some(at) = &self.explorer.choice.at {
            let key = at.key();
            let home = self.home(Panel::Files);
            if let Some(home) = home {
                tx.focus_window(home.key());
            }
            self.in_window(home, tx, |tx| {
                tx.scroll_into_view_in("list", key.clone());
                tx.focus_when_shown_in(ROWS, key, false);
            });
        }
    }

    /// Shows a file that was pressed in the list, or goes there with Space, and stays in the list.
    pub fn look_at(&mut self, path: &str) {
        self.explorer.choice.keeps_keys = true;
        self.explorer.choice.is_passed = false;
        let files = self.project.iter().flat_map(|it| &it.files);
        if let Some(file) = files.into_iter().find(|it| it.path == path).cloned() {
            self.open_file(&file);
        }
    }

    /// Shows the file that the arrows have come to.
    pub fn come_to(&mut self, spot: &Spot, tx: &mut Tx) {
        let choice = &mut self.explorer.choice;
        choice.comes = (!spot.is_folder).then(|| (spot.path.clone(), tx.clock()));
        self.follow_arrows(tx);
    }

    /// Opens what the arrows have come to, unless that would hold them up. Answers whether it did.
    pub fn follow_arrows(&mut self, tx: &mut Tx) -> bool {
        let choice = &mut self.explorer.choice;
        let Some((path, since)) = choice.comes.take() else { return false };
        if choice.at.as_ref().is_none_or(|it| it.path != path) {
            return false;
        }
        let rest = since + REST - tx.clock();
        if choice.took > SLOW && rest > 0.0 {
            choice.comes = Some((path, since));
            tx.wake_after(Duration::from_secs_f64(rest));
            return false;
        }
        let begun = Instant::now();
        let was_new = self.tabs.shown().is_some_and(Shown::is_new);
        self.look_at(&path);
        // A press opens a file in the page of a new tab to stay. These only go past.
        if was_new && self.tabs.shown().is_some_and(|it| it.path() == path && !it.is_changed()) {
            self.tabs.pass(&path);
        }
        let choice = &mut self.explorer.choice;
        choice.is_passed = true;
        choice.took = begun.elapsed().as_secs_f64();
        true
    }

    /// Opens files from the list to work on them.
    pub fn open_chosen(&mut self, spots: &[Spot], tx: &mut Tx) {
        self.explorer.choice.keeps_keys = false;
        let mut has_opened = false;
        for spot in spots.iter().filter(|it| !it.is_folder) {
            self.open_and_keep(&spot.path);
            has_opened = true;
        }
        if !has_opened {
            return;
        }
        if self.text().is_some() { self.write_when_shown(tx) } else { tx.blur() }
    }

    /// Whether something that isn't a folder has more below it, which can be seen or not.
    fn opens_out(&self, spot: &Spot) -> bool {
        let is_it = |it: &Part| match it {
            Part::Resource { file, is_open, .. } => file.path == spot.path && is_open.is_some(),
            _ => false,
        };
        spot.place == Place::Own && self.parts().is_some_and(|all| all.iter().any(is_it))
    }

    /// Goes to another one, so many further down.
    fn go_through_files(&mut self, by: isize, extends: bool, tx: &mut Tx) {
        let listed = self.listed();
        let place = |it: &Spot| listed.iter().position(|other| other == it);
        let last = listed.len().saturating_sub(1);
        let to = match self.explorer.choice.at.as_ref().and_then(place) {
            Some(at) => at.saturating_add_signed(by).min(last),
            None => 0,
        };
        if let Some(spot) = listed.get(to) {
            self.go_to_row(&spot.clone(), extends, tx);
        }
    }

    fn go_to_row(&mut self, spot: &Spot, extends: bool, tx: &mut Tx) {
        self.choose_file(spot, if extends { How::Through } else { How::Alone });
        if !extends {
            self.come_to(spot, tx);
        }
        tx.scroll_into_view_in("list", spot.key());
        tx.focus_when_shown_in(ROWS, spot.key(), false);
    }

    /// Left closes a folder, or goes to the one that something is in. Right opens one, or goes to
    /// the first thing in it.
    fn go_in_or_out(&mut self, spot: &Spot, is_in: bool, tx: &mut Tx) {
        let is_pack = self.project.as_ref().is_some_and(|it| it.is_pack(&spot.path));
        let can_turn = !is_pack && (spot.is_folder || self.opens_out(spot));
        if can_turn && self.turn_folder(&spot.path, is_in) {
            return;
        }
        if is_in {
            let listed = self.listed();
            let next = listed.iter().position(|it| it == spot).and_then(|at| listed.get(at + 1));
            let inside = next.filter(|it| can_turn && it.parent() == spot.path);
            if let Some(inside) = inside {
                self.go_to_row(inside, false, tx);
            }
        } else if !spot.parent().is_empty() {
            let listed = self.listed();
            let above = listed.iter().find(|it| it.path == spot.parent());
            if let Some(above) = above {
                self.go_to_row(above, false, tx);
            }
        }
    }

    /// The keys of a row in the list.
    pub fn on_files_key(&mut self, spot: &Spot, key: &KeyEvent, tx: &mut Tx) -> bool {
        self.explorer.choice.is_by_keys = true;
        if self.step_files_on(key, tx) {
            return true;
        }
        let is_mac = cfg!(target_os = "macos");
        let (shift, held) = (key.mods.shift, key.mods.primary());
        // What was pressed to see it goes on hearing its own keys: Space plays the sound.
        let is_seen = self.seen_file().as_ref() == Some(spot) && self.text().is_none();
        let hears = is_seen && !self.explorer.choice.is_passed;
        let is = |keys: &str| Chord::parse(keys).is_ok_and(|it| it.matches_tx(key, tx));
        let reveal = if is_mac { "mod+alt+r" } else { "alt+shift+r" };
        let act = match &key.key {
            _ if is("ctrl+enter") => FileAct::Beside,
            _ if is(reveal) => FileAct::Reveal,
            _ if is("alt+shift+f") => {
                let folder = Spot::folder(spot.inside());
                FileAct::FindIn.run(self, &[folder], tx);
                return true;
            }
            Key::Down if held && is_mac => {
                self.open_row(spot, tx);
                return true;
            }
            Key::Up if !held => return self.step_in_files(-1, shift, tx),
            Key::Down if !held => return self.step_in_files(1, shift, tx),
            Key::PageUp => return self.step_in_files(-(PAGE as isize), shift, tx),
            Key::PageDown => return self.step_in_files(PAGE as isize, shift, tx),
            Key::Home => return self.step_in_files(isize::MIN, shift, tx),
            Key::End => return self.step_in_files(isize::MAX, shift, tx),
            Key::Left | Key::Right if hears && self.sound().is_some() => {
                return self.on_key(key, tx);
            }
            Key::Left | Key::Right if !held && !key.mods.alt => {
                self.go_in_or_out(spot, key.key == Key::Right, tx);
                return true;
            }
            // As in the Finder, and in VS Code on a Mac.
            Key::Enter if is_mac => FileAct::Rename,
            Key::Enter => {
                self.open_row(spot, tx);
                return true;
            }
            Key::Text(it) if it == " " => {
                if is_seen {
                    self.explorer.choice.is_passed = false;
                    return self.on_key(key, tx);
                }
                if spot.is_folder {
                    self.toggle_folder(&spot.path)
                } else {
                    self.look_at(&spot.path)
                }
                return true;
            }
            Key::Text(_) => {
                // A letter that takes a tool goes on to the page with every key after it. Any other
                // goes to the name that begins with it.
                let is_heard = hears && self.on_key(key, tx);
                if is_heard {
                    tx.blur();
                }
                return is_heard;
            }
            Key::Escape if !self.explorer.choice.cut.is_empty() => {
                self.explorer.choice.cut.clear();
                return true;
            }
            Key::Escape if self.explorer.choice.all.len() > 1 => {
                self.choose_file(spot, How::Alone);
                return true;
            }
            Key::Command('a') => {
                self.explorer.choice.all = self.listed();
                return true;
            }
            Key::Command('x') => FileAct::Cut,
            Key::Command('c') if key.mods.alt => {
                if shift {
                    FileAct::CopyPath
                } else {
                    FileAct::CopyWholePath
                }
            }
            Key::Command('c') => FileAct::Copy,
            Key::Command('v') => {
                self.paste_files(spot, tx);
                return true;
            }
            Key::Function(2) => FileAct::Rename,
            Key::Delete if !is_mac => FileAct::Trash,
            Key::Backspace if held => FileAct::Trash,
            _ => return false,
        };
        act.run(self, &self.meant_with(spot), tx);
        true
    }

    fn step_in_files(&mut self, by: isize, extends: bool, tx: &mut Tx) -> bool {
        self.go_through_files(by, extends, tx);
        true
    }

    fn open_row(&mut self, spot: &Spot, tx: &mut Tx) {
        match self.meant_with(spot) {
            _ if spot.is_folder => self.toggle_folder(&spot.path),
            all => self.open_chosen(&all, tx),
        }
    }

    /// Chooses the file that is seen, once it is another one that wasn't opened from the list.
    pub fn choose_seen(&mut self, path: &str) {
        let choice = &mut self.explorer.choice;
        let is_new = choice.seen.as_deref() != Some(path);
        choice.seen = Some(path.to_owned());
        if is_new && !choice.keeps_keys {
            self.choose_file(&self.row_of(path), How::Alone);
        }
    }

    // Copying.

    /// Puts files on the clipboard, for here or for anywhere else.
    pub fn copy_files(&mut self, spots: &[Spot], is_cut: bool, tx: &mut Tx) {
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let spots = &*self.with_parts(spots, is_cut);
        let names: Vec<&str> = spots.iter().map(|it| &*it.path).collect();
        let files = spots.iter().map(|it| folder.join(&it.path));
        tx.copy_rich(ClipboardContent::new(names.join("\n")).with_files(files));
        self.explorer.choice.cut = if is_cut { spots.to_vec() } else { Vec::new() };
    }

    /// Puts what is on the clipboard into a folder, or beside a file: files that were copied here or
    /// anywhere else.
    pub fn paste_files(&mut self, spot: &Spot, tx: &mut Tx) {
        let spot = spot.clone();
        tx.read_clipboard(move |app: &mut App, content, _: &mut Tx| {
            app.take_pasted(content.files(), &spot);
        });
    }

    pub fn take_pasted(&mut self, files: &[PathBuf], spot: &Spot) {
        let Some(root) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        // A folder that was just copied and is still chosen gets its copy beside itself.
        let is_own = spot.is_folder && files.contains(&root.join(&spot.path));
        let folder = if is_own { spot.parent() } else { spot.inside() };
        let folder = if folder == OTHER { "" } else { folder };
        let cut = std::mem::take(&mut self.explorer.choice.cut);
        let is_cut = !cut.is_empty()
            && files.len() == cut.len()
            && cut.iter().all(|it| files.contains(&root.join(&it.path)));
        if is_cut {
            self.put_all_into(&cut, folder);
        } else if !files.is_empty() {
            self.take_in(files, folder);
        }
    }

    /// Chooses what has just come into the list, by its paths.
    pub fn choose_all(&mut self, paths: &[String]) {
        let Some(root) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let mut all: Vec<Spot> = Vec::new();
        for path in paths {
            let spot = Spot::at(&root, path);
            let spot = if spot.is_folder { spot } else { self.row_of(path) };
            if !all.contains(&spot) {
                all.push(spot);
            }
        }
        if let Some(last) = all.last().cloned() {
            self.choose_file(&last, How::Alone);
            self.explorer.choice.all = all;
        }
    }
}
