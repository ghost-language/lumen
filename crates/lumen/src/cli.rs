//! The `lumen` command.

use crate::archive::{self, ENTRY};
use crate::engine::VERSION;
use crate::players::{self, System};
use crate::{assets, play, terminal};
use ghost_lang::host::nearest;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const HELP: &str = "\
Usage:

    lumen [flags] [file|directory|archive]
    lumen check [directory]
    lumen build <directory> [--target mac|windows|linux] [-o game]
    lumen package <directory> [-o game.lumen]
    lumen mcp [directory]

Flags:

    -h  show help
    -v  show version
    -o  output path for build and package

    --watch  go on with files as they are saved, without starting again

Running a game:

    lumen main.gs             run a game from its entry file
    lumen examples/60_rpg     run the main.gs inside a directory
    lumen game.lumen          run a packaged game
    lumen                     run the main.gs beside the binary,
                              or in the working directory
    lumen --watch mygame      run a game while you work on it

    With LUMEN_HEADLESS=1 a game runs without a window or sound, and stops
    at the first failure. With LUMEN_HEADLESS=gpu it draws with the GPU.

Finding mistakes:

    lumen check mygame

            Look through the programs, maps, sprites and sounds of a
            game without running it. It ends with 1 if something is
            wrong, so that a script notices.

Shipping a game:

    lumen build mygame

            Build a game that runs without Lumen, with the engine in
            it. Players just open it: an app on a Mac, an .exe on
            Windows and a program on Linux.
            `--target windows` builds for another system. The Lumen
            that comes with Lumen Studio has every system, and a game
            for Macs, which runs on all of them, is built on one.

    lumen package mygame -o mygame.lumen

            Build a single-file archive. Players run it with
            `lumen mygame.lumen`.

Working with an AI:

    lumen mcp

            Start an MCP server for the games in the working directory.
            Claude Code, Codex, VS Code and others start it themselves:
            tell them the command `lumen` with the argument `mcp`.
";

/// Another thing that the command can do, which the engine knows nothing of.
pub struct Extra {
    /// What it is called after `lumen`.
    pub name: &'static str,
    /// Does it, and answers what the process ends with.
    pub run: fn(&[OsString]) -> Result<i32, String>,
}

/// Does what the arguments say, and answers what the process ends with.
pub fn run(arguments: Vec<OsString>) -> i32 {
    run_with(arguments, &[])
}

/// The same for a program that can do more.
pub fn run_with(arguments: Vec<OsString>, extras: &[Extra]) -> i32 {
    match try_run(arguments, extras) {
        Ok(status) => status,
        Err(why) => {
            terminal::complain(why);
            1
        }
    }
}

fn try_run(arguments: Vec<OsString>, extras: &[Extra]) -> Result<i32, String> {
    // A game that is in here gets everything else for itself.
    match archive::unpack_own() {
        Ok(None) => {}
        Ok(Some(folder)) => return play::run(&folder.join(ENTRY), false),
        Err(why) => return Err(format!("can't unpack the game in this program: {why}")),
    }
    let first = arguments.first().map(|first| first.to_string_lossy().into_owned());
    match first.as_deref() {
        Some("-h" | "--help" | "-help") => {
            print!("{HELP}");
            Ok(0)
        }
        Some("-v" | "--version" | "-version") => {
            println!("lumen {VERSION}");
            Ok(0)
        }
        Some(name) if let Some(extra) = extras.iter().find(|it| it.name == name) => {
            (extra.run)(&arguments[1..])
        }
        Some(command @ ("package" | "build")) => ship(command, &arguments[1..]),
        Some("--watch") => match arguments.get(1) {
            Some(target) => play::run(&find(Path::new(target))?, true),
            None => play::run(&find_here()?, true),
        },
        Some(flag) if flag.starts_with('-') => {
            Err(format!("there is no flag `{flag}`; `lumen -h` lists them"))
        }
        Some(_) => play::run(&find(Path::new(&arguments[0]))?, false),
        None => play::run(&find_here()?, false),
    }
}

/// The file that a game starts with.
fn find(target: &Path) -> Result<PathBuf, String> {
    if target.is_dir() {
        let main = target.join(ENTRY);
        if !main.is_file() {
            return Err(format!(
                "there is no `{ENTRY}` in `{}`, which is where a game starts",
                target.display()
            ));
        }
        return Ok(main);
    }
    if target.exists() {
        if !archive::is_archive(target) {
            return Ok(target.to_owned());
        }
        let folder = archive::unpack_file(target);
        return folder
            .map(|folder| folder.join(ENTRY))
            .map_err(|why| format!("can't unpack `{}`: {why}", target.display()));
    }
    let missing = format!("can't find `{}`", target.display());
    let folder = match target.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let beside: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    Err(match nearest(&name, beside.iter().map(String::as_str)) {
        Some(meant) => {
            format!("{missing}; did you mean `{}`?", target.with_file_name(meant).display())
        }
        None => format!("{missing}; `lumen -h` says how it is used"),
    })
}

/// The game to run when none was named.
fn find_here() -> Result<PathBuf, String> {
    let beside =
        std::env::current_exe().ok().and_then(|program| Some(program.parent()?.join(ENTRY)));
    [beside, Some(PathBuf::from(ENTRY))]
        .into_iter()
        .flatten()
        .find(|main| main.is_file())
        .ok_or_else(|| format!("there is no `{ENTRY}` here; run `lumen <file|directory|archive>`, or `lumen -h` for more"))
}

/// Makes one file of a game.
fn ship(command: &str, arguments: &[OsString]) -> Result<i32, String> {
    let is_build = command == "build";
    let target = if is_build { " [--target mac|windows|linux]" } else { "" };
    let usage = || format!("usage: lumen {command} <directory>{target} [-o output]");
    let (mut folder, mut output, mut system) = (None, None, System::HERE);
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy();
        if text == "-o" {
            output = Some(PathBuf::from(arguments.next().ok_or_else(usage)?));
        } else if let Some(path) = text.strip_prefix("-o=") {
            output = Some(PathBuf::from(path));
        } else if is_build && text == "--target" {
            let word = arguments.next().ok_or_else(usage)?.to_string_lossy();
            system = System::ALL.into_iter().find(|it| it.word() == word).ok_or_else(|| {
                format!("can't build for `{word}`; a target is `mac`, `windows` or `linux`")
            })?;
        } else if text.starts_with('-') || folder.is_some() {
            return Err(usage());
        } else {
            folder = Some(PathBuf::from(argument));
        }
    }
    let folder = folder.ok_or_else(usage)?;
    // `.` has a name too, once it is known where it is.
    let whole = folder.canonicalize();
    let whole = whole
        .map_err(|why| format!("can't read `{}`: {}", folder.display(), assets::reason(&why)))?;
    let name =
        whole.file_name().map_or_else(|| "game".into(), |name| name.to_string_lossy().into_owned());
    let (target, done) = if command == "package" {
        let target = output.unwrap_or_else(|| format!("{name}.{}", archive::EXTENSION).into());
        archive::package(&folder, &target)?;
        (target, "packaged")
    } else {
        if system == System::Mac && system != System::HERE {
            return Err(archive::ONLY_ON_A_MAC.to_owned());
        }
        let target = output.unwrap_or_else(|| format!("{name}{}", system.ending()).into());
        let own =
            std::env::current_exe().map_err(|why| format!("can't find Lumen itself: {why}"))?;
        let player = players::find(system, &own).ok_or_else(|| {
            format!(
                "can't build for {}, because this Lumen was installed without the other systems; \
                 the one that comes with Lumen Studio has them",
                system.name()
            )
        })?;
        archive::build(&folder, &target, &player)?;
        (target, "built")
    };
    terminal::made(done, folder.display(), target.display());
    Ok(0)
}
