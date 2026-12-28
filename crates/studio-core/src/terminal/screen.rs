//! What is on the screen of a terminal, ready to be drawn.

use std::ops::Range;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Term, point_to_viewport};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};

/// A colour, as a program asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// That of a text which has none of its own.
    Text,
    /// That of the page behind it.
    Page,
    /// One of the sixteen that a theme has: black, red, green, yellow, blue, magenta, cyan and
    /// white, and then the same again, brighter.
    Tint(u8),
    /// Exactly this one.
    Own([u8; 3]),
}

/// What letters look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Their colour.
    pub ink: Ink,
    /// What is behind them.
    pub back: Ink,
    /// Whether they are bold.
    pub is_bold: bool,
    /// Whether they are italic.
    pub is_italic: bool,
    /// Whether they are fainter than others.
    pub is_dim: bool,
}

/// Letters beside each other that look the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// The columns they are in. In [`Row::text`] they are at the same places.
    pub columns: Range<usize>,
    /// What they look like.
    pub style: Style,
}

/// A sign that has to be put at its column by itself, as it can have another width than a letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sign {
    /// Its column.
    pub column: usize,
    /// The sign, with the accents that are on it.
    pub text: String,
    /// Whether it is as wide as two letters.
    pub is_wide: bool,
    /// What it looks like.
    pub style: Style,
}

/// A line that is drawn with the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// Under it.
    Under,
    /// Through it.
    Through,
}

/// A line of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// Its plain letters, of which each takes one column and one byte. Where a sign is, there are
    /// spaces, and at the end there are none.
    pub text: String,
    /// What the plain letters look like.
    pub parts: Vec<Part>,
    /// Everything else.
    pub signs: Vec<Sign>,
    /// Where there is another colour behind the text than the page.
    pub backs: Vec<(Range<usize>, Ink)>,
    /// The lines under it and through it.
    pub strokes: Vec<(Range<usize>, Stroke, Ink)>,
    /// The columns that are selected.
    pub chosen: Option<Range<usize>>,
}

/// What a cursor looks like while somebody types there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// A box over the letter.
    #[default]
    Block,
    /// A line under it.
    Under,
    /// A line before it.
    Beam,
}

/// Where the next letter goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The column.
    pub column: usize,
    /// The line of the screen.
    pub line: usize,
    /// What it looks like.
    pub shape: Shape,
    /// Whether what is there is as wide as two letters.
    pub is_wide: bool,
    /// What is there, if anything is.
    pub under: String,
}

/// Everything that is seen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// Its lines, from the top.
    pub rows: Vec<Row>,
    /// How many letters fit into one.
    pub columns: usize,
    /// The cursor, unless it is hidden or was scrolled away.
    pub cursor: Option<Cursor>,
    /// How many lines there are above the screen.
    pub above: usize,
    /// How many lines it was scrolled up.
    pub back: usize,
}

impl Screen {
    /// Its text, without the spaces at the end of each line.
    pub fn text(&self) -> String {
        let row = |row: &Row| {
            let mut letters: Vec<String> = row.text.chars().map(String::from).collect();
            for sign in &row.signs {
                letters.resize(letters.len().max(sign.column + 1), " ".to_owned());
                letters[sign.column].clone_from(&sign.text);
                if let Some(next) = letters.get_mut(sign.column + 1).filter(|_| sign.is_wide) {
                    next.clear();
                }
            }
            letters.concat().trim_end().to_owned()
        };
        let rows: Vec<String> = self.rows.iter().map(row).collect();
        rows.join("\n").trim_end().to_owned()
    }

    pub(super) fn of<T: EventListener>(term: &Term<T>) -> Screen {
        let grid = term.grid();
        let (back, columns) = (grid.display_offset(), grid.columns());
        let chosen = term.selection.as_ref().and_then(|it| it.to_range(term));
        let rows = (0..grid.screen_lines()).map(|at| {
            let line = Line(at as i32 - back as i32);
            let cells = (0..columns).map(|column| &grid[line][Column(column)]);
            let mut row = read(cells, term.colors());
            row.chosen = chosen.and_then(|it| within(it, line, columns));
            row
        });
        let rows = rows.collect();
        Screen { rows, columns, cursor: cursor(term), above: grid.history_size(), back }
    }
}

/// The columns of a line that are selected.
fn within(it: SelectionRange, line: Line, columns: usize) -> Option<Range<usize>> {
    if line < it.start.line || line > it.end.line {
        return None;
    }
    let from = if line == it.start.line { it.start.column.0 } else { 0 };
    let to = if line == it.end.line { it.end.column.0 + 1 } else { columns };
    (from < to).then_some(from..to.min(columns))
}

fn cursor<T: EventListener>(term: &Term<T>) -> Option<Cursor> {
    let content = term.renderable_content();
    let shape = match content.cursor.shape {
        CursorShape::Hidden => return None,
        CursorShape::Underline => Shape::Under,
        CursorShape::Beam => Shape::Beam,
        CursorShape::Block | CursorShape::HollowBlock => Shape::Block,
    };
    let Point { line, column } = content.cursor.point;
    let at = point_to_viewport(content.display_offset, content.cursor.point)?;
    if at.line >= term.screen_lines() {
        return None;
    }
    let cell = &term.grid()[line][column];
    let under = if is_blank(cell) { String::new() } else { sign(cell) };
    let is_wide = cell.flags.contains(Flags::WIDE_CHAR);
    Some(Cursor { column: at.column.0, line: at.line, shape, is_wide, under })
}

/// Whether nothing is drawn of what is in it.
fn is_blank(cell: &Cell) -> bool {
    let apart = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN;
    cell.c == ' ' || cell.c == '\t' || cell.flags.intersects(apart)
}

/// What is in a cell, with its accents.
fn sign(cell: &Cell) -> String {
    let accents = cell.zerowidth().unwrap_or_default().iter();
    std::iter::once(&cell.c).chain(accents).collect()
}

fn read<'a>(cells: impl Iterator<Item = &'a Cell>, own: &Colors) -> Row {
    let mut row = Row::default();
    for (column, cell) in cells.enumerate() {
        let style = style(cell, own);
        let here = column..column + 1;
        if style.back != Ink::Page {
            match row.backs.last_mut() {
                Some((columns, ink)) if columns.end == column && *ink == style.back => {
                    columns.end += 1;
                }
                _ => row.backs.push((here.clone(), style.back)),
            }
        }
        let is_hidden = cell.flags.contains(Flags::HIDDEN);
        for (flag, stroke) in
            [(Flags::ALL_UNDERLINES, Stroke::Under), (Flags::STRIKEOUT, Stroke::Through)]
        {
            if !cell.flags.intersects(flag) || is_hidden {
                continue;
            }
            let own_ink = cell.underline_color().filter(|_| stroke == Stroke::Under);
            let ink = own_ink.map_or(style.ink, |it| ink(it, own).0);
            let last = row.strokes.iter_mut().rev().find(|it| it.1 == stroke);
            match last {
                Some((columns, _, was)) if columns.end == column && *was == ink => {
                    columns.end += 1;
                }
                _ => row.strokes.push((here.clone(), stroke, ink)),
            }
        }
        if is_blank(cell) {
            row.text.push(' ');
        } else if cell.c.is_ascii_graphic() && cell.zerowidth().is_none() {
            row.text.push(cell.c);
            match row.parts.last_mut() {
                // Of a space only its back is seen, so words that look the same are one part.
                Some(last)
                    if last.style == style
                        && row.text.as_bytes()[last.columns.end..column]
                            .iter()
                            .all(|it| *it == b' ') =>
                {
                    last.columns.end = here.end;
                }
                _ => row.parts.push(Part { columns: here, style }),
            }
        } else {
            row.text.push(' ');
            let is_wide = cell.flags.contains(Flags::WIDE_CHAR);
            row.signs.push(Sign { column, text: sign(cell), is_wide, style });
        }
    }
    row.text.truncate(row.text.trim_end().len());
    row
}

fn style(cell: &Cell, own: &Colors) -> Style {
    let (mut front, is_dim) = ink(cell.fg, own);
    let (mut back, _) = ink(cell.bg, own);
    if cell.flags.contains(Flags::INVERSE) {
        std::mem::swap(&mut front, &mut back);
    }
    Style {
        ink: front,
        back,
        is_bold: cell.flags.contains(Flags::BOLD),
        is_italic: cell.flags.contains(Flags::ITALIC),
        is_dim: is_dim || cell.flags.contains(Flags::DIM),
    }
}

/// A colour, and whether it is the faint one of its name. A program can have changed any of them.
fn ink(color: Color, own: &Colors) -> (Ink, bool) {
    let changed = |at: usize| own[at].map(|it| Ink::Own([it.r, it.g, it.b]));
    match color {
        Color::Spec(it) => (Ink::Own([it.r, it.g, it.b]), false),
        Color::Indexed(at) => (changed(at.into()).unwrap_or_else(|| indexed(at)), false),
        Color::Named(name) => {
            let is_dim = name as usize >= NamedColor::DimBlack as usize
                && name != NamedColor::BrightForeground;
            let name = if is_dim { name.to_bright() } else { name };
            let plain = match name {
                NamedColor::Background => Ink::Page,
                name if (name as usize) < 16 => Ink::Tint(name as u8),
                _ => Ink::Text,
            };
            (changed(name as usize).unwrap_or(plain), is_dim)
        }
    }
}

/// One of the 256 that every terminal has: those of the theme, a cube of colours, and greys.
pub(super) fn indexed(at: u8) -> Ink {
    match at {
        0..16 => Ink::Tint(at),
        16..232 => {
            let part = |of: u8| {
                let step = (at - 16) / of % 6;
                if step == 0 { 0 } else { 55 + step * 40 }
            };
            Ink::Own([part(36), part(6), part(1)])
        }
        232.. => Ink::Own([8 + (at - 232) * 10; 3]),
    }
}
