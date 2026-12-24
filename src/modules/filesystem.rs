//! `lumen:filesystem`: what a game saves, in a folder that is all its own, and what it
//! came with.

use crate::assets;
use crate::bind::{self, Bound};
use crate::engine::Engine;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Module, Value};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn save_folder(engine: &Engine, call: &Call) -> Answer<PathBuf> {
    assets::save_folder(&engine.identity.borrow()).or_else(|why| bind::failed(call, why))
}

/// The path in the save folder that the first argument names, or the folder itself.
pub fn save_path(engine: &Engine, call: &Call) -> Answer<PathBuf> {
    let folder = save_folder(engine, call)?;
    let given = if call.count() == 0 { "" } else { call.string(0)? };
    assets::inside(&folder, given).ok_or_else(|| {
        let fault = call.fault_about(0, Kind::Value, format!("can't reach `{given}`"));
        Box::new(
            fault.with_help("a game saves in a folder of its own, and `..` can't lead out of it"),
        )
    })
}

/// Makes the folder that a file goes into.
pub fn make_room(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), std::fs::create_dir_all)
}

fn write(is_appending: bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<()> {
    move |engine, call| {
        let path = save_path(engine, call)?;
        let text = call.string(1)?.as_bytes();
        let done = make_room(&path).and_then(|()| {
            if is_appending {
                return std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)?
                    .write_all(text);
            }
            // Losing power halfway through must not cost the player the last save.
            let mut name = path.file_name().unwrap_or_default().to_owned();
            name.push(".part");
            let part = path.with_file_name(name);
            std::fs::write(&part, text)?;
            std::fs::rename(&part, &path).inspect_err(|_| _ = std::fs::remove_file(&part))
        });
        done.or_else(|why| bind::failed(call, assets::reason(&why)))
    }
}

/// What was there, or nothing if nothing was.
fn if_there<T>(call: &Call, done: io::Result<T>) -> Answer<Option<T>> {
    match done {
        Ok(done) => Ok(Some(done)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => bind::failed(call, assets::reason(&why)),
    }
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("filesystem"))
        .function("setIdentity", 1, |engine, call| {
            let name = call.string(0)?;
            if !assets::is_identity(name) {
                let help = "it names one folder, so it can't be empty or a path";
                return bind::wrong(
                    call,
                    0,
                    format!("can't use `{name}` for the folder that the game saves in"),
                    help,
                );
            }
            name.clone_into(&mut engine.identity.borrow_mut());
            Ok(())
        })
        .function("getSaveDirectory", 0, |engine, call| {
            Ok(save_folder(engine, call)?.to_string_lossy().into_owned())
        })
        .function("write", 2, write(false))
        .function("append", 2, write(true))
        .function("read", 1, |engine, call| {
            let path = save_path(engine, call)?;
            Ok(if_there(call, std::fs::read(path))?.map(text))
        })
        .function("exists", 1, |engine, call| Ok(save_path(engine, call)?.exists()))
        .function("remove", 1, |engine, call| {
            let path = save_path(engine, call)?;
            if path == save_folder(engine, call)? {
                return bind::wrong(
                    call,
                    0,
                    "can't remove the folder that the game saves in",
                    "name a file inside it",
                );
            }
            // As with a file, a folder has to be empty.
            let done =
                if path.is_dir() { std::fs::remove_dir(path) } else { std::fs::remove_file(path) };
            if_there(call, done).map(|_| ())
        })
        .function("getDirectoryItems", 0..=1, |engine, call| {
            let path = save_path(engine, call)?;
            let Some(items) = if_there(call, std::fs::read_dir(path))? else {
                return Ok(Value::List(Vec::new()));
            };
            let mut names: Vec<String> = items
                .flatten()
                .map(|item| item.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            Ok(bind::list(names))
        })
        .function("createDirectory", 1, |engine, call| {
            let path = save_path(engine, call)?;
            std::fs::create_dir_all(path).or_else(|why| bind::failed(call, assets::reason(&why)))
        })
        .function("readAsset", 1, |engine, call| Ok(text(assets::read(engine, call, 0)?)))
        .done()
}
