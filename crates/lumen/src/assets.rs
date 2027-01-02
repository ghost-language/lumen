//! The files of a game, and the ones that it saves.

use crate::engine::Engine;
use crate::folders::{self, Sought};
use ghost_lang::fault::{Fault, Kind};
use ghost_lang::host::{Answer, Call, nearest};
use std::cell::RefCell;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::{Rc, Weak};

/// What a failure to read a file says, without the path, which the message has.
pub fn reason(why: &io::Error) -> String {
    match why.kind() {
        io::ErrorKind::NotFound => "there is no such file".to_owned(),
        io::ErrorKind::PermissionDenied => "this user can't read it".to_owned(),
        io::ErrorKind::IsADirectory => "it is a folder".to_owned(),
        _ => why.to_string(),
    }
}

/// The report of a file that could not be used. If there is one with nearly the same
/// name beside it, that is probably the one that was meant.
pub fn failure(call: &Call, index: usize, path: &Path, why: &str) -> Box<Fault> {
    let given = call.string(index).unwrap_or_default();
    let fault = call.fault_about(index, Kind::System, format!("can't load `{given}`: {why}"));
    if path.exists() {
        return Box::new(fault);
    }
    let folder = path.parent().unwrap_or(Path::new("."));
    let beside: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Box::new(match nearest(&name, beside.iter().map(String::as_str)) {
        Some(meant) => fault.with_help(format!("did you mean `{meant}`?")),
        None => fault.with_help(format!(
            "Lumen looked in {}; the paths of files are relative to the game's folder",
            folder.display()
        )),
    })
}

/// Whether two paths lead to the same file.
pub fn is_same(one: &Path, other: &Path) -> bool {
    one == other
        || one.file_name() == other.file_name()
            && matches!((one.canonicalize(), other.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// A path without the steps back in it, so that a file is the same one for everything that
/// names it.
pub fn tidy(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();
    for part in path.components() {
        let is_named = tidy.file_name().is_some();
        if part == Component::ParentDir && is_named {
            tidy.pop();
        } else {
            tidy.push(part);
        }
    }
    tidy
}

/// Remembers what was made from a file, for as long as something uses it.
pub fn remember<T>(known: &RefCell<Vec<(PathBuf, Weak<T>)>>, path: PathBuf, made: &Rc<T>) {
    let mut known = known.borrow_mut();
    known.retain(|(_, it)| it.strong_count() > 0);
    known.push((path, Rc::downgrade(made)));
}

/// What was made from a file and is still used.
pub fn made_from<T>(known: &RefCell<Vec<(PathBuf, Weak<T>)>>, path: &Path) -> Vec<Rc<T>> {
    let known = known.borrow();
    known.iter().filter(|(of, _)| is_same(of, path)).filter_map(|(_, it)| it.upgrade()).collect()
}

/// Where the file is that an argument names.
pub fn path(engine: &Engine, call: &Call, index: usize) -> Answer<PathBuf> {
    Ok(engine.folder.join(call.string(index)?))
}

/// The same for what can also be given by its name alone, as `folders.rs` has it.
pub fn found(engine: &Engine, call: &Call, index: usize, sought: &Sought) -> Answer<PathBuf> {
    let name = call.string(index)?;
    match folders::by_name(engine, sought, name) {
        Some(Ok(path)) => Ok(path),
        Some(Err(missing)) => {
            let (message, help) = missing.words(sought, name);
            Err(Box::new(call.fault_about(index, Kind::System, message).with_help(help)))
        }
        None => path(engine, call, index),
    }
}

/// Reads the file that an argument names.
pub fn read(engine: &Engine, call: &Call, index: usize) -> Answer<Vec<u8>> {
    let path = path(engine, call, index)?;
    read_from(call, index, &path)
}

/// Reads a file whose place is known, and that an argument named.
pub fn read_from(call: &Call, index: usize, path: &Path) -> Answer<Vec<u8>> {
    std::fs::read(path).map_err(|why| failure(call, index, path, &reason(&why)))
}

/// Whether a name can be that of a game's save folder.
pub fn is_identity(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(only)), None) if only == name)
        && !name.contains(['/', '\\', ':'])
}

/// The folder where this system keeps the files of programs.
fn data_folder() -> Result<PathBuf, String> {
    let home = || {
        std::env::home_dir()
            .filter(|home| !home.as_os_str().is_empty())
            .ok_or("this user has no home folder")
    };
    if cfg!(target_os = "windows") {
        if let Some(folder) = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty()) {
            return Ok(folder.into());
        }
        return Ok(home()?.join("AppData").join("Roaming"));
    }
    if cfg!(target_os = "macos") {
        return Ok(home()?.join("Library").join("Application Support"));
    }
    // One that is not absolute is to be ignored, by the rules of XDG.
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute())
    {
        Some(folder) => Ok(folder),
        None => Ok(home()?.join(".local").join("share")),
    }
}

/// The folder where this system keeps what can be made again.
pub fn cache_folder() -> Result<PathBuf, String> {
    let given =
        |name| std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    let home = || {
        std::env::home_dir()
            .filter(|home| !home.as_os_str().is_empty())
            .ok_or("this user has no home folder")
    };
    if cfg!(target_os = "windows") {
        return given("LOCALAPPDATA").ok_or_else(|| "`LOCALAPPDATA` is not set".to_owned());
    }
    if cfg!(target_os = "macos") {
        return Ok(home()?.join("Library").join("Caches"));
    }
    match given("XDG_CACHE_HOME") {
        Some(folder) => Ok(folder),
        None => Ok(home()?.join(".cache")),
    }
}

/// The folder where a game with an identity saves, which is made if it is missing.
pub fn save_folder(identity: &str) -> Result<PathBuf, String> {
    let folder = data_folder()?.join("lumen").join(identity);
    std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
    Ok(folder)
}

/// Goes from a folder to a file inside it, or `None` if the path leads out of it.
pub fn inside(folder: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = folder.to_owned();
    let mut depth = 0;
    for part in Path::new(relative).components() {
        match part {
            Component::Normal(name) => {
                path.push(name);
                depth += 1;
            }
            Component::ParentDir if depth > 0 => {
                path.pop();
                depth -= 1;
            }
            // A leading slash means the save folder.
            Component::CurDir | Component::RootDir => {}
            Component::ParentDir | Component::Prefix(_) => return None,
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_leads_out_of_the_save_folder() {
        let folder = Path::new("saves");
        for (path, expected) in [
            ("a.txt", Some("saves/a.txt")),
            ("a/../b.txt", Some("saves/b.txt")),
            ("./a/b", Some("saves/a/b")),
            ("/a", Some("saves/a")),
            ("", Some("saves")),
            ("..", None),
            ("a/../../b", None),
            ("../saves/a", None),
        ] {
            assert_eq!(inside(folder, path), expected.map(PathBuf::from), "{path}");
        }
    }

    #[test]
    fn an_identity_is_one_name() {
        assert!(is_identity("my game"));
        for wrong in ["", ".", "..", "a/b", "/a", "a/", "a\\b"] {
            assert!(!is_identity(wrong), "{wrong}");
        }
    }
}
