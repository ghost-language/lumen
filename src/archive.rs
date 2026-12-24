//! Games as one file: a `.lumen` archive, which is a zip, or a program that has one at
//! its end.

use crate::{assets, mach};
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

const DAMAGED: &str = "it is damaged, or not a game";

/// Whether a path names an archive.
pub fn is_archive(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

/// Writes the game in a folder to an archive.
pub fn package(folder: &Path, target: &Path) -> Result<(), String> {
    let archive = pack(folder, target)?;
    std::fs::write(target, archive)
        .map_err(|why| format!("can't write `{}`: {why}", target.display()))
}

/// Writes a program that is Lumen with the game of a folder in it.
pub fn build(folder: &Path, target: &Path) -> Result<(), String> {
    let archive = pack(folder, target)?;
    let program =
        std::env::current_exe().map_err(|why| format!("can't find Lumen itself: {why}"))?;
    if let (Ok(program), Ok(target)) = (program.canonicalize(), target.canonicalize())
        && program == target
    {
        return Err("can't build a game over Lumen itself; name another file with `-o`".to_owned());
    }
    let mut bytes =
        std::fs::read(program).map_err(|why| format!("can't read Lumen itself: {why}"))?;
    fuse(&mut bytes, &archive)?;
    write_program(target, &bytes)
        .map_err(|why| format!("can't write `{}`: {why}", target.display()))?;
    sign(target)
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

fn write_program(target: &Path, bytes: &[u8]) -> io::Result<()> {
    // A program that is running can't be written to, but it can be replaced.
    if target.is_file() {
        std::fs::remove_file(target)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    options.open(target)?.write_all(bytes)
}

/// A Mac only runs what is signed, and Lumen's own signature isn't one for the game too.
fn sign(target: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let done = std::process::Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(target)
        .output();
    let why = match done {
        Ok(output) if output.status.success() => return Ok(()),
        Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        Err(why) => format!("{why}; `codesign` comes with the command line tools of Xcode"),
    };
    Err(format!("built `{}`, but it can't run until it is signed: {why}", target.display()))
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

/// Unpacks the game that this program has in it, and says where to.
pub fn unpack_own() -> Result<Option<PathBuf>, String> {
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

/// Every file in a folder and the ones inside it, except the one that is being made.
fn files(folder: &Path, target: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let failed =
            |why: io::Error| format!("can't read `{}`: {}", folder.display(), assets::reason(&why));
        for entry in std::fs::read_dir(&folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let path = entry.path();
            if entry.file_type().map_err(failed)?.is_dir() {
                folders.push(path);
            } else if std::path::absolute(&path).ok() != std::path::absolute(target).ok() {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn pack(folder: &Path, target: &Path) -> Result<Vec<u8>, String> {
    if !folder.join(ENTRY).is_file() {
        return Err(format!(
            "there is no `{ENTRY}` in `{}`, which is where a game starts",
            folder.display()
        ));
    }
    let mut packed = Vec::new();
    for path in files(folder, target)? {
        let bytes = std::fs::read(&path);
        let bytes = bytes
            .map_err(|why| format!("can't read `{}`: {}", path.display(), assets::reason(&why)))?;
        let parts = path.strip_prefix(folder).expect("it is in there").iter();
        let name: Vec<_> = parts.map(|part| part.to_string_lossy()).collect();
        packed.push((name.join("/"), bytes));
    }
    write_zip(&packed).ok_or_else(|| "a game can't have more than 4 GB or 65,535 files".to_owned())
}

/// Writes a zip, or `None` if it would need the larger kind.
pub fn write_zip(files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, bytes) in files {
        let offset = u32::try_from(out.len()).ok()?;
        let packed = compress_raw(bytes, 6);
        // Pictures and music are as small as they get already.
        let (method, packed) =
            if packed.len() < bytes.len() { (8_u16, &packed) } else { (0, bytes) };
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
    }
    let start = u32::try_from(out.len()).ok()?;
    let size = u32::try_from(central.len()).ok()?;
    let count = u16::try_from(files.len()).ok()?.to_le_bytes();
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
