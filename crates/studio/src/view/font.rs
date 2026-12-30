//! The page of a font of pixels: a character to draw, all of them below it, and the numbers of the
//! font beside that.

use std::borrow::Cow;
use std::rc::Rc;

use lumen::pixel_font::{MOST_APART, MOST_TALL, MOST_WIDE, PixelFont};
use rune::{
    Cursor, Cx, Drag, El, GrowthSpec, ImageFilter, LineCap, Phase, PointerButton, PointerEvent,
    ScrollSpec, Shape, TextStyle, Tx, col, el, icon, row, text,
};
use rune_kit::{Menu, MenuItem, Placement, ScrollBar, TextInput};
use studio_core::sprite::Area;

use super::field::field;
use super::marks::{Seen, grid, over};
use super::specimen::{Row, WORDS, bytes, code_of, drawn, rows_of, title};
use super::sprite::{FIELD, Number, bar, divider, drop_down, number, one_of};
use crate::app::App;
use crate::commands::Command;
use crate::font_act::FontAct;
use crate::icons;
use crate::pages::on_page;
use crate::parts::{Off, line, told};
use crate::pixel_fonts::{FontEditor, pixels_of};
use crate::saving::Work;
use crate::specimen::{BLOCKS, SAMPLE};
use crate::theme::*;
use crate::view::keys::{Turn, turns};

/// How wide the part beside the page is, and the names in it.
const SIDE: f32 = 236.0;
const PAD: f32 = 12.0;
const NAME: f32 = 104.0;
const ROOM: f32 = SIDE - 1.0 - 2.0 * PAD - NAME;
/// How large the place of a character is in the list, and how tall all of that is.
const CELL: f32 = 40.0;
const LIST: f32 = 254.0;
/// What is around the character that is drawn, and how large one of its pixels can be.
const AROUND: [f32; 2] = [48.0, 34.0];
const ZOOMS: [f32; 2] = [2.0, 40.0];
/// How large the grip is that a character is made wider by.
const GRIP: f32 = 20.0;

/// The parts of Unicode that can be listed.
const OFFERED: [&str; 16] = [
    "Basic Latin",
    "Latin-1 Supplement",
    "Latin Extended",
    "Greek",
    "Cyrillic",
    "Punctuation",
    "Currency Symbols",
    "Arrows",
    "Mathematical Operators",
    "Box Drawing",
    "Block Elements",
    "Geometric Shapes",
    "Miscellaneous Symbols",
    "Hiragana",
    "Katakana",
    "Private Use",
];

pub fn page(
    app: &App,
    editor: &FontEditor,
    path: &str,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let size = |key| cx.layout_size_in(&app.tabs.scope(), key);
    let [wide, tall] = size("font").unwrap_or([900.0, 600.0]);
    let room = size("font-canvas").unwrap_or([wide - SIDE, 300.0]);
    let middle = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .child(sample(app, editor, [wide - SIDE - 32.0, (tall * 0.2).min(150.0)], look))
        .child(canvas(app, editor, room, look))
        .child(characters(app, editor, [wide - SIDE - 24.0, (tall * 0.33).min(LIST)], look, layer));
    let body =
        row().w_full().grow(1.0).min_h(0.0).child(middle).child(side(app, editor, path, look));
    col()
        .key("font")
        .w_full()
        .h_full()
        .children(editor.upkeep().bar.as_ref().map(|it| bar(it, look)))
        .child(tools(app, editor, look))
        .child(body)
        .child(status(app, editor, look))
}

/// The band over everything: what is drawn with, and the text that the font is tried with.
fn tools(app: &App, editor: &FontEditor, look: &Look) -> El {
    let button = |key: &'static str, act: FontAct| {
        let is_on = act.tool() == Some(editor.tool);
        one_of(look, key, act.icon(), act.title(), is_on, move |app, tx| act.run(app, tx))
            .help_keys(act.keys())
            .off(!act.can(app))
    };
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
    row()
        .key("font-tools")
        .role("toolbar")
        .label("Font")
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .gap(3.0)
        .items_center()
        .child(button("font-pencil", FontAct::Pencil))
        .child(button("font-line", FontAct::Line))
        .child(button("font-rectangle", FontAct::Rectangle))
        .child(button("font-move", FontAct::Move))
        .child(divider(look))
        .child(button("font-flip", FontAct::FlipAcross))
        .child(button("font-flip-down", FontAct::FlipDown))
        .child(button("font-fit", FontAct::Fit))
        .child(button("font-clear", FontAct::Clear))
        .child(divider(look))
        .child(row().grow(1.0).w(0.0).child(el().w_full().child(words)))
}

/// The text that the font is tried with, as a game draws it.
fn sample(app: &App, editor: &FontEditor, [room, tall]: [f32; 2], look: &Look) -> El {
    let typed = &app.specimen.typed.text;
    let words = if typed.is_empty() { editor.sample() } else { typed.clone() };
    let written = match words.is_empty() {
        true => Some(line("The characters you draw appear here.", SMALL, look.muted)),
        false => editor.preview().map(|it| drawn(&it, &words, editor.size(), room, look.ink)),
    };
    row()
        .key("font-sample")
        .w_full()
        .min_h(72.0)
        .max_h(tall.max(72.0))
        .px(16.0)
        .py(14.0)
        .items_start()
        .clip_rounded(0.0)
        .children(written)
}

/// Where the pixels are of the character that is drawn, and how large each of them is.
fn seen_in(editor: &FontEditor, [wide, tall]: [f32; 2]) -> Seen {
    let (columns, rows) = (editor.seen() as f32, editor.font().height() as f32);
    let fit = ((wide - AROUND[0] * 2.0) / columns).min((tall - AROUND[1] * 2.0) / rows);
    let zoom = fit.floor().clamp(ZOOMS[0], ZOOMS[1]);
    let [left, top] = [(wide - columns * zoom) / 2.0, (tall - rows * zoom) / 2.0];
    Seen { left: left.round(), top: top.round(), zoom: [zoom, zoom], room: [wide, tall] }
}

fn pixel_at(seen: Seen, [x, y]: [f32; 2]) -> [i32; 2] {
    let zoom = seen.zoom[0];
    [((x - seen.left) / zoom).floor() as i32, ((y - seen.top) / zoom).floor() as i32]
}

/// The character that is chosen, to draw on.
fn canvas(app: &App, editor: &FontEditor, room: [f32; 2], look: &Look) -> El {
    let (seen, font, glyph) = (seen_in(editor, room), editor.font(), editor.shown());
    let zoom = seen.zoom[0];
    let (wide, tall) = (glyph.width as f32 * zoom, font.height() as f32 * zoom);
    let Seen { left, top, .. } = seen;
    let paper = el().absolute(left, top).size(wide, tall).fill(look.page);
    let picture = el()
        .key("font-picture")
        .absolute(left, top)
        .size(wide, tall)
        .pixels(&pixels_of(&glyph, bytes(look.ink)))
        .image_filter(ImageFilter::Nearest);
    let whole = Area::new(0, 0, editor.seen() as i32, font.height() as i32);
    let base = top + font.ascent as f32 * zoom;
    let mut marks = Shape::new();
    let ends = [[left, base], [left + editor.seen() as f32 * zoom, base]];
    marks = marks.segment(ends[0], ends[1], 1.5, LineCap::Butt, look.blue.ink.alpha(0.8));
    let edge = left + wide;
    marks = marks.segment([edge, top - 6.0], [edge, top + tall], 1.5, LineCap::Butt, look.muted);
    let whole_columns = 0..editor.seen() as i32;
    let hover = editor.hover.filter(|[x, y]| {
        whole_columns.contains(x) && (0..font.height() as i32).contains(y) && editor.held.is_none()
    });
    let hover = hover.map(|it| {
        let [x, y] = seen.pixel(it);
        el().absolute(x, y).size(zoom, zoom).border(1.5, look.blue.ink).a11y_hidden()
    });
    let is_drawn = !glyph.is_blank() || editor.chosen.is_whitespace();
    let model = (!is_drawn).then(|| {
        // As large as the font is, on the same line.
        let size = font.ascent as f32 * zoom / 0.85;
        let style = TextStyle::new(size, 400.0).lh((size * 1.21).round());
        el().absolute(left + zoom * 0.5, base - size * 0.969)
            .child(text(editor.chosen.to_string()).font(style).color(look.muted))
            .group_opacity(0.35, 0.35)
            .a11y_hidden()
    });
    let grip = el()
        .key("font-width")
        .role("slider")
        .label("Width")
        .help("Drag to change the width")
        .absolute(edge - GRIP / 2.0, top - GRIP - 4.0)
        .size(GRIP, GRIP)
        .center()
        .cursor(Cursor::ResizeEw)
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            app.change_font(|it| {
                if drag.phase == Phase::Down {
                    it.held = Some(it.shown().width);
                }
                if let Some(width) = it.held {
                    let new = width as i32 + (drag.dx / zoom).round() as i32;
                    it.widen(new.clamp(0, MOST_WIDE as i32) as u32);
                }
                if drag.phase == Phase::Up {
                    it.let_go();
                }
            });
        })
        .child(el().size(10.0, 10.0).radius(3.0).fill(look.muted));
    let grip = turns(grip, |app, turn| {
        app.change_font(|it| {
            let now = it.shown().width as i32;
            let new = match turn {
                Turn::By(steps) | Turn::Other(steps) => now + steps as i32,
                Turn::Start => 0,
                Turn::End => MOST_WIDE as i32,
                Turn::Reset => return,
            };
            it.widen(new.clamp(0, MOST_WIDE as i32) as u32);
        });
    });
    el().key("font-canvas")
        .role("image")
        .label("Canvas")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(look.block)
        .clip_rounded(0.0)
        .cursor(Cursor::Crosshair)
        .pointer_buttons([PointerButton::Secondary])
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            let is_other = tx.button() == PointerButton::Secondary;
            let at = pixel_at(seen, [drag.x, drag.y]);
            app.change_font(|it| {
                it.hover = Some(at);
                match drag.phase {
                    Phase::Down => it.press(at, is_other),
                    Phase::Up => it.let_go(),
                    _ => it.pull(at),
                }
            });
        })
        .on_pointer_move_local(on_page(app, move |app: &mut App, it: PointerEvent, _: &mut Tx| {
            app.change_font(|editor| editor.hover = Some(pixel_at(seen, [it.x, it.y])));
        }))
        .on_hover_change(on_page(app, |app: &mut App, is_over: bool, _: &mut Tx| {
            if !is_over {
                app.change_font(|it| it.hover = None);
            }
        }))
        .child(paper)
        .children(model)
        .child(picture)
        .child(over(grid(seen, whole, zoom >= 14.0)))
        .child(over(marks))
        .children(hover)
        .child(grip)
}

/// Every character that is listed, whether the font has it or not.
fn characters(
    app: &App,
    editor: &FontEditor,
    [room, tall]: [f32; 2],
    look: &Look,
    layer: &mut Vec<El>,
) -> El {
    let columns = ((room / CELL) as usize).max(1);
    editor.columns.set(columns);
    let mut at = 0;
    let parts = editor.listed();
    let ranges = parts.iter().map(|(name, those)| {
        let from = at;
        at += those.len();
        (*name, from..at)
    });
    let ranges: Vec<_> = ranges.collect();
    let rows = Rc::new(rows_of(&ranges, columns));
    let all: Rc<Vec<char>> = Rc::new(parts.iter().flat_map(|it| it.1.iter().copied()).collect());
    drop(parts);
    let (rule, keys, own) = (look.line, Rc::clone(&rows), Look::of(look.is_dark));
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
                let Some(editor) = app.pixel_font() else { return el() };
                match rows[at] {
                    Row::Title(at) => ranges.get(at).map_or(el(), |(name, range)| {
                        let those = all.get(range.clone()).unwrap_or_default();
                        let has = |it: &&char| editor.font().glyphs.contains_key(it);
                        let count =
                            format!("{} of {}", those.iter().filter(has).count(), range.len());
                        title(name, count, &own)
                    }),
                    Row::Cells(from, to) => {
                        let those = all.get(from..to).unwrap_or_default();
                        row().children(those.iter().map(|it| cell(editor, *it, &own)))
                    }
                }
            },
        );
    let head = row()
        .w_full()
        .h(38.0)
        .pl(PAD)
        .pr(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(line("Characters", HEADING, look.soft)))
        .child(offered(app, editor, look, layer));
    let inside = col().key("font-scroll").w_full().grow(1.0).min_h(0.0).px(PAD);
    col().w_full().h(tall).border_sides([1.0, 0.0, 0.0, 0.0], rule).child(head).child(
        inside.scroll(ScrollSpec::default()).child(list.pb(8.0)).scroll_bar_styled(look.bar()),
    )
}

/// The list of the parts of Unicode that can be shown.
fn offered(app: &App, editor: &FontEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = drop_down(look, "Show", "Show Characters").key("font-blocks-button").w(98.0);
    let menu = Menu::new("font-blocks")
        .label("Show Characters")
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .min_width(200.0)
        .open(app.font_art.is_menu_open)
        .on_toggle(|app: &mut App| app.font_art.is_menu_open = !app.font_art.is_menu_open)
        .on_close(|app: &mut App| app.font_art.is_menu_open = false);
    let at = |name: &str| BLOCKS.iter().position(|it| it.0 == name);
    let menu =
        OFFERED.iter().filter_map(|it| Some((*it, at(it)?))).fold(menu, |menu, (name, at)| {
            let is_it = editor.blocks.contains(&at);
            menu.item(MenuItem::new(name).checked(is_it).on_select(move |app: &mut App| {
                app.font_art.is_menu_open = false;
                app.change_font(|it| {
                    if !it.blocks.remove(&at) {
                        it.blocks.insert(at);
                    }
                });
            }))
        });
    menu.build(&look.kit, layer)
}

/// A character of the list. One that the font doesn't have is only a letter of the app.
fn cell(editor: &FontEditor, it: char, look: &Look) -> El {
    let is_it = editor.chosen == it;
    let color = bytes(if is_it { look.ink } else { look.soft });
    let inside = match editor.picture(it, color) {
        Some((pixels, size)) => {
            let [wide, tall] = size.map(|it| it as f32);
            let fit = ((CELL - 8.0) / wide.max(tall)).min(2.0);
            let zoom = if fit >= 1.0 { fit.floor() } else { fit };
            let [wide, tall] = [wide * zoom, tall * zoom];
            let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
            el().absolute(((CELL - wide) / 2.0).round(), ((CELL - tall) / 2.0).round())
                .size(wide, tall)
                .pixels(&pixels)
                .image_filter(filter)
        }
        None => text(it.to_string()).font(BODY).color(look.muted),
    };
    let cell = row()
        .key(format!("character {:x}", it as u32))
        .role("option")
        .label(code_of(it))
        .size(CELL, CELL)
        .center()
        .clip_rounded(CONTROL)
        .a11y_selected(is_it)
        .child(inside)
        .on_press(move |app: &mut App| app.change_font(|editor| editor.choose(it)));
    if is_it { look.raise(cell, CONTROL) } else { cell.hover(look.hover) }
}

/// A name with what it is beside it.
fn named(look: &Look, name: &str, inside: El) -> El {
    row()
        .w_full()
        .h(29.0)
        .items_center()
        .child(row().w(NAME).child(line(name, SMALL, look.soft)))
        .child(row().w(ROOM).child(inside))
}

fn section(look: &Look, name: &'static str, is_first: bool) -> El {
    section_with(look, name, is_first, None)
}

/// The same, with a button at the end of its heading.
fn section_with(look: &Look, name: &'static str, is_first: bool, button: Option<El>) -> El {
    let it = col().key(name).w_full().px(PAD).pt(8.0).pb(8.0);
    let it = if is_first { it } else { it.border_sides([1.0, 0.0, 0.0, 0.0], look.line) };
    let heading = text(name).font(HEADING).color(look.soft);
    it.child(
        row()
            .w_full()
            .h(24.0)
            .items_center()
            .child(row().grow(1.0).child(heading))
            .children(button),
    )
}

/// The numbers of the character and of the font.
fn side(app: &App, editor: &FontEditor, path: &str, look: &Look) -> El {
    let font = editor.font();
    let it = editor.chosen;
    let measure = |key, name, value: i32, range, set: fn(&mut FontEditor, i32)| {
        let number = number(
            app,
            look,
            Number { key, name, value, range, wide: ROOM, unit: "px" },
            move |app: &mut App, value| app.change_font(|it| set(it, value)),
        );
        named(look, name, number)
    };
    let shown = if it.is_whitespace() { "Space".to_owned() } else { it.to_string() };
    let shown = if editor.glyph().is_some() { shown } else { format!("{shown} (not drawn)") };
    let character = section(look, "Character", true)
        .child(named(look, &code_of(it), line(&shown, BODY, look.ink)))
        .child(measure(
            "glyph-width",
            "Width",
            editor.shown().width as i32,
            [0, MOST_WIDE as i32],
            |it, value| it.widen(value as u32),
        ));
    let pairs = font.kerning.iter().filter(|((first, _), _)| *first == it);
    let add = field(app, look, "add-kerning", "Next character", "", |app, words| {
        let Some(next) = words.chars().next() else { return };
        app.change_font(|it| {
            let pair = (it.chosen, next);
            it.edit("Add Kerning", |font| _ = font.kerning.entry(pair).or_insert(-1));
        });
    });
    // As wide as the buttons of the pairs, so that all of them are under each other.
    let delete = Command::Font(FontAct::DeleteKerning);
    let delete = look.command_button("delete-kerning", delete, app).h(24.0);
    let kerning = section_with(look, "Kerning", false, Some(delete))
        .children(pairs.map(|((first, next), by)| pair(look, [*first, *next], *by)))
        .child(named(look, "Add pair", add));
    let words = |key, name, value: &str, set: fn(&mut PixelFont, String)| {
        let field = field(app, look, key, name, value, move |app, words| {
            app.change_font(|it| it.edit(name, |font| set(font, words.to_owned())));
        });
        named(look, name, field)
    };
    let tall = MOST_TALL as i32;
    let whole = section(look, "Font", false)
        .child(words("font-name", "Name", &font.name, |font, it| font.name = it))
        .child(words("font-author", "Author", &font.author, |font, it| font.author = it))
        .child(measure("ascent", "Ascent", font.ascent as i32, [1, tall], |it, value| {
            it.document.pull("Ascent", |font| font.resize(value as u32, font.descent));
        }))
        .child(measure("descent", "Descent", font.descent as i32, [0, tall - 1], |it, value| {
            it.document.pull("Descent", |font| font.resize(font.ascent, value as u32));
        }))
        .child(measure(
            "letter-spacing",
            "Letter spacing",
            font.letter_spacing,
            [-MOST_APART, MOST_APART],
            |it, value| _ = it.document.pull("Letter Spacing", |font| font.letter_spacing = value),
        ))
        .child(measure(
            "line-spacing",
            "Line spacing",
            font.line_spacing as i32,
            [0, MOST_APART],
            |it, value| {
                it.document.pull("Line Spacing", |font| font.line_spacing = value as u32);
            },
        ));
    let button = |key: &'static str, image, name: &str| {
        let button = row()
            .key(key)
            .role("button")
            .label(name.to_owned())
            .w_full()
            .h(28.0)
            .gap(7.0)
            .center()
            .focusable(true)
            .child(icon(image, 13.0).color(look.muted).a11y_hidden())
            .child(line(name, BUTTON, look.ink));
        look.raise(button, CONTROL)
    };
    let code = FontEditor::code(path);
    let is_copied = app.example.1.is_copied() && app.example.0 == code;
    let copy = match is_copied {
        true => button("copy-font", &icons::CHECK, "Copied"),
        false => button("copy-font", &icons::COPY, "Copy as Code"),
    };
    let export = button("export-font", FontAct::Export.icon(), FontAct::Export.title());
    let ends = col()
        .w_full()
        .px(PAD)
        .py(PAD)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(copy.help(code.clone()).on_press(move |app: &mut App, tx: &mut Tx| {
            app.copy_example(&code, tx);
        }))
        .child(export.on_press(|app: &mut App, tx: &mut Tx| FontAct::Export.run(app, tx)));
    col()
        .key("font-side")
        .w(SIDE)
        .h_full()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 0.0, 1.0], look.line)
        .scroll(ScrollSpec::default())
        .child(col().w_full().child(character).child(kerning).child(whole).child(ends))
        .scroll_bar_styled(look.bar())
}

/// How much further apart two characters are than others.
fn pair(look: &Look, [first, next]: [char; 2], by: i32) -> El {
    let button = |key: &'static str, image, name, change: fn(Option<i32>) -> Option<i32>| {
        let button = look.icon_button(key, image, name, move |app: &mut App, _: &mut Tx| {
            app.change_font(|it| {
                it.edit("Kerning", |font| {
                    match change(font.kerning.get(&(first, next)).copied()) {
                        Some(by) => {
                            let by = by.clamp(-MOST_APART, MOST_APART);
                            _ = font.kerning.insert((first, next), by);
                        }
                        None => _ = font.kerning.remove(&(first, next)),
                    }
                });
            });
        });
        button.key(format!("{key} {:x}", next as u32))
    };
    row()
        .w_full()
        .h(29.0)
        .items_center()
        .child(row().w(NAME - 24.0).child(line(&format!("{first}{next}"), BODY, look.ink)))
        .child(button("closer", &icons::MINUS, "Move Closer", |it| it.map(|it| it - 1)))
        .child(
            row().grow(1.0).center().child(text(format!("{by} px")).font(SMALL).color(look.soft)),
        )
        .child(button("further", &icons::PLUS, "Move Apart", |it| it.map(|it| it + 1)))
        .child(button("remove-pair", &icons::CLOSE, "Delete Pair", |_| None))
}

/// The line at the very bottom.
fn status(app: &App, editor: &FontEditor, look: &Look) -> El {
    let left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    let left = if let Some(why) = &app.art.note {
        left.child(line(&told(why), SMALL, look.red.ink).key("note").role("alert"))
    } else if let Some(said) = &app.art.said {
        left.child(line(said, SMALL, look.soft).key("said").role("status"))
    } else {
        let words = "Type a character to go to it. Shift and the arrow keys move its pixels.";
        left.child(line(words, SMALL, look.muted))
    };
    let count = editor.font().glyphs.len();
    let what = if count == 1 { "character" } else { "characters" };
    let place = editor.hover.map(|[x, y]| {
        let up = editor.font().ascent as i32 - 1 - y;
        text(format!("{x}, {up}")).font(SMALL).color(look.muted)
    });
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .children(place)
        .child(text(format!("{count} {what}")).font(SMALL).color(look.muted))
}
