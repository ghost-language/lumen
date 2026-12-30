//! The tables of the style guide: letters, colors, distances, heights, corners and icons.

use std::collections::{BTreeMap, BTreeSet};

use rune::{El, TextStyle, col, el, icon, row, text};

use super::seen::hex;
use super::*;
use crate::theme::*;

pub const NAMES: [&str; 10] = [
    "letters",
    "color",
    "corner",
    "icon-size",
    "height",
    "distance",
    "line-up",
    "side",
    "same-part",
    "bare-color",
];
pub const RULES: [Rule; 8] =
    [letters, colors, corners, icon_sizes, heights, distances, line_up, sides];

/// The styles there are, by the names that `theme.rs` has for them.
const STYLES: [(&str, TextStyle); 12] = [
    ("HERO", HERO),
    ("PAGE", PAGE),
    ("BRAND", BRAND),
    ("PART", PART),
    ("TITLE", TITLE),
    ("BODY", BODY),
    ("BUTTON", BUTTON),
    ("HEADING", HEADING),
    ("SMALL", SMALL),
    ("KEY", KEY),
    ("BADGE", BADGE),
    ("CODE", CODE),
];
/// They paint something that has its own colors in light and dark: the picture of a new game.
const PICTURES: [&str; 1] = ["new_game.rs"];
const DISTANCES: [f32; 8] = [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0];
const CORNERS: [(&str, f32); 5] =
    [("4", 4.0), ("ROUND", ROUND), ("CONTROL", CONTROL), ("BLOCK", BLOCK), ("CARD", CARD)];
const ICONS: [f32; 4] = [12.0, 14.0, 16.0, 18.0];
const HEIGHTS: [f32; 3] = [24.0, 28.0, 32.0];

/// The one that is nearest, and the smaller one of two that are as near.
fn nearest(all: &[f32], to: f32) -> f32 {
    let far = |it: &&f32| (((**it - to).abs() * 100.0) as i32, **it as i32);
    all.iter().min_by_key(far).copied().unwrap_or(to)
}

fn is_near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.06
}

/// What a rule about a table looks at: what is seen, and isn't what somebody makes, or a text that Rune sets.
fn ours<'a>(window: &'a Window) -> impl Iterator<Item = (usize, &'a ElementInfo)> {
    let all = window.all.iter().enumerate();
    // The light one has the same sizes, and the small one only some of them.
    let is_asked = window.how == How::Dark;
    let is_ours =
        |at| window.is_seen(at) && !window.is_in(at, &THEIRS) && !window.is_in(at, &TEXTS);
    all.filter(move |(at, _)| is_asked && is_ours(*at))
}

/// **13 points for the interface, never less than 10.** Use the styles in `theme.rs` and no others.
fn letters(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in ours(window) {
        let Some(is) = it.text_style.as_ref().filter(|_| window.is_word(at)) else { continue };
        // How large code is drawn, and what a game prints, is for people to choose.
        if window.is_in(at, &["code-room", "printed"]) {
            continue;
        }
        let is_it =
            |style: &TextStyle| is_near(style.size, is.size) && is_near(style.weight, is.weight);
        if is.size < 10.0 {
            let what =
                format!("letters of {} points are too small to read. 10 is the least", is.size);
            wrong.push(Wrong { rule: "letters", at: view(&it.path), what, of: place(&it.path) });
        } else if !STYLES.iter().any(|(_, style)| is_it(style)) {
            let far = |style: &TextStyle| {
                ((style.size - is.size).abs() * 100.0 + (style.weight - is.weight).abs()) as i32
            };
            let (name, _) = STYLES.iter().min_by_key(|(_, style)| far(style)).unwrap();
            let what = format!(
                "letters of {} points and weight {} are no style of `theme.rs`. The nearest is `{name}`",
                is.size, is.weight
            );
            wrong.push(Wrong { rule: "letters", at: view(&it.path), what, of: place(&it.path) });
        }
    }
}

/// **Colors come from `theme.rs`.** What is filled may show a color that somebody chose, so this is about words and icons.
fn colors(window: &Window, wrong: &mut Vec<Wrong>) {
    let look = &window.look;
    let tints =
        [look.red, look.amber, look.green, look.blue, look.purple, look.cyan].map(|it| it.ink);
    let mut all = vec![look.ink, look.prose, look.soft, look.muted, look.faint];
    all.extend([look.kit.c.text_contrast, look.page]);
    all.extend(tints);
    let is_ours =
        |ink: rune::Color| all.iter().any(|it| hex(*it) == hex(ink) && (it.a - ink.a).abs() < 0.01);
    for (at, it) in window.all.iter().enumerate() {
        let is_icon = it.role == "icon";
        let is_left_out =
            window.how == How::Small || window.is_in(at, &THEIRS) || window.is_in(at, &TEXTS);
        if is_left_out || !window.is_seen(at) || !(is_icon || window.is_word(at)) {
            continue;
        }
        let Some(ink) = it.text_color.filter(|it| it.a > 0.0) else { continue };
        if !window.is_on_picture(at, ink) && !is_ours(ink) {
            let what = format!(
                "{} isn't a color of `Look` {}. Take the one that means what this means",
                ink.hex(),
                window.theme()
            );
            wrong.push(Wrong { rule: "color", at: place(&it.path), what, of: String::new() });
        }
    }
}

/// How round something is, if that is none of the table: its number, and what it could have.
fn no_corner(radius: f32, wide: f32, tall: f32) -> Option<&'static str> {
    let least = wide.min(tall);
    let is_it = CORNERS.iter().any(|(_, it)| is_near(*it, radius));
    // Half its height, a tile, and what is as small as a dot or a bar.
    let is_round = radius >= least / 2.0 - 0.1;
    let is_tile = is_near(wide, tall) && (radius - least * 0.27).abs() < 0.3;
    let sizes = CORNERS.map(|it| it.1);
    let near = nearest(&sizes, radius);
    let name = CORNERS.iter().find(|it| it.1 == near).map_or("4", |it| it.0);
    (radius > 0.0 && least > 8.0 && !is_it && !is_round && !is_tile).then_some(name)
}

/// Corners are of the table, and what is inside is never rounder than what it is in.
fn corners(window: &Window, wrong: &mut Vec<Wrong>) {
    for (_, it) in ours(window) {
        let [x, y, wide, tall] = it.rect;
        if let Some(name) = no_corner(it.radius, wide, tall) {
            let what = format!(
                "a corner of {} isn't in the style guide. The nearest is `{name}`",
                it.radius
            );
            wrong.push(Wrong { rule: "corner", at: view(&it.path), what, of: place(&it.path) });
        }
        let is_line = |it: &ElementInfo| it.border_color.is_some_and(|it| it.a > 0.0);
        let is_drawn =
            |it: &ElementInfo| is_line(it) || it.effective_fill.is_some_and(|it| it.a > 0.0);
        let Some(around) = it.parent.map(|at| &window.all[at]).filter(|it| is_drawn(it)) else {
            continue;
        };
        let [left, top, broad, high] = around.rect;
        // In a corner: nearer to both sides than that corner is round.
        let room =
            (x - left).min(left + broad - x - wide).max((y - top).min(top + high - y - tall));
        let is_pill = it.radius >= wide.min(tall) / 2.0 - 0.1;
        if around.radius > 0.0
            && room < around.radius
            && it.radius > around.radius + 0.1
            && !is_pill
            && is_drawn(it)
        {
            let what = format!(
                "it has a corner of {}, and is in something with one of {}. Take the next smaller one",
                it.radius, around.radius
            );
            wrong.push(Wrong { rule: "corner", at: place(&it.path), what, of: String::new() });
        }
    }
}

/// Icons are 12, 14, 16 or 18, 62% of a tile, and 32 for the logo beside `HERO`.
fn icon_sizes(window: &Window, wrong: &mut Vec<Wrong>) {
    for (_, it) in ours(window).filter(|(_, it)| it.role == "icon") {
        let size = it.rect[2].max(it.rect[3]);
        let tile = it.parent.map_or(0.0, |at| window.all[at].rect[3]);
        let is_on_tile = (size - tile * 0.62).abs() < 0.1;
        // What turns while something is done is Rune's, and is as large as the letters beside it.
        let is_turning = it.loop_phase.is_some();
        if ICONS.contains(&size) || size == 32.0 || is_on_tile || is_turning {
            continue;
        }
        let what = format!(
            "an icon of {size} isn't in the style guide. The nearest is {}",
            nearest(&ICONS, size)
        );
        wrong.push(Wrong { rule: "icon-size", at: view(&it.path), what, of: place(&it.path) });
    }
}

/// Buttons, fields and rows have a height of the table.
fn heights(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in ours(window) {
        let what = match it.role {
            "button" => "a button",
            "textbox" | "combobox" | "spinbutton" => "a field",
            "treeitem" | "option" | "listitem" | "menuitem" => "a row",
            "tab" => "a tab",
            _ => continue,
        };
        let tall = it.rect[3];
        let is_part = window.around(at).skip(1).any(|it| CONTROLS.contains(&it.role));
        // A button of 20 is inside of another part, and what is taller has a picture or several lines in it.
        let is_it = [20.0, 35.0].iter().chain(&HEIGHTS).any(|it| is_near(*it, tall));
        if is_part || is_it || tall > 40.0 {
            continue;
        }
        let what = format!(
            "{what} is {tall} tall. The nearest in the style guide is {}",
            nearest(&HEIGHTS, tall)
        );
        wrong.push(Wrong { rule: "height", at: view(&it.path), what, of: place(&it.path) });
    }
}

/// What the style guide has inside of a button.
const BESIDE_WORDS: f32 = 11.0;

/// What a distance should be, if it is none of those there are. An edge may be a part of it.
fn no_distance(is: f32, edge: f32) -> Option<f32> {
    let edges = [0.0, edge];
    let is_it = |it: &f32| edges.iter().any(|edge| is_near(it + edge, is));
    let is_right = is <= 1.0 || is > 28.0 || DISTANCES.iter().any(is_it);
    (!is_right).then(|| nearest(&DISTANCES, is - edge))
}

/// Distances are 2, 4, 6, 8, 12, 16, 20 or 24.
fn distances(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in ours(window) {
        // The inside of a control that Rune draws is Rune's.
        let is_runes = window.around(at).skip(1).any(|it| CONTROLS.contains(&it.role));
        let view = view(&it.path);
        let mut tell = |is: f32, near: f32| {
            let what = format!(
                "a gap or a padding of {is} isn't in the style guide. The nearest is {near}"
            );
            wrong.push(Wrong { rule: "distance", at: view.clone(), what, of: place(&it.path) });
        };
        let edge = f32::from(it.border_color.is_some());
        for is in it.inset {
            // The buttons of Rune's kit have 11 beside their words, with or without a line around them.
            let is_kits = is_runes || it.role == "button" && is_near(is - edge, BESIDE_WORDS);
            if let Some(near) = no_distance(is, edge).filter(|_| !is_kits) {
                tell(is - edge, near);
            }
        }
        let Some(layout) = it.layout.filter(|_| window.parts[at].len() > 1) else { continue };
        let is_row = format!("{:?}", layout.direction).starts_with("Row");
        let is = layout.gap[usize::from(is_row)];
        if let Some(near) = no_distance(is, 0.0) {
            tell(is, near);
        }
    }
}

/// What is in one row is on one middle line.
fn line_up(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in ours(window) {
        if !it.layout.is_some_and(|it| format!("{:?}", it.direction).starts_with("Row")) {
            continue;
        }
        // Only what is one line tall: beside several lines an icon is on the first one.
        let is_one_line = |at: &usize| {
            let it = &window.all[*at];
            let is_low = it.role == "icon" || CONTROLS.contains(&it.role) && it.rect[3] <= 34.0;
            let is_line = |size: [f32; 2]| {
                it.text_style.as_ref().is_some_and(|it| size[1] <= it.line_height * 1.2)
            };
            window.is_seen(*at) && it.rect[3] > 0.0 && (is_low || it.text_size.is_some_and(is_line))
        };
        let row: Vec<_> = window.parts[at].iter().filter(|at| is_one_line(at)).collect();
        // What lies over each other was put at a place of its own.
        let is_after = |two: &[&usize]| {
            let [one, two] = [two[0], two[1]].map(|at| window.all[*at].rect);
            one[0] + one[2] <= two[0] + 0.5
        };
        let middles = row.iter().map(|at| window.all[**at].rect).map(|it| it[1] + it[3] / 2.0);
        let (least, most) =
            middles.fold((f32::MAX, f32::MIN), |it, at| (it.0.min(at), it.1.max(at)));
        if row.windows(2).all(is_after) && most - least > 1.0 {
            let what =
                "what is in this row isn't on one middle line. Give the row `items_center()`";
            wrong.push(Wrong {
                rule: "line-up",
                at: place(&it.path),
                what: what.to_owned(),
                of: String::new(),
            });
        }
    }
}

/// In a panel, words begin 12 from its side.
fn sides(window: &Window, wrong: &mut Vec<Wrong>) {
    for (panel, it) in ours(window) {
        let is_panel = it.key.as_deref().is_some_and(|it| it.starts_with("inside "));
        // A picture lies in the middle, and what a terminal says has a side of its own.
        if !is_panel {
            continue;
        }
        // What has an edge or a ground of its own, such as a field, keeps its words away from that. A row has none.
        let is_boxed = |at: usize| {
            let above = window.around(at).skip(1).take_while(|other| !std::ptr::eq(*other, it));
            above.into_iter().any(|it| {
                it.radius > 0.0
                    && (it.border_color.is_some() || it.effective_fill.is_some())
                    && !["treeitem", "option", "listitem"].contains(&it.role)
            })
        };
        let is_sign = |at: &usize| {
            let it = &window.all[*at];
            let is_one = it.role == "icon" || window.is_word(*at);
            is_one
                && !is_boxed(*at)
                && window.is_seen(*at)
                && !window.is_in(*at, &THEIRS)
                && !window.is_in(*at, &TEXTS)
        };
        let signs = window.within(panel).into_iter().filter(is_sign);
        let from = signs.map(|at| window.all[at].rect[0] - it.rect[0]).fold(f32::MAX, f32::min);
        if from < 28.0 && !is_near(from, 12.0) {
            let what = format!(
                "its words and icons begin {} from its side, and 12 is where they begin in each panel",
                from.round()
            );
            wrong.push(Wrong { rule: "side", at: view(&it.path), what, of: String::new() });
        }
    }
}

/// The same button has the same size wherever it is: one that is an icon alone, and has the same name.
pub fn same_part() -> Vec<(Finding, String)> {
    let mut all: BTreeMap<String, BTreeMap<String, &'static str>> = BTreeMap::new();
    for it in drawn() {
        let window = Window::new(it.how, &it.all, &it.heard);
        for (name, size) in icon_buttons(&window) {
            all.entry(name).or_default().entry(size).or_insert(it.scene);
        }
    }
    let one = |(name, sizes): (String, BTreeMap<String, &'static str>)| {
        let scenes = sizes.values().copied().collect::<BTreeSet<_>>();
        let sizes: Vec<_> = sizes.into_keys().collect();
        let what = format!(
            "this button is {}. The same one has the same size everywhere",
            sizes.join(", and ")
        );
        (
            Finding { rule: "same-part", place: name, what, ..Finding::default() },
            scenes.into_iter().collect::<Vec<_>>().join(", "),
        )
    };
    all.into_iter().filter(|it| it.1.len() > 1).map(one).collect()
}

/// The buttons that are only an icon, by their names, and how large each is.
fn icon_buttons(window: &Window) -> Vec<(String, String)> {
    let one = |(at, it): (usize, &ElementInfo)| {
        let within = window.within(at);
        let mut icons = within.iter().filter(|at| window.all[**at].role == "icon");
        let (image, more) = (window.all[*icons.next()?].rect[2], icons.next());
        let is_alone = more.is_none() && !within.iter().any(|at| window.is_word(*at));
        // A name with something in it of the person's, such as a file, isn't the name of a part.
        let name = it.accessible_name.clone()?;
        let is_part = it.role == "button"
            && !name.contains(|it: char| it.is_numeric() || "./:\"“".contains(it));
        let size = format!("{} × {} with an icon of {image}", it.rect[2], it.rect[3]);
        (is_alone && is_part).then_some((name, size))
    };
    ours(window).filter_map(one).collect()
}

/// `theme.rs` has every color, and nothing else names one. White and black are no names: they are for marks on a picture.
pub fn bare_colors() -> Vec<(Finding, String)> {
    let mut found = Vec::new();
    let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if file.is_dir() {
                // Tests compare colors, and are seen by nobody.
                if name != "tests" {
                    folders.push(file);
                }
            } else if name.ends_with(".rs")
                && !["theme.rs", "themes.rs", "tests.rs"].contains(&&*name)
                && !PICTURES.contains(&&*name)
            {
                let source = std::fs::read_to_string(&file).unwrap();
                if source.lines().any(names_a_color) {
                    let from = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");
                    let place = file.to_string_lossy().replace('\\', "/").replace(from, "");
                    let what = "it names a color by its number. Give it a name in `theme.rs`, one for the dark and one for the light".to_owned();
                    found.push((
                        Finding { rule: "bare-color", place, what, ..Finding::default() },
                        "the source".to_owned(),
                    ));
                }
            }
        }
    }
    found
}

/// Whether a line of a program has a color as a number in it.
fn names_a_color(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default();
    ["Color::srgb(", "Color::srgba(", "Color::rgb(", "Color::rgba(", "Color::srgb_u8("].iter().any(
        |made| {
            code.split(made).skip(1).any(|it| {
                it.starts_with(|it: char| it.is_ascii_digit())
                    || it.starts_with("if ") && it.contains("0x")
            })
        },
    )
}

/// How many times a rule finds something in a window with only this in it.
fn count(rule: Rule, show: fn(&Look) -> El) -> usize {
    found(rule, How::Dark, show).len()
}

fn word(words: &str, style: TextStyle) -> El {
    text(words.to_owned()).font(style).color(Look::of(true).ink)
}

#[test]
fn letters_that_are_no_style_are_found() {
    assert_eq!(count(letters, |_| word("Ada", BODY)), 0);
    let near = found(letters, How::Dark, |_| word("Ada", TextStyle { size: 11.5, ..CODE }));
    assert!(near[0].ends_with("The nearest is `CODE`") || near[0].ends_with("`SMALL`"), "{near:?}");
    assert!(
        found(letters, How::Dark, |_| word("Ada", TextStyle::new(9.0, 400.0)))[0]
            .contains("too small")
    );
}

#[test]
fn colors_that_have_no_name_are_found() {
    fn ink(color: rune::Color) -> El {
        text("Ada").font(BODY).color(color)
    }
    assert_eq!(count(colors, |look| ink(look.soft)), 0);
    assert_eq!(count(colors, |look| ink(look.red.ink)), 0);
    assert_eq!(count(colors, |look| ink(look.red.ink.alpha(0.85))), 1);
    assert_eq!(count(colors, |_| ink(rune::Color::srgb(0x77777f))), 1);
    assert!(names_a_color("let ink = Color::srgb(0x77777f);"));
    assert!(names_a_color("let it = Color::srgb(if is_dark { 0xd5d5da } else { 0xffffff });"));
    assert!(!names_a_color("let ink = Color::srgb(self.theme.ink); // Color::srgb(0x77777f)"));
}

#[test]
fn corners_that_are_not_in_the_table_are_found() {
    assert_eq!(no_corner(CONTROL, 80.0, 28.0), None);
    assert_eq!(no_corner(13.0, 80.0, 26.0), None);
    assert_eq!(no_corner(52.0 * 0.27, 52.0, 52.0), None);
    assert_eq!(no_corner(5.0, 80.0, 28.0), Some("4"));
    assert_eq!(no_corner(8.0, 80.0, 28.0), Some("CONTROL"));
    fn inside(radius: f32, look: &Look) -> El {
        let part = el().size(80.0, 28.0).radius(radius).fill(look.raised);
        el().padding(4.0).radius(CONTROL).fill(look.block).child(part)
    }
    assert_eq!(count(corners, |look| inside(CARD, look)), 1);
    assert_eq!(count(corners, |look| inside(ROUND, look)), 0);
}

#[test]
fn icons_and_heights_that_are_not_in_the_table_are_found() {
    fn sign(size: f32) -> El {
        row().size(28.0, 28.0).child(icon(&crate::icons::PLUS, size))
    }
    assert_eq!(count(icon_sizes, |_| sign(16.0)), 0);
    assert_eq!(count(icon_sizes, |_| sign(13.0)), 1);
    assert_eq!(count(icon_sizes, |look| look.solid(&crate::icons::PLUS, BLUE, 52.0)), 0);
    fn button(tall: f32) -> El {
        el().role("button").label("Add").size(60.0, tall)
    }
    assert_eq!(count(heights, |_| button(28.0)), 0);
    assert_eq!(count(heights, |_| button(26.0)), 1);
}

#[test]
fn distances_that_are_not_in_the_table_are_found() {
    assert_eq!(no_distance(8.0, 0.0), None);
    assert_eq!(no_distance(9.0, 1.0), None);
    assert_eq!(no_distance(7.0, 0.0), Some(6.0));
    assert_eq!(no_distance(14.0, 1.0), Some(12.0));
    fn two(gap: f32) -> El {
        row().gap(gap).child(word("Ada", BODY)).child(word("Grace", BODY))
    }
    assert_eq!(count(distances, |_| two(8.0)), 0);
    assert_eq!(count(distances, |_| two(5.0)), 1);
    assert_eq!(count(distances, |_| el().pl(11.0).child(word("Ada", BODY))), 1);
}

#[test]
fn what_is_not_on_one_line_is_found() {
    fn two() -> El {
        row().gap(8.0).child(word("Ada", BODY)).child(icon(&crate::icons::PLUS, 12.0))
    }
    assert_eq!(count(line_up, |_| two().items_start()), 1);
    assert_eq!(count(line_up, |_| two().items_center()), 0);
    fn panel(left: f32) -> El {
        col().key("inside Files").w(200.0).pl(left).child(word("Ada", BODY))
    }
    assert_eq!(count(sides, |_| panel(12.0)), 0);
    assert_eq!(count(sides, |_| panel(14.0)), 1);
}

#[test]
fn a_button_is_known_by_its_name() {
    let all = seen_as(|look| look.icon_button("add", &crate::icons::PLUS, "Add", |_, _| {}));
    assert_eq!(all, [("Add".to_owned(), "28 × 28 with an icon of 16".to_owned())]);
    assert!(
        seen_as(|look| look.icon_button("gone", &crate::icons::PLUS, "Delete hero.gs", |_, _| {}))
            .is_empty()
    );
}

fn seen_as(show: fn(&Look) -> El) -> Vec<(String, String)> {
    let mut all = Vec::new();
    looked_at(How::Dark, show, |window| all = icon_buttons(window));
    all
}
