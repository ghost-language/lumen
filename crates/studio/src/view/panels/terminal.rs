//! The terminal, as it is drawn: letters in columns, with what is behind them and the cursor.

mod boxes;

use std::ops::Range;
use std::rc::Rc;

use rune::{
    Color, Cursor as Pointer, Cx, Drag, El, ImePurpose, KeyEvent, PointerPress, Shape, Span,
    TextStyle, Tx, WheelEvent, col, el, row, text,
};
use rune_kit::{MenuItem, context_menu};
use studio_core::terminal::{Cursor, Ink, Row, Screen, Shape as Form, Stroke, Style};

use super::Inside;
use crate::app::App;
use crate::fonts::{self, Use};
use crate::icons;
use crate::terminal::{TERMINAL, letter_of};
use crate::theme::*;
use crate::themes::{self, contrast, readable};

/// The room around the letters.
const AROUND: [f32; 2] = [12.0, 8.0];
/// How wide the bar is that shows how far it was scrolled.
const BAR: f32 = 6.0;
/// How much stronger letters are than the page, and than another colour that is behind them.
const LEAST: [f32; 2] = [2.5, 4.5];
/// How far apart a letter is written twice to make it bold.
const STRIKE: f32 = 0.4;

pub fn terminal(app: &App, look: &Look, cx: &Cx<App>, layer: &mut Vec<El>) -> Inside {
    let is_there = app.terminal.is_there();
    let again =
        look.icon_button("restart-terminal", &icons::AGAIN, "Restart Terminal", |app, tx| {
            app.restart_terminal(tx);
        });
    let clear = look.icon_button("clear-terminal", &icons::CLEAR, "Clear", |app, tx| {
        app.terminal.clear();
        app.type_in_terminal(tx);
    });
    let buttons = vec![again, clear.disabled(!is_there)];
    let body =
        col().w_full().h_full().child(screen(app, look, cx, layer)).children(notice(app, look));
    Inside { buttons, wide: 60.0, body }
}

/// What is said under the screen once there is no shell any more.
fn notice(app: &App, look: &Look) -> Option<El> {
    let shell = &app.terminal;
    let words = match &shell.trouble {
        Some(why) => format!("{why}. Press Enter to try again."),
        None if shell.has_ended => {
            "The shell has ended. Press Enter to start a new one.".to_owned()
        }
        None => return None,
    };
    let words = text(words).font(SMALL).color(look.muted).truncate();
    Some(
        row()
            .key("terminal-notice")
            .w_full()
            .h(30.0)
            .px(AROUND[0])
            .items_center()
            .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
            .child(words),
    )
}

/// How the letters are drawn, and where.
struct Pen<'a> {
    look: &'a Look,
    font: TextStyle,
    letter: [f32; 2],
    tints: [u32; 16],
    /// Whether the font has no bold letters, so that they are written twice.
    strikes: bool,
    /// What is over the letters that are selected, as in code.
    select: Color,
}

fn screen(app: &App, look: &Look, cx: &Cx<App>, layer: &mut Vec<El>) -> El {
    let (shell, letter) = (&app.terminal, letter_of(look));
    let strikes = !fonts::has_bold(Use::Terminal.family(&app.settings));
    let pen = Pen {
        look,
        font: look.terminal,
        letter,
        tints: look.tints(),
        strikes,
        select: cx.selection_color(),
    };
    let screen = &shell.screen;
    let rows = screen.rows.iter().enumerate().map(|(at, row)| pen.row(at, row));
    let cursor = screen.cursor.as_ref().filter(|_| !shell.has_ended);
    let cursor = cursor.map(|it| pen.cursor(it, shell.has_keys, &shell.composing));
    let letters = el()
        .key("terminal-letters")
        .w_full()
        .h_full()
        .shape_with(pen.back(screen))
        .on_layout_tx(|app: &mut App, [_, _, wide, tall], tx: &mut Tx| {
            app.give_terminal_room([wide, tall], tx);
        })
        .on_drag(move |app: &mut App, drag: &mut Drag, tx: &mut Tx| {
            app.drag_in_terminal(drag, letter, tx);
        })
        .on_wheel(move |app: &mut App, wheel: WheelEvent, _: &mut Tx| {
            app.turn_wheel_in_terminal(wheel, letter)
        })
        .cursor(Pointer::Text)
        .children(rows)
        .children(cursor);
    let it = el()
        .key(TERMINAL)
        .role("textbox")
        .label("Terminal")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(AROUND[0])
        .py(AROUND[1])
        .clip_rounded(0.0)
        .focusable(true)
        .focus_on_press()
        .no_focus_ring()
        .on_focus_change(|app: &mut App, has_keys, _: &mut Tx| app.turn_to_terminal(has_keys))
        .on_key(|app: &mut App, key: &KeyEvent, tx: &mut Tx| app.key_in_terminal(key, tx))
        .on_secondary_press(|app: &mut App, point: PointerPress, _: &mut Tx| {
            app.terminal.menu = Some(point);
        })
        .child(letters)
        .children(bar(screen, look));
    // What the menu hangs on is beside the letters: they stay where they are, and so do the keys.
    it.children(shell.menu.map(|point| menu(app, point, look, layer)))
}

/// How far it was scrolled, once there is something above.
fn bar(screen: &Screen, look: &Look) -> Option<El> {
    let (above, seen) = (screen.above, screen.rows.len());
    let all = (above + seen) as f32;
    if above == 0 {
        return None;
    }
    let from = above - screen.back;
    let part = (seen as f32 / all).max(0.06);
    let top = from as f32 / above as f32 * (1.0 - part);
    let is_back = screen.back > 0;
    let ink = look.ink.alpha(if is_back { BAR_IN_USE } else { BAR_AT_REST });
    let picture = move |[wide, tall]: [f32; 2], _: f32| {
        Shape::new().rounded_rect([0.0, top * tall, wide, part * tall], wide / 2.0, ink)
    };
    Some(
        el().key("terminal-bar")
            .pin(None, Some(2.0), Some(3.0), Some(3.0))
            .w(BAR)
            .shape_with(picture)
            .cursor(Pointer::Default)
            .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
                if matches!(drag.phase, rune::Phase::Down) {
                    let (start, end) = (top * drag.h, (top + part) * drag.h);
                    // Pressed beside the thumb, its middle comes there.
                    let is_on = (start..end).contains(&drag.y);
                    drag.data = if is_on { drag.y - start } else { part * drag.h / 2.0 };
                }
                let place = (drag.y - drag.data) / (drag.h * (1.0 - part)).max(1.0);
                let above = app.terminal.screen.above as f32;
                app.terminal.scroll_to((place.clamp(0.0, 1.0) * above).round() as usize);
            }),
    )
}

fn menu(app: &App, point: PointerPress, look: &Look, layer: &mut Vec<El>) -> El {
    let keys = |mac: &'static str, other: &'static str| {
        if cfg!(target_os = "macos") { mac } else { other }
    };
    let (has_chosen, is_running) = (app.terminal.has_chosen(), app.terminal.is_running());
    let item = |name: &str, act: fn(&mut App, &mut Tx)| {
        MenuItem::new(name).on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.terminal.menu = None;
            act(app, tx);
            app.type_in_terminal(tx);
        })
    };
    let copy = item("Copy", |app, tx| app.terminal.copy(tx));
    let paste = item("Paste", App::paste_in_terminal);
    let all = item("Select All", |app, _| app.terminal.choose_all());
    let clear = item("Clear", |app, _| app.terminal.clear());
    let again = item("Restart Terminal", App::restart_terminal);
    let it = context_menu("terminal-menu", el(), Some(point))
        .label("Terminal")
        .min_width(210.0)
        .on_close(|app: &mut App| app.terminal.menu = None)
        .item(copy.icon(&icons::COPY).shortcut(keys("⌘C", "Ctrl+Shift+C")).disabled(!has_chosen))
        .item(paste.icon(&icons::PASTE).shortcut(keys("⌘V", "Ctrl+Shift+V")).disabled(!is_running))
        .item(all.icon(&icons::WITHIN).shortcut(keys("⌘A", "Ctrl+Shift+A")))
        .separator()
        .item(clear.icon(&icons::CLEAR).disabled(!app.terminal.is_there()))
        .item(again.icon(&icons::AGAIN))
        .build(&look.kit, layer);
    it.absolute(0.0, 0.0)
}

impl Pen<'_> {
    fn number(&self, ink: Ink) -> u32 {
        match ink {
            Ink::Text => self.look.theme.ink,
            Ink::Page => self.look.theme.grounds[1],
            Ink::Tint(at) => self.tints[usize::from(at)],
            Ink::Own([r, g, b]) => u32::from_be_bytes([0, r, g, b]),
        }
    }

    /// A colour as it is.
    fn exact(&self, ink: Ink) -> Color {
        Color::srgb(self.number(ink))
    }

    /// The colour of letters, which are to be read. A program can't know which theme there is, and
    /// what it chose for a dark one may be lost on a light one.
    fn letters(&self, style: &Style) -> Color {
        let (ink, back) = (self.number(style.ink), self.number(style.back));
        // Black and its brighter grey are quiet on a page on purpose.
        let is_quiet = style.back == Ink::Page && matches!(style.ink, Ink::Tint(0 | 8));
        let is_on_page = style.back == Ink::Page;
        let least = LEAST[usize::from(!is_on_page)];
        let strongest = |one: u32, other: u32| {
            if contrast(one, back) < contrast(other, back) { other } else { one }
        };
        let color = Color::srgb(match is_quiet || contrast(ink, back) >= least {
            true => ink,
            false if is_on_page => readable(ink, back, least.max(themes::LEAST)),
            // On a mark, the letters are as strong as they can be.
            false => strongest(self.look.theme.ink, self.look.theme.grounds[1]),
        });
        if style.is_dim { color.alpha(0.6) } else { color }
    }

    /// The letters of a line. What is no plain letter stands at its own column.
    fn row(&self, at: usize, row: &Row) -> El {
        let [wide, tall] = self.letter;
        let y = at as f32 * tall;
        let mut all = Vec::new();
        if !row.text.trim().is_empty() {
            let spans: Vec<_> =
                row.parts.iter().map(|it| (it.columns.clone(), &it.style)).collect();
            self.write(&mut all, 0.0, &row.text, &spans);
        }
        for it in &row.signs {
            if !it.text.chars().next().is_some_and(boxes::is_drawn) {
                let whole = [(0..it.text.len(), &it.style)];
                self.write(&mut all, it.column as f32 * wide, &it.text, &whole);
            }
        }
        el().key(format!("terminal-line {at}")).absolute(0.0, y).children(all)
    }

    /// Writes a text, and what is bold in it a second time if the font has no letters for that.
    fn write(&self, to: &mut Vec<El>, x: f32, words: &str, spans: &[(Range<usize>, &Style)]) {
        let write = |x: f32, again: bool| {
            let spans = spans.iter().map(|(columns, style)| {
                let span = Span::new(columns.start, columns.end);
                let span = if style.is_italic { span.italic() } else { span };
                let is_heavy = style.is_bold && !self.strikes;
                let span = if is_heavy { span.weight(700.0) } else { span };
                let is_seen = style.is_bold || !again;
                span.color(if is_seen { self.letters(style) } else { Color::TRANSPARENT })
            });
            let spans: Vec<_> = spans.collect();
            text(words.to_owned()).font(self.font).spans(spans).absolute(x, 0.0)
        };
        to.push(write(x, false));
        if self.strikes && spans.iter().any(|it| it.1.is_bold) {
            to.push(write(x + STRIKE, true));
        }
    }

    /// Everything that is behind the letters, and the lines that are drawn with them.
    fn back(&self, screen: &Screen) -> impl Fn([f32; 2], f32) -> Shape + 'static {
        struct Line {
            backs: Vec<(Range<usize>, Color)>,
            strokes: Vec<(Range<usize>, Stroke, Color)>,
            boxes: Vec<(usize, char, Color)>,
            chosen: Option<Range<usize>>,
        }
        let lines = screen.rows.iter().map(|row| {
            let boxes = row.signs.iter().filter_map(|it| {
                let sign = it.text.chars().next().filter(|it| boxes::is_drawn(*it))?;
                let color = self.exact(it.style.ink);
                let color = if it.style.is_dim { color.alpha(0.6) } else { color };
                Some((it.column, sign, color))
            });
            let page = Ink::Page;
            let stroke = |(columns, stroke, ink): &(_, _, Ink)| {
                let plain = Style { ink: *ink, back: page, ..PLAIN };
                (Clone::clone(columns), *stroke, self.letters(&plain))
            };
            Line {
                backs: row.backs.iter().map(|it| (it.0.clone(), self.exact(it.1))).collect(),
                strokes: row.strokes.iter().map(stroke).collect(),
                boxes: boxes.collect(),
                chosen: row.chosen.clone(),
            }
        });
        let lines: Rc<[Line]> = lines.collect();
        let ([wide, tall], select) = (self.letter, self.select);
        move |_, scale| {
            // On whole pixels, so that nothing shines through between two of them.
            let sharp = |it: f32| (it * scale).round() / scale;
            let thin = sharp(tall / 16.0).max(1.0 / scale);
            let mut shape = Shape::new();
            for (at, line) in lines.iter().enumerate() {
                let [up, down] = [at, at + 1].map(|it| sharp(it as f32 * tall));
                let room = |columns: &Range<usize>| {
                    let [from, to] = [columns.start, columns.end].map(|it| sharp(it as f32 * wide));
                    [from, up, to - from, down - up]
                };
                for (columns, color) in &line.backs {
                    shape = shape.rect(room(columns), *color);
                }
                if let Some(columns) = &line.chosen {
                    shape = shape.rect(room(columns), select);
                }
                for (column, sign, color) in &line.boxes {
                    let [left, right] = [*column, column + 1].map(|it| sharp(it as f32 * wide));
                    let room = boxes::Room { sides: [left, up, right, down], thin };
                    shape = boxes::draw(shape, *sign, room, *color);
                }
                for (columns, stroke, color) in &line.strokes {
                    let [x, _, long, high] = room(columns);
                    let y = match stroke {
                        Stroke::Under => down - 2.0 * thin,
                        Stroke::Through => sharp(up + high * 0.52),
                    };
                    shape = shape.rect([x, y, long, thin], *color);
                }
            }
            shape
        }
    }

    /// The cursor, and what is being put together there. It is an outline while the letters that
    /// are typed go somewhere else.
    fn cursor(&self, it: &Cursor, has_keys: bool, composing: &str) -> El {
        let [wide, tall] = self.letter;
        let [x, y] = [it.column as f32 * wide, it.line as f32 * tall];
        let width = if it.is_wide { wide * 2.0 } else { wide };
        let ink = Color::srgb(self.look.theme.ink);
        let cursor = el().key("terminal-cursor").absolute(x, y);
        if !composing.is_empty() {
            let words = text(composing.to_owned()).font(self.font).color(ink);
            let span = Span::new(0, composing.len()).underline(ink);
            let words = words.spans(vec![span]);
            return cursor.h(tall).fill(self.look.page).child(words).ime_cursor();
        }
        if !has_keys {
            return cursor.size(width, tall).border(1.0, ink.alpha(0.5));
        }
        let cursor = match it.shape {
            Form::Block => {
                let under = (!it.under.is_empty())
                    .then(|| text(it.under.clone()).font(self.font).color(self.look.page));
                cursor.size(width, tall).fill(ink).children(under)
            }
            Form::Beam => cursor.size(2.0, tall).fill(ink),
            Form::Under => {
                el().key("terminal-cursor").absolute(x, y + tall - 2.0).size(width, 2.0).fill(ink)
            }
        };
        cursor.ime_cursor().ime_purpose(ImePurpose::Terminal)
    }
}

const PLAIN: Style =
    Style { ink: Ink::Text, back: Ink::Page, is_bold: false, is_italic: false, is_dim: false };
