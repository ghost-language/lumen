//! Tilesets as they are drawn: how the pixel editor knows of the tiles, how one goes from drawing
//! them to saying what they are, how a new one is made, and how maps show one that isn't saved.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rune::{FileDialogOptions, Tx};
use studio_core::map::{
    Sheet, Source, TILES_ENDING, TileSet, TilesFile, checksum, path_from, path_in,
};
use studio_core::pack;
use studio_core::sprite::{Image, SpriteFile};
use studio_core::write_file;

use crate::app::App;
use crate::art::Editor;
use crate::files::{Content, Opened};
use crate::saving::{Bar, Work, file_at, why_no_name};
use crate::tabs::Shown;
use crate::tiles::MADE;

/// The tilesets that aren't saved, by where they are.
pub type Lent = BTreeMap<PathBuf, Sheet>;

/// What the pixel editor knows of the tiles in a picture.
pub struct OnSheet {
    pub set: TileSet,
    /// The tile that was drawn in last, by its column and its row.
    pub tile: [i32; 2],
    /// From when on its tiles move.
    since: Instant,
    /// Which one was seen last of those that it moves through.
    seen: u32,
}

impl OnSheet {
    /// Its number, in a picture that is so wide.
    pub fn number(&self, wide: i32) -> u32 {
        let columns = self.set.lattice().count([wide, i32::MAX / 2])[0];
        (self.tile[1] * columns + self.tile[0]).max(0) as u32
    }

    /// The tile that is to be seen for the one that is drawn in, which can be one that moves.
    pub fn shown(&self, wide: i32) -> u32 {
        self.set.shown(self.number(wide), self.since.elapsed().as_millis() as u64)
    }

    /// Whether another one is to be seen than before, and when to look again.
    pub fn go_on(&mut self, wide: i32) -> (bool, Option<Duration>) {
        let now = self.shown(wide);
        let is_new = std::mem::replace(&mut self.seen, now) != now;
        let is_moving = self.set.moving.contains_key(&self.number(wide));
        (is_new, is_moving.then_some(Duration::from_millis(40)))
    }
}

impl Editor {
    /// Takes what is known of its tiles, and the one to draw in if another is meant than before.
    pub fn take_tiles(&mut self, set: &TileSet, tile: Option<[i32; 2]>) {
        let (size, lattice) = (self.sprite().area(), set.lattice());
        self.document.set_lattice(Some(lattice));
        let count = lattice.count([size.w, size.h]);
        let before = self.sheet.take();
        let since = before.as_ref().map_or_else(Instant::now, |it| it.since);
        let tile = tile.or(before.map(|it| it.tile)).unwrap_or_default();
        let tile = [0, 1].map(|side| tile[side].clamp(0, (count[side] - 1).max(0)));
        self.sheet = Some(OnSheet { set: set.clone(), tile, since, seen: 0 });
    }
}

/// A picture to begin with, which is copied into what it is for.
#[derive(Clone, Debug)]
pub struct Taken {
    /// What its file is called.
    pub name: String,
    pub image: Image,
    /// Where it is if it is a file of the game, and what it is now.
    pub source: Option<(String, String)>,
}

impl Taken {
    /// Reads any picture. Of a sprite it is the one with all of its frames. `game` is the folder of
    /// the game: whoever takes one from there is told when it changes.
    pub fn read(place: &Path, game: Option<&Path>) -> Result<Taken, String> {
        let name = place.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let wrong = |why: String| format!("can't open `{name}`: {why}");
        let bytes = std::fs::read(place).map_err(|why| wrong(why.to_string()))?;
        let image = if studio_core::zip::is_zip(&bytes) {
            SpriteFile::read(&bytes).map_err(wrong)?.sprite.sheet()
        } else {
            let it = crate::files::decode(&bytes).map_err(wrong)?;
            Image::from_bytes(it.width, it.height, &it.pixels)
        };
        let path = game.and_then(|it| place.strip_prefix(it).ok()?.to_str());
        let source = path.map(|it| (it.replace('\\', "/"), checksum(&bytes)));
        Ok(Taken { name, image, source })
    }

    /// It as a tileset in a folder remembers where it is from.
    fn source(&self, folder: &str) -> Option<Source> {
        let (path, checksum) = self.source.clone()?;
        Some(Source { file: path_from(folder, &path), checksum })
    }

    /// A tileset with a copy of it, for a file in a folder.
    pub fn tiles(&self, tile: [i32; 2], folder: &str) -> TilesFile {
        let mut file = TilesFile::new(tile, self.image.clone());
        file.set.source = self.source(folder);
        file
    }

    /// The name of its file without the ending.
    pub fn stem(&self) -> &str {
        self.name.rsplit_once('.').map_or(&self.name, |it| it.0)
    }
}

impl App {
    /// Has the map that is seen show the tilesets as they are, though they aren't saved.
    pub fn lend_tiles(&mut self) {
        let is_map = |it: &Shown| matches!(it.opened.content, Content::Map(_));
        if !self.tabs.seen().any(is_map) {
            return;
        }
        self.lent = self.drawn();
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        let mut lent = Lent::new();
        for shown in self.tabs.every_mut().filter(|it| it.is_changed()) {
            let place = folder.join(shown.path());
            if let Content::Tiles(editor) = &mut shown.opened.content {
                editor.follow();
                lent.extend(editor.sheet().map(|it| (place, it)));
            }
        }
        self.on_any(|app| {
            if let Some(editor) = app.map_mut() {
                editor.borrow_sheets(&lent);
            }
            false
        });
    }

    /// The tilesets that aren't saved, and how far each of them is.
    fn drawn(&self) -> Vec<(String, u64)> {
        let drawn = self.tabs.every().filter(|it| it.is_changed());
        let drawn = drawn.filter_map(|it| match &it.opened.content {
            Content::Tiles(editor) => Some((it.path().to_owned(), editor.revision())),
            _ => None,
        });
        drawn.collect()
    }

    /// Has a map beside what is drawn follow it, a stroke at a time.
    pub fn lend_again(&mut self) -> bool {
        let is_busy = self.work().is_some_and(Work::is_busy);
        let is_new = self.tabs.is_split() && !is_busy && self.drawn() != self.lent;
        if is_new {
            self.lend_tiles();
        }
        is_new
    }

    /// Whether the picture of the tileset that is seen is drawn on, if one is seen.
    pub fn is_drawing_tiles(&self) -> Option<bool> {
        match &self.opened()?.content {
            Content::Tiles(editor) => Some(editor.is_drawing),
            _ => None,
        }
    }

    /// Goes from drawing the tiles to what is known of them, and to the one that was drawn in.
    pub fn set_up_tiles(&mut self) {
        let wide = self.sprite().map_or(0, |it| it.sprite().area().w);
        let tile = self.sprite().and_then(|it| it.sheet.as_ref()).map(|it| it.number(wide));
        self.art.asking = None;
        self.change_sprite(|editor, _| editor.document.settle());
        let Some(shown) = self.tabs.shown_mut() else { return };
        let Content::Tiles(editor) = &mut shown.opened.content else { return };
        editor.is_drawing = false;
        editor.follow();
        editor.chosen = tile.or(editor.chosen);
        (self.art.note, self.art.said) = (None, None);
    }

    /// Goes from what is known of the tiles to drawing them, and to the one that was seen.
    pub fn draw_tiles(&mut self) {
        let Some(shown) = self.tabs.shown_mut() else { return };
        let Content::Tiles(editor) = &mut shown.opened.content else { return };
        let columns = editor.grid()[0].max(1);
        let tile = editor.chosen.map(|it| [it as i32 % columns, it as i32 / columns]);
        editor.document.settle();
        let set = editor.document.set().clone();
        let Some(drawing) = &mut editor.drawing else { return };
        drawing.take_tiles(&set, tile);
        editor.is_drawing = true;
        (self.art.note, self.art.said) = (None, None);
        // From where it was seen, unless the tile would be too small to be drawn in.
        if let (Some(tile), Some(camera)) = (tile, &mut shown.camera) {
            let area = set.lattice().area(tile);
            let side = area.w.max(area.h).max(1) as f32;
            if camera.zoom() * side < 96.0 {
                camera.zoom_to((256.0 / side).floor().max(1.0), None);
                camera.look_at([
                    area.x as f32 + area.w as f32 / 2.0,
                    area.y as f32 + area.h as f32 / 2.0,
                ]);
            }
        }
        self.change_sprite(|_, _| {});
    }

    /// Makes the tiles that a terrain is without from quarters of the others. They are drawn into
    /// the picture.
    pub fn make_auto_tiles(&mut self) {
        self.art.note = None;
        let made = self.change_tiles(|editor, _, art| {
            let set = editor.document.set();
            let made = set.make_missing(editor.terrain, &editor.image)?;
            let columns = editor.grid()[0];
            let places: Vec<_> = made.tiles.iter().map(|it| set.place(it.0, columns)).collect();
            let drawing = editor.drawing.as_mut().ok_or("there is no image to draw them in")?;
            drawing.document.paint_in(made.height, &places, &made.tiles)?;
            drawing.refresh(art);
            editor.document.edit(MADE, |set| set.take_made(&made));
            editor.follow();
            Ok::<_, String>(())
        });
        self.fit_camera();
        if let Some(Err(why)) = made {
            self.art.note = Some(why);
        }
    }

    /// Has the camera know how large the picture of the tileset is now.
    pub fn fit_camera(&mut self) {
        let Some(shown) = self.tabs.shown_mut() else { return };
        if let (Content::Tiles(editor), Some(camera)) = (&shown.opened.content, &mut shown.camera)
            && let Ok(([wide, tall], _)) = editor.picture
        {
            camera.resize(wide as u32, tall as u32);
        }
    }

    // Pictures from elsewhere.

    /// Asks for a picture of any app.
    pub fn ask_for_image(
        &mut self,
        title: &str,
        tx: &mut Tx,
        act: impl Fn(&mut App, Taken) + 'static,
    ) {
        let options = FileDialogOptions {
            title: title.to_owned(),
            directory: self.project.as_ref().map(|it| it.folder.clone()),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, move |app: &mut App, answer, _| {
            let taken = match answer {
                Ok(Some(path)) => {
                    let game = app.project.as_ref().map(|it| it.folder.clone());
                    Taken::read(&path, game.as_deref())
                }
                Ok(None) => return,
                Err(why) => Err(format!("can't open the file dialog: {why}")),
            };
            match taken {
                Ok(it) => act(app, it),
                Err(why) if app.over.is_some() => app.no_game = Some(why),
                Err(why) => app.art.note = Some(why),
            }
        });
    }

    /// Has the tileset that is seen show another picture.
    pub fn replace_tiles(&mut self, taken: Taken) {
        let Some(shown) = self.tabs.shown_mut() else { return };
        let source = taken.source(pack::folder_of(shown.path()));
        let Content::Tiles(editor) = &mut shown.opened.content else { return };
        editor.replace_picture(taken.image, source);
        shown.is_kept = true;
        self.fit_camera();
        if self.is_drawing_tiles() == Some(true) {
            self.change_sprite(|editor, _| {
                if let Some(set) = editor.sheet.as_ref().map(|it| it.set.clone()) {
                    editor.take_tiles(&set, None);
                }
            });
        }
    }

    // The images that they were copied from.

    /// Looks whether the images that open tilesets were copied from are other ones now.
    pub fn look_at_sources(&mut self) {
        let Some(game) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        for shown in self.tabs.every_mut() {
            look_at_source(&mut shown.opened, &game);
        }
    }

    /// The same for one that is being opened.
    pub fn look_at_source(&self, opened: &mut Opened) {
        if let Some(project) = &self.project {
            look_at_source(opened, &project.folder);
        }
    }

    /// Where the image is that the tileset which is seen was copied from.
    fn source_of_shown(&self) -> Option<String> {
        let opened = self.opened()?;
        let Content::Tiles(editor) = &opened.content else { return None };
        let source = editor.document.set().source.as_ref()?;
        path_in(pack::folder_of(&opened.file.path), &source.file)
    }

    /// Copies the image again that the tileset was made from.
    pub fn update_from_source(&mut self) {
        let Some(path) = self.source_of_shown() else { return };
        match self.take_image(&path) {
            Ok(taken) => self.replace_tiles(taken),
            Err(why) => self.art.note = Some(why),
        }
        self.look_at_sources();
    }

    /// Leaves the image as it is here, until the other one changes once more.
    pub fn keep_from_source(&mut self) {
        let Some(path) = self.source_of_shown() else { return };
        let Ok(taken) = self.take_image(&path) else { return };
        let Some(shown) = self.tabs.shown_mut() else { return };
        let source = taken.source(pack::folder_of(shown.path()));
        let Content::Tiles(editor) = &mut shown.opened.content else { return };
        editor.document.edit("Keep Image", |set| set.source = source);
        shown.is_kept = true;
        self.look_at_sources();
    }

    // New ones.

    /// The pictures of the game that a tileset can be made from.
    pub fn images(&self) -> Vec<String> {
        let files = self.project.iter().flat_map(|it| &it.files);
        files.filter(|it| it.is_png()).map(|it| it.path.clone()).collect()
    }

    /// Reads a picture of the game.
    pub fn take_image(&self, path: &str) -> Result<Taken, String> {
        let project = self.project.as_ref().ok_or("no game is open")?;
        Taken::read(&project.folder.join(path), Some(&project.folder))
    }

    /// Takes the picture that the new tileset begins with, or a blank one again.
    pub fn begin_with(&mut self, taken: Option<Taken>) {
        self.no_game = None;
        if let Some(it) = taken.as_ref().filter(|_| self.typed.text.trim().is_empty()) {
            self.typed = rune::TextEdit::new(it.stem());
        }
        self.art.taken = taken;
    }

    /// The folder that a new tileset goes to.
    pub fn tiles_folder(&self) -> String {
        let home = self.home_for("tilesets").filter(|_| self.explorer.new_in.is_none());
        home.unwrap_or_else(|| self.sprites_folder())
    }

    /// Why the new tiles can't have the name that is typed.
    pub fn why_no_tiles(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let project = self.project.as_ref()?;
        if let Some(why) = why_no_name(name) {
            return Some(why);
        }
        let place = project.folder.join(self.tiles_folder());
        let is_there = place.join(format!("{name}.{TILES_ENDING}")).exists();
        is_there.then(|| format!("`{name}` already exists."))
    }

    /// The tileset that is asked for: with the picture that was chosen, or a blank one.
    pub fn first_tiles(&self, tile: [i32; 2]) -> TilesFile {
        let [_, count] = self.art.new_tiles;
        match &self.art.taken {
            Some(it) => it.tiles(tile, &self.tiles_folder()),
            None => TilesFile::new(tile, Image::new(tile[0] * count[0], tile[1] * count[1])),
        }
    }

    /// Makes a tileset, and opens it.
    pub fn make_tiles(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_tiles();
        if self.no_game.is_some() {
            return;
        }
        let tile = self.art.new_tiles[0];
        let (name, inside) = (self.typed.text.trim(), self.tiles_folder());
        let name = format!("{name}.{TILES_ENDING}");
        let path = if inside.is_empty() { name } else { format!("{inside}/{name}") };
        let is_blank = self.art.taken.is_none();
        match self.put_tiles(&path, &self.first_tiles(tile)) {
            Ok(()) => {
                self.map_art.new.tile = tile;
                self.show_over(None, tx);
                self.open_new_tiles(&path);
                if is_blank {
                    self.draw_tiles();
                }
                self.note_made(&[path], "New Tileset");
            }
            Err(why) => self.no_game = Some(why),
        }
    }

    fn put_tiles(&self, path: &str, file: &TilesFile) -> Result<(), String> {
        let project = self.project.as_ref().ok_or("no game is open")?;
        let wrong = |why: String| format!("can't write `{path}`: {why}");
        let bytes = file.bytes().map_err(wrong)?;
        write_file(&project.folder.join(path), &bytes).map_err(|why| wrong(why.to_string()))
    }

    fn open_new_tiles(&mut self, path: &str) {
        self.catch_up();
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        self.open_file(&file_at(&folder, path));
        self.tabs.keep(path);
    }

    /// Makes a tileset of the picture that is seen, and opens it. The picture stays as it is, as
    /// the game can use it itself.
    pub fn mark_picture(&mut self) {
        let Some(path) = self.opened().map(|it| it.file.path.clone()) else { return };
        let stem = path.rsplit_once('.').map_or(&*path, |it| it.0);
        let wanted = format!("{stem}.{TILES_ENDING}");
        let kept = path.clone();
        // One of Lumen 1.1 is of this picture already.
        let name = path.rsplit_once('/').map_or(&*path, |it| it.1);
        let older = self.project.as_ref().and_then(|it| {
            let place = it.folder.join(&wanted);
            let file = TilesFile::read(&std::fs::read(&place).ok()?, place.parent()?).ok()?;
            (!file.is_whole && file.set.picture == name).then_some(())
        });
        if older.is_some() {
            self.tabs.keep(&kept);
            return self.open_new_tiles(&wanted);
        }
        let made = self.sprite().map(|it| it.file()).ok_or("no image is open".to_owned());
        let made = made.and_then(|it| {
            let mut made = TilesFile::new(self.map_art.new.tile, it.sprite.sheet());
            let project = self.project.as_ref().ok_or("no game is open")?;
            let path = project.free_path(&wanted);
            // What isn't saved is not in the file, and nobody is told of the difference.
            let bytes = std::fs::read(project.folder.join(&kept)).unwrap_or_default();
            made.set.source = Some(Source { file: name.to_owned(), checksum: checksum(&bytes) });
            self.put_tiles(&path, &made).map(|()| path)
        });
        match made {
            Ok(path) => {
                self.tabs.keep(&kept);
                self.open_new_tiles(&path);
                let name = kept.rsplit_once('/').map_or(&*kept, |it| it.1);
                self.art.said = Some(format!(
                    "This tileset has its own copy of the image. You can delete {name} if nothing \
                     else uses it."
                ));
                self.note_made(&[path], "New Tileset");
            }
            Err(why) => self.problem = Some(why),
        }
    }
}

/// Says over a tileset that the image it was copied from is another one now. One that is gone was
/// only needed once.
fn look_at_source(opened: &mut Opened, game: &Path) {
    let Content::Tiles(editor) = &mut opened.content else { return };
    let source = editor.document.set().source.clone();
    let place = source
        .as_ref()
        .and_then(|it| Some(game.join(path_in(pack::folder_of(&opened.file.path), &it.file)?)));
    let is_other = source.zip(place).is_some_and(|(it, place)| editor.is_other(&it, &place));
    let name = editor.document.set().source.as_ref().map(|it| it.file.clone()).unwrap_or_default();
    let bar = &mut editor.upkeep_mut().bar;
    match bar {
        None if is_other => {
            let name = name.rsplit_once('/').map_or(&*name, |it| it.1);
            *bar = Some(Bar::Source(name.to_owned()));
        }
        Some(Bar::Source(_)) if !is_other => *bar = None,
        _ => {}
    }
}
