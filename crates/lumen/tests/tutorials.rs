//! Follows the tutorials as a reader would, one piece of code after the other. Each chapter has
//! to end with a game that `ghost check` finds nothing wrong with and that can be played, and
//! the last one with the example that the tutorial is about.
//!
//! `LUMEN_TUTORIAL=<folder> cargo test --test tutorials` leaves the game there as it is after
//! each chapter. The last one is what belongs in the example after changing the text.

mod common;

use ghost_lang::Checker;
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// What is in each file.
type Files = BTreeMap<String, Vec<String>>;

/// Where a piece of code goes. The text says so above each, such as
/// "**`main.gs`**, in place of `draw`:".
#[derive(Debug)]
enum Spot<'a> {
    New,
    /// The file is there already, or came with the new game, and nothing of it is left.
    Anew,
    Imports,
    BelowImports,
    Top(&'a str),
    End(&'a str),
    Instead {
        name: &'a str,
        class: Option<&'a str>,
    },
}

fn spot(line: &str) -> Option<(&str, Spot<'_>)> {
    let (file, rest) = line.strip_prefix("**`")?.split_once("`**")?;
    let names: Vec<&str> = rest.split('`').skip(1).step_by(2).collect();
    let spot = match rest {
        " is new:" => Spot::New,
        " begins anew:" => Spot::Anew,
        ", with the imports:" => Spot::Imports,
        ", below the imports:" => Spot::BelowImports,
        _ if rest.starts_with(", at the top of `") => Spot::Top(names[0]),
        _ if rest.starts_with(", at the end of `") => Spot::End(names[0]),
        _ if rest.starts_with(", in place of `") => {
            Spot::Instead { name: names[0], class: names.get(1).copied() }
        }
        _ => panic!("nobody knows where this goes: {line}"),
    };
    Some((file, spot))
}

/// What the text says to delete, as in "**`main.gs`**, without `letOut`."
fn gone(line: &str) -> Option<(&str, &str)> {
    let (file, name) = line.strip_prefix("**`")?.split_once("`**, without `")?;
    Some((file, name.strip_suffix("`.")?))
}

/// The lines of a class, without its first and its last.
fn class_in(lines: &[String], name: &str) -> Range<usize> {
    let is_head = |line: &String| {
        let line = line.strip_prefix("export ").unwrap_or(line);
        line.strip_prefix("class ").is_some_and(|rest| rest.split(' ').next() == Some(name))
    };
    let head = lines.iter().position(is_head).unwrap_or_else(|| panic!("no class {name}"));
    let end = lines[head..].iter().position(|line| line == "}").expect("a class ends");
    head + 1..head + end
}

/// The lines of a function, a method or a constant, with the comment above it.
fn function_in(lines: &[String], name: &str, within: Range<usize>, indent: &str) -> Range<usize> {
    let is_head = |line: &String| {
        let Some(line) = line.strip_prefix(indent) else { return false };
        let mut line = line;
        for word in ["export ", "private ", "function ", "get "] {
            line = line.strip_prefix(word).unwrap_or(line);
        }
        line.strip_prefix(name).is_some_and(|rest| rest.starts_with('('))
            || line.strip_prefix(&format!("const {name} = ")).is_some()
    };
    let mut start = within.start
        + lines[within.clone()].iter().position(is_head).unwrap_or_else(|| panic!("no {name}()"));
    let end = if lines[start].ends_with(['}', ';']) {
        start + 1
    } else {
        let lasts = ["}", "];", "};"].map(|last| format!("{indent}{last}"));
        start + lines[start..].iter().position(|line| lasts.contains(line)).expect("it ends") + 1
    };
    while start > within.start && lines[start - 1].starts_with(&format!("{indent}//")) {
        start -= 1;
    }
    start..end
}

/// Where the imports end.
fn below_imports(lines: &[String]) -> usize {
    lines.iter().rposition(|line| line.starts_with("import ")).expect("there are imports") + 1
}

fn module(import: &str) -> &str {
    import.split('"').nth(1).expect("an import names a module")
}

fn put(files: &mut Files, file: &str, spot: &Spot, code: Vec<String>) {
    if matches!(spot, Spot::Anew) {
        files.insert(file.to_owned(), code);
        return;
    }
    if matches!(spot, Spot::New) {
        assert!(files.insert(file.to_owned(), code).is_none(), "{file} is there already");
        return;
    }
    let lines = files.get_mut(file).unwrap_or_else(|| panic!("there is no {file} yet"));
    let empty = String::new;
    match *spot {
        Spot::New | Spot::Anew => unreachable!(),
        Spot::Imports => {
            for import in code {
                let has_names = |line: &str| line.starts_with("import {");
                let same = |line: &String| {
                    line.starts_with("import ")
                        && module(line) == module(&import)
                        && has_names(line) == has_names(&import)
                };
                match lines.iter().position(same) {
                    Some(at) => lines[at] = import,
                    None => {
                        // Ghost's modules come first, then Lumen's, then the files of the game.
                        let kind = |line: &str| match module(line).split_once(':') {
                            Some(("ghost", _)) => 0,
                            Some(_) => 1,
                            None => 2,
                        };
                        let first = lines.iter().position(|line| line.starts_with("import "));
                        let earlier = |line: &String| {
                            line.starts_with("import ") && kind(line) <= kind(&import)
                        };
                        let at = lines.iter().rposition(earlier).map(|at| at + 1).or(first);
                        lines.insert(at.expect("there are imports"), import);
                    }
                }
            }
        }
        Spot::BelowImports => {
            let at = below_imports(lines);
            lines.splice(at..at, std::iter::once(empty()).chain(code));
        }
        Spot::Top(class) => {
            let at = class_in(lines, class).start;
            lines.splice(at..at, code.into_iter().chain([empty()]));
        }
        Spot::End(class) => {
            let at = class_in(lines, class).end;
            lines.splice(at..at, std::iter::once(empty()).chain(code));
        }
        Spot::Instead { name, class } => {
            let (within, indent) = match class {
                Some(class) => (class_in(lines, class), "    "),
                None => (0..lines.len(), ""),
            };
            let old = function_in(lines, name, within, indent);
            lines.splice(old, code);
        }
    }
}

/// The game after each chapter that has code, with the title of the chapter.
fn follow(text: &str) -> Vec<(String, Files)> {
    let mut chapters: Vec<(String, Files)> = Vec::new();
    let mut title = String::new();
    let mut files = Files::new();
    let mut lines = text.lines();
    let mut next = None;
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix("## ") {
            if chapters.last().map_or(!files.is_empty(), |last| last.1 != files) {
                chapters.push((title.clone(), files.clone()));
            }
            name.clone_into(&mut title);
        } else if let Some((file, name)) = gone(line) {
            let lines = files.get_mut(file).unwrap_or_else(|| panic!("there is no {file} yet"));
            let old = function_in(lines, name, 0..lines.len(), "");
            // The empty line above it goes as well.
            lines.drain(old.start - 1..old.end);
        } else if line.starts_with("**`") {
            next = spot(line);
        } else if line == "```ghost" {
            let code = lines.by_ref().take_while(|line| *line != "```").map(str::to_owned);
            let code = code.collect();
            let (file, spot) =
                next.take().unwrap_or_else(|| panic!("where does this go? {code:?}"));
            put(&mut files, file, &spot, code);
        }
    }
    chapters
}

/// The lines of a program without its comments.
fn bare<'a>(lines: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
    let is_code = |line: &&str| !line.trim_start().starts_with("//");
    lines.into_iter().map(String::as_str).filter(is_code).collect()
}

/// Makes the first game from the template that Lumen Studio has for it.
#[test]
fn the_first_game_can_be_made() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let template = root.join("crates/studio-core/games/player");
    let text = std::fs::read_to_string(root.join("docs/guides/first-game.md")).unwrap();
    let read = |name: &str| std::fs::read_to_string(template.join(name)).unwrap();
    let lines = |text: &str| -> Vec<String> { text.lines().map(str::to_owned).collect() };
    let map = read("start.map");
    let player = "\"y\": 164 }";
    assert!(map.contains(player));
    let coin = r#""y": 164 }, { "name": "Coin", "kind": "Coin", "x": 220, "y": 160 }"#;
    let main = "import { game } from \"lumen:scene\";\n\ngame.first = \"start\";";
    let mut files = Files::new();
    files.insert("main.gs".to_owned(), lines(main));
    files.insert("scenes/start.map".to_owned(), lines(&map.replace(player, coin)));
    files.insert("scenes/start.gs".to_owned(), lines(&read("start.gs")));
    files.insert("entities/player.gs".to_owned(), lines(&read("player.gs")));

    let folder = std::env::temp_dir().join(format!("lumen-first-{}", std::process::id()));
    let try_it = |files: &Files| {
        for (name, lines) in files {
            let there = folder.join(name);
            std::fs::create_dir_all(there.parent().unwrap()).unwrap();
            std::fs::write(there, lines.join("\n") + "\n").unwrap();
        }
        let mut checker = Checker::new();
        checker.set_directory(&folder);
        lumen::modules::describe(&mut checker);
        files.keys().filter(|it| it.ends_with(".gs")).for_each(|it| {
            checker.add_file(it).unwrap();
        });
        let faults = checker.finish();
        let report = checker.render_all(&faults, ghost_lang::color::Profile::Plain);
        assert!(faults.is_empty(), "{report}");
        common::play(&folder.join("main.gs"), 1, 600);
    };
    let (mut next, mut count) = (None, 0);
    let mut told = text.lines();
    while let Some(line) = told.next() {
        if line.starts_with("**`") {
            next = spot(line);
        } else if line == "```ghost" {
            let code: Vec<String> =
                told.by_ref().take_while(|line| *line != "```").map(str::to_owned).collect();
            match next.take() {
                Some((file, spot)) => {
                    put(&mut files, file, &spot, code);
                    count += 1;
                    try_it(&files);
                }
                // What is only shown is what the template has.
                None => assert_eq!(bare(&code), bare(&files["entities/player.gs"])),
            }
        }
    }
    _ = std::fs::remove_dir_all(&folder);
    assert_eq!(count, 3);
}

fn write(folder: &Path, files: &Files, resources: &Path) {
    copy(resources, &folder.join("resources"));
    for (name, lines) in files {
        std::fs::write(folder.join(name), lines.join("\n") + "\n").unwrap();
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        let there = to.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            copy(&file.path(), &there);
        } else {
            std::fs::copy(file.path(), there).unwrap();
        }
    }
}

#[test]
fn the_strategy_game_can_be_made() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/70_rts");
    let text = std::fs::read_to_string(root.join("docs/tutorials/rts.md")).unwrap();
    let kept = std::env::var_os("LUMEN_TUTORIAL").map(PathBuf::from);
    let folder = kept.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("lumen-tutorial-{}", std::process::id()))
    });

    let chapters = follow(&text.replace('\r', ""));
    let count = chapters.len();
    std::thread::scope(|threads| {
        for (number, (title, files)) in chapters.iter().enumerate() {
            let folder = folder.join((number + 1).to_string());
            write(&folder, files, &example.join("resources"));
            threads.spawn(move || {
                let mut checker = Checker::new();
                checker.set_directory(&folder);
                lumen::modules::describe(&mut checker);
                checker.add_file("main.gs").unwrap();
                let mut faults = checker.finish();
                // What is imported in one chapter may only be used in a later one.
                if number + 1 < count {
                    faults.retain(|it| it.kind != ghost_lang::fault::Kind::Unused);
                }
                let report = checker.render_all(&faults, ghost_lang::color::Profile::Plain);
                assert!(faults.is_empty(), "after \"{title}\":\n{report}");
                common::play(&folder.join("main.gs"), 1, 1200);
            });
        }
    });
    if kept.is_none() {
        _ = std::fs::remove_dir_all(&folder);
    }

    assert_eq!(chapters.len(), 14, "a chapter has no code, or a new one has");
    let (_, last) = chapters.last().unwrap();
    for (name, lines) in last {
        let there = std::fs::read_to_string(example.join(name)).unwrap_or_default();
        assert!(
            there.replace('\r', "").lines().eq(lines),
            "examples/70_rts/{name} is not what the tutorial makes"
        );
    }
}
