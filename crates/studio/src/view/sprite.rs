//! The editor for sprites. What is set about a tool is over the canvas, the colours are to its
//! left, the tools to its right, and the layers and frames under it.

mod asking;
mod canvas;
mod colors;
mod going;
mod options;
mod strip;
mod timeline;

use rune::{Color, Cx, El, Icon, Tx, col, el, icon, row, text};
use rune_kit::{Menu, MenuItem, NumberField, NumberFieldState, ScrubPhase};
use studio_core::sprite::Rgba;

use crate::act::Act;
use crate::app::App;
use crate::art::{Editor, Popup};
use crate::camera::Camera;
use crate::commands::Command;
use crate::icons;
use crate::parts::{Off, is_harmful, line, told};
use crate::pixel_fonts::FontEditor;
use crate::saving::Bar;
use crate::theme::*;

/// The least room that the canvas needs. The timeline makes way for it.
const LEAST: f32 = 180.0;
/// How tall what stands in a band is.
pub const FIELD: f32 = 24.0;

pub fn page(
    app: &App,
    editor: &Editor,
    camera: &Camera,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let tall = cx.layout_size_in(&app.tabs.scope(), "sprite").map_or(0.0, |[_, tall]| tall);
    let has_room = tall == 0.0 || tall > LEAST + 200.0;
    let timeline = (app.art.is_timeline_open && has_room)
        .then(|| timeline::timeline(app, editor, look, (tall - LEAST - 60.0).max(110.0), layer));
    let stage = el()
        .key("canvas-room")
        .grow(1.0)
        .w(0.0)
        .h_full()
        .child(canvas::canvas(app, editor, camera, look, cx));
    col()
        .key("sprite")
        .w_full()
        .h_full()
        .children(app.work().and_then(|it| it.upkeep().bar.as_ref()).map(|it| bar(it, look)))
        .child(options::options(app, editor, look, layer))
        .child(
            row()
                .key("sprite-middle")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(colors::colors(app, editor, look, layer))
                .child(stage)
                .child(strip::strip(app, look, layer))
                .children(asking::asking(app, editor, look, layer))
                .children(going::going(app, editor, look)),
        )
        .children(timeline)
        .child(status(app, editor, look))
}

/// What is to be known about the file, and what can be done about it.
pub fn bar(bar: &Bar, look: &Look) -> El {
    let changed;
    let (words, tint) = match bar {
        Bar::Found => ("Restored unsaved changes from your last session.", look.blue),
        Bar::Clash => ("This file has changed on disk, and you have unsaved changes.", look.red),
        Bar::Gone => ("This file was deleted or moved. Save to restore it.", look.red),
        Bar::MadeBy(_) => (
            "This image is exported from a sprite, which overwrites your changes when it is \
                saved.",
            look.blue,
        ),
        Bar::Source(name) => {
            changed = format!("{name} has changed since this tileset copied it.");
            (&*changed, look.blue)
        }
    };
    let button = |name: &'static str, act: fn(&mut App)| {
        row()
            .key(name)
            .role("button")
            .label(name)
            .h(22.0)
            .px(9.0)
            .items_center()
            .radius(6.0)
            .border(1.0, tint.ink.alpha(0.35))
            .hover(tint.ink.alpha(0.12))
            .focusable(true)
            .child(text(name).font(SMALL).color(tint.ink))
            .on_press(move |app: &mut App| act(app))
    };
    let buttons = match bar {
        Bar::Found => {
            vec![button("Discard Changes", App::use_theirs), button("Save", App::save_shown)]
        }
        Bar::Clash => {
            vec![
                button("Reload from Disk", App::use_theirs),
                button("Keep My Changes", App::keep_mine),
            ]
        }
        Bar::Gone => vec![button("Save", App::save_shown)],
        Bar::MadeBy(_) => vec![button("Open Sprite", App::open_maker)],
        Bar::Source(_) => vec![
            button("Keep Current", App::keep_from_source),
            button("Update Image", App::update_from_source),
        ],
    };
    row()
        .key("bar")
        .role("status")
        .w_full()
        .min_h(34.0)
        .pl(12.0)
        .pr(6.0)
        .gap(6.0)
        .items_center()
        .fill(tint.back)
        .child(line(words, SMALL, tint.ink).grow(1.0))
        .children(buttons)
}

/// Something that can be done with a file, over it.
pub fn offer(words: &str, command: Command, name: &'static str, look: &Look) -> El {
    let tint = look.blue;
    let button = row()
        .key("offer-done")
        .role("button")
        .label(name)
        .h(22.0)
        .px(9.0)
        .items_center()
        .radius(6.0)
        .border(1.0, tint.ink.alpha(0.35))
        .hover(tint.ink.alpha(0.12))
        .focusable(true)
        .child(text(name).font(SMALL).color(tint.ink))
        .on_press(move |app: &mut App, tx: &mut Tx| command.run(app, tx));
    row()
        .key("offer")
        .role("status")
        .w_full()
        .min_h(34.0)
        .pl(12.0)
        .pr(6.0)
        .gap(6.0)
        .items_center()
        .fill(tint.back)
        .child(line(words, SMALL, tint.ink).grow(1.0))
        .child(button)
}

/// The line at the very bottom: where the pointer is, or why something can't be done.
fn status(app: &App, editor: &Editor, look: &Look) -> El {
    let (document, sprite) = (&editor.document, editor.sprite());
    let word = |words: String| text(words).font(SMALL).color(look.muted);
    let mut left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    if let Some(note) = &app.art.note {
        left = left.child(line(&told(note), SMALL, look.red.ink).key("note").role("alert"));
    } else if let Some(said) = &app.art.said {
        left = left.child(line(said, SMALL, look.soft).key("said").role("status"));
    } else if app.art.is_over_colors {
        let words =
            "Click to draw with a color, right-click for the background, Shift-click to select";
        left = left.child(line(words, SMALL, look.soft).key("said"));
    } else {
        if let Some([x, y]) = editor.pixel() {
            left = left.child(word(format!("{x}, {y}")).key("place").min_w(48.0));
        }
        if let Some(sheet) = &editor.sheet
            && let Some(at) = editor.pixel()
            && let Some(tile) = sheet.set.lattice().at(at, sprite.area())
        {
            let columns = sheet.set.grid([sprite.area().w, sprite.area().h])[0];
            left = left.child(
                word(format!("Tile {}", tile[1] * columns + tile[0])).key("tile").min_w(44.0),
            );
        }
        if let Some(area) = document.shape().or(document.chosen().map(|it| it.area())) {
            left = left.child(
                row()
                    .key("chosen")
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::SELECT, 11.0).color(look.muted))
                    .child(word(format!("{} × {}", area.w, area.h))),
            );
        }
        // The colour comes last, as there isn't one everywhere, and nothing should jump.
        if let Some(color) = editor.pixel().map(|it| document.color_at(it, true))
            && color[3] > 0
        {
            let hex = studio_core::sprite::hex(color);
            left = left.child(
                row()
                    .key("color")
                    .shrink()
                    .min_w(0.0)
                    .gap(5.0)
                    .items_center()
                    .child(el().size(10.0, 10.0).radius(3.0).fill(srgb(color)))
                    .child(line(&hex, SMALL, look.muted)),
            );
        }
    }
    let layer = &sprite.layers[document.layer()].name;
    let frame = &sprite.frames[document.frame()];
    let mut right =
        row().shrink().min_w(0.0).gap(14.0).items_center().child(line(layer, SMALL, look.muted));
    if sprite.frames.len() > 1 {
        let count = sprite.frames.len();
        right = right.child(word(format!("Frame {} of {count}", document.frame() + 1)));
        right = right.child(word(format!("{} ms", frame.time)));
    }
    let area = sprite.area();
    right = right.child(word(format!("{} × {}", area.w, area.h)));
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
        .child(right)
}

pub fn srgb([r, g, b, a]: Rgba) -> Color {
    let hex = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
    Color::srgb(hex).alpha(f32::from(a) / 255.0)
}

/// A button that stays pressed.
pub fn toggle(
    look: &Look,
    key: &'static str,
    image: &'static Icon,
    label: &str,
    is_on: bool,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    let it = look.icon_button(key, image, label, act).checked(is_on);
    if is_on { it.fill(look.select) } else { it }
}

/// One of several tools, or ways of a tool. The one that is chosen is raised, as only one is.
pub fn one_of(
    look: &Look,
    key: &'static str,
    image: &'static Icon,
    label: &str,
    is_it: bool,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    let it = look.icon_button(key, image, label, act).checked(is_it);
    if is_it { look.raise(it, CONTROL) } else { it }
}

/// What a button is called that stays pressed: only what it is, as it says itself whether it is on.
pub fn kept(title: &'static str) -> &'static str {
    title.trim_start_matches("Show or Hide ")
}

/// A button for something that can be done to the sprite.
pub fn act_button(app: &App, look: &Look, key: &'static str, act: Act, is_on: bool) -> El {
    let name = Command::Sprite(act).step(app);
    let name = name.as_deref().unwrap_or(kept(act.title()));
    toggle(look, key, act.icon(), name, is_on, move |app, tx| act.run(app, tx))
        .help_keys(act.keys())
        .off(!act.can(app))
}

/// Something that can be done, in a menu.
fn act_item(app: &App, act: Act) -> MenuItem {
    let item = bare(app, act);
    match act.keys() {
        Some(keys) => item.shortcut(keys),
        None => item,
    }
}

/// The same in a context menu: no shortcut, and nothing at all if it can't be done now.
fn offered(app: &App, act: Act) -> Option<MenuItem> {
    let is_always = matches!(act, Act::Cut | Act::Copy | Act::Paste);
    (is_always || act.can(app)).then(|| bare(app, act))
}

fn bare(app: &App, act: Act) -> MenuItem {
    let item = MenuItem::new(act.name(app)).icon(act.icon()).danger(is_harmful(act.icon()));
    let item = item.disabled(!act.can(app)).on_select_tx(move |app: &mut App, tx: &mut Tx| {
        (app.art.popup, app.art.menu) = (None, None);
        act.run(app, tx);
    });
    act.is_on(app).into_iter().fold(item, MenuItem::checked)
}

/// Something that can be chosen in a menu that opens from a button, which it closes.
fn choice(name: impl Into<String>, act: impl Fn(&mut App, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(name.into()).on_select_tx(move |app: &mut App, tx: &mut Tx| {
        app.art.popup = None;
        act(app, tx);
    })
}

/// A menu that opens from a button.
pub fn popup_menu(app: &App, key: &'static str, popup: Popup, trigger: El) -> Menu {
    Menu::new(key)
        .trigger(trigger)
        .open(app.art.popup == Some(popup))
        .on_toggle(move |app: &mut App| {
            let is_open = app.art.popup == Some(popup);
            app.art.popup = (!is_open).then_some(popup);
        })
        .on_close(move |app: &mut App| {
            if app.art.popup == Some(popup) {
                app.art.popup = None;
            }
        })
}

/// A button with words, which opens something.
pub fn drop_down(look: &Look, words: &str, label: &str) -> El {
    row()
        .role("button")
        .focusable(true)
        .label(label.to_owned())
        .help(label.to_owned())
        .h(FIELD)
        .pl(8.0)
        .pr(5.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .border(1.0, look.line)
        .hover(look.hover)
        .child(line(words, SMALL, look.soft).grow(1.0))
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(look.muted).a11y_hidden())
}

/// A number that can be typed or pulled.
#[derive(Clone, Copy)]
pub struct Number {
    pub key: &'static str,
    pub name: &'static str,
    pub value: i32,
    pub range: [i32; 2],
    pub wide: f32,
    pub unit: &'static str,
}

pub fn number(
    app: &App,
    look: &Look,
    it: Number,
    set: impl Fn(&mut App, i32) + Clone + 'static,
) -> El {
    let Number { key, name, value, range: [least, most], wide, unit } = it;
    let shown = Some(f64::from(value));
    let new = NumberFieldState::new(shown);
    // Two pages can have the same field, and only one of them has the keys.
    let place = format!("{} {key}", app.tabs.scope());
    let state = app.art.numbers.get(&place).unwrap_or(&new);
    let (scrub, commit) = (set.clone(), set);
    let within = move |value: f64| (value.round() as i32).clamp(least, most);
    let mut field = NumberField::new(state)
        .label(name)
        .controlled_value(shown)
        .allow_empty(false)
        .step(1.0)
        .decimals(0)
        .range(f64::from(least)..=f64::from(most))
        .scrub_whole_field(true)
        .select_all_on_focus(true)
        .text_style(SMALL)
        .height(FIELD)
        .width(Some(wide))
        .on_edit_opt(move |app: &mut App| {
            let new = || NumberFieldState::new(shown);
            Some(app.art.numbers.entry(place.clone()).or_insert_with(new))
        })
        .on_scrub(move |app: &mut App, value, phase: ScrubPhase, _: &mut Tx| {
            scrub(app, within(value));
            if matches!(phase, ScrubPhase::Ended | ScrubPhase::Cancelled) {
                app.change_font(FontEditor::let_go);
            }
        })
        .on_commit(move |app: &mut App, value| {
            if let Some(value) = value {
                commit(app, within(value));
                app.change_font(FontEditor::let_go);
            }
        });
    if !unit.is_empty() {
        field = field.suffix(unit);
    }
    let field = field.build(&look.kit).key(key).help(name);
    // Return is done with it, so that the keys are the canvas's again.
    field.chain_on_key_preview(|_: &mut App, key: &rune::KeyEvent, tx: &mut Tx| {
        let is_done = key.key == rune::Key::Enter;
        if is_done {
            tx.blur();
        }
        is_done
    })
}

/// A thin line between things in a band.
pub fn divider(look: &Look) -> El {
    el().w(1.0).h(16.0).mx(4.0).fill(look.line).a11y_hidden()
}
