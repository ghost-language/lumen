//! How what is made here is kept: when it is saved, when it was changed elsewhere, and what is put
//! aside so that nothing is lost when the app ends by itself.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use rune::Tx;
use studio_core::map::{Map, MapDocument, TilesFile};
use studio_core::pack::{self, Pack};
use studio_core::sprite::{ENDING, Sprite, SpriteFile, png};
use studio_core::{File, Kind, write_file};

use crate::app::App;
use crate::art::Editor;
use crate::files::{self, Content};
use crate::tabs::Shown;
use crate::tiles::TilesEditor;

/// How long something is only in the window before it is put aside.
const SOON: Duration = Duration::from_secs(4);
/// How long nothing is done to something before it is saved by itself.
const REST: Duration = Duration::from_secs(1);

/// Something that is worked on: a sprite, a map or what is known of a sheet's tiles.
pub trait Work {
    /// Whether something was done since it was saved.
    fn is_changed(&self) -> bool;
    /// Counts up with each change.
    fn revision(&self) -> u64;
    /// Whether the pointer is in the middle of something.
    fn is_busy(&self) -> bool;
    /// Its whole file, as it is now.
    fn bytes(&self) -> Result<Vec<u8>, String>;
    /// What is said over it, and what is known of the changes that aren't saved.
    fn upkeep(&self) -> &Upkeep;
    fn upkeep_mut(&mut self) -> &mut Upkeep;
}

/// What the app keeps of something that is worked on.
#[derive(Debug, Default)]
pub struct Upkeep {
    pub bar: Option<Bar>,
    pub aside: Aside,
    /// What it was when it was last looked at, and when it is saved if it stays like that.
    rests: Option<(u64, Instant)>,
}

/// What is said over it, with what can be done about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bar {
    /// It has changes from last time that were never saved.
    Found,
    /// It was changed here and in another app.
    Clash,
    /// Its file is gone.
    Gone,
    /// It is written by a sprite with layers, whose path this is.
    MadeBy(String),
    /// The image that a tileset was made from is another one now. This is what that is called.
    Source(String),
}

/// What is known of the changes that aren't saved.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aside {
    /// What was put aside.
    revision: u64,
    /// When there is something to put aside.
    due: Option<Instant>,
    is_there: bool,
}

impl Content {
    /// It as something that is worked on, if it is.
    pub fn work(&self) -> Option<&dyn Work> {
        match self {
            Content::Sprite(it) => Some(&**it),
            Content::Map(it) => Some(&**it),
            Content::Tiles(it) => Some(&**it),
            Content::Text(it) => Some(&**it),
            Content::Song(it) => Some(&**it),
            Content::Particles(it) => Some(&**it),
            Content::PixelFont(it) => Some(&**it),
            _ => None,
        }
    }

    pub fn work_mut(&mut self) -> Option<&mut dyn Work> {
        match self {
            Content::Sprite(it) => Some(&mut **it),
            Content::Map(it) => Some(&mut **it),
            Content::Tiles(it) => Some(&mut **it),
            Content::Text(it) => Some(&mut **it),
            Content::Song(it) => Some(&mut **it),
            Content::Particles(it) => Some(&mut **it),
            Content::PixelFont(it) => Some(&mut **it),
            _ => None,
        }
    }
}

/// A name in a folder that nothing has yet: `hero.sprite`, or `hero-2.sprite`.
fn free_name(folder: &Path, stem: &str) -> String {
    let name = |at: u32| match at {
        1 => format!("{stem}.{ENDING}"),
        _ => format!("{stem}-{at}.{ENDING}"),
    };
    (1..).map(name).find(|it| !folder.join(it).exists()).unwrap_or_default()
}

/// The picture that a sprite writes for the game, if the name is one in its own folder.
fn export_of(file: &SpriteFile) -> Option<&str> {
    let name = file.exports.as_deref()?;
    let is_ours = !name.contains(['/', '\\', ':']) && !name.starts_with('.');
    (is_ours && name.to_ascii_lowercase().ends_with(".png")).then_some(name)
}

/// Why nothing can have a name, wherever it is.
pub fn why_no_name(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Enter a name.".to_owned());
    }
    let is_odd =
        name.starts_with('.') || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']);
    is_odd.then(|| "A name can't start with a dot or contain / \\ : * ? \" < > |".to_owned())
}

/// What a file is after it was written.
pub fn file_at(folder: &Path, path: &str) -> File {
    if pack::outer(&folder.join(path)).is_some() {
        // What is inside of another file has no time of its own, only its bytes.
        let bytes = pack::read(&folder.join(path)).ok();
        let sum = bytes.as_ref().map(|it| {
            let mut hasher = DefaultHasher::new();
            it.hash(&mut hasher);
            hasher.finish() as u32
        });
        return File {
            path: path.to_owned(),
            kind: Kind::of(path),
            size: bytes.map_or(0, |it| it.len() as u64),
            changed: sum.map(|it| UNIX_EPOCH + Duration::from_nanos(it.into())),
        };
    }
    let about = fs::metadata(folder.join(path)).ok();
    File {
        path: path.to_owned(),
        kind: Kind::of(path),
        size: about.as_ref().map_or(0, fs::Metadata::len),
        changed: about.and_then(|it| it.modified().ok()),
    }
}

/// Writes a sprite. Answers the path it has now, which is another one if it was a picture and
/// has become more than that.
fn write(folder: &Path, path: &str, editor: &mut Editor) -> Result<String, String> {
    let (inside, name) = path.rsplit_once('/').map_or(("", path), |(inside, name)| (inside, name));
    let beside = folder.join(inside);
    let put = |name: &str, bytes: Vec<u8>| {
        write_file(&beside.join(name), &bytes).map_err(|why| format!("can't write `{name}`: {why}"))
    };
    if editor.is_picture && editor.sprite().is_plain() {
        let sprite = editor.sprite();
        put(name, png(&sprite.flatten(0, sprite.area()))?)?;
        return Ok(path.to_owned());
    }
    let mut now = name.to_owned();
    if editor.is_picture {
        now = free_name(&beside, name.rsplit_once('.').map_or(name, |(stem, _)| stem));
        editor.file.exports = Some(name.to_owned());
    }
    let file = editor.file();
    put(&now, file.write()?)?;
    editor.is_picture = false;
    if let Some(name) = export_of(&file) {
        put(name, png(&file.sprite.sheet())?)?;
    }
    Ok(if inside.is_empty() { now } else { format!("{inside}/{now}") })
}

impl App {
    /// What is worked on now, whatever it is.
    pub fn work(&self) -> Option<&dyn Work> {
        self.opened()?.content.work()
    }

    /// Whether what is seen has changes that aren't saved.
    pub fn is_changed(&self) -> bool {
        self.work().is_some_and(Work::is_changed)
    }

    /// Saves what is seen.
    pub fn save_shown(&mut self) {
        let path = self.shown_path().to_owned();
        self.save(&path);
    }

    /// Saves everything that is open and has changes.
    pub fn save_all(&mut self) {
        let changed = self.tabs.every().filter(|it| it.is_changed());
        let changed: Vec<String> = changed.map(|it| it.path().to_owned()).collect();
        for path in changed {
            self.save(&path);
        }
    }

    /// Saves something that is open. Answers whether it is saved now.
    pub fn save(&mut self, path: &str) -> bool {
        self.save_with(path, true)
    }

    /// Saves everything that was left alone for a moment, if that is wanted.
    pub fn save_alone(&mut self, tx: &mut Tx) {
        if !self.settings.is_saving {
            return;
        }
        let now = Instant::now();
        let mut ready = Vec::new();
        for shown in self.tabs.every_mut().filter(|it| it.is_changed()) {
            // One that would be saved as another file waits until somebody asks for that.
            let is_picture = match &shown.opened.content {
                Content::Sprite(it) => it.is_picture && !it.sprite().is_plain(),
                _ => false,
            };
            let path = shown.path().to_owned();
            let Some(work) = shown.opened.content.work_mut() else { continue };
            let revision = work.revision();
            let is_busy = work.is_busy();
            let upkeep = work.upkeep_mut();
            if is_picture || upkeep.bar.is_some() {
                continue;
            }
            let rests = upkeep.rests.filter(|it| it.0 == revision && !is_busy);
            let (_, due) = *upkeep.rests.insert(rests.unwrap_or((revision, now + REST)));
            if due <= now {
                // One that can't be saved is tried again once it has changed.
                upkeep.rests = Some((revision, now + Duration::from_secs(3600)));
                ready.push(path);
            } else {
                tx.wake_after(due - now);
            }
        }
        for path in ready {
            self.save_with(&path, false);
        }
    }

    /// Saves something. `tidies` says whether it is formatted before, which somebody who is still
    /// writing it doesn't want.
    fn save_with(&mut self, path: &str, tidies: bool) -> bool {
        self.end_cell(path);
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return false };
        let art = &self.art;
        let Some(shown) = self.tabs.find_mut(path) else { return false };
        let place = folder.join(path);
        let put = |text: String| {
            let written = write_file(&place, text.as_bytes());
            written.map_err(|why| format!("can't write `{path}`: {why}"))
        };
        let put_bytes = |bytes: Vec<u8>| {
            let written = pack::write(&place, &bytes);
            written.map_err(|why| format!("can't write `{path}`: {why}"))
        };
        // The picture of an older tileset, which is in the file from now on.
        let mut taken_in = None;
        let written = match &mut shown.opened.content {
            Content::Sprite(editor) => {
                editor.document.settle();
                write(&folder, path, editor).inspect(|_| {
                    editor.document.set_saved();
                    editor.refresh(art);
                })
            }
            Content::Map(editor) => {
                editor.document.settle();
                let written = editor.bytes().and_then(put_bytes);
                written.map(|()| editor.document.set_saved(true)).map(|()| path.to_owned())
            }
            Content::Tiles(editor) => {
                editor.document.settle();
                if let Some(it) = &mut editor.drawing {
                    it.document.settle();
                }
                editor.bytes().and_then(put_bytes).map(|()| {
                    editor.document.set_saved(true);
                    if let Some(it) = &mut editor.drawing {
                        it.document.set_saved();
                        it.refresh(art);
                        if !std::mem::replace(&mut editor.is_whole, true) {
                            taken_in = Some(editor.document.set().picture.clone());
                        }
                    }
                    path.to_owned()
                })
            }
            Content::Text(editor) => {
                let settings = &self.settings.code;
                if tidies && settings.is_formatted {
                    // One with a mistake in it is saved as it is.
                    _ = editor.format();
                }
                if tidies {
                    editor.tidy(settings.trims, settings.ends_lines);
                }
                put(editor.whole()).map(|()| editor.set_saved()).map(|()| path.to_owned())
            }
            Content::Song(editor) => editor
                .bytes()
                .and_then(|it| String::from_utf8(it).map_err(|why| why.to_string()))
                .and_then(put)
                .map(|()| editor.document.set_saved())
                .map(|()| path.to_owned()),
            Content::PixelFont(editor) => {
                editor.let_go();
                let written = put(lumen::pixel_font::file::write(editor.font()));
                written.map(|()| editor.document.set_saved()).map(|()| path.to_owned())
            }
            Content::Particles(editor) => {
                editor.settle();
                taken_in = editor.take_in();
                let written = editor.bytes().and_then(put_bytes);
                written.map(|()| editor.document.set_saved()).map(|()| path.to_owned())
            }
            _ => return false,
        };
        match written {
            Ok(now) => {
                let upkeep = shown.opened.content.work_mut().map(Work::upkeep_mut);
                let gone = upkeep.map(std::mem::take).unwrap_or_default().aside;
                shown.opened.file = file_at(&folder, &now);
                self.art.note = None;
                self.art.said = (now != path).then(|| {
                    let name = shown.opened.file.name();
                    format!(
                        "Saved as {name}, because a PNG can't store layers or frames. The PNG is \
                         updated too."
                    )
                });
                if let Some(name) = taken_in {
                    let name = name.rsplit_once('/').map_or(&*name, |it| it.1);
                    self.art.said = Some(format!(
                        "The image is in this file now. You can delete {name} if nothing else \
                         uses it."
                    ));
                }
                if gone.is_there {
                    self.forget_aside(path);
                }
                self.tell_outer(&folder, path);
                self.catch_up();
                true
            }
            Err(why) => {
                self.art.note = Some(format!("can't save: {why}"));
                false
            }
        }
    }

    /// Has the map know its tileset as that was saved, if it is one that is inside of a map.
    fn tell_outer(&mut self, folder: &Path, path: &str) {
        let Some((outer, name)) = pack::outer(&folder.join(path)) else { return };
        let is_it = |it: &str| folder.join(it) == outer;
        let Some(bytes) = pack::read(&folder.join(path)).ok() else { return };
        for shown in self.tabs.every_mut().filter(|it| is_it(it.path())) {
            if let Content::Map(editor) = &mut shown.opened.content {
                editor.put_inside(&name, bytes.clone());
                // Nobody else has changed it.
                shown.opened.file = file_at(folder, &shown.opened.file.path);
            }
        }
    }

    // What was changed elsewhere.

    /// Reads what is seen again, and lets go of what was done to it.
    pub fn use_theirs(&mut self) {
        let path = self.shown_path().to_owned();
        self.forget_aside(&path);
        let Some(project) = &self.project else { return };
        let file = file_at(&project.folder, &path);
        let opened = files::open(project, &file);
        if let Some(shown) = self.tabs.shown_mut() {
            shown.take(opened);
        }
        self.turn_to_shown();
    }

    /// Goes on with it as it is here.
    pub fn keep_mine(&mut self) {
        let work = self.tabs.shown_mut().and_then(|it| it.opened.content.work_mut());
        if let Some(work) = work {
            work.upkeep_mut().bar = None;
        }
    }

    /// Opens the sprite that writes the picture that is seen.
    pub fn open_maker(&mut self) {
        let Some(Bar::MadeBy(path)) = self.work().and_then(|it| it.upkeep().bar.clone()) else {
            return;
        };
        let files = self.project.iter().flat_map(|it| &it.files);
        if let Some(file) = files.into_iter().find(|it| it.path == path).cloned() {
            self.open_file(&file);
        }
    }

    // Closing.

    /// Closes files, once it is said what is to become of those with changes.
    pub fn close_files(&mut self, paths: Vec<String>) {
        if self.unsaved(&paths).is_empty() {
            self.close_now(&paths);
        } else {
            self.closing = Some(paths);
        }
    }

    /// Those of the files that have changes.
    pub fn unsaved(&self, paths: &[String]) -> Vec<&File> {
        let all = self.tabs.every();
        all.filter(|it| it.is_changed() && paths.iter().any(|path| path == it.path()))
            .map(|it| &it.opened.file)
            .collect()
    }

    /// Says what becomes of the changes in the files that are to be closed: they are saved, let
    /// go of, or everything stays as it is.
    pub fn answer_closing(&mut self, saves: Option<bool>) {
        let (Some(paths), Some(saves)) = (self.closing.take(), saves) else { return };
        let unsaved: Vec<String> =
            self.unsaved(&paths).into_iter().map(|it| it.path.clone()).collect();
        let mut left = paths;
        for path in unsaved.iter().filter(|_| saves) {
            if !self.save(path) {
                // One that can't be saved stays, and it is said why.
                left.retain(|it| it != path);
                self.go_to_tab(path);
            }
        }
        self.close_now(&left);
        if !saves {
            // After they are closed, as whatever is left behind is put aside.
            unsaved.iter().for_each(|it| self.forget_aside(it));
        }
    }

    // What is put aside.

    /// A short sum of the whole path of a file, which is the same in every version of the app.
    pub fn sum_of(&self, path: &str) -> Option<String> {
        let whole = self.project.as_ref()?.folder.join(path);
        let sum = whole.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, it| {
            (sum ^ u64::from(it)).wrapping_mul(0x0100_0000_01b3)
        });
        Some(format!("{sum:016x}"))
    }

    /// Where a file's changes are put until they are saved.
    fn aside_of(&self, path: &str) -> Option<PathBuf> {
        let folder = self.settings_file.as_ref()?.parent()?.join("unsaved");
        let whole = self.project.as_ref()?.folder.join(path);
        let sum = self.sum_of(path)?;
        let name = whole.file_stem()?.to_string_lossy().into_owned();
        // A picture has layers as soon as somebody has drawn some.
        let ending = match Kind::of(path) {
            Kind::Picture => ENDING,
            _ => path.rsplit_once('.').map_or("text", |it| it.1),
        };
        Some(folder.join(format!("{name}-{sum}.{ending}")))
    }

    pub fn forget_aside(&self, path: &str) {
        if let Some(aside) = self.aside_of(path) {
            // Mostly there is none.
            _ = fs::remove_file(aside);
        }
    }

    /// Puts the changes of what is seen aside, some time after they were made.
    pub fn look_after(&mut self, tx: &mut Tx) {
        let path = self.shown_path().to_owned();
        let work = self.tabs.shown_mut().and_then(|it| it.opened.content.work_mut());
        let Some(work) = work else { return };
        if !work.is_changed() {
            // It is again as it was saved.
            if std::mem::take(&mut work.upkeep_mut().aside).is_there {
                self.forget_aside(&path);
            }
            return;
        }
        if work.upkeep().aside.revision == work.revision() {
            return;
        }
        let now = Instant::now();
        let due = *work.upkeep_mut().aside.due.get_or_insert(now + SOON);
        if now < due || work.is_busy() {
            return tx
                .wake_after(due.saturating_duration_since(now).max(Duration::from_millis(200)));
        }
        self.put_aside(&path);
    }

    /// Puts aside whatever isn't saved, in all the files that are open.
    pub fn put_all_aside(&mut self) {
        let changed = self.tabs.every().filter(|it| it.is_changed());
        let changed: Vec<String> = changed.map(|it| it.path().to_owned()).collect();
        changed.iter().for_each(|it| self.put_aside(it));
    }

    fn put_aside(&mut self, path: &str) {
        let Some(place) = self.aside_of(path) else { return };
        let shown = self.tabs.find_mut(path);
        let Some(work) = shown.and_then(|it| it.opened.content.work_mut()) else { return };
        let written = work.bytes().and_then(|bytes| {
            let made = place.parent().map_or(Ok(()), fs::create_dir_all);
            made.and_then(|()| write_file(&place, &bytes)).map_err(|why| why.to_string())
        });
        let revision = work.revision();
        work.upkeep_mut().aside = Aside { revision, due: None, is_there: written.is_ok() };
    }

    /// Opens a file, with what was done to it and never saved.
    pub fn read_file(&self, file: &File) -> Option<Shown> {
        let project = self.project.as_ref()?;
        let place = project.place(file);
        // A tileset of a map that is open can be another one there than on the disk.
        let mut opened = match self.inside_open(&file.path) {
            Some(bytes) => {
                let content = files::tiles(&bytes, &place).unwrap_or_else(Content::Nothing);
                files::Opened { file: file.clone(), content }
            }
            None => files::open(project, file),
        };
        if let Content::Text(editor) = &mut opened.content {
            editor.indent_like(&self.settings.code);
        }
        let aside = self.aside_of(&file.path);
        let kept = aside.as_ref().filter(|_| opened.content.work().is_some());
        let kept = kept.and_then(|it| fs::read(it).ok());
        let is_older = || {
            let when = fs::metadata(aside.as_ref()?).ok()?.modified().ok()?;
            Some(when < file.changed?)
        };
        if kept.is_some_and(|it| go_on_with(&mut opened.content, &it))
            && let Some(work) = opened.content.work_mut()
        {
            let revision = work.revision();
            let bar = if is_older() == Some(true) { Bar::Clash } else { Bar::Found };
            let aside = Aside { revision, due: None, is_there: true };
            *work.upkeep_mut() = Upkeep { bar: Some(bar), aside, rests: None };
        } else if let Content::Sprite(editor) = &mut opened.content
            && editor.is_picture
        {
            editor.upkeep.bar = made_by(&project.folder, &file.path).map(Bar::MadeBy);
        }
        self.look_at_source(&mut opened);
        Some(Shown::new(opened))
    }

    /// What is inside of a map that is open, by its whole path.
    pub fn inside_open(&self, path: &str) -> Option<Vec<u8>> {
        self.tabs.every().find_map(|it| {
            let Content::Map(editor) = &it.opened.content else { return None };
            let name = path.strip_prefix(it.path())?.strip_prefix('/')?;
            pack::get(&editor.inside, name).map(<[u8]>::to_vec)
        })
    }

    // New ones.

    /// The folder that a new sprite goes to: beside the picture that is seen, or where the others
    /// are.
    pub fn sprites_folder(&self) -> String {
        if let Some(folder) = &self.explorer.new_in {
            return folder.clone();
        }
        if let Some(home) = self.home_for("sprites") {
            return home;
        }
        let shown = self.opened().map(|it| &it.file).filter(|it| it.kind == Kind::Picture);
        shown.map_or_else(|| self.resources_folder(), |it| it.folder().to_owned())
    }

    /// Where a game has its pictures, and not one of the folders in there, or a folder that has
    /// the name of one for them.
    pub fn resources_folder(&self) -> String {
        let files = self.project.iter().flat_map(|it| &it.files);
        let pictures = files.filter(|it| it.kind == Kind::Picture);
        if let Some(first) = pictures.min_by_key(|it| it.path.matches('/').count()) {
            return first.folder().to_owned();
        }
        let folders = self.project.iter().flat_map(|it| &it.folders).collect::<Vec<_>>();
        let names = ["resources", "assets", "sprites", "images"];
        let named = names.into_iter().find(|name| folders.iter().any(|it| it == name));
        named.unwrap_or_default().to_owned()
    }

    /// Why a sprite can't have the name that is typed.
    pub fn why_no_sprite(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let project = self.project.as_ref()?;
        if let Some(why) = why_no_name(name) {
            return Some(why);
        }
        let folder = project.folder.join(self.sprites_folder());
        let is_there = |ending: &str| folder.join(format!("{name}.{ending}")).exists();
        if is_there(ENDING) {
            return Some(format!("`{name}` already exists."));
        }
        None
    }

    pub fn make_sprite(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_sprite();
        let Some(project) = self.project.as_ref().filter(|_| self.no_game.is_none()) else {
            return;
        };
        let (name, inside) = (self.typed.text.trim().to_owned(), self.sprites_folder());
        let [wide, tall] = self.art.new_size;
        let mut sprite = Sprite::new(wide, tall);
        sprite.palette = studio_core::sprite::palette::preset(0);
        let file = SpriteFile::new(sprite);
        let path = if inside.is_empty() {
            format!("{name}.{ENDING}")
        } else {
            format!("{inside}/{name}.{ENDING}")
        };
        let mut editor = Editor::of_file(file);
        match write(&project.folder, &path, &mut editor) {
            Ok(path) => {
                let file = file_at(&project.folder, &path);
                self.show_over(None, tx);
                self.catch_up();
                self.open_file(&file);
                self.tabs.keep(&path);
                self.note_made(&[path], "New Sprite");
            }
            Err(why) => self.no_game = Some(why),
        }
    }

    /// Whether the sprite that is seen writes a PNG beside it, for the game.
    pub fn turn_export(&mut self) {
        let name = self.opened().map(|it| it.file.name().to_owned()).unwrap_or_default();
        let stem = name.rsplit_once('.').map_or(&*name, |(stem, _)| stem);
        let png = format!("{stem}.png");
        self.change_sprite(|editor, _| {
            editor.file.exports = editor.file.exports.is_none().then_some(png);
            editor.document.set_unsaved();
        });
    }
}

/// Puts what was put aside in the place of what was read. Says whether that can be read.
fn go_on_with(content: &mut Content, kept: &[u8]) -> bool {
    let text = || std::str::from_utf8(kept).ok();
    match content {
        Content::Sprite(editor) => {
            let Ok(file) = SpriteFile::read(kept) else { return false };
            // It still is that file.
            let is_picture = editor.is_picture;
            **editor = Editor::of_file(file);
            editor.is_picture = is_picture;
            editor.document.set_unsaved();
        }
        Content::Map(editor) => {
            let Ok(Pack { text, inside }) = Pack::read(kept) else { return false };
            let Ok(map) = Map::read(&text) else { return false };
            editor.document = MapDocument::new(map);
            editor.inside = inside;
            editor.document.set_saved(false);
            editor.read_sheets();
        }
        Content::Tiles(editor) => {
            let folder = editor.folder.clone();
            let Ok(file) = TilesFile::read(kept, &folder) else { return false };
            **editor = TilesEditor::new(file, folder);
            editor.document.set_saved(false);
        }
        Content::Song(editor) => {
            let Ok(song) = lumen::synth::file::read(kept) else { return false };
            editor.go_on_with(song);
        }
        Content::PixelFont(editor) => {
            let Ok(font) = lumen::pixel_font::file::read(kept) else { return false };
            editor.document.take(font);
        }
        Content::Particles(editor) => {
            let Ok(Pack { text, inside }) = Pack::read(kept) else {
                return false;
            };
            let Ok(settings) = lumen::particles::file::read(text.as_bytes()) else { return false };
            editor.inside = inside;
            editor.go_on_with(settings);
        }
        Content::Text(editor) => {
            let Some(text) = text() else { return false };
            editor.set_whole(text);
        }
        _ => return false,
    }
    true
}

/// The sprite beside a picture that writes it.
pub fn made_by(folder: &Path, picture: &str) -> Option<String> {
    let path = format!("{}.{ENDING}", picture.rsplit_once('.')?.0);
    let name = picture.rsplit_once('/').map_or(picture, |it| it.1);
    let sprite = SpriteFile::read(&fs::read(folder.join(&path)).ok()?).ok()?;
    (sprite.exports.as_deref() == Some(name)).then_some(path)
}
