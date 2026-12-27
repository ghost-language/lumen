//! The documentation of a game: a page for each class, and one for each file with functions or
//! constants for others, from how they are declared and the `///` comments over them.
//!
//! A page is written in the same Markdown as those that come with Lumen, and read in the same way.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::ops::Range;

use crate::code::{Entry, Sort, outline};

/// How long a value is at most that is told with what has it.
const LONGEST: usize = 48;

/// A page about something in a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// What it is known by, such as `game/hero.gs/Hero`.
    pub key: String,
    /// All of it.
    pub text: String,
    /// Where that is made.
    pub made: Made,
}

/// Where something in a game is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The file.
    pub path: String,
    /// Where its name is, in bytes.
    pub range: Range<usize>,
    /// What it is.
    pub sort: Sort,
}

/// The key of the page about something at the top of a file, or about the file.
pub fn key(path: &str, name: Option<&str>) -> String {
    name.map_or_else(|| format!("game/{path}"), |name| format!("game/{path}/{name}"))
}

/// Every page about a game, whose programs are there by their paths.
pub fn pages(programs: &BTreeMap<String, String>) -> Vec<Written> {
    let mut all = Vec::new();
    for (path, text) in programs {
        let entries = outline(path, text);
        let mut own = Vec::new();
        let mut at = 0;
        while at < entries.len() {
            let entry = &entries[at];
            let inside = entries[at + 1..].iter().take_while(|it| it.depth > entry.depth).count();
            let members = &entries[at + 1..at + 1 + inside];
            if has_members(entry.meaning.sort) {
                all.push(of_class(path, text, entry, members));
            } else if entry.meaning.sort != Sort::Variable
                && (!entry.meaning.about.is_empty() || words_before(text, entry).contains("export"))
            {
                own.push(entry);
            }
            at += 1 + inside;
        }
        if !own.is_empty() {
            all.push(of_file(path, text, &own));
        }
    }
    all
}

fn has_members(sort: Sort) -> bool {
    matches!(sort, Sort::Class | Sort::Trait | Sort::Interface | Sort::Enum)
}

fn of_class(path: &str, text: &str, entry: &Entry, members: &[Entry]) -> Written {
    let about = &entry.meaning;
    let mut page = format!("# {}\n\n", about.name);
    page += &said(&about.about);
    // `class Hero` alone says no more than the title.
    if about.written.split_whitespace().count() > 2 {
        _ = write!(page, "`{}`\n\n", about.written.replace('`', "'"));
    }
    let is_seen = |it: &&Entry| !words_before(text, it).split(' ').any(|it| it == "private");
    let members = || members.iter().filter(|it| it.depth == entry.depth + 1).filter(is_seen);
    let made = |it: &&Entry| it.meaning.name == "constructor";
    let groups: [(&str, Vec<&Entry>); 4] = [
        ("Constructor", members().filter(made).collect()),
        ("Cases", members().filter(|it| it.meaning.sort == Sort::Case).collect()),
        (
            "Properties",
            members()
                .filter(|it| matches!(it.meaning.sort, Sort::Field | Sort::Property))
                .collect(),
        ),
        ("Methods", members().filter(|it| it.meaning.sort == Sort::Method && !made(it)).collect()),
    ];
    for (title, group) in groups {
        if group.is_empty() {
            continue;
        }
        _ = write!(page, "## {title}\n\n");
        for it in group {
            let declared = if made(&it) {
                it.meaning.written.replacen("constructor", &format!("new {}", about.name), 1)
            } else {
                declared(text, it)
            };
            // A case has the words over the enum, if there are none of its own.
            let is_own = it.meaning.about != about.about;
            let words = if is_own { it.meaning.about.as_str() } else { "" };
            _ = write!(page, "### `{declared}`\n\n{}", said(words));
        }
    }
    let made = Made { path: path.to_owned(), range: place(entry), sort: about.sort };
    Written { key: key(path, Some(&about.name)), text: page, made }
}

fn of_file(path: &str, text: &str, own: &[&Entry]) -> Written {
    let mut page = format!("# {path}\n\n");
    let of = |fits: fn(Sort) -> bool| own.iter().filter(move |it| fits(it.meaning.sort));
    for (title, group) in [
        ("Functions", of(|it| it == Sort::Function)),
        ("Types", of(|it| it == Sort::Type)),
        ("Constants", of(|it| !matches!(it, Sort::Function | Sort::Type))),
    ] {
        let group: Vec<_> = group.collect();
        if group.is_empty() {
            continue;
        }
        _ = write!(page, "## {title}\n\n");
        for it in group {
            let declared = declared(text, it);
            _ = write!(page, "### `{declared}`\n\n{}", said(&it.meaning.about));
            // One that doesn't fit into its heading is shown as it is written.
            if it.meaning.sort == Sort::Type && declared == it.meaning.name {
                _ = write!(page, "```ghost\n{};\n```\n\n", text[it.whole.clone()].trim());
            }
        }
    }
    let made = Made { path: path.to_owned(), range: 0..0, sort: Sort::File };
    Written { key: key(path, None), text: page, made }
}

fn place(entry: &Entry) -> Range<usize> {
    entry.meaning.at.as_ref().map_or(entry.whole.start..entry.whole.start, |it| it.1.clone())
}

/// What is written before something in its line, such as `private` and `export`.
fn words_before<'a>(text: &'a str, entry: &Entry) -> &'a str {
    let end = place(entry).start;
    let start = text[..end].rfind(['\n', ';', '{', '}', '/']).map_or(0, |it| it + 1);
    text[start..end].trim()
}

/// How something is declared, in one line without what it says of itself elsewhere.
fn declared(text: &str, entry: &Entry) -> String {
    let about = &entry.meaning;
    let written = about.written.lines().next().unwrap_or_default().replace('`', "'");
    let written = ["function ", "const ", "let ", "type "]
        .iter()
        .find_map(|it| written.strip_prefix(it))
        .unwrap_or(&written);
    let mut written = written.to_owned();
    if about.sort == Sort::Property && !about.holds.is_empty() && !written.contains(':') {
        written = format!("{written}: {}", about.holds);
    }
    if !matches!(about.sort, Sort::Function | Sort::Method)
        && let Some((name, value)) = written.split_once(" = ")
        && (value.chars().count() > LONGEST || about.written.lines().count() > 1)
    {
        written = name.to_owned();
    }
    let is_static = words_before(text, entry).split(' ').any(|it| it == "static");
    if is_static { format!("static {written}") } else { written }
}

/// The words of a comment as a part of a page, which has headings of its own.
fn said(about: &str) -> String {
    let mut is_code = false;
    let mut said = String::new();
    for line in about.lines() {
        is_code ^= line.trim_start().starts_with("```");
        let line = if is_code { line } else { line.trim_start_matches('#') };
        said += line;
        said.push('\n');
    }
    if said.trim().is_empty() { String::new() } else { said + "\n" }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERO: &str = "import { Actor } from \"actor\";\n\
        /// Who is played.\n///\n/// There is only one.\nexport class Hero extends Actor {\n  \
        /// How fast, in pixels.\n  speed: number = 90;\n  private size = 1;\n  \
        static readonly best = 3;\n  constructor(name: string) { super(); }\n  \
        /// # Goes\n  walk(dx: number = 1): bool { return true; }\n  \
        get tall(): number { return 1; }\n}\n\
        /// Where to go.\nenum Way { Up, /// Down it is.\n  Down }\n\
        /// Adds.\nfunction add(a, b) { return a + b; }\nexport const BIG = 9;\nfunction own() {}\n";

    #[test]
    fn a_class_has_a_page_with_what_others_can_use() {
        let all = pages(&[("hero.gs".to_owned(), HERO.to_owned())].into());
        let keys: Vec<&str> = all.iter().map(|it| it.key.as_str()).collect();
        assert_eq!(keys, ["game/hero.gs/Hero", "game/hero.gs/Way", "game/hero.gs"]);
        assert_eq!(
            all[0].text,
            "# Hero\n\nWho is played.\n\nThere is only one.\n\n`class Hero extends Actor`\n\n\
             ## Constructor\n\n### `new Hero(name: string)`\n\n\
             ## Properties\n\n### `speed: number = 90`\n\nHow fast, in pixels.\n\n\
             ### `static best = 3`\n\n### `tall: number`\n\n\
             ## Methods\n\n### `walk(dx: number = 1): bool`\n\n Goes\n\n"
        );
        assert_eq!(&HERO[all[0].made.range.clone()], "Hero");
        assert!(all[1].text.contains("## Cases\n\n### `Up`\n\n### `Down`"), "{}", all[1].text);
        assert_eq!(
            all[2].text,
            "# hero.gs\n\n## Functions\n\n### `add(a, b)`\n\nAdds.\n\n\
             ## Constants\n\n### `BIG = 9`\n\n"
        );
    }

    #[test]
    fn a_type_is_shown_with_all_it_stands_for() {
        let text = "/// How hard it is.\nexport type Level = \"easy\" | \"hard\";\n\
                    export type Spot = {\n  x: number,\n  y: number,\n  name: string,\n  \
                    friends: list<Spot>,\n  scores: map<string, number>,\n};\nexport const BIG = 9;\n";
        let all = pages(&[("a.gs".to_owned(), text.to_owned())].into());
        assert_eq!(
            all[0].text,
            "# a.gs\n\n## Types\n\n### `Level = \"easy\" | \"hard\"`\n\nHow hard it is.\n\n\
             ### `Spot`\n\n```ghost\ntype Spot = {\n  x: number,\n  y: number,\n  name: string,\n  \
             friends: list<Spot>,\n  scores: map<string, number>,\n};\n```\n\n\
             ## Constants\n\n### `BIG = 9`\n\n"
        );
    }

    #[test]
    fn a_program_that_is_not_done_is_read_as_far_as_it_goes() {
        let text = "class A { go() {} \n  x = [\n    1,\n  ";
        let all = pages(&[("a.gs".to_owned(), text.to_owned())].into());
        assert!(all.len() < 2);
    }
}
