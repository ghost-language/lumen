//! The library: packs are taken in, looked through, and what is chosen from one becomes a resource.
//! What a pack has is read in a thread, and its pictures one after the other. So nothing waits for it,
//! however large it is.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use rune::{FileDialogOptions, Key, KeyEvent, Pixels, TextEdit, Tx};
use studio_core::library::{
    self, As, How, Item, LIBRARY, Pack, Take, frame_of, free_name, rows_of, tidy,
};
use studio_core::sprite::{self, Area, Image};
use studio_core::{File, Kind};

use crate::app::{App, Over};
use crate::files::{Content, Opened, decode};
use crate::saving::file_at;
use crate::sound::Sound;
use crate::tabs::Shown;

/// The field that something in a pack is found with.
pub const FIND: &str = "find-in-pack";
/// The list of what is in a pack, and what it is scrolled in.
pub const ITEMS: &str = "pack-items";
pub const SCROLL: &str = "pack-scroll";
/// A picture is drawn this large at most, so that hundreds of them are still small.
const MOST_THUMB: i32 = 128;
/// Larger files than this have no picture in the list.
const MOST_PICTURE: u64 = 20_000_000;
/// How many frames are seen moving before something is added.
const MOST_FRAMES: usize = 64;
/// How many pictures are told of at once.
const BATCH: usize = 24;
/// How long each frame is seen, in seconds, as in a new sprite.
const STEP: f64 = 0.1;

/// What a file of a pack looks like.
pub struct Thumb {
    /// Its first frame, without the empty room around what is drawn.
    pub pixels: Pixels,
    pub size: [i32; 2],
    /// How large all of it is, and one frame.
    pub whole: [i32; 2],
    pub frame: [i32; 2],
    pub how: How,
    /// How many frames it has.
    pub count: usize,
}

enum Told {
    Pack(Result<Pack, String>),
    Thumbs(Vec<(usize, Thumb)>),
}

/// A pack that was opened, and how it was left.
pub struct Looked {
    /// It, or why it can't be read. Nothing while it is being read.
    pub pack: Option<Result<Pack, String>>,
    pub thumbs: BTreeMap<usize, Thumb>,
    reading: Option<Receiver<Told>>,
    /// What is typed to find something.
    pub typed: TextEdit,
    /// What is chosen, by the places in the pack, and the last one of them.
    pub chosen: BTreeSet<usize>,
    pub last: usize,
    pub is_license_open: bool,
    /// How many are beside each other, as they were drawn.
    pub columns: std::cell::Cell<usize>,
}

impl Looked {
    /// As it is while a thread reads, which never gets done.
    pub fn sample_reading(&mut self) {
        let (told, reading) = channel();
        std::mem::forget(told);
        (self.pack, self.reading) = (None, Some(reading));
    }
}

/// What asks how something goes into the game.
pub struct Taking {
    /// The folder of the pack.
    pub folder: String,
    pub items: Vec<usize>,
    /// What the pictures become.
    pub way: As,
    /// How large a frame is, or a tile.
    pub size: [i32; 2],
    pub how: How,
    /// The picture, if there is only one and it is one.
    pub image: Option<Image>,
    /// Its frames in rows, as they would be now.
    pub rows: Vec<Vec<Pixels>>,
    /// The row that is seen moving.
    pub row: usize,
}

/// A row of the list of what is in a pack.
pub enum Row {
    /// A folder, and how much is in it.
    Folder(String, usize),
    /// Some of what is in it, by the places in the pack.
    Items(Vec<usize>),
}

impl Row {
    pub fn key(&self) -> String {
        match self {
            Row::Folder(name, _) => format!("folder {name}"),
            Row::Items(those) => format!("items from {}", those.first().copied().unwrap_or(0)),
        }
    }
}

/// A sound that is heard, or will be once it was read.
struct Hearing {
    folder: String,
    at: usize,
    sound: Sound,
    waits: bool,
}

#[derive(Default)]
pub struct Library {
    /// What is being unpacked, by its name.
    pub adding: Option<(String, Receiver<Result<String, String>>)>,
    pub packs: BTreeMap<String, Looked>,
    pub taking: Option<Taking>,
    /// The sound that was heard last.
    hearing: Option<Hearing>,
    /// The folder of a pack that is only there for a picture of the window.
    pub sample: Option<String>,
}

impl Library {
    /// Why the last sound can't be heard.
    pub fn trouble(&self) -> Option<&str> {
        let sound = &self.hearing.as_ref()?.sound;
        sound.heard()?.err().or(sound.trouble.as_deref())
    }
}

/// What a tab with a pack has for a file.
pub fn file(folder: &str) -> Option<File> {
    library::is_pack(folder).then(|| File {
        path: folder.to_owned(),
        kind: Kind::Other,
        size: 0,
        changed: None,
    })
}

/// Opens the page of a pack.
pub fn open(folder: &str) -> Option<Shown> {
    let mut shown = Shown::new(Opened {
        file: file(folder)?,
        content: Content::Pack(library::name_of(folder)),
    });
    shown.is_kept = true;
    Some(shown)
}

/// Reads a pack, and then what each of its pictures looks like.
fn read(game: &Path, folder: &str, tell: &Sender<Told>, wake: &dyn Fn()) {
    let pack = library::open(game, folder);
    let items = pack.as_ref().map(|it| it.items.clone()).unwrap_or_default();
    // It fails once nobody looks at the pack any more.
    if tell.send(Told::Pack(pack)).is_err() {
        return;
    }
    wake();
    let mut done = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let has_picture = item.kind == Kind::Picture && item.size <= MOST_PICTURE;
        if has_picture && let Some(it) = thumb(game, folder, item) {
            done.push((at, it));
        }
        if done.len() == BATCH || at + 1 == items.len() && !done.is_empty() {
            if tell.send(Told::Thumbs(std::mem::take(&mut done))).is_err() {
                return;
            }
            wake();
        }
    }
}

fn thumb(game: &Path, folder: &str, item: &Item) -> Option<Thumb> {
    thumb_of(item.stem(), &picture(&game.join(folder).join(&item.path)).ok()?)
}

fn thumb_of(name: &str, image: &Image) -> Option<Thumb> {
    let whole = [image.width(), image.height()];
    let (frame, how) = frame_of(name, image);
    let count = if how == How::Whole { 1 } else { rows_of(image, frame).iter().sum() };
    let first = image.part(Area::new(0, 0, frame[0], frame[1]));
    let first = if first.is_clear() { image.clone() } else { first };
    let drawn = first.part(first.bounds());
    let most = drawn.width().max(drawn.height());
    let drawn = if most > MOST_THUMB {
        let small = |side: i32| (side * MOST_THUMB / most).max(1);
        drawn.scaled(small(drawn.width()), small(drawn.height()))
    } else {
        drawn
    };
    let size = [drawn.width(), drawn.height()];
    Some(Thumb { pixels: pixels(&drawn), size, whole, frame, how, count })
}

/// Any picture that a pack has. Of a sprite it is the sheet of its frames.
fn picture(place: &Path) -> Result<Image, String> {
    let bytes = fs::read(place).map_err(|why| why.to_string())?;
    if studio_core::zip::is_zip(&bytes) {
        let sprite = sprite::SpriteFile::read(&bytes)?.sprite;
        return Ok(sprite.flatten(0, sprite.area()));
    }
    image_of(&bytes)
}

fn image_of(bytes: &[u8]) -> Result<Image, String> {
    let it = decode(bytes)?;
    Ok(Image::from_bytes(it.width, it.height, &it.pixels))
}

fn pixels(image: &Image) -> Pixels {
    Pixels::from_rgba(image.width().max(0) as u32, image.height().max(0) as u32, image.bytes())
}

impl Looked {
    fn new(reading: Option<Receiver<Told>>) -> Looked {
        Looked {
            pack: None,
            thumbs: BTreeMap::new(),
            reading,
            typed: TextEdit::new(""),
            chosen: BTreeSet::new(),
            last: 0,
            is_license_open: false,
            columns: std::cell::Cell::new(1),
        }
    }

    /// The pack, once it was read.
    pub fn read(&self) -> Option<&Pack> {
        self.pack.as_ref()?.as_ref().ok()
    }

    /// Whether its pictures are still being read.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The files that are listed: all, or those that have every word that is typed in their path.
    pub fn listed(&self) -> Vec<usize> {
        let typed = self.typed.text.to_lowercase();
        let words: Vec<&str> = typed.split_whitespace().collect();
        let items = self.read().map_or(&[][..], |it| &it.items);
        let has = |it: &Item| {
            let path = it.path.to_lowercase();
            words.iter().all(|word| path.contains(word))
        };
        let mut listed: Vec<usize> = (0..items.len()).filter(|at| has(&items[*at])).collect();
        // What is in a folder is together, without what is in those in it.
        listed.sort_by_key(|at| items[*at].folder());
        listed
    }

    /// The same in rows of so many, with the name of each folder over what is in it.
    pub fn rows(&self, columns: usize) -> Vec<Row> {
        let items = self.read().map_or(&[][..], |it| &it.items);
        let listed = self.listed();
        let mut rows = Vec::new();
        for those in listed.chunk_by(|one, other| items[*one].folder() == items[*other].folder()) {
            rows.push(Row::Folder(items[those[0]].folder().to_owned(), those.len()));
            rows.extend(those.chunks(columns.max(1)).map(|it| Row::Items(it.to_vec())));
        }
        rows
    }

    /// Those that are chosen and that the game can use.
    pub fn usable(&self) -> Vec<usize> {
        let Some(pack) = self.read() else { return Vec::new() };
        let can = |at: &usize| pack.items.get(*at).is_some_and(|it| !it.ways().is_empty());
        self.chosen.iter().copied().filter(can).collect()
    }

    /// Chooses one, or another one as well, or all up to it.
    pub fn choose(&mut self, at: usize, is_too: bool, is_through: bool) {
        if is_through {
            let listed = self.listed();
            let place = |it: usize| listed.iter().position(|at| *at == it);
            if let (Some(from), Some(to)) = (place(self.last), place(at)) {
                self.chosen = listed[from.min(to)..=from.max(to)].iter().copied().collect();
                return;
            }
        }
        if !is_too {
            self.chosen.clear();
        }
        if !self.chosen.remove(&at) {
            self.chosen.insert(at);
        }
        self.last = at;
    }
}

impl Taking {
    /// Cuts the picture into what it would be, to be seen.
    fn cut(&mut self) {
        self.rows.clear();
        let Some(image) = self.image.as_ref().filter(|_| self.is_cut_right()) else { return };
        let [wide, tall] = self.size;
        let counts = rows_of(image, self.size);
        let of_row = |(y, count): (usize, usize)| {
            let frame = |x: usize| {
                let area = Area::new(x as i32 * wide, y as i32 * tall, wide, tall);
                pixels(&image.part(area))
            };
            (0..count.min(MOST_FRAMES)).map(frame).collect()
        };
        let rows = counts.into_iter().enumerate().filter(|it| it.1 > 0).take(MOST_FRAMES);
        self.rows = rows.map(of_row).collect();
        self.row = self.row.min(self.rows.len().saturating_sub(1));
    }

    /// Whether a frame fits into the picture.
    fn is_cut_right(&self) -> bool {
        let fits = |it: &Image| {
            let whole = [it.width(), it.height()];
            (0..2).all(|side| (1..=whole[side]).contains(&self.size[side]))
        };
        self.image.as_ref().is_none_or(fits)
    }

    /// The frame that is to be seen after so many seconds.
    pub fn frame(&self, time: f64) -> Option<&Pixels> {
        let row = self.rows.get(self.row)?;
        row.get((time / STEP) as usize % row.len().max(1))
    }
}

impl App {
    /// The pack that is seen, and its folder.
    pub fn pack(&self) -> Option<(&str, &Looked)> {
        let opened = self.opened().filter(|it| matches!(it.content, Content::Pack(_)))?;
        self.library.packs.get_key_value(&opened.file.path).map(|it| (&**it.0, it.1))
    }

    pub fn pack_mut(&mut self) -> Option<&mut Looked> {
        let folder = self.pack()?.0.to_owned();
        self.library.packs.get_mut(&folder)
    }

    /// Whether a path is the folder of a pack that is there.
    pub fn has_pack(&self, path: &str) -> bool {
        let project = self.project.as_ref().filter(|it| it.is_pack(path));
        project.is_some_and(|it| it.folders.iter().any(|folder| folder == path))
    }

    /// Asks for a pack to take in.
    pub fn ask_for_pack(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a Pack, Such as a ZIP File".to_owned(),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, _| match answer {
            Ok(Some(path)) => app.add_pack(&path),
            Ok(None) => {}
            Err(why) => app.problem = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Puts a pack into the library, in a thread.
    pub fn add_pack(&mut self, source: &Path) {
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        if self.library.adding.is_some() {
            self.problem = Some("another pack is being added".to_owned());
            return;
        }
        let (tell, adding) = channel();
        let name = source.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.library.adding = Some((name, adding));
        self.folders.insert(LIBRARY.to_owned());
        let (source, waker) = (source.to_owned(), self.waker());
        thread::spawn(move || {
            _ = tell.send(library::take_in(&game, &source));
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Whether files from elsewhere are a pack, which goes to the library.
    pub fn is_for_library(&self, path: &Path, folder: &str) -> bool {
        let is_zip = path.extension().is_some_and(|it| it.eq_ignore_ascii_case("zip"));
        let is_there = folder == LIBRARY || folder.starts_with(&format!("{LIBRARY}/"));
        path.is_file() && is_zip || path.is_dir() && is_there
    }

    /// Takes packs out of what comes from elsewhere. Answers the rest.
    pub fn without_packs(&mut self, paths: &[PathBuf], folder: &str) -> Vec<PathBuf> {
        let (packs, rest): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.iter().cloned().partition(|it| self.is_for_library(it, folder));
        packs.iter().for_each(|it| self.add_pack(it));
        rest
    }

    /// Shows a pack, and reads it if that wasn't done yet.
    pub fn open_pack(&mut self, folder: &str) {
        let is_open = self.opened().is_some_and(|it| it.file.path == folder);
        if let Some(shown) = open(folder).filter(|_| !is_open) {
            self.show_tab(shown);
        }
        self.look_through(folder);
    }

    /// Reads what a pack has.
    fn look_through(&mut self, folder: &str) {
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let is_read = self
            .library
            .packs
            .get(folder)
            .is_some_and(|it| it.reading.is_some() || it.pack.is_some());
        if is_read {
            return;
        }
        let (tell, reading) = channel();
        self.library.packs.insert(folder.to_owned(), Looked::new(Some(reading)));
        let (folder, waker) = (folder.to_owned(), self.waker());
        thread::spawn(move || {
            read(&game, &folder, &tell, &|| {
                if let Some(waker) = &waker {
                    waker();
                }
            });
        });
    }

    /// Takes what the threads found. Answers whether that is something new.
    pub fn follow_library(&mut self, tx: &mut Tx) -> bool {
        // A tab that is there again from the last time has nothing to show yet.
        let seen = self.tabs.seen().filter(|it| matches!(it.opened.content, Content::Pack(_)));
        let seen: Vec<String> = seen.map(|it| it.path().to_owned()).collect();
        seen.iter().for_each(|it| self.look_through(it));
        // Nothing is heard of a page that nobody sees.
        let is_seen = |it: &Hearing| seen.contains(&it.folder);
        self.library.hearing = self.library.hearing.take().filter(is_seen);
        let mut is_new = false;
        for looked in self.library.packs.values_mut() {
            while let Some(reading) = &looked.reading {
                match reading.try_recv() {
                    Ok(Told::Pack(pack)) => looked.pack = Some(pack),
                    Ok(Told::Thumbs(all)) => looked.thumbs.extend(all),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => looked.reading = None,
                }
                is_new = true;
            }
        }
        let added = self.library.adding.as_ref().and_then(|(name, it)| match it.try_recv() {
            Ok(done) => Some(done),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(format!("can't add `{name}`"))),
        });
        if let Some(done) = added {
            self.library.adding = None;
            is_new = true;
            match done {
                Ok(folder) => {
                    self.catch_up();
                    self.note_made(std::slice::from_ref(&folder), "Add Pack");
                    self.open_pack(&folder);
                }
                Err(why) => self.problem = Some(why),
            }
        }
        if let Some(it) = self.library.hearing.as_mut().filter(|it| it.sound.heard().is_some()) {
            if it.waits {
                it.waits = false;
                it.sound.play_or_pause();
            }
            is_new |= it.sound.is_playing();
        }
        if self.library.hearing.as_ref().is_some_and(|it| it.waits || it.sound.is_playing()) {
            tx.wake_after(Duration::from_millis(100));
        }
        let is_moving = self.over == Some(Over::Taking)
            && self.library.taking.as_ref().is_some_and(|it| {
                it.way != As::Tileset && it.rows.get(it.row).is_some_and(|it| it.len() > 1)
            });
        if is_moving {
            tx.wake_after(Duration::from_secs_f64(STEP / 2.0));
        }
        is_new || is_moving
    }

    /// Forgets the packs of the last game.
    pub fn forget_library(&mut self) {
        self.library = Library::default();
    }

    /// Asks how what is chosen goes into the game.
    pub fn begin_taking(&mut self, tx: &mut Tx) {
        let Some((taking, name)) = self.first_taking() else { return };
        self.show_over(Some(Over::Taking), tx);
        self.take_so(taking, name);
    }

    fn take_so(&mut self, mut taking: Taking, name: String) {
        taking.cut();
        if taking.items.len() == 1 {
            self.typed = TextEdit::new(name);
            self.typed.set_selection(0, self.typed.text.len());
        }
        self.library.taking = Some(taking);
    }

    /// How what is chosen would mostly go into the game, and what it would be called.
    fn first_taking(&self) -> Option<(Taking, String)> {
        let (folder, looked) = self.pack()?;
        let items = looked.usable();
        let at = *items.first()?;
        let item = looked.read()?.items.get(at)?;
        let (size, how) =
            looked.thumbs.get(&at).map_or(([16, 16], How::Whole), |it| (it.frame, it.how));
        let way = item.ways()[0];
        let place = self.project.as_ref().map(|it| it.folder.join(folder).join(&item.path));
        let place = place.filter(|_| items.len() == 1 && item.is_picture());
        let image = place.and_then(|it| picture(&it).ok());
        let name = self.name_for(&tidy(item.stem()), way);
        let folder = folder.to_owned();
        Some((Taking { folder, items, way, size, how, image, rows: Vec::new(), row: 0 }, name))
    }

    /// A name that nothing in the game has yet.
    fn name_for(&self, name: &str, way: As) -> String {
        let files = self.project.as_ref().map_or(&[][..], |it| &it.files);
        free_name(name, way, files.iter().map(|it| &*it.path))
    }

    /// Changes what something becomes. A tile is mostly smaller than the frame that was found.
    pub fn take_as(&mut self, way: As) {
        let of_item = self.library.taking.as_ref().and_then(|it| {
            let pack = self.library.packs.get(&it.folder)?;
            let at = it.items.first()?;
            pack.thumbs.get(at).map(|it| (it.frame, it.how))
        });
        let Some(taking) = &mut self.library.taking else { return };
        let was_tiles = taking.way == As::Tileset;
        taking.way = way;
        if way == As::Tileset {
            (taking.size, taking.how) = ([16, 16], How::Guess);
        } else if was_tiles && let Some(of_item) = of_item {
            (taking.size, taking.how) = of_item;
        }
        taking.cut();
        self.check_taking();
    }

    /// Changes how large a frame is.
    pub fn cut_by(&mut self, side: usize, value: i32) {
        if let Some(taking) = &mut self.library.taking {
            taking.size[side] = value;
            taking.how = How::Typed;
            taking.cut();
        }
        self.check_taking();
    }

    /// Looks whether it can be added so.
    pub fn check_taking(&mut self) {
        self.no_game = self.why_not_take();
    }

    fn why_not_take(&self) -> Option<String> {
        let taking = self.library.taking.as_ref()?;
        if !taking.is_cut_right() {
            return Some("A frame has to fit into the image.".to_owned());
        }
        if taking.items.len() > 1 {
            return None;
        }
        let name = self.typed.text.trim();
        if let Some(why) = crate::saving::why_no_name(name) {
            return Some(why);
        }
        if name.contains('/') {
            return Some("A name can't contain `/`.".to_owned());
        }
        if taking.way == As::Object
            && let Some(why) = studio_core::resources::why_no_class(name)
        {
            return Some(why);
        }
        (self.name_for(name, taking.way) != name).then(|| format!("`{name}` already exists."))
    }

    /// What is to be made, each with a name of its own.
    pub fn takes(&self) -> Vec<Take> {
        let Some(taking) = &self.library.taking else { return Vec::new() };
        let Some(looked) = self.library.packs.get(&taking.folder) else { return Vec::new() };
        let Some(pack) = looked.read() else { return Vec::new() };
        let is_one = taking.items.len() == 1;
        let files = self.project.as_ref().map_or(&[][..], |it| &it.files);
        let mut all: Vec<Take> = Vec::new();
        for at in &taking.items {
            let Some(item) = pack.items.get(*at) else { continue };
            let way = if item.ways().contains(&taking.way) { taking.way } else { item.ways()[0] };
            let new = all.iter().map(|it| format!("{}/{}", it.way.folder(), it.name));
            let new: Vec<String> = new.collect();
            let there = files.iter().map(|it| &*it.path).chain(new.iter().map(|it| &**it));
            let name = if is_one {
                let typed = self.typed.text.trim();
                if way == As::Object { library::slug(typed) } else { typed.to_owned() }
            } else {
                free_name(&tidy(item.stem()), way, there)
            };
            let found = looked.thumbs.get(at).map(|it| it.frame);
            let is_own = is_one || way == As::Tileset;
            let size = if is_own { taking.size } else { found.unwrap_or(taking.size) };
            all.push(Take { path: item.path.clone(), way, name, size });
        }
        all
    }

    /// Adds it to the game, and shows it there.
    pub fn take_from_pack(&mut self, tx: &mut Tx) {
        self.check_taking();
        if self.no_game.is_some() {
            return;
        }
        let all = self.takes();
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let Some(folder) = self.library.taking.as_ref().map(|it| it.folder.clone()) else { return };
        let Some(pack) = self.library.packs.get(&folder).and_then(Looked::read) else { return };
        match library::take(&game, pack, &all, image_of) {
            Ok(made) => {
                self.show_over(None, tx);
                self.library.taking = None;
                self.catch_up();
                self.note_made(&made, "Add from Library");
                for file in &made {
                    let folders = studio_core::folders_of(file).map(str::to_owned);
                    self.folders.extend(folders);
                }
                if all.len() == 1
                    && let Some(first) = made.first()
                {
                    self.open_file(&file_at(&game, first));
                } else {
                    // The pack stays, as there may be more to add.
                    if let Some(looked) = self.library.packs.get_mut(&folder) {
                        looked.chosen.clear();
                    }
                    self.choose_all(&made);
                }
            }
            Err(why) => self.no_game = Some(why),
        }
    }

    /// Plays the sound that is chosen, or holds it.
    pub fn hear_from_pack(&mut self) -> bool {
        let Some((folder, looked)) = self.pack() else { return false };
        let (folder, at) = (folder.to_owned(), looked.last);
        let item = looked.read().and_then(|it| it.items.get(at));
        let is_sound = item.is_some_and(|it| it.ways().contains(&As::Sound));
        let Some(item) = item.filter(|_| is_sound && looked.chosen.contains(&at)) else {
            return false;
        };
        let path = item.path.clone();
        let last = self.library.hearing.as_mut();
        if let Some(it) = last.filter(|it| it.folder == folder && it.at == at) {
            it.sound.play_or_pause();
            return true;
        }
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else { return false };
        let sound = Sound::read(game.join(&folder).join(path));
        self.library.hearing = Some(Hearing { folder, at, sound, waits: true });
        true
    }

    /// Whether the sound at a place in the pack that is seen is heard.
    pub fn is_heard(&self, at: usize) -> bool {
        let folder = self.pack().map(|it| it.0);
        let hearing = self.library.hearing.as_ref();
        hearing.is_some_and(|it| {
            Some(&*it.folder) == folder && it.at == at && (it.waits || it.sound.is_playing())
        })
    }

    /// Goes from the field to the first of what was found.
    pub fn go_to_first_item(&mut self, tx: &mut Tx) {
        let Some(looked) = self.pack_mut() else { return };
        if let Some(at) = looked.listed().first() {
            looked.choose(*at, false, false);
            tx.focus_in(self.tabs.scope(), ITEMS, false);
        }
    }

    /// What something can become that all that is chosen can be, the likeliest first.
    pub fn ways_to_take(&self) -> Vec<As> {
        let Some(taking) = &self.library.taking else { return Vec::new() };
        let pack = self.library.packs.get(&taking.folder).and_then(Looked::read);
        let items = pack.map_or(&[][..], |it| &it.items);
        let mut all = taking.items.iter().filter_map(|at| items.get(*at)).map(Item::ways);
        let mut ways = all.next().unwrap_or_default().to_vec();
        all.for_each(|those| ways.retain(|it| those.contains(it)));
        // A class for each is rarely what somebody wants of a whole folder.
        ways.retain(|it| *it != As::Object || taking.items.len() == 1);
        ways
    }
}

impl App {
    /// A pack with the pictures of the game that is open, for pictures of the window.
    pub fn sample_pack(&mut self, chosen: &[usize]) {
        let folder = format!("{LIBRARY}/meadow-pack");
        let Some(project) = &mut self.project else { return };
        project.folders.push(folder.clone());
        let places: Vec<PathBuf> = (project.files.iter())
            .filter(|it| it.kind == Kind::Picture)
            .map(|it| project.folder.join(&it.path))
            .collect();
        let pictures: Vec<Image> = places.iter().filter_map(|it| picture(it).ok()).collect();
        let mut pack = Pack {
            folder: folder.clone(),
            items: Vec::new(),
            license: Some((
                "License.txt".to_owned(),
                "Meadow Pack\n\nYou can use and change these files in any game, also in one that \
                is sold. You can't sell or share the files themselves.\n\nCredit isn't required, \
                but it is welcome."
                    .to_owned(),
            )),
        };
        let mut thumbs = BTreeMap::new();
        let names = ["Bunny", "Cat", "Chick", "Cow", "Fence", "Flower Bed", "Fox", "Goat"];
        let more = ["Ground", "Hedge", "Mushrooms", "Old Well", "Pond", "Sheep", "Stones", "Tree"];
        let all =
            names.iter().map(|it| ("Animals", it)).chain(more.iter().map(|it| ("Plants", it)));
        for ((part, name), image) in all.zip(pictures.iter().cycle()) {
            thumbs.extend(thumb_of("", image).map(|it| (pack.items.len(), it)));
            let path = format!("{part}/{name}.png");
            pack.items.push(Item { path, kind: Kind::Picture, size: 900 });
        }
        for name in ["Birds.ogg", "Gate.wav", "Steps in Grass.wav"] {
            let path = format!("Sounds/{name}");
            pack.items.push(Item { path, kind: Kind::Sound, size: 9_000 });
        }
        pack.items.push(Item { path: "Sources/All.psd".into(), kind: Kind::Other, size: 9_000 });
        let mut looked = Looked::new(None);
        looked.pack = Some(Ok(pack));
        looked.thumbs = thumbs;
        looked.chosen = chosen.iter().copied().collect();
        looked.last = chosen.first().copied().unwrap_or(0);
        self.library.packs.insert(folder.clone(), looked);
        self.library.sample = Some(folder.clone());
        self.folders.insert(LIBRARY.to_owned());
        self.open_pack(&folder);
    }

    /// Asks how something of that pack goes into the game, for pictures of the window.
    pub fn sample_taking(&mut self, chosen: &[usize]) {
        self.sample_pack(chosen);
        let Some((mut taking, name)) = self.first_taking() else { return };
        // Three rows of a square that goes to the right.
        let mut image = Image::new(128, 96);
        for (x, y) in (0..3).flat_map(|y| (0..4).map(move |x| (x, y))) {
            let color = [[226, 140, 60, 255], [96, 160, 90, 255], [90, 120, 200, 255]][y as usize];
            for (right, down) in (0..14).flat_map(|it| (0..14).map(move |down| (it, down))) {
                image.set([x * 32 + 6 + x * 2 + right, y * 32 + 9 + down], color);
            }
        }
        if chosen.len() == 1 {
            (taking.image, taking.size, taking.how) = (Some(image), [32, 32], How::Guess);
        }
        self.over = Some(Over::Taking);
        self.take_so(taking, name);
    }
}

/// What a key does in the list of a pack.
pub fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(looked) = app.pack_mut() else { return false };
    let listed = looked.listed();
    let columns = looked.columns.get().max(1);
    let here = listed.iter().position(|it| *it == looked.last).unwrap_or(0);
    let has_none = looked.chosen.is_empty();
    let to = match &key.key {
        Key::Left => here.saturating_sub(1),
        Key::Right => here + 1,
        Key::Up => here.saturating_sub(columns),
        Key::Down => here + columns,
        Key::Home => 0,
        Key::End => listed.len(),
        Key::Enter => {
            app.begin_taking(tx);
            return true;
        }
        Key::Escape if !has_none => {
            looked.chosen.clear();
            return true;
        }
        Key::Text(it) if it == " " => return app.hear_from_pack(),
        Key::Command('a' | 'A') => {
            looked.chosen = listed.into_iter().collect();
            return true;
        }
        _ => return false,
    };
    let to = if has_none { here } else { to.min(listed.len().saturating_sub(1)) };
    if let Some(at) = listed.get(to) {
        looked.choose(*at, false, key.mods.shift);
        let rows = looked.rows(columns);
        let row = rows.iter().find(|it| matches!(it, Row::Items(those) if those.contains(at)));
        let row = row.map(Row::key).unwrap_or_default();
        tx.scroll_into_view_in(app.tabs.scope(), row);
    }
    true
}
