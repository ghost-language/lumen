//! The rule that the others stand on: whatever the app can draw is in a scene, as nothing else is looked at. A new panel,
//! dialog or button without one is found here.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{Finding, drawn, hold};
use super::source::{self, Literal};
use super::texts::{fits, parts_of};

/// The parts of Rune's kit that are made with their key.
const KIT: [&str; 6] =
    ["Dialog::new", "Menu::new", "PopupMenu::new", "Popover::new", "SplitPane::new", "Select::new"];

/// The functions that are given a key, with the place they have it at. One that only its file can use is there with it.
#[derive(Default)]
struct Takers(BTreeSet<(Option<String>, String, usize)>);

impl Takers {
    fn read(&mut self, file: &str, code: &str) {
        for it in source::takers(code, "key") {
            self.0.insert(((!it.is_open).then(|| file.to_owned()), it.name, it.at));
        }
    }

    fn has(&self, file: &str, name: &str, at: usize) -> bool {
        self.0.contains(&(None, name.to_owned(), at))
            || self.0.contains(&(Some(file.to_owned()), name.to_owned(), at))
    }
}

/// A key as it is written in the code, without what is put around it: Rune names the parts of a dialog and of a menu, and
/// `parts::switch` says that it is one.
fn plain(key: &str) -> &str {
    let key = key.strip_prefix("switch ").unwrap_or(key);
    ["-dialog", "-trigger"].iter().find_map(|it| key.strip_suffix(it)).unwrap_or(key)
}

/// Whether a text is the key of something that is drawn. `hold` in `view/suggesting.rs` marks a place with one.
fn is_key(it: &Literal, takers: &Takers) -> bool {
    let Some(given) = it.given.iter().find(|it| it.to != "format!" && !it.to.is_empty()) else {
        return false;
    };
    let is_word = !it.words.is_empty() && !it.words.contains(", ");
    // The buttons of a number in the settings get keys of their own right after.
    is_word
        && !it.is_brought
        && it.words != "step"
        && !it.is_compared
        && given.to != "hold"
        && (given.field == "key"
            || given.to == "key"
            || given.at == 0 && KIT.contains(&given.to.as_str())
            || takers.has(&it.file, &given.to, given.at))
}

/// The key of the menu that something is in, if it is drawn as Rune draws an open one.
fn menu_of(key: &str) -> Option<&str> {
    let item =
        key.rsplit_once("-item").filter(|it| it.1.starts_with(|it: char| it.is_ascii_digit()));
    item.map(|it| it.0).or_else(|| ["-content", "-menu"].iter().find_map(|it| key.strip_suffix(it)))
}

/// Whether something with this key is among what was drawn.
fn is_drawn(key: &str, drawn: &BTreeSet<&str>) -> bool {
    if !key.contains('{') {
        return drawn.contains(key);
    }
    let parts = parts_of(key);
    drawn.iter().any(|it| fits(it, &parts))
}

#[test]
fn whatever_can_be_drawn_is_in_a_scene() {
    if std::env::var("LUMEN_UI_SCENES").is_ok() {
        return;
    }
    let files = source::files(super::texts::folders()[0].1);
    let files: Vec<_> = files.into_iter().filter(|it| !it.0.starts_with("tests")).collect();
    let mut takers = Takers::default();
    files.iter().for_each(|(file, code)| takers.read(file, code));
    let seen = drawn()
        .iter()
        .flat_map(|it| &it.all)
        .flat_map(|it| it.path.split('/').chain(it.key.as_deref()));
    let seen: BTreeSet<&str> = seen.map(plain).collect();
    let mut found = BTreeMap::new();
    for (file, code) in &files {
        if !file.starts_with("view/") && file != "parts.rs" {
            continue;
        }
        let mut missing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for it in source::literals(file, code) {
            if is_key(&it, &takers) && !is_drawn(plain(&it.words), &seen) {
                missing.entry(it.place()).or_default().insert(format!("`{}`", it.words));
            }
        }
        for (place, keys) in missing {
            let keys: Vec<_> = keys.into_iter().collect();
            let what = format!(
                "no scene shows {}, so nothing checks it. Add one to `SCENES`",
                keys.join(", ")
            );
            found.insert(
                Finding { rule: "no-scene", place, what, ..Finding::default() },
                "the source".to_owned(),
            );
        }
    }
    // A menu is there with its button. What is in it is only drawn while it is open.
    let paths = || drawn().iter().flat_map(|it| &it.all).flat_map(|it| it.path.split('/'));
    let inside: BTreeSet<&str> = paths().filter_map(menu_of).collect();
    for key in
        paths().filter_map(|it| it.strip_suffix("-trigger")).filter(|it| !inside.contains(it))
    {
        // What is in the text of a game is no menu of ours.
        if !key.starts_with("#!") {
            let what = "no scene shows this menu open, so nothing checks what is in it. Add one to `SCENES`".to_owned();
            found.insert(
                Finding {
                    rule: "no-scene",
                    place: format!("menu {key}"),
                    what,
                    ..Finding::default()
                },
                "the source".to_owned(),
            );
        }
    }
    hold(&["no-scene"], found);
}

#[test]
fn a_key_is_known_by_who_takes_it() {
    let code = r#"
        fn button(look: &Look, all: &[(u8, u8)], key: &'static str, name: &str) -> El { el().key(key) }
        impl Look { fn act(&self, key: &str) {} }
        fn draw(app: &App) {
            let small = |key, name| el();
            small("eye", "Hide");
            button(look, &[(1, 2)], "loop", "Loop");
            el().key("rows").child(Dialog::new("ask"));
            el().key(format!("row {at}")).label("Row");
        }
    "#;
    let mut takers = Takers::default();
    takers.read("view/it.rs", code);
    let keys: Vec<_> = source::literals("view/it.rs", code)
        .into_iter()
        .filter(|it| is_key(it, &takers))
        .map(|it| it.words)
        .collect();
    assert_eq!(keys, ["eye", "loop", "rows", "ask", "row {at}"]);
    let seen = BTreeSet::from(["rows", "row 3"]);
    assert!(!takers.has("view/other.rs", "button", 2), "only its own file can use it");
    assert!(["ask-dialog", "switch ask", "ask"].iter().all(|it| plain(it) == "ask"));
    assert_eq!(
        (menu_of("snap-item3"), menu_of("ink-content"), menu_of("snap-trigger")),
        (Some("snap"), Some("ink"), None)
    );
    assert!(is_drawn("rows", &seen) && is_drawn("row {at}", &seen) && !is_drawn("loop", &seen));
}
