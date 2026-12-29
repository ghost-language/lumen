//! Pictures that are sheets of tiles: how the pixel editor knows of the tiles, how one goes from
//! drawing them to marking them, and how maps show what is drawn before it is saved.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rune::Tx;
use studio_core::map::{TILES_ENDING, TileSet, path_in};
use studio_core::sprite::{Image, png};
use studio_core::write_file;

use crate::app::App;
use crate::art::Editor;
use crate::files::Content;
use crate::saving::{Work, file_at, made_by, why_no_name};
use crate::tabs::Shown;

/// The pictures that are drawn on and not saved yet, by where they are.
pub type Lent = BTreeMap<PathBuf, Image>;

/// What the pixel editor knows of the tiles in a picture.
pub struct OnSheet {
    /// The file that says so, beside the picture.
    pub name: String,
    pub set: TileSet,
    /// The tile that was drawn in last, by its column and its row.
    pub tile: [i32; 2],
    /// From when on its tiles move.
    since: Instant,
    /// Which one was seen last of those that it moves through.
    seen: u32,
}

impl OnSheet {
    /// Finds the file beside a picture that says where its tiles are.
    pub fn beside(folder: &Path, picture: &str) -> Option<OnSheet> {
        let read = |name: String| {
            let set = TileSet::read(&fs::read_to_string(folder.join(&name)).ok()?).ok()?;
            let (tile, since) = ([0, 0], Instant::now());
            (set.picture == picture).then_some(OnSheet { name, set, tile, since, seen: 0 })
        };
        let ending = format!(".{TILES_ENDING}");
        let stem = picture.rsplit_once('.').map_or(picture, |it| it.0);
        read(format!("{stem}{ending}")).or_else(|| {
            let names = fs::read_dir(folder).ok()?.flatten();
            let names = names.filter_map(|it| it.file_name().into_string().ok());
            let mut names: Vec<_> = names.filter(|it| it.ends_with(&ending)).collect();
            names.sort();
            names.into_iter().find_map(read)
        })
    }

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
    /// Looks for what is known of its tiles, which can have changed.
    pub fn look_for_tiles(&mut self) {
        let found = self.place.as_deref().and_then(|place| {
            let name = place.file_name()?.to_str()?;
            let picture = if self.is_picture { name } else { self.file.exports.as_deref()? };
            OnSheet::beside(place.parent()?, picture)
        });
        let size = self.sprite().area();
        self.document.set_lattice(found.as_ref().map(|it| it.set.lattice()));
        let before = self.sheet.take();
        self.sheet = found.map(|it| {
            let count = it.set.lattice().count([size.w, size.h]);
            let tile = before.as_ref().map_or(it.tile, |it| it.tile);
            let tile = [0, 1].map(|side| tile[side].clamp(0, (count[side] - 1).max(0)));
            let since = before.map_or(it.since, |it| it.since);
            OnSheet { tile, since, ..it }
        });
    }

    /// The picture that the game would have if it was saved now, and where.
    fn lent(&self) -> Option<(PathBuf, Image)> {
        let (place, sprite) = (self.place.as_ref()?, self.sprite());
        if self.is_picture {
            return Some((fs::canonicalize(place).ok()?, sprite.flatten(0, sprite.area())));
        }
        let place = place.with_file_name(self.file.exports.as_deref()?);
        Some((fs::canonicalize(place).ok()?, sprite.sheet()))
    }
}

impl App {
    /// Has the map or the sheet that is seen show what is drawn on its pictures and not saved.
    pub fn lend_pictures(&mut self) {
        let borrows = |it: &Shown| matches!(it.opened.content, Content::Map(_) | Content::Tiles(_));
        if !self.tabs.seen().any(borrows) {
            return;
        }
        self.lent = self.drawn();
        let drawn = self.tabs.every().filter(|it| it.is_changed());
        let lent = drawn.filter_map(|it| match &it.opened.content {
            Content::Sprite(editor) => editor.lent(),
            _ => None,
        });
        let lent: Lent = lent.collect();
        self.on_any(|app| {
            app.borrow_pictures(&lent);
            false
        });
    }

    /// The drawings that aren't saved, and how far each of them is.
    fn drawn(&self) -> Vec<(String, u64)> {
        let drawn = self.tabs.every().filter(|it| it.is_changed());
        let drawn = drawn.filter_map(|it| match &it.opened.content {
            Content::Sprite(editor) => Some((it.path().to_owned(), editor.revision())),
            _ => None,
        });
        drawn.collect()
    }

    /// Has a map beside what is drawn follow it, a stroke at a time.
    pub fn lend_again(&mut self) -> bool {
        let is_busy = self.sprite().is_some_and(Work::is_busy);
        let is_new = self.tabs.is_split() && !is_busy && self.drawn() != self.lent;
        if is_new {
            self.lend_pictures();
        }
        is_new
    }

    fn borrow_pictures(&mut self, lent: &Lent) {
        match self.tabs.shown_mut().map(|it| &mut it.opened.content) {
            Some(Content::Map(editor)) => editor.borrow_pictures(lent),
            Some(Content::Tiles(editor)) => {
                editor.borrow_picture(lent);
                let size = editor.picture.as_ref().ok().map(|it| it.0);
                let camera = self.tabs.shown_mut().and_then(|it| it.camera.as_mut());
                if let (Some([wide, tall]), Some(camera)) = (size, camera) {
                    camera.resize(wide as u32, tall as u32);
                }
            }
            _ => {}
        }
    }

    /// Opens a file of the game beside the one that is seen, which stays open too.
    fn open_beside(&mut self, path: &str) -> bool {
        let files = self.project.iter().flat_map(|it| &it.files);
        let Some(file) = files.into_iter().find(|it| it.path == path).cloned() else {
            self.problem = Some(format!("Can't find `{path}`."));
            return false;
        };
        let kept = self.shown_path().to_owned();
        self.tabs.keep(&kept);
        self.open_file(&file);
        self.tabs.keep(path);
        true
    }

    /// Goes from the picture that is drawn on to what is known of its tiles. If nothing is, it
    /// is made.
    pub fn mark_picture(&mut self) {
        let Some(file) = self.opened().map(|it| it.file.clone()) else { return };
        let beside = |name: &str| path_in(file.folder(), name).unwrap_or_default();
        let editor = self.sprite();
        let wide = editor.map_or(0, |it| it.sprite().area().w);
        let sheet = editor.and_then(|it| it.sheet.as_ref());
        let (known, tile) = (sheet.map(|it| beside(&it.name)), sheet.map(|it| it.number(wide)));
        let picture = editor.filter(|it| !it.is_picture).and_then(|it| it.file.exports.as_deref());
        let picture = picture.map_or(file.path.clone(), beside);
        let made = match known {
            Some(it) => Ok(it),
            None => self.sheet_for(&picture, self.map_art.new.tile),
        };
        match made {
            Ok(made) => {
                if self.open_beside(&made) {
                    self.change_tiles(|editor, _, _| editor.chosen = tile.or(editor.chosen));
                }
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// Goes from what is known of the tiles to drawing them, and to the one that was seen.
    pub fn draw_tiles(&mut self) {
        let Some(folder) = self.opened().map(|it| it.file.folder().to_owned()) else { return };
        let Some(editor) = self.tiles() else { return };
        let (set, columns) = (editor.document.set(), editor.grid()[0].max(1));
        let tile = editor.chosen.map(|it| [it as i32 % columns, it as i32 / columns]);
        let Some(path) = path_in(&folder, &set.picture) else { return };
        // Where a sprite writes the picture, that is what one draws on.
        let maker = self.project.as_ref().and_then(|it| made_by(&it.folder, &path));
        if !self.open_beside(maker.as_ref().unwrap_or(&path)) {
            return;
        }
        let Some((editor, _, camera)) = self.at_work() else { return };
        editor.look_for_tiles();
        if let Some((sheet, tile)) = editor.sheet.as_mut().zip(tile) {
            sheet.tile = tile;
            let area = sheet.set.lattice().area(tile);
            let side = area.w.max(area.h).max(1) as f32;
            camera.zoom_to((256.0 / side).floor().max(1.0), None);
            let middle = [area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0];
            camera.look_at(middle);
        }
    }

    /// Makes the tiles that a terrain is without from quarters of the others. They are drawn into
    /// the picture, which stays open beside this and can be undone there.
    pub fn make_auto_tiles(&mut self) {
        self.art.note = None;
        let path = self.shown_path().to_owned();
        let Some(editor) = self.tiles() else { return };
        let set = editor.document.set();
        let made = match set.make_missing(editor.terrain, &editor.image) {
            Ok(it) => it,
            Err(why) => return self.art.note = Some(why),
        };
        let folder = self.opened().map(|it| it.file.folder().to_owned()).unwrap_or_default();
        let Some(picture) = path_in(&folder, &set.picture) else { return };
        let columns = editor.grid()[0];
        let places: Vec<_> = made.tiles.iter().map(|it| set.place(it.0, columns)).collect();
        let maker = self.project.as_ref().and_then(|it| made_by(&it.folder, &picture));
        let drawn_on = maker.unwrap_or(picture);
        if !self.open_beside(&drawn_on) {
            return;
        }
        let drawn = self.change_sprite(|editor, _| {
            if editor.sprite().frames.len() > 1 {
                return Err(format!(
                    "`{drawn_on}` has animation frames, so it can't be made taller."
                ));
            }
            editor.document.paint_in(made.height, &places, &made.tiles)
        });
        // Back to where it was asked for, which shows the picture as it is now.
        self.go_to_tab(&path);
        match drawn {
            Some(Ok(())) => {
                self.change_tiles(|editor, _, _| {
                    editor.makes_in = Some(drawn_on);
                    editor.document.edit("Auto tiles", |set| set.take_made(&made));
                });
            }
            Some(Err(why)) => self.art.note = Some(why),
            None => self.art.note = Some(format!("`{drawn_on}` can't be edited.")),
        }
    }

    // New ones.

    /// Why the new tiles can't have the name that is typed.
    pub fn why_no_tiles(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let project = self.project.as_ref()?;
        if let Some(why) = why_no_name(name) {
            return Some(why);
        }
        let folder = project.folder.join(self.sprites_folder());
        let is_there = |ending: &str| folder.join(format!("{name}.{ending}")).exists();
        let is_there = is_there(TILES_ENDING) || is_there("png");
        is_there.then(|| format!("`{name}` already exists."))
    }

    /// Makes an empty picture for tiles and the file that says where they are, and opens it.
    pub fn make_tiles(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_tiles();
        let Some(project) = self.project.as_ref().filter(|_| self.no_game.is_none()) else {
            return;
        };
        let (name, inside) = (self.typed.text.trim().to_owned(), self.sprites_folder());
        let [tile, count] = self.art.new_tiles;
        let folder = project.folder.clone();
        let path = |ending: &str| {
            let name = format!("{name}.{ending}");
            if inside.is_empty() { name } else { format!("{inside}/{name}") }
        };
        let (picture, tiles) = (path("png"), path(TILES_ENDING));
        let put = |path: &str, bytes: Vec<u8>| {
            write_file(&folder.join(path), &bytes)
                .map_err(|why| format!("can't write `{path}`: {why}"))
        };
        let set = TileSet::new(&format!("{name}.png"), tile);
        let made = png(&Image::new(tile[0] * count[0], tile[1] * count[1]))
            .and_then(|bytes| put(&picture, bytes))
            .and_then(|()| put(&tiles, set.write().into_bytes()));
        match made {
            Ok(()) => {
                self.map_art.new.tile = tile;
                self.show_over(None, tx);
                self.catch_up();
                self.open_file(&file_at(&folder, &picture));
                self.tabs.keep(&picture);
                self.note_made(&[picture, tiles], "New Tileset");
            }
            Err(why) => self.no_game = Some(why),
        }
    }
}
