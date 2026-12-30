//! The rules about the settings: each one is found by its name, and somebody asks for it.

use std::collections::BTreeMap;

use super::super::{Finding, drawn, hold};
use super::source;
use super::texts::{Kind, folders, kind_of, literals};
use crate::view::settings::Page;

/// Words that nobody looks for something by.
const SMALL: [&str; 16] = [
    "a", "an", "and", "as", "at", "by", "for", "from", "in", "of", "on", "or", "the", "to", "when",
    "with",
];

/// The words of a name that don't find this page.
fn not_found(name: &str, page: Page) -> Vec<String> {
    let words = name.to_lowercase();
    let words = words.split(|it: char| !it.is_alphanumeric() && it != '\'');
    let is_asked = |it: &&str| it.len() > 1 && !SMALL.contains(it) && !page.fits(it);
    words.filter(is_asked).map(|it| format!("`{it}`")).collect()
}

/// The page that is seen in a scene, from the name over it.
fn page_of(all: &[rune::ElementInfo]) -> Option<Page> {
    let mut heads = all.iter().filter(|it| it.path.contains("settings-header"));
    heads.find_map(|it| Page::of(it.text.as_deref()?))
}

#[test]
fn a_setting_is_found_by_its_name() {
    if std::env::var("LUMEN_UI_SCENES").is_ok() {
        return;
    }
    let names: Vec<_> = literals()
        .iter()
        .filter(|it| it.file == "view/settings.rs" && kind_of(it) == Some(Kind::Label))
        .map(|it| it.words.as_str())
        .collect();
    let mut found = BTreeMap::new();
    for it in drawn() {
        let Some(page) = page_of(&it.all) else { continue };
        let keys = it.all.iter().filter_map(|it| it.key.as_deref());
        for name in keys.filter(|it| names.contains(it)) {
            let words = not_found(name, page);
            if !words.is_empty() {
                let what = format!(
                    "searching the settings for {} doesn't find `{name}`. Add it to `Page::words`",
                    words.join(" or ")
                );
                let place = page.name().to_owned();
                found.insert(
                    Finding { rule: "search", place, what, ..Finding::default() },
                    it.scene.to_owned(),
                );
            }
        }
    }
    hold(&["search"], found);
}

/// The fields of a struct, from its source.
fn fields_of<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let begin = format!("pub struct {name} {{");
    let inside = code.split_once(&begin).map_or("", |it| it.1);
    let inside = inside.split_once("\n}").map_or(inside, |it| it.0);
    let field = |line: &'a str| line.strip_prefix("    pub ")?.split_once(':').map(|it| it.0);
    inside.lines().filter_map(field).collect()
}

/// Whether a program asks for a field: `it.name`, and not only `it.name = …`.
fn is_read(code: &str, field: &str) -> bool {
    code.match_indices(&format!(".{field}")).any(|(at, it)| {
        let after = &code[at + it.len()..];
        let is_whole = !after.starts_with(|it: char| it.is_alphanumeric() || it == '_');
        let after = after.trim_start();
        let is_set = after.starts_with('=') && !after.starts_with("==");
        is_whole && !is_set
    })
}

/// A setting that only its own switch knows changes nothing.
#[test]
fn a_setting_does_something() {
    let core = folders()[1].1;
    let code = std::fs::read_to_string(core.join("settings.rs")).unwrap();
    let mut others = String::new();
    for (_, folder) in folders() {
        for (file, code) in source::files(folder) {
            let is_its_own = file == "settings.rs" || file == "view/settings.rs";
            if !is_its_own && !file.starts_with("tests") && !file.ends_with("tests.rs") {
                others.push_str(&code);
            }
        }
    }
    let fields = fields_of(&code, "Settings");
    assert!(fields.len() > 10, "no fields of `Settings` were found");
    let what = "only the page of settings asks for this one, so it changes nothing";
    let found = fields.into_iter().filter(|it| !is_read(&others, it)).map(|it| {
        let place = format!("settings.rs, {it}");
        let it = Finding { rule: "unread", place, what: what.to_owned(), ..Finding::default() };
        (it, "the source".to_owned())
    });
    hold(&["unread"], found);
}

#[test]
fn what_is_asked_for_is_known() {
    let code = "pub struct Settings {\n    /// Yes.\n    pub is_dark: bool,\n    own: u8,\n    pub size: u8,\n}\npub x: u8";
    assert_eq!(fields_of(code, "Settings"), ["is_dark", "size"]);
    assert!(is_read("if it.is_dark {", "is_dark") && is_read("it.size == 2", "size"));
    assert!(!is_read("it.is_dark = true; it.sizes", "is_dark"));
    assert!(!is_read("it.sizes", "size"));
    assert!(not_found("Welcome screen at startup", Page::General).is_empty());
    assert_eq!(not_found("Reopen the zebras", Page::General), ["`zebras`"]);
}
