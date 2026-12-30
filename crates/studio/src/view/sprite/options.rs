//! What is set about the tool that is taken, over the canvas.

use rune::{El, Icon, Shape, Tx, col, el, icon, row, text};
use rune_kit::{Placement, Popover, SegmentedControl, Slider};
use studio_core::sprite::{Area, Brush, Ink, Join, MOST_SIZE, Slice, Tip, Tool};

use super::{
    FIELD, Number, act_button, act_item, divider, drop_down, number, one_of, popup_menu, toggle,
};
use crate::act::{Act, held, tip_name};
use crate::app::App;
use crate::art::{Editor, Popup};
use crate::commands::Command;
use crate::icons;
use crate::parts::Off;
use crate::theme::*;
use crate::view::field::field;
use crate::view::keys::roams;
use crate::view::tiles::modes;

/// How tall the band is.
const TALL: f32 = 38.0;

pub fn options(app: &App, editor: &Editor, look: &Look, layer: &mut Vec<El>) -> El {
    let art = &app.art;
    let tools = &art.tools;
    let tool = tools.tool;
    let mut left = row()
        .key("options-left")
        .gap(5.0)
        .items_center()
        .grow(1.0)
        .w(0.0)
        .scroll_x()
        .scroll_fade(rune::ScrollFade::strength(20.0));
    if tool.has_brush() && tool != Tool::Contour && tool != Tool::Polygon {
        left = left.child(brush(app, look, layer));
    }
    if tool.has_ink() {
        left = left.child(ink(app, look, layer));
    }
    if tool.has_ink() || tool == Tool::Eraser {
        let opacity = i32::from(tools.opacity) * 100 / 255;
        let it = Number {
            key: "opacity",
            name: "Opacity",
            value: opacity,
            range: [1, 100],
            wide: 60.0,
            unit: "%",
        };
        left = left.child(number(app, look, it, |app, value| {
            app.art.tools.opacity = (value * 255 / 100) as u8;
        }));
    }
    let more = match tool {
        Tool::Pencil => vec![
            divider(look),
            toggle(look, "perfect", &icons::CURVE, "Pixel-Perfect", tools.is_perfect, |app, _| {
                app.art.tools.is_perfect = !app.art.tools.is_perfect
            }),
            calm(app, look),
        ],
        Tool::Eraser => vec![calm(app, look)],
        Tool::Spray => vec![
            divider(look),
            named(look, "Radius", spray(app, look, 0)),
            named(look, "Flow", spray(app, look, 1)),
        ],
        Tool::Contour | Tool::Polygon => vec![
            divider(look),
            toggle(look, "solid", &icons::BUCKET, "Fill Shape", tools.is_solid, |app, _| {
                app.art.tools.is_solid = !app.art.tools.is_solid;
            }),
        ],
        Tool::Rectangle | Tool::Ellipse => {
            let filled =
                toggle(look, "filled", &icons::BUCKET, "Fill Shape", tools.is_filled, |app, _| {
                    app.art.tools.is_filled = !app.art.tools.is_filled
                });
            let mut all = vec![divider(look), filled];
            if tool == Tool::Rectangle {
                let it = Number {
                    key: "round",
                    name: "Corner radius",
                    value: tools.round,
                    range: [0, 64],
                    wide: 50.0,
                    unit: "",
                };
                all.push(icon(&icons::ROUND, 14.0).color(look.muted).ml(4.0));
                all.push(number(app, look, it, |app, value| app.art.tools.round = value));
            }
            all
        }
        Tool::Fill => vec![divider(look), flood(app, look)],
        Tool::Gradient => vec![divider(look), gradient(app, look)],
        Tool::Wand => vec![joins(app, look), divider(look), flood(app, look)],
        Tool::Select if editor.sheet.is_some() => vec![by_tile(app, look), joins(app, look)],
        _ if tool.selects() => vec![joins(app, look)],
        Tool::Move if editor.sheet.is_some() && tools.is_in_tile => {
            let words = "Drag to move the contents of the tile.";
            vec![text(words).font(SMALL).color(look.muted).pl(4.0)]
        }
        Tool::Move => vec![
            toggle(
                look,
                "auto",
                &icons::SELECT_ONE,
                "Auto-Select Layer",
                tools.is_auto,
                |app, _| app.art.tools.is_auto = !app.art.tools.is_auto,
            ),
            smooth(app, look),
            divider(look),
            turn(app, look, "flip-across", Act::FlipAcross),
            turn(app, look, "flip-down", Act::FlipDown),
            turn(app, look, "turn-left", Act::TurnLeft),
            turn(app, look, "turn-right", Act::TurnRight),
        ],
        Tool::Picker => vec![all_layers(app, look)],
        Tool::Slice => slice(app, editor, look),
        _ => vec![],
    };
    left = left.children(more);
    let words = match tool {
        Tool::Hand => "Drag to pan. Hold Space to pan with any tool.",
        Tool::Zoom => "Click to zoom in, right-click to zoom out.",
        Tool::Text => "Click to place text.",
        Tool::Slice if editor.document.slice().is_none() => "Drag to create a slice.",
        _ => "",
    };
    if !words.is_empty() {
        left = left.child(text(words).font(SMALL).color(look.muted).pl(4.0));
    }
    let again = &tools.again;
    let right = row()
        .key("options-right")
        .items_center()
        .child(
            look.icon_button("save", &icons::SAVE, "Save", |app, _| app.save_shown())
                .help_keys(Command::Save.keys())
                .off(!app.is_changed()),
        )
        .child(act_button(app, look, "undo", Act::Undo, false))
        .child(act_button(app, look, "redo", Act::Redo, false))
        .child(divider(look))
        .child(act_button(app, look, "mirror", Act::Mirror, again.across.is_some()))
        .child(act_button(app, look, "mirror-y", Act::MirrorDown, again.down.is_some()))
        .children(
            editor
                .sheet
                .as_ref()
                .map(|_| act_button(app, look, "in-tile", Act::InTile, tools.is_in_tile)),
        )
        .child(act_button(app, look, "tiles", Act::Tiles, again.tiles_across))
        .child(act_button(app, look, "grid", Act::Grid, art.has_grid))
        .child(more_menu(app, look, layer));
    row()
        .key("options")
        .w_full()
        .h(TALL)
        .pl(8.0)
        .pr(5.0)
        .gap(8.0)
        .items_center()
        .fill(look.page)
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .children(editor.sheet.as_ref().map(|_| modes(app, look)))
        .children(editor.sheet.as_ref().map(|_| divider(look)))
        .child(left)
        .child(right)
}

/// The slice that is chosen.
fn slice(app: &App, editor: &Editor, look: &Look) -> Vec<El> {
    let Some(it) = editor.document.at_slice() else { return Vec::new() };
    let change = |app: &mut App, name, edit: &dyn Fn(&mut Slice)| {
        app.change_sprite(|editor, _| editor.document.change_slice(name, edit));
    };
    let key = format!("slice-name {}", editor.document.slice().unwrap_or(0));
    let name = field(app, look, &key, "Name", &it.name, move |app, words| {
        change(app, "Rename Slice", &|it| it.name = words.to_owned());
    });
    let side = |part: usize| {
        let Area { x, y, w, h } = it.area;
        let whole = editor.sprite().area();
        let size = [whole.w, whole.h][part % 2];
        let it = Number {
            key: ["slice-x", "slice-y", "slice-width", "slice-height"][part],
            name: ["X", "Y", "Width", "Height"][part],
            value: [x, y, w, h][part],
            range: if part < 2 { [0, size - 1] } else { [1, size] },
            wide: 46.0,
            unit: "",
        };
        let number = number(app, look, it, move |app, value| {
            let name = if part < 2 { "Move Slice" } else { "Resize Slice" };
            change(app, name, &|it| {
                let area = &mut it.area;
                *[&mut area.x, &mut area.y, &mut area.w, &mut area.h][part] = value;
            });
        });
        named(look, ["X", "Y", "W", "H"][part], number)
    };
    let delete = look
        .icon_button("delete-slice", &icons::DELETE, "Delete Slice", |app, _| {
            app.change_sprite(|editor, _| editor.document.delete_slice());
        })
        .help_keys(Act::Delete.keys());
    let mut all = vec![row().w(120.0).child(name), divider(look)];
    all.extend((0..4).map(side));
    all.extend([divider(look), delete]);
    all
}

/// Whether whole tiles are chosen.
fn by_tile(app: &App, look: &Look) -> El {
    let is_on = app.art.tools.is_by_tile;
    toggle(look, "by-tile", &icons::GRID, "Snap to Tiles", is_on, |app, _| {
        app.art.tools.is_by_tile = !app.art.tools.is_by_tile;
    })
}

fn named(look: &Look, name: &str, it: El) -> El {
    row()
        .gap(5.0)
        .items_center()
        .child(text(name.to_owned()).font(SMALL).color(look.soft).pl(4.0))
        .child(it)
}

/// The shape of a brush, as large as there is room.
pub fn tip(brush: &Brush, look: &Look, side: f32) -> El {
    let shown = Brush { size: brush.size.min(16), ..brush.clone() };
    let pixels = shown.pixels();
    let most = |part: usize| pixels.iter().map(|it| it[part]).max().unwrap_or(0);
    let least = |part: usize| pixels.iter().map(|it| it[part]).min().unwrap_or(0);
    let (left, top) = (least(0), least(1));
    let many = (most(0) - left + 1).max(most(1) - top + 1).max(3) as f32;
    let one = side / many;
    let from = [most(0) - left + 1, most(1) - top + 1].map(|it| (side - it as f32 * one) / 2.0);
    let mut shape = Shape::new();
    for at in &pixels {
        let color = match brush.tip {
            Tip::Picture(_) => shown.color(*at).map_or(look.ink, super::srgb),
            _ => look.ink,
        };
        let [x, y] = [at[0] - left, at[1] - top].map(|it| it as f32 * one);
        shape = shape.rect([from[0] + x, from[1] + y, one, one], color);
    }
    el().size(side, side).shape(shape).a11y_hidden()
}

fn brush(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let brush = app.art.tools.held();
    let it = row()
        .key("brush")
        .role("button")
        .focusable(true)
        .label("Brush")
        .help("Brush")
        .h(FIELD)
        .px(5.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .border(1.0, look.line)
        .hover(look.hover)
        .child(tip(brush, look, 14.0))
        .child(icon(&icons::CHEVRON_DOWN, 11.0).color(look.muted))
        .on_press(|app: &mut App| {
            let is_open = app.art.popup == Some(Popup::Brush);
            app.art.popup = (!is_open).then_some(Popup::Brush);
        });
    let is_picture = matches!(brush.tip, Tip::Picture(_));
    let size = Number {
        key: "size",
        name: "Brush size",
        value: brush.size,
        range: [1, MOST_SIZE],
        wide: 58.0,
        unit: "px",
    };
    let mut both = row().gap(5.0).items_center();
    if app.art.popup != Some(Popup::Brush) {
        both = both.child(it);
    } else {
        let body = brush_page(app, brush, look);
        both = both.child(
            Popover::new("brush-page")
                .label("Brush")
                .trigger(it)
                .placement(Placement::BottomStart)
                .padding(12.0)
                .open(true)
                .on_close(|app: &mut App| app.art.popup = None)
                .child(body)
                .build(&look.kit, layer),
        );
    }
    if is_picture {
        return both;
    }
    both.child(number(app, look, size, |app, value| {
        app.art.tools.held_mut().size = value;
    }))
}

fn brush_page(app: &App, brush: &Brush, look: &Look) -> El {
    let tips = [Tip::Round, Tip::Square, Tip::Line];
    let at = tips.iter().position(|it| *it == brush.tip);
    let choice = |tip: Tip| {
        let shown = Brush { tip: tip.clone(), size: 9, angle: 45 };
        let shown = if tip == Tip::Square { Brush { angle: 0, ..shown } } else { shown };
        let is_it = brush.tip == tip;
        let name = tip_name(&shown);
        let it = col()
            .key(name)
            .role("radio")
            .focusable(true)
            .label(name)
            .checked(is_it)
            .size(66.0, 52.0)
            .center()
            .gap(5.0)
            .radius(CONTROL)
            .child(self::tip(&shown, look, 18.0))
            .child(text(name).font(KEY).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| {
                app.art.tools.held_mut().tip = tip.clone();
            });
        if is_it { look.raise(it, CONTROL) } else { it.hover(look.hover) }
    };
    let slide = |key: &'static str, name: &str, value: f32, range: [f32; 2], unit: &str| {
        let words = format!("{}{unit}", value as i32);
        let head = row()
            .w_full()
            .child(text(name.to_owned()).font(SMALL).color(look.soft))
            .child(el().grow(1.0))
            .child(text(words).font(SMALL).color(look.muted));
        let slider = Slider::new(key, value).range(range[0]..=range[1]).step(1.0).label(name);
        let slider = slider.hide_label().fill().on_change(move |app: &mut App, value, _| {
            let brush = app.art.tools.held_mut();
            if key == "brush-size" { brush.size = value as i32 } else { brush.angle = value as i32 }
        });
        col().w_full().gap(5.0).child(head).child(slider.build(&look.kit))
    };
    let mut page = col()
        .w(210.0)
        .gap(12.0)
        .child(
            roams(row().key("tips"))
                .role("radiogroup")
                .label("Brush shape")
                .w_full()
                .gap(6.0)
                .children(tips.map(choice)),
        )
        .child(slide("brush-size", "Size", brush.size as f32, [1.0, 64.0], " px"));
    if at != Some(0) {
        page = page.child(slide("brush-angle", "Angle", brush.angle as f32, [0.0, 180.0], "°"));
    }
    let is_pressed = app.art.tools.is_pressed;
    let pen = look.switch(is_pressed, "Pen pressure changes size", |app: &mut App| {
        app.art.tools.is_pressed = !app.art.tools.is_pressed;
    });
    page.child(look.rule())
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Pen pressure changes size").font(SMALL).color(look.soft))
                .child(el().grow(1.0))
                .child(pen.key("pen")),
        )
        .child(text(from_selection()).font(SMALL).color(look.muted).wrap())
}

fn ink(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let now = app.art.tools.ink;
    let trigger = drop_down(look, now.title(), "Ink").key("ink");
    let mut menu = popup_menu(app, "ink-menu", Popup::Ink, trigger).min_width(220.0);
    for ink in Ink::ALL {
        let about = match ink {
            Ink::Paint => "Paints over existing pixels",
            Ink::Replace => "Replaces pixels, including with transparency",
            Ink::Keep => "Paints only on existing pixels",
            Ink::Behind => "Paints behind existing pixels",
            Ink::Shade => "Steps through the selected palette colors",
        };
        menu = menu.item(
            super::choice(ink.title(), move |app, _| app.art.tools.ink = ink)
                .description(about)
                .radio(ink == now),
        );
    }
    menu.build(&look.kit, layer)
}

fn calm(app: &App, look: &Look) -> El {
    let it = Number {
        key: "calm",
        name: "Stroke stabilizer",
        value: app.art.tools.calm as i32,
        range: [0, 32],
        wide: 46.0,
        unit: "",
    };
    named(
        look,
        "Stabilizer",
        number(app, look, it, |app, value| {
            app.art.tools.calm = value as f32;
        }),
    )
}

fn spray(app: &App, look: &Look, part: usize) -> El {
    let it = Number {
        key: if part == 0 { "spray-reach" } else { "spray-flow" },
        name: if part == 0 { "Spray radius" } else { "Spray flow" },
        value: app.art.tools.spray[part],
        range: [1, 64],
        wide: 48.0,
        unit: "",
    };
    number(app, look, it, move |app, value| app.art.tools.spray[part] = value)
}

fn all_layers(app: &App, look: &Look) -> El {
    toggle(
        look,
        "all-layers",
        &icons::ALL_LAYERS,
        "Sample All Layers",
        app.art.tools.is_all_layers,
        |app, _| app.art.tools.is_all_layers = !app.art.tools.is_all_layers,
    )
}

fn flood(app: &App, look: &Look) -> El {
    let flood = app.art.tools.flood;
    let it = Number {
        key: "tolerance",
        name: "Tolerance",
        value: flood.tolerance.into(),
        range: [0, 255],
        wide: 50.0,
        unit: "",
    };
    let slanted =
        toggle(look, "slanted", &icons::LINE, "Include Diagonals", flood.is_slanted, |app, _| {
            app.art.tools.flood.is_slanted = !app.art.tools.flood.is_slanted
        });
    row()
        .gap(3.0)
        .items_center()
        .child(named(
            look,
            "Tolerance",
            number(app, look, it, |app, value| {
                app.art.tools.flood.tolerance = value as u8;
            }),
        ))
        .child(toggle(look, "joined", &icons::JOIN, "Contiguous", flood.is_joined, |app, _| {
            app.art.tools.flood.is_joined = !app.art.tools.flood.is_joined
        }))
        .child(slanted.off(!flood.is_joined))
        .child(all_layers(app, look))
}

fn gradient(app: &App, look: &Look) -> El {
    let tools = &app.art.tools;
    let kind = SegmentedControl::new(&["Line", "Circle"], Some(usize::from(tools.is_radial)))
        .key("gradient-kind")
        .label("Gradient type")
        .fit()
        .on_pick(|app: &mut App, at, _| app.art.tools.is_radial = at == 1)
        .build(&look.kit);
    let sizes = [0, 2, 4, 8];
    let at = sizes.iter().position(|it| *it == tools.pattern);
    let pattern = SegmentedControl::new(&["Smooth", "2 × 2", "4 × 4", "8 × 8"], at)
        .key("gradient-pattern")
        .label("Dithering")
        .fit()
        .on_pick(move |app: &mut App, at, _| app.art.tools.pattern = sizes[at])
        .build(&look.kit);
    row().gap(8.0).items_center().child(kind).child(pattern)
}

/// How a brush is made of what is drawn, with the keys that do it.
fn from_selection() -> String {
    let keys = Command::Sprite(Act::ToBrush).keys().unwrap_or_default();
    format!("Select an area and press {keys} to use it as a brush.")
}

fn joins(app: &App, look: &Look) -> El {
    let button = |key, image: &'static Icon, name, join: Join| {
        one_of(look, key, image, name, app.art.tools.join == join, move |app, _| {
            app.art.tools.join = join;
        })
        .help_keys(held(join))
    };
    row()
        .key("joins")
        .items_center()
        .child(button("join-new", &icons::SELECT, "New Selection", Join::Replace))
        .child(button("join-add", &icons::JOIN, "Add to Selection", Join::Add))
        .child(button("join-take", &icons::TAKE, "Subtract from Selection", Join::Take))
        .child(button("join-both", &icons::BOTH, "Intersect with Selection", Join::Both))
}

fn smooth(app: &App, look: &Look) -> El {
    toggle(look, "smooth", &icons::CURVE, "Smooth Rotation", app.art.tools.is_smooth, |app, _| {
        app.art.tools.is_smooth = !app.art.tools.is_smooth
    })
}

fn turn(app: &App, look: &Look, key: &'static str, act: Act) -> El {
    act_button(app, look, key, act, false)
}

/// Everything else that can be done to the sprite.
fn more_menu(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger =
        look.icon_button("more", &icons::MORE, "More Actions", |_: &mut App, _: &mut Tx| {});
    let mut menu = popup_menu(app, "more-menu", Popup::More, trigger)
        .label("Canvas")
        .placement(Placement::BottomEnd)
        .min_width(250.0);
    let groups: [&[Act]; 6] = [
        &[Act::Size, Act::Scale, Act::Crop, Act::Trim, Act::Turn, Act::Flip],
        &[Act::Adjust, Act::Replace, Act::Outline, Act::Colors],
        &[Act::ChooseAll, Act::Invert, Act::Grow, Act::Shrink, Act::Border, Act::ToBrush],
        &[Act::Reference, Act::Onion, Act::Preview, Act::Timeline],
        &[Act::Split],
        &[Act::ExportSheet, Act::ExportGif],
    ];
    for (at, group) in groups.into_iter().enumerate() {
        if at > 0 {
            menu = menu.separator();
        }
        for act in group {
            menu = menu.item(act_item(app, *act));
        }
        if group.contains(&Act::Split) {
            let of_tiles = [Command::MarkTiles, Command::ReplaceTiles, Command::EditOutside];
            let can = of_tiles.into_iter().filter(|it| it.can(app));
            menu = can.fold(menu, |menu, it| menu.item(it.item(app)));
        }
    }
    menu.build(&look.kit, layer)
}
