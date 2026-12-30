//! What VoiceOver hears of the window, and how large what can be pressed is.

use std::sync::Mutex;

use rune_json::Value;

use super::scrolling::{PLAYS, picture};
use super::*;
use crate::app::SCENES;

/// How large something has to be to be pressed well, in points. It can be drawn smaller.
const LEAST: f32 = 20.0;

/// What is smaller, and isn't Lumen's or stands in a text, as a link does.
const SMALLER: [&str; 5] = ["fold-", "input", "hue", "go ", "get-key"];

/// What is filled like that for another reason: the song plays, which the name says, *Stop*, and there is
/// nothing to send yet.
const FILLED: [&str; 2] = ["play-song", "send"];

/// Something in the window, as VoiceOver has it.
struct Heard {
    role: String,
    key: String,
    name: String,
    states: Vec<String>,
    /// The role and the name of what it is in.
    within: Vec<(String, String)>,
}

fn heard(it: &Value, within: &[(String, String)], all: &mut Vec<Heard>) {
    let word = |name: &str| it[name].as_str().unwrap_or_default().to_owned();
    let states = it["states"].as_array().map_or(&[][..], |it| it);
    let states = states.iter().filter_map(|it| it.as_str().map(str::to_owned)).collect();
    let (role, name) = (word("role"), word("name"));
    let mut inside = within.to_vec();
    inside.push((role.clone(), name.clone()));
    all.push(Heard { role, key: word("key"), name, states, within: within.to_vec() });
    for child in it["children"].as_array().into_iter().flatten() {
        heard(child, &inside, all);
    }
}

fn all_heard(window: &Runtime<App>) -> Vec<Heard> {
    let mut all = Vec::new();
    heard(&window.accessibility_json(), &[], &mut all);
    all
}

/// What is wrong in a picture of the app.
fn wrong_in(show: fn(&mut App)) -> Vec<String> {
    let window = picture(show);
    let mut wrong = Vec::new();
    let all = all_heard(&window);
    for it in &all {
        if it.role == "radio" {
            let group = it.within.iter().rev().find(|it| it.0 == "radiogroup");
            if group.is_none_or(|it| it.1.is_empty()) {
                wrong.push(format!("{} is in no group with a name", it.key));
            }
        }
        if it.role == "separator" && it.name.is_empty() && it.key.contains("grip") {
            wrong.push(format!("{} has no name", it.key));
        }
    }
    let look = Look::of(true);
    for it in window.elements() {
        let key = it.key.as_deref().unwrap_or(&it.path);
        let is_pressed = ["button", "tab", "radio", "option", "treeitem"].contains(&it.role);
        if !is_pressed || it.inert || it.exiting {
            continue;
        }
        let small = it.rect[2].min(it.rect[3]);
        if !it.disabled
            && small > 0.0
            && small < LEAST
            && !SMALLER.iter().any(|it| key.starts_with(it))
        {
            wrong.push(format!("{key} is {} × {}", it.rect[2], it.rect[3]));
        }
        // Whatever is filled as what is chosen says that it is.
        if it.fill == look.select && !FILLED.contains(&key) {
            let is_told = all.iter().filter(|other| other.key == key).any(|it| {
                it.states.iter().any(|it| ["selected", "checked", "expanded"].contains(&&**it))
            });
            if !is_told {
                wrong.push(format!("{key} looks chosen, and nobody hears it"));
            }
        }
    }
    wrong
}

#[test]
fn what_is_seen_is_heard_and_can_be_pressed() {
    let scenes = SCENES.iter().filter(|it| !PLAYS.contains(&it.0) && it.0 != "alone");
    let scenes: Vec<_> = scenes.collect();
    let all = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for part in scenes.chunks(scenes.len().div_ceil(4)) {
            let all = &all;
            scope.spawn(move || {
                for (scene, show) in part {
                    let those = wrong_in(*show);
                    all.lock().unwrap().extend(those.iter().map(|it| format!("{scene}: {it}")));
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    assert!(all.is_empty(), "{}", all.join("\n"));
}
