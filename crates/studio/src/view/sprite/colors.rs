//! The colours, to the left of the canvas: the palette, and what is drawn with.

use rune::{El, ImageFilter, PointerButton, ScrollSpec, Tx, col, el, row, text};
use rune_kit::{ColorPicker, Hsv, ScrollBar, Slider, TextInput};
use studio_core::sprite::palette::{self, Order};
use studio_core::sprite::{Rgba, color, hex};

use super::{popup_menu, srgb};
use crate::act::Act;
use crate::app::App;
use crate::art::{Editor, Popup};
use crate::icons;
use crate::parts::Off;
use crate::theme::*;
use crate::view::keys::roams;

/// How wide the colours are, and what is beside them.
pub const WIDE: f32 = 181.0;
const PAD: f32 = 10.0;
/// How many colours are beside each other.
const ACROSS: usize = 8;

pub fn colors(app: &App, editor: &Editor, look: &Look, layer: &mut Vec<El>) -> El {
    let all = editor.colors();
    let side = (WIDE - 1.0 - 2.0 * PAD) / ACROSS as f32;
    let front = app.art.tools.front;
    let mut rows = roams(col().key("palette-rows").w_full())
        .role("group")
        .label("Palette")
        // What else a press does is said once, in the line at the bottom.
        .on_hover_change(|app: &mut App, is_over, _| app.art.is_over_colors = is_over);
    if let Some(at) = all.iter().position(|it| *it == front) {
        rows = rows.focus_group_active(format!("color {at}"));
    }
    for (row_at, part) in all.chunks(ACROSS).enumerate() {
        let swatch = |(at, color): (usize, &Rgba)| {
            let at = row_at * ACROSS + at;
            swatch(app, look, at, *color, front == *color, side)
        };
        rows = rows.child(row().children(part.iter().enumerate().map(swatch)));
    }
    let head = row()
        .w_full()
        .h(32.0)
        .pl(PAD + 1.0)
        .pr(4.0)
        .items_center()
        .child(text("Palette").font(HEADING).color(look.soft))
        .child(el().grow(1.0))
        .child(
            look.icon_button("add-color", &icons::PLUS, "Add Color", |app, _| {
                let color = app.art.tools.front;
                app.change_sprite(|editor, _| {
                    editor.document.edit("Add Color", |sprite| {
                        if !sprite.palette.contains(&color) {
                            sprite.palette.push(color);
                        }
                    });
                });
            })
            .off(all.contains(&front)),
        )
        .child(menu(app, look, layer));
    col()
        .key("colors")
        .w(WIDE)
        .h_full()
        .fill(look.shell)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.line)
        .child(head)
        .child(
            col()
                .key("palette")
                .w_full()
                .grow(1.0)
                .min_h(40.0)
                .px(PAD)
                .scroll(ScrollSpec::default())
                .child(rows.pb(8.0))
                .scroll_bar_styled(look.bar()),
        )
        .child(chosen(app, look))
}

fn swatch(app: &App, look: &Look, at: usize, it: Rgba, is_front: bool, side: f32) -> El {
    let is_marked = app.art.marked.contains(&at);
    let is_back = app.art.tools.back == it;
    let mut inside = el().w_full().h_full().radius(3.0).fill(srgb(it));
    if is_front || is_marked {
        inside = inside.border(2.0, if is_front { look.ink } else { look.blue.ink });
    } else if is_back {
        inside = inside.border(1.0, look.ink);
    }
    el().key(format!("color {at}"))
        .role("button")
        .focusable(true)
        .label(hex(it))
        .a11y_selected(is_marked || is_front)
        .help(hex(it))
        .size(side, side)
        .radius(4.0)
        .padding(1.0)
        .child(inside)
        .pointer_buttons([PointerButton::Secondary])
        .on_press(move |app: &mut App, tx: &mut Tx| {
            let (is_back, is_shifted) = (tx.button() == PointerButton::Secondary, tx.mods().shift);
            let art = &mut app.art;
            if is_shifted {
                // The colours between two that are marked are what shading goes through.
                let from = art.marked.first().copied().unwrap_or(at);
                art.marked = if from <= at { (from..=at).collect() } else { (at..=from).collect() };
            } else {
                art.marked = vec![at];
                art.set_color(it, is_back);
            }
            app.shade_with_marked();
            app.ask_with_color();
        })
}

fn menu(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = look.icon_button("palette-menu-button", &icons::MORE, "More Actions", |_, _| {});
    let mut menu = popup_menu(app, "palette-menu", Popup::Palette, trigger).min_width(210.0);
    for (at, (name, author, _)) in palette::PRESETS.iter().enumerate() {
        let item = super::choice(*name, move |app, _| {
            app.set_palette(palette::preset(at));
        });
        menu = menu.item(if author.is_empty() { item } else { item.badge(*author) });
    }
    let sort = |name: &str, order: Order| {
        super::choice(name, move |app, _| {
            app.change_sprite(|editor, art| {
                art.marked.clear();
                editor.document.edit("Palette", |sprite| palette::sort(&mut sprite.palette, order));
            });
        })
    };
    let act = |name: &str, act: fn(&mut App, &mut Tx)| super::choice(name, act);
    menu.separator()
        .item(sort("Sort by Hue", Order::Hue))
        .item(sort("Sort by Brightness", Order::Light))
        .item(sort("Reverse", Order::Reverse))
        .separator()
        .item(super::act_item(app, Act::Colors))
        .item(act("Convert Sprite to Palette", |app, _| app.snap_to_palette()))
        .item(act("Delete Selected Colors", |app, _| app.remove_marked()).danger(true))
        .separator()
        .item(act("Open Palette…", App::open_palette))
        .item(act("Save Palette…", App::save_palette))
        .build(&look.kit, layer)
}

/// What is drawn with: how it is picked, and both colours.
fn chosen(app: &App, look: &Look) -> El {
    let art = &app.art;
    let (front, back) = (art.tools.front, art.tools.back);
    let wide = WIDE - 1.0 - 2.0 * PAD;
    let picker = ColorPicker::new(art.picked)
        .size(wide, 92.0)
        .on_change(|app: &mut App, picked: Hsv, _: &mut Tx| {
            let [r, g, b] = picked.to_srgb8();
            app.art.picked = picked;
            app.art.set_color([r, g, b, app.art.tools.front[3].max(1)], false);
            app.ask_with_color();
        })
        .build(&look.kit)
        .key("picker")
        .label("Foreground color");
    let alpha = Slider::new("alpha", f32::from(front[3]))
        .range(0.0..=255.0)
        .step(1.0)
        .label("Opacity")
        .hide_label()
        .fill()
        .on_change(|app: &mut App, value, _| app.art.tools.front[3] = value as u8)
        .build(&look.kit);
    let button = |color: Rgba, is_back: bool| {
        let name = if is_back { "Background color" } else { "Foreground color" };
        el().key(if is_back { "back" } else { "front" })
            .role("button")
            .focusable(true)
            .label(name)
            .help(name)
            .size(26.0, 26.0)
            .radius(6.0)
            .clip_rounded(6.0)
            .pixels_tile(&look.checks, [10.0, 10.0])
            .image_filter(ImageFilter::Nearest)
            .border(2.0, look.shell)
            .child(el().w_full().h_full().radius(4.0).fill(srgb(color)).border(1.0, look.edge))
            .on_press(|app: &mut App| app.art.swap_colors())
    };
    let both = el()
        .size(40.0, 40.0)
        .child(button(back, true).absolute(14.0, 14.0))
        .child(button(front, false).absolute(0.0, 0.0));
    let typed = match art.typing.as_deref() {
        Some("hex") => TextInput::new(&art.words)
            .label("Hex")
            .text_style(SMALL)
            .height(22.0)
            .width(Some(78.0))
            .on_edit(|app: &mut App| &mut app.art.words)
            .on_change(|app: &mut App, _: &mut Tx| {
                if let Some(color) = color(app.art.words.text.trim()) {
                    app.art.set_color(color, false);
                    app.ask_with_color();
                }
            })
            .on_key_preview(|app: &mut App, key, _: &mut Tx| {
                let is_done = matches!(key.key, rune::Key::Enter | rune::Key::Escape);
                if is_done {
                    app.art.typing = None;
                }
                is_done
            })
            .build(&look.kit)
            .key("hex-field"),
        _ => row()
            .key("hex")
            .role("button")
            .focusable(true)
            .label("Hex color")
            .help("Hex color")
            .w(78.0)
            .h(22.0)
            .px(6.0)
            .items_center()
            .radius(6.0)
            .border(1.0, look.line)
            .hover(look.hover)
            .child(text(hex(front)).font(SMALL).color(look.soft))
            .on_press(|app: &mut App, tx: &mut Tx| {
                let words = hex(app.art.tools.front);
                app.art.begin_typing("hex", &words);
                tx.focus_when_shown("hex-field", false);
            }),
    };
    col()
        .key("chosen")
        .w_full()
        .px(PAD)
        .pt(10.0)
        .pb(10.0)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(picker)
        .child(alpha.key("alpha"))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(both)
                .child(col().gap(3.0).child(typed))
                .child(el().grow(1.0)),
        )
}
