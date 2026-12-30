//! What somebody sees at once, or can't get past: words that can't be read, are cut off or lie over each other, and
//! controls that don't say what they are.

use std::collections::BTreeMap;

use rune::{Color, El, el, icon, row, text};

use super::*;
use crate::parts::{Off, line};
use crate::theme::BODY;
use crate::themes::{LEAST, contrast, mix};

pub const NAMES: [&str; 8] =
    ["contrast", "cut", "over", "touching", "role", "tooltip", "disabled", "one-main"];
pub const RULES: [Rule; 7] = [contrasts, cuts, lies_over, touches, roles, disabled, one_main];

impl Window<'_> {
    /// White on a tile, or on the picture of the welcome screen: those have a color of their own, in light and dark.
    pub fn is_on_picture(&self, at: usize, ink: Color) -> bool {
        let is_white = hex(ink) == 0xff_ffff && (ink.a > 0.99 || !self.look.is_dark);
        let is_there = self.is_in(at, &["splash-dialog", "welcome", "starts"]);
        is_white && (is_there || self.all[at].role == "icon")
    }
}

/// A color as `themes.rs` writes it, without what it lets through.
pub fn hex(color: Color) -> u32 {
    let words = color.alpha(1.0).hex();
    u32::from_str_radix(&words[1..7], 16).unwrap_or_default()
}

/// Whether a point is in a box.
fn has([x, y, wide, tall]: [f32; 4], at: [f32; 2]) -> bool {
    (x..=x + wide).contains(&at[0]) && (y..=y + tall).contains(&at[1])
}

/// The color behind something: every fill that was drawn before it at its middle, over each other.
fn behind(window: &Window, at: usize) -> Option<u32> {
    let [x, y, wide, tall] = window.all[at].visible;
    let middle = [x + wide / 2.0, y + tall / 2.0];
    let mut on = None;
    // An icon can be filled with its own color, as a square that stops something is.
    let ink = window.all[at].text_color;
    let is_whole = window.all[at].effective_fill == ink;
    for it in &window.all[..at + usize::from(!is_whole)] {
        let Some(fill) = it.effective_fill.filter(|_| has(it.visible, middle)) else { continue };
        let part = fill.a * it.opacity * it.layer_opacity;
        if part >= 0.999 {
            on = Some(hex(fill));
        } else if part > 0.0 {
            on = on.map(|on| mix(on, hex(fill), part));
        }
    }
    on
}

/// **Text has a contrast of at least 4.5:1** on what it is on, and 3:1 from 18 points, or if it is bold. An icon that
/// means something has 3:1.
fn contrasts(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in window.all.iter().enumerate() {
        let is_icon = it.role == "icon";
        // The smallest window has the colors of the dark one.
        if window.how == How::Small
            || it.disabled
            || !window.is_seen(at)
            || !(is_icon || window.is_word(at))
        {
            continue;
        }
        let Some(ink) = it.text_color.filter(|it| it.a > 0.0) else { continue };
        if window.is_on_picture(at, ink)
            || window.is_in(at, &THEIRS)
            || is_what_is_off(window, at, ink)
        {
            continue;
        }
        let Some(on) = behind(window, at) else { continue };
        let seen = contrast(mix(on, hex(ink), ink.a * it.opacity * it.layer_opacity), on);
        // What turns has a quiet ring under it, and what is brighter goes around on that.
        let around = it.parent.map_or(&[][..], |at| &window.parts[at]);
        if around.iter().any(|at| window.all[*at].loop_phase.is_some()) {
            continue;
        }
        let is_large =
            it.text_style.as_ref().is_some_and(|it| it.size >= 18.0 || it.weight >= 700.0);
        let least = if is_icon || is_large { 3.0 } else { LEAST };
        // Colors are whole numbers, so a theme that is right may be a hair under it.
        if seen < least - 0.05 {
            let (what, instead) = if is_icon {
                ("the contrast of this icon is", "Take `muted`: `faint` is only for what is off")
            } else {
                (
                    "the contrast of these words is",
                    "Take a stronger color, such as `soft`, or `look.quiet()` in a row that is chosen",
                )
            };
            let theme = window.theme();
            let what = format!("{what} {seen:.1}:1 {theme}, and {least}:1 is the least. {instead}");
            wrong.push(Wrong { rule: "contrast", at: place(&it.path), what, of: String::new() });
        }
    }
}

/// A sign in `faint` that says that something is off, which is what that color is for: in a control that says what it brings
/// back, such as *Show Layer*, or that isn't checked.
fn is_what_is_off(window: &Window, at: usize, ink: Color) -> bool {
    let control = window.around(at).find(|it| CONTROLS.contains(&it.role));
    let name = control.and_then(|it| it.accessible_name.as_deref()).unwrap_or_default();
    ink == window.look.faint && ["Show ", "Unlock "].iter().any(|it| name.starts_with(it))
}

/// Whether one of these tooltips has all the words that are cut off.
fn is_told_in_full<'a>(words: &str, mut helps: impl Iterator<Item = &'a str>) -> bool {
    let first = words.lines().next().unwrap_or_default().trim();
    helps.any(|it| it.contains(first))
}

/// What is cut off with "…" can be read in full in a tooltip, and what has no "…" isn't cut off.
fn cuts(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in window.all.iter().enumerate() {
        let is_control = CONTROLS.contains(&it.role) && it.focusable && !it.inert;
        if !window.is_seen(at) || !(is_control || window.is_word(at)) || window.is_in(at, &THEIRS) {
            continue;
        }
        let mut tell = |what: &str| {
            wrong.push(Wrong {
                rule: "cut",
                at: place(&it.path),
                what: what.to_owned(),
                of: String::new(),
            });
        };
        if it.text_cut {
            let helps = window.around(at).filter_map(|it| it.help.as_deref());
            if !is_told_in_full(it.text.as_deref().unwrap_or_default(), helps) {
                tell(
                    "these words are cut off, and no tooltip has all of them. Write them with `line()`, or add `help_when_truncated`",
                );
            }
            continue;
        }
        // What is scrolled comes and goes at the edge.
        let is_scrolled = window.around(at).skip(1).any(|it| it.scroll_axes[0]);
        // The words of a control go with it.
        let mut around = window.around(at).skip(1);
        if !is_control && around.any(|it| CONTROLS.contains(&it.role) && it.focusable) {
            continue;
        }
        let [x, _, wide, _] = it.rect;
        let wide = it.text_size.map_or(wide, |size| wide.min(size[0]));
        let [from, _, seen, _] = it.visible;
        if !is_scrolled && (from > x + 1.0 || from + seen < x + wide - 1.0) {
            let what = if it.text_style.is_some() { "these words go" } else { "this control goes" };
            tell(&format!(
                "{what} out of the room there is, without \"…\". Let it get narrower: `line()`, or `shrink()` and `min_w(0.0)` around it"
            ));
        }
    }
}

/// How much of two boxes lies over each other, across and down. Less than nothing is the room between them.
fn shared(one: [f32; 4], other: [f32; 4]) -> [f32; 2] {
    let part =
        |at: usize| (one[at] + one[at + 2]).min(other[at] + other[at + 2]) - one[at].max(other[at]);
    [part(0), part(1)]
}

/// Words, icons and controls don't lie over each other, unless there is a card between them.
fn lies_over(window: &Window, wrong: &mut Vec<Wrong>) {
    let is_one = |at: usize| {
        let it = &window.all[at];
        // A text field for code has everything that is told about the code over it.
        let is_control = CONTROLS.contains(&it.role) && it.role != "textbox" && !it.inert;
        window.is_seen(at)
            && (is_control || it.role == "icon" || window.is_word(at) && it.role != "textbox")
            && it.loop_phase.is_none()
            && !window.is_in(at, &THEIRS)
    };
    let all: Vec<usize> = (0..window.all.len()).filter(|at| is_one(*at)).collect();
    let above = |at: usize| -> Vec<usize> {
        std::iter::successors(Some(at), |at| window.all[*at].parent).collect()
    };
    let over: Vec<_> = all.iter().map(|at| above(*at)).collect();
    for (number, at) in all.iter().enumerate() {
        for other in number + 1..all.len() {
            let [one, two] = [*at, all[other]].map(|at| &window.all[at]);
            let is_apart = shared(one.visible, two.visible).iter().any(|it| *it <= 2.0);
            if is_apart || over[other].contains(at) {
                continue;
            }
            // What is between the second and what both are in, and may cover the first.
            let own = over[other].iter().take_while(|it| !over[number].contains(it));
            let mut own = own.map(|it| &window.all[*it]);
            if own.any(|it| it.effective_fill.is_some_and(|fill| fill.a * it.opacity >= 0.85)) {
                continue;
            }
            let what = format!(
                "`{}` lies over it. Give both room, or let the words get shorter with `line()`",
                place(&two.path)
            );
            wrong.push(Wrong { rule: "over", at: place(&one.path), what, of: String::new() });
        }
    }
}

/// Whether the nearest thing that both are in is a row, and neither is on a card that lies over the other.
fn is_in_one_row(window: &Window, one: usize, two: usize) -> bool {
    let around: Vec<_> = window.around(one).map(std::ptr::from_ref).collect();
    let is_shared = |it: &&ElementInfo| around.contains(&std::ptr::from_ref(*it));
    let mut own = window.around(two).skip(1).take_while(|it| !is_shared(it));
    let is_on_card = own.any(|it| it.effective_fill.is_some_and(|fill| fill.a >= 0.85));
    let both = window.around(two).find(is_shared).and_then(|it| it.layout.as_ref());
    !is_on_card && both.is_some_and(|it| format!("{:?}", it.direction).starts_with("Row"))
}

/// Two controls beside each other that have an edge or a fill don't touch. Those of one group may: the buttons of a
/// toolbar, and the parts of a segmented control.
fn touches(window: &Window, wrong: &mut Vec<Wrong>) {
    let has_edge = |it: &ElementInfo| {
        let is_line = it.border_color.is_some_and(|it| it.a > 0.0);
        is_line || it.effective_fill.is_some_and(|it| it.a > 0.0)
    };
    let is_one = |at: &usize| {
        let it = &window.all[*at];
        CONTROLS.contains(&it.role) && window.is_seen(*at) && !window.is_in(*at, &THEIRS)
    };
    let all: Vec<_> = (0..window.all.len()).filter(is_one).collect();
    for (number, at_one) in all.iter().enumerate() {
        for two_at in &all[number + 1..] {
            let is_in = window.around(*two_at).any(|it| std::ptr::eq(it, &window.all[*at_one]));
            let [one, two] = [at_one, two_at].map(|at| &window.all[*at]);
            let [across, down] = shared(one.visible, two.visible);
            // Those of one group are as tall and as round as each other, and so are the cells of a list.
            let is_group = one.role == two.role
                && one.rect[3] == two.rect[3]
                && (one.radius == two.radius || one.role == "option");
            // One of them may be in a card that lies over the other.
            let is_row = is_in_one_row(window, *at_one, *two_at);
            let is_drawn = has_edge(one) || has_edge(two);
            if is_in
                || is_group
                || !is_row
                || !is_drawn
                || down <= 1.0
                || !(-1.0..=1.0).contains(&across)
            {
                continue;
            }
            let what = format!("it touches `{}`. Leave 8 between them", place(&two.path));
            wrong.push(Wrong { rule: "touching", at: place(&one.path), what, of: String::new() });
        }
    }
}

/// Whatever can be pressed says what it is, and what it is called. If it is an icon alone, a tooltip says it as well.
fn roles(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in window.all.iter().enumerate() {
        // The parts of a page and of what changed are Rune's, and so is what folds code.
        let is_runes = window.is_in(at, &TEXTS) || window.is_in(at, &["gutter"]);
        if it.inert || it.exiting || it.rect[2] * it.rect[3] <= 0.0 || is_runes {
            continue;
        }
        let name = it.accessible_name.as_deref().unwrap_or_default();
        let is_nothing = ["group", "none", "text", "icon", "image"].contains(&it.role);
        if it.focusable && is_nothing && name.trim().is_empty() {
            let what = "it takes the keys, and VoiceOver doesn't know what it is. Give it a `role` and a `label`";
            wrong.push(Wrong {
                rule: "role",
                at: place(&it.path),
                what: what.to_owned(),
                of: String::new(),
            });
        }
        // A switch has its words beside it, and what can't be pressed with the keys is told by what is around it.
        // The empty ground of a text is hidden from it, and has no name.
        let is_told = it.focusable || !name.trim().is_empty();
        if !["button", "link", "radio", "tab"].contains(&it.role) || !is_told {
            continue;
        }
        let within = window.within(at);
        let has_words = within.iter().any(|at| window.is_word(*at));
        let mut around = window.around(at).chain(within.iter().map(|at| &window.all[*at]));
        if !has_words && !around.any(|it| it.help.is_some()) {
            let what = "it is an icon alone, and has no tooltip. Take `icon_button()`, or give it `help()`";
            wrong.push(Wrong {
                rule: "tooltip",
                at: place(&it.path),
                what: what.to_owned(),
                of: String::new(),
            });
        }
    }
    nameless(window.heard, "", wrong);
}

/// The controls that VoiceOver has no name for.
fn nameless(it: &Value, within: &str, wrong: &mut Vec<Wrong>) {
    let word = |name: &str| it[name].as_str().unwrap_or_default();
    let (role, key) = (word("role"), word("key"));
    let at = if key.is_empty() { within.to_owned() } else { format!("{within}/{key}") };
    if CONTROLS.contains(&role) && word("name").trim().is_empty() {
        let what = format!("VoiceOver only says that it is a {role}. Give it a `label`");
        wrong.push(Wrong { rule: "role", at: place(&at), what, of: String::new() });
    }
    for child in it["children"].as_array().into_iter().flatten() {
        nameless(child, &at, wrong);
    }
}

/// What can't be used now is at 50%.
fn disabled(window: &Window, wrong: &mut Vec<Wrong>) {
    for (at, it) in window.all.iter().enumerate() {
        let around = it.parent.map(|at| &window.all[at]);
        if !it.disabled || around.is_some_and(|it| it.disabled) || !window.is_seen(at) {
            continue;
        }
        let strength = |it: &ElementInfo| it.opacity * it.layer_opacity;
        let is_dimmed = strength(it) < around.map_or(1.0, strength) * 0.8;
        // Or all that is in it has the color for what is off.
        let inks = window.within(at).into_iter().filter_map(|at| window.all[at].text_color);
        let is_faint = inks.filter(|it| it.a > 0.0).all(|it| it == window.look.faint);
        if !is_dimmed && !is_faint {
            let what = "it can't be used now, and looks as if it could. Write `off()` in place of `disabled()`, which only VoiceOver hears";
            wrong.push(Wrong {
                rule: "disabled",
                at: place(&it.path),
                what: what.to_owned(),
                of: String::new(),
            });
        }
    }
}

/// One main button in a view at most. It has the strong color.
fn one_main(window: &Window, wrong: &mut Vec<Wrong>) {
    let strong = [window.look.kit.c.bg_contrast, window.look.ink].map(hex);
    let mut views: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (at, it) in window.all.iter().enumerate() {
        let is_strong = it.effective_fill.is_some_and(|it| it.a > 0.8 && strong.contains(&hex(it)));
        if it.role == "button" && !it.disabled && is_strong && window.is_seen(at) {
            let name = it.accessible_name.clone().unwrap_or_default();
            views.entry(view(&it.path)).or_default().push(name);
        }
    }
    for (at, buttons) in views {
        if at == "settings" {
            let what = format!(
                "{} has the strong color, and the settings have no main button. Take `Neutral`",
                told(&buttons)
            );
            wrong.push(Wrong { rule: "one-main", at, what, of: String::new() });
        } else if let [_, _, ..] = &buttons[..] {
            let what = format!(
                "{} all have the strong color. Only what is done most has it, the others are `Neutral`",
                told(&buttons)
            );
            wrong.push(Wrong { rule: "one-main", at, what, of: String::new() });
        }
    }
}

fn told(names: &[String]) -> String {
    names.iter().map(|it| format!("`{it}`")).collect::<Vec<_>>().join(" and ")
}

/// How many times a rule finds something in a window with only this in it.
fn count(rule: Rule, show: fn(&Look) -> El) -> usize {
    [How::Dark, How::Light].map(|how| found(rule, how, show).len()).into_iter().max().unwrap()
}

const LONG: &str = "The lighthouse keeper's daughter";

fn word(words: &str, color: Color) -> El {
    text(words.to_owned()).font(BODY).color(color)
}

fn button(name: &'static str, look: &Look) -> El {
    look.icon_button(name, &crate::icons::PLUS, name, |_, _| {})
}

#[test]
fn words_that_cannot_be_read_are_found() {
    fn chosen(it: El, look: &Look) -> El {
        el().padding(8.0).fill(look.select).child(it)
    }
    assert_eq!(count(contrasts, |look| chosen(word("Ada", look.muted), look)), 1);
    assert_eq!(count(contrasts, |look| chosen(word("Ada", look.quiet(true)), look)), 0);
    // On its own ground the same color is strong enough, and a dash says nothing.
    assert_eq!(count(contrasts, |look| word("Ada", look.muted)), 0);
    assert_eq!(count(contrasts, |look| word("—", look.faint)), 0);
    assert_eq!(count(contrasts, |look| word("Ada", look.ink).opacity(0.3)), 1);
    fn sign(color: Color) -> El {
        icon(&crate::icons::PLUS, 16.0).color(color)
    }
    assert_eq!(count(contrasts, |look| sign(look.faint)), 1);
    assert_eq!(count(contrasts, |look| sign(look.muted)), 0);
    // What is faint because it is off is meant to be.
    fn shows(it: El) -> El {
        row().key("eye").role("button").label("Show Layer").child(it)
    }
    assert_eq!(count(contrasts, |look| shows(sign(look.faint))), 0);
}

#[test]
fn words_that_are_cut_off_are_found() {
    fn short(look: &Look) -> El {
        word(LONG, look.ink).truncate().shrink()
    }
    assert_eq!(count(cuts, |look| row().w(60.0).child(line(LONG, BODY, look.ink))), 0);
    assert_eq!(count(cuts, |look| row().w(60.0).child(short(look))), 1);
    // A tooltip about something else doesn't tell it.
    assert_eq!(count(cuts, |look| row().w(60.0).help("Open").child(short(look))), 1);
    fn clipped(it: El) -> El {
        row().w(60.0).clip_rounded(0.0).child(it)
    }
    assert_eq!(count(cuts, |look| clipped(word(LONG, look.ink))), 1);
    assert_eq!(count(cuts, |look| row().w(60.0).scroll_x().child(word(LONG, look.ink))), 0);
}

#[test]
fn what_lies_over_each_other_or_touches_is_found() {
    fn two(x: f32, look: &Look) -> El {
        let first = word("Ada", look.ink).absolute(5.0, 5.0);
        el().size(200.0, 40.0).child(first).child(word("Grace", look.ink).absolute(x, 5.0))
    }
    assert_eq!(count(lies_over, |look| two(12.0, look)), 1);
    assert_eq!(count(lies_over, |look| two(60.0, look)), 0);
    fn field(look: &Look) -> El {
        el().role("textbox").size(60.0, 24.0).border(1.0, look.edge)
    }
    fn pop_up(look: &Look) -> El {
        el().role("button").size(60.0, 24.0).border(1.0, look.edge)
    }
    fn both(gap: f32, look: &Look) -> El {
        row().gap(gap).child(field(look)).child(pop_up(look))
    }
    assert_eq!(count(touches, |look| both(0.0, look)), 1);
    assert_eq!(count(touches, |look| both(8.0, look)), 0);
    // The buttons of one group are beside each other without room.
    assert_eq!(count(touches, |look| row().child(pop_up(look)).child(pop_up(look))), 0);
}

#[test]
fn controls_that_do_not_say_what_they_are_are_found() {
    fn bare() -> El {
        el().size(24.0, 24.0).child(icon(&crate::icons::PLUS, 16.0))
    }
    assert_eq!(count(roles, |_| bare().focusable(true)), 1);
    // It has no name and no tooltip.
    assert_eq!(count(roles, |_| bare().role("button").focusable(true)), 2);
    assert_eq!(count(roles, |_| bare().role("button").focusable(true).label("Add")), 1);
    assert_eq!(count(roles, |_| bare().role("button").label("Add").help("Add")), 0);
    assert_eq!(count(roles, |look| button("Add", look)), 0);
    assert_eq!(count(roles, |look| el().role("button").child(word("Add", look.ink))), 0);
}

#[test]
fn what_is_off_looks_so() {
    assert_eq!(count(disabled, |look| button("Add", look).disabled(true)), 1);
    assert_eq!(count(disabled, |look| button("Add", look).off(true)), 0);
    assert_eq!(count(disabled, |look| button("Add", look).off(false)), 0);
}

#[test]
fn two_main_buttons_are_found() {
    use ButtonVariant::{Contrast, Neutral};
    use rune_kit::{Button, ButtonVariant};
    fn both(kind: ButtonVariant, look: &Look) -> El {
        let made = |name, kind| Button::new(name).variant(kind).build(&look.kit).key(name);
        row().key("asked").gap(8.0).child(made("Skip", kind)).child(made("Allow", Contrast))
    }
    assert_eq!(count(one_main, |look| both(Contrast, look)), 1);
    assert_eq!(count(one_main, |look| both(Neutral, look)), 0);
}
