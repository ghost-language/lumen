//! Games as one file: a `.lumen` archive, which is a zip, or a program that has one at
//! its end.

use crate::players::System;
use crate::{assets, mach, resource};
use rune_deflate::{compress_raw, crc32, decompress_raw_limit};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

/// The file that a game starts with.
pub const ENTRY: &str = "main.gs";

/// How the names of archives end.
pub const EXTENSION: &str = "lumen";

/// The last bytes of a program with a game in it, but for the signature on a Mac. Before
/// them is where the game begins, in eight bytes.
const MAGIC: &[u8; 8] = b"LUMENPKG";
const TRAILER: usize = 16;

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END_SIZE: usize = 22;

/// The first of January 1980, because an archive should only depend on what is in it.
const DATE: u16 = 0x21;

/// Version 2.0 of the format, for deflate.
const VERSION: u16 = 20;

/// Why a game for the Mac isn't made elsewhere.
pub const ONLY_ON_A_MAC: &str = "a game for macOS can only be built on a Mac, which has to sign it";

/// What is said of something that was told not to go on.
pub const STOPPED: &str = "it was stopped";

/// How far something has come that takes a moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The files of the game are packed. This many bytes are done, and this one is next.
    Pack {
        /// The bytes that are packed.
        done: u64,
        /// The bytes of the whole game.
        all: u64,
        /// The file, as it is named in the game.
        file: String,
    },
    /// What was made is written.
    Write {
        /// The bytes that are written.
        done: u64,
        /// The bytes that there are.
        all: u64,
    },
    /// A Mac signs it, and doesn't say how far it is.
    Sign,
}

/// Is told how far it has come, and answers whether it is to go on.
pub type Hear<'a> = &'a mut dyn FnMut(Step) -> bool;

const DAMAGED: &str = "it is damaged, or not a game";

/// Whether a path names an archive.
pub fn is_archive(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

/// Writes the game in a folder to an archive.
pub fn package(folder: &Path, target: &Path) -> Result<(), String> {
    let hear: Hear = &mut |_| true;
    let archive = pack(folder, target, hear)?;
    write(&archive, target, hear)
}

/// Writes a game that runs without Lumen, as `write_game` does with the game of a folder.
pub fn build(folder: &Path, target: &Path, player: &Path) -> Result<(), String> {
    let hear: Hear = &mut |_| true;
    let archive = pack(folder, target, hear)?;
    write_game(&archive, target, player, hear)
}

/// Writes what was packed to an archive.
pub fn write(archive: &[u8], target: &Path, hear: Hear) -> Result<(), String> {
    place(target, |part| {
        let mut writing = Writing { done: 0, all: archive.len() as u64, hear };
        writing.write(part, archive, false)
    })
}

/// Writes a game that runs without Lumen: a copy of `player`, which is the Lumen for the system
/// that the game is for, with a packed game in it. For a Mac, a name that ends with `.app` makes
/// an app of it, which opens without a terminal beside it.
pub fn write_game(archive: &[u8], target: &Path, player: &Path, hear: Hear) -> Result<(), String> {
    if let (Ok(program), Ok(target)) = (player.canonicalize(), target.canonicalize())
        && program == target
    {
        return Err("can't build a game over Lumen itself; name another file with `-o`".to_owned());
    }
    let mut bytes = std::fs::read(player)
        .map_err(|why| format!("can't read Lumen itself, `{}`: {why}", player.display()))?;
    let system = System::of(&bytes)
        .ok_or_else(|| format!("`{}` isn't Lumen for any system", player.display()))?;
    if system == System::Mac && !cfg!(target_os = "macos") {
        return Err(ONLY_ON_A_MAC.to_owned());
    }
    let is_app = system == System::Mac
        && target.extension().is_some_and(|it| it.eq_ignore_ascii_case("app"));
    if is_app && !can_be_app(target) {
        return Err(cant_write(target, "there is something else with that name"));
    }
    if !is_app {
        mach::keep_own(&mut bytes);
        fuse(&mut bytes, archive)?;
        no_terminal(&mut bytes);
    }
    place(target, |part| {
        let all = bytes.len() + if is_app { archive.len() } else { 0 };
        let mut writing = Writing { done: 0, all: all as u64, hear };
        if is_app {
            write_app(part, &bytes, archive, &mut writing)?;
        } else {
            writing.write(part, &bytes, true)?;
        }
        if system != System::Mac {
            return Ok(());
        }
        if !(writing.hear)(Step::Sign) {
            return Err(STOPPED.to_owned());
        }
        sign(part)
    })
}

fn cant_write(target: &Path, why: impl std::fmt::Display) -> String {
    format!("can't write `{}`: {why}", target.display())
}

/// Has something made beside where it goes, and puts it there once it is whole. So what was there
/// before is only gone when there is something in its place.
fn place(target: &Path, make: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let name = target.file_name().ok_or_else(|| cant_write(target, "it has no name"))?;
    let hidden = format!(".{}.{}", name.to_string_lossy(), std::process::id());
    let folder = target.with_file_name(hidden);
    // The signature of a program has its name in it, so it is made with the one it will have.
    let part = folder.join(name);
    let put = || {
        if part.is_dir() && target.is_dir() {
            std::fs::remove_dir_all(target)?;
        }
        std::fs::rename(&part, target)
    };
    let done = std::fs::create_dir_all(&folder)
        .map_err(|why| cant_write(target, why))
        .and_then(|()| make(&part))
        .and_then(|()| put().map_err(|why| cant_write(target, why)));
    _ = std::fs::remove_dir_all(&folder);
    done
}

/// Writes files one after the other, and says how much of them all is written.
struct Writing<'a> {
    done: u64,
    all: u64,
    hear: Hear<'a>,
}

impl Writing<'_> {
    fn write(&mut self, target: &Path, bytes: &[u8], is_program: bool) -> Result<(), String> {
        const PIECE: usize = 1 << 18;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if is_program {
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
        }
        #[cfg(not(unix))]
        let _ = is_program;
        let failed = |why: io::Error| cant_write(target, why);
        let mut file = options.open(target).map_err(failed)?;
        for piece in bytes.chunks(PIECE) {
            if !(self.hear)(Step::Write { done: self.done, all: self.all }) {
                return Err(STOPPED.to_owned());
            }
            file.write_all(piece).map_err(failed)?;
            self.done += piece.len() as u64;
        }
        Ok(())
    }
}

/// Has Windows open no terminal beside the game. A program says that it wants one where it says
/// what it needs to run.
fn no_terminal(program: &mut [u8]) {
    const WITH_WINDOWS: u16 = 2;
    const WITH_TERMINAL: u16 = 3;
    if !program.starts_with(b"MZ") {
        return;
    }
    let Some(start) = program.get(60..64) else { return };
    let start = u32::from_le_bytes(start.try_into().expect("it is four bytes")) as usize;
    let place = start + 24 + 68;
    if program.get(start..start + 4) == Some(b"PE\0\0")
        && program.get(place..place + 2) == Some(&WITH_TERMINAL.to_le_bytes())
    {
        program[place..place + 2].copy_from_slice(&WITH_WINDOWS.to_le_bytes());
    }
}

/// Where the game is in an app for a Mac, seen from its program. It isn't a part of the program,
/// because one for every Mac is two programs, which would each have the game in it.
const IN_APP: &str = "../Resources/game.lumen";

/// What the name that a Mac keeps a game under begins with.
const GAMES: &str = "game.lumen.";

/// Whether an app can have this place. Only a game is replaced by one.
fn can_be_app(target: &Path) -> bool {
    let about = target.join("Contents/Info.plist");
    let about = std::fs::read_to_string(about).unwrap_or_default();
    !target.exists() || about.contains(&format!("<string>{GAMES}"))
}

/// Writes what a Mac takes for an app: a folder with the program, the game and a page about it.
fn write_app(
    target: &Path,
    program: &[u8],
    archive: &[u8],
    writing: &mut Writing,
) -> Result<(), String> {
    let inside = target.join("Contents");
    let name = target.file_stem().unwrap_or_default().to_string_lossy();
    let programs = inside.join("MacOS");
    let make = || {
        std::fs::create_dir_all(&programs)?;
        std::fs::create_dir_all(inside.join("Resources"))?;
        std::fs::write(inside.join("Info.plist"), about_app(&name))
    };
    make().map_err(|why| cant_write(target, why))?;
    writing.write(&programs.join(IN_APP), archive, false)?;
    writing.write(&programs.join(&*name), program, true)
}

/// What a Mac wants to know of an app.
fn about_app(name: &str) -> String {
    let written = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    // Only these may be in the name that the system keeps it under.
    let plain: String =
        name.chars().map(|it| if it.is_ascii_alphanumeric() { it } else { '-' }).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>{written}</string>
  <key>CFBundleExecutable</key>
  <string>{written}</string>
  <key>CFBundleIdentifier</key>
  <string>{GAMES}{plain}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.games</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
"#
    )
}

/// Puts a game into a program, in place of the one that it may have already.
fn fuse(bytes: &mut Vec<u8>, archive: &[u8]) -> Result<(), String> {
    let old = fused_at(bytes)?;
    mach::unsign(bytes)?;
    if let Some(start) = old {
        bytes.truncate(start);
    }
    let start = bytes.len() as u64;
    bytes.extend_from_slice(archive);
    if !mach::is(bytes) {
        bytes.extend_from_slice(&start.to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        return Ok(());
    }
    // The signature comes right behind this, without a gap.
    bytes.resize((bytes.len() + TRAILER).next_multiple_of(mach::STEP) - TRAILER, 0);
    bytes.extend_from_slice(&start.to_le_bytes());
    bytes.extend_from_slice(MAGIC);
    mach::cover(bytes)
}

/// A Mac only runs what is signed, and Lumen's own signature isn't one for the game too.
fn sign(target: &Path) -> Result<(), String> {
    let done = std::process::Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(target)
        .output();
    let why = match done {
        Ok(output) if output.status.success() => return Ok(()),
        Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        Err(why) => format!("{why}; `codesign` comes with the command line tools of Xcode"),
    };
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    Err(format!("can't sign `{name}`, and a Mac doesn't run it without that: {why}"))
}

/// Where a program ends, but for its signature.
fn end_of(program: &[u8]) -> usize {
    mach::signature(program).unwrap_or(program.len()).min(program.len())
}

/// Where the game in a program begins, if it has one.
fn fused_at(program: &[u8]) -> Result<Option<usize>, String> {
    let program = &program[..end_of(program)];
    let Some(end) = program.len().checked_sub(TRAILER) else {
        return Ok(None);
    };
    let (start, magic) = program[end..].split_at(8);
    if magic != MAGIC {
        return Ok(None);
    }
    let start = u64::from_le_bytes(start.try_into().expect("it is eight bytes"));
    match usize::try_from(start) {
        Ok(start) if start < end => Ok(Some(start)),
        _ => Err(DAMAGED.to_owned()),
    }
}

/// Whether a file is a game that was made here: an archive, or a program with one in it.
pub fn is_game(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let is_main = |name: &str| name == ENTRY;
    let is_archive = is_zip(&bytes) && read_zip(&bytes, is_main).is_ok_and(|it| !it.is_empty());
    is_archive || matches!(fused_at(&bytes), Ok(Some(_)))
}

/// Unpacks the game that this program has in it or beside it, and says where to.
pub fn unpack_own() -> Result<Option<PathBuf>, String> {
    if cfg!(target_os = "macos")
        && let Ok(program) = std::env::current_exe()
        && let Some(game) = program.parent().map(|it| it.join(IN_APP)).filter(|it| it.is_file())
    {
        return unpack_file(&game).map(Some);
    }
    let read = || {
        let mut file = std::fs::File::open(std::env::current_exe()?)?;
        // Most programs have none, and Lumen need not be read for that.
        let mut head = vec![0; 32];
        io::Read::read_exact(&mut file, &mut head)?;
        head.resize(mach::head(&head).max(32), 0);
        io::Read::read_exact(&mut file, &mut head[32..])?;
        let end = match mach::signature(&head) {
            Some(end) => end as u64,
            None => file.metadata()?.len(),
        };
        let mut magic = [0; MAGIC.len()];
        io::Seek::seek(&mut file, io::SeekFrom::Start(end.saturating_sub(MAGIC.len() as u64)))?;
        io::Read::read_exact(&mut file, &mut magic)?;
        if &magic != MAGIC {
            return Ok(None);
        }
        std::fs::read(std::env::current_exe()?).map(Some)
    };
    let Some(program) = read().map_err(|why: io::Error| why.to_string())? else {
        return Ok(None);
    };
    let Some(start) = fused_at(&program)? else {
        return Ok(None);
    };
    unpack(&program[start..end_of(&program) - TRAILER]).map(Some)
}

/// Unpacks an archive, and says where to.
pub fn unpack_file(path: &Path) -> Result<PathBuf, String> {
    unpack(&std::fs::read(path).map_err(|why| assets::reason(&why))?)
}

/// Unpacks an archive into a new folder, for whoever wants to change the game in it.
pub fn extract(path: &Path, folder: &Path) -> Result<(), String> {
    let archive = std::fs::read(path).map_err(|why| assets::reason(&why))?;
    if read_zip(&archive, |name| name == ENTRY)?.is_empty() {
        return Err(format!("there is no `{ENTRY}` in it, which is where a game starts"));
    }
    if folder.exists() {
        return Err(format!("`{}` already exists", folder.display()));
    }
    // It only gets its name once it is whole.
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let part = folder.with_file_name(format!(".{name}.{}", std::process::id()));
    let done = write_all(&archive, &part).and_then(|()| {
        std::fs::rename(&part, folder)
            .map_err(|why| format!("can't create `{}`: {why}", folder.display()))
    });
    if done.is_err() {
        _ = std::fs::remove_dir_all(&part);
    }
    done
}

/// Unpacks a game into a folder named for what is in it, so that this is done once.
fn unpack(archive: &[u8]) -> Result<PathBuf, String> {
    let games = assets::cache_folder()?.join("lumen").join("games");
    unpack_into(archive, &games)
}

fn unpack_into(archive: &[u8], games: &Path) -> Result<PathBuf, String> {
    let name = &rune_sha::hex_lower(&rune_sha::sha256(archive))[..32];
    let folder = games.join(name);
    if folder.is_dir() {
        return Ok(folder);
    }
    // Two of them may start at once, or this one may be stopped halfway through. So
    // it only gets its name once it is whole.
    let part = games.join(format!("{name}.{}", std::process::id()));
    let done = write_all(archive, &part).and_then(|()| match std::fs::rename(&part, &folder) {
        Err(why) if !folder.is_dir() => Err(why.to_string()),
        _ => Ok(()),
    });
    // After a success it is gone, unless another was faster.
    _ = std::fs::remove_dir_all(&part);
    done.map(|()| folder)
}

fn write_all(archive: &[u8], folder: &Path) -> Result<(), String> {
    let text = |why: io::Error| why.to_string();
    std::fs::create_dir_all(folder).map_err(text)?;
    for (name, bytes) in read_zip(archive, |_| true)? {
        let is_safe =
            Path::new(&name).components().all(|part| matches!(part, Component::Normal(_)));
        if !is_safe || name.contains(['\\', ':']) {
            return Err(format!("it has a file that would be put outside of its folder, `{name}`"));
        }
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(folder)).map_err(text)?;
        std::fs::write(path, bytes).map_err(text)?;
    }
    Ok(())
}

/// Every file in a folder and the ones inside it, except what is being made of them and what is
/// hidden: a game that is given to others shouldn't have the whole history in `.git` in it.
fn files(folder: &Path, target: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    let target = target.and_then(|it| std::path::absolute(it).ok());
    let mut files = Vec::new();
    let left_out: Vec<PathBuf> =
        crate::folders::left_out(folder).iter().map(|it| folder.join(it)).collect();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let failed =
            |why: io::Error| format!("can't read `{}`: {}", folder.display(), assets::reason(&why));
        for entry in std::fs::read_dir(&folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let path = entry.path();
            let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");
            let is_target = target.is_some() && std::path::absolute(&path).ok() == target;
            if is_hidden || is_target || left_out.contains(&path) {
                continue;
            }
            if entry.file_type().map_err(failed)?.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// How many files the game in a folder has, and how many bytes.
pub fn measure(folder: &Path) -> Result<(usize, u64), String> {
    let files = files(folder, None)?;
    Ok((files.len(), files.iter().map(|it| size_of(it)).sum()))
}

fn size_of(file: &Path) -> u64 {
    file.metadata().map_or(0, |it| it.len())
}

/// Packs the game in a folder. What is to be made of it isn't a part of it, if it goes there.
pub fn pack(folder: &Path, target: &Path, hear: Hear) -> Result<Vec<u8>, String> {
    if !folder.join(ENTRY).is_file() {
        return Err(format!(
            "there is no `{ENTRY}` in `{}`, which is where a game starts",
            folder.display()
        ));
    }
    let files = files(folder, Some(target))?;
    let all = files.iter().map(|it| size_of(it)).sum();
    let (mut zip, mut done) = (Zipping::default(), 0);
    let too_large = || "a game can't have more than 4 GB or 65,535 files".to_owned();
    for path in files {
        let parts = path.strip_prefix(folder).expect("it is in there").iter();
        let name: Vec<_> = parts.map(|part| part.to_string_lossy()).collect();
        let name = name.join("/");
        if !hear(Step::Pack { done, all, file: name.clone() }) {
            return Err(STOPPED.to_owned());
        }
        let bytes = std::fs::read(&path)
            .map_err(|why| format!("can't read `{}`: {}", path.display(), assets::reason(&why)))?;
        // The layers of drawings and pictures to draw from are nobody's business.
        let less = resource::for_players(&name, &bytes);
        zip.add(&name, less.as_ref().unwrap_or(&bytes)).ok_or_else(too_large)?;
        done += bytes.len() as u64;
    }
    zip.end().ok_or_else(too_large)
}

/// Writes a zip, or `None` if it would need the larger kind.
pub fn write_zip(files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let mut zip = Zipping::default();
    for (name, bytes) in files {
        zip.add(name, bytes)?;
    }
    zip.end()
}

/// A zip that files are added to.
#[derive(Default)]
struct Zipping {
    out: Vec<u8>,
    central: Vec<u8>,
    count: usize,
}

impl Zipping {
    fn add(&mut self, name: &str, bytes: &[u8]) -> Option<()> {
        let Zipping { out, central, count } = self;
        let offset = u32::try_from(out.len()).ok()?;
        let packed = compress_raw(bytes, 6);
        // Pictures and music are as small as they get already.
        let (method, packed) =
            if packed.len() < bytes.len() { (8_u16, &packed[..]) } else { (0, bytes) };
        let mut about = Vec::new();
        for number in [VERSION, 1 << 11, method, 0, DATE] {
            about.extend(number.to_le_bytes());
        }
        let sizes = [packed.len(), bytes.len()];
        about.extend(crc32(bytes).to_le_bytes());
        for size in sizes {
            about.extend(u32::try_from(size).ok()?.to_le_bytes());
        }
        about.extend(u16::try_from(name.len()).ok()?.to_le_bytes());
        about.extend([0; 2]);

        out.extend(LOCAL.to_le_bytes());
        out.extend(&about);
        out.extend(name.as_bytes());
        out.extend(packed);
        central.extend(CENTRAL.to_le_bytes());
        central.extend(VERSION.to_le_bytes());
        central.extend(&about);
        central.extend([0; 10]);
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
        *count += 1;
        Some(())
    }

    fn end(self) -> Option<Vec<u8>> {
        let Zipping { mut out, central, count } = self;
        let start = u32::try_from(out.len()).ok()?;
        let size = u32::try_from(central.len()).ok()?;
        let count = u16::try_from(count).ok()?.to_le_bytes();
        out.extend(central);
        out.extend(END.to_le_bytes());
        out.extend([0; 4]);
        out.extend(count);
        out.extend(count);
        out.extend(size.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0; 2]);
        Some(out)
    }
}

/// Reads numbers from a zip, which may be damaged anywhere.
#[derive(Clone, Copy)]
struct Zip<'a>(&'a [u8]);

impl<'a> Zip<'a> {
    fn bytes(self, at: usize, count: usize) -> Result<&'a [u8], String> {
        at.checked_add(count).and_then(|end| self.0.get(at..end)).ok_or_else(|| DAMAGED.to_owned())
    }

    fn short(self, at: usize) -> Result<usize, String> {
        Ok(usize::from(u16::from_le_bytes(self.bytes(at, 2)?.try_into().expect("it is two bytes"))))
    }

    fn long(self, at: usize) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.bytes(at, 4)?.try_into().expect("it is four bytes")))
    }
}

/// Whether some bytes begin as a zip does.
pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(&LOCAL.to_le_bytes())
}

/// The files in a zip whose names are wanted.
pub fn read_zip(
    archive: &[u8],
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let zip = Zip(archive);
    // A comment may follow the end, so it has to be looked for.
    let last = archive.len().checked_sub(END_SIZE).ok_or(DAMAGED)?;
    let first = last.saturating_sub(usize::from(u16::MAX));
    let end = (first..=last).rev().find(|at| zip.long(*at) == Ok(END)).ok_or(DAMAGED)?;
    let mut at = zip.long(end + 16)? as usize;
    let mut files = Vec::new();
    for _ in 0..zip.short(end + 10)? {
        if zip.long(at)? != CENTRAL {
            return Err(DAMAGED.to_owned());
        }
        let method = zip.short(at + 10)?;
        let (sum, packed, size) =
            (zip.long(at + 16)?, zip.long(at + 20)? as usize, zip.long(at + 24)? as usize);
        let name_length = zip.short(at + 28)?;
        let offset = zip.long(at + 42)? as usize;
        let name = zip.bytes(at + 46, name_length)?;
        let name = String::from_utf8(name.to_vec()).map_err(|_| DAMAGED)?;
        at += 46 + name_length + zip.short(at + 30)? + zip.short(at + 32)?;
        if name.ends_with('/') || !is_wanted(&name) {
            continue;
        }
        if zip.long(offset)? != LOCAL {
            return Err(DAMAGED.to_owned());
        }
        let data = offset + 30 + zip.short(offset + 26)? + zip.short(offset + 28)?;
        let data = zip.bytes(data, packed)?;
        let bytes = match method {
            0 => data.to_vec(),
            // It can't become larger than it says that it is.
            8 => decompress_raw_limit(data, size).map_err(|_| DAMAGED)?,
            _ => {
                return Err(format!("`{name}` in it is packed in a way that Lumen doesn't know"));
            }
        };
        if bytes.len() != size || crc32(&bytes) != sum {
            return Err(DAMAGED.to_owned());
        }
        files.push((name, bytes));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Vec<(String, Vec<u8>)> {
        let noise =
            (0..999_u32).map(|number| (number.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        vec![
            ("main.gs".to_owned(), b"function draw() {}\n".repeat(50)),
            ("images/noise.png".to_owned(), noise),
            ("vacío.txt".to_owned(), Vec::new()),
        ]
    }

    #[test]
    fn a_zip_has_the_files_that_went_into_it() {
        let zip = write_zip(&game()).unwrap();
        assert_eq!(read_zip(&zip, |_| true).unwrap(), game());
        assert!(zip.len() < 1700, "{}", zip.len());
    }

    #[test]
    fn a_damaged_zip_is_refused() {
        let zip = write_zip(&game()).unwrap();
        for end in 0..zip.len() {
            assert!(read_zip(&zip[..end], |_| true).is_err(), "{end}");
        }
        for at in 0..zip.len() {
            let mut damaged = zip.clone();
            damaged[at] ^= 0x55;
            // Some of it does not matter, but none of it may stop Lumen.
            _ = read_zip(&damaged, |_| true);
        }
    }

    #[test]
    fn a_game_is_found_in_every_kind_of_program() {
        for is_mac in [false, true] {
            let mut program = if is_mac { mach::tests::program(true) } else { vec![1; 999] };
            // The second takes the place of the first.
            for game in [&b"a first game"[..], b"another"] {
                fuse(&mut program, game).unwrap();
                if is_mac {
                    // What `codesign` does, as far as it matters here.
                    assert_eq!(program.len() % mach::STEP, 0);
                    mach::tests::sign(&mut program);
                }
                let start = fused_at(&program).unwrap().unwrap();
                let found = &program[start..end_of(&program) - TRAILER];
                assert_eq!(found.strip_prefix(game).unwrap().iter().max().unwrap_or(&0), &0);
                assert!(program.len() < 1200);
            }
        }
    }

    #[test]
    fn a_game_is_unpacked_once_and_inside_its_folder() {
        let games = std::env::temp_dir().join(format!("lumen-archive-{}", std::process::id()));
        let zip = write_zip(&game()).unwrap();
        let folder = unpack_into(&zip, &games).unwrap();
        assert_eq!(std::fs::read(folder.join("images/noise.png")).unwrap(), game()[1].1);
        std::fs::write(folder.join("main.gs"), "").unwrap();
        assert_eq!(unpack_into(&zip, &games).unwrap(), folder);
        assert_eq!(std::fs::read(folder.join("main.gs")).unwrap(), b"");

        for name in ["../out.gs", "/out.gs", "a/../../out.gs", "..\\out.gs", "C:out.gs"] {
            let zip = write_zip(&[(name.to_owned(), Vec::new())]).unwrap();
            assert!(unpack_into(&zip, &games).unwrap_err().contains("outside"), "{name}");
        }
        assert_eq!(std::fs::read_dir(&games).unwrap().count(), 1);
        std::fs::remove_dir_all(games).unwrap();
    }

    #[test]
    fn what_is_hidden_and_what_is_made_stay_out_of_a_game() {
        let folder = std::env::temp_dir().join(format!("lumen-files-{}", std::process::id()));
        for name in ["main.gs", "images/.DS_Store", "images/a.png", ".git/config", "My.app/a"] {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let found = files(&folder, Some(&folder.join("My.app"))).unwrap();
        assert_eq!(found, [folder.join("images/a.png"), folder.join("main.gs")]);
        // Nobody who plays it gets the library and the documents.
        for name in ["scenes/a.map", "library/pack/b.png", "documents/c.md"] {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let found = files(&folder, Some(&folder.join("My.app"))).unwrap();
        let own = ["images/a.png", "main.gs", "scenes/a.map"];
        assert_eq!(found, own.map(|it| folder.join(it)));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn windows_opens_no_terminal_beside_a_game() {
        let mut program = vec![0; 400];
        program[..2].copy_from_slice(b"MZ");
        program[60] = 128;
        program[128..132].copy_from_slice(b"PE\0\0");
        program[220] = 3;
        let mut done = program.clone();
        no_terminal(&mut done);
        program[220] = 2;
        assert_eq!(done, program);
        // Something else, and one that is cut off, stay as they are.
        for mut other in [b"MZ".to_vec(), vec![255; 300], program[..200].to_vec()] {
            let before = other.clone();
            no_terminal(&mut other);
            assert_eq!(other, before);
        }
    }

    #[test]
    fn an_app_replaces_only_an_app() {
        let folder = std::env::temp_dir().join(format!("lumen-app-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |to: &Path, program: &[u8], game: &[u8]| {
            let all = (program.len() + game.len()) as u64;
            place(to, |part| {
                let mut writing = Writing { done: 0, all, hear: &mut |_| true };
                write_app(part, program, game, &mut writing)
            })
        };
        let app = folder.join("Ben & Co.app");
        write(&app, b"one", b"a game").unwrap();
        assert!(can_be_app(&app));
        write(&app, b"two", b"another").unwrap();
        let program = app.join("Contents/MacOS/Ben & Co");
        assert_eq!(std::fs::read(&program).unwrap(), b"two");
        assert_eq!(std::fs::read(program.with_file_name(IN_APP)).unwrap(), b"another");
        let about = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
        assert!(about.contains("<string>Ben &amp; Co</string>"), "{about}");
        assert!(about.contains("<string>game.lumen.Ben---Co</string>"), "{about}");
        let other = folder.join("other.app");
        std::fs::create_dir_all(other.join("kept")).unwrap();
        std::fs::create_dir_all(other.join("Contents")).unwrap();
        std::fs::write(other.join("Contents/Info.plist"), "<string>com.other</string>").unwrap();
        assert!(!can_be_app(&other) && can_be_app(&folder.join("new.app")));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_game_is_made_for_another_system_and_can_be_opened_again() {
        let folder = std::env::temp_dir().join(format!("lumen-built-{}", std::process::id()));
        let source = folder.join("source");
        std::fs::create_dir_all(source.join("images")).unwrap();
        std::fs::write(source.join("main.gs"), "// A game.").unwrap();
        std::fs::write(source.join("images/a.png"), "a picture").unwrap();
        let player = folder.join("player");
        let made = folder.join("made");
        for start in [&b"MZ"[..], b"\x7fELF"] {
            std::fs::write(&player, [start, &[7; 400]].concat()).unwrap();
            build(&source, &made, &player).unwrap();
            assert!(std::fs::read(&made).unwrap().starts_with(start));
            assert!(is_game(&made) && !is_game(&player));
        }
        std::fs::write(&player, "something else").unwrap();
        let why = build(&source, &made, &player).unwrap_err();
        assert!(why.ends_with("isn't Lumen for any system"), "{why}");

        let packed = folder.join("game.lumen");
        package(&source, &packed).unwrap();
        assert!(is_game(&packed));
        let opened = folder.join("opened");
        extract(&packed, &opened).unwrap();
        assert_eq!(std::fs::read(opened.join("images/a.png")).unwrap(), b"a picture");
        assert!(extract(&packed, &opened).unwrap_err().ends_with("already exists"));

        // What isn't a game leaves nothing behind.
        let there = std::fs::read_dir(&folder).unwrap().count();
        let bad = [("readme.txt", "there is no `main.gs`"), ("main.gs", "outside")];
        for (name, why) in bad {
            let files = [(name.to_owned(), Vec::new()), ("../out.gs".to_owned(), Vec::new())];
            std::fs::write(&packed, write_zip(&files).unwrap()).unwrap();
            let said = extract(&packed, &folder.join("bad")).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), there);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_stopped_leaves_what_was_there() {
        let folder = std::env::temp_dir().join(format!("lumen-stopped-{}", std::process::id()));
        let source = folder.join("source");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.txt"), "abc").unwrap();
        std::fs::write(source.join("main.gs"), "// A game.").unwrap();
        assert_eq!(measure(&source).unwrap(), (2, 13));
        let made = folder.join("game.lumen");
        let mut heard = Vec::new();
        let archive = pack(&source, &made, &mut |step| {
            heard.push(step);
            true
        });
        let pack_step = |done, file: &str| Step::Pack { done, all: 13, file: file.to_owned() };
        assert_eq!(heard, [pack_step(0, "a.txt"), pack_step(3, "main.gs")]);
        let archive = archive.unwrap();
        write(&archive, &made, &mut |_| true).unwrap();

        assert_eq!(pack(&source, &made, &mut |_| false).unwrap_err(), STOPPED);
        let why = write(b"something else", &made, &mut |_| false).unwrap_err();
        assert_eq!((why.as_str(), std::fs::read(&made).unwrap()), (STOPPED, archive));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_program_says_where_its_game_begins() {
        let mut program = b"the engine".to_vec();
        assert_eq!(fused_at(&program), Ok(None));
        program.extend(b"the game");
        program.extend(10_u64.to_le_bytes());
        program.extend(MAGIC);
        assert_eq!(fused_at(&program), Ok(Some(10)));
        program[18] = 99;
        assert!(fused_at(&program).is_err());
    }
}
