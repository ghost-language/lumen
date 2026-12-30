//! The rules about names on things: what a tooltip says, what VoiceOver calls something, and that one name is one thing.

use std::collections::{BTreeMap, BTreeSet};

use rune_json::Value;

use super::super::{Finding, drawn, hold, place_of};
use super::guide;
use super::names::has_sentences;
use super::texts::{PRESSED, fits, parts_of, texts};

/// What can be used, and so has a name.
fn is_used(role: &str) -> bool {
    let more = ["slider", "spinbutton", "textbox", "combobox", "switch", "checkbox", "searchbox"];
    PRESSED.contains(&role) || more.contains(&role)
}

/// Every text of ours with what is put in later between its parts, to tell what is said by us and what by a game.
struct Ours {
    whole: BTreeSet<&'static str>,
    parts: Vec<Vec<&'static str>>,
}

impl Ours {
    fn new() -> Ours {
        let all = texts().iter().map(|it| it.words.as_str());
        let mut ours = Ours { whole: BTreeSet::new(), parts: Vec::new() };
        for it in all {
            if !it.contains('{') {
                ours.whole.insert(it);
                continue;
            }
            let parts = parts_of(it);
            // One that is nearly all put in later says nothing of who said it.
            if parts.iter().map(|it| it.len()).sum::<usize>() > 3 {
                ours.parts.push(parts);
            }
        }
        ours
    }

    /// Whether this is a text of ours, with something put in.
    fn has(&self, words: &str) -> bool {
        self.whole.contains(words) || self.parts.iter().any(|it| fits(words, it))
    }
}

/// What is wrong with a tooltip. `name` is what is drawn on the thing itself.
fn tooltip(help: &str, name: &str, most: usize) -> Option<String> {
    let long = help.lines().map(|it| it.chars().count()).max().unwrap_or(0);
    if long > most {
        return Some(format!("`{help}` has {long} letters, and a tooltip at most {most}"));
    }
    (help.trim_end_matches('…') == name.trim_end_matches('…')).then(|| {
        format!("`{help}` is there to be read already. Say what the name doesn't, or nothing")
    })
}

/// The first word of what is a sentence or an instruction, and no name.
const TELLS: [&str; 12] = [
    "Click",
    "Double-click",
    "Drag",
    "Press",
    "Hold",
    "Type",
    "How",
    "Which",
    "What",
    "Where",
    "Whether",
    "When",
];

/// The word that VoiceOver says after a name by itself.
fn word_of(role: &str) -> &str {
    match role {
        "textbox" | "searchbox" => "field",
        "menuitem" | "menuitemradio" | "menuitemcheckbox" | "option" => "item",
        "combobox" => "menu",
        "spinbutton" => "field",
        it => it,
    }
}

/// What is wrong with a label by itself.
fn label(name: &str, role: &str) -> Option<String> {
    let last = name.rsplit(' ').next().unwrap_or_default();
    let first = name.split(' ').next().unwrap_or_default();
    if name != name.trim() || name.contains("  ") {
        return Some(format!("`{}` has a space too many", name.trim()));
    }
    // A new tab is called so itself.
    if name.contains(' ') && name != "New Tab" && last.eq_ignore_ascii_case(word_of(role)) {
        return Some(format!("`{name}`: VoiceOver says `{}` by itself", word_of(role)));
    }
    if name.contains(' ') && TELLS.contains(&first) || has_sentences(name) || name.ends_with('.') {
        return Some(format!(
            "`{name}` tells what to do or what it does. A label is a name, and the rest is its help"
        ));
    }
    None
}

/// What is wrong with a label beside what VoiceOver says of its state.
fn state(name: &str, states: &[&str]) -> Option<String> {
    let first = name.split(' ').next().unwrap_or_default();
    let is_pressed = states.iter().any(|it| ["pressed", "checked", "toggled"].contains(it));
    // *Lock to Tile* is a way to draw, and no layer.
    let turns =
        ["Show", "Hide", "Lock", "Unlock"].contains(&first) && !name.starts_with("Lock to ");
    (is_pressed && turns).then(|| {
        format!("`{name}` says already what will happen, and it is heard as pressed as well. Call it what it is, or don't give it a state")
    })
}

/// A name without what a scene happens to have in it.
fn without_numbers(name: &str) -> String {
    let mut plain = String::new();
    for it in name.chars() {
        match it {
            '0'..='9' if plain.ends_with('N') => {}
            '0'..='9' => plain.push('N'),
            _ => plain.push(it),
        }
    }
    plain
}

/// The buttons and what they are in. A switch of the settings may be called *Show welcome screen*: on is yes.
fn states_in(it: &Value, all: &mut Vec<(String, String, Vec<String>)>) {
    let word = |name: &str| it[name].as_str().unwrap_or_default().to_owned();
    it["children"].as_array().into_iter().flatten().for_each(|it| states_in(it, all));
    if word("role") != "button" {
        return;
    }
    let states = it["states"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| it.as_str().map(str::to_owned));
    all.push((word("key"), word("name"), states.collect()));
}

#[test]
fn everything_has_a_name_that_says_what_it_is() {
    let (ours, most) = (Ours::new(), guide::longest_tooltip(guide::PAGE));
    let mut found: BTreeMap<Finding, String> = BTreeMap::new();
    for it in drawn() {
        let mut say = |rule, place: String, what| {
            found
                .entry(Finding { rule, place, what, ..Finding::default() })
                .or_insert_with(|| it.scene.to_owned());
        };
        let mut rows: BTreeMap<(&str, &str, String, &str), usize> = BTreeMap::new();
        for (at, one) in it.all.iter().enumerate() {
            if one.exiting || one.inert {
                continue;
            }
            let inside = it.all[at + 1..].iter().take_while(|it| it.path.starts_with(&one.path));
            let drawn: Vec<_> = inside.filter_map(|it| it.text.as_deref()).collect();
            let shown = drawn.first().copied().or(one.text.as_deref()).unwrap_or_default();
            // The tooltip of words that are cut off is those words, however many. `measured` asks for it.
            let own = one.text.as_deref().unwrap_or_default().trim_matches('…').trim();
            let is_whole = one.truncate && one.help.as_deref().is_some_and(|it| it.contains(own));
            if let Some(help) = one.help.as_deref().filter(|it| !is_whole && ours.has(it)) {
                // What is drawn there goes away as somebody types, and is cut off where a tab or a row is narrow.
                let is_field = it.all[at..]
                    .iter()
                    .take_while(|it| it.path.starts_with(&one.path))
                    .any(|it| it.role == "textbox");
                let is_cut = is_field || ["tab", "alert"].contains(&one.role);
                tooltip(help, if is_cut { "" } else { shown }, most)
                    .into_iter()
                    .for_each(|it| say("tooltip", place_of(&one.path), it));
            }
            if !is_used(one.role) {
                continue;
            }
            let name = one.accessible_name.as_deref().unwrap_or_default();
            if ours.has(name) || ours.has(name.trim()) {
                label(name, one.role)
                    .into_iter()
                    .for_each(|it| say("label", place_of(&one.path), without_numbers(&it)));
            }
            // Pages beside each other have the same things, each its own. A name with something put in says which it is.
            if ours.whole.contains(name) && !one.disabled {
                let page =
                    one.path.split('/').find(|it| it.starts_with("pane ")).unwrap_or_default();
                *rows.entry((one.role, page, place_of(&one.path), name)).or_default() += 1;
            }
        }
        for ((_, _, place, name), count) in rows {
            if count > 1 {
                let what = format!(
                    "several are called `{}` and nothing else. Say which one each is about: `{0} main.gs`",
                    without_numbers(name)
                );
                say("label", place, what);
            }
        }
        let mut all = Vec::new();
        states_in(&it.heard, &mut all);
        for (key, name, states) in &all {
            let states: Vec<_> = states.iter().map(String::as_str).collect();
            state(name, &states)
                .into_iter()
                .for_each(|it| say("label", place_of(key), without_numbers(&it)));
        }
    }
    hold(&["tooltip", "label"], found);
}

#[test]
fn a_tooltip_says_what_the_name_does_not() {
    assert!(tooltip("Play", "", 75).is_none(), "an icon says its name");
    assert!(tooltip("Steps through the selected palette colors", "Shading", 75).is_none());
    assert!(tooltip("New Map", "Map", 75).is_none());
    assert!(tooltip("Color Theme…", "Color Theme", 75).is_some());
    assert!(tooltip(&"a".repeat(76), "", 75).is_some());
    assert!(
        tooltip(&format!("{}\n{}", "a".repeat(70), "b".repeat(70)), "", 75).is_none(),
        "two lines"
    );
}

#[test]
fn a_label_is_a_name() {
    for right in
        ["Volume", "Hide Layer Shadow", "Close main.gs", "What's New", "New Tab", "Tab size"]
    {
        assert_eq!(label(right, "button"), None);
    }
    for (wrong, role) in [
        ("Play button", "button"),
        ("Name field", "textbox"),
        ("Drag to move it", "slider"),
        ("Which tiles block", "button"),
        ("Undo ", "button"),
        ("Sets it.", "switch"),
    ] {
        assert!(label(wrong, role).is_some(), "{wrong}");
    }
    assert!(state("Hide Grid", &["pressed"]).is_some());
    assert!(
        state("Grid", &["pressed"]).is_none()
            && state("Lock to Tile", &["pressed"]).is_none()
            && state("Hide Grid", &["focusable"]).is_none()
    );
}
