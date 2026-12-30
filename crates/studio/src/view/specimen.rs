//! The page of a font: a text to try it with, its sizes, and every character that it has.

use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;

use rune::{Color, Cx, El, GrowthSpec, ImageFilter, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{ScrollBar, TextInput};

use super::sprite::divider;
use crate::app::App;
use crate::icons;
use crate::parts::{Off, line};
use crate::specimen::{Drawn, FontView, How, SAMPLE, SIZES};
use crate::theme::*;

/// The field with the text.
pub const WORDS: &str = "font-words";
/// How large the place of a character is in the list, and what is around the page.
const CELL: f32 = 44.0;
const PAD: f32 = 24.0;
/// How wide the part beside the page is, and how large the character is in it.
const SIDE: f32 = 220.0;
const LARGE: f32 = 172.0;
/// The narrowest page with that part.
const NARROW: f32 = 620.0;
/// How tall a part's title is.
const NAME: f32 = 40.0;

pub fn page(app: &App, font: &FontView, path: &str, look: &Look, cx: &Cx<App>) -> El {
    let [wide, _] = cx.layout_size_in(&app.tabs.scope(), "font").unwrap_or([900.0, 600.0]);
    let has_side = wide >= NARROW;
    let room = if has_side { wide - SIDE } else { wide };
    let inside = col()
        .w_full()
        .child(sample(app, font, room - PAD * 2.0, look))
        .child(sizes(app, font, room - PAD * 2.0, look))
        .child(characters(font, room - PAD * 2.0, look));
    let inside = col()
        .key("font-scroll")
        .grow(1.0)
        .w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .child(inside)
        .scroll_bar_styled(look.bar());
    let side = has_side.then(|| side(app, font, path, look));
    col()
        .key("font")
        .w_full()
        .h_full()
        .child(tools(app, font, look))
        .child(row().w_full().grow(1.0).min_h(0.0).child(inside).children(side))
}

/// A color as the bytes of a picture.
pub fn bytes(it: Color) -> [u8; 4] {
    let encode = |it: f32| {
        let it = if it <= 0.003_130_8 { it * 12.92 } else { 1.055 * it.powf(1.0 / 2.4) - 0.055 };
        (it.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [encode(it.r), encode(it.g), encode(it.b), (it.a * 255.0).round() as u8]
}

/// A text as the game draws it, pixel for pixel.
pub fn drawn(font: &FontView, words: &str, size: u32, limit: f32, color: Color) -> El {
    let how = How { size, limit: limit.max(0.0) as u32, color: bytes(color) };
    match font.draw(words, how) {
        Some(it) => el()
            .size(it.size[0], it.size[1])
            .role("image")
            .label(words.to_owned())
            .pixels(&it.pixels)
            .image_filter(ImageFilter::Nearest),
        None => el(),
    }
}

/// The band over everything: the text, how large it is, and whether its edges are soft.
fn tools(app: &App, font: &FontView, look: &Look) -> El {
    let words = TextInput::new(&app.specimen.typed)
        .label("Preview text")
        .placeholder(SAMPLE)
        .text_style(SMALL)
        .height(26.0)
        .width(None)
        .on_edit(|app: &mut App| &mut app.specimen.typed)
        .on_key_preview(|_: &mut App, key: &rune::KeyEvent, tx: &mut Tx| {
            let is_done = matches!(key.key, rune::Key::Enter | rune::Key::Escape);
            if is_done {
                tx.blur();
            }
            is_done
        })
        .build(&look.kit)
        .key(WORDS);
    let step = |key, image, name: &str, is_up: bool| {
        let end = SIZES[usize::from(is_up)];
        look.icon_button(key, image, name, move |app: &mut App, _: &mut Tx| {
            if let Some(font) = app.font_mut() {
                font.step(is_up);
            }
        })
        .off(font.size == end)
    };
    let smooth = look.switch(font.is_smooth, "Smooth", |app| {
        if let Some(font) = app.font_mut() {
            font.is_smooth = !font.is_smooth;
        }
    });
    row()
        .key("font-tools")
        .role("toolbar")
        .label("Font")
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(el().w_full().child(words)))
        .child(divider(look))
        .child(step("font-smaller", &icons::MINUS, "Decrease Size", false).help_keys(["-"]))
        .child(
            row()
                .key("font-size")
                .w(48.0)
                .center()
                .child(text(format!("{} px", font.size)).font(SMALL).color(look.ink)),
        )
        .child(step("font-larger", &icons::PLUS, "Increase Size", true).help_keys(["+"]))
        .child(divider(look))
        .child(text("Smooth").font(SMALL).color(look.soft).ml(4.0))
        .child(smooth.key("font-smooth").mr(4.0))
}

/// The text at the size that was chosen.
fn sample(app: &App, font: &FontView, room: f32, look: &Look) -> El {
    col().key("font-sample").w_full().px(PAD).py(28.0).min_h(130.0).justify_center().child(drawn(
        font,
        app.specimen.words(),
        font.size,
        room,
        look.ink,
    ))
}

pub fn title(name: &str, more: String, look: &Look) -> El {
    row()
        .w_full()
        .h(NAME)
        .gap(8.0)
        .pt(10.0)
        .items_center()
        .child(text(name).font(HEADING).color(look.soft))
        .child(text(more).font(SMALL).color(look.muted))
}

/// The same text at every size that is listed, on one line each.
fn sizes(app: &App, font: &FontView, room: f32, look: &Look) -> El {
    let words = app.specimen.words().lines().next().unwrap_or_default().to_owned();
    let line = |size: u32| {
        let is_it = size == font.size;
        row()
            .key(format!("font size {size}"))
            .role("button")
            .label(format!("{size} px"))
            .a11y_selected(is_it)
            .w_full()
            .py(5.0)
            .px(8.0)
            .gap(12.0)
            .items_center()
            .radius(CONTROL)
            .focusable(true)
            .hover(look.hover)
            .fill(if is_it { look.select } else { Color::default() })
            .child(row().w(34.0).child(text(size.to_string()).font(SMALL).color(if is_it {
                look.ink
            } else {
                look.muted
            })))
            .child(
                el().grow(1.0)
                    .w(0.0)
                    .clip_rounded(0.0)
                    .child(drawn(font, &words, size, 0.0, look.ink)),
            )
            .on_press(move |app: &mut App| {
                if let Some(font) = app.font_mut() {
                    font.size = size;
                }
            })
    };
    let more = if font.pixel.is_some() { "Sharp at these sizes" } else { "" };
    let rows = col().ml(-8.0).w(room + 16.0).children(font.sizes().into_iter().map(line));
    col()
        .key("font-sizes")
        .w_full()
        .px(PAD)
        .pb(10.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(title("Sizes", more.to_owned(), look))
        .child(rows)
}

/// A row of the list.
#[derive(Clone, Copy)]
pub enum Row {
    Title(usize),
    Cells(usize, usize),
}

/// The rows of a list whose parts begin and end so.
pub fn rows_of(parts: &[(&str, Range<usize>)], columns: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for (at, (_, range)) in parts.iter().enumerate() {
        rows.push(Row::Title(at));
        let starts = range.clone().step_by(columns);
        rows.extend(starts.map(|it| Row::Cells(it, range.end.min(it + columns))));
    }
    rows
}

/// Every character that the font has, in parts.
fn characters(font: &FontView, room: f32, look: &Look) -> El {
    let columns = ((room / CELL) as usize).max(1);
    font.columns.set(columns);
    let rows = rows_of(&font.parts, columns);
    let rule = look.line;
    let (rows, look) = (Rc::new(rows), Look::of(look.is_dark));
    let keys = Rc::clone(&rows);
    let list = col()
        .key("font-characters")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("listbox")
        .label("Characters")
        // The arrows go through them wherever the keys are.
        .focusable(true)
        .w_full()
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            rows.len(),
            CELL,
            move |_: &App, at| match keys[at] {
                Row::Title(at) => Cow::Owned(format!("characters {at}")),
                Row::Cells(at, _) => Cow::Owned(format!("characters from {at}")),
            },
            move |app: &App, at| {
                let Some(font) = app.font() else { return el() };
                match rows[at] {
                    Row::Title(at) => font
                        .parts
                        .get(at)
                        .map_or(el(), |(name, range)| title(name, range.len().to_string(), &look)),
                    Row::Cells(from, to) => {
                        let all = font.characters.get(from..to).unwrap_or_default();
                        row().children(all.iter().map(|it| cell(font, *it, &look)))
                    }
                }
            },
        );
    col().w_full().px(PAD).pb(PAD).border_sides([1.0, 0.0, 0.0, 0.0], rule).child(list)
}

/// A character of the list, which is chosen by a press.
fn cell(font: &FontView, it: char, look: &Look) -> El {
    let is_it = font.chosen == Some(it);
    let color = if is_it { look.ink } else { look.soft };
    let how = How { size: font.small(), limit: 0, color: bytes(color) };
    let picture = font.draw(&it.to_string(), how).map(|it| within(&it, 1.0, [CELL, CELL]));
    let cell = el()
        .key(format!("character {:x}", it as u32))
        .role("option")
        .label(code_of(it))
        .size(CELL, CELL)
        .clip_rounded(CONTROL)
        .a11y_selected(is_it)
        .children(picture)
        .on_press(move |app: &mut App| {
            if let Some(font) = app.font_mut() {
                font.chosen = Some(it);
            }
        });
    if is_it { look.raise(cell, CONTROL) } else { cell.hover(look.hover) }
}

/// A character in the middle of its place. It begins at a whole pixel, or some of its lines
/// would be thinner than others.
fn within(it: &Drawn, zoom: f32, room: [f32; 2]) -> El {
    let [wide, tall] = it.size.map(|side| side * zoom);
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    el().absolute(((room[0] - wide) / 2.0).round(), ((room[1] - tall) / 2.0).round())
        .size(wide, tall)
        .pixels(&it.pixels)
        .image_filter(filter)
}

/// How the number of a character is written.
pub fn code_of(it: char) -> String {
    format!("U+{:04X}", it as u32)
}

/// The character that is chosen, with the lines it stands between.
fn side(app: &App, font: &FontView, path: &str, look: &Look) -> El {
    let part = col().key("font-side").w(SIDE).h_full().px(16.0).py(16.0).gap(12.0);
    let part = part.border_sides([0.0, 0.0, 0.0, 1.0], look.line).scroll(ScrollSpec::default());
    let Some(it) = font.chosen else { return part.scroll_bar_styled(look.bar()) };
    let size = font.size;
    let shape = font.shape(it, size);
    // As many times as large as fits, and no part of a pixel larger.
    let most = shape.height.max(shape.glyph.width).max(1) as f32;
    let fit = (LARGE - 20.0) / most;
    let zoom = if fit >= 1.0 { fit.floor() } else { fit };
    let how = How { size, limit: 0, color: bytes(look.ink) };
    let room = [SIDE - 32.0, LARGE];
    let picture = font.draw(&it.to_string(), how).map(|it| within(&it, zoom, room));
    let top = ((LARGE - shape.height as f32 * zoom) / 2.0).round();
    let rule = |y: f32, color| el().absolute(0.0, y.round()).size(SIDE - 32.0, 1.0).fill(color);
    let large = el()
        .key("font-large")
        .role("image")
        .label(code_of(it))
        .w_full()
        .h(LARGE)
        .clip_rounded(BLOCK)
        .fill(look.block)
        .child(rule(top, look.line))
        .child(rule(top + shape.height as f32 * zoom, look.line))
        .child(rule(top + shape.ascent as f32 * zoom, look.blue.ink.alpha(0.6)))
        .children(picture);
    let glyph = &shape.glyph;
    let facts = [
        ("Character", it.to_string()),
        ("Unicode", code_of(it)),
        ("Advance", format!("{} px", glyph.advance)),
        ("Bounds", format!("{} × {} px", glyph.width, glyph.height)),
    ];
    let mut table = col().w_full();
    for (at, (name, value)) in facts.into_iter().enumerate() {
        table = if at > 0 { table.child(look.rule()) } else { table };
        table = table.child(look.fact(name, value));
    }
    let button = |key: &'static str, name: &'static str, words: String| {
        let is_copied = app.example.1.is_copied() && app.example.0 == words;
        let (image, name) =
            if is_copied { (&icons::CHECK, "Copied") } else { (&icons::COPY, name) };
        let button = row()
            .key(key)
            .role("button")
            .label(name)
            .w_full()
            .h(28.0)
            .gap(7.0)
            .center()
            .focusable(true)
            .child(icon(image, 13.0).color(look.muted).a11y_hidden())
            .child(line(name, BUTTON, look.ink));
        look.raise(button, CONTROL).on_press(move |app: &mut App, tx: &mut Tx| {
            app.copy_example(&words, tx);
        })
    };
    part.child(large)
        .child(table)
        .child(button("copy-character", "Copy Character", it.to_string()))
        .child(button("copy-font", "Copy as Code", font.code(path)).help(font.code(path)))
        .children(font.pixel.is_some().then(|| convert(look)))
        .scroll_bar_styled(look.bar())
}

/// What makes a font that can be drawn on of one that is made of pixels.
fn convert(look: &Look) -> El {
    let button = row()
        .key("convert-font")
        .role("button")
        .label("Edit as Pixel Font")
        .help("Creates an editable copy beside this file")
        .w_full()
        .h(28.0)
        .gap(7.0)
        .center()
        .focusable(true)
        .child(icon(&icons::PENCIL, 13.0).color(look.muted).a11y_hidden())
        .child(line("Edit as Pixel Font", BUTTON, look.ink));
    look.raise(button, CONTROL).on_press(|app: &mut App| app.convert_font())
}
