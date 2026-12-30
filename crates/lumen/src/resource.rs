//! The files that Lumen Studio makes, with what they need inside of them.
//!
//! Each is JSON that says what it is. If there is more to it, such as the picture of a tileset, it
//! is a ZIP with that JSON and everything else in it. What the JSON names is looked for in there
//! first, and then beside the file: so a file has what is only its own, and names what others use
//! too.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::{archive, assets};

/// What a tileset has its JSON in, if it is a ZIP.
pub const TILESET: &str = "tileset.json";
/// The same for a map.
pub const MAP: &str = "map.json";
/// The same for particles.
pub const PARTICLES: &str = "particles.json";

/// The folder in a ZIP whose files only the editor reads.
const EDITOR: &str = "editor/";
/// The drawings on each layer, which are in the picture already.
const CELS: &str = "cels/";

/// A file with what is inside of it.
#[derive(Debug)]
pub struct Resource {
    /// The file on the disk that it is, or that it is in.
    file: PathBuf,
    /// Where it is. What is in another file has that file for a folder.
    path: PathBuf,
    about: Vec<u8>,
    inside: Vec<(String, Vec<u8>)>,
}

impl Resource {
    /// Reads a file. `about` is what its JSON is called if it is a ZIP.
    pub fn open(path: &Path, about: &str) -> Result<Resource, String> {
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        Resource::of(path.to_owned(), path.to_owned(), bytes, about)
    }

    fn of(file: PathBuf, path: PathBuf, bytes: Vec<u8>, about: &str) -> Result<Resource, String> {
        if !archive::is_zip(&bytes) {
            return Ok(Resource { file, path, about: bytes, inside: Vec::new() });
        }
        let is_wanted = |name: &str| !name.starts_with(EDITOR) && !name.starts_with(CELS);
        let mut inside = archive::read_zip(&bytes, is_wanted)?;
        let at = inside.iter().position(|it| it.0 == about);
        let at = at.ok_or_else(|| format!("there is no `{about}` in it"))?;
        let about = inside.swap_remove(at).1;
        Ok(Resource { file, path, about, inside })
    }

    /// The file on the disk that this is, or that it is in.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Where it is, which no other one is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Its JSON.
    pub fn about(&self) -> &[u8] {
        &self.about
    }

    /// Whether what it names is inside of it.
    pub fn has(&self, name: &str) -> bool {
        self.inside.iter().any(|it| it.0 == name)
    }

    /// Where something is that it names. Inside of it, that is a path that no file can have.
    pub fn place(&self, name: &str) -> PathBuf {
        if self.has(name) {
            return self.path.join(name);
        }
        assets::tidy(&self.path.parent().unwrap_or(Path::new("")).join(name))
    }

    /// Reads something that it names.
    pub fn read(&self, name: &str) -> Result<Cow<'_, [u8]>, String> {
        match self.inside.iter().find(|it| it.0 == name) {
            Some((_, bytes)) => Ok(Cow::Borrowed(bytes)),
            None => {
                std::fs::read(self.place(name)).map(Cow::Owned).map_err(|why| assets::reason(&why))
            }
        }
    }

    /// The same if that is a file of this kind too, such as the tileset of a map.
    pub fn read_resource(&self, name: &str, about: &str) -> Result<Resource, String> {
        let (path, bytes) = (self.place(name), self.read(name)?.into_owned());
        let file = if self.has(name) { self.file.clone() } else { path.clone() };
        Resource::of(file, path, bytes, about)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<_> =
            files.iter().map(|(name, it)| ((*name).to_owned(), it.to_vec())).collect();
        archive::write_zip(&files).unwrap()
    }

    #[test]
    fn what_is_named_is_inside_or_beside() {
        let tiles = zip(&[(TILESET, b"{}"), ("sheet.png", b"own"), ("cels/1.png", b"layer")]);
        let map = zip(&[(MAP, b"[]"), ("ground.tiles", &tiles)]);
        let path = PathBuf::from("game/town.map");
        let map = Resource::of(path.clone(), path, map, MAP).unwrap();
        assert_eq!(map.about(), b"[]");
        assert_eq!(map.place("../walls.tiles"), Path::new("walls.tiles"), "it is beside it");

        let tiles = map.read_resource("ground.tiles", TILESET).unwrap();
        assert_eq!(tiles.path(), Path::new("game/town.map/ground.tiles"));
        assert_eq!(tiles.file(), Path::new("game/town.map"), "which is what is on the disk");
        assert_eq!(&*tiles.read("sheet.png").unwrap(), b"own");
        assert!(!tiles.has("cels/1.png"), "only the editor needs that");
        assert_eq!(tiles.read("other.png").unwrap_err(), "there is no such file");
    }

    #[test]
    fn one_that_is_only_json_has_nothing_inside() {
        let path = PathBuf::from("a.tiles");
        let it = Resource::of(path.clone(), path, b"{ }".to_vec(), TILESET).unwrap();
        assert_eq!((it.about(), it.has("a.png")), (&b"{ }"[..], false));
        assert_eq!(it.place("a.png"), Path::new("a.png"));
        let path = PathBuf::from("a.tiles");
        let wrong = Resource::of(path.clone(), path, zip(&[("a.txt", b"")]), TILESET);
        assert_eq!(wrong.unwrap_err(), "there is no `tileset.json` in it");
    }
}
