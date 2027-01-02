//! A page of Markdown that is written on. Each block is a field that looks as it does when it is read: the signs of
//! Markdown are only seen around the words that the caret is in.

use std::ops::Range;
use std::rc::Rc;

use rune::{
    Cursor, El, InputPress, KeyEvent, ScrollSpec, Span, TextDecoration, TextEdit, TextStyle, Tx,
    col, el, icon, row, text, text_input,
};
use rune_kit::{Checkbox, ScrollBar};
use studio_core::blocks::{self, Block, Kind, Mark, Run};

use super::document::{self, MEASURE, SIDE, SOURCE, TEXT, heading, heading_key, heading_room};
use super::field::field;
use super::sprite::{FIELD, bar, divider, drop_down, popup_menu, toggle};
use super::suggesting::{OVER_ALL, floats};
use crate::app::App;
use crate::art::Popup;
use crate::commands::Command;
use crate::icons;
use crate::page_act::{KINDS, MARKS, PageAct};
use crate::parts::{Off, at_once, grouped, line};
use crate::tabs::Shown;
use crate::text::TextEditor;
use crate::theme::*;
use crate::writing::{Row, Writing, field_key, link_key};

/// How far what is in a list is from where the list begins, and how far its items are from each other.
const LIST: [f32; 2] = [26.0, 8.0];
/// What is free inside of a block of code.
const INSIDE: [f32; 2] = [18.0, 14.0];
/// The line beside a quote, and what is free after it.
const BAR: [f32; 2] = [3.0, 18.0];
/// How wide the list of kinds is, how tall a row of it, and what is free around them.
const OFFERS: [f32; 3] = [220.0, 28.0, 4.0];

pub fn page(app: &App, shown: &Shown, editor: &TextEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let writing = &editor.writing;
    let here = app.tabs.is_here().then(|| writing.here()).flatten();
    let mut sheet = col().key("written").w_full().max_w(MEASURE + 2.0 * SIDE);
    let mut before = None;
    for (at, (block, row)) in writing.blocks.iter().zip(&writing.rows).enumerate() {
        let over = before.map_or(0.0, |it| between(it, block));
        let is_here = here == Some(at);
        sheet = sheet.child(placed(app, shown.path(), (block, row), is_here, over, look, layer));
        before = Some(block);
    }
    let offers = writing.offers();
    if let Some(row) = here.map(|it| &writing.rows[it]).filter(|_| !offers.is_empty()) {
        let chosen = writing.offered.min(offers.len() - 1);
        sheet = sheet.child(offered(row, &offers, chosen, look));
    }
    // Whoever presses under the last block goes on there.
    let rest = el()
        .key("page-end")
        .w_full()
        .grow(1.0)
        .min_h(96.0)
        .cursor(Cursor::Text)
        // The arrows lead to the last block too, and Return goes on after it.
        .role("none")
        .on_press(|app: &mut App, _: &mut Tx| app.write_at_end());
    let scroller = col()
        .key(shown.key())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset(shown.hears_scroll())
        .on_mount_any(shown.goes_back())
        .child(row().w_full().justify_center().pt(44.0).child(sheet))
        .child(rest)
        .scroll_bar_styled(look.bar());
    col()
        .key("writing")
        .w_full()
        .h_full()
        .children(editor.upkeep.bar.as_ref().map(|it| bar(it, look)))
        .child(tools(app, writing, look, layer))
        .child(scroller)
        .child(status(app, writing, look))
}

/// What is free over a block and under it.
fn room(block: &Block) -> [f32; 2] {
    match block.kind {
        Kind::Heading(size) => heading_room(size),
        Kind::Quote | Kind::Other => [26.0; 2],
        Kind::Code => [24.0; 2],
        Kind::Rule => [44.0; 2],
        _ => [18.0; 2],
    }
}

fn between(before: &Block, block: &Block) -> f32 {
    if before.kind.is_item() && (block.kind.is_item() || block.level > 0) {
        return LIST[1];
    }
    room(before)[1].max(room(block)[0])
}

/// A block where it is on the page, with what moves it beside it.
fn placed(
    app: &App,
    path: &str,
    (block, it): (&Block, &Row),
    is_here: bool,
    over: f32,
    look: &Look,
    layer: &mut Vec<El>,
) -> El {
    let id = it.id;
    let writing = app.table_at(path).map(|it| &it.writing);
    let is_pointed = writing.is_some_and(|it| it.pointed == Some(id));
    let is_open = app.art.popup == Some(Popup::Block(id));
    let handle = (is_here || is_pointed || is_open).then(|| {
        let tall = match block.kind {
            Kind::Heading(size) => heading(size).line_height,
            Kind::Code => SOURCE.line_height + 2.0 * INSIDE[1],
            Kind::Rule => 1.0,
            _ => TEXT.line_height,
        };
        let top = over + (tall.min(50.0) - 28.0) / 2.0;
        handle(app, id, look, layer).pin(Some(6.0), Some(top), None, None)
    });
    let path = path.to_owned();
    let level = block.level as f32 * LIST[0];
    col()
        .key(format!("row of {}", field_key(id)))
        .w_full()
        .pt(over)
        .pl(SIDE + level)
        .pr(SIDE)
        .on_hover_change(move |app: &mut App, is_on, _: &mut Tx| {
            let Some(writing) = app.table_at_mut(&path).map(|it| &mut it.writing) else { return };
            if is_on {
                writing.pointed = Some(id);
            } else if writing.pointed == Some(id) {
                writing.pointed = None;
            }
        })
        // The outline goes here.
        .children(
            matches!(block.kind, Kind::Heading(_))
                .then(|| el().key(heading_key(block.range.start)).w_full().h(0.0)),
        )
        .child(drawn(app, block, it, look))
        .children(handle)
}

/// The button beside a block, with all that can be done to it.
fn handle(app: &App, id: u64, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = look.icon_button("block-handle", &icons::GRIP, "Block", |_: &mut App, _| {});
    let menu = popup_menu(app, "block-menu", Popup::Block(id), trigger).label("Block");
    // It is about the block it stands beside, and not about the one with the caret.
    let item = |it: PageAct| {
        let item = rune_kit::MenuItem::new(it.title()).icon(it.icon());
        item.on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.close_menus();
            app.go_to_writing(id);
            it.run(app, tx);
        })
    };
    let moves = [PageAct::Duplicate, PageAct::BlockUp, PageAct::BlockDown];
    let of_words = app.writing().and_then(|it| it.place_of(id).map(|at| it.blocks[at].kind));
    let can_turn = of_words.is_some_and(|it| it != Kind::Rule && it != Kind::Other);
    let kinds: &[PageAct] = if can_turn { KINDS } else { &[] };
    let is_it = |it: &PageAct| of_words.is_some_and(|kind| PageAct::of_kind(kind) == Some(*it));
    let kinds = kinds.iter().filter(|it| !is_it(it)).map(|it| Some(item(*it))).collect();
    let groups: [Vec<_>; 3] = [
        kinds,
        moves.into_iter().map(|it| Some(item(it))).collect(),
        vec![Some(item(PageAct::RemoveBlock).danger(true))],
    ];
    grouped(menu, groups).build(&look.kit, layer)
}

/// A block as it looks.
fn drawn(app: &App, block: &Block, it: &Row, look: &Look) -> El {
    match block.kind {
        Kind::Heading(size) => words(block, it, heading(size), look.ink, look),
        Kind::Quote => row()
            .w_full()
            .gap(BAR[1])
            .child(el().w(BAR[0]).fill(look.line).radius(1.5))
            .child(words(block, it, TEXT, look.soft, look).w(0.0).grow(1.0)),
        Kind::Bullet | Kind::Numbered(_) | Kind::Task(_) => {
            let mark = mark(block, it, look);
            let color = if block.kind == Kind::Task(true) { look.muted } else { look.prose };
            let mark = row().w(LIST[0]).h(TEXT.line_height).items_center().child(mark);
            let words = words(block, it, TEXT, color, look).w(0.0).grow(1.0);
            row().w_full().items_start().child(mark).child(words)
        }
        Kind::Rule => {
            let id = it.id;
            el().key(field_key(id)).w_full().h(1.0).fill(look.line).role("separator")
        }
        Kind::Code => code(block, it, look),
        Kind::Other => other(app, block, it, look),
        Kind::Text => words(block, it, TEXT, look.prose, look),
    }
}

/// What stands before an item of a list.
fn mark(block: &Block, it: &Row, look: &Look) -> El {
    let id = it.id;
    match block.kind {
        Kind::Numbered(number) => line(&format!("{number}."), TEXT, look.muted),
        Kind::Task(is_done) => Checkbox::new(is_done)
            .label(if block.words.is_empty() { "Task" } else { &block.words })
            .hide_label()
            .on_toggle(move |app: &mut App| app.tick(id))
            .build(&look.kit),
        _ => {
            let dot = el().size(5.0, 5.0).radius(2.5).ml(4.0);
            if block.level.is_multiple_of(2) {
                dot.fill(look.muted)
            } else {
                dot.border(1.0, look.muted)
            }
        }
    }
}

/// The field of a block, without what it looks like.
fn bare(block: &Block, it: &Row, style: TextStyle, color: rune::Color, look: &Look) -> El {
    let id = it.id;
    let label = PageAct::of_kind(block.kind).map_or("Source", PageAct::title);
    text_input(&it.edit, style)
        .key(field_key(id))
        .label(format!("{label}, Block {}", it.number))
        .w_full()
        .color(color)
        .caret(look.ink, look.blue.ink.alpha(0.28))
        .return_inserts_newline(true)
        .indent_with_tab(false)
        .on_edit_opt(move |app: &mut App| row_of(app, id))
        .on_input_change(move |app: &mut App, _: &mut Tx| app.typed_in(id))
        .on_input_selection(move |app: &mut App, _: &mut Tx| app.is_in(id))
        .on_input_key(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| app.block_key(id, key, tx))
}

fn row_of(app: &mut App, id: u64) -> Option<&mut TextEdit> {
    let writing = app.writing_mut()?;
    let at = writing.place_of(id)?;
    writing.rows.get_mut(at).map(|it| &mut it.edit)
}

/// A block of words. Those that are bold and so on look so.
fn words(block: &Block, it: &Row, style: TextStyle, color: rune::Color, look: &Look) -> El {
    let (id, runs) = (it.id, blocks::runs(&block.words));
    let (from, to) = it.edit.range();
    let is_in = |run: &Run| it.edit.focused && run.whole.start <= to && from <= run.whole.end;
    let (mut grounds, mut spans) = (Vec::new(), Vec::new());
    let (mut lines, mut hidden) = (Vec::new(), Vec::new());
    for run in &runs {
        let Range { start, end } = run.inside;
        let span = Span::new(start, end);
        spans.push(match run.mark {
            Mark::Bold => span.weight(style.weight.max(600.0)).color(look.ink),
            Mark::Italic => span.italic(),
            Mark::Code => {
                let small = span.mono().size(style.size * 0.875);
                small.color(look.ink)
            }
            Mark::Link => span.color(look.blue.ink),
            Mark::Strike => span.color(look.muted),
        });
        match run.mark {
            Mark::Code => {
                grounds.push(Span::new(run.whole.start, run.whole.end).bg(look.select, 0.0))
            }
            Mark::Strike => lines.push(TextDecoration::strikethrough(start..end)),
            Mark::Link => {
                let it = TextDecoration::underline(start..end);
                lines.push(it.color(look.blue.ink.alpha(0.35)));
            }
            _ => {}
        }
        for sign in run.signs().into_iter().filter(|it| !it.is_empty()) {
            if is_in(run) {
                spans.push(Span::new(sign.start, sign.end).color(look.muted));
            } else if run.mark == Mark::Code {
                // They are what is free around it, or the words beside it would be too close.
                let none = rune::Color::TRANSPARENT;
                spans.push(Span::new(sign.start, sign.end).mono().size(6.0).color(none));
            } else {
                hidden.push(sign);
            }
        }
    }
    let hint = match block.kind {
        Kind::Heading(1) => "Title",
        Kind::Heading(_) => "Heading",
        Kind::Text => "Write, or type / for more",
        Kind::Task(_) => "Task",
        _ => "",
    };
    let is_hinted = block.words.is_empty() && (it.edit.focused || block.kind != Kind::Text);
    let it = bare(block, it, style, color, look)
        .spans([grounds, spans].concat())
        .text_decorations(lines);
    let it = it.conceal(hidden).on_input_press(move |app: &mut App, press: &InputPress, tx| {
        if !press.mods().primary() || press.clicks() != 1 {
            return false;
        }
        let Some(at) = press.glyph_offset() else { return false };
        let is_it = |it: &&Run| it.mark == Mark::Link && it.whole.contains(&at);
        let Some(link) = runs.iter().find(is_it).map(|it| it.link.clone()) else { return false };
        app.is_in(id);
        app.follow(&link, tx);
        true
    });
    if is_hinted { it.placeholder(hint, look.muted) } else { it }
}

/// A block of code, in its colors.
fn code(block: &Block, it: &Row, look: &Look) -> El {
    let language = Some(block.language.as_str()).filter(|it| !it.is_empty());
    let colors = document::colors(language, &block.words);
    let field = bare(block, it, SOURCE, look.ink, look).spans(look.syntax.spans(&colors, 0));
    look_of_code(field, look)
}

fn look_of_code(field: El, look: &Look) -> El {
    el().w_full()
        .px(INSIDE[0])
        .py(INSIDE[1])
        .radius(BLOCK)
        .border(1.0, look.line)
        .fill(look.block)
        .child(field)
}

/// A table, a picture or HTML: what it looks like, and its source while somebody writes in it.
fn other(app: &App, block: &Block, it: &Row, look: &Look) -> El {
    let id = it.id;
    let Some(page) = it.page.as_ref().filter(|_| !it.edit.focused) else {
        return look_of_code(bare(block, it, SOURCE, look.ink, look), look);
    };
    let wide = (app.page_width() - 2.0 * SIDE).min(MEASURE);
    let page = Rc::clone(page);
    el().key(field_key(id))
        .w_full()
        .role("button")
        .label(format!("Edit Source, Block {}", it.number))
        .focusable(true)
        .radius(CONTROL)
        .on_press(move |app: &mut App, _: &mut Tx| app.go_to_writing(id))
        .child(document::words(&page, wide, &document::style(look), app, look))
}

/// The kinds that a block can become after `/`.
fn offered(it: &Row, offers: &[PageAct], chosen: usize, look: &Look) -> El {
    let [wide, tall, inset] = OFFERS;
    let entry = |(at, act): (usize, &PageAct)| {
        let (act, is_chosen) = (*act, at == chosen);
        let it = row()
            .key(format!("offer {}", act.title()))
            .role("option")
            .label(act.title())
            .checked(is_chosen)
            .w_full()
            .h(tall)
            .px(8.0)
            .gap(8.0)
            .radius(CONTROL)
            .items_center()
            .child(icon(act.icon(), 14.0).color(look.soft).a11y_hidden())
            .child(line(act.title(), BODY, look.ink))
            .cursor(Cursor::Pointer)
            .on_press(move |app: &mut App, _: &mut Tx| app.begin_kind(act));
        if is_chosen { it.fill(look.select) } else { it.hover(look.hover) }
    };
    let list = col()
        .key("offers")
        .role("listbox")
        .label("Blocks")
        .w(wide)
        .padding(inset)
        .children(offers.iter().enumerate().map(entry));
    let list = at_once(floats(list, look)).instant_changes().anchored(
        field_key(it.id),
        rune::Side::Bottom,
        rune::Align::Start,
        6.0,
    );
    el().key("offers-spot").size(0.0, 0.0).portal(OVER_ALL, list)
}

/// What can be done to the block somebody writes in, and where the link at the caret leads.
fn tools(app: &App, writing: &Writing, look: &Look, layer: &mut Vec<El>) -> El {
    let (block, here) = writing.block().unzip();
    let kind = block.map(|it| it.kind);
    let act = kind.and_then(PageAct::of_kind);
    let name = if block.is_some() && act.is_none() { "Source" } else { "Text" };
    let trigger = drop_down(look, act.map_or(name, PageAct::title), "Block type");
    let trigger = trigger.w(132.0).off(!PageAct::Text.can(app));
    let menu = popup_menu(app, "kind-menu", Popup::Kind, trigger).label("Block type");
    let items = KINDS.iter().map(|it| Some(Command::Page(*it).item(app).checked(act == Some(*it))));
    let menu = grouped(menu, [items]).build(&look.kit, layer);
    let marks = writing.marks();
    let button = |it: PageAct, is_on| {
        let (key, name) = (it.title(), it.title());
        toggle(look, key, it.icon(), name, is_on, move |app, tx| it.run(app, tx))
            .help_keys(it.keys())
            .off(!it.can(app))
    };
    let of_words = MARKS.map(|it| button(it, marks.iter().any(|run| Some(run.mark) == it.mark())));
    let lists = [PageAct::Bullets, PageAct::Numbers, PageAct::Tasks];
    let lists = lists.map(|it| button(it, act == Some(it)));
    let link = marks.iter().find(|it| it.mark == Mark::Link);
    let field = here.and_then(|it| {
        let id = it.id;
        let (name, field) = if kind == Some(Kind::Code) {
            let language = block.map_or("", |it| &it.language);
            let set = move |app: &mut App, it: &str| app.say_language(id, it);
            let key = format!("language {id}");
            ("Language", self::field(app, look, &key, "Language", language, set))
        } else {
            let is_typed = app.art.typing.as_deref() == Some(&link_key(id));
            let value = match link {
                Some(it) => &it.link,
                None if is_typed => "",
                None => return None,
            };
            let chosen = [it.edit.anchor, it.edit.focus];
            let set = move |app: &mut App, it: &str| app.link_to(id, chosen, it);
            ("Link", self::field(app, look, &link_key(id), "Link", value, set))
        };
        let open = link.map(|it| {
            let link = it.link.clone();
            let follow = move |app: &mut App, tx: &mut Tx| app.follow(&link, tx);
            look.icon_button("open-link", &icons::OPEN_OUTSIDE, "Open Link", follow)
        });
        let it = row()
            .key("block-field")
            .gap(8.0)
            .items_center()
            .shrink()
            .min_w(0.0)
            .child(divider(look));
        let it = it.child(text(name).font(SMALL).color(look.soft));
        Some(it.child(row().w(180.0).shrink().min_w(0.0).child(field)).children(open))
    });
    // Where there is no room for all of it, what is in a menu as well goes first.
    let wide = app.page_width();
    let has_marks = field.is_none() || wide >= 560.0;
    let has_lists = wide >= if field.is_some() { 690.0 } else { 440.0 };
    row()
        .key("writing-tools")
        .role("toolbar")
        .label("Document")
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(2.0)
        .items_center()
        .child(menu)
        .children(has_marks.then(|| divider(look)))
        .children(has_marks.then_some(of_words).into_iter().flatten())
        .children(has_lists.then(|| divider(look)))
        .children(has_lists.then_some(lists).into_iter().flatten())
        .children(field)
}

fn status(app: &App, writing: &Writing, look: &Look) -> El {
    let all = writing.blocks.iter().filter(|it| it.kind.is_words());
    let count: usize = all.map(|it| it.words.split_whitespace().count()).sum();
    let count = if count == 1 { "1 word".to_owned() } else { format!("{count} words") };
    let note = app.art.note.as_ref().map(|it| line(it, SMALL, look.red.ink).role("alert"));
    let said = |words: &str| line(words, SMALL, look.muted);
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(row().grow(1.0).w(0.0).children(note))
        .child(said(&count))
        .child(said("Markdown"))
}
