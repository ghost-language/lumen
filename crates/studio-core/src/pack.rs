//! Files that have what they need inside of them: maps, tilesets and particles.
//!
//! Each is JSON that says what it is. As soon as there is more to it, such as the picture of a
//! tileset, it is a ZIP with that JSON and everything else in it. What the JSON names is inside if
//! there is such a file in there, and beside it otherwise. `lumen::resource` reads the same.
//!
//! What is inside of a file has a path as if that was a folder: `maps/town.map/ground.tiles`.

use std::io;
use std::path::{Path, PathBuf};

use crate::write_file;
use crate::zip::{self, Entry};

/// What the JSON of a tileset is called in a ZIP.
pub const TILESET: &str = "tileset.json";
/// The same for a map.
pub const MAP: &str = "map.json";
/// The same for particles.
pub const PARTICLES: &str = "particles.json";

/// A file, with what is inside of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// The JSON that says what it is.
    pub text: String,
    /// Everything else, by the names that the JSON has for it.
    pub inside: Vec<Entry>,
}

impl Pack {
    /// Reads a file. `about` is what its JSON is called in a ZIP.
    pub fn read(bytes: &[u8], about: &str) -> Result<Pack, String> {
        let is_text = |it: Vec<u8>| String::from_utf8(it).map_err(|_| "it is not text".to_owned());
        if !zip::is_zip(bytes) {
            return Ok(Pack { text: is_text(bytes.to_vec())?, inside: Vec::new() });
        }
        let mut inside = zip::read(bytes)?;
        let at = inside.iter().position(|it| it.0 == about);
        let at = at.ok_or_else(|| format!("there is no `{about}` in it"))?;
        Ok(Pack { text: is_text(inside.remove(at).1)?, inside })
    }

    /// The bytes of the file, which is only its JSON if there is nothing else.
    pub fn write(&self, about: &str) -> Result<Vec<u8>, String> {
        if self.inside.is_empty() {
            return Ok(self.text.clone().into_bytes());
        }
        let own = (about.to_owned(), self.text.clone().into_bytes());
        zip::write(&std::iter::once(own).chain(self.inside.iter().cloned()).collect::<Vec<_>>())
    }

    /// What is inside by a name.
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        get(&self.inside, name)
    }
}

/// What has a name among the files that are inside of one.
pub fn get<'a>(inside: &'a [Entry], name: &str) -> Option<&'a [u8]> {
    inside.iter().find(|it| it.0 == name).map(|it| &*it.1)
}

/// Puts something inside, in the place of what had the name before.
pub fn put(inside: &mut Vec<Entry>, name: &str, bytes: Vec<u8>) {
    match inside.iter_mut().find(|it| it.0 == name) {
        Some(it) => it.1 = bytes,
        None => inside.push((name.to_owned(), bytes)),
    }
}

/// A name that nothing inside has yet: `ground.tiles`, or `ground-2.tiles`.
pub fn free_name(inside: &[Entry], name: &str) -> String {
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let others = (2..).map(|at| format!("{stem}-{at}.{ending}"));
    let mut names = std::iter::once(name.to_owned()).chain(others);
    names.find(|it| get(inside, it).is_none()).unwrap_or_default()
}

/// What the JSON of a file is called if it is a ZIP, by how the file ends.
pub fn about_of(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1 {
        "map" => Some(MAP),
        "tiles" => Some(TILESET),
        "particles" => Some(PARTICLES),
        _ => None,
    }
}

/// The text of a file: all of it, or the JSON of one that has others inside.
pub fn text_of(path: &str, bytes: Vec<u8>) -> Result<String, String> {
    match about_of(path) {
        Some(about) => Pack::read(&bytes, about).map(|it| it.text),
        None => String::from_utf8(bytes).map_err(|_| "it is not text".to_owned()),
    }
}

/// The same file with another text, and still with what is inside of it.
pub fn with_text(path: &str, before: &[u8], text: &str) -> Result<Vec<u8>, String> {
    match about_of(path).filter(|_| zip::is_zip(before)) {
        Some(about) => Pack { text: text.to_owned(), ..Pack::read(before, about)? }.write(about),
        None => Ok(text.as_bytes().to_vec()),
    }
}

/// The file on the disk that a place is inside of, and what that is called in there. Nothing is
/// inside of one that is on the disk itself.
pub fn outer(place: &Path) -> Option<(PathBuf, String)> {
    if place.exists() {
        return None;
    }
    let file = place.ancestors().skip(1).find(|it| it.is_file())?;
    let about = file.to_str().and_then(about_of);
    let parts = place.strip_prefix(file).ok()?.iter().map(|it| it.to_str());
    about?;
    Some((file.to_owned(), parts.collect::<Option<Vec<_>>>()?.join("/")))
}

fn wrong(why: String) -> io::Error {
    io::Error::other(why)
}

/// Reads a file, which can be inside of another one.
pub fn read(place: &Path) -> io::Result<Vec<u8>> {
    let Some((file, name)) = outer(place) else { return std::fs::read(place) };
    let bytes = std::fs::read(file)?;
    // One that is only text has nothing inside.
    let files = if zip::is_zip(&bytes) { zip::read(&bytes).map_err(wrong)? } else { Vec::new() };
    let found = files.into_iter().find(|it| it.0 == name);
    found.map(|it| it.1).ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// Writes a file, which can be inside of another one. That stays as it is otherwise.
pub fn write(place: &Path, bytes: &[u8]) -> io::Result<()> {
    let Some((file, name)) = outer(place) else { return write_file(place, bytes) };
    let about = file.to_str().and_then(about_of).unwrap_or_default();
    let mut pack = Pack::read(&std::fs::read(&file)?, about).map_err(wrong)?;
    put(&mut pack.inside, &name, bytes.to_vec());
    write_file(&file, &pack.write(about).map_err(wrong)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_text_until_something_is_inside() {
        let mut pack = Pack { text: "{ }".to_owned(), inside: Vec::new() };
        assert_eq!(pack.write(MAP).unwrap(), b"{ }");
        put(&mut pack.inside, "a.tiles", vec![1]);
        put(&mut pack.inside, "a.tiles", vec![2]);
        let bytes = pack.write(MAP).unwrap();
        assert_eq!(Pack::read(&bytes, MAP).unwrap(), pack);
        assert_eq!(Pack::read(&bytes, TILESET).unwrap_err(), "there is no `tileset.json` in it");
        assert_eq!(free_name(&pack.inside, "a.tiles"), "a-2.tiles");
        assert_eq!(free_name(&pack.inside, "b.tiles"), "b.tiles");

        assert_eq!(text_of("town.map", bytes.clone()).unwrap(), "{ }");
        let other = with_text("town.map", &bytes, "[ ]").unwrap();
        assert_eq!(Pack::read(&other, MAP).unwrap().get("a.tiles"), Some(&[2][..]));
        assert_eq!(text_of("town.map", other).unwrap(), "[ ]");
        assert_eq!(with_text("a.gs", b"x", "y").unwrap(), b"y");
    }

    #[test]
    fn what_is_inside_has_a_place() {
        let folder = std::env::temp_dir().join(format!("lumen-pack-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (map, inside) = (folder.join("a.map"), folder.join("a.map/b.tiles"));
        write(&map, b"{ }").unwrap();
        assert_eq!(read(&inside).unwrap_err().kind(), io::ErrorKind::NotFound);
        write(&inside, b"tiles").unwrap();
        assert_eq!(read(&inside).unwrap(), b"tiles");
        assert_eq!(outer(&inside), Some((map.clone(), "b.tiles".to_owned())));
        assert_eq!(text_of("a.map", read(&map).unwrap()).unwrap(), "{ }");
        assert_eq!(outer(&map), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
