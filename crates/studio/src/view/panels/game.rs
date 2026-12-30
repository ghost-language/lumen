//! The game that runs, in the panel: what it shows there itself, and its variables.

use ghost_lang::host::Value;
use lumen::live::link::{Place, Row};
use lumen::panel::{Control, ControlKind};
use rune::{Color, El, Key, KeyEvent, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ColorPicker, Hsv, NumberField, NumberFieldState, ScrubPhase, Select,
    SelectOption, SelectState, Slider, TextInput,
};

use crate::icons;
use studio_core::Panel;

use crate::app::App;
use crate::live::{Live, Shown, ShownKind, Unkept, control_key, key, number, value_of};
use crate::parts::line;
use crate::theme::*;
use crate::view::EDGE;

/// How tall a variable is, and something in a panel.
const ROW: f32 = 26.0;
const CONTROL_ROW: f32 = 32.0;
/// How far something is from what it is in.
const STEP: f32 = 13.0;
/// What is beside the controls, in the panel.
const BESIDE: f32 = 2.0 * (EDGE + 1.0 + 14.0);
/// How wide a value is that can be typed.
const FIELD: f32 = 92.0;
const FIELD_TALL: f32 = 22.0;
/// How wide the button is that keeps a value.
const KEEP: f32 = 34.0;
/// How values are written.
const VALUE: TextStyle = TextStyle { line_height: 18.0, ..CODE };

/// What the panel has, and what is under that.
pub fn game(app: &App, look: &Look, layer: &mut Vec<El>) -> (El, Option<El>) {
    let Some(live) = &app.live else { return (el(), None) };
    if live.has_ended() {
        let rows = live.unkept().map(|it| difference(it, look));
        let about = "The game has stopped. These changes aren't in your code yet.";
        let about = text(about).font(SMALL).color(look.muted).wrap().pb(8.0);
        return (col().key("changes").child(about).children(rows), keep_all(live, look));
    }
    if !live.has_begun() {
        let words = if app.settings.lumen.is_some() {
            "Connecting to the game. Games that run on an older version of Lumen can't be \
             inspected."
        } else {
            "Starting…"
        };
        let words = text(words).font(BODY).color(look.muted).wrap();
        return (col().key("waiting").py(4.0).child(words), None);
    }
    let mut inside = col().key("game").w_full();
    for (name, controls) in live.panels() {
        let rows = controls
            .iter()
            .enumerate()
            .map(|(at, control)| self::control(app, live, name, at, control, look, layer));
        inside = inside
            .child(title(name, look))
            .child(col().key(format!("panel {name}")).w_full().children(rows))
            .child(look.rule().my(10.0));
    }
    let tree = live.tree();
    let is_empty = tree.len() < 2 && live.is_one_file();
    let rows = tree.into_iter().skip(usize::from(live.is_one_file()));
    inside = inside.child(title("Variables", look));
    if is_empty {
        let words = text("No variables").font(BODY).color(look.muted);
        inside = inside.child(words);
    }
    let rows = rows.map(|shown| variable(app, live, shown, look));
    let tree = col().key("variables").role("tree").label("Variables").w_full().children(rows);
    (inside.child(tree), keep_all(live, look))
}

fn title(name: &str, look: &Look) -> El {
    text(name).font(PART).color(look.ink).pb(4.0)
}

/// What is under the panel while the game has something that its program doesn't.
fn keep_all(live: &Live, look: &Look) -> Option<El> {
    let count = live.unkept().count();
    let words = match count {
        0 => return None,
        1 => "1 change not in code".to_owned(),
        count => format!("{count} changes not in code"),
    };
    let keep = Button::new("Apply")
        .variant(ButtonVariant::Contrast)
        .on_press(|app: &mut App, _: &mut Tx| app.keep(None))
        .build(&look.kit)
        .key("keep-all")
        .help("Write these changes to your code");
    Some(
        row()
            .key("unkept")
            .w_full()
            .h(46.0)
            .pl(14.0)
            .pr(9.0)
            .gap(4.0)
            .items_center()
            .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
            .child(el().grow(1.0).w(0.0).child(line(&words, SMALL, look.soft)))
            .child(look.icon_button("put-back", &icons::UNDO, "Discard Changes", |app, _| {
                app.put_back();
            }))
            .child(keep),
    )
}

/// The button that writes some of it into the program.
fn keep(live: &Live, places: Vec<Place>, look: &Look) -> Option<El> {
    let change = live.unkept().find(|it| places.contains(&it.place))?;
    let words = format!("Replace {} with {} in the Code", change.from, change.to);
    let button = look.icon_button("keep", &icons::SAVE, &words, move |app, _| {
        app.keep(Some(&places));
    });
    Some(button)
}

/// Something that was changed in a game that has ended.
fn difference(change: Unkept, look: &Look) -> El {
    let places = vec![change.place.clone()];
    let values = row()
        .gap(6.0)
        .items_center()
        .child(line(&change.from, VALUE, look.muted))
        .child(icon(&icons::RIGHT, 11.0).color(look.muted).a11y_hidden())
        .child(line(&change.to, VALUE, look.ink));
    let words = format!("Replace {} with {} in the Code", change.from, change.to);
    let keep = look.icon_button("keep", &icons::SAVE, &words, move |app, _| {
        app.keep(Some(&places));
    });
    // Its picture ends where the lines do.
    row()
        .key(key(&change.place))
        .w_full()
        .min_h(ROW)
        .gap(8.0)
        .items_center()
        .child(line(&change.name, BODY, look.soft))
        .child(el().grow(1.0))
        .child(values)
        .child(keep.mr(-6.0))
}

// Variables

fn variable(app: &App, live: &Live, shown: Shown, look: &Look) -> El {
    let Shown { place, depth, is_open, kind } = shown;
    let (name, has_parts) = match &kind {
        ShownKind::File => (place.file.clone(), true),
        ShownKind::Variable(it) => (it.name.clone(), it.has_parts),
        ShownKind::More(more) => {
            let words = text(format!("and {more} more")).font(SMALL).color(look.muted);
            let key = format!("{} more", key(&place));
            return row().key(key).h(ROW).pl(STEP * (depth + 1) as f32).items_center().child(words);
        }
    };
    let arrow = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let arrow = has_parts.then(|| icon(arrow, 12.0).color(look.muted).a11y_hidden());
    let color = if matches!(kind, ShownKind::File) { look.muted } else { look.soft };
    // A field is as wide as all others are. What is only shown gets what a name leaves.
    let is_field = matches!(&kind, ShownKind::Variable(it) if it.can_change && it.value.is_some());
    let mut it = row()
        .key(key(&place))
        .role("treeitem")
        .label(name.clone())
        .level(depth as u32 + 1)
        .w_full()
        .h(ROW)
        .pl(STEP * depth as f32)
        .radius(CONTROL)
        .items_center()
        .child(row().w(STEP + 3.0).children(arrow))
        .child(if is_field { el().grow(1.0).w(0.0) } else { el() }.child(line(&name, BODY, color)));
    if let ShownKind::Variable(variable) = &kind {
        let keep = keep(live, vec![place.clone()], look);
        let is_kept = keep.is_none();
        let keep = keep.map(|it| row().w(KEEP).child(it));
        it = it.children(keep).child(beside(value(app, live, &place, variable, look), is_kept));
    }
    if has_parts {
        it = it.expanded(is_open).focusable(true).hover(look.hover).on_press(
            move |app: &mut App| {
                if let Some(live) = &mut app.live {
                    live.toggle(&place);
                }
            },
        );
    }
    it
}

/// Something to set a value with. It makes room for the button that keeps the value, so that a
/// name is as long as before.
fn beside(it: El, is_kept: bool) -> El {
    if is_kept { it } else { it.max_w(FIELD - KEEP) }
}

/// What a variable has. It can be changed if the game lets it.
fn value(app: &App, live: &Live, place: &Place, it: &Row, look: &Look) -> El {
    let key = key(place);
    let set = {
        let place = place.clone();
        move |app: &mut App, value: Value| {
            if let Some(live) = &mut app.live {
                live.set(&place, value);
            }
        }
    };
    let known = it.value.as_ref().map(|value| live.shown(&key, value));
    match known.filter(|_| it.can_change) {
        Some(Value::Bool(is_on)) => switch(&it.name, *is_on, look, set),
        Some(Value::Integer(value)) => field(live, key, &it.name, *value as f64, None, look, set),
        Some(Value::Decimal(value)) => field(live, key, &it.name, *value, None, look, set),
        Some(Value::String(words)) => typed(app, live, key, &it.name, words, look, set),
        _ => {
            let color = match it.value {
                Some(_) => look.syntax.color(rune_kit::syntax::Syntax::Number),
                None => look.muted,
            };
            row()
                .w(0.0)
                .grow(1.0)
                .pl(8.0)
                .pr(6.0)
                .child(el().grow(1.0))
                .child(line(&it.text, VALUE, color))
        }
    }
}

/// The step that is nearest to a number.
fn stepped(value: f64, step: f64) -> Value {
    let value = (value / step).round() * step;
    // Without this, 0.3 would be 0.30000000000000004.
    number((value * 1e6).round() / 1e6)
}

fn switch(name: &str, is_on: bool, look: &Look, set: impl Fn(&mut App, Value) + 'static) -> El {
    let act = move |app: &mut App| set(app, Value::Bool(!is_on));
    look.switch(is_on, name, act).key("switch")
}

/// A number, which can be typed, or changed by dragging it to a side.
fn field(
    live: &Live,
    key: String,
    name: &str,
    value: f64,
    range: Option<([f64; 2], f64)>,
    look: &Look,
    set: impl Fn(&mut App, Value) + Clone + 'static,
) -> El {
    let new = NumberFieldState::new(Some(value));
    let state = live.numbers.get(&key).unwrap_or(&new);
    // One step changes it by something that can be seen, however large it is.
    let step = match value.abs() {
        _ if range.is_some() => range.map_or(1.0, |(_, step)| step),
        _ if value.fract() == 0.0 => 1.0,
        size if size < 1.0 => 0.01,
        size if size < 10.0 => 0.1,
        _ => 1.0,
    };
    let (scrub, commit) = (set.clone(), set);
    let mut field = NumberField::new(state)
        .label(name)
        .controlled_value(Some(value))
        .allow_empty(false)
        .step(step)
        .decimals(3)
        .scrub_whole_field(true)
        .select_all_on_focus(true)
        .text_style(VALUE)
        .height(FIELD_TALL)
        .width(Some(FIELD))
        .on_edit_opt(move |app: &mut App| {
            let numbers = &mut app.live.as_mut()?.numbers;
            let new = || NumberFieldState::new(Some(value));
            Some(numbers.entry(key.clone()).or_insert_with(new))
        })
        .on_scrub(move |app: &mut App, value, _: ScrubPhase, _: &mut Tx| {
            scrub(app, stepped(value, step));
        })
        .on_commit(move |app: &mut App, value| {
            if let Some(value) = value {
                commit(app, number(value));
            }
        });
    if let Some(([least, most], _)) = range {
        field = field.range(least..=most);
    }
    field.build(&look.kit).key("field")
}

/// Some text, which becomes a field when it is pressed.
fn typed(
    app: &App,
    live: &Live,
    key: String,
    name: &str,
    words: &str,
    look: &Look,
    set: impl Fn(&mut App, Value) + Clone + 'static,
) -> El {
    let is_typed = live.typing.as_ref().is_some_and(|(typing, _)| *typing == key);
    if is_typed {
        let on_key = {
            let set = set.clone();
            move |app: &mut App, key: &KeyEvent, _: &mut Tx| {
                let Some(live) = &mut app.live else { return false };
                match key.key {
                    Key::Enter => live.typing = None,
                    Key::Escape => {
                        if let Some((_, before)) = live.typing.take() {
                            set(app, Value::String(before));
                        }
                    }
                    _ => return false,
                }
                true
            }
        };
        return TextInput::new(&app.value)
            .label(name)
            .text_style(VALUE)
            .height(FIELD_TALL)
            .width(Some(FIELD))
            .on_edit(|app: &mut App| &mut app.value)
            .on_change(move |app: &mut App, _: &mut Tx| {
                let words = app.value.text.to_string();
                set(app, Value::String(words));
            })
            .on_key_preview(on_key)
            .build(&look.kit)
            .key("value");
    }
    let (shown, color) = if words.is_empty() {
        ("empty".to_owned(), look.muted)
    } else {
        (words.to_owned(), look.syntax.color(rune_kit::syntax::Syntax::String))
    };
    let words = words.to_owned();
    row()
        .key("text")
        .role("button")
        .label(format!("Change {name}"))
        .w(FIELD)
        .h(FIELD_TALL)
        .px(7.0)
        .radius(6.0)
        .items_center()
        .border(1.0, look.line)
        .focusable(true)
        .hover(look.hover)
        .child(line(&shown, VALUE, color))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            if let Some(live) = &mut app.live {
                live.typing = Some((key.clone(), words.clone()));
                app.value = TextEdit::new(&words);
                tx.focus_when_shown("value", true);
            }
        })
}

// What the game shows itself

fn control(
    app: &App,
    live: &Live,
    panel: &str,
    at: usize,
    control: &Control,
    look: &Look,
    layer: &mut Vec<El>,
) -> El {
    let Control { label, kind } = control;
    let key = control_key(panel, at);
    let change = {
        let (panel, label) = (panel.to_owned(), label.clone());
        move |app: &mut App, value: Value| {
            if let Some(live) = &mut app.live {
                live.change(&panel, at, &label, value);
            }
        }
    };
    let keep = keep(live, live.unkept_by(panel, label), look);
    let named = |inside: El| {
        row()
            .w_full()
            .min_h(CONTROL_ROW)
            .gap(6.0)
            .items_center()
            .child(el().grow(1.0).w(0.0).child(line(label, BODY, look.soft)))
            .children(keep.clone())
            .child(beside(inside, keep.is_none()))
    };
    let had = value_of(kind);
    let has = had.as_ref().map(|value| live.shown(&key, value));
    let size = |value: &Value| match value {
        Value::Integer(value) => *value as f64,
        Value::Decimal(value) => *value,
        _ => 0.0,
    };
    let it = match (kind, has) {
        (ControlKind::Slider { least, most, step, .. }, Some(value)) => {
            let (value, range) = (size(value), ([*least, *most], *step));
            let (to, whole) = (change.clone(), *step);
            // The game is told of steps, whatever the slider makes of them.
            let slide = move |app: &mut App, value: f32, _: bool| {
                to(app, stepped(value.into(), whole));
            };
            let slider = Slider::new(format!("slide {key}"), value as f32)
                .range(*least as f32..=*most as f32)
                .step(*step as f32)
                .label(label.clone())
                .hide_label()
                .fill()
                .on_change(slide)
                .build(&look.kit);
            let number = field(live, key.clone(), label, value, Some(range), look, change);
            col().w_full().pb(6.0).child(named(number)).child(slider)
        }
        (ControlKind::Number(_), Some(value)) => {
            named(field(live, key.clone(), label, size(value), None, look, change))
        }
        (ControlKind::Toggle(_), Some(Value::Bool(is_on))) => {
            named(switch(label, *is_on, look, change))
        }
        (ControlKind::Text(_), Some(Value::String(words))) => {
            named(typed(app, live, key.clone(), label, words, look, change))
        }
        (ControlKind::Choice(_, all), Some(Value::String(word))) => {
            let options = all.iter().map(|word| SelectOption::new(word.clone(), word.clone()));
            let state = app.selects.get(&key).copied().unwrap_or_else(SelectState::new);
            let name = key.clone();
            let select = Select::options(format!("choose {key}"), options)
                .label(label.clone())
                .current(Some(word))
                .current_label(Some(word))
                .open_state(&state, move |app: &mut App| {
                    app.selects.entry(name.clone()).or_default()
                })
                .on_choose(move |app: &mut App, word, _: &mut Tx| {
                    change(app, Value::String(word.to_owned()));
                })
                .build(&look.kit, layer);
            named(select.mr(-6.0))
        }
        (ControlKind::Color(_), Some(Value::String(hex))) => {
            let width = app.panel_width(Panel::Game) - BESIDE;
            let (swatch, picker) = color(live, &key, label, hex, width, look, change);
            col().w_full().child(named(swatch)).children(picker)
        }
        (ControlKind::Shown(words), _) => named(line(words, VALUE, look.ink)),
        (ControlKind::Group, _) => {
            text(label.clone()).font(HEADING).color(look.soft).pt(10.0).pb(2.0)
        }
        (ControlKind::Button, _) => {
            let button = Button::new(label.clone())
                .variant(ButtonVariant::Neutral)
                .on_press(move |app: &mut App, _: &mut Tx| change(app, Value::Null))
                .build(&look.kit);
            el().w_full().py(4.0).child(button.w_full())
        }
        _ => el(),
    };
    it.key(key)
}

/// A colour, and what chooses another once it is pressed.
fn color(
    live: &Live,
    key: &str,
    label: &str,
    hex: &str,
    width: f32,
    look: &Look,
    change: impl Fn(&mut App, Value) + 'static,
) -> (El, Option<El>) {
    let channels = lumen::color::from_hex(hex).map_or([0; 4], |color| color.0);
    let [r, g, b, a] = channels;
    let own = Hsv::from_srgb8([r, g, b]);
    let picking = live.picking.as_ref().filter(|(picking, _)| picking == key).map(|(_, it)| *it);
    let (name, is_open) = (key.to_owned(), picking.is_some());
    // What has no opacity to speak of is written without it.
    let words = if a == 255 { &hex[..7] } else { hex };
    let swatch = row()
        .key("swatch")
        .role("button")
        .label(format!("Change {label}"))
        .expanded(is_open)
        .h(FIELD_TALL)
        .w(FIELD)
        .px(5.0)
        .gap(7.0)
        .radius(6.0)
        .items_center()
        .border(1.0, look.line)
        .focusable(true)
        .hover(look.hover)
        .child(el().size(13.0, 13.0).radius(4.0).fill(Color::srgba_u8(r, g, b, a)))
        .child(line(words, VALUE, look.ink))
        .on_press(move |app: &mut App| {
            if let Some(live) = &mut app.live {
                live.picking = (!is_open).then(|| (name.clone(), own));
            }
        });
    let Some(hsv) = picking else { return (swatch, None) };
    let picker = ColorPicker::new(hsv)
        .size(width, 130.0)
        .on_change(move |app: &mut App, hsv, _: &mut Tx| {
            if let Some(live) = &mut app.live
                && let Some((_, now)) = &mut live.picking
            {
                *now = hsv;
            }
            let [r, g, b] = hsv.to_srgb8();
            change(app, lumen::live::color([r, g, b, a]));
        })
        .build(&look.kit);
    (swatch, Some(el().py(8.0).child(picker)))
}
