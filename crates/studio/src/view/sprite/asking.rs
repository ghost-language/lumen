//! What is asked before something is done to the whole sprite. The canvas shows it meanwhile.

use rune::{El, Key, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Slider, TextInput};
use studio_core::sprite::{Adjust, MOST_SIDE, Outline, Reference, Rgba};

use super::colors::WIDE as WIDE_COLORS;
use super::{Number, drop_down, number, popup_menu, srgb};
use crate::act;
use crate::app::App;
use crate::art::{Asking, Editor, Popup};
use crate::lettering::{Lettering, MOST_SIZE};
use crate::parts::line;
use crate::sprites::LETTERS;
use crate::theme::*;
use crate::view::keys::roams;

/// How wide the card is.
const WIDE: f32 = 236.0;

pub fn asking(app: &App, editor: &Editor, look: &Look, layer: &mut Vec<El>) -> Option<El> {
    let asking = app.art.asking?;
    let (title, done) = match asking {
        Asking::Adjust(_) => ("Adjust Colors", "Apply"),
        Asking::Outline(_) => ("Outline", "Apply"),
        Asking::Replace(..) => ("Replace Color", "Replace"),
        Asking::Size(..) => ("Canvas Size", "Resize"),
        Asking::Scale(_) => ("Sprite Size", "Resize"),
        Asking::Split(_) => ("Import Sprite Sheet", "Import"),
        Asking::Text(_) => ("Text", "Insert"),
        Asking::Reference => ("Reference Image", "Done"),
    };
    let body = match asking {
        Asking::Adjust(it) => adjust(it, look),
        Asking::Outline(it) => outline(it, look),
        Asking::Replace(colors, far) => replace(colors, far, look),
        Asking::Size(size, at) => canvas_size(app, editor, size, at, look),
        Asking::Scale(size) => scale(app, editor, size, look),
        Asking::Split(size) => split(app, editor, size, look),
        Asking::Text(it) => lettering(app, it, look, layer),
        Asking::Reference => reference(app, editor, look)?,
    };
    // Some of it is only done to a part, and nobody has to guess to which.
    let document = &editor.document;
    let of =
        matches!(asking, Asking::Adjust(_) | Asking::Outline(_) | Asking::Replace(..)).then(|| {
            match (document.chosen(), document.picked()) {
                (Some(_), _) => "Applies to the selection".to_owned(),
                (_, Some(_)) => "Applies to the selected cels".to_owned(),
                _ => format!("Applies to {}", editor.sprite().layers[document.layer()].name),
            }
        });
    let button = |name: &str, variant| Button::new(name).variant(variant);
    let buttons = row().w_full().gap(8.0).child(el().grow(1.0));
    let is_done_at_once = asking == Asking::Reference;
    let buttons = buttons
        .children((!is_done_at_once).then(|| {
            button("Cancel", ButtonVariant::Neutral)
                .on_press(|app: &mut App, _: &mut Tx| {
                    app.change_sprite(|editor, art| {
                        art.asking = None;
                        editor.document.cancel();
                    });
                })
                .build(&look.kit)
                .key("asking-cancel")
        }))
        .child(
            button(done, ButtonVariant::Contrast)
                .on_press(|app: &mut App, _: &mut Tx| {
                    app.change_sprite(act::answer);
                })
                .build(&look.kit)
                .key("asking-done"),
        );
    let card = col()
        .key("asking")
        .role("dialog")
        .label(title)
        .w(WIDE)
        .padding(14.0)
        .gap(12.0)
        .hit()
        .child(
            col()
                .gap(3.0)
                .child(text(title).font(PART).color(look.ink))
                .children(of.map(|it| line(&it, SMALL, look.muted))),
        )
        .child(body)
        .child(buttons);
    // It is over the palette, so that the sprite it changes is seen, unless a colour can be
    // taken from there.
    let left = if asking.has_color() { WIDE_COLORS + 12.0 } else { 10.0 };
    let card = look.raise(card, CARD);
    // A text is seen while it is typed, so this goes where it isn't.
    let is_below = matches!(asking, Asking::Text(it) if it.at[1] < editor.sprite().height / 2);
    Some(if is_below {
        card.pin(Some(left), None, None, Some(10.0))
    } else {
        card.pin(Some(left), Some(10.0), None, None)
    })
}

/// Changes what is asked, and shows it.
fn set(app: &mut App, asking: Asking) {
    app.change_sprite(|editor, art| {
        art.asking = Some(asking);
        act::try_out(editor, art);
    });
}

fn slide(
    look: &Look,
    key: &'static str,
    name: &str,
    value: f32,
    range: [f32; 2],
    change: impl Fn(&mut App, f32) + 'static,
) -> El {
    let head = row()
        .w_full()
        .child(text(name.to_owned()).font(SMALL).color(look.soft))
        .child(el().grow(1.0))
        .child(text(format!("{value:.0}")).font(SMALL).color(look.muted));
    let slider = Slider::new(key, value)
        .range(range[0]..=range[1])
        .step(1.0)
        .label(name)
        .hide_label()
        .fill()
        .on_change(move |app: &mut App, value, _| change(app, value))
        .build(&look.kit);
    col().w_full().gap(5.0).child(head).child(slider)
}

fn adjust(it: Adjust, look: &Look) -> El {
    let part = |key, name, value: f32, change: fn(&mut Adjust, f32)| {
        slide(look, key, name, value * 100.0, [-100.0, 100.0], move |app, value| {
            let mut it = it;
            change(&mut it, value / 100.0);
            set(app, Asking::Adjust(it));
        })
    };
    let hue = slide(look, "adjust-hue", "Hue", it.hue, [-180.0, 180.0], move |app, hue| {
        set(app, Asking::Adjust(Adjust { hue, ..it }));
    });
    col()
        .w_full()
        .gap(12.0)
        .child(hue)
        .child(part("adjust-color", "Saturation", it.saturation, |it, to| it.saturation = to))
        .child(part("adjust-light", "Brightness", it.light, |it, to| it.light = to))
        .child(part("adjust-contrast", "Contrast", it.contrast, |it, to| it.contrast = to))
}

fn switch(
    look: &Look,
    key: &'static str,
    name: &'static str,
    is_on: bool,
    act: impl Fn(&mut App) + 'static,
) -> El {
    let it = look.switch(is_on, name, act).key(key);
    row()
        .w_full()
        .items_center()
        .child(text(name).font(SMALL).color(look.soft))
        .child(el().grow(1.0))
        .child(it)
}

fn colored(look: &Look, name: &str, color: Rgba) -> El {
    row()
        .w_full()
        .items_center()
        .child(text(name.to_owned()).font(SMALL).color(look.soft))
        .child(el().grow(1.0))
        .child(el().size(34.0, 18.0).radius(5.0).fill(srgb(color)).border(1.0, look.edge))
}

fn outline(it: Outline, look: &Look) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(colored(look, "Use Foreground Color", it.color))
        .child(switch(look, "inside", "Inside", it.is_inside, move |app| {
            set(app, Asking::Outline(Outline { is_inside: !it.is_inside, ..it }));
        }))
        .child(switch(look, "square", "Include corners", it.is_square, move |app| {
            set(app, Asking::Outline(Outline { is_square: !it.is_square, ..it }));
        }))
}

fn replace([from, to]: [Rgba; 2], far: u8, look: &Look) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(colored(look, "Color", from))
        .child(colored(look, "becomes", to))
        .child(slide(look, "far", "Tolerance", far.into(), [0.0, 255.0], move |app, value| {
            set(app, Asking::Replace([from, to], value as u8));
        }))
}

fn lettering(app: &App, it: Lettering, look: &Look, layer: &mut Vec<El>) -> El {
    let words = TextInput::new(&app.art.letters)
        .label("Text")
        .text_style(SMALL)
        .height(28.0)
        .width(None)
        .on_edit(|app: &mut App| &mut app.art.letters)
        .on_change(|app: &mut App, _: &mut Tx| {
            app.change_sprite(|editor, art| act::try_out(editor, art));
        })
        .on_key_preview(|app: &mut App, key, tx: &mut Tx| {
            match key.key {
                Key::Enter => _ = app.change_sprite(act::answer),
                Key::Escape => {
                    app.change_sprite(|editor, art| {
                        art.asking = None;
                        editor.document.cancel();
                    });
                }
                _ => return false,
            }
            tx.blur();
            true
        })
        .build(&look.kit)
        .key(LETTERS);
    let font = app.art.fonts.get(it.font).map_or("", |it| &it.name);
    let font = drop_down(look, font, "Font").key("font").w(120.0);
    let mut fonts = popup_menu(app, "font-menu", Popup::Font, font).min_width(150.0);
    for (at, font) in app.art.fonts.iter().enumerate() {
        let item = super::choice(&*font.name, move |app, _| {
            set(app, Asking::Text(Lettering { font: at, ..it }));
        });
        fonts = fonts.item(item.radio(at == it.font));
    }
    let size = Number {
        key: "letters-size",
        name: "Size",
        value: it.size,
        range: [4, MOST_SIZE],
        wide: 76.0,
        unit: "px",
    };
    let size = number(app, look, size, move |app, size| {
        // Another number may have been set since this was drawn.
        if let Some(Asking::Text(now)) = app.art.asking {
            set(app, Asking::Text(Lettering { size, ..now }));
        }
    });
    let named = |name: &str, it: El| {
        row()
            .w_full()
            .items_center()
            .child(text(name.to_owned()).font(SMALL).color(look.soft))
            .child(el().grow(1.0))
            .child(it)
    };
    col()
        .w_full()
        .gap(10.0)
        .child(words)
        .child(named("Font", fonts.build(&look.kit, layer)))
        .child(named("Size", size))
        .child(switch(look, "letters-smooth", "Antialiasing", it.is_smooth, move |app| {
            set(app, Asking::Text(Lettering { is_smooth: !it.is_smooth, ..it }));
        }))
}

/// The picture that is drawn after. It is done as it is set.
fn reference(app: &App, editor: &Editor, look: &Look) -> Option<El> {
    let it = editor.sprite().reference.as_ref()?;
    fn change(app: &mut App, name: &'static str, edit: impl FnOnce(&mut Reference)) {
        app.change_sprite(|editor, _| {
            editor.document.slide(name, |sprite| {
                if let Some(it) = &mut sprite.reference {
                    edit(it);
                }
            });
        });
    }
    let side = |part: usize| {
        let it = Number {
            key: ["reference-x", "reference-y", "reference-width"][part],
            name: ["X", "Y", "Width"][part],
            value: [it.at[0], it.at[1], it.width][part],
            range: if part < 2 { [-MOST_SIDE, MOST_SIDE] } else { [1, MOST_SIDE] },
            wide: 48.0,
            unit: "",
        };
        let field = number(app, look, it, move |app, value| match part {
            2 => change(app, "Scale Reference Image", |it| {
                // It grows from its middle.
                let was = it.area();
                it.width = value;
                let is = it.area();
                it.at = [was.x + (was.w - is.w) / 2, was.y + (was.h - is.h) / 2];
            }),
            _ => change(app, "Move Reference Image", |it| it.at[part] = value),
        });
        let name = text(["X", "Y", "W"][part]).font(SMALL).color(look.muted);
        row().gap(5.0).items_center().child(name).child(field)
    };
    let opacity = f32::from(it.opacity) * 100.0 / 255.0;
    let opacity =
        slide(look, "reference-opacity", "Opacity", opacity.round(), [0.0, 100.0], |app, value| {
            change(app, "Reference Image Opacity", |it| {
                it.opacity = (value * 255.0 / 100.0).round() as u8;
            });
        });
    let button = |key, name, act: fn(&mut App, &mut Tx)| {
        Button::new(name)
            .variant(ButtonVariant::Neutral)
            .on_press(act)
            .build(&look.kit)
            .key(key)
            .grow(1.0)
    };
    let more = row()
        .w_full()
        .gap(8.0)
        .child(button("reference-replace", "Replace…", |app, tx| app.open_reference(tx)))
        .child(button("reference-remove", "Remove", |app, _| {
            app.change_sprite(|editor, art| {
                art.asking = None;
                editor.document.edit("Remove Reference Image", |sprite| sprite.reference = None);
            });
        }));
    let words = "Drag on the canvas to move it. It isn't exported.";
    let is_visible = it.is_visible;
    Some(
        col()
            .w_full()
            .gap(12.0)
            .child(row().w_full().justify_between().children((0..3).map(side)))
            .child(opacity)
            .child(switch(look, "reference-shown", "Visible", is_visible, move |app| {
                let name = if is_visible { "Hide Reference Image" } else { "Show Reference Image" };
                change(app, name, |it| it.is_visible = !is_visible);
            }))
            .child(more)
            .child(text(words).font(SMALL).color(look.muted).wrap()),
    )
}

/// Two numbers beside each other.
fn sides(
    app: &App,
    look: &Look,
    size: [i32; 2],
    change: impl Fn(&mut App, [i32; 2], usize) + Clone + 'static,
) -> El {
    let side = |part: usize| {
        let it = Number {
            key: ["asked-width", "asked-height"][part],
            name: ["Width", "Height"][part],
            value: size[part],
            range: [1, MOST_SIDE],
            wide: 76.0,
            unit: "px",
        };
        let change = change.clone();
        let field = number(app, look, it, move |app, value| {
            let mut size = size;
            size[part] = value;
            change(app, size, part);
        });
        row()
            .w_full()
            .items_center()
            .child(text(it.name).font(SMALL).color(look.soft))
            .child(el().grow(1.0))
            .child(field)
    };
    col().w_full().gap(8.0).child(side(0)).child(side(1))
}

fn canvas_size(app: &App, editor: &Editor, size: [i32; 2], at: [i32; 2], look: &Look) -> El {
    let area = editor.sprite().area();
    let spot = |x: i32, y: i32| {
        let is_it = at == [x, y];
        let fill = if is_it { look.blue.ink } else { look.select };
        row()
            .key(format!("spot {x} {y}"))
            .role("radio")
            .focusable(true)
            .label(format!(
                "{} {}",
                ["Top", "Center", "Bottom"][y as usize],
                ["left", "center", "right"][x as usize]
            ))
            .checked(is_it)
            .size(26.0, 20.0)
            .center()
            .radius(5.0)
            .hover(look.hover)
            .child(el().size(12.0, 12.0).radius(3.5).fill(fill))
            .on_press(move |app: &mut App| set(app, Asking::Size(size, [x, y])))
    };
    let spots = (0..3).map(|y| row().children((0..3).map(|x| spot(x, y))));
    let [more, tall] = [size[0] - area.w, size[1] - area.h];
    let signed = |it: i32| if it > 0 { format!("+{it}") } else { it.to_string() };
    col()
        .w_full()
        .gap(12.0)
        .child(sides(app, look, size, move |app, size, _| {
            set(app, Asking::Size(size, at));
        }))
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col().child(text("Anchor").font(SMALL).color(look.soft)).child(
                        text(format!("{} × {}", signed(more), signed(tall)))
                            .font(SMALL)
                            .color(look.muted),
                    ),
                )
                .child(el().grow(1.0))
                .child(roams(col()).role("radiogroup").label("Anchor").children(spots)),
        )
}

fn scale(app: &App, editor: &Editor, size: [i32; 2], look: &Look) -> El {
    let area = editor.sprite().area();
    let times = [1, 2, 3, 4].map(|by| {
        let size = [area.w * by, area.h * by].map(|it| it.min(MOST_SIDE));
        let is_it = size == shown_size(app);
        let name = format!("{by}×");
        let it = row()
            .key(name.clone())
            .role("radio")
            .focusable(true)
            .label(name.clone())
            .checked(is_it)
            .h(24.0)
            .grow(1.0)
            .center()
            .radius(6.0)
            .child(text(name).font(SMALL).color(look.soft))
            .on_press(move |app: &mut App| set(app, Asking::Scale(size)));
        if is_it { look.raise(it, 6.0) } else { it.hover(look.hover) }
    });
    col()
        .w_full()
        .gap(12.0)
        .child(sides(app, look, size, move |app, mut size, part| {
            // It keeps its shape.
            let (one, other) = ([area.w, area.h][part], [area.w, area.h][1 - part]);
            size[1 - part] = (size[part] * other + one / 2) / one;
            set(app, Asking::Scale(size.map(|it| it.clamp(1, MOST_SIDE))));
        }))
        .child(
            roams(row().key("times"))
                .role("radiogroup")
                .label("Scale")
                .w_full()
                .gap(4.0)
                .children(times),
        )
}

fn shown_size(app: &App) -> [i32; 2] {
    match app.art.asking {
        Some(Asking::Scale(size)) => size,
        _ => [0, 0],
    }
}

fn split(app: &App, editor: &Editor, size: [i32; 2], look: &Look) -> El {
    let area = editor.sprite().area();
    let count = [area.w / size[0], area.h / size[1]];
    let words = match count {
        [0, _] | [_, 0] => "A frame can't be larger than the sheet.".to_owned(),
        [across, down] => {
            format!("{} frames in {across} columns and {down} rows.", across * down)
        }
    };
    col()
        .w_full()
        .gap(10.0)
        .child(sides(app, look, size, |app, size, _| set(app, Asking::Split(size))))
        .child(text(words).font(SMALL).color(look.muted).wrap())
}
