//! A report of something that went wrong, drawn as Ghost draws it on a terminal: the badge, the
//! code in its colours with what each value was under it, what would put it right, and the
//! calls that led there.

use rune::{Color, Cursor, El, Shape, Span, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::ScrollBar;
use studio_core::print::{Call, CodeRow, Hue, Paint, Painted, Part, Place, Report};

use crate::app::App;
use crate::icons;
use crate::theme::*;

/// How tall a row of marks is that has only the lines down from the values.
const STEMS: f32 = 6.0;
/// How tall what a value was is at least, and how far its words are in.
const LABEL: f32 = 20.0;
const PAD: f32 = 6.0;

/// The colour that a piece is to have.
pub fn color(paint: Paint, base: Color, look: &Look) -> Color {
    match paint.hue {
        Some(Hue::Red) => look.red.ink,
        Some(Hue::Green) => look.green.ink,
        Some(Hue::Yellow) => look.amber.ink,
        Some(Hue::Blue) => look.blue.ink,
        Some(Hue::Purple) => look.purple.ink,
        Some(Hue::Cyan) => look.cyan.ink,
        None if paint.is_dim => look.muted,
        None => base,
    }
}

/// The same, with what is behind it.
fn tint(paint: Paint, look: &Look) -> Tint {
    match paint.hue {
        Some(Hue::Red) => look.red,
        Some(Hue::Green) => look.green,
        Some(Hue::Yellow) => look.amber,
        Some(Hue::Blue) => look.blue,
        Some(Hue::Purple) => look.purple,
        Some(Hue::Cyan) => look.cyan,
        None => Tint { ink: look.soft, back: look.block },
    }
}

/// How a letter looks.
fn paint_at(line: &Painted, byte: usize) -> Paint {
    let part = line.parts.iter().find(|(range, _)| range.contains(&byte));
    part.map(|(_, paint)| *paint).unwrap_or_default()
}

/// Some code, or anything else whose letters are to stand under each other.
pub fn code(line: &Painted, base: Color, look: &Look) -> El {
    let part = |(range, paint): &(std::ops::Range<usize>, Paint)| {
        Span::new(range.start, range.end).color(color(*paint, base, look))
    };
    text(line.words.clone())
        .font(look.output)
        .color(base)
        .spans(line.parts.iter().map(part).collect::<Vec<Span>>())
}

/// A sentence. The code in it is what has a colour of its own.
fn sentence(line: &Painted, style: TextStyle, base: Color, look: &Look) -> El {
    let part = |(range, paint): &(std::ops::Range<usize>, Paint)| {
        let span = Span::new(range.start, range.end).color(color(*paint, base, look));
        match paint.hue {
            Some(Hue::Red | Hue::Cyan) => span.mono().size(style.size * 0.94),
            _ => span,
        }
    };
    text(line.words.clone())
        .font(style)
        .color(base)
        .spans(line.parts.iter().map(part).collect::<Vec<Span>>())
        .selectable(true)
        .wrap()
}

/// A place in the program, which is a link to it.
fn link(place: &Place, words: String, style: TextStyle, look: &Look) -> El {
    let place = place.clone();
    row()
        .key(format!("go {}:{}", place.path, place.line))
        .role("link")
        .label(format!("Go to {}:{}", place.path, place.line))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .px(4.0)
        .mx(-4.0)
        .radius(4.0)
        .hover(look.blue.back)
        .child(text(words).font(style).color(look.blue.ink))
        .on_press(move |app: &mut App, tx: &mut Tx| app.go_to(&place, tx))
}

fn whole(place: &Place) -> String {
    format!("{}:{}", place.path, place.line)
}

/// A report that a game has printed, whose number is `at`.
pub fn report(at: usize, report: &Report, has_chat: bool, look: &Look) -> El {
    let copy = move |app: &App| app.report_text(at);
    let card = card(report, look, copy, has_chat, None);
    col().w_full().px(10.0).py(5.0).child(look.raise(card, BLOCK))
}

/// What is on the card of a report. `words` answers it as text, to be copied, and `close` is
/// what closes it, if anything does. A model can be asked to fix it if there is one.
pub fn card(
    report: &Report,
    look: &Look,
    words: impl Fn(&App) -> Option<String> + Clone + 'static,
    has_chat: bool,
    close: Option<El>,
) -> El {
    let badge = row()
        .h(20.0)
        .px(7.0)
        .radius(5.0)
        .items_center()
        .fill(look.red.ink)
        .child(text(report.badge.clone()).font(BADGE).color(look.page));
    let title = TextStyle { size: 14.0, ..TITLE };
    let asked = words.clone();
    let fix = has_chat.then(|| {
        look.icon_button("fix-in-chat", &icons::CHAT, "Fix in Chat", move |app, tx| {
            if let Some(words) = asked(app) {
                app.fix_in_chat(words, tx);
            }
        })
    });
    let copy = look.icon_button("copy-report", &icons::COPY, "Copy Error", move |app, tx| {
        if let Some(words) = words(app) {
            tx.copy(words);
        }
    });
    let message = sentence(&report.message, title, look.ink, look).key("message").w_full();
    let heading = row()
        .w_full()
        .gap(10.0)
        .items_start()
        .child(badge)
        .child(col().grow(1.0).w(0.0).child(message))
        .child(row().h(20.0).items_center().children(fix).child(copy).children(close));
    let parts = report.parts.iter().enumerate().map(|(at, it)| part(it, look).key(at.to_string()));
    col()
        .role("alert")
        .label(format!("{}: {}", report.badge, report.message.words))
        .w_full()
        .padding(14.0)
        .gap(12.0)
        .child(heading)
        .children(parts)
}

fn part(part: &Part, look: &Look) -> El {
    match part {
        Part::Code { place, rows } => code_block(place.as_ref(), rows, look),
        Part::Advice { word, words, fix } => advice(word, words, fix.as_deref(), look),
        Part::Calls(calls) => col()
            .w_full()
            .gap(3.0)
            .child(text("Called from").font(SMALL).color(look.muted).pb(2.0))
            .children(calls.iter().enumerate().map(|(at, it)| {
                let widest = calls.iter().map(|it| it.words.words.chars().count()).max();
                // The places stand under each other, unless a name is very long.
                let wide = widest.unwrap_or(0).min(40) as f32 * look.letter();
                call(it, wide, look).key(at.to_string())
            })),
        Part::File(file) => row()
            .gap(7.0)
            .items_center()
            .child(icon(&icons::CODE, 13.0).color(look.muted).a11y_hidden())
            .child(text(file.clone()).font(SMALL).color(look.muted)),
        Part::Mistake { place, at, words, more } => {
            let dot = el().size(6.0, 6.0).radius(3.0).fill(look.red.ink).mt(7.0).a11y_hidden();
            let at = match place {
                Some(place) => link(place, at.clone(), look.output, look),
                None => text(at.clone()).font(look.output).color(look.muted),
            };
            let mut said =
                col().grow(1.0).w(0.0).child(sentence(words, BODY, look.ink, look).w_full());
            if !more.words.is_empty() {
                said = said.child(sentence(more, SMALL, look.muted, look).w_full());
            }
            let at = row().min_w(5.0 * look.letter()).child(at);
            row().w_full().gap(10.0).items_start().child(dot).child(at).child(said)
        }
        Part::Words(words) => sentence(words, BODY, look.soft, look).w_full(),
    }
}

/// A block of code with its place over it, if that is known.
fn code_block(place: Option<&Place>, rows: &[CodeRow], look: &Look) -> El {
    let numbers = rows.iter().filter_map(|row| match row {
        CodeRow::Line { number, .. } => Some(number.to_string().len()),
        _ => None,
    });
    let before = numbers.max().unwrap_or(1) as f32 * look.letter();
    let mut lines = col().grow(1.0).py(7.0);
    for (at, it) in rows.iter().enumerate() {
        let line = row().w_full().pl(12.0).pr(14.0).gap(14.0);
        let (number, words, line) = match it {
            CodeRow::Line { number, is_culprit, code: words } => {
                let color = if *is_culprit { look.red.ink } else { look.faint };
                let number = text(number.to_string()).font(look.output).color(color);
                let line = line.h(look.output.line_height);
                let line = if *is_culprit { line.fill(look.red.back.alpha(0.55)) } else { line };
                // What is marked is in a box, which the marks under it say the places of.
                let boxes = match rows.get(at + 1) {
                    Some(CodeRow::Marks(marks)) => boxes(marks, look),
                    _ => Vec::new(),
                };
                let words = code(words, look.ink, look).selectable(true);
                (number, el().children(boxes).child(words), line)
            }
            CodeRow::Marks(words) => {
                let (tall, marks) = marks(words, look);
                (el(), marks, line.h(tall))
            }
            CodeRow::Gap => (
                text("⋮").font(look.output).color(look.faint),
                el(),
                line.h(look.output.line_height),
            ),
        };
        let number = row().w(before).justify_end().child(number.a11y_hidden());
        lines = lines.child(line.key(at.to_string()).child(number).child(words));
    }
    let mut block = col().w_full().radius(CONTROL).border(1.0, look.line).clip_rounded(CONTROL);
    if let Some(place) = place {
        block = block.child(
            row()
                .w_full()
                .h(30.0)
                .px(12.0)
                .gap(7.0)
                .items_center()
                .fill(look.hover)
                .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
                .child(icon(&icons::CODE, 13.0).color(look.muted).a11y_hidden())
                .child(link(place, whole(place), SMALL, look)),
        );
    }
    block.child(
        row()
            .key("rows")
            .w_full()
            .fill(look.page)
            .scroll_x()
            .child(lines)
            .scroll_bar_styled(look.bar().horizontal()),
    )
}

/// The boxes around what a row of marks is under.
fn boxes(marks: &Painted, look: &Look) -> Vec<El> {
    let mut boxes = Vec::new();
    let letter_wide = look.letter();
    let mut letters = marks.words.char_indices().enumerate().peekable();
    let is_under = |letter: char| ['~', '─', '┬'].contains(&letter);
    while let Some((at, (byte, letter))) = letters.next() {
        if !is_under(letter) {
            continue;
        }
        let mut wide = 1;
        while letters.next_if(|(_, (_, letter))| is_under(*letter)).is_some() {
            wide += 1;
        }
        let tint = tint(paint_at(marks, byte), look);
        boxes.push(
            el().absolute(at as f32 * letter_wide - 2.0, 1.0)
                .size(wide as f32 * letter_wide + 4.0, look.output.line_height - 2.0)
                .radius(4.0)
                .fill(tint.back)
                .border(1.0, tint.ink.alpha(0.55))
                .a11y_hidden(),
        );
    }
    boxes
}

/// What is under a line of code: lines from its values to what they were. Ghost makes these of
/// letters, and here they are drawn, so that they join. With them goes how tall the row is.
fn marks(line: &Painted, look: &Look) -> (f32, El) {
    let has_labels = line.words.contains(['╰', '╯']);
    let has_stems = line.words.contains(['│', '┬']);
    let label_tall = look.output.line_height.max(LABEL);
    let letter_wide = look.letter();
    let tall = match (has_labels, has_stems) {
        (true, _) => label_tall + 5.0,
        (false, true) => STEMS,
        (false, false) => 2.0,
    };
    let low = tall - label_tall / 2.0;
    let mut shape = Shape::new();
    let mut labels = Vec::new();
    let mut letters = line.words.char_indices().enumerate().peekable();
    let mut wide = 0.0_f32;
    while let Some((at, (byte, letter))) = letters.next() {
        let paint = paint_at(line, byte);
        let Tint { ink, back } = tint(paint, look);
        let edge = ink.alpha(0.55);
        let left = at as f32 * letter_wide;
        let middle = left + letter_wide / 2.0;
        match letter {
            ' ' | '~' | '─' => {}
            '│' | '┬' => shape = shape.stroke([[middle, 0.0], [middle, tall]], 1.0, edge),
            '╰' | '╯' => {
                // A quarter of a circle, to the side where the words are.
                let side = if letter == '╰' { 1.0 } else { -1.0 };
                let round = 5.0;
                let mut points = vec![[middle, 0.0], [middle, low - round]];
                points.extend((1..=8).map(|step| {
                    let turn = step as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                    [middle + side * round * (1.0 - turn.cos()), low - round + round * turn.sin()]
                }));
                points.push([middle + side * (letter_wide * 1.5 - 1.0), low]);
                shape = shape.stroke(points, 1.0, edge);
            }
            _ => {
                let mut end = byte + letter.len_utf8();
                let mut last = at;
                // Two blanks are between what a value is and the value, but no word has three.
                while let Some(&(at, (byte, letter))) = letters.peek() {
                    if "─┬│╰╯~".contains(letter) || line.words[byte..].starts_with("   ")
                    {
                        break;
                    }
                    (end, last) = (byte + letter.len_utf8(), at);
                    letters.next();
                }
                wide = wide.max((last + 4) as f32 * letter_wide);
                let words = line.words[byte..end].trim_end();
                let (kind, value) = words.split_once("  ").unwrap_or((words, ""));
                let mut label = row()
                    .absolute(left - 1.0, low - label_tall / 2.0)
                    .h(label_tall)
                    .px(PAD)
                    .gap(PAD)
                    .items_center()
                    .radius(5.0)
                    .fill(back)
                    .border(1.0, edge)
                    .child(text(kind).font(SMALL).color(ink).selectable(true));
                if !value.is_empty() {
                    let value = text(value.trim_start()).font(look.output).color(look.ink);
                    label = label.child(value.selectable(true));
                }
                labels.push(label);
            }
        }
    }
    (tall, el().w(wide).h(tall).shape(shape).children(labels))
}

fn advice(word: &str, words: &Painted, fix: Option<&str>, look: &Look) -> El {
    let bulb = row()
        .size(20.0, 20.0)
        .center()
        .radius(6.0)
        .fill(look.green.back)
        .child(icon(&icons::HELP, 13.0).color(look.green.ink))
        .a11y_hidden();
    let mut said = col().grow(1.0).w(0.0).gap(8.0);
    // "Try" goes on in the sentence, and the bulb says "Help" as well as the word does.
    let mut line = row().w_full().gap(6.0).items_start();
    if word == "Try" {
        line = line.child(text("Try").font(TITLE).color(look.green.ink));
    }
    let words = sentence(words, BODY, look.prose, look).w_full();
    said = said.child(line.child(col().grow(1.0).w(0.0).child(words)));
    if let Some(fix) = fix {
        let copied = fix.to_owned();
        let copy = look.icon_button("copy-fix", &icons::COPY, "Copy Code", move |_, tx| {
            tx.copy(copied.clone());
        });
        said = said.child(
            row()
                .w_full()
                .min_h(34.0)
                .pl(12.0)
                .pr(3.0)
                .radius(CONTROL)
                .fill(look.green.back)
                .items_center()
                .child(
                    row()
                        .key("fix-words")
                        .grow(1.0)
                        .w(0.0)
                        .scroll_x()
                        .scroll_fade(rune::ScrollFade::strength(20.0))
                        .child(
                            text(fix.to_owned())
                                .font(look.output)
                                .color(look.green.ink)
                                .selectable(true),
                        ),
                )
                .child(copy),
        );
    }
    row().w_full().gap(10.0).items_start().child(bulb).child(said)
}

fn call(call: &Call, wide: f32, look: &Look) -> El {
    let words = row().min_w(wide).child(code(&call.words, look.prose, look));
    let row = row().w_full().gap(16.0).items_center().child(words);
    match &call.place {
        Some(place) => row.child(link(place, whole(place), SMALL, look)),
        None => row,
    }
}
