//! What is wrong with the programs of a game, without running them.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use ghost_lang::Checker;
use ghost_lang::color::Profile;
use ghost_lang::render::{Layout, Look};

use crate::print::{Painted, Part, Report};

/// How many letters a line of a report has room for.
const WIDTH: usize = 92;

/// Something that is wrong in a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Where it is, in bytes.
    pub range: Range<usize>,
    /// What is wrong, in a sentence.
    pub said: String,
    /// Whether it does no harm, as something that is never used.
    pub is_idle: bool,
    /// The report that Ghost makes of it, as when a game stops.
    pub report: Report,
    /// The same as text, to be copied.
    pub text: String,
}

/// Looks through the programs of a game, by the paths of their files. A file with changes that
/// aren't saved is in `texts`, as it is now. `prepare` adds what programs can import.
pub fn check(
    folder: &Path,
    files: &[String],
    texts: &BTreeMap<String, String>,
    prepare: impl FnOnce(&mut Checker),
) -> BTreeMap<String, Vec<Problem>> {
    let mut checker = Checker::new();
    checker.set_directory(folder);
    prepare(&mut checker);
    for (path, text) in texts {
        checker.lend_text(path, text);
    }
    for path in files.iter().chain(texts.keys()) {
        // One that is gone since is no problem of the others.
        _ = checker.add_file(path);
    }
    let look = Look { layout: Layout::Drawn, profile: Profile::Colored, width: WIDTH };
    let mut found: BTreeMap<String, Vec<Problem>> = BTreeMap::new();
    for fault in checker.finish() {
        let drawn = checker.render_all(std::slice::from_ref(&fault), look);
        let lines: Vec<Painted> = drawn.lines().map(Painted::read).collect();
        let report = Report::read(&lines);
        let text = lines.iter().map(|it| it.words.trim_end()).collect::<Vec<_>>().join("\n");
        let place = report.parts.iter().find_map(|it| match it {
            Part::Code { place, .. } => place.clone(),
            _ => None,
        });
        let (Some(place), Some(position)) = (place, fault.position) else { continue };
        let range = position.span.start as usize..position.span.end as usize;
        let said = report.message.words.clone();
        let is_idle = fault.kind == ghost_lang::fault::Kind::Unused;
        found.entry(place.path).or_default().push(Problem { range, said, is_idle, report, text });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_wrong_is_found_in_what_is_saved_and_in_what_is_not() {
        let folder = std::env::temp_dir().join(format!("lumen-check-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("scenes")).unwrap();
        let write = |path: &str, text: &str| std::fs::write(folder.join(path), text).unwrap();
        write("scenes/boss.gs", "export let boss = 1;\nlet a = nam;\n");
        write("main.gs", "old");
        let files = ["main.gs", "scenes/boss.gs", "gone.gs"].map(str::to_owned);
        let text = "import { boss } from \"scenes/boss\";\nlet a = 1;\na = bos;\n";
        let texts = BTreeMap::from([("main.gs".to_owned(), text.to_owned())]);
        let found = check(&folder, &files, &texts, |_| {});
        assert_eq!(found.keys().collect::<Vec<_>>(), ["main.gs", "scenes/boss.gs"]);
        let [problem] = &found["main.gs"][..] else { panic!("{found:?}") };
        assert_eq!(&text[problem.range.clone()], "bos");
        assert_eq!(problem.said, "There is no variable called bos");
        assert_eq!(problem.report.badge, "NAME ERROR");
        // What can't be read as a program at all.
        let texts = BTreeMap::from([("main.gs".to_owned(), "let a = ;".to_owned())]);
        let found = check(&folder, &files[..1], &texts, |_| {});
        assert_eq!(found["main.gs"].len(), 1, "{found:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_never_used_does_no_harm() {
        let text = "function f() {\n  let a = 1;\n}\n".to_owned();
        let texts = BTreeMap::from([("main.gs".to_owned(), text)]);
        let found = check(&std::env::temp_dir(), &[], &texts, |_| {});
        let [problem] = &found["main.gs"][..] else { panic!("{found:?}") };
        assert_eq!((problem.range.clone(), problem.is_idle), (21..22, true));
    }
}
