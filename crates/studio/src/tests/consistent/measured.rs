//! What is measured: contrast, room, distances, sizes, corners, letters and colors.
//!
//! `measured/seen.rs` has what somebody sees at once or can't get past, and `measured/scale.rs` what is in the tables of the
//! style guide. A rule takes one [`Window`] and tells each thing that is wrong. Every rule is about whatever is in the
//! window, so one for something new needs nothing here. What a rule leaves out is a kind of thing, with its reason.

use std::rc::Rc;

use rune::ElementInfo;

use super::*;
use crate::theme::Look;
use crate::view::settings::Page;

mod scale;
mod seen;

/// A window as it was drawn, and what the rules ask of it.
struct Window<'a> {
    how: How,
    all: &'a [ElementInfo],
    heard: &'a Value,
    look: Rc<Look>,
    /// The elements in each one.
    parts: Vec<Vec<usize>>,
}

/// One thing that is wrong: the rule, the element, and what to do.
struct Wrong {
    rule: &'static str,
    at: String,
    what: String,
    /// Which element it is, if `at` is a whole view.
    of: String,
}

type Rule = fn(&Window, &mut Vec<Wrong>);

/// Things that can be pressed or changed.
const CONTROLS: [&str; 12] = [
    "button",
    "link",
    "radio",
    "checkbox",
    "switch",
    "slider",
    "spinbutton",
    "textbox",
    "combobox",
    "tab",
    "option",
    "treeitem",
];

/// What isn't the app's to decide, because it shows what somebody makes, or how large they want it: pictures, maps, notes,
/// letters of a font, code and what a terminal says.
const THEIRS: [&str; 10] = [
    "stage",
    "font-canvas",
    "roll",
    "arrangement",
    "preview-stage",
    "picture",
    "code-pane",
    "terminal-letters",
    "timeline-table",
    "sample",
];
/// What Rune draws by itself from a text: a page of Markdown, which has the letters and distances of `document::style`,
/// what changed in a file, and the numbers beside code. A page that is written on has the same letters and distances.
const TEXTS: [&str; 4] = ["words", "written", "diff", "gutter"];

impl<'a> Window<'a> {
    fn new(how: How, all: &'a [ElementInfo], heard: &'a Value) -> Window<'a> {
        let mut parts = vec![Vec::new(); all.len()];
        for (at, it) in all.iter().enumerate() {
            if let Some(around) = it.parent {
                parts[around].push(at);
            }
        }
        // Another theme may be looked at than the one that the window began with.
        let grounds: Vec<_> = all.iter().filter_map(|it| it.effective_fill).take(1).collect();
        let is_dark = how != How::Light;
        let is_other = grounds.contains(&Look::of(!is_dark).shell);
        Window { how, all, heard, look: Look::of(is_dark != is_other), parts }
    }

    /// Whether somebody can see it, or some of it.
    fn is_seen(&self, at: usize) -> bool {
        let it = &self.all[at];
        let [_, _, wide, tall] = it.visible;
        let is_there = !it.virtual_extent && !it.exiting && !it.moving;
        is_there && it.opacity * it.layer_opacity > 0.05 && wide > 0.0 && tall > 0.0
    }

    /// It, and all that it is in.
    fn around(&self, at: usize) -> impl Iterator<Item = &'a ElementInfo> {
        let all = self.all;
        std::iter::successors(Some(at), move |at| all[*at].parent).map(move |at| &all[at])
    }

    /// It, and all that is in it.
    fn within(&self, at: usize) -> Vec<usize> {
        let mut found = vec![at];
        let mut next = 0;
        while let Some(at) = found.get(next) {
            found.extend(&self.parts[*at]);
            next += 1;
        }
        found
    }

    fn is_in(&self, at: usize, places: &[&str]) -> bool {
        // A key may say of which one it is after its first word.
        let is_it = |key: &str| places.contains(&key.split(' ').next().unwrap_or_default());
        self.around(at).filter_map(|it| it.key.as_deref()).any(is_it)
    }

    /// Whether it has words that are to be read, and not only a sign such as a dash.
    fn is_word(&self, at: usize) -> bool {
        let it = &self.all[at];
        it.text_style.is_some()
            && it.text.as_ref().is_some_and(|it| it.chars().any(char::is_alphanumeric))
    }

    fn theme(&self) -> &'static str {
        if self.look.is_dark { "in the dark" } else { "in the light" }
    }
}

/// One step of a path, without what is only in this scene or on this computer: names of files, and numbers.
fn step(step: &str) -> String {
    let step = step.trim_start_matches("#!").trim_end_matches("-scroll-area");
    // Rune names what scrolls by itself, and each computer has fonts of its own.
    if step.starts_with("scroll-") {
        return String::new();
    } else if step.starts_with("font ") {
        return "font *".to_owned();
    }
    let is_file = |word: &str| {
        let ending = word.rsplit_once('.').map(|it| it.1);
        word.contains("%2F")
            || word.contains(':')
            || ending.is_some_and(|it| it.starts_with(char::is_alphabetic))
    };
    let words = step.split(' ').map(|word| {
        if is_file(word) {
            return "*".to_owned();
        }
        let mut told = String::new();
        for it in word.chars() {
            match it {
                '0'..='9' if told.ends_with('N') => {}
                '0'..='9' => told.push('N'),
                _ => told.push(it),
            }
        }
        told
    });
    words.collect::<Vec<_>>().join(" ").trim_end().to_owned()
}

fn steps(path: &str) -> Vec<String> {
    let named = path.split('/').filter(|it| it.starts_with("#!") || !it.starts_with('#'));
    let named = named.filter(|it| *it != "kit-root");
    named.map(step).filter(|it| !it.is_empty()).collect()
}

/// Where one element is: the last keys around it.
fn place(path: &str) -> String {
    let steps = steps(path);
    steps[steps.len().saturating_sub(3)..].join(" > ")
}

/// Keys that say only that there is a window, a page or a side, which is true of everything.
const FRAME: [&str; 22] = [
    "shell",
    "split",
    "main-column",
    "main-row",
    "main-pane",
    "main",
    "desk-room",
    "desk",
    "page-pane",
    "pages",
    "inside",
    "page",
    "body",
    "pane-body",
    "sidebar-pane",
    "sidebar",
    "pane-content",
    "panel-pane",
    "group",
    "scroll",
    "page of *",
    "page of",
];

/// The view that something is in: a panel, an editor or a dialog. It is for what a view has in many places, so that a
/// line in the list is one thing to do.
fn view(path: &str) -> String {
    let steps = steps(path);
    if let Some(panel) = steps.iter().find_map(|it| it.strip_prefix("inside ")) {
        return format!("panel {}", panel.split(' ').next().unwrap_or_default());
    }
    // All of these are made in one place, and so are put right in one place.
    let has = |start: &str| steps.iter().any(|it| it.starts_with(start));
    let is_page =
        |it: &String| it.ends_with(" Font") || Page::of(it.trim_start_matches("page ")).is_some();
    if has("page-head") || has("panel-tabs") || has("group ") || has("under") {
        return "tabs and heads".to_owned();
    } else if has("settings-") || steps.iter().any(is_page) {
        return "settings".to_owned();
    } else if steps.iter().any(|it| it.ends_with("-layer") && it != "palette-layer") {
        return "dialogs".to_owned();
    }
    let is_frame = |it: &str| {
        FRAME.contains(&it)
            || ["pane N", "room N", "group ", "scroll-"].iter().any(|start| it.starts_with(start))
    };
    let mut named = steps.iter().map(|it| it.as_str()).filter(|it| !is_frame(it) && *it != "*");
    let first = named.next().unwrap_or("window").trim_end_matches(" *");
    first.trim_start_matches("page of ").trim_end_matches("-layer").to_owned()
}

/// What each rule finds in every scene.
fn all_wrong(rules: &[Rule]) -> Vec<(Finding, String)> {
    let mut found = Vec::new();
    for it in drawn() {
        let window = Window::new(it.how, &it.all, &it.heard);
        let mut wrong = Vec::new();
        rules.iter().for_each(|rule| rule(&window, &mut wrong));
        let scene =
            if it.how == How::Small { format!("{}, small", it.scene) } else { it.scene.to_owned() };
        found.extend(wrong.into_iter().map(|it| {
            (Finding { rule: it.rule, place: it.at, what: it.what, of: it.of }, scene.clone())
        }));
    }
    found
}

#[test]
fn everything_is_told_apart_and_read_and_reached() {
    hold(&seen::NAMES, all_wrong(&seen::RULES));
}

#[test]
fn everything_has_the_sizes_of_the_style_guide() {
    hold(
        &scale::NAMES,
        all_wrong(&scale::RULES).into_iter().chain(scale::bare_colors()).chain(scale::same_part()),
    );
}

/// What a rule finds in a window with only this in it, for its proof.
fn found(rule: Rule, how: How, show: fn(&Look) -> rune::El) -> Vec<String> {
    let mut wrong = Vec::new();
    looked_at(how, show, |window| rule(window, &mut wrong));
    wrong.into_iter().map(|it| it.what).collect()
}

/// Looks at a window with only this in it.
fn looked_at(how: How, show: fn(&Look) -> rune::El, look: impl FnOnce(&Window)) {
    struct Only(How, fn(&Look) -> rune::El);
    let view = |it: &Only, _: &mut Cx<Only>| {
        let look = Look::of(it.0 != How::Light);
        let ground = rune::col().w_full().h_full().items_start().fill(look.page);
        ground.child((it.1)(&look))
    };
    let env = Env::new(how != How::Light, 1.0);
    let mut window = Runtime::new(Only(how, show), view, (400.0, 300.0), env);
    FONTS.iter().for_each(|font| drop(window.add_static_font(font)));
    window.set_font_families(FAMILIES.0, FAMILIES.1);
    window.window_focus(true);
    for _ in 0..3 {
        window.frame(1.0 / 60.0);
    }
    let (all, heard) = (window.elements(), window.accessibility_json());
    look(&Window::new(how, &all, &heard));
}

#[test]
fn a_place_has_nothing_of_a_scene_or_a_computer() {
    let path = "#0/shell/#!pane 0/page of resources%2Fhero.sprite/sprite/#3/options/save 12";
    assert_eq!(place(path), "sprite > options > save N");
    assert_eq!(view(path), "sprite");
    assert_eq!(place("card/Recent/%2Fhome%2Fada%2Fgames"), "card > Recent > *");
    assert_eq!(place("scroll-9f0c/fonts/font DejaVu Sans"), "fonts > font *");
    assert_eq!(view("shell/inside Files /files/main.gs"), "panel Files");
}
