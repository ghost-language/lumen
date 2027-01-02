//! Whatever can be pressed can be reached without a pointer, and does the same then.

use std::sync::Mutex;

use super::scrolling::{PLAYS, picture};
use super::*;
use crate::app::SCENES;
use crate::text_act::TextAct;

/// What is pressed or turned.
const ROLES: [&str; 13] = [
    "button",
    "slider",
    "tab",
    "checkbox",
    "switch",
    "radio",
    "option",
    "link",
    "treeitem",
    "combobox",
    "gridcell",
    "menuitem",
    "spinbutton",
];

/// What Tab doesn't stop at, as the keys get there in another way.
const OTHERWISE: [&str; 17] = [
    // The arrows go through these while the keys are in a field.
    "/found-rows/",
    "/name-rows/",
    "/found-in-new-tab/",
    "/list-of-models/",
    "/offers/",
    // These are menus, which have the keys while they are open.
    "/fixes/",
    "/tool-group/",
    // The arrows go through the list.
    "/font-characters/",
    "/pack-items/",
    "/files/",
    // What stands in a text, each with a command: *Edit Color…*, *Unfold* and *Next Problem*.
    "/sheet/swatch ",
    "/sheet/folded ",
    "/sheet/said ",
    "/sheet/under",
    // The field of a variable is where Tab stops.
    "/variables/#!variable ",
    // Rune draws a comparison, and has no keys for what opens the lines between.
    "/inner/expand/",
    "/inner/all",
];

fn is_otherwise(path: &str) -> bool {
    // A tab is closed with ⌘W or from its menu, as everywhere else.
    let is_close = path.ends_with("/close") && path.contains("tab");
    is_close || OTHERWISE.iter().any(|it| path.contains(it))
}

/// What Tab can't reach in the picture of the app with that name.
fn out_of_reach(show: fn(&mut App)) -> Vec<String> {
    let window = picture(show);
    let all = window.elements();
    let without = all.iter().filter(|it| {
        ROLES.contains(&it.role) && !it.focusable && !it.disabled && !it.inert && !it.exiting
    });
    let without = without.filter(|it| !is_otherwise(&it.path));
    without.map(|it| format!("{} {:?}", it.path, it.label)).collect()
}

#[test]
fn whatever_can_be_pressed_can_be_reached() {
    // In `alone` the side is closed, and nothing in it is there for anybody.
    let scenes = SCENES.iter().filter(|it| !PLAYS.contains(&it.0) && it.0 != "alone");
    let scenes: Vec<_> = scenes.collect();
    let all = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for part in scenes.chunks(scenes.len().div_ceil(4)) {
            let all = &all;
            scope.spawn(move || {
                for (scene, show) in part {
                    let those = out_of_reach(*show);
                    all.lock().unwrap().extend(those.iter().map(|it| format!("{scene}: {it}")));
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    assert!(all.is_empty(), "Tab can't reach these:\n{}", all.join("\n"));
}

/// Gives the keys to something, as Tab does.
fn go_to(window: &mut Runtime<App>, key: &'static str) {
    window.update(move |_, tx| tx.focus(key, true));
    settle(window);
    assert!(at(window).ends_with(key), "{key} has the keys, not {}", at(window));
}

/// What has the keys.
fn at(window: &mut Runtime<App>) -> String {
    let mut at = None;
    window.update(|_, tx| at = tx.focused().map(str::to_owned));
    at.unwrap_or_default()
}

fn scene(name: &str) -> Runtime<App> {
    picture(SCENES.iter().find(|it| it.0 == name).unwrap().1)
}

fn space(window: &mut Runtime<App>) {
    type_key(window, Key::Text(" ".into()));
}

#[test]
fn tab_comes_to_what_an_editor_has() {
    let has = [
        ("sprite", &["tool ", "color ", "cel ", "eye"][..]),
        ("song-instrument", &["part-", "knob", "mute-", "song-ruler"]),
        ("map", &["Stamp", "map-layer "]),
        ("particles", &["size-curve", "color-stops", "direction-dial", "emitter"]),
    ];
    for (name, keys) in has {
        let mut window = scene(name);
        let mut seen = Vec::new();
        for _ in 0..160 {
            type_key(&mut window, Key::Tab);
            seen.push(at(&mut window));
        }
        for key in keys {
            assert!(seen.iter().any(|it| it.contains(key)), "{name}: no {key} in {seen:#?}");
        }
    }
}

#[test]
fn the_arrows_go_through_colors_and_cels() {
    let mut window = scene("sprite");
    go_to(&mut window, "color 1");
    type_key(&mut window, Key::Right);
    assert!(at(&mut window).ends_with("color 2"), "{}", at(&mut window));
    space(&mut window);
    let sprite = window.state.sprite().unwrap();
    assert_eq!(window.state.art.tools.front, sprite.colors()[2]);

    go_to(&mut window, "frame 0");
    type_key(&mut window, Key::Right);
    space(&mut window);
    assert_eq!(window.state.sprite().unwrap().document.frame(), 1);
    // The first tool is one stop, and the arrows go to the others.
    go_to(&mut window, "tool 0");
    type_key(&mut window, Key::Down);
    assert_eq!(at(&mut window), "tool 1");
    // Escape goes back to the picture, where the arrows are for something else.
    type_key(&mut window, Key::Escape);
    assert_eq!(at(&mut window), "");
}

#[test]
fn a_direction_is_turned_with_the_arrows() {
    let mut window = scene("particles");
    let angle = |window: &Runtime<App>| {
        window.state.particles().unwrap().settings().direction.to_degrees().round()
    };
    go_to(&mut window, "direction-dial");
    let before = angle(&window);
    type_key(&mut window, Key::Left);
    assert_eq!(angle(&window), before + 1.0);
    type_key(&mut window, Key::Right);
    assert_eq!(angle(&window), before);
    type_key(&mut window, Key::Home);
    assert_eq!(angle(&window), 0.0);

    // The points of a curve are chosen, changed, added and taken away.
    let sizes = |window: &Runtime<App>| window.state.particles().unwrap().sizes();
    go_to(&mut window, "size-curve");
    type_key(&mut window, Key::Left);
    type_key(&mut window, Key::Left);
    let (count, first) = (sizes(&window).len(), sizes(&window)[0].value);
    type_key(&mut window, Key::Up);
    assert!(sizes(&window)[0].value > first);
    type_key(&mut window, Key::Enter);
    assert_eq!(sizes(&window).len(), count + 1);
    type_key(&mut window, Key::Delete);
    assert_eq!(sizes(&window).len(), count);
}

#[test]
fn a_knob_is_turned_with_the_arrows() {
    use crate::song::{Part, Turned};
    let mut window = scene("song-instrument");
    // Each step changes something, also where a dial has only a few places.
    let dials = Part::all().flat_map(|part| {
        part.dials().iter().enumerate().filter(|it| !it.1.is_word()).map(move |it| (part, it))
    });
    for (part, (at, dial)) in dials {
        let turned = Turned::Dial(part, at);
        window.update(move |app, _| app.song_art.part = part);
        settle(&mut window);
        let value = |window: &Runtime<App>| window.state.song().unwrap().value(turned);
        let key: &'static str = String::leak(format!("knob-{turned:?}"));
        go_to(&mut window, key);
        type_key(&mut window, Key::Home);
        assert_eq!(value(&window), dial.low);
        type_key(&mut window, Key::Up);
        assert!(value(&window) > dial.low, "{} {}", part.name(), dial.name);
        type_key(&mut window, Key::End);
        assert_eq!(value(&window), dial.high);
        type_key(&mut window, Key::Delete);
        assert_eq!(value(&window), dial.start);
    }
}

#[test]
fn a_color_in_code_is_picked_without_a_pointer() {
    let mut window = scene("swatches");
    let editor = window.state.text().unwrap();
    let here = editor.known().swatches[0].range.start;
    window.update(move |app, tx| {
        app.text_mut().unwrap().set_carets(&[[here, here]]);
        TextAct::Color.run(app, tx);
    });
    settle(&mut window);
    assert_eq!(window.state.picking_now().unwrap().1.range.start, here);
}
