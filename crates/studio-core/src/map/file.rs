//! The files that tilesets are kept in.
//!
//! A `.tiles` is a sprite with one frame and with `tileset.json`, which says what is known of its
//! tiles. So the picture is drawn like any other, and its layers are in there too. Files of Lumen
//! 1.1 were only the JSON and named a picture beside them. Those are read forever, and become one
//! file as soon as they are saved.

use std::path::Path;

use super::draw::Sheet;
use super::tiles::TileSet;
use crate::pack::{self, Pack, TILESET};
use crate::sprite::{ABOUT, ENDING, Image, SHEET, Sprite, SpriteFile, from_png};
use crate::zip::{self, Entry};

/// A tileset, with the picture that its tiles are in.
#[derive(Clone, Debug)]
pub struct TilesFile {
    /// What is known of its tiles.
    pub set: TileSet,
    /// The picture, with its layers, or why there is none.
    pub drawing: Result<SpriteFile, String>,
    /// Whether the picture is inside.
    pub is_whole: bool,
}

fn missing(name: &str, why: &std::io::Error) -> String {
    match why.kind() {
        std::io::ErrorKind::NotFound => format!("there is no `{name}`"),
        _ => format!("can't read `{name}`: {why}"),
    }
}

/// A picture as what can be drawn on, with other files that stay with it.
fn drawn(bytes: &[u8], name: &str, rest: Vec<Entry>) -> Result<SpriteFile, String> {
    let image = from_png(bytes).map_err(|why| format!("`{name}` {why}"))?;
    Ok(SpriteFile::new(Sprite::from_image(image)).with(rest))
}

impl TilesFile {
    /// One that is new, with its picture.
    pub fn new(tile: [i32; 2], image: Image) -> TilesFile {
        let drawing = SpriteFile::new(Sprite::from_image(image));
        TilesFile { set: TileSet::new(SHEET, tile), drawing: Ok(drawing), is_whole: true }
    }

    /// Reads a file. `folder` is where it is.
    pub fn read(bytes: &[u8], folder: &Path) -> Result<TilesFile, String> {
        let Pack { text, inside } = Pack::read(bytes, TILESET)?;
        let set = TileSet::read(&text)?;
        let Some(sheet) = pack::get(&inside, &set.picture).map(<[u8]>::to_vec) else {
            let drawing = TilesFile::beside(&set, folder);
            return Ok(TilesFile { set, drawing, is_whole: false });
        };
        let has_layers = set.picture == SHEET && pack::get(&inside, ABOUT).is_some();
        // One with more frames was made elsewhere. Its tiles are in the picture with all of them.
        let sprite = has_layers.then(|| SpriteFile::of(inside.clone())).transpose()?;
        let sprite = sprite.filter(|it| it.sprite.frames.len() == 1);
        let drawing = sprite.map_or_else(
            || {
                let is_other = |it: &Entry| it.0 != set.picture && it.0 != ABOUT;
                drawn(&sheet, &set.picture, inside.into_iter().filter(is_other).collect())
            },
            Ok,
        );
        Ok(TilesFile { set, drawing, is_whole: true })
    }

    /// The picture that an older file names, with the layers of the sprite that writes it.
    pub fn beside(set: &TileSet, folder: &Path) -> Result<SpriteFile, String> {
        let (name, place) = (&set.picture, folder.join(&set.picture));
        let bytes = std::fs::read(&place).map_err(|why| missing(name, &why))?;
        let maker = std::fs::read(place.with_extension(ENDING)).ok();
        let maker = maker.and_then(|it| SpriteFile::read(&it).ok()).filter(|it| {
            let is_its = it.exports.as_deref() == place.file_name().and_then(|it| it.to_str());
            is_its && it.sprite.frames.len() == 1
        });
        match maker {
            Some(mut it) => {
                it.exports = None;
                Ok(it)
            }
            None => drawn(&bytes, name, Vec::new()),
        }
    }

    /// The bytes of the file, with the picture inside if there is one.
    pub fn write(set: &TileSet, drawing: Option<&SpriteFile>) -> Result<Vec<u8>, String> {
        let Some(drawing) = drawing else { return Ok(set.write().into_bytes()) };
        let set = TileSet { picture: SHEET.to_owned(), ..set.clone() };
        let own = (TILESET.to_owned(), set.write().into_bytes());
        zip::write(&std::iter::once(own).chain(drawing.files()?).collect::<Vec<_>>())
    }

    /// The bytes of this one.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        TilesFile::write(&self.set, self.drawing.as_ref().ok())
    }
}

impl Sheet {
    /// Reads a sheet and its picture. The path is as a map in the folder has it.
    pub fn read(folder: &Path, path: &str) -> Result<Sheet, String> {
        let file = folder.join(path);
        let bytes = pack::read(&file).map_err(|why| missing(path, &why))?;
        Sheet::of(&bytes, file.parent().unwrap_or(folder), path)
    }

    /// The same for one that was read already, from a file in a folder.
    pub fn of(bytes: &[u8], folder: &Path, path: &str) -> Result<Sheet, String> {
        let wrong = |why| format!("can't read `{path}`: {why}");
        let pack = Pack::read(bytes, TILESET).map_err(wrong)?;
        let set = TileSet::read(&pack.text).map_err(wrong)?;
        let name = &set.picture;
        let bytes = match pack.get(name) {
            Some(it) => it.to_vec(),
            None => std::fs::read(folder.join(name)).map_err(|why| missing(name, &why))?,
        };
        let picture = from_png(&bytes).map_err(|why| format!("can't read `{name}`: {why}"))?;
        Ok(Sheet { set, picture })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprite::png;

    fn image() -> Image {
        let mut image = Image::new(4, 2);
        image.set([3, 1], [9, 8, 7, 255]);
        image
    }

    #[test]
    fn a_file_has_its_picture_with_the_layers() {
        let mut file = TilesFile::new([2, 2], image());
        file.set.solid.insert(1);
        let drawing = file.drawing.as_mut().unwrap();
        drawing.sprite.layers[0].name = "Grass".to_owned();
        let bytes = file.bytes().unwrap();
        let nowhere = Path::new("nowhere");
        let again = TilesFile::read(&bytes, nowhere).unwrap();
        assert_eq!((&again.set, again.is_whole), (&file.set, true));
        assert_eq!(again.drawing.unwrap().sprite.layers[0].name, "Grass");
        let sheet = Sheet::of(&bytes, nowhere, "a.tiles").unwrap();
        assert_eq!((sheet.count(), sheet.picture), (2, image()));
        // A game needs no more than these two.
        let names: Vec<String> = zip::read(&bytes).unwrap().into_iter().map(|it| it.0).collect();
        assert!(names[0] == TILESET && names.contains(&SHEET.to_owned()));
    }

    #[test]
    fn one_that_was_put_together_by_hand_is_read_too() {
        let files = [
            (TILESET.to_owned(), TileSet::new("grass.png", [2, 2]).write().into_bytes()),
            ("grass.png".to_owned(), png(&image()).unwrap()),
            ("notes.txt".to_owned(), b"mine".to_vec()),
        ];
        let file = TilesFile::read(&zip::write(&files).unwrap(), Path::new("")).unwrap();
        let bytes = file.bytes().unwrap();
        let pack = Pack::read(&bytes, TILESET).unwrap();
        assert_eq!(pack.get("notes.txt"), Some(&b"mine"[..]));
        assert!(pack.get("grass.png").is_none() && pack.get(SHEET).is_some());
        assert!(pack.text.contains("\"image\": \"sheet.png\""));
    }

    #[test]
    fn an_older_file_takes_its_picture_in() {
        let folder = std::env::temp_dir().join(format!("lumen-tiles-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = TileSet::new("a.png", [2, 2]).write();
        let read = || TilesFile::read(text.as_bytes(), &folder).unwrap();
        assert_eq!(read().drawing.unwrap_err(), "there is no `a.png`");
        assert_eq!(read().bytes().unwrap(), text.as_bytes(), "nothing is lost");
        std::fs::write(folder.join("a.png"), png(&image()).unwrap()).unwrap();
        let file = read();
        assert!(!file.is_whole);
        std::fs::remove_file(folder.join("a.png")).unwrap();
        let sheet = Sheet::of(&file.bytes().unwrap(), &folder, "a.tiles").unwrap();
        assert_eq!(sheet.picture, image());

        // The layers of the sprite that wrote the picture come with it.
        let mut maker = SpriteFile::new(Sprite::from_image(image()));
        maker.sprite.layers[0].name = "Water".to_owned();
        maker.exports = Some("a.png".to_owned());
        std::fs::write(folder.join("a.sprite"), maker.write().unwrap()).unwrap();
        std::fs::write(folder.join("a.png"), png(&image()).unwrap()).unwrap();
        let drawing = read().drawing.unwrap();
        assert_eq!((&*drawing.sprite.layers[0].name, drawing.exports), ("Water", None));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
