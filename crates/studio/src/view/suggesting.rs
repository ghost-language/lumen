//! What is suggested at the caret, what a name means, and what a call takes. All of it is on the
//! text, near what it is about, and is gone as soon as that is.

use std::borrow::Cow;
use std::ops::Range;

use rune::text::measure;
use rune::{
    Align, Color, Cursor, El, GrowthSpec, Icon, PointerEvent, ScrollSpec, Side, Span, TextStyle,
    Tx, col, el, icon, row, text,
};
use rune_kit::{Markdown, MarkdownStyle, ScrollBar};
use studio_core::code::{self, Meaning, Sort};

use crate::app::App;
use crate::files;
use crate::icons;
use crate::parts::{at_once, line};
use crate::suggesting::Names;
use crate::text::{Known, TextEditor};
use crate::text_act::TextAct;
use crate::theme::*;
use crate::view::code::{Layout, PAD};
use crate::view::{fixing, picking, renaming};

const ROW: f32 = 26.0;
/// How many rows are seen at once.
const ROWS: usize = 10;
const INSET: f32 = 4.0;
const LIST: f32 = 380.0;
/// What is said beside the list, and how much room that needs.
const MORE: f32 = 320.0;
const CARD_WIDE: f32 = 480.0;
const CARD_LEAST: f32 = 200.0;
/// How far what is in a card is from its edge.
const INSIDE: f32 = 12.0;
const GAP: f32 = 6.0;
/// How far a card stays from the edges of the window.
const MARGIN: f32 = 8.0;
/// How tall what is said is under the list.
const WITHIN: f32 = 150.0;
/// How tall what is said of a name is at most.
const TALLEST: f32 = 260.0;

const ABOUT: TextStyle = TextStyle::new(13.0, 400.0).lh(20.0);

/// The icon of what a name is, and its colour.
pub fn kind(sort: Sort, look: &Look) -> (&'static Icon, Color) {
    match sort {
        Sort::Function | Sort::Method => (&icons::FUNCTION, look.blue.ink),
        Sort::Class => (&icons::BOX, look.green.ink),
        Sort::Trait => (&icons::PUZZLE, look.green.ink),
        Sort::Interface => (&icons::PLUG, look.green.ink),
        Sort::Enum => (&icons::LIST_TREE, look.green.ink),
        Sort::Type => (&icons::FONT, look.green.ink),
        Sort::Case => (&icons::CIRCLE_DOT, look.cyan.ink),
        Sort::Constant => (&icons::EQUAL, look.cyan.ink),
        Sort::Field | Sort::Property => (&icons::DIAMOND, look.amber.ink),
        Sort::Module => (&icons::PACKAGE, look.purple.ink),
        Sort::Word => (&icons::ASTERISK, look.purple.ink),
        Sort::File => (&icons::CODE, look.soft),
        Sort::Variable | Sort::Parameter => (&icons::VARIABLE, look.soft),
    }
}

/// What it is, in words.
fn called(sort: Sort) -> &'static str {
    match sort {
        Sort::Variable => "Variable",
        Sort::Constant => "Constant",
        Sort::Parameter => "Parameter",
        Sort::Field => "Field",
        Sort::Property => "Property",
        Sort::Method => "Method",
        Sort::Function => "Function",
        Sort::Case => "Case",
        Sort::Class => "Class",
        Sort::Trait => "Trait",
        Sort::Interface => "Interface",
        Sort::Enum => "Enum",
        Sort::Type => "Type",
        Sort::Module => "Module",
        Sort::File => "File",
        Sort::Word => "Keyword",
    }
}

/// How wide the longest line of some words is.
fn wide_of(words: &str, style: TextStyle) -> f32 {
    words.lines().map(|it| measure(it, &[], style, None).0).fold(0.0, f32::max)
}

/// A card on the text.
fn floats(it: El, look: &Look) -> El {
    let shadows = look.float();
    let it = look.raise(it.cursor(Cursor::Default), CARD);
    shadows.into_iter().fold(it, El::box_shadow)
}

/// The key of the layer that such a card is in. It is over the whole window, so no panel cuts it off.
pub const OVER_ALL: &str = "over-all";

/// The layer itself.
pub fn layer() -> El {
    el().key(OVER_ALL).absolute(0.0, 0.0).size(0.0, 0.0).overlay_target(OVER_ALL)
}

/// Where something goes that is about a place in the text: under its line, or over it if there
/// is more room.
struct Spot {
    /// Where the place is in the text.
    place: [f32; 2],
    tall: f32,
    /// Where the left side of the card is in the window.
    left: f32,
    is_over: bool,
    /// Whether the line is seen. Nothing is said about one that was scrolled away.
    is_seen: bool,
    page: String,
    pane: u32,
}

impl Spot {
    /// Marks the place, and has the card go with it.
    fn hold(&self, key: &str, it: El) -> El {
        if !self.is_seen {
            return el();
        }
        let key = format!("{key} of {}", self.page);
        let side = if self.is_over { Side::Top } else { Side::Bottom };
        let pane = self.pane;
        // It comes and goes while somebody types, so it never lags behind the letters.
        let it = at_once(it)
            .instant_changes()
            .anchored(key.clone(), side, Align::Start, GAP)
            .anchored_flip(false)
            .anchored_flip_align(false)
            .anchored_margin(MARGIN)
            // It isn't over its page alone, but a press on it is one on that page.
            .on_any_press(move |app: &mut App, _, at: PointerEvent, tx: &mut Tx| {
                if (0.0..at.w).contains(&at.x) && (0.0..at.h).contains(&at.y) {
                    app.press_page(pane, tx);
                }
            });
        let [x, y] = self.place;
        let mark = el().key(key).pin(Some(x), Some(y), None, None).size(0.0, self.tall);
        at_once(mark).instant_changes().portal(OVER_ALL, it)
    }
}

/// Where the text is in the window, and how much of it is seen.
pub struct Room {
    pub window: [f32; 2],
    /// Where the text begins in the window, if it isn't scrolled.
    pub from: [f32; 2],
    pub tall: f32,
    /// How tall a line of it is.
    pub line: f32,
    /// How far it is scrolled sideways.
    pub across: f32,
}

impl Room {
    /// How wide something can be.
    fn wide(&self) -> f32 {
        self.window[0] - 2.0 * MARGIN
    }
}

fn spot(
    app: &App,
    editor: &TextEditor,
    layout: &Layout,
    at: usize,
    room: &Room,
    [wide, tall]: [f32; 2],
    is_over_first: bool,
) -> Spot {
    let [x, y] = layout.position_for_byte(at.min(editor.text().len()));
    let (x, y) = ((PAD[0] + x).max(room.across), PAD[1] + y);
    let height = room.line;
    // Where the line is in what is seen, and in the window.
    let seen = y - editor.top.get() as f32 * height;
    let line = room.from[1] + seen;
    let over = line - GAP - MARGIN;
    let under = room.window[1] - line - height - GAP - MARGIN;
    let is_over =
        if is_over_first { over >= tall || over > under } else { under < tall && over > under };
    let most = room.window[0] - wide - MARGIN;
    Spot {
        place: [x, y],
        tall: height,
        left: (room.from[0] + x - room.across).min(most).max(MARGIN),
        is_over,
        is_seen: seen > -height && seen < room.tall,
        page: app.tabs.scope(),
        pane: app.tabs.here(),
    }
}

/// Everything there is to be seen now.
pub fn all(
    app: &App,
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    room: &Room,
    look: &Look,
) -> Vec<El> {
    let mut found = Vec::new();
    if let Some(it) = app.renaming_card() {
        let wide = renaming::WIDE.min(room.wide());
        let spot = spot(app, editor, layout, it.from, room, [wide, renaming::TALL], false);
        found.push(spot.hold("rename-spot", floats(renaming::card(app, it, look), look)));
        return found;
    }
    if let Some((it, colored)) = app.picking_now() {
        let size = [picking::WIDE.min(room.wide()), picking::TALL];
        let spot = spot(app, editor, layout, colored.range.start, room, size, false);
        let card = floats(picking::card(it, colored.color, look), look);
        found.push(spot.hold("picking-spot", card));
        return found;
    }
    if let Some((at, chosen)) = app.fix_menu() {
        let size = [fixing::WIDE.min(room.wide()), fixing::tall(app.fixes_of(at).len())];
        let spot = spot(app, editor, layout, at, room, size, false);
        let menu = fixing::menu(app, at, chosen, size[0], look);
        found.push(spot.hold("fixes-spot", floats(menu, look)));
        return found;
    }
    let names = app.names();
    if let Some(it) = names {
        found.push(list(app, editor, it, layout, room, look));
    }
    if let Some(it) = app.call() {
        let spot = spot(app, editor, layout, it.at, room, [CARD_WIDE, 60.0], true);
        // They are never on each other: the list is under the line, unless there is no room.
        if names.is_none() || spot.is_over {
            found.push(call(&it.meaning, it.argument, &spot, look));
        }
    }
    if let Some(it) = app.card().filter(|_| names.is_none()) {
        let from = code::word_before(editor.text(), it.at);
        let wrong = it.problem.and_then(|at| known.problems.get(at));
        // It is as wide as its longest line, up to a point.
        let mut wide = wrong.map_or(0.0, |it| wide_of(&it.said, ABOUT) + 21.0);
        let fixes = wrong.map_or(0, |it| it.range.start);
        let titles = app.fixes_of(fixes).iter().map(|it| wide_of(&it.title, SMALL) + 60.0);
        wide = titles.fold(wide, f32::max);
        let fixes = wrong.and_then(|it| fixing::lines(app, it.range.start, look));
        if let Some(it) = &it.meaning {
            wide = wide.max(wide_of(&declared(it), CODE)).max(wide_of(&it.about, ABOUT));
            wide = wide.max(it.import.as_ref().map_or(0.0, |it| wide_of(it, SMALL) + 18.0));
        }
        let wide = (wide + 2.0 * INSIDE + 2.0).clamp(CARD_LEAST, CARD_WIDE).min(room.wide());
        let spot = spot(app, editor, layout, from, room, [wide, 120.0], true);
        let wrong = wrong.map(|it| {
            row()
                .key("wrong")
                .w_full()
                .gap(8.0)
                .items_start()
                .child(
                    row()
                        .h(20.0)
                        .items_center()
                        .child(icon(&icons::PROBLEM, 13.0).color(look.red.ink)),
                )
                .child(text(it.said.clone()).font(ABOUT).color(look.red.ink).w(0.0).grow(1.0))
        });
        let is_both = wrong.is_some() && it.meaning.is_some();
        let card = col()
            .key("card")
            .role("tooltip")
            .label("Documentation")
            .w(wide)
            .max_h(TALLEST)
            .scroll(ScrollSpec::default())
            .padding(INSIDE)
            .gap(10.0)
            .children(wrong)
            .children(fixes)
            .children(is_both.then(|| look.rule()))
            .children(it.meaning.as_ref().map(|it| said(it, look)))
            .children(it.meaning.as_ref().and_then(|it| leads(app, it, look)))
            .on_hover_change(|app: &mut App, is_on, tx| app.point_at_card(is_on, tx))
            .scroll_bar_styled(look.bar());
        found.push(spot.hold("card-spot", floats(card, look)));
    }
    found
}

/// Some code in its colours.
pub fn coded(words: &str, style: TextStyle, look: &Look) -> El {
    let colors = files::parts(words, ".gs");
    let theme = look.syntax;
    let span = |(range, kind): &(Range<usize>, rune_kit::syntax::Syntax)| {
        Span::new(range.start, range.end).color(theme.color(*kind))
    };
    let spans: Vec<Span> = colors.iter().map(span).collect();
    text(words.to_owned()).font(style).color(look.ink).spans(spans)
}

/// How something is declared, with what it holds.
fn declared(meaning: &Meaning) -> String {
    let before = match meaning.sort {
        Sort::Class => "class ",
        Sort::Trait => "trait ",
        Sort::Interface => "interface ",
        Sort::Enum => "enum ",
        Sort::Variable if !meaning.written.starts_with("let ") => "let ",
        Sort::Constant if !meaning.written.starts_with("const ") => "const ",
        _ => "",
    };
    let before = if meaning.written.starts_with(before) { "" } else { before };
    let words = if meaning.written.is_empty() { &meaning.name } else { &meaning.written };
    let has_type = words.rsplit_once(')').map_or(words.as_str(), |it| it.1).contains(':');
    let holds = if meaning.holds.is_empty() || has_type || words.contains(" = ") {
        String::new()
    } else {
        format!(": {}", meaning.holds)
    };
    format!("{before}{words}{holds}")
}

/// Everything that is known of a name.
pub fn said(meaning: &Meaning, look: &Look) -> El {
    let (image, color) = kind(meaning.sort, look);
    let mut what = called(meaning.sort).to_owned();
    if !meaning.of.is_empty() {
        what = format!("{what} of {}", meaning.of);
    }
    let about = (!meaning.about.is_empty())
        .then(|| Markdown::new(&meaning.about).key("about").render(&style(look)).w_full());
    let note = |image, words: &str| {
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(icon(image, 12.0).color(look.muted))
            .child(text(words.to_owned()).font(SMALL).color(look.muted).w(0.0).grow(1.0))
    };
    let place = meaning.at.as_ref().filter(|_| meaning.import.is_none());
    let place = place.map(|(path, _)| note(&icons::CODE, path).key("place"));
    let import = meaning.import.as_ref().map(|it| note(&icons::PLUS, it).key("import"));
    let guess = meaning
        .is_guess
        .then(|| note(&icons::HELP, "Possible match: the type isn't known here.").key("guess"));
    col()
        .key("said")
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(icon(image, 13.0).color(color))
                .child(line(&what, SMALL, look.muted)),
        )
        .child(coded(&declared(meaning), CODE, look).w_full().key("declared"))
        .children(about)
        .children(guess)
        .children(import)
        .children(place)
}

/// What leads from a card to more about the same: the page about it, or where the game makes it,
/// and the page about what it holds.
fn leads(app: &App, meaning: &Meaning, look: &Look) -> Option<El> {
    let link = |key: &'static str, image, words: String, act: Option<TextAct>| {
        row()
            .key(key)
            .role("link")
            .label(words.clone())
            .h(22.0)
            .px(7.0)
            .gap(6.0)
            .items_center()
            .radius(6.0)
            .focusable(true)
            .hover(look.hover)
            .cursor(Cursor::Pointer)
            .child(icon(image, 13.0).color(look.blue.ink))
            .child(line(&words, SMALL, look.blue.ink))
            .children(act.and_then(TextAct::keys).map(|it| look.keycap(&it)))
    };
    let mut all = Vec::new();
    if let Some(spot) = app.docs.about(meaning) {
        let it = link("read-more", &icons::PAGE, "Documentation".to_owned(), Some(TextAct::Read));
        all.push(it.on_press(move |app: &mut App, tx: &mut Tx| app.read_about(spot, tx)));
    }
    if let Some((path, range)) = meaning.at.clone() {
        let words = "Go to Definition".to_owned();
        let it = link("made", &icons::CODE, words, Some(TextAct::ToMade));
        all.push(it.on_press(move |app: &mut App, tx: &mut Tx| {
            app.go_and_remember(&path, range.clone(), tx);
        }));
    }
    if let Some((name, spot)) = app.docs.about_held(meaning) {
        let it = link("held", &icons::PAGE, format!("About {name}"), None);
        all.push(it.on_press(move |app: &mut App, tx: &mut Tx| app.read_about(spot, tx)));
    }
    let row = row().key("leads").w_full().ml(-7.0).gap(4.0).flex_wrap().items_center();
    (!all.is_empty()).then(|| row.children(all))
}

fn style(look: &Look) -> MarkdownStyle {
    MarkdownStyle::from_kit(&look.kit)
        .text(look.prose)
        .muted(look.muted)
        .body_font(ABOUT)
        .heading_color(look.ink)
        .paragraph_margin(0.0, 8.0)
        .strong_color(look.ink)
        .link(look.blue.ink)
}

fn list(
    app: &App,
    editor: &TextEditor,
    names: &Names,
    layout: &Layout,
    room: &Room,
    look: &Look,
) -> El {
    let shown = names.found.len().min(ROWS);
    let tall = shown as f32 * ROW + 2.0 * INSET;
    let wide = LIST.min(room.wide());
    let spot = spot(app, editor, layout, names.from, room, [wide, tall], false);
    let is_right = spot.left + wide + GAP + MORE + MARGIN <= room.window[0];
    let has_room = is_right || spot.left >= MORE + GAP + MARGIN;
    let (again, count) = (Look::of(look.is_dark), names.found.len());
    let rows = col()
        .key("name-rows")
        .role("listbox")
        .label("Suggestions")
        .w_full()
        .padding(INSET)
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            count,
            ROW,
            |_: &App, at| Cow::Owned(Names::row_key(at)),
            move |app: &App, at| {
                // The list may just have closed.
                let names = app.names().filter(|it| at < it.found.len());
                names.map_or_else(el, |it| entry(it, at, &again))
            },
        );
    let list = col()
        .key("names")
        .w(wide)
        .h(tall)
        .scroll(ScrollSpec::default())
        .scroll_margin(INSET)
        .child(rows)
        .scroll_bar_styled(look.bar());
    // The row says the rest already.
    let chosen = names.meaning(names.at).filter(|it| !it.about.is_empty() || it.import.is_some());
    let more = chosen.filter(|_| has_room).map(|it| {
        let card = col()
            .key("name-more")
            .w(MORE)
            .max_h(TALLEST.max(tall))
            .scroll(ScrollSpec::default())
            .padding(INSIDE)
            .gap(10.0)
            .child(said(it, look))
            .children(leads(app, it, look))
            .scroll_bar_styled(look.bar());
        // It is on the side that has the room.
        let left = if is_right { wide + GAP } else { -(MORE + GAP) };
        let (top, bottom) = if spot.is_over { (None, Some(0.0)) } else { (Some(0.0), None) };
        floats(card, look).pin(Some(left), top, None, bottom)
    });
    // With no room beside it, what is said is on the same card, away from the line.
    let within = chosen.filter(|_| !has_room).map(|it| {
        col()
            .key("name-more")
            .w_full()
            .max_h(WITHIN)
            .scroll(ScrollSpec::default())
            .padding(INSIDE)
            .child(said(it, look))
            .scroll_bar_styled(look.bar())
    });
    let rule = within.is_some().then(|| look.rule());
    let card = if spot.is_over {
        col().w(wide).children(within).children(rule).child(list)
    } else {
        col().w(wide).child(list).children(rule).children(within)
    };
    spot.hold("names-spot", floats(card, look).children(more))
}

fn entry(names: &Names, at: usize, look: &Look) -> El {
    let Some(meaning) = names.meaning(at) else { return el() };
    let letters = &names.found[at].1;
    let is_chosen = at == names.at;
    let (image, color) = kind(meaning.sort, look);
    let mark = |from: &usize| {
        let wide = meaning.name[*from..].chars().next().map_or(1, char::len_utf8);
        Span::new(*from, from + wide).color(look.blue.ink)
    };
    let marks: Vec<Span> = letters.iter().map(mark).collect();
    let rest = meaning.written.strip_prefix(meaning.name.as_str());
    let rest = rest.filter(|it| it.starts_with('(')).unwrap_or_default();
    // What it needs first says where it is from, which matters more than what it holds.
    let from = meaning.import.as_deref().and_then(|it| it.split('"').nth(1));
    let from = from.filter(|it| *it != meaning.name);
    let more = from.unwrap_or(&meaning.holds);
    let it = row()
        .role("option")
        .label(meaning.name.clone())
        .checked(is_chosen)
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .child(icon(image, 14.0).color(color).a11y_hidden())
        .child(
            row()
                .grow(1.0)
                .w(0.0)
                .clip_rounded(0.0)
                .child(text(meaning.name.clone()).font(CODE).color(look.ink).nowrap().spans(marks))
                .child(line(rest, CODE, look.muted)),
        )
        .child(line(more, SMALL, if is_chosen { look.soft } else { look.muted }).max_w(140.0))
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App, tx: &mut Tx| app.accept_name(at, tx));
    if is_chosen { it.fill(look.select) } else { it.hover(look.hover) }
}

/// What a call takes, with the argument that is written now.
fn call(meaning: &Meaning, argument: usize, spot: &Spot, look: &Look) -> El {
    let words = meaning.written.clone();
    let all = code::parameters(&words);
    // What takes any number of them has them all in its last one.
    let has_rest = all.last().is_some_and(|it| words[it.clone()].contains("..."));
    let now = if has_rest { argument.min(all.len() - 1) } else { argument };
    let theme = look.syntax;
    let mut spans: Vec<Span> = files::parts(&words, ".gs")
        .iter()
        .map(|(range, kind)| {
            Span::new(range.start, range.end).color(theme.color(*kind).alpha(0.75))
        })
        .collect();
    if let Some(it) = all.get(now) {
        spans.retain(|span| span.end as usize <= it.start || span.start as usize >= it.end);
        spans.push(Span::new(it.start, it.end).color(look.ink).weight(700.0));
        spans.sort_by_key(|it| it.start);
    }
    let first = meaning.about.split("\n\n").next().unwrap_or_default();
    let about = (!first.is_empty())
        .then(|| text(first.replace('\n', " ")).font(SMALL).color(look.soft).w_full());
    let card = col()
        .key("call")
        .role("tooltip")
        .label("Parameter hints")
        .max_w(CARD_WIDE)
        .px(10.0)
        .py(7.0)
        .gap(4.0)
        .child(text(words).font(CODE).color(look.soft).spans(spans))
        .children(about);
    spot.hold("call-spot", floats(card, look))
}
