//! Files that have what they need inside of them: maps, tilesets and particles.
//!
//! Each is JSON that says what it is. What it needs, such as the picture of a tileset, is at the
//! end of it under `files`, by name: JSON as it is, and anything else as a line of base 64. So all
//! of it is one file, and still a text that git can compare and merge line by line. What the JSON
//! names is inside if there is such a file in there, and beside it otherwise. `lumen::resource`
//! reads the same.
//!
//! What is inside of a file has a path as if that was a folder: `maps/town.map/ground.tiles`.

use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rune_json::Value;

use crate::zip::{self, Entry};
use crate::{base64, write_file};

/// The name that everything inside is under.
const FILES: &str = "files";
/// What the JSON is called in a ZIP. Lumen Studio wrote those for a while before 1.2.
const ABOUTS: [&str; 3] = ["tileset.json", "map.json", "particles.json"];
/// How git marks what it couldn't merge.
const CONFLICT: &str = "<<<<<<< ";

/// A file, with what is inside of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// The JSON that says what it is, without what is inside.
    pub text: String,
    /// Everything else, by the names that the JSON has for it.
    pub inside: Vec<Entry>,
}

impl Pack {
    /// Reads a file.
    pub fn read(bytes: &[u8]) -> Result<Pack, String> {
        let is_text = |it: Vec<u8>| String::from_utf8(it).map_err(|_| "it isn't text".to_owned());
        if zip::is_zip(bytes) {
            let mut inside = zip::read(bytes)?;
            let at = inside.iter().position(|it| ABOUTS.contains(&&*it.0));
            let at = at.ok_or("it is a zip file with something else in it")?;
            return Ok(Pack { text: is_text(inside.remove(at).1)?, inside });
        }
        let text = is_text(bytes.to_vec())?;
        if text.lines().any(|it| it.starts_with(CONFLICT)) {
            return Err("it has merge conflicts, which have to be resolved first".to_owned());
        }
        // What isn't JSON is for others to complain about.
        let Some(members) = members(&text) else { return Ok(Pack { text, inside: Vec::new() }) };
        let Some(at) = members.iter().position(|it| it.name == FILES) else {
            return Ok(Pack { text, inside: Vec::new() });
        };
        let files = &text[members[at].value.clone()];
        let inside = self::members(files).ok_or("what is inside of it can't be read")?;
        let inside = inside.into_iter().map(|it| {
            let bytes = unpacked(&files[it.value]);
            let bytes = bytes.ok_or_else(|| format!("`{}` in it can't be read", it.name))?;
            Ok((it.name, bytes))
        });
        let inside = inside.collect::<Result<_, String>>()?;
        // It goes with the comma before it, or with the one after if it is the first.
        let gone = match (at.checked_sub(1), members.get(at + 1)) {
            (Some(before), _) => members[before].value.end..members[at].value.end,
            (None, Some(after)) => members[at].start..after.start,
            (None, None) => return Ok(Pack { text: "{}\n".to_owned(), inside }),
        };
        let mut text = text;
        text.replace_range(gone, "");
        Ok(Pack { text, inside })
    }

    /// The bytes of the file, which is only its JSON if there is nothing else.
    pub fn write(&self) -> Result<Vec<u8>, String> {
        if self.inside.is_empty() {
            return Ok(self.text.clone().into_bytes());
        }
        let members = members(&self.text).ok_or("its text isn't a JSON object")?;
        let files = self
            .inside
            .iter()
            .map(|(name, bytes)| format!("    {}: {}", Value::from(name.as_str()), packed(bytes)));
        let files = files.collect::<Vec<_>>().join(",\n");
        let files = format!("\n  \"{FILES}\": {{\n{files}\n  }}");
        let (before, after) = match members.last() {
            Some(it) => (format!("{},", &self.text[..it.value.end]), &self.text[it.value.end..]),
            None => ("{".to_owned(), "\n}\n"),
        };
        Ok(format!("{before}{files}{after}").into_bytes())
    }

    /// What is inside by a name.
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        get(&self.inside, name)
    }
}

/// How far the files inside of one stand in from the left.
const DEEP: &str = "    ";

/// What is inside as it is written: JSON as it is, only further in, and else a line.
fn packed(bytes: &[u8]) -> String {
    let text = std::str::from_utf8(bytes).ok().map(str::trim_end);
    match text.filter(|it| it.starts_with('{') && rune_json::parse_owned(it).is_ok()) {
        Some(text) => text.replace('\n', &format!("\n{DEEP}")),
        None => format!("\"{}\"", base64::encode(bytes)),
    }
}

fn unpacked(written: &str) -> Option<Vec<u8>> {
    if written.starts_with('"') {
        return base64::decode(rune_json::parse_owned(written).ok()?.as_str()?);
    }
    if !written.starts_with('{') {
        return None;
    }
    let text = written.replace(&format!("\n{DEEP}"), "\n");
    Some((text + "\n").into_bytes())
}

/// A name in a JSON object with what it has, and where that is in the text.
struct Member {
    name: String,
    /// Where the name begins.
    start: usize,
    value: Range<usize>,
}

/// What is in a JSON object, or `None` if the text is something else. It is read here so that
/// the rest of the text stays as somebody wrote it.
fn members(text: &str) -> Option<Vec<Member>> {
    let bytes = text.as_bytes();
    let next = |at: usize| (at..bytes.len()).find(|it| !bytes[*it].is_ascii_whitespace());
    // Where the string that begins somewhere has ended.
    let string = |at: usize| {
        let mut at = at + 1;
        while *bytes.get(at)? != b'"' {
            at += if bytes[at] == b'\\' { 2 } else { 1 };
        }
        Some(at + 1)
    };
    let mut at = next(0).filter(|it| bytes[*it] == b'{')? + 1;
    let mut all = Vec::new();
    loop {
        at = next(at)?;
        if all.is_empty() && bytes[at] == b'}' {
            at += 1;
            break;
        }
        let start = Some(at).filter(|it| bytes[*it] == b'"')?;
        let end = string(start)?;
        let name = rune_json::parse_owned(&text[start..end]).ok()?.as_str()?.to_owned();
        let colon = next(end).filter(|it| bytes[*it] == b':')?;
        let from = next(colon + 1)?;
        let (mut to, mut deep) = (from, 0_usize);
        while deep > 0 || !matches!(bytes.get(to)?, b',' | b'}') {
            match bytes.get(to)? {
                b'"' => to = string(to)? - 1,
                b'{' | b'[' => deep += 1,
                b'}' | b']' => deep = deep.checked_sub(1)?,
                _ => {}
            }
            to += 1;
        }
        let value = from..from + text[from..to].trim_end().len();
        if value.is_empty() {
            return None;
        }
        all.push(Member { name, start, value });
        at = to + 1;
        if bytes[to] == b'}' {
            break;
        }
    }
    // Nothing may come after it.
    next(at).is_none().then_some(all)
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

/// What a file ends with that has others inside.
pub const ENDINGS: [&str; 3] = ["map", "tiles", "particles"];

/// Whether a file is one of those that can have others inside, by how it ends.
pub fn is_pack(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|it| ENDINGS.contains(&it.1))
}

/// The folder of the file on the disk that a path is of: of itself, or of the one it is inside.
pub fn folder_of(path: &str) -> &str {
    let mut from = 0;
    let end = loop {
        match path[from..].find('/').map(|it| from + it) {
            Some(at) if is_pack(&path[..at]) => break at,
            Some(at) => from = at + 1,
            None => break path.len(),
        }
    };
    path[..end].rsplit_once('/').map_or("", |it| it.0)
}

/// The text of a file: all of it, or the JSON of one that has others inside, without those.
pub fn text_of(path: &str, bytes: Vec<u8>) -> Result<String, String> {
    if is_pack(path) {
        return Pack::read(&bytes).map(|it| it.text);
    }
    String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())
}

/// The same file with another text, and still with what is inside of it.
pub fn with_text(path: &str, before: &[u8], text: &str) -> Result<Vec<u8>, String> {
    if !is_pack(path) || before.is_empty() {
        return Ok(text.as_bytes().to_vec());
    }
    // Whoever wrote the text can have put something inside too.
    let mut pack = Pack::read(text.as_bytes())?;
    for (name, bytes) in Pack::read(before)?.inside {
        if pack.get(&name).is_none() {
            pack.inside.push((name, bytes));
        }
    }
    pack.write()
}

/// The file on the disk that a place is inside of, and what that is called in there. Nothing is
/// inside of one that is on the disk itself.
pub fn outer(place: &Path) -> Option<(PathBuf, String)> {
    if place.exists() {
        return None;
    }
    let file = place.ancestors().skip(1).find(|it| it.is_file())?;
    if !file.to_str().is_some_and(is_pack) {
        return None;
    }
    let parts = place.strip_prefix(file).ok()?.iter().map(|it| it.to_str());
    Some((file.to_owned(), parts.collect::<Option<Vec<_>>>()?.join("/")))
}

fn wrong(why: String) -> io::Error {
    io::Error::other(why)
}

/// Reads a file, which can be inside of another one.
pub fn read(place: &Path) -> io::Result<Vec<u8>> {
    let Some((file, name)) = outer(place) else { return std::fs::read(place) };
    let files = Pack::read(&std::fs::read(file)?).map_err(wrong)?.inside;
    let found = files.into_iter().find(|it| it.0 == name);
    found.map(|it| it.1).ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// Writes a file, which can be inside of another one. That stays as it is otherwise.
pub fn write(place: &Path, bytes: &[u8]) -> io::Result<()> {
    let Some((file, name)) = outer(place) else { return write_file(place, bytes) };
    let mut pack = Pack::read(&std::fs::read(&file)?).map_err(wrong)?;
    put(&mut pack.inside, &name, bytes.to_vec());
    write_file(&file, &pack.write().map_err(wrong)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_a_text_with_everything_inside() {
        let text = "{\n  \"version\": 1,\n  \"rows\": [\"1 2\", \"} \\\" ,\"]\n}\n".to_owned();
        let mut pack = Pack { text: text.clone(), inside: Vec::new() };
        assert_eq!(pack.write().unwrap(), text.as_bytes());
        put(&mut pack.inside, "a.png", vec![1]);
        put(&mut pack.inside, "a.png", vec![251, 255, 1]);
        put(&mut pack.inside, "b.tiles", b"{\n  \"tile\": 16\n}\n".to_vec());
        let bytes = pack.write().unwrap();
        let written = std::str::from_utf8(&bytes).unwrap();
        let end = "\"} \\\" ,\"],\n  \"files\": {\n    \"a.png\": \"+/8B\",\n    \"b.tiles\": \
                   {\n      \"tile\": 16\n    }\n  }\n}\n";
        assert!(written.ends_with(end), "{written}");
        assert!(rune_json::parse_owned(written).is_ok());
        assert_eq!(Pack::read(&bytes).unwrap(), pack);
        assert_eq!(free_name(&pack.inside, "a.png"), "a-2.png");
        assert_eq!(free_name(&pack.inside, "b.png"), "b.png");

        assert_eq!(text_of("town.map", bytes.clone()).unwrap(), text);
        let other = with_text("town.map", &bytes, "{ }").unwrap();
        assert_eq!(Pack::read(&other).unwrap().inside, pack.inside);
        assert_eq!(with_text("town.map", &bytes, "{").unwrap_err(), "its text isn't a JSON object");
        assert_eq!(with_text("a.gs", b"x", "y").unwrap(), b"y");
        let folders = ["a/b/c.tiles", "a/b.map/tilesets/c.tiles", "c.tiles", "b.map/c.tiles"];
        assert_eq!(folders.map(folder_of), ["a/b", "a", "", ""]);
    }

    #[test]
    fn it_is_read_however_it_is_written() {
        let read = |text: &str| Pack::read(text.as_bytes());
        let text = |text: &str| read(text).unwrap().text;
        assert_eq!(text(r#"{"files": {"a": "AQ=="}, "b": 1}"#), r#"{"b": 1}"#);
        assert_eq!(
            text(r#"{"b": {"files": 1}, "files": {}, "c": 2 }"#),
            r#"{"b": {"files": 1}, "c": 2 }"#
        );
        assert_eq!(text(r#"{ "files": {} }"#), "{}\n");
        assert_eq!(read(r#"{"files": {"a\u0062": "AQ=="}}"#).unwrap().get("ab"), Some(&[1][..]));
        // Git can write other ends of lines.
        let windows =
            read("{\r\n  \"files\": {\r\n    \"a\": {\r\n      \"b\": 1\r\n    }\r\n  }\r\n}\r\n");
        assert_eq!(windows.unwrap().get("a"), Some(&b"{\r\n  \"b\": 1\r\n}\n"[..]));
        for other in ["", "[1]", "{ \"a\": 1 } 2", "{ \"a\" }", "{ \"a\": \"", "{ \"files\": 1"] {
            assert_eq!(text(other), other, "that is for others to complain about");
        }
        let wrong = read(r#"{"files": {"a.png": "?"}}"#).unwrap_err();
        assert_eq!(wrong, "`a.png` in it can't be read");
        let clash = read("{\n<<<<<<< HEAD\n  \"a\": 1\n").unwrap_err();
        assert_eq!(clash, "it has merge conflicts, which have to be resolved first");
        // For a while they were archives.
        let files = [("map.json".to_owned(), b"{ }".to_vec()), ("a".to_owned(), vec![1])];
        let older = Pack::read(&zip::write(&files).unwrap()).unwrap();
        assert_eq!((&*older.text, older.get("a")), ("{ }", Some(&[1][..])));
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
        assert_eq!(text_of("a.map", read(&map).unwrap()).unwrap(), "{}\n");
        assert_eq!(outer(&map), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
