//! The documentation: the list of all pages, one of them, and what is on it.

use std::sync::Arc;

use ghost_lang::reference::Part;
use rune::{
    Align, Cursor, El, Icon, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, el, icon, row, text,
};
use rune_kit::Markdown;
use studio_core::code::Sort;
use studio_core::docs::{Doc, Shelf, Spot};
use studio_core::game_docs::Made;

use super::{document, suggesting};
use crate::app::App;
use crate::commands::Command;
use crate::docs::{Reading, goes_to_part, part_key};
use crate::icons;
use crate::parts::{Off, line};
use crate::text_act::TextAct;
use crate::theme::*;

/// How wide a page is at most, and the list of all of them.
const MEASURE: f32 = 720.0;
const WIDE: f32 = 860.0;
const SIDE: f32 = 40.0;
/// How wide one of the pages in the list is at least.
const TILE: f32 = 250.0;
const GAP: f32 = 10.0;
/// Where what a member does begins, after its name.
const NAMES: f32 = 0.42;
/// How tall a row of what a page has is.
const ROW: f32 = 30.0;

const HUGE: TextStyle = TextStyle { tracking: -0.6, ..TextStyle::new(30.0, 700.0).lh(38.0) };
const GROUP: TextStyle = TextStyle { tracking: -0.3, ..TextStyle::new(20.0, 650.0).lh(28.0) };
const HEAD_OF: TextStyle = TextStyle { tracking: -0.15, ..TextStyle::new(16.0, 600.0).lh(26.0) };
const BRIEF: TextStyle = TextStyle::new(16.5, 400.0).lh(27.0);
const WORDS: TextStyle = TextStyle::new(14.5, 400.0).lh(25.0);
const SIGN: TextStyle = TextStyle::new(13.5, 500.0).mono().lh(24.0);

/// The icon of a shelf, and what its tiles are coloured with.
fn mark(shelf: Shelf) -> (&'static Icon, Solid) {
    match shelf {
        Shelf::Start => (&icons::ROCKET, ORANGE),
        Shelf::Game => (&icons::CODE, BLUE),
        Shelf::LumenModules => (&icons::PACKAGE, PURPLE),
        Shelf::LumenClasses => (&icons::BOX, GREEN),
        Shelf::Editor => (&icons::APP, GREY),
        Shelf::Ghost => (&icons::PAGE, BLUE),
        Shelf::GhostModules => (&icons::PACKAGE, TEAL),
        Shelf::GhostValues => (&icons::SHAPES, RED),
    }
}

/// What a member is, going by how it is written.
pub fn sort(part: &Part) -> Sort {
    match part.name.as_deref() {
        Some("new") => Sort::Class,
        // A value can have brackets too.
        Some(_) if part.written.split('=').next().is_some_and(|it| it.contains('(')) => {
            Sort::Function
        }
        _ => Sort::Property,
    }
}

/// The keys that work on a page.
pub fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    match key.key {
        Key::Command('f') => {
            app.search_docs("", tx);
            true
        }
        Key::Command(it @ ('[' | ']')) => {
            app.go_back(it == '[', tx);
            true
        }
        _ => [TextAct::Back, TextAct::Forth].into_iter().any(|act| {
            let is_it = act.is_key(key, tx);
            if is_it {
                app.go_back(act == TextAct::Back, tx);
            }
            is_it
        }),
    }
}

/// Goes to the part that something led to, once the page is there.
pub fn goes_to(reading: Reading) -> impl Fn(&mut Tx) + 'static {
    move |tx| {
        if let Some(part) = reading.part {
            goes_to_part(part)(tx);
        }
    }
}

/// What is beside the tabs: going back and forth, home, and finding something.
pub fn controls(app: &App, look: &Look) -> El {
    let turn = |key, image, name: &str, is_back: bool| {
        let act = if is_back { TextAct::Back } else { TextAct::Forth };
        look.icon_button(key, image, name, move |app, tx| app.go_back(is_back, tx))
            .off(!app.can_go(is_back))
            .help_keys(act.keys())
    };
    row()
        .items_center()
        .child(turn("docs-back", &icons::LEFT, "Go Back", true))
        .child(turn("docs-forth", &icons::RIGHT, "Go Forward", false))
        .child(look.icon_button("docs-home", &icons::HOME, "All Pages", App::show_docs))
        .child(look.command_button("docs-find", Command::SearchDocs, app))
}

/// The page that is open, or the list of all of them. Its key and its bar are given to it where
/// it is put.
pub fn page(reading: Reading, app: &App, look: &Look) -> El {
    let (inside, most) = match reading.page(&app.docs) {
        Some(doc) => (one(doc, reading, app, look), MEASURE),
        None => (all(app, look), WIDE),
    };
    let sheet = col().w_full().max_w(most).child(inside);
    col()
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(row().w_full().justify_center().px(SIDE).pt(40.0).pb(96.0).child(sheet))
}

/// Something that leads to a page.
fn leads(it: El, spot: Spot) -> El {
    it.role("link")
        .focusable(true)
        .on_press(move |app: &mut App, tx: &mut Tx| app.read_about(spot, tx))
}

// The list of all pages.

fn all(app: &App, look: &Look) -> El {
    let find = Command::SearchDocs;
    let mut field = row()
        .key("docs-search")
        .role("button")
        .label(find.title())
        .w_full()
        .max_w(460.0)
        .h(38.0)
        .pl(12.0)
        .pr(9.0)
        .mt(22.0)
        .gap(9.0)
        .items_center()
        .focusable(true)
        .child(icon(&icons::SEARCH, 16.0).color(look.muted))
        .child(line("Search Documentation", BODY, look.muted))
        .child(el().grow(1.0));
    if let Some(keys) = find.keys() {
        field = field.child(look.keycap(&keys));
    }
    let field =
        look.raise(field, BLOCK).on_press(move |app: &mut App, tx: &mut Tx| find.run(app, tx));
    let head = col()
        .key("docs-hero")
        .w_full()
        .items_center()
        .child(look.solid(&icons::PAGE, ORANGE, 52.0))
        .child(text("Documentation").font(HUGE).color(look.ink).mt(14.0))
        .child(
            text("Guides and reference for Lumen, Ghost and Lumen Studio.")
                .font(WORDS)
                .color(look.muted)
                .align(Align::Center)
                .wrap(),
        )
        .child(field);
    let room = (app.page_width() - 2.0 * SIDE).min(WIDE);
    let across = ((room + GAP) / (TILE + GAP)).floor().clamp(1.0, 3.0) as usize;
    let shelf = |shelf: Shelf| {
        let pages: Vec<_> = app.docs.on(shelf).collect();
        let tiles = pages.chunks(across).map(|pages| {
            let tiles = pages.iter().map(|(at, doc)| tile(*at, doc, look));
            // The last ones are as wide as those above them.
            let none = (pages.len()..across).map(|_| el().grow(1.0).w(0.0));
            row().w_full().gap(GAP).children(tiles).children(none)
        });
        col()
            .key(shelf.title())
            .w_full()
            .mt(40.0)
            .gap(12.0)
            .child(text(shelf.title()).font(GROUP).color(look.ink).role("heading"))
            .child(col().w_full().gap(GAP).children(tiles))
    };
    col().key("docs-all").w_full().child(head).children(shelves(app).map(shelf))
}

/// The shelves with something on them.
fn shelves(app: &App) -> impl Iterator<Item = Shelf> {
    Shelf::ALL.into_iter().filter(|it| app.docs.on(*it).next().is_some())
}

/// A page in the list.
fn tile(at: usize, doc: &Arc<Doc>, look: &Look) -> El {
    let (image, colors) = mark(doc.shelf);
    let is_code = doc.shelf.is_reference();
    let font = if is_code { TextStyle { weight: 500.0, ..CODE } } else { TITLE };
    let brief = plain(first(&doc.brief()));
    let words = text(brief.clone()).font(SMALL.lh(17.0)).color(look.muted).wrap().max_lines(2);
    let words = words.help_when_truncated(brief);
    let it = row()
        .key(doc.key.clone())
        .label(doc.page.title.clone())
        .w_full()
        .h(76.0)
        .px(12.0)
        .py(11.0)
        .gap(11.0)
        .radius(BLOCK)
        .border(1.0, look.line)
        .hover(look.hover)
        .child(look.solid(image, colors, 24.0).mt(1.0))
        .child(col().grow(1.0).w(0.0).child(line(&doc.page.title, font, look.ink)).child(words));
    // Its own padding would make it wider than one that isn't there.
    el().grow(1.0).w(0.0).child(leads(it, Spot { doc: at, part: None }))
}

/// The first sentence of something.
pub fn first(words: &str) -> &str {
    words.split_inclusive(". ").next().unwrap_or_default().trim()
}

/// Some Markdown without its marks, for where there is only one line.
pub fn plain(words: &str) -> String {
    let mut plain = String::with_capacity(words.len());
    let mut rest = words;
    while let Some((before, after)) = rest.split_once("](") {
        plain.push_str(&before.replacen('[', "", 1));
        rest = after.split_once(')').map_or("", |it| it.1);
    }
    plain.push_str(rest);
    plain.replace(['`', '*'], "")
}

/// How something is called, without the types and values that its page tells of.
fn short(written: &str) -> String {
    let Some((name, rest)) = written.split_once('(') else { return written.to_owned() };
    let (mut depth, mut is_name, mut short) = (0, true, format!("{name}("));
    for letter in rest.chars() {
        match letter {
            ')' if depth == 0 => break,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => (is_name, short) = (true, short + ","),
            ':' | '=' => is_name = false,
            _ if is_name && depth == 0 => short.push(letter),
            _ => {}
        }
    }
    // What was before a value is a space.
    short.replace(" ,", ",").trim_end().to_owned() + ")"
}

// One page.

/// Some of what a page says, with a link on every name that there is a page about.
fn words(text: &str, key: String, font: TextStyle, doc: &Arc<Doc>, app: &App, look: &Look) -> El {
    let (all, from) = (Arc::clone(&app.docs), Arc::clone(doc));
    let leads = move |link: &str| link.contains("://") || all.follow(&from.key, link).is_some();
    let (all, from) = (Arc::clone(&app.docs), Arc::clone(doc));
    let named = move |words: &str| all.named(&from, words).map(|it| all.link(it));
    document::example(Markdown::new(text), app, look)
        .key(key)
        .selectable(true)
        .html_as_text(false)
        .link_targets(leads)
        .code_link(look.blue.ink, named)
        .on_link_tx(|app: &mut App, link, tx| app.follow(link, tx))
        .render(&document::style(look).body_font(font))
        .w_full()
}

fn one(doc: &Arc<Doc>, reading: Reading, app: &App, look: &Look) -> El {
    let (image, colors) = mark(doc.shelf);
    let is_reference = doc.shelf.is_reference();
    let above = row()
        .key("docs-above")
        .gap(8.0)
        .items_center()
        .child(look.solid(image, colors, 20.0))
        .child(line(
            doc.made.as_ref().map_or(doc.shelf.one(), |it| of_game(it.sort)),
            SMALL,
            look.muted,
        ))
        .children(doc.made.as_ref().map(|it| source(it, look)));
    let title = text(doc.page.title.clone())
        .font(HUGE)
        .color(look.ink)
        .selectable(true)
        .wrap()
        .role("heading")
        .mt(10.0);
    let brief = words(&doc.page.brief, "brief".to_owned(), BRIEF, doc, app, look);
    let mut it = col().key(doc.key.clone()).w_full().child(above).child(title);
    it = it.child(col().w_full().mt(8.0).child(brief));
    let lead = doc.lead();
    if !lead.is_empty() {
        it = it.child(words(lead, "lead".to_owned(), WORDS, doc, app, look).mt(14.0));
    }
    let has_list = is_reference && doc.page.parts.len() > 1;
    if has_list {
        it = it.child(overview(doc, reading, app, look));
    }
    let mut last_is_wide = true;
    for (at, part) in doc.page.parts.iter().enumerate() {
        let is_wide = doc.is_wide(at);
        // The list above says all there is of those.
        let is_bare = |at: usize| has_list && doc.is_bare(at);
        let mut under = (at + 1..doc.page.parts.len()).take_while(|it| !doc.is_wide(*it));
        if is_bare(at) || is_wide && doc.made.is_some() && under.all(is_bare) {
            continue;
        }
        if !is_wide && !last_is_wide && is_reference {
            it = it.child(el().w_full().mt(22.0).child(look.rule()));
        }
        it = it.child(section(at, part, doc, reading, app, look).mt(if is_wide {
            44.0
        } else {
            20.0
        }));
        last_is_wide = is_wide;
    }
    it.child(others(reading, app, look))
}

/// What something in a game is called.
fn of_game(sort: Sort) -> &'static str {
    match sort {
        Sort::Trait => "Trait",
        Sort::Interface => "Interface",
        Sort::Enum => "Enum",
        Sort::File => "File",
        _ => "Class",
    }
}

/// Leads to where something in a game is made.
fn source(made: &Made, look: &Look) -> El {
    let (path, range) = (made.path.clone(), made.range.clone());
    row()
        .key("docs-source")
        .role("link")
        .label(format!("Open {path}"))
        .h(22.0)
        .px(7.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .focusable(true)
        .hover(look.hover)
        .cursor(Cursor::Pointer)
        .child(icon(&icons::CODE, 13.0).color(look.blue.ink))
        .child(line(&path, SMALL, look.blue.ink))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            app.go_and_remember(&path, range.clone(), tx);
        })
}

/// What a page has, one line for each, as it is easier to see there what there is.
fn overview(doc: &Arc<Doc>, reading: Reading, app: &App, look: &Look) -> El {
    let room = (app.page_width() - 2.0 * SIDE).min(MEASURE);
    let mut all = col().key("overview").w_full().mt(26.0).gap(18.0);
    let mut group: Vec<El> = Vec::new();
    let mut title: Option<&str> = None;
    let put = |all: El, title: Option<&str>, rows: Vec<El>| {
        if rows.is_empty() {
            return all;
        }
        let title = title.map(|it| text(it.to_owned()).font(HEADING).color(look.soft).px(4.0));
        all.child(col().w_full().gap(7.0).children(title).child(look.group(rows)))
    };
    for (at, part) in doc.page.parts.iter().enumerate() {
        if part.name.is_none() {
            if doc.is_wide(at) {
                all = put(all, title, std::mem::take(&mut group));
                title = Some(&part.written);
            }
            continue;
        }
        let (image, color) = suggesting::kind(sort(part), look);
        let written = short(&part.written);
        let sign = suggesting::coded(&written, CODE, look).truncate().shrink();
        let sign = sign.help_when_truncated(&*written);
        let row = row()
            .key(if doc.is_bare(at) { part_key(at) } else { format!("row {at}") })
            .label(part.written.clone())
            .w_full()
            .h(ROW)
            .px(11.0)
            .gap(9.0)
            .items_center()
            .hover(look.hover)
            .child(icon(image, 13.0).color(color).a11y_hidden())
            .child(row().w(room * NAMES).clip_rounded(0.0).child(sign))
            .child(row().grow(1.0).w(0.0).child(line(
                &plain(first(&part.about)),
                SMALL,
                look.muted,
            )));
        group.extend(reading.doc.map(|doc| leads(row, Spot { doc, part: Some(at) })));
    }
    put(all, title, group)
}

/// A heading of a page, or one of the things it has, with all that is said of it.
fn section(at: usize, part: &Part, doc: &Arc<Doc>, reading: Reading, app: &App, look: &Look) -> El {
    let under = doc.under(at);
    let head = match &part.name {
        Some(_) => {
            let (image, color) = suggesting::kind(sort(part), look);
            row()
                .w_full()
                .gap(10.0)
                .child(row().h(24.0).items_center().child(icon(image, 15.0).color(color)))
                .child(
                    suggesting::coded(&part.written, SIGN, look)
                        .selectable(true)
                        .wrap()
                        .w(0.0)
                        .grow(1.0),
                )
        }
        None => {
            let font = if doc.is_wide(at) { GROUP } else { HEAD_OF };
            text(plain(&part.written)).font(font).color(look.ink).selectable(true).wrap()
        }
    };
    // What somebody was led to is marked, as it isn't always at the top.
    let is_it = reading.part == Some(at) && part.name.is_some();
    let bar = is_it.then(|| {
        el().pin(Some(-16.0), Some(0.0), None, Some(0.0)).w(3.0).radius(1.5).fill(look.blue.ink)
    });
    let said = (!under.is_empty()).then(|| {
        let inset = if part.name.is_some() { 25.0 } else { 0.0 };
        let said = words(under, format!("words {at}"), WORDS, doc, app, look);
        col().w_full().pl(inset).pt(if part.name.is_some() { 4.0 } else { 10.0 }).child(said)
    });
    col()
        .key(part_key(at))
        .role("group")
        .label(part.written.clone())
        .w_full()
        .children(bar)
        .child(head.role("heading"))
        .children(said)
}

/// The pages before and after this one.
fn others(reading: Reading, app: &App, look: &Look) -> El {
    let Some(doc) = reading.doc else { return el() };
    let [before, after] = app.docs.beside(doc);
    let other = |to: Option<usize>, is_before: bool| {
        let Some(at) = to else { return el().grow(1.0).w(0.0) };
        let title = &app.docs.all[at].page.title;
        let image = if is_before { &icons::LEFT } else { &icons::RIGHT };
        let arrow = icon(image, 14.0).color(look.muted).a11y_hidden();
        let name = line(title, TITLE, look.ink);
        let it = row()
            .key(if is_before { "docs-before" } else { "docs-after" })
            .label(title.clone())
            .grow(1.0)
            .w(0.0)
            .h(46.0)
            .px(14.0)
            .gap(10.0)
            .items_center()
            .radius(BLOCK)
            .border(1.0, look.line)
            .hover(look.hover);
        let it = if is_before {
            it.child(arrow).child(name)
        } else {
            it.child(el().grow(1.0)).child(name).child(arrow)
        };
        leads(it, Spot { doc: at, part: None })
    };
    row().w_full().mt(64.0).gap(GAP).child(other(before, true)).child(other(after, false))
}

// The panel.

/// What is on the page, to go there.
pub fn contents(reading: Reading, app: &App, look: &Look) -> El {
    let Some((doc, at_doc)) = reading.page(&app.docs).zip(reading.doc) else {
        let shelf = |it: Shelf| {
            let (image, _) = mark(it);
            let row = row()
                .key(it.title())
                .role("link")
                .label(it.title())
                .w_full()
                .h(26.0)
                .px(8.0)
                .gap(8.0)
                .radius(CONTROL)
                .items_center()
                .focusable(true)
                .hover(look.hover)
                .child(icon(image, 14.0).color(look.muted))
                .child(line(it.title(), BODY, look.soft));
            row.on_press(move |_: &mut App, tx: &mut Tx| tx.scroll_key_to(it.title(), 24.0))
        };
        return col().key("contents").w_full().children(shelves(app).map(shelf));
    };
    let entry = |(at, part): (usize, &Part)| {
        let is_wide = doc.is_wide(at);
        let is_it = reading.part == Some(at);
        let color = if is_it {
            look.ink
        } else if is_wide {
            look.soft
        } else {
            look.muted
        };
        let name = match part.name.as_deref() {
            Some("new") => part.written.split('(').next().unwrap_or_default().to_owned(),
            Some(name) => name.to_owned(),
            None => plain(&part.written),
        };
        let has_above =
            !is_wide && doc.page.parts.iter().take(at).enumerate().any(|it| doc.is_wide(it.0));
        let image = part.name.as_ref().map(|_| {
            let (image, color) = suggesting::kind(sort(part), look);
            icon(image, 12.0).color(color).a11y_hidden()
        });
        let font = if is_wide {
            TITLE
        } else if part.name.is_some() {
            CODE
        } else {
            BODY
        };
        let it = row()
            .key(format!("to {at}"))
            .label(name.clone())
            .w_full()
            .h(25.0)
            .mt(if is_wide && at > 0 { 8.0 } else { 0.0 })
            .pl(if has_above { 16.0 } else { 8.0 })
            .pr(8.0)
            .gap(7.0)
            .radius(CONTROL)
            .items_center()
            .children(image)
            .child(line(&name, font, color));
        let it = if is_it { it.fill(look.select) } else { it.hover(look.hover) };
        leads(it, Spot { doc: at_doc, part: Some(at) })
    };
    let all = doc.page.parts.iter().enumerate().map(entry);
    col().key("contents").w_full().children(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_told_without_its_types() {
        assert_eq!(short("lerp(from: number, to: number): number"), "lerp(from, to)");
        assert_eq!(short("print(text, x = 0, y = 0)"), "print(text, x, y)");
        assert_eq!(short("find(test: function(a, b): c, ...more?: map)"), "find(test, ...more?)");
        assert_eq!(short("width: number"), "width: number");
        assert_eq!(short("clear()"), "clear()");
    }

    #[test]
    fn marks_are_left_out_of_one_line() {
        assert_eq!(plain("Use `a()`, or [the *other*](b.md)."), "Use a(), or the other.");
        assert_eq!(first("One thing. And another."), "One thing.");
    }
}
