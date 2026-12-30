//! The page of a text: its lines with their numbers, what is wrong with them, and a line with
//! where the caret is.
//!
//! The numbers stay when a long line is scrolled sideways, so they are beside what scrolls that
//! way. Whatever lies over the text, such as the lines down its blocks, is in it and scrolls with
//! it. Where it goes is known from the layout of the text, which is made with it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use rune::{
    Color, Cursor, Cx, El, ImageFilter, MultiCaretClick, ScrollPos, ScrollSpec, Shape, Span,
    TextDecoration, TextHighlight, Tx, col, el, icon, row, text,
};
use rune_kit::code_editor::gutter_width_for_lines;
use rune_kit::{
    CodeEditor, GutterEvent, GutterLineFill, IndentStyle, LineNumberGutter, Menu, MenuItem,
    ScrollBar,
};
use studio_core::code::{self, Indent, Problem, indent_of};

use super::{finding, fixing, minimap, report, sprite, suggesting};
use crate::app::App;
use crate::commands::Command;
use crate::finding::{Found, MOST_SHOWN};
use crate::icons;
use crate::menus;
use crate::pages::on_page;
use crate::parts::line;
use crate::tabs::Shown;
use crate::text::{Known, TextEditor};
use crate::text_act::{self, TextAct};
use crate::theme::*;

/// The key of the text itself, which has the keys while somebody writes.
pub const CODE_FIELD: &str = "code";
/// The key of what is to be seen, wherever that is in the text.
pub const SPOT: &str = "code-spot";
/// How far the text is from what is around it.
pub const PAD: [f32; 2] = [10.0, 8.0];
/// How wide the marks beside the bar are, and what is left free for both.
const MARKS: f32 = 5.0;
pub const BAR: f32 = 12.0;
/// The least room in which the whole text is beside it.
const LEAST_FOR_MAP: f32 = 520.0;
/// How many headings stay at the top.
const MOST_HEADINGS: usize = 5;
/// How far the colours at the end of a line are apart, and how many there are at most.
const SWATCH: f32 = 20.0;
const MOST_SWATCHES: usize = 16;
/// How tall what is pressed at the end of a line is, which is drawn smaller.
const PRESSED: f32 = 20.0;
/// How many bytes before and after what is seen are looked through for the word at the caret.
const NEAR: usize = 200_000;
/// How wide a report under a line is at most.
const REPORT: f32 = 680.0;

pub type Layout = rune_kit::CodeLayoutSnapshot;

pub fn page(
    app: &App,
    shown: &Shown,
    editor: &TextEditor,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let [left, top, wide, tall] = cx.layout_in(&app.tabs.scope(), "code-room").unwrap_or_default();
    let room = [wide, tall];
    let wraps = app.settings.code.wraps;
    let known = editor.known();
    // One more place for the arrows that fold, and the same width however far it is scrolled.
    let side = gutter_width_for_lines(known.starts.len(), look.code) + 14.0;
    let has_map = app.settings.code.has_map && room[0] >= LEAST_FOR_MAP;
    // What is left for the text, between the numbers and what is on the right.
    let room = [room[0] - if has_map { minimap::WIDE } else { 0.0 }, room[1]];
    let wide = (room[0] - side - 2.0 * PAD[0] - BAR).max(100.0);
    let wrap = (wraps && room[0] > 0.0).then_some(wide);
    // What is looked for is looked for in the text that has the keys.
    let is_finding = app.finding.is_open && app.tabs.is_here();
    let found = if is_finding { app.finding.look(editor) } else { Found::default() };

    let field = field(app, editor, &known, &found, wrap, look);
    // It is that of the text as it is now, as the field was just built.
    let Some(layout) = editor.layout.snapshot() else { return field };
    let letter = look.letter_of_code();
    let mut sheet = el().key("sheet").grow(1.0).shrink_by(0.0);
    if let Some(at) = shown.line.and_then(|it| known.starts.get(it)) {
        sheet = sheet.child(band(PAD[1] + layout.y_for_byte(*at), look));
    }
    sheet = sheet.child(field);
    // There is as much room under the last line as there is over it, so that it can be anywhere. It
    // is a part of what scrolls sideways, which cuts off all that is beyond it: what is suggested on
    // the last line goes over this.
    let below = (room[1] - 4.0 * look.code.line_height).max(0.0);
    let under = el().key("under").w_full().h(below).cursor(Cursor::Text).a11y_hidden().on_press(
        |app: &mut App, tx: &mut Tx| {
            if let Some(editor) = app.text_mut() {
                let end = editor.text().len();
                editor.set_carets(&[[end, end]]);
            }
            app.write_here(tx);
        },
    );
    sheet = sheet.child(under);
    if app.settings.code.has_guides {
        sheet = sheet.child(guides(editor, &known, &layout, [letter, room[1]], look));
    }
    sheet = sheet.children(chips(editor, &known, &layout, look));
    if app.settings.code.has_colors {
        sheet = sheet.children(swatches(app, editor, &known, &layout, look));
    }
    if app.settings.code.says_problems {
        sheet = sheet.children(said(app, editor, &known, &layout, wrap, look));
    }
    let spot = editor.spot.unwrap_or(editor.edit.focus).min(editor.text().len());
    let [x, y] = layout.position_for_byte(spot);
    let near = suggesting::Room {
        window: [app.width.get(), app.height.get()],
        from: [left + side, top],
        tall: room[1],
        line: look.code.line_height,
        across: if wraps { 0.0 } else { editor.across.offset() },
    };
    let helps = suggesting::all(app, editor, &known, &layout, &near, look);
    sheet = sheet.children(open_report(app, editor, &known, &layout, room[0] - side, look)).child(
        el().key(SPOT)
            .pin(Some(PAD[0] + x), Some(PAD[1] + y), None, None)
            .size(1.0, look.code.line_height)
            .inert()
            .a11y_hidden(),
    );
    sheet = sheet.children(helps);
    let across_key = format!("across {}", shown.key());
    let across = row().key(across_key.clone()).grow(1.0).w(0.0).items_start().child(sheet);
    let bar = editor.across.clone();
    let hears = move |place| bar.hear(place);
    let across = if wraps { across } else { across.scroll_x().on_scroll_offset(hears) };
    let gutter = gutter(shown, editor, &known, &layout, wrap, side, look);
    let lines = row()
        .key("lines")
        .w_full()
        .pr(if has_map { minimap::WIDE + BAR } else { 0.0 })
        .items_start()
        .child(gutter)
        .child(across);
    let goes_back = shown.goes_back();
    // Whoever types goes on where they are, whatever is opened beside that. What is only looked at
    // from the list of files leaves the keys there.
    let writes = app.tabs.is_here() && !app.explorer.choice.keeps_keys;
    let writes = writes.then(|| app.tabs.scope());
    let hears = shown.hears_scroll();
    let tall = look.code.line_height;
    let scroller = col()
        .key(shown.key())
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(on_page(
            app,
            move |app: &mut App, place: ScrollPos, tx: &mut Tx| {
                hears(place);
                let top = ((place.offset[1] - PAD[1]).max(0.0) / tall) as usize;
                let is_same = app.text().is_none_or(|it| it.top.replace(top) == top);
                if is_same {
                    tx.live_only();
                }
            },
        ))
        .on_mount_any(move |tx| {
            goes_back(tx);
            if let Some(page) = &writes {
                tx.focus_in(page.clone(), CODE_FIELD, false);
            }
        })
        .child(lines)
        .scroll_bar_styled(look.bar());
    let content = PAD[1] * 2.0 + layout.visual_row_count() as f32 * tall + below;
    let marks = marks(shown, editor, &known, &found, &layout, [room[1], content], look);
    let mut inside =
        el().key("code-room").w_full().grow(1.0).min_h(0.0).child(scroller).child(marks);
    if app.settings.code.has_headings && !wraps {
        let right = BAR + if has_map { minimap::WIDE } else { 0.0 };
        inside = inside.children(headings(editor, &known, &layout, [side, right], look));
    }
    if has_map {
        let it = minimap::minimap(shown, editor, &known, &found, &layout, room[1], look);
        inside = inside.child(it);
    }
    if !wraps {
        let right = BAR + if has_map { minimap::WIDE } else { 0.0 };
        inside = inside.child(editor.across.show(across_key, [side, right], look));
    }
    inside = inside.children(finding::line(app, known.starts.len(), look));
    col()
        .key("text")
        .w_full()
        .h_full()
        .children(editor.upkeep.bar.as_ref().map(|it| sprite::bar(it, look)))
        .children(is_finding.then(|| finding::bar(app, &found, look)))
        .child(inside)
        .child(status(app, editor, &known, look, layer))
}

/// The text itself.
fn field(
    app: &App,
    editor: &TextEditor,
    known: &Known,
    found: &Found,
    wrap: Option<f32>,
    look: &Look,
) -> El {
    let colors = Rc::clone(&known.colors);
    let mut key = DefaultHasher::new();
    look.theme.name.hash(&mut key);
    let theme = look.syntax;
    let wrong = known.problems.iter().map(|it| {
        let color = look.of_problem(it).ink;
        TextDecoration::underline(seen(it, editor.text())).wavy().color(color).thickness(1.0)
    });
    // A name looks like a link while it is one.
    let leading = app.leading();
    let link = leading.clone().map(|it| TextDecoration::underline(it).color(look.blue.ink));
    let it = CodeEditor::new(&editor.edit)
        .plain()
        .key(CODE_FIELD)
        .label("Editor")
        .style(look.code)
        .on_edit_opt(|app: &mut App| app.text_mut().map(|it| &mut it.edit))
        .on_key(|app: &mut App, key, tx| {
            app.fix_on_key(key, tx)
                || app.suggest_on_key(key, tx)
                || text_act::on_key(app, key, tx)
                || app.next_page_on_key(key, tx)
        })
        .field_menu(menus::of_field, menus::picked)
        .on_input_selection(|app: &mut App, _: &mut Tx| app.suggest_after_moving())
        .on_hover_offset(on_page(app, |app: &mut App, at, tx: &mut Tx| app.point_at(at, tx)))
        .on_input_press(|app: &mut App, press, _: &mut Tx| {
            let at = press.glyph_offset().filter(|_| press.mods().primary() && press.clicks() == 1);
            if let Some(at) = at {
                app.go_to_made(at);
            }
            at.is_some()
        })
        .on_change(|app: &mut App, _: &mut Tx| app.has_typed())
        .line_numbers(false)
        .internal_scroll(false)
        .width(None)
        .padding(PAD[0], PAD[1])
        .wrap(app.settings.code.wraps)
        .wrap_width(wrap)
        .auto_close_pairs(app.settings.code.closes_pairs)
        .auto_indent(true)
        // As in VS Code, which leaves the other one for going to where something is made.
        .multi_caret_click(MultiCaretClick::Alt)
        .indent(style_of(editor.indent))
        .highlight_active_line(true)
        .highlight_matching_brackets(false)
        .folds(&editor.fold_ranges())
        .text_highlights(lit(editor, known, found, look))
        .text_decorations(wrong.chain(link))
        .layout_handle(&editor.layout);
    // Rune goes through the whole text to know whether its colours are the same, which a long one
    // without any is spared.
    let it = if colors.is_empty() {
        it
    } else {
        let span = move |(range, kind): &(std::ops::Range<usize>, rune_kit::syntax::Syntax)| {
            Span::new(range.start, range.end).color(theme.color(*kind))
        };
        it.highlight_spans(move |_: &str| colors.iter().map(span).collect())
            .highlight_key(key.finish())
    };
    let it = it.build(&look.kit);
    if leading.is_some() { it.cursor(Cursor::Pointer) } else { it }
}

/// What is underlined of a problem. Some are at the end of a line, where nothing is.
fn seen(problem: &Problem, text: &str) -> std::ops::Range<usize> {
    let (from, to) = (problem.range.start, problem.range.end);
    if from < to {
        return from..to;
    }
    let before = text[..from].char_indices().next_back().map_or(from, |it| it.0);
    before..to
}

/// What is marked: everything that was found, and else what is the same as the word at the caret.
/// The brackets around a caret are marked too.
fn lit(editor: &TextEditor, known: &Known, found: &Found, look: &Look) -> Vec<TextHighlight> {
    let caret = editor.caret();
    let seen = first_seen(editor, look);
    let mut all = Vec::new();
    if !found.all.is_empty() {
        // Those around what is seen, if there are very many.
        let first = found.all.partition_point(|it| it.end < seen).saturating_sub(MOST_SHOWN / 2);
        for (at, range) in found.all.iter().enumerate().skip(first).take(MOST_SHOWN) {
            all.push(look.kit.find_highlight(range.clone(), found.at == Some(at)));
        }
    } else if editor.edit.focused {
        // A long text is only looked through around what is seen.
        let text = editor.text();
        let near = text.floor_char_boundary(seen.saturating_sub(NEAR))
            ..text.ceil_char_boundary((seen + NEAR).min(text.len()));
        let same = code::words_like(text, &known.parts, caret, near);
        let same = same.into_iter().take(MOST_SHOWN);
        all.extend(same.map(|it| TextHighlight::new(it, look.select).radius(3.0).vpad(0.0)));
    }
    if caret[0] == caret[1] {
        let is_at = |at: usize| at == caret[1] || at + 1 == caret[1];
        let pair = known.pairs.iter().rfind(|it| is_at(it.open) || is_at(it.close));
        for at in pair.iter().flat_map(|it| [it.open, it.close]) {
            let it = TextHighlight::new(at..at + 1, look.select).ring(look.edge, 1.0);
            all.push(it.radius(3.0).vpad(0.0));
        }
    }
    all
}

/// Where the first letter that is seen is, as the text was laid out last.
fn first_seen(editor: &TextEditor, look: &Look) -> usize {
    let row =
        editor.layout.visual_row_at_y((editor.top.get() as f32 + 0.5) * look.code.line_height);
    row.map_or(0, |it| it.byte_start.min(editor.text().len()))
}

/// The numbers of the lines, with the arrows that fold.
fn gutter(
    shown: &Shown,
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    wrap: Option<f32>,
    side: f32,
    look: &Look,
) -> El {
    let number = |at: usize, color: Color| GutterLineFill::line(at).number_color(color);
    let wrong = known
        .problems
        .iter()
        .map(|it| number(known.line_of(it.range.start), look.of_problem(it).ink));
    let failed = shown.line.map(|it| number(it, look.red.ink).bg(look.red.back));
    // Where a selection ends at the start of a line, that isn't one of those selected.
    let [from, to] = editor.caret();
    let active = known.line_of(to) - usize::from(from < to && known.starts.contains(&to));
    // It goes through all of what it is given, each time. How many lines there are is all that it
    // needs to know, if they are as tall as each other.
    let (count, tall) = (known.starts.len(), look.code.line_height);
    let last = known.starts.last().map_or(0.0, |it| layout.y_for_byte(*it));
    let is_even = wrap.is_none()
        && known.folds.is_empty()
        && layout.visual_row_count() == count
        && (last - (count - 1) as f32 * tall).abs() < 1.0;
    let lines = is_even.then(|| "\n".repeat(count - 1));
    LineNumberGutter::new(lines.as_deref().unwrap_or(editor.text()))
        .key("gutter")
        .style(look.code)
        .width(side)
        .wrap_width(wrap)
        .active_line(Some(active))
        .pad_y(PAD[1])
        .folds(&editor.fold_ranges())
        .on_fold_toggle(|app: &mut App, line, _: &mut Tx| {
            if let Some(editor) = app.text_mut() {
                editor.turn_fold(line);
            }
        })
        .gutter_line_fills(wrong.chain(failed))
        .on_gutter_press(|app: &mut App, event: GutterEvent, tx: &mut Tx| {
            // A number selects its line, and those that it is pulled over.
            if let Some(editor) = app.text_mut() {
                let known = editor.known();
                let end = |line: usize| {
                    known.starts.get(line + 1).copied().unwrap_or(editor.text().len())
                };
                let (from, to) = (event.anchor_line, event.line);
                let caret = if from <= to {
                    [known.starts[from], end(to)]
                } else {
                    [end(from), known.starts[to]]
                };
                drop(known);
                editor.set_carets(&[caret]);
            }
            app.write_here(tx);
            true
        })
        .build(&look.kit)
        .fill(Color::TRANSPARENT)
        .border_sides([0.0; 4], Color::TRANSPARENT)
}

/// What is behind the line that a game stopped at.
fn band(top: f32, look: &Look) -> El {
    el().key("failed")
        .pin(Some(0.0), Some(top), Some(0.0), None)
        .h(look.code.line_height)
        .fill(look.red.back)
        .a11y_hidden()
}

/// The lines down from what begins a block to what ends it. That of the block that the caret is
/// in is seen better.
fn guides(
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    [letter, room]: [f32; 2],
    look: &Look,
) -> El {
    // Those that are not near what is seen are drawn once it is scrolled.
    let seen = editor.top.get() as f32 * look.code.line_height;
    let near = seen - room..seen + 2.0 * room;
    let text = editor.text();
    let caret = known.line_of(editor.edit.focus);
    let around = known.folds.iter().rposition(|it| it[0] <= caret && caret <= it[1] + 1);
    let mut shape = Shape::new();
    for (at, [first, last]) in known.folds.iter().enumerate() {
        if known.is_folded(*first) || layout.visible_line_for_source(*last).is_none() {
            continue;
        }
        // Comments in a row fold too, and nothing is in them.
        let start = &text[known.starts[*first]..];
        let indent = indent_of(start);
        if start[indent.len()..].starts_with("//") {
            continue;
        }
        let wide: usize =
            indent.chars().map(|it| if it == '\t' { Indent::TABS.size() } else { 1 }).sum();
        let x = PAD[0] + wide as f32 * letter + 0.5;
        let top = PAD[1] + layout.y_for_byte(known.starts[first + 1]);
        let end = known.starts.get(last + 1).map_or(text.len(), |it| it - 1);
        let low = PAD[1] + layout.y_for_byte(end) + look.code.line_height;
        if low < near.start || top > near.end {
            continue;
        }
        let color = if around == Some(at) { look.faint } else { look.line };
        shape = shape.rect([x, top, 1.0, low - top], color);
    }
    el().key("guides")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .shape(shape)
        .inert()
        .a11y_hidden()
}

/// Where the last letter of a line is, or that of the line that it is folded into.
fn end_of(known: &Known, layout: &Layout, text: &str, line: usize) -> [f32; 2] {
    let end = known.starts.get(line + 1).map_or(text.len(), |it| it - 1);
    let [x, y] = layout.position_for_byte(end);
    [PAD[0] + x, PAD[1] + y]
}

/// What stands for lines that are folded. It opens them.
fn chips(editor: &TextEditor, known: &Known, layout: &Layout, look: &Look) -> Vec<El> {
    let is_seen = |line: usize| layout.visible_line_for_source(line).is_some();
    let folded = known.folds.iter().filter(|it| known.is_folded(it[0]) && is_seen(it[0]));
    folded
        .map(|[first, last]| {
            let [x, y] = end_of(known, layout, editor.text(), *first);
            let line = *first;
            row()
                .key(format!("folded {line}"))
                .role("button")
                .label(format!("Unfold {} lines", last - first))
                .help(format!("{} lines", last - first))
                .pin(Some(x + 6.0), Some(y + (look.code.line_height - PRESSED) / 2.0), None, None)
                .h(PRESSED)
                .items_center()
                .hover_group_pointer()
                .cursor(Cursor::Pointer)
                .child(
                    row()
                        .h(14.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .fill(look.select)
                        .group_fill(look.edge)
                        .child(icon(&icons::MORE, 11.0).color(look.soft)),
                )
                .on_press(move |app: &mut App| {
                    if let Some(editor) = app.text_mut() {
                        editor.turn_fold(line);
                    }
                })
        })
        .collect()
}

/// The colours of a line, at its end. They open the picker.
fn swatches(
    app: &App,
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    look: &Look,
) -> Vec<El> {
    let open = app.picking_now().map(|it| it.1.range.start);
    let mut all = Vec::new();
    let (mut line, mut count) = (usize::MAX, 0);
    for (at, colored) in known.swatches.iter().enumerate() {
        let here = known.line_of(colored.range.start);
        (line, count) = if line == here { (line, count + 1) } else { (here, 0) };
        let is_seen = layout.visible_line_for_source(line).is_some() && !known.is_folded(line);
        if !is_seen || count >= MOST_SWATCHES {
            continue;
        }
        let [x, y] = end_of(known, layout, editor.text(), line);
        let [r, g, b, a] = colored.color;
        let is_open = open == Some(colored.range.start);
        let written = &editor.text()[colored.range.clone()];
        all.push(
            el().key(format!("swatch {at}"))
                .role("button")
                .label(format!("Change {written}"))
                .help("Click to change the color")
                .pin(
                    Some(x + 10.0 + count as f32 * SWATCH),
                    Some(y + (look.code.line_height - PRESSED) / 2.0),
                    None,
                    None,
                )
                .size(SWATCH, PRESSED)
                .cursor(Cursor::Pointer)
                .child(
                    el().absolute(4.0, 4.0)
                        .size(12.0, 12.0)
                        .radius(3.0)
                        .clip_rounded(3.0)
                        .pixels_tile(&look.checks, [6.0, 6.0])
                        .image_filter(ImageFilter::Nearest)
                        .child(
                            el().w_full()
                                .h_full()
                                .radius(3.0)
                                .fill(Color::srgba_u8(r, g, b, a))
                                .border(1.0, if is_open { look.ink } else { look.faint }),
                        ),
                )
                .on_press(move |app: &mut App, tx: &mut Tx| app.press_swatch(at, tx)),
        );
    }
    all
}

/// What is wrong, at the end of its line. It opens the report.
fn said(
    app: &App,
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    wrap: Option<f32>,
    look: &Look,
) -> Vec<El> {
    // The line that is still being written isn't done, and nobody has to be told.
    let written = app.names().map(|it| known.line_of(it.from));
    let mut last = None;
    let mut all = Vec::new();
    for (at, problem) in known.problems.iter().enumerate() {
        let line = known.line_of(problem.range.start);
        // One is said for each line, and the others are found in the same way.
        if last.replace(line) == Some(line)
            || written == Some(line)
            || layout.visible_line_for_source(line).is_none()
        {
            continue;
        }
        let [x, y] = end_of(known, layout, editor.text(), line);
        let more = if known.is_folded(line) { 26.0 } else { 0.0 };
        let has_colors = app.settings.code.has_colors && !known.is_folded(line);
        let colors = if has_colors { known.colors_in(line).count().min(MOST_SWATCHES) } else { 0 };
        let more = more + if colors > 0 { colors as f32 * SWATCH + 6.0 } else { 0.0 };
        let is_open = editor.open == Some(at);
        let words = problem.said.lines().next().unwrap_or_default();
        let tint = look.of_problem(problem);
        // Where nothing scrolls sideways, it has what is left of the line.
        let most = wrap.map_or(f32::MAX, |wide| (wide + PAD[0] - x - 22.0 - more).max(24.0));
        all.push(
            row()
                .key(format!("said {at}"))
                .max_w(most)
                .role("button")
                .label(problem.said.clone())
                .pin(Some(x + 22.0 + more), Some(y), None, None)
                .h(look.code.line_height)
                .px(6.0)
                .gap(6.0)
                .items_center()
                .radius(5.0)
                .fill(if is_open { look.red.back } else { Color::TRANSPARENT })
                .hover(tint.back)
                .cursor(Cursor::Pointer)
                .child(icon(&icons::PROBLEM, 12.0).color(tint.ink).a11y_hidden())
                .child(crate::parts::line(words, SMALL, tint.ink))
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    if let Some(editor) = app.text_mut() {
                        if editor.open == Some(at) {
                            editor.open = None;
                        } else {
                            editor.open_problem(at);
                        }
                    }
                    app.write_here(tx);
                }),
        );
    }
    all
}

/// The report of a problem, under its line.
fn open_report(
    app: &App,
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    wide: f32,
    look: &Look,
) -> Option<El> {
    let problem = known.problems.get(editor.open?)?;
    let line = known.line_of(problem.range.start);
    layout.visible_line_for_source(line)?;
    let text = editor.text();
    let indent = known.starts[line] + indent_of(&text[known.starts[line]..]).len();
    let [x, y] = layout.position_for_byte(indent);
    let most = wide - 2.0 * PAD[0] - BAR;
    let wide = (most - x).clamp(280.0, REPORT);
    // At the end of a long line it begins further left, or the page would cut it off.
    let x = x.min((most - wide).max(0.0));
    let words = problem.text.clone();
    let close = look.icon_button("close-report", &icons::CLOSE, "Close", |app, tx| {
        if let Some(editor) = app.text_mut() {
            editor.open = None;
        }
        app.write_here(tx);
    });
    let card = report::card(
        &problem.report.under_its_line(),
        look,
        move |_| Some(words.clone()),
        app.chatting.is_there(),
        Some(close),
    );
    let fixes = fixing::lines(app, problem.range.start, look)
        .map(|it| col().w_full().px(14.0).pb(8.0).child(it));
    let card = col().w_full().child(card).children(fixes);
    let shadows = look.float();
    let card = look.raise(card, BLOCK);
    Some(
        shadows
            .into_iter()
            .fold(card, El::box_shadow)
            .key("open-report")
            .pin(Some(PAD[0] + x), Some(PAD[1] + y + look.code.line_height + 4.0), None, None)
            .w(wide)
            .cursor(Cursor::Default),
    )
}

/// The lines that what is seen is in, which stay at the top: a class, and its method.
fn headings(
    editor: &TextEditor,
    known: &Known,
    layout: &Layout,
    [side, right]: [f32; 2],
    look: &Look,
) -> Option<El> {
    let tall = look.code.line_height;
    let mut lines: Vec<usize> = Vec::new();
    for at in 0..MOST_HEADINGS {
        // What is under those that are there already decides whether there is another.
        let under = layout.visual_row_at_y((editor.top.get() + at) as f32 * tall)?.source_line;
        match known.around(under).get(at) {
            Some(line) if known.starts.len() > *line => lines.push(*line),
            _ => break,
        }
    }
    if lines.is_empty() || editor.top.get() == 0 {
        return None;
    }
    let heading = |line: &usize| {
        let line = *line;
        let start = known.starts[line];
        let words = editor.text()[start..].lines().next().unwrap_or_default();
        let from = known.colors.partition_point(|it| it.0.end <= start);
        let colors = known.colors[from..]
            .iter()
            .take_while(|it| it.0.start < start + words.len())
            .map(|(range, kind)| {
                let to = (range.end - start).min(words.len());
                Span::new(range.start.saturating_sub(start), to).color(look.syntax.color(*kind))
            });
        row()
            .key(format!("heading {line}"))
            .role("button")
            .label(format!("Go to line {}", line + 1))
            .w_full()
            .h(tall)
            .items_center()
            .hover(look.hover)
            .cursor(Cursor::Pointer)
            .child(row().w(side).pr(24.0).justify_end().child(
                text((line + 1).to_string()).font(look.code).color(look.muted).a11y_hidden(),
            ))
            .child(
                text(words.to_owned())
                    .font(look.code)
                    .color(look.ink)
                    .spans(colors.collect::<Vec<Span>>())
                    .pl(PAD[0])
                    .nowrap(),
            )
            .on_press(move |app: &mut App, tx: &mut Tx| {
                if let Some(editor) = app.text_mut() {
                    let at = editor.line_start(line);
                    editor.go_to(at..at);
                }
                app.follow_spot(tx);
                app.write_here(tx);
            })
    };
    Some(
        col()
            .key("headings")
            .pin(Some(0.0), Some(0.0), Some(right), None)
            .fill(look.page)
            .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
            .clip_rounded(0.0)
            .children(lines.iter().map(heading)),
    )
}

/// Where in the whole text something is, beside the bar: what was found and what is wrong.
fn marks(
    shown: &Shown,
    editor: &TextEditor,
    known: &Known,
    found: &Found,
    layout: &Layout,
    [room, content]: [f32; 2],
    look: &Look,
) -> El {
    let mut shape = Shape::new();
    let mut last = f32::MIN;
    let mut mark = |at: usize, color: Color, is_always: bool| {
        let y = (PAD[1] + layout.y_for_byte(at)) / content.max(room) * room;
        // Many beside each other are one.
        if is_always || y - last > 2.0 {
            last = y;
            shape = std::mem::take(&mut shape).rounded_rect([0.0, y, MARKS, 3.0], 1.5, color);
        }
    };
    for range in found.all.iter() {
        mark(range.start, look.amber.ink, false);
    }
    for problem in &known.problems {
        mark(problem.range.start.min(editor.text().len()), look.of_problem(problem).ink, true);
    }
    if let Some(at) = shown.line.and_then(|it| known.starts.get(it)) {
        mark(*at, look.red.ink, true);
    }
    el().key("marks")
        .pin(None, Some(0.0), Some(1.0), Some(0.0))
        .w(MARKS)
        .shape(shape)
        .inert()
        .a11y_hidden()
}

/// The line under the text: where the caret is, what is wrong and how the file is written.
fn status(app: &App, editor: &TextEditor, known: &Known, look: &Look, layer: &mut Vec<El>) -> El {
    let to = editor.caret()[1];
    let at = known.line_of(to);
    let column = editor.text()[known.starts[at]..to].chars().count() + 1;
    let press = |key: &'static str, words: String, act: TextAct| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(act.title())
            .help(act.title())
            .help_keys(act.keys())
            .h(20.0)
            .px(6.0)
            .items_center()
            .radius(5.0)
            .hover(look.hover)
            .child(text(words).font(SMALL).color(look.muted))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                Command::Text(act).run(app, tx);
            })
    };
    let mut left = row().shrink().min_w(0.0).gap(2.0).items_center().child(press(
        "place",
        format!("Line {}, Column {column}", at + 1),
        TextAct::GoToLine,
    ));
    let carets = editor.carets();
    let chosen: usize = carets
        .iter()
        .map(|it| editor.text()[it[0].min(it[1])..it[0].max(it[1])].chars().count())
        .sum();
    let said = match (carets.len(), chosen) {
        (1, 0) => None,
        (1, _) => Some(format!("{chosen} selected")),
        (count, 0) => Some(format!("{count} cursors")),
        (count, _) => Some(format!("{count} selections ({chosen} characters)")),
    };
    left = left.children(said.map(|it| line(&it, SMALL, look.soft).px(6.0)));
    if !known.problems.is_empty() {
        let count = known.problems.len();
        let words = if count == 1 { "1 problem".to_owned() } else { format!("{count} problems") };
        let act = TextAct::NextProblem;
        // Those that do harm say how bad it is.
        let worst = known.problems.iter().find(|it| !it.is_idle).unwrap_or(&known.problems[0]);
        let tint = look.of_problem(worst);
        left = left.child(
            row()
                .key("problems")
                .role("button")
                .focusable(true)
                .label(words.clone())
                .help(act.title())
                .help_keys(act.keys())
                .h(20.0)
                .px(6.0)
                .gap(5.0)
                .items_center()
                .radius(5.0)
                .hover(tint.back)
                .child(icon(&icons::PROBLEM, 12.0).color(tint.ink).a11y_hidden())
                .child(text(words).font(SMALL).color(tint.ink))
                .on_press(move |app: &mut App, tx: &mut Tx| act.run(app, tx)),
        );
    }
    let note = app.art.note.as_ref().map(|it| line(it, SMALL, look.red.ink).role("alert"));
    let said = || app.art.said.as_ref().map(|it| line(it, SMALL, look.soft).role("status"));
    let note = note.or_else(said);
    let indent = app.tabs.is_here().then(|| indentation(app, editor, look, layer));
    let mut right = row().gap(8.0).items_center().px(6.0).children(indent);
    let facts = [editor.is_crlf.then(|| "CRLF".to_owned()), Some(language(&editor.path))];
    for fact in facts.into_iter().flatten() {
        right = right.child(text(fact).font(SMALL).color(look.muted));
    }
    row()
        .key("status")
        .w_full()
        .h(sprite::FIELD)
        .px(6.0)
        .gap(8.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .child(row().grow(1.0).w(0.0).children(note))
        .child(right)
}

/// How the text is indented as Rune wants it.
fn style_of(indent: Indent) -> IndentStyle {
    if indent.is_tabs() { IndentStyle::Tabs } else { IndentStyle::Spaces(indent.size()) }
}

/// The same in words.
fn called(indent: Indent) -> String {
    match indent.size() {
        _ if indent.is_tabs() => "Tabs".to_owned(),
        1 => "1 space".to_owned(),
        size => format!("{size} spaces"),
    }
}

/// How the text is indented, with a menu to change it.
fn indentation(app: &App, editor: &TextEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let words = called(editor.indent);
    let trigger = row()
        .key("indentation")
        .role("button")
        .focusable(true)
        .label("Select Indentation")
        .help("Select Indentation")
        .h(20.0)
        .px(6.0)
        .items_center()
        .radius(5.0)
        .hover(look.hover)
        .child(text(words).font(SMALL).color(look.muted));
    // The usual ones, and those that it is and would be.
    let mut all = vec![Indent::spaces(2), Indent::spaces(4), Indent::TABS];
    for it in [editor.indent, app.settings.code.indent()] {
        if !all.contains(&it) {
            all.push(it);
        }
    }
    all.sort_by_key(|it| (it.is_tabs(), it.size()));
    let mut menu = Menu::new("indentation")
        .trigger(trigger)
        .open(app.has_indents)
        .min_width(230.0)
        .on_toggle(|app: &mut App| app.has_indents = !app.has_indents)
        .on_close(|app: &mut App| app.has_indents = false);
    let change = |indent: Indent, act: fn(&mut TextEditor, Indent)| {
        move |app: &mut App, tx: &mut Tx| {
            app.has_indents = false;
            if let Some(editor) = app.text_mut() {
                act(editor, indent);
            }
            app.suggest_nothing();
            app.has_typed();
            app.write_here(tx);
        }
    };
    for indent in &all {
        let name = format!("Indent Using {}", titled(*indent));
        let item = MenuItem::new(name).checked(*indent == editor.indent);
        menu = menu.item(item.on_select_tx(change(*indent, TextEditor::choose_indent)));
    }
    menu = menu.separator();
    for indent in all.iter().filter(|it| **it != editor.indent) {
        let item = MenuItem::new(format!("Convert to {}", titled(*indent)));
        menu = menu.item(item.on_select_tx(change(*indent, TextEditor::convert_indent)));
    }
    menu.build(&look.kit, layer)
}

/// As it is written in a menu.
fn titled(indent: Indent) -> String {
    called(indent).replace("space", "Space")
}

/// What a file is written in, by its name.
fn language(path: &str) -> String {
    let ending = path.rsplit_once('.').map_or("", |it| it.1).to_ascii_lowercase();
    match &*ending {
        "gs" => "Ghost",
        "md" => "Markdown",
        "json" | "tmj" | "tsj" => "JSON",
        "wgsl" => "WGSL",
        "glsl" | "vert" | "frag" => "GLSL",
        "toml" => "TOML",
        "yml" | "yaml" => "YAML",
        "html" => "HTML",
        "css" => "CSS",
        "js" => "JavaScript",
        "ts" => "TypeScript",
        "rs" => "Rust",
        _ => "Plain text",
    }
    .to_owned()
}
