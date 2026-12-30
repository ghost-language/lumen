//! What was found in every file of the game, and the fields for what is looked for.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{
    El, GrowthSpec, Key, KeyEvent, ScrollFade, ScrollSpec, TextEdit, Tx, col, el, icon, row, text,
};
use rune_kit::{ScrollBar, TextInput};
use studio_core::code::{Finder, Match};

use super::Inside;
use crate::app::App;
use crate::icons;
use crate::kinds;
use crate::parts::{Off, line};
use crate::searching::{Row, WORDS};
use crate::theme::*;
use crate::view::sprite::toggle;

const ROW: f32 = 25.0;
/// How far in what is in a file begins.
const IN: f32 = 28.0;

pub fn search(app: &App, look: &Look) -> Inside {
    let body = col()
        .key("search")
        .role("search")
        .label("Find in Files")
        .w_full()
        .h_full()
        .child(
            app.searching.uses.as_ref().map_or_else(|| fields(app, look), |it| uses_of(it, look)),
        )
        .child(says(app, look))
        .children(done(app, look))
        .child(list(app, look));
    Inside::new(body)
}

fn input(
    label: &'static str,
    key: &'static str,
    it: &TextEdit,
    edit: impl Fn(&mut App) -> &mut TextEdit + 'static,
    look: &Look,
) -> El {
    TextInput::new(it)
        .label(label)
        .placeholder(label)
        .text_style(BODY)
        .height(28.0)
        .width(None)
        .on_edit(edit)
        .on_change(move |app: &mut App, _| {
            if key == WORDS {
                app.search_typed();
            }
        })
        .on_key_preview(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => app.step_match(!key.mods.shift, tx),
                Key::Escape => app.end_searching(tx),
                _ => return false,
            }
            true
        })
        .build(&look.kit)
        .key(key)
}

fn fields(app: &App, look: &Look) -> El {
    let it = &app.searching;
    let more = if it.is_replacing { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let name = if it.is_replacing { "Hide Replace" } else { "Show Replace" };
    let more = look
        .icon_button("search-and-replace", more, name, |app, _| {
            app.searching.is_replacing = !app.searching.is_replacing;
        })
        .w(20.0);
    let words = input("Search", WORDS, &it.words, |app| &mut app.searching.words, look);
    let first = row()
        .w_full()
        .gap(2.0)
        .items_center()
        .child(more)
        .child(el().grow(1.0).w(0.0).child(words));
    let second = it.is_replacing.then(|| {
        let with =
            input("Replace with", "search-with", &it.with, |app| &mut app.searching.with, look);
        let all = look
            .icon_button("replace-everywhere", &icons::REPLACE_ALL, "Replace All", |app, _| {
                app.replace_matches(None);
            })
            .off(!app.can_replace_matches());
        row()
            .w_full()
            .gap(2.0)
            .items_center()
            .child(el().w(20.0))
            .child(el().grow(1.0).w(0.0).child(with))
            .child(all)
    });
    let only = it.folder.as_ref().map(|it| only(it, look));
    let fields = col().w_full().pl(4.0).pr(8.0).pt(8.0).gap(6.0);
    fields.child(first).children(second).children(only)
}

/// The folder that it is looked for in, and the way back to all of them.
fn only(folder: &str, look: &Look) -> El {
    let back = look
        .icon_button("search-all", &icons::CLOSE, "Search All Folders", |app, _| {
            app.search_only(None);
        })
        .size(20.0, 20.0);
    let it = row()
        .key("search-only")
        .label(format!("Only in {folder}"))
        .max_w_frac(1.0)
        .h(24.0)
        .pl(7.0)
        .pr(2.0)
        .gap(6.0)
        .items_center()
        .radius(CONTROL)
        .fill(look.select)
        .child(icon(&icons::FOLDER, 13.0).color(look.soft).a11y_hidden())
        .child(row().shrink().min_w(0.0).child(line(folder, SMALL, look.ink)))
        .child(back);
    row().w_full().pl(22.0).child(it)
}

/// Whose uses are listed, and the way back.
fn uses_of(name: &str, look: &Look) -> El {
    let words = row()
        .grow(1.0)
        .w(0.0)
        .gap(6.0)
        .items_center()
        .child(icon(&icons::LIST_TREE, 14.0).color(look.soft).a11y_hidden())
        .child(text("References to").font(BODY).color(look.soft))
        .child(line(name, CODE, look.ink));
    let back = look.icon_button("end-uses", &icons::SEARCH, "Back to Search", |app, tx| {
        app.begin_searching(false, tx);
    });
    let it = row().key("uses-of").w_full().h(36.0).pl(12.0).pr(8.0).pt(8.0).items_center();
    it.child(words).child(back)
}

/// How many there are, and how it is looked for.
fn says(app: &App, look: &Look) -> El {
    let it = &app.searching;
    let (count, files) = (it.looked.count(), it.looked.files.len());
    let (words, color) = if it.why.is_some() {
        ("Can't read this regular expression".to_owned(), look.red.ink)
    } else if it.search.words.is_empty() && it.uses.is_none() {
        (String::new(), look.muted)
    } else if count == 0 {
        let words = if it.is_busy() { "" } else { "No results" };
        (words.to_owned(), look.muted)
    } else {
        let more = if it.looked.is_more { "+" } else { "" };
        let files = if files == 1 { "1 file".to_owned() } else { format!("{files} files") };
        (format!("{count}{more} in {files}"), look.muted)
    };
    let words = el()
        .key("search-count")
        // It counts while it looks, and each number is another one.
        .instant_changes()
        .role("status")
        .grow(1.0)
        .w(0.0)
        .child(line(&words, SMALL, color))
        .help(it.why.clone().unwrap_or_default());
    let search = &it.search;
    let how = [
        toggle(look, "search-case", &icons::CASE, "Match Case", search.is_exact, |it, _| {
            it.change_searching(|it| it.is_exact = !it.is_exact);
        }),
        toggle(
            look,
            "search-whole",
            &icons::WHOLE_WORD,
            "Match Whole Word",
            search.is_whole,
            |it, _| it.change_searching(|it| it.is_whole = !it.is_whole),
        ),
        toggle(
            look,
            "search-pattern",
            &icons::PATTERN,
            "Use Regular Expression",
            search.is_pattern,
            |it, _| it.change_searching(|it| it.is_pattern = !it.is_pattern),
        ),
    ];
    row()
        .w_full()
        .pl(if it.uses.is_some() { 32.0 } else { 26.0 })
        .pr(8.0)
        .py(4.0)
        .gap(1.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(words)
        .children(it.uses.is_none().then_some(how).into_iter().flatten())
}

/// What was replaced, and the way back.
fn done(app: &App, look: &Look) -> Option<El> {
    let done = app.searching.done.as_ref()?;
    let files = done.files.len();
    let files = if files == 1 { "1 file".to_owned() } else { format!("{files} files") };
    let undo = row()
        .key("take-back")
        .role("button")
        .h(22.0)
        .px(8.0)
        .items_center()
        .radius(CONTROL)
        .focusable(true)
        .hover(look.hover)
        .child(text("Undo").font(BODY).color(look.blue.ink))
        .on_press(|app: &mut App| app.take_replaced_back());
    let words = format!("Replaced {} in {files}", done.count);
    let it = row()
        .key("replaced")
        .role("status")
        .w_full()
        .h(34.0)
        .pl(14.0)
        .pr(6.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(icon(&icons::CHECK, 14.0).color(look.green.ink).a11y_hidden())
        .child(el().grow(1.0).w(0.0).child(line(&words, BODY, look.prose)))
        .child(undo);
    Some(it)
}

fn list(app: &App, look: &Look) -> El {
    let place = el().w_full().grow(1.0).min_h(0.0);
    if app.searching.search.words.is_empty() && app.searching.uses.is_none() {
        let of = app.searching.folder.as_ref().map_or("this game", |_| "this folder");
        let words = format!("Searches the code, Markdown and data files in {of}.");
        let words = text(words).font(BODY).color(look.muted).wrap();
        return place.child(el().w_full().px(14.0).pt(12.0).child(words));
    }
    let rows = Rc::new(app.searching.rows());
    let finder = app.searching.search.finder().ok().flatten();
    let (keys, count) = (Rc::clone(&rows), rows.len());
    let bar = look.bar();
    let look = Look::of(look.is_dark);
    let rows = col()
        .key("matches")
        .role("tree")
        .label("Results")
        .focus_group()
        .w_full()
        .px(6.0)
        .py(6.0)
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            count,
            ROW,
            move |app: &App, at| key_of(app, keys[at]),
            move |app: &App, at| match rows[at] {
                Row::File(file) => file_row(app, file, &look),
                Row::Match(file, number) => match_row(app, file, number, finder.as_ref(), &look),
            },
        );
    let scroller = col()
        .key("matches-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .scroll_fade(ScrollFade::strength(24.0))
        .child(rows)
        .scroll_bar_styled(bar);
    place.child(scroller)
}

fn key_of(app: &App, it: Row) -> Cow<'static, str> {
    let path = |file: usize| app.searching.looked.files.get(file).map_or("", |it| it.0.as_str());
    Cow::Owned(match it {
        Row::File(file) => format!("found in {}", path(file)),
        Row::Match(file, number) => format!("found {} {number}", path(file)),
    })
}

fn is_replacing(app: &App) -> bool {
    app.searching.is_replacing && app.searching.uses.is_none()
}

/// A number at the end of a row. Under the pointer the button that replaces what the row is about
/// is in its place.
fn end(app: &App, it: Row, number: usize, help: &str, look: &Look) -> El {
    let number = text(number.to_string()).font(SMALL).color(look.muted);
    if !is_replacing(app) {
        return number;
    }
    let button = look
        .icon_button("replace-these", &icons::REPLACE, help, move |app, _| {
            app.replace_matches(Some(it));
        })
        .size(23.0, 23.0);
    row()
        .min_w(23.0)
        .h(23.0)
        .justify_end()
        .items_center()
        .child(number.group_opacity(1.0, 0.0))
        .child(button.pin(None, Some(0.0), Some(-3.0), None).group_opacity(0.0, 1.0))
}

fn file_row(app: &App, at: usize, look: &Look) -> El {
    let Some((path, all)) = app.searching.looked.files.get(at) else { return el() };
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let is_open = !app.searching.closed.contains(path);
    let arrow = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let toggled = path.clone();
    row()
        .role("treeitem")
        .label(path.clone())
        .expanded(is_open)
        .w_full()
        .h(ROW)
        .pl(4.0)
        .pr(6.0)
        .gap(6.0)
        .radius(CONTROL)
        .items_center()
        .focusable(true)
        .hover(look.hover)
        .hover_group_pointer()
        .child(icon(arrow, 12.0).color(look.muted).a11y_hidden())
        .child(kinds::at(app, path).drawn(14.0, look))
        .child(line(name, BODY, look.ink))
        .child(el().grow(1.0).w(0.0).child(line(folder, SMALL, look.muted)))
        .child(end(app, Row::File(at), all.len(), "Replace All in File", look))
        .on_press(move |app: &mut App| {
            if !app.searching.closed.remove(&toggled) {
                app.searching.closed.insert(toggled.clone());
            }
        })
}

fn match_row(app: &App, file: usize, number: usize, finder: Option<&Finder>, look: &Look) -> El {
    let found = app.searching.looked.files.get(file).and_then(|it| it.1.get(number));
    let Some(Match { line: at, before, words, after, is_sure, .. }) = found else { return el() };
    let part = |it: &str, color| text(it.to_owned()).font(CODE).color(color).shrink_by(0.0);
    // What is going to be there instead stands beside what is there.
    let with = &app.searching.with.text;
    // In a pattern it can name what was found.
    let with = finder.map_or_else(|| with.clone(), |it| it.instead(words, &(0..words.len()), with));
    let is_replacing = is_replacing(app) && !with.is_empty();
    let whole = if is_replacing {
        format!("{before}{words}{after}\n{before}{with}{after}")
    } else {
        format!("{before}{words}{after}")
    };
    // What comes after it gives way first, then what is before, and only then what was found.
    let gives_way = |it: El, by: f32| it.shrink_by(by).truncate().help_when_truncated(&*whole);
    let mark = |it: El, fill| gives_way(it.fill(fill).radius(3.0), 1.0);
    let there = if is_replacing {
        let it = part(words, look.red.ink).strike(0, words.len(), Some(look.red.ink));
        mark(it, look.red.back)
    } else {
        mark(part(words, look.ink), if *is_sure { look.amber.back } else { look.select })
    };
    let instead = is_replacing.then(|| mark(part(&with, look.green.ink), look.green.back));
    let inside = row()
        .key("line")
        .grow(1.0)
        .w(0.0)
        .h_full()
        .items_center()
        .clip_rounded(0.0)
        .child(gives_way(part(before, look.muted), 1e3))
        .child(there)
        .children(instead)
        .child(gives_way(part(after, look.muted), 1e6));
    let it = row()
        .role("treeitem")
        .label(format!("Line {at}: {before}{words}{after}"))
        .w_full()
        .h(ROW)
        .pl(IN)
        .pr(6.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .focusable(true)
        .hover(look.hover)
        .hover_group_pointer()
        .child(inside)
        .child(end(app, Row::Match(file, number), *at, &format!("Replace in Line {at}"), look));
    let it = if *is_sure { it } else { it.help("Possible match: the type isn't known here.") };
    let is_seen = app.searching.at == Some((file, number));
    let it = if is_seen { it.fill(look.select) } else { it };
    it.on_press(move |app: &mut App, tx: &mut Tx| app.go_to_match(file, number, tx))
}
