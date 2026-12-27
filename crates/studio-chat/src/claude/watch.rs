//! Finds out which files a command has changed. Nobody can tell from a command what it does, so
//! all files of the game are read before it runs, and compared with what is there after it.

use crate::hands::Edits;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How large a file can be of which it is kept what was in it, and all of them.
const LARGEST: u64 = 8_000_000;
const ALL: u64 = 128_000_000;
/// How many files are looked at.
const MOST: usize = 20_000;
/// Folders that are full of what others have made.
const NOT_OURS: [&str; 2] = ["node_modules", "target"];

struct Seen {
    size: u64,
    changed: Option<SystemTime>,
    /// What was in it, unless it is too large.
    bytes: Option<Vec<u8>>,
}

/// What the files of a game were.
pub struct Watch {
    game: PathBuf,
    seen: BTreeMap<String, Seen>,
    /// The commands that run now.
    running: Vec<String>,
}

impl Watch {
    pub fn new(game: &Path) -> Watch {
        Watch { game: game.to_owned(), seen: BTreeMap::new(), running: Vec::new() }
    }

    /// A command is about to run.
    pub fn begin(&mut self, id: &str) {
        // What was changed since the last one was noted by whoever did it.
        if self.running.is_empty() {
            self.look(&mut |_, _| {});
        }
        self.running.push(id.to_owned());
    }

    /// It only begins now, if it is the only one.
    pub fn renew(&mut self, id: &str) {
        if self.running == [id] {
            self.look(&mut |_, _| {});
        }
    }

    /// One may have ended. Notes what is different, and answers whether it was one.
    pub fn end(&mut self, id: &str, edits: &mut Edits) -> bool {
        let is_one = self.running.iter().any(|it| it == id);
        if is_one {
            self.look(&mut |path, before| edits.note(path, before));
            self.running.retain(|it| it != id);
        }
        is_one
    }

    /// All of them have ended.
    pub fn end_all(&mut self, edits: &mut Edits) {
        if let Some(last) = self.running.pop() {
            self.running = vec![last.clone()];
            self.end(&last, edits);
        }
    }

    /// Reads what is new, and tells what was there before.
    fn look(&mut self, tell: &mut dyn FnMut(&str, Option<Vec<u8>>)) {
        let mut left = ALL;
        let mut old = std::mem::take(&mut self.seen);
        for (path, size, changed) in files(&self.game) {
            let is_kept = size <= LARGEST && size <= left;
            if is_kept {
                left -= size;
            }
            let before = old.remove(&path);
            if let Some(same) =
                before.as_ref().filter(|it| (it.size, it.changed) == (size, changed))
                && (same.bytes.is_some() || !is_kept)
            {
                self.seen.extend(before.map(|it| (path, it)));
                continue;
            }
            let bytes = is_kept.then(|| fs::read(self.game.join(&path)).ok()).flatten();
            match before {
                // It was only touched, or nobody knows what was in it.
                Some(Seen { bytes: was, .. }) if was.is_none() || was == bytes => {}
                Some(Seen { bytes: was, .. }) => tell(&path, was),
                None => tell(&path, None),
            }
            self.seen.insert(path, Seen { size, changed, bytes });
        }
        for (path, it) in old {
            if it.bytes.is_some() {
                tell(&path, it.bytes);
            }
        }
    }
}

/// The files of a game, with how large they are and when they were changed. What is hidden isn't
/// a part of it.
fn files(game: &Path) -> Vec<(String, u64, Option<SystemTime>)> {
    let mut found = Vec::new();
    let mut folders = vec![(game.to_owned(), String::new())];
    while let Some((folder, before)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            // A link isn't followed, as it may lead back to where it is.
            let Ok(about) = entry.metadata() else { continue };
            if name.starts_with('.') || found.len() >= MOST {
                continue;
            }
            let path = format!("{before}{name}");
            if about.is_file() {
                found.push((path, about.len(), about.modified().ok()));
            } else if about.is_dir() && !NOT_OURS.contains(&&*name) {
                folders.push((entry.path(), format!("{path}/")));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_command_changed_can_be_undone() {
        let game = std::env::temp_dir().join(format!("lumen-watched-{}", std::process::id()));
        _ = fs::remove_dir_all(&game);
        fs::create_dir_all(game.join("src")).unwrap();
        for (path, text) in [("main.gs", "one"), ("src/a.gs", "a"), ("same.gs", "same")] {
            fs::write(game.join(path), text).unwrap();
        }
        let (mut watch, mut edits) = (Watch::new(&game), Edits::default());
        edits.begin(3);
        watch.begin("c1");
        fs::write(game.join("main.gs"), "two, and more").unwrap();
        fs::remove_dir_all(game.join("src")).unwrap();
        fs::write(game.join("new.gs"), "new").unwrap();
        assert!(!watch.end("c0", &mut edits));
        assert!(watch.end("c1", &mut edits));

        let open: Vec<_> = edits.open().map(|it| (it.0.to_owned(), it.1.is_some())).collect();
        let named = |path: &str, was: bool| (path.to_owned(), was);
        assert_eq!(open, [named("main.gs", true), named("new.gs", false), named("src/a.gs", true)]);

        // What somebody changes between two commands isn't of either.
        fs::write(game.join("same.gs"), "by hand").unwrap();
        watch.begin("c2");
        watch.end_all(&mut edits);
        assert_eq!(edits.open().count(), 3);

        edits.restore(&game, 3).unwrap();
        assert_eq!(fs::read_to_string(game.join("main.gs")).unwrap(), "one");
        assert_eq!(fs::read_to_string(game.join("src/a.gs")).unwrap(), "a");
        assert!(!game.join("new.gs").exists());
        fs::remove_dir_all(&game).unwrap();
    }
}
