//! A field with words in a panel. It is only shown until it is pressed, and then typed into.

use rune::{El, Key, KeyEvent, Tx, row};
use rune_kit::TextInput;

use crate::app::App;
use crate::parts::line;
use crate::theme::*;

/// How tall it is.
const TALL: f32 = 24.0;

/// A field that is known by a key. `set` takes what was typed.
pub fn field(
    app: &App,
    look: &Look,
    key: &str,
    label: &str,
    value: &str,
    set: impl Fn(&mut App, &str) + Clone + 'static,
) -> El {
    field_before(app, look, key, label, value, set, None)
}

/// The same for what has its name beside it: as long as it is empty, `hint` is what is in it.
pub fn field_with_hint(
    app: &App,
    look: &Look,
    key: &str,
    [name, hint]: [&str; 2],
    value: &str,
    set: impl Fn(&mut App, &str) + Clone + 'static,
) -> El {
    any_field(app, look, key, [name, hint], value, set, None)
}

/// The same with another field after it: Tab goes on to that one, which is known by its key and
/// has this in it.
pub fn field_before(
    app: &App,
    look: &Look,
    key: &str,
    label: &str,
    value: &str,
    set: impl Fn(&mut App, &str) + Clone + 'static,
    next: Option<(String, String)>,
) -> El {
    any_field(app, look, key, [label, label], value, set, next)
}

fn any_field(
    app: &App,
    look: &Look,
    key: &str,
    [label, hint]: [&str; 2],
    value: &str,
    set: impl Fn(&mut App, &str) + Clone + 'static,
    next: Option<(String, String)>,
) -> El {
    if app.art.typing.as_deref() != Some(key) {
        let words = if value.is_empty() {
            line(hint, SMALL, look.muted)
        } else {
            line(value, SMALL, look.ink)
        };
        // The name can be read there until something is typed, if it isn't beside it.
        let help = if value.is_empty() || label != hint { "" } else { label };
        let (name, value) = (key.to_owned(), value.to_owned());
        let it = row()
            .key(key.to_owned())
            .role("button")
            .focusable(true)
            .label(label.to_owned())
            .w_full()
            .h(TALL)
            .px(7.0)
            .items_center()
            .radius(6.0)
            .border(1.0, look.line)
            .hover(look.hover)
            .child(words.grow(1.0))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                app.art.begin_typing(&name, &value);
                tx.focus_when_shown("typed-field", true);
            });
        return if help.is_empty() { it } else { it.help(help.to_owned()) };
    }
    let end = {
        let key = key.to_owned();
        move |app: &mut App| {
            // It ends once: closing the field takes the keys from it as well.
            if app.art.typing.as_deref() == Some(&key) {
                app.art.typing = None;
                let words = app.art.words.text.trim().to_owned();
                set(app, &words);
            }
        }
    };
    let done = end.clone();
    TextInput::new(&app.art.words)
        .label(label.to_owned())
        .text_style(SMALL)
        .height(TALL)
        .width(None)
        .on_edit(|app: &mut App| &mut app.art.words)
        .on_key_preview(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => done(app),
                Key::Escape => app.art.typing = None,
                Key::Tab if next.is_some() && !key.mods.shift => {
                    done(app);
                    if let Some((key, value)) = &next {
                        app.art.begin_typing(key, value);
                        tx.focus_when_shown("typed-field", true);
                    }
                    return true;
                }
                _ => return false,
            }
            // The keys are the canvas's again.
            tx.blur();
            true
        })
        .build(&look.kit)
        .key("typed-field")
        .on_focus_within_change(move |app: &mut App, is_in, _: &mut Tx| {
            if !is_in {
                end(app);
            }
        })
        .w_full()
}
