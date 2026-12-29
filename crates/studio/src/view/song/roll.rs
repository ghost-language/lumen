//! The notes of a pattern. Across is when, up is how high, and how strong the colour of a note
//! is says how hard it is struck. Drums have a row each.

use std::collections::BTreeSet;

use lumen::synth::{BAR, BEAT, Note};
use rune::{Color, Cursor, Cx, Drag, El, Phase, PointerButton, Shape, Tx, el, text};
use rune_kit::MenuItem;

use super::knob::TINY;
use super::screen::{Pen, mixed};
use super::{color_of, popup, small_button, toggle};
use crate::app::App;
use crate::camera::View;
use crate::icons;
use crate::song::{SongEditor, is_black};
use crate::theme::*;
use crate::timeline::Frame;
use crate::view::viewport::{self, Sight};

/// How wide the keys are at the left, and how tall what is over and under the notes is.
const KEYS: f32 = 58.0;
const KEYS_OF_DRUMS: f32 = 92.0;
const RULER: f32 = 20.0;
const TOUCH: f32 = 46.0;
/// How near the end of a note it is made longer.
const EDGE: f32 = 6.0;

/// How far apart notes can be put.
const SNAPS: &[(&str, u32)] = &[
    ("Off", 0),
    ("1/4", BEAT),
    ("1/8", BEAT / 2),
    ("1/8 T", BEAT / 3),
    ("1/16", BEAT / 4),
    ("1/16 T", BEAT / 6),
    ("1/32", BEAT / 8),
];

/// What the pointer holds.
#[derive(Clone, Debug, Default)]
pub enum Held {
    #[default]
    Nothing,
    /// A key at the side.
    Key(u8),
    /// Where it plays.
    Place,
    /// Notes, with all as they were, and the tick and the row where they were taken.
    Notes { all: Vec<Note>, from: (i64, i64), is_moved: bool },
    /// The end of notes.
    Ends { all: Vec<Note>, from: i64 },
    /// A frame, with those that were chosen before.
    Frame { from: [f32; 2], to: [f32; 2], before: BTreeSet<(u32, u8)> },
    /// How hard they are struck.
    Touch,
}

fn side(editor: &SongEditor) -> f32 {
    if editor.pads().is_some() { KEYS_OF_DRUMS } else { KEYS }
}

fn row_tall(editor: &SongEditor) -> f32 {
    if editor.pads().is_some() { 24.0 } else { 14.0 }
}

/// The buttons over the notes.
pub fn tools(app: &App, editor: &SongEditor, look: &Look, layer: &mut Vec<El>) -> Vec<El> {
    let art = &app.song_art;
    let snap = SNAPS.iter().find(|it| it.1 == art.snap).map_or("", |it| it.0);
    let mut snaps = popup(app, "snap".to_owned(), small_button(snap, "Snap to", look));
    for (name, ticks) in SNAPS {
        snaps = snaps.item(MenuItem::new(*name).checked(*ticks == art.snap).on_select(
            |app: &mut App| {
                app.song_art.popup = None;
                app.song_art.snap = *ticks;
            },
        ));
    }
    let bar = BAR;
    let length = editor.pattern().map_or(BAR, |it| it.length);
    let bars = |count: u32| format!("{count} {}", if count == 1 { "bar" } else { "bars" });
    let written = bars(length.div_ceil(bar));
    let mut lengths = popup(app, "length".to_owned(), small_button(&written, "Length", look));
    for count in [1, 2, 4, 8, 16] {
        lengths =
            lengths.item(MenuItem::new(bars(count)).checked(length == count * bar).on_select(
                move |app: &mut App| {
                    app.song_art.popup = None;
                    app.change_song(|it| it.set_length(count * bar));
                },
            ));
    }
    let mut all = Vec::new();
    if let Some(track) = editor.track() {
        let name = |at: usize| match track.patterns.get(at) {
            Some(it) if !it.name.is_empty() => it.name.clone(),
            _ => format!("Pattern {}", at + 1),
        };
        let trigger = small_button(&name(editor.pattern), "Pattern", look);
        let mut menu = popup(app, "pattern".to_owned(), trigger);
        for at in 0..track.patterns.len() {
            menu = menu.item(MenuItem::new(name(at)).checked(at == editor.pattern).on_select(
                move |app: &mut App| {
                    app.song_art.popup = None;
                    app.change_song(|it| it.choose_pattern(at));
                },
            ));
        }
        menu = menu.separator().item(
            MenuItem::new("Duplicate Pattern").icon(&icons::COPY).on_select(|app: &mut App| {
                app.song_art.popup = None;
                app.change_song(SongEditor::copy_pattern);
            }),
        );
        all.push(menu.build(&look.kit, layer));
    }
    all.push(lengths.build(&look.kit, layer));
    all.push(snaps.build(&look.kit, layer));
    all.push(toggle(look, "tumble", &icons::RANDOM, "Randomize Notes", false, |it| {
        it.tumble();
    }));
    all
}

/// What is drawn of the notes, all of its own.
struct Picture {
    rows: Vec<Row>,
    notes: Vec<(Note, bool)>,
    others: Vec<Note>,
    at: [f32; 2],
    size: [f32; 2],
    side: f32,
    length: u32,
    bar: u32,
    snap: u32,
    here: Option<f32>,
    sounding: u128,
    color: Color,
    frame: Option<[f32; 4]>,
    is_drums: bool,
    ink: [Color; 6],
    is_dark: bool,
}

struct Row {
    key: u8,
    is_black: bool,
    is_in: bool,
}

pub fn roll(app: &App, editor: &SongEditor, look: &Look, cx: &Cx<App>) -> El {
    let song = editor.song();
    let rows = editor.rows();
    let is_drums = editor.pads().is_some();
    let Some(pattern) = editor.pattern() else {
        return el().key("roll").w_full().grow(1.0).min_h(0.0).child(look.empty(
            &icons::GRID,
            "No pattern selected",
            "Double-click a track to create a pattern.",
        ));
    };
    let color = editor.track().map_or(look.soft, |it| color_of(it.color));
    let seen = &editor.desk.seen;
    let track = editor.track();
    let here = seen.is_playing.then(|| {
        let (_, _, place) =
            track?.playing(seen.tick as u32).filter(|it| it.0.pattern == editor.pattern)?;
        Some(place as f32 + seen.tick.fract() as f32)
    });
    let (at, size, side) = (editor.roll.at, [editor.roll.size, row_tall(editor)], side(editor));
    if let Some(room) = cx.layout_size_in(&app.tabs.scope(), "roll") {
        // A few rows always stay in sight.
        let down = rows.len() as f32 - 4.0;
        editor.roll.set_frame(Frame {
            room,
            side,
            long: pattern.length as f32,
            down,
            tall: size[1],
        });
    }
    let frame = match &editor.held_notes {
        Held::Frame { from, to, .. } => Some([
            from[0].min(to[0]),
            from[1].min(to[1]),
            (from[0] - to[0]).abs(),
            (from[1] - to[1]).abs(),
        ]),
        _ => None,
    };
    let picture = Picture {
        rows: rows
            .iter()
            .map(|(key, _)| Row {
                key: *key,
                is_black: is_black(*key),
                is_in: song.is_in_scale(*key),
            })
            .collect(),
        notes: pattern
            .notes
            .iter()
            .map(|it| (*it, editor.notes.contains(&(it.at, it.key))))
            .collect(),
        others: if is_drums { Vec::new() } else { editor.others() },
        at,
        size,
        side,
        length: pattern.length,
        bar: BAR,
        snap: app.song_art.snap,
        here: here.flatten(),
        sounding: seen.keys.get(editor.track).copied().unwrap_or(0),
        color,
        frame,
        is_drums,
        ink: [look.ink, look.line, look.edge, look.hover, look.page, look.muted],
        is_dark: look.is_dark,
    };
    // The names of the rows are letters, and those are not a shape's.
    let names = rows.iter().enumerate().filter_map(|(row, (key, name))| {
        let y = RULER + (row as f32 - at[1]) * size[1];
        let is_named = is_drums || key % 12 == 0;
        if !is_named || y < RULER - 2.0 {
            return None;
        }
        let ink = if is_drums { look.soft } else { Color::srgb(0x77777f) };
        let x = if is_drums { 10.0 } else { side - 24.0 };
        let name = text(name.clone()).font(TINY).color(ink).max_w(side - x - 2.0).truncate();
        Some(name.absolute(x, y + (size[1] - 12.0) / 2.0))
    });
    let bar = BAR;
    let marks = (0..pattern.length.div_ceil(bar)).filter_map(|it| {
        let x = side + ((it * bar) as f32 - at[0]) * size[0];
        let mark = text(format!("{}", it + 1)).font(TINY).color(look.muted);
        (x >= side).then(|| mark.absolute(x + 5.0, 4.0))
    });
    let names =
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(TOUCH)).clip_rounded(0.0).children(names);
    let is_held = editor.roll.is_held();
    let roll = el()
        .key("roll")
        .role("grid")
        .label("Piano roll")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .cursor(if is_held { Cursor::Grabbing } else { Cursor::Default })
        .pointer_buttons([PointerButton::Middle])
        .shape_with(move |size, _| draw(&picture, size))
        .on_drag(drag)
        .child(names)
        .children(marks);
    viewport::listen(roll, app, Sight::Notes)
}

fn draw(it: &Picture, [w, h]: [f32; 2]) -> Shape {
    let [ink, line, edge, hover, page, muted] = it.ink;
    let body = h - TOUCH;
    let tall = it.size[1];
    let x_of = |tick: f32| it.side + (tick - it.at[0]) * it.size[0];
    let y_of = |row: f32| RULER + (row - it.at[1]) * tall;
    let row_of = |key: u8| it.rows.iter().position(|row| row.key == key);
    let mut pen = Pen::new([w, h]);
    for (at, row) in it.rows.iter().enumerate() {
        let y = y_of(at as f32);
        if y + tall < RULER || y > body {
            continue;
        }
        let is_dim = if it.is_drums { at % 2 == 1 } else { !row.is_in };
        if is_dim {
            pen = pen.rect([it.side, y, w - it.side, tall], hover);
        }
        let color = if !it.is_drums && row.key.is_multiple_of(12) { edge } else { line };
        pen = pen.rect([it.side, y + tall - 0.5, w - it.side, 0.5], color);
    }
    let end = x_of(it.length as f32);
    let step = if it.snap == 0 { BEAT / 4 } else { it.snap };
    let step = if step as f32 * it.size[0] < 7.0 { BEAT } else { step };
    let mut tick = (it.at[0].max(0.0) as u32 / step) * step;
    while x_of(tick as f32) < w.min(end) {
        let x = x_of(tick as f32);
        if x >= it.side {
            let color = if tick.is_multiple_of(it.bar) {
                edge
            } else if tick.is_multiple_of(BEAT) {
                line
            } else {
                line.alpha(0.03)
            };
            pen = pen.rect([x, RULER, 1.0, h - RULER], color);
        }
        tick += step;
    }
    // What is played beside it, in grey.
    for note in &it.others {
        let Some(row) = row_of(note.key) else { continue };
        let (x, y) = (x_of(note.at as f32), y_of(row as f32));
        let wide = note.length as f32 * it.size[0];
        if x + wide > it.side && y + tall > RULER && y < body {
            let from = x.max(it.side);
            pen = pen.block(
                [from, y + 1.5, (x + wide - from - 1.0).max(2.0), tall - 3.0],
                3.0,
                muted.alpha(0.16),
            );
        }
    }
    for (note, is_chosen) in &it.notes {
        let Some(row) = row_of(note.key) else { continue };
        let (x, y) = (x_of(note.at as f32), y_of(row as f32));
        let wide = (note.length as f32 * it.size[0] - 1.0).max(3.0);
        let color = it.color;
        let is_heard =
            it.here.is_some_and(|here| here >= note.at as f32 && here < note.end() as f32)
                && it.sounding >> note.key & 1 == 1;
        // How hard it is struck, under it.
        let high = note.touch * (TOUCH - 10.0);
        if x >= it.side - 2.0 && x < w {
            let color = if *is_chosen { ink } else { color };
            pen = pen.rect([x, h - 3.0 - high, 2.0, high], color.alpha(0.75)).dot(
                [x + 1.0, h - 3.0 - high],
                3.2,
                color,
            );
        }
        if x + wide < it.side || y + tall < RULER || y > body {
            continue;
        }
        let from = x.max(it.side);
        let rect = [from, y + 1.0, (x + wide - from).max(2.0), tall - 2.0];
        let fill = mixed(color, page, 0.62 * (1.0 - note.touch));
        let bright = if it.is_dark { 0.55 } else { 0.35 };
        let fill = if is_heard { mixed(fill, ink, bright) } else { fill };
        pen = pen.block(rect, 3.0, fill);
        if note.slides {
            pen = pen.straight([from, y + tall], [from - 6.0, y + tall + 4.0], 2.0, color);
        }
        if *is_chosen {
            pen.shape = pen.shape.rounded_rect(rect, 3.0, ink.alpha(0.18));
            pen = outline(pen, rect, 1.5, ink);
        }
    }
    if end < w {
        pen = pen.rect([end.max(it.side), RULER, w - end, h - RULER], page.alpha(0.6));
        pen = pen.rect([end.max(it.side), RULER, w - end, h - RULER], hover);
    }
    // What is over and under the notes.
    pen = pen.rect([0.0, 0.0, w, RULER], page).rect([0.0, RULER - 1.0, w, 1.0], edge);
    pen = pen.rect([0.0, body, w, 1.0], edge);
    if let Some([x, y, wide, high]) = it.frame {
        pen = pen.rect([x, y, wide, high], ink.alpha(0.07));
        pen = outline(pen, [x, y, wide, high], 1.0, ink.alpha(0.7));
    }
    // The keys.
    pen = pen.rect([0.0, RULER, it.side, h - RULER], page);
    for (at, row) in it.rows.iter().enumerate() {
        let y = y_of(at as f32);
        if y + tall < RULER || y > body {
            continue;
        }
        let top = y.max(RULER);
        let high = (y + tall).min(body) - top;
        let is_heard = it.sounding >> row.key & 1 == 1;
        if it.is_drums {
            if is_heard {
                pen = pen.rect([0.0, top, 3.0, high], it.color);
                pen = pen.rect([3.0, top, it.side - 3.0, high], it.color.alpha(0.18));
            }
        } else {
            let white = Color::srgb(if it.is_dark { 0xd5d5da } else { 0xffffff });
            let black = Color::srgb(if it.is_dark { 0x1c1c20 } else { 0x3a3a40 });
            pen = pen.rect([0.0, top, it.side - 1.0, high], white);
            if !row.is_black && [0, 5].contains(&(row.key % 12)) {
                pen = pen
                    .rect([0.0, (y + tall - 0.5).min(body), it.side, 0.7], Color::BLACK.alpha(0.3));
            }
            if row.is_black {
                pen = pen.rect([0.0, top, it.side * 0.6, high], black);
            }
            if is_heard {
                let wide = if row.is_black { it.side * 0.6 } else { it.side - 1.0 };
                pen = pen.rect([0.0, top, wide, high], it.color);
            }
        }
    }
    pen = pen.rect([it.side - 1.0, RULER, 1.0, h - RULER], edge);
    if let Some(here) = it.here {
        let x = x_of(here);
        if x >= it.side {
            pen = pen.rect([x - 3.0, RULER, 7.0, h - RULER], ink.alpha(0.06));
            pen = pen.rect([x, 6.0, 1.5, h - 6.0], ink);
            pen = pen.dot([x + 0.75, 8.0], 3.5, ink);
        }
    }
    pen.shape
}

/// A frame around something.
pub fn outline(pen: Pen, [x, y, w, h]: [f32; 4], width: f32, color: Color) -> Pen {
    pen.rect([x, y, w, width], color)
        .rect([x, y + h - width, w, width], color)
        .rect([x, y, width, h], color)
        .rect([x + w - width, y, width, h], color)
}

/// To where notes go, at a tick.
fn snapped(tick: f32, snap: u32, is_round: bool) -> u32 {
    if snap == 0 {
        return tick.max(0.0).round() as u32;
    }
    let steps = tick.max(0.0) / snap as f32;
    (if is_round { steps.round() } else { steps.floor() }) as u32 * snap
}

fn drag(app: &mut App, drag: &mut Drag, tx: &mut Tx) {
    if viewport::pan(app, Sight::Notes, drag, tx) {
        return;
    }
    let mods = tx.mods();
    let art = &app.song_art;
    let snap = if mods.alt { 0 } else { art.snap };
    let length = art.length;
    let Some(editor) = app.song_mut() else { return };
    let (side, tall) = (side(editor), row_tall(editor));
    let rows: Vec<u8> = editor.rows().into_iter().map(|it| it.0).collect();
    let (at, size) = (editor.roll.at, editor.roll.size);
    let tick = at[0] + (drag.x - side) / size;
    let row = ((drag.y - RULER) / tall + at[1]).floor() as i64;
    let key = usize::try_from(row).ok().and_then(|row| rows.get(row)).copied();
    let is_touch = drag.y > drag.h - TOUCH;
    if drag.phase == Phase::Down {
        editor.document.settle();
        if drag.x < side && drag.y > RULER {
            if let Some(key) = key {
                editor.pad = editor
                    .pads()
                    .and_then(|it| it.iter().position(|pad| pad.key == key))
                    .unwrap_or(editor.pad);
                editor.desk.press(editor.track, key, 0.8);
                editor.held_notes = Held::Key(key);
            }
            return;
        }
        if drag.y < RULER {
            editor.held_notes = Held::Place;
        } else if is_touch {
            editor.held_notes = Held::Touch;
        } else {
            let Some(pattern) = editor.pattern() else { return };
            let all = pattern.notes.clone();
            let found = key.and_then(|key| {
                all.iter()
                    .rev()
                    .find(|it| {
                        it.key == key && it.at as f32 <= tick && tick < it.end() as f32 + 1.0 / size
                    })
                    .copied()
            });
            if let Some(note) = found {
                let name = (note.at, note.key);
                if drag.clicks >= 2 && !mods.shift {
                    editor.notes = BTreeSet::from([name]);
                    editor.held_notes = Held::Nothing;
                    editor.delete_notes();
                    return;
                }
                if mods.shift {
                    if !editor.notes.remove(&name) {
                        editor.notes.insert(name);
                    }
                } else if !editor.notes.contains(&name) {
                    editor.notes = BTreeSet::from([name]);
                }
                editor.strike(note.key);
                let end = side + (note.end() as f32 - at[0]) * size;
                let is_end = end - drag.x < EDGE.min((note.length as f32 * size) / 3.0);
                editor.held_notes = if is_end {
                    Held::Ends { all, from: tick as i64 }
                } else {
                    Held::Notes { all, from: (tick as i64, row), is_moved: false }
                };
            } else if !mods.shift {
                let Some(key) = key else { return };
                let is_drum = editor.pads().is_some();
                let at = snapped(tick, snap, false);
                if at >= editor.pattern().map_or(0, |it| it.length) {
                    return;
                }
                let long = if is_drum && snap > 0 { snap } else { length.max(1) };
                editor.change_notes("Write a note", true, |it| {
                    it.notes.push(Note::new(at, long, key))
                });
                editor.notes = BTreeSet::from([(at, key)]);
                editor.strike(key);
                let all = editor.pattern().map(|it| it.notes.clone()).unwrap_or_default();
                editor.held_notes = Held::Ends { all, from: (at + long) as i64 };
            } else {
                let before = if mods.shift { editor.notes.clone() } else { BTreeSet::new() };
                editor.notes.clone_from(&before);
                let from = [drag.x, drag.y];
                editor.held_notes = Held::Frame { from, to: from, before };
            }
            return;
        }
    }
    let mut held = std::mem::take(&mut editor.held_notes);
    let mut made = None;
    match &mut held {
        Held::Nothing => {}
        Held::Key(before) => {
            if drag.phase == Phase::Up {
                editor.desk.lift(editor.track, *before);
            } else if let Some(key) = key.filter(|key| key != before) {
                editor.desk.lift(editor.track, *before);
                editor.desk.press(editor.track, key, 0.8);
                *before = key;
            }
        }
        Held::Place => editor.go_to_in_pattern(tick),
        Held::Touch => {
            let touch = ((drag.h - 3.0 - drag.y) / (TOUCH - 10.0)).clamp(0.02, 1.0);
            // A little before where it begins, and the first part of it.
            let near = |note: &Note| {
                let gone = (tick - note.at as f32) * size;
                gone > -5.0 && gone < (note.length as f32 * size).clamp(5.0, 20.0)
            };
            let chosen = editor.notes.clone();
            editor.change_notes("Velocity", true, |pattern| {
                for note in &mut pattern.notes {
                    if near(note) && (chosen.is_empty() || chosen.contains(&(note.at, note.key))) {
                        note.touch = touch;
                    }
                }
            });
        }
        Held::Notes { all, from, is_moved } => {
            let by = (tick as i64 - from.0) as f32;
            let by = if snap == 0 {
                by as i64
            } else {
                (by / snap as f32).round() as i64 * i64::from(snap)
            };
            let down = row - from.1;
            if *is_moved || by != 0 || down != 0 {
                *is_moved = true;
                editor.move_from(all, by, down, &rows);
            }
        }
        Held::Ends { all, from } => {
            let to = snapped(tick, snap, true) as i64;
            made = editor.stretch_from(all, to - snapped(*from as f32, snap, true) as i64, snap);
        }
        Held::Frame { from, to, before } => {
            *to = [drag.x, drag.y.min(drag.h - TOUCH)];
            let ticks = [from[0].min(to[0]), from[0].max(to[0])].map(|x| at[0] + (x - side) / size);
            let lines =
                [from[1].min(to[1]), from[1].max(to[1])].map(|y| (y - RULER) / tall + at[1]);
            let mut chosen = before.clone();
            for note in editor.pattern().iter().flat_map(|it| &it.notes) {
                let Some(row) = rows.iter().position(|it| *it == note.key) else { continue };
                let row = row as f32;
                let is_in = (note.at as f32) < ticks[1] && note.end() as f32 > ticks[0];
                if is_in && row < lines[1] && row + 1.0 > lines[0] {
                    chosen.insert((note.at, note.key));
                }
            }
            editor.notes = chosen;
        }
    }
    if drag.phase == Phase::Up {
        editor.settle();
    } else {
        editor.held_notes = held;
    }
    if let Some(length) = made {
        app.song_art.length = length;
    }
}
