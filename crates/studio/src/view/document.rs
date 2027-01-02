//! A page of Markdown, set like something to read.

use std::rc::Rc;
use std::sync::Arc;

use rune::{El, InlineBox, ScrollSpec, TextStyle, col, el, row};
use rune_kit::markdown::CodeFrame;
use rune_kit::syntax::{Highlight, Highlighter, Paint};
use rune_kit::{
    InlineBoxItem, InlineDecorations, Markdown, MarkdownStyle, MissingImage, ScrollBar,
};

use studio_core::headings;

use crate::app::App;
use crate::files::{self, Page};
use crate::icons;
use crate::theme::*;

/// How wide its lines are at most: about seventy letters, which is what is easy to read.
pub const MEASURE: f32 = 680.0;

/// What is free on each side of it.
pub const SIDE: f32 = 40.0;
/// What is free on each side of what is in a cell of a table.
const CELL: f32 = 12.0;

pub const TEXT: TextStyle = TextStyle::new(15.0, 400.0).lh(26.0);
pub const SOURCE: TextStyle = TextStyle::new(13.0, 400.0).mono().lh(22.0);

/// The key of the heading that begins there in the source.
pub fn heading_key(at: usize) -> String {
    format!("heading {at}")
}

/// A page as large as its place. Its key and its bar are given to it where it is put.
pub fn page(page: &Page, app: &App, look: &Look) -> El {
    let wide = (app.page_width() - 2.0 * SIDE).min(MEASURE);
    let sheet = col().w_full().max_w(MEASURE).child(words(page, wide, &style(look), app, look));
    col()
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(row().w_full().justify_center().px(SIDE).pt(44.0).pb(96.0).child(sheet))
}

/// The page beside its source, where there is less room.
pub fn beside(page: &Page, wide: f32, app: &App, look: &Look) -> El {
    const SIDE: f32 = 18.0;
    let room = (wide - 2.0 * SIDE).min(MEASURE);
    let is_small = room < 420.0;
    let style = if is_small { small(style(look)) } else { style(look) };
    let sheet = col().w_full().max_w(MEASURE).child(words(page, room, &style, app, look));
    col()
        .key("page-beside")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(row().w_full().justify_center().px(SIDE).pt(16.0).pb(48.0).child(sheet))
        .scroll_bar_styled(look.bar())
}

/// The same page in smaller letters.
pub fn small(style: MarkdownStyle) -> MarkdownStyle {
    let heading = |size: f32, tall| TextStyle::new(size, 650.0).lh(tall);
    style
        .body_font(TextStyle::new(13.0, 400.0).lh(21.0))
        .heading_font(1, heading(21.0, 27.0))
        .heading_font(2, heading(17.0, 23.0))
        .heading_font(3, heading(14.5, 21.0))
}

/// What is on a page.
pub fn words(page: &Page, wide: f32, style: &MarkdownStyle, app: &App, look: &Look) -> El {
    let (pictures, others) = (app.pictures.clone(), app.pictures.clone());
    let file = app.opened().map(|it| it.file.clone());
    let from = file.clone();
    let in_tables = Rc::clone(&page.in_tables);
    example(Markdown::from_shared(Arc::clone(&page.text)), app, look)
        .key("words")
        .selectable(true)
        .block_keys(headings(&page.text).iter().map(|it| (it.at, heading_key(it.at))))
        .html_as_text(false)
        .images(move |link| pictures.get(from.as_ref()?, link).map(|shown| shown.image))
        // Rune draws pictures only outside of tables, and in one just writes what they are.
        .on_inline_text(move |_, words| {
            let nothing = InlineDecorations::new();
            let Some(it) = in_tables.iter().find(|it| it.words == words) else { return nothing };
            let shown = file.as_ref().and_then(|file| others.get(file, &it.link));
            let Some(shown) = shown else { return nothing };
            let [across, down] = shown.size;
            let scale = ((wide / it.columns as f32 - 2.0 * CELL) / across).clamp(0.01, 1.0);
            let (across, down) = (across * scale, down * scale);
            let image = el()
                .role("image")
                .label(words.to_owned())
                .size(across, down)
                .radius(6.0)
                .pixels(shown.image.pixels());
            let place = InlineBox::new(across, down).keep_with_next(true);
            nothing.with_inline_box(
                InlineBoxItem::replace(0..words.len(), place, image).a11y_exclude_replaced(true),
            )
        })
        .on_inline_text_key((wide.to_bits(), Arc::as_ptr(&page.text).addr()))
        .missing_image(MissingImage::AltText)
        // One that leads to a place in the same page would do nothing.
        .link_targets(|link| !link.starts_with('#'))
        .on_link_tx(|app: &mut App, link, tx| app.follow(link, tx))
        .render(style)
}

/// Some code on a page, with a button that copies it while the pointer is over it.
pub fn example(it: Markdown, app: &App, look: &Look) -> Markdown {
    let copied = app.example.1.is_copied().then(|| app.example.0.clone());
    let look = Look::of(look.is_dark);
    let key = (copied.clone(), look.theme.name);
    let frame = move |card: El, code: &CodeFrame<'_>| {
        let (source, is_copied) = (code.source.to_owned(), copied.as_deref() == Some(code.source));
        let (image, name) =
            if is_copied { (&icons::CHECK, "Copied") } else { (&icons::COPY, "Copy") };
        let copy = look.icon_button("copy-example", image, name, move |app, tx| {
            app.copy_example(&source, tx);
        });
        let copy = copy.label(format!("{name} Example {}", code.index + 1));
        let copy = look.raise(row().child(copy), CONTROL).pin(None, Some(8.0), Some(8.0), None);
        // It stays for as long as it says that it is done.
        let copy = if is_copied { copy } else { copy.group_opacity(0.0, 1.0) };
        el().key(format!("example {}", code.index))
            .w_full()
            .hover_group_pointer()
            .child(card)
            .child(copy)
    };
    it.code_frame(frame).code_frame_key(key).highlight(colors)
}

/// The colours of code on a page. Rune knows many languages, and Ghost isn't one of them.
pub fn colors(language: Option<&str>, code: &str) -> Vec<Highlight> {
    if language != Some("ghost") {
        return Highlighter::builtin().highlight(language, code).to_vec();
    }
    files::parts(code, ".gs").into_iter().map(|(range, kind)| (range, Paint::Kind(kind))).collect()
}

/// The letters of a heading, from 1 to 6.
pub fn heading(size: u8) -> TextStyle {
    let of = |size, weight, tall, close: f32| TextStyle {
        tracking: close * size,
        ..TextStyle::new(size, weight).lh(tall)
    };
    match size {
        1 => of(32.0, 700.0, 38.0, -0.022),
        2 => of(22.0, 650.0, 30.0, -0.017),
        3 => of(18.0, 600.0, 28.0, -0.012),
        _ => of(15.0, 600.0, 26.0, -0.005),
    }
}

/// What is free over a heading and under it.
pub fn heading_room(size: u8) -> [f32; 2] {
    match size {
        1 => [0.0, 26.0],
        2 => [46.0, 18.0],
        3 => [34.0, 10.0],
        _ => [26.0, 6.0],
    }
}

/// The sizes and the space of Tailwind's typography, a little smaller, in the app's colours.
pub fn style(look: &Look) -> MarkdownStyle {
    let style = MarkdownStyle::from_kit(&look.kit)
        .text(look.prose)
        .muted(look.muted)
        .body_font(TEXT)
        .heading_color(look.ink);
    let headed = |it: MarkdownStyle, size: u8| {
        let [over, under] = heading_room(size);
        it.heading_font(size, heading(size)).heading_margin(size, over, under)
    };
    (1..=4)
        .fold(style, headed)
        .paragraph_margin(18.0, 18.0)
        .strong_weight(600.0)
        .strong_color(look.ink)
        .link(look.blue.ink)
        .link_underline(look.blue.ink.alpha(0.35))
        .link_hover(look.ink)
        .list(26.0, 8.0)
        .list_margin(18.0, 18.0)
        .quote(look.line, 3.0, 18.0, look.soft)
        .quote_margin(26.0, 26.0)
        .rule(look.line)
        .rule_margin(44.0, 44.0)
        .inline_code_font(0.875, 500.0)
        .inline_code_bg(look.select)
        .inline_code_text(look.ink)
        .code_block(look.block, look.line)
        .code_block_font(SOURCE)
        .code_block_padding(18.0, 14.0)
        .code_block_radius(BLOCK)
        .code_margin(24.0, 24.0)
        .image_margin(26.0, 26.0)
        .syntax_theme(look.syntax)
        // Only lines between the rows, as a table is in a book.
        .table(look.line, rune::Color::TRANSPARENT)
        .table_outline(None)
        .table_header_rule(look.edge)
        .table_header_weight(600.0)
        .table_header_text(look.ink)
        .table_font(TextStyle::new(13.5, 400.0).lh(22.0))
        .table_cell_padding(CELL, 10.0)
        // Those make hyphens as wide as figures.
        .table_tabular_figures(false)
        .table_flush_left(true)
        .table_full_width(true)
        .table_margin(26.0, 26.0)
}
