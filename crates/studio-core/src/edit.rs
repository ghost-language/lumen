//! Writes other values into a program, and leaves the rest of it as somebody wrote it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::Path;

use crate::pack;

/// A piece of a file that is to be written differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The file, with `/` between the parts of its path.
    pub file: String,
    /// Where the piece is, in bytes.
    pub range: Range<usize>,
    /// What is there now.
    pub old: String,
    /// What is to be there.
    pub new: String,
}

impl Edit {
    /// Where something in the same file is after this.
    pub fn moved(&self, file: &str, at: &Range<usize>) -> Range<usize> {
        if self.file != file || at.start < self.range.end {
            return at.clone();
        }
        let by = |end: usize| end - self.old.len() + self.new.len();
        by(at.start)..by(at.end)
    }
}

/// Makes some edits to the files of a game. If one of them isn't as it was, none is made.
pub fn write_edits(folder: &Path, edits: &[Edit]) -> Result<(), String> {
    let mut files: BTreeMap<&str, Vec<&Edit>> = BTreeMap::new();
    for edit in edits {
        files.entry(&edit.file).or_default().push(edit);
    }
    let mut written = Vec::new();
    for (file, mut edits) in files {
        let path = folder.join(file);
        let wrong = |why: String| format!("can't read `{file}`: {why}");
        let before = fs::read(&path).map_err(|why| wrong(why.to_string()))?;
        let mut text = pack::text_of(file, before.clone()).map_err(wrong)?;
        // The last goes first, so that the others stay where they are.
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.range.start));
        for edit in edits {
            if text.get(edit.range.clone()) != Some(&*edit.old) {
                return Err(format!("`{file}` has changed on disk, so nothing was written"));
            }
            text.replace_range(edit.range.clone(), &edit.new);
        }
        written.push((file, path, pack::with_text(file, &before, &text)?));
    }
    for (file, path, bytes) in written {
        write_file(&path, &bytes).map_err(|why| format!("can't write `{file}`: {why}"))?;
    }
    Ok(())
}

/// Writes a file beside the old one and puts it in its place, so that it is never half there.
/// There doesn't have to be an old one, nor its folder.
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // A link stays one, and what it leads to is written.
    let old = path.canonicalize().ok();
    let path = old.as_deref().unwrap_or(path);
    if let Some(folder) = path.parent().filter(|it| !it.exists()) {
        fs::create_dir_all(folder)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".part{}", std::process::id()));
    let part = Path::new(&part);
    let keep = || match &old {
        Some(old) => fs::set_permissions(part, fs::metadata(old)?.permissions()),
        None => Ok(()),
    };
    let written =
        fs::write(part, bytes).and_then(|()| keep()).and_then(|()| fs::rename(part, path));
    if written.is_err() {
        // There is nothing more to be done if that fails too.
        _ = fs::remove_file(part);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(file: &str, range: Range<usize>, old: &str, new: &str) -> Edit {
        Edit { file: file.into(), range, old: old.into(), new: new.into() }
    }

    #[test]
    fn writes_only_the_values_and_only_if_all_are_there() {
        let folder = std::env::temp_dir().join(format!("lumen-edit-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
        fs::write(folder.join("a.gs"), "let x = 1; // one\r\nlet y = \"é\";").unwrap();
        fs::write(folder.join("b.gs"), "let z = 2;").unwrap();

        let edits = [edit("a.gs", 8..9, "1", "100"), edit("a.gs", 27..31, "\"é\"", "\"e\"")];
        write_edits(&folder, &edits).unwrap();
        assert_eq!(read("a.gs"), "let x = 100; // one\r\nlet y = \"e\";");
        assert_eq!(edits[0].moved("a.gs", &(27..31)), 29..33);
        assert_eq!(edits[0].moved("a.gs", &(2..3)), 2..3);
        assert_eq!(edits[0].moved("b.gs", &(27..31)), 27..31);

        let edits = [edit("b.gs", 8..9, "2", "3"), edit("a.gs", 8..9, "7", "8")];
        let why = write_edits(&folder, &edits).unwrap_err();
        assert_eq!(why, "`a.gs` has changed on disk, so nothing was written");
        assert_eq!(read("b.gs"), "let z = 2;");
        assert!(write_edits(&folder, &[edit("c.gs", 0..1, "", "")]).is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2, "nothing is left beside them");
        fs::remove_dir_all(&folder).unwrap();
    }
}
