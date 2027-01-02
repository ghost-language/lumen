//! Notices which files of a game have been saved.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How long it takes at least until the files are looked at again.
const PAUSE: Duration = Duration::from_millis(80);

/// A folder with more files than this is probably not only a game.
const MOST: usize = 20_000;

/// When a file was saved, and how large it is.
type Stamp = (Option<SystemTime>, u64);

/// The files of a folder, being watched from another thread until this is gone.
///
/// Asking the system to tell of changes would need a library for each system. Looking at
/// the times of a few hundred files takes less than a millisecond.
pub struct Watch {
    changed: Receiver<Vec<PathBuf>>,
    /// The thread ends when nobody has this any more.
    _is_wanted: Arc<()>,
}

impl Watch {
    /// Starts watching a folder. Only what is saved after this is noticed.
    pub fn new(folder: &Path) -> Watch {
        let (tell, changed) = channel();
        let is_wanted = Arc::new(());
        let (folder, wanted) = (folder.to_owned(), Arc::downgrade(&is_wanted));
        let known = stamps(&folder);
        // Without a thread nothing is ever noticed, and the game runs as it would have.
        _ = thread::Builder::new().name("watch".to_owned()).spawn(move || {
            watch(&folder, known, &wanted, |files| tell.send(files).is_ok());
        });
        Watch { changed, _is_wanted: is_wanted }
    }

    /// What was saved since this was last asked.
    pub fn changed(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self.changed.try_iter().flatten().collect();
        files.sort();
        files.dedup();
        files
    }
}

fn watch(
    folder: &Path,
    mut known: HashMap<PathBuf, Stamp>,
    wanted: &Weak<()>,
    tell: impl Fn(Vec<PathBuf>) -> bool,
) {
    let mut before = known.clone();
    let mut pause = PAUSE;
    while wanted.strong_count() > 0 {
        thread::sleep(pause);
        let start = Instant::now();
        let now = stamps(folder);
        // One that has just been changed may still be being written, so it has to be the
        // same twice.
        let changed: Vec<PathBuf> = now
            .iter()
            .filter(|(path, stamp)| {
                known.get(*path) != Some(stamp) && before.get(*path) == Some(stamp)
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in &changed {
            known.insert(path.clone(), now[path]);
        }
        before = now;
        if !changed.is_empty() && !tell(changed) {
            return;
        }
        pause = PAUSE.max(start.elapsed() * 20);
    }
}

/// When everything in a folder was saved, but for what is hidden.
fn stamps(folder: &Path) -> HashMap<PathBuf, Stamp> {
    let mut found = HashMap::new();
    let library = crate::folders::left_out(folder).first().map(|it| folder.join(it));
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let is_hidden = entry.file_name().to_string_lossy().starts_with('.');
            let Ok(about) = entry.metadata() else { continue };
            let is_library = library.as_ref().is_some_and(|it| entry.path() == *it);
            if is_hidden || is_library || found.len() >= MOST {
                continue;
            }
            if about.is_dir() {
                folders.push(entry.path());
            } else {
                found.insert(entry.path(), (about.modified().ok(), about.len()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_noticed_once() {
        let folder = std::env::temp_dir().join(format!("lumen-watch-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("maps")).unwrap();
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let save = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        save("main.gs", "one");
        let watch = Watch::new(&folder);
        save("main.gs", "another");
        save("maps/new.json", "{}");
        save(".git/index", "not of the game");
        let (start, mut found) = (Instant::now(), Vec::new());
        while found.len() < 2 && start.elapsed() < Duration::from_secs(10) {
            found.extend(watch.changed());
            thread::sleep(Duration::from_millis(10));
        }
        found.sort();
        assert_eq!(found, [folder.join("main.gs"), folder.join("maps/new.json")]);
        thread::sleep(PAUSE * 4);
        assert!(watch.changed().is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
