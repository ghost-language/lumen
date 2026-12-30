//! What is over the text while something is looked for: the words, what is written instead of
//! them, and how many there are. Going to a line has a small card on it.

use rune::{El, Key, KeyEvent, TextEdit, Transition, Tx, col, el, row, text};
use rune_kit::TextInput;

use super::sprite::toggle;
use crate::app::App;
use crate::finding::Found;
use crate::icons;
use crate::parts::Off;
use crate::parts::line as words;
use crate::text_act::TextAct;
use crate::theme::*;

/// How wide a field is at most, and how tall.
const WIDE: f32 = 420.0;
const TALL: f32 = 26.0;
/// How wide everything beside a field is.
const BESIDE: f32 = 296.0;

fn input(
    label: &'static str,
    it: &TextEdit,
    edit: impl Fn(&mut App) -> &mut TextEdit + 'static,
) -> TextInput {
    TextInput::new(it)
        .label(label)
        .placeholder(label)
        .text_style(BODY)
        .height(TALL)
        .width(None)
        .on_edit(edit)
}

pub fn bar(app: &App, found: &Found, look: &Look) -> El {
    let finding = &app.finding;
    let act = |key, act: TextAct| {
        look.icon_button(key, act.icon(), act.title(), move |app, tx| act.run(app, tx))
            .help_keys(act.keys())
            .off(found.all.is_empty())
    };
    let is_replacing = finding.is_replacing;
    let more = if is_replacing { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let name = if is_replacing { "Hide Replace" } else { "Show Replace" };
    let more = look
        .icon_button("replace-too", more, name, |app, _| {
            app.finding.is_replacing = !app.finding.is_replacing;
        })
        .w(20.0);
    let field = input("Find", &finding.words, |app| &mut app.finding.words)
        .on_change(|app: &mut App, tx: &mut Tx| app.look_for_typed(tx))
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => app.step_found(!key.mods.shift, tx),
                Key::Escape => app.end_finding(tx),
                _ => return false,
            }
            true
        })
        .build(&look.kit);
    let search = &finding.search;
    let how = row()
        .gap(1.0)
        .child(toggle(look, "case", &icons::CASE, "Match Case", search.is_exact, |it, tx| {
            it.change_search(|it| it.is_exact = !it.is_exact, tx);
        }))
        .child(toggle(
            look,
            "whole",
            &icons::WHOLE_WORD,
            "Match Whole Word",
            search.is_whole,
            |it, tx| it.change_search(|it| it.is_whole = !it.is_whole, tx),
        ))
        .child(toggle(
            look,
            "pattern",
            &icons::PATTERN,
            "Use Regular Expression",
            search.is_pattern,
            |it, tx| it.change_search(|it| it.is_pattern = !it.is_pattern, tx),
        ));
    let count = found.all.len();
    let (said, color) = match (&found.why, found.at) {
        (Some(_), _) => ("Can't read this regular expression".to_owned(), look.red.ink),
        _ if search.words.is_empty() => (String::new(), look.muted),
        _ if count == 0 => ("No results".to_owned(), look.red.ink),
        (_, Some(at)) => (format!("{} of {count}", at + 1), look.muted),
        _ => (format!("{count} found"), look.muted),
    };
    let said = row()
        .key("count")
        .role("status")
        .w(76.0)
        .px(4.0)
        .child(words(&said, SMALL, color))
        .help(found.why.clone().unwrap_or_default());
    let is_within = finding.within.is_some();
    let can_within = is_within || app.text().is_some_and(|it| it.edit.anchor != it.edit.focus);
    let first = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(more)
        .child(el().grow(1.0).w(0.0).max_w(WIDE).child(field.key("find-words")))
        .child(
            row()
                .key("looking")
                .gap(4.0)
                .w(BESIDE)
                .items_center()
                .child(how)
                .child(said)
                .child(act("last-found", TextAct::Last))
                .child(act("next-found", TextAct::Next))
                .child(
                    toggle(
                        look,
                        "within",
                        &icons::WITHIN,
                        "Find in Selection",
                        is_within,
                        |it, tx| {
                            it.turn_within(tx);
                        },
                    )
                    .off(!can_within),
                )
                .child(look.icon_button("close-find", &icons::CLOSE, "Close", |app, tx| {
                    app.end_finding(tx);
                })),
        );
    let second = is_replacing.then(|| {
        let field = input("Replace with", &finding.with, |it| &mut it.finding.with)
            .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
                match key.key {
                    Key::Enter => app.replace_found(key.mods.alt, tx),
                    Key::Escape => app.end_finding(tx),
                    _ => return false,
                }
                true
            })
            .build(&look.kit);
        let button = |key, image, label: &str, is_all| {
            look.icon_button(key, image, label, move |app, tx| app.replace_found(is_all, tx))
                .off(count == 0)
        };
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .child(el().w(20.0))
            .child(el().grow(1.0).w(0.0).max_w(WIDE).child(field.key("replace-words")))
            .child(
                // As wide as what is beside the field over it.
                row()
                    .key("replacing")
                    .gap(4.0)
                    .w(BESIDE)
                    .child(button("replace-one", &icons::REPLACE, "Replace", false))
                    .child(button("replace-all", &icons::REPLACE_ALL, "Replace All", true)),
            )
    });
    // It is over the text and not on it, so that it hides nothing.
    col()
        .key("finding")
        .role("search")
        .label("Find")
        .w_full()
        .px(6.0)
        .py(5.0)
        .gap(5.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(first)
        .children(second)
}

/// The field for the number of a line.
pub fn line(app: &App, count: usize, look: &Look) -> Option<El> {
    let typed = app.finding.line.as_ref()?;
    let field = TextInput::new(typed)
        .label("Line")
        .text_style(BODY)
        .height(TALL)
        .width(None)
        .on_edit_opt(|app: &mut App| app.finding.line.as_mut())
        .on_change(|app: &mut App, tx: &mut Tx| app.go_to_typed_line(tx))
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => app.go_to_typed_line(tx),
                Key::Escape => {}
                _ => return false,
            }
            app.finding.line = None;
            app.write_here(tx);
            true
        })
        .build(&look.kit);
    let it = row()
        .key("to-line")
        .transition(Transition::none())
        .role("dialog")
        .label("Go to Line")
        .pin(None, Some(8.0), Some(110.0), None)
        .h(TALL + 14.0)
        .pl(12.0)
        .pr(12.0)
        .gap(8.0)
        .items_center()
        .child(text("Line").font(BODY).color(look.ink))
        .child(el().w(90.0).child(field.key("line-field")))
        .child(text(format!("of {count}")).font(SMALL).color(look.muted));
    Some(look.float().into_iter().fold(look.raise(it, BLOCK), El::box_shadow))
}
