//! The files that Lumen Studio makes, with what they need inside of them.
//!
//! Each is JSON that says what it is, and has what it needs under `files`, such as the picture of
//! a tileset: JSON as it is, and anything else in base 64. What the JSON names is looked for in
//! there first, and then beside the file: so a file has what is only its own, and names what
//! others use too.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use rune_json::{Value, parse_owned};

use crate::{archive, assets};

/// The name that everything inside is under.
const FILES: &str = "files";
/// What the JSON is called in a ZIP. Lumen Studio wrote those for a while before 1.2.
const ABOUTS: [&str; 3] = ["tileset.json", "map.json", "particles.json"];

/// Whether only the editor reads what has this name inside: the drawings on each layer, which are
/// in the picture already, and pictures to draw from.
fn is_for_editor(name: &str) -> bool {
    name.starts_with("editor/") || name.starts_with("cels/")
}

/// The bytes that a line of base 64 stands for.
fn decode(line: &str) -> Option<Vec<u8>> {
    let line = line.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(line.len() / 4 * 3 + 2);
    for four in line.chunks(4) {
        let mut all = 0;
        for (at, letter) in four.iter().enumerate() {
            let value = match letter {
                b'A'..=b'Z' => letter - b'A',
                b'a'..=b'z' => letter - b'a' + 26,
                b'0'..=b'9' => letter - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            all |= u32::from(value) << (18 - 6 * at);
        }
        out.extend(&all.to_be_bytes()[1..four.len()]);
    }
    Some(out)
}

/// The JSON of a file, and what is inside of it.
type Parts = (Vec<u8>, Vec<(String, Vec<u8>)>);

fn parts(bytes: Vec<u8>) -> Result<Parts, String> {
    if archive::is_zip(&bytes) {
        let mut inside = archive::read_zip(&bytes, |it| !is_for_editor(it))?;
        let at = inside.iter().position(|it| ABOUTS.contains(&&*it.0));
        let at = at.ok_or("it is an archive of something else")?;
        return Ok((inside.swap_remove(at).1, inside));
    }
    // What can't be read is for others to complain about.
    let read = std::str::from_utf8(&bytes).ok().and_then(|it| parse_owned(it).ok());
    let Some(mut all) = read else { return Ok((bytes, Vec::new())) };
    let fields = all.as_object_mut();
    let at = fields.as_ref().and_then(|it| it.iter().position(|it| it.0 == FILES));
    let Some((fields, at)) = fields.zip(at) else { return Ok((bytes, Vec::new())) };
    let files = fields.remove(at).1;
    let files = files.as_object().ok_or("what is inside of it can't be read")?.iter();
    let inside = files.filter(|it| !is_for_editor(&it.0)).map(|(name, it)| {
        let bytes = match it {
            Value::Object(_) => Some(it.to_string().into_bytes()),
            _ => it.as_str().and_then(decode),
        };
        Ok((name.clone(), bytes.ok_or_else(|| format!("`{name}` in it can't be read"))?))
    });
    let inside = inside.collect::<Result<_, String>>()?;
    Ok((all.to_string().into_bytes(), inside))
}

/// A file as players get it: without what only the editor reads. `None` if there is nothing of
/// that in it.
pub fn for_players(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let ending = name.rsplit_once('.')?.1;
    let is_sprite = ending == "sprite";
    if !is_sprite && !["map", "tiles", "particles"].contains(&ending) {
        return None;
    }
    if archive::is_zip(bytes) {
        let files = archive::read_zip(bytes, |_| true).ok()?;
        let count = files.len();
        let left: Vec<_> = files.into_iter().filter(|it| !is_for_editor(&it.0)).collect();
        return (left.len() < count).then(|| archive::write_zip(&left))?;
    }
    let mut all = parse_owned(std::str::from_utf8(bytes).ok()?).ok()?;
    let is_less = strip(&mut all);
    is_less.then(|| all.to_string().into_bytes())
}

/// Takes out what only the editor reads, also from files that are inside of one. Answers whether
/// there was anything.
fn strip(of: &mut Value) -> bool {
    let Value::Object(fields) = of else { return false };
    let Some((_, Value::Object(files))) = fields.iter_mut().find(|it| it.0 == FILES) else {
        return false;
    };
    let count = files.len();
    files.retain(|it| !is_for_editor(&it.0));
    let mut is_less = files.len() < count;
    for (_, it) in files {
        is_less |= strip(it);
    }
    is_less
}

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
    /// Reads a file.
    pub fn open(path: &Path) -> Result<Resource, String> {
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        Resource::of(path.to_owned(), path.to_owned(), bytes)
    }

    fn of(file: PathBuf, path: PathBuf, bytes: Vec<u8>) -> Result<Resource, String> {
        let (about, inside) = parts(bytes)?;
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
    pub fn read_resource(&self, name: &str) -> Result<Resource, String> {
        let (path, bytes) = (self.place(name), self.read(name)?.into_owned());
        let file = if self.has(name) { self.file.clone() } else { path.clone() };
        Resource::of(file, path, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Result<Resource, String> {
        let path = PathBuf::from("game/town.map");
        Resource::of(path.clone(), path, text.as_bytes().to_vec())
    }

    const MAP: &str = r#"{ "version": 1, "files": {
        "ground.tiles": { "a": 2, "files": { "sheet.png": "b3du", "cels/1.png": "AQ==" } }
    } }"#;

    #[test]
    fn what_is_named_is_inside_or_beside() {
        let map = of(MAP).unwrap();
        assert_eq!(map.about(), br#"{"version":1}"#);
        assert_eq!(map.place("../walls.tiles"), Path::new("walls.tiles"), "it is beside it");

        let tiles = map.read_resource("ground.tiles").unwrap();
        assert_eq!(tiles.about(), br#"{"a":2}"#);
        assert_eq!(tiles.path(), Path::new("game/town.map/ground.tiles"));
        assert_eq!(tiles.file(), Path::new("game/town.map"), "which is what is on the disk");
        assert_eq!(&*tiles.read("sheet.png").unwrap(), b"own");
        assert!(!tiles.has("cels/1.png"), "only the editor needs that");
        assert_eq!(tiles.read("other.png").unwrap_err(), "there is no such file");
    }

    #[test]
    fn one_that_is_only_json_has_nothing_inside() {
        let it = of("{ }").unwrap();
        assert_eq!((it.about(), it.has("a.png")), (&b"{ }"[..], false));
        assert_eq!(it.place("a.png"), Path::new("game/a.png"));
        assert_eq!(of("{ \"files\"").unwrap().about(), b"{ \"files\"", "others say what is wrong");
        let wrong = of(r#"{ "files": { "a.png": "?" } }"#).unwrap_err();
        assert_eq!(wrong, "`a.png` in it can't be read");
    }

    #[test]
    fn bytes_are_read_from_letters() {
        for (line, bytes) in [("", ""), ("Zg==", "f"), ("Zm8=", "fo"), ("Zm9vYmE", "fooba")] {
            assert_eq!(decode(line).unwrap(), bytes.as_bytes());
        }
        assert_eq!(decode("+/8="), Some(vec![251, 255]));
        assert_eq!(decode("a b"), None);
    }

    #[test]
    fn players_get_no_layers() {
        let map = String::from_utf8(for_players("a/town.map", MAP.as_bytes()).unwrap()).unwrap();
        assert!(map.contains("sheet.png") && !map.contains("cels/"), "{map}");
        assert_eq!(for_players("town.map", map.as_bytes()), None, "nothing more is in it");
        assert_eq!(for_players("main.gs", MAP.as_bytes()), None);
        let zip = |names: &[&str]| {
            let files: Vec<_> = names.iter().map(|it| ((*it).to_owned(), vec![1])).collect();
            archive::write_zip(&files).unwrap()
        };
        let all = zip(&["sprite.json", "sheet.png", "cels/1.png", "editor/reference.png"]);
        assert_eq!(for_players("a.sprite", &all), Some(zip(&["sprite.json", "sheet.png"])));
    }

    #[test]
    fn archives_of_an_earlier_day_are_read() {
        let files = [("map.json".to_owned(), b"[]".to_vec()), ("a".to_owned(), vec![1])];
        let zip = archive::write_zip(&files).unwrap();
        let map = Resource::of(PathBuf::new(), PathBuf::new(), zip).unwrap();
        assert_eq!((map.about(), map.has("a")), (&b"[]"[..], true));
        let other = archive::write_zip(&files[1..]).unwrap();
        let wrong = Resource::of(PathBuf::new(), PathBuf::new(), other).unwrap_err();
        assert_eq!(wrong, "it is an archive of something else");
    }
}
