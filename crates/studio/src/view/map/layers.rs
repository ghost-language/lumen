//! The layers, to the left of the map, with what is to be known of the one that is worked on.

use rune::{Color, Drag, El, Phase, PointerPress, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ColorPicker, Hsv, MenuItem, Placement, Popover, ScrollBar,
    SegmentedControl, TextInput, context_menu,
};
use studio_core::map::{
    Collision, Content, MOST_PARALLAX, MOST_TILES, Map, MapLayer, MapObject, MapValue, NO_TINT,
};
use studio_core::sprite::{Rgba, color, hex};

use super::{act_item, color_of, objects, offered, popup_menu, tile_items};
use crate::act::seen;
use crate::app::App;
use crate::icons;
use crate::map_act::{MapAct, object_field, resize};
use crate::maps::{Listed, MapEditor, MapPopup};
use crate::parts::{grouped, line};
use crate::theme::*;
use crate::view::field::{field, field_before};
use crate::view::keys::roams;
use crate::view::sprite::{FIELD, Number, drop_down, number, srgb};

/// How wide they are, and how tall one is.
const WIDE: f32 = 204.0;
const ROW: f32 = 28.0;
const PAD: f32 = 10.0;
/// How large what stands for an object in the list is.
const MARK: f32 = 18.0;

pub fn layers(app: &App, editor: &MapEditor, look: &Look, layer: &mut Vec<El>) -> El {
    let map = editor.map();
    // The uppermost is the first one.
    let rows = (0..map.layers.len()).rev().map(|at| layer_row(app, editor, look, at));
    let none = map.layers.is_empty().then(|| {
        let words = "No layers yet. Click + to add one.";
        text(words).font(SMALL).color(look.muted).wrap().px(PAD).py(8.0)
    });
    let list = col().key("layer-list").w_full().px(4.0).py(4.0).gap(1.0).children(rows);
    let list = roams(list).focus_group_active(format!("map-layer {}", editor.document.layer()));
    let list = menu(app, look, Listed::Layer, list.children(none), layer);
    let about = editor.document.at_layer().map(|it| match &it.content {
        Content::Tiles { collision, .. } => of_tiles(app, editor, look, it, *collision, layer),
        Content::Objects(_) => of_objects(app, editor, look, it, layer),
    });
    col()
        .key("layers")
        .w(WIDE)
        .h_full()
        .fill(look.page)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.line)
        .child(head(app, look, layer))
        .child(
            col()
                .key("layers-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar_styled(look.bar()),
        )
        .children(about)
}

fn head(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = look.icon_button("new-layer", &icons::PLUS, "New Layer", |_, _| {});
    let menu = popup_menu(app, "new-layer", MapPopup::NewLayer, trigger).min_width(210.0);
    let menu = tile_items(app, menu.group_label("Tileset"), |app, tiles| {
        app.add_layer(Some(tiles));
    });
    let menu = menu.separator().item(act_item(app, MapAct::Objects));
    row()
        .w_full()
        .h(34.0)
        .pl(PAD + 2.0)
        .pr(5.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(text("Layers").font(HEADING).color(look.soft).grow(1.0))
        .child(menu.build(&look.kit, layer))
}

/// The menu of a layer or an object, which is chosen while it is open.
pub fn menu(app: &App, look: &Look, listed: Listed, list: El, layer: &mut Vec<El>) -> El {
    let Some((_, point)) = app.map_art.menu.filter(|it| it.0 == listed) else { return list };
    let (key, groups): (_, &[&[MapAct]]) = match listed {
        Listed::Object | Listed::OutlinedObject => (
            "map-object-menu",
            &[&[MapAct::RenameObject, MapAct::OpenClass, MapAct::CopyObject], &[MapAct::Delete]],
        ),
        _ => (
            "map-layer-menu",
            &[
                &[MapAct::RenameLayer, MapAct::HideLayer, MapAct::CopyLayer],
                &[MapAct::Objects],
                &[MapAct::OpenTiles, MapAct::ShareTiles, MapAct::KeepTiles],
                &[MapAct::DeleteLayer],
            ],
        ),
    };
    let menu = context_menu(key, list, Some(point))
        .min_width(220.0)
        .on_close(|app: &mut App| app.map_art.menu = None);
    let groups = groups.iter().map(|group| group.iter().map(|act| offered(app, *act)));
    grouped(menu, groups).build(&look.kit, layer)
}

fn layer_row(app: &App, editor: &MapEditor, look: &Look, at: usize) -> El {
    let it = &editor.map().layers[at];
    let is_here = editor.document.layer() == at;
    let small = |key: &'static str, image, name: &'static str, color: Color| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(format!("{name} {}", it.name))
            .help(name)
            .size(20.0, 20.0)
            .center()
            .radius(4.0)
            .hover(look.select)
            .child(icon(image, 12.0).color(color))
    };
    let eye = if it.is_visible {
        small("eye", &icons::EYE, "Hide Layer", look.muted)
    } else {
        small("eye", &icons::EYE_OFF, "Show Layer", look.faint)
    };
    let is_seen = it.is_visible;
    let eye = eye.on_press(move |app: &mut App| {
        app.change_map(|it| {
            let document = &mut it.editor.document;
            document.edit_layer(seen(!is_seen), at, |it| it.is_visible = !is_seen);
        });
    });
    let lock = if it.is_locked {
        small("lock", &icons::LOCK, "Unlock Layer", look.faint)
    } else {
        small("lock", &icons::LOCK_OPEN, "Lock Layer", look.faint).group_opacity(0.0, 1.0)
    };
    let turn = if it.is_locked { "Unlock Layer" } else { "Lock Layer" };
    let lock = lock.on_press(move |app: &mut App| {
        app.change_map(|it| {
            it.editor.document.edit_layer(turn, at, |it| it.is_locked = !it.is_locked);
        });
    });
    let color = match (it.is_visible, is_here) {
        (false, _) => look.muted,
        (_, true) => look.ink,
        _ => look.soft,
    };
    let key = format!("map-layer {at}");
    let words = match &app.art.typing {
        Some(typed) if *typed == key => TextInput::new(&app.art.words)
            .label("Layer name")
            .text_style(SMALL)
            .height(20.0)
            .width(None)
            .on_edit(|app: &mut App| &mut app.art.words)
            .on_key_preview(move |app: &mut App, key: &rune::KeyEvent, tx: &mut Tx| {
                match key.key {
                    rune::Key::Enter => rename(app, at),
                    rune::Key::Escape => app.art.typing = None,
                    _ => return false,
                }
                tx.blur();
                true
            })
            .build(&look.kit)
            .key("layer-field")
            .on_focus_within_change(move |app: &mut App, is_in, _: &mut Tx| {
                if !is_in {
                    rename(app, at);
                }
            })
            .grow(1.0),
        _ => line(&it.name, SMALL, color).grow(1.0),
    };
    let image = if it.has_tiles() { &icons::GRID } else { &icons::OBJECTS };
    row()
        .key(key)
        .role("button")
        .focusable(true)
        .label(format!("Layer {}", it.name))
        .a11y_selected(is_here)
        .w_full()
        .h(ROW)
        .pl(4.0)
        .pr(4.0)
        .gap(4.0)
        .items_center()
        .radius(CONTROL)
        .fill(if is_here { look.select } else { Color::TRANSPARENT })
        .hover(if is_here { look.select } else { look.hover })
        .hover_group_pointer()
        .child(eye)
        .child(icon(image, 12.0).color(color).a11y_hidden())
        .child(words)
        .child(lock)
        .on_press(move |app: &mut App| {
            app.change_map(|it| {
                it.editor.document.settle();
                it.editor.document.go_to_layer(at);
            });
        })
        .on_double_press(|app: &mut App, tx: &mut Tx| MapAct::RenameLayer.run(app, tx))
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.change_map(|it| it.editor.document.go_to_layer(at));
            app.map_art.menu = Some((Listed::Layer, point));
        })
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            // One that is pulled goes over the one it is pulled to, or under it.
            let by = (drag.dy / (ROW + 1.0)).round() as i32;
            if matches!(drag.phase, Phase::Up) && !drag.cancelled() && by != 0 {
                app.change_map(|it| {
                    let last = it.editor.map().layers.len() as i32 - 1;
                    let to = (at as i32 - by).clamp(0, last) as usize;
                    it.editor.document.move_layer(at, to);
                });
            }
        })
}

fn rename(app: &mut App, at: usize) {
    if app.art.typing.take().is_none() {
        return;
    }
    let name = app.art.words.text.trim().to_owned();
    if name.is_empty() {
        return;
    }
    app.change_map(|it| {
        let is_taken = it
            .editor
            .map()
            .layers
            .iter()
            .enumerate()
            .any(|(other, layer)| other != at && layer.name == name);
        if is_taken {
            it.art.note = Some(format!("a layer named `{name}` already exists"));
            return;
        }
        it.editor.document.edit_layer("Rename Layer", at, |it| it.name = name);
    });
}

/// A part of the column, with what it is called.
fn part(look: &Look, name: &str) -> El {
    col()
        .w_full()
        .px(PAD)
        .pt(9.0)
        .pb(PAD)
        .gap(7.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(line(name, HEADING, look.soft).pl(2.0))
}

/// Something with its name before it.
fn named(look: &Look, name: &str, it: El) -> El {
    row()
        .w_full()
        .min_h(24.0)
        .gap(6.0)
        .items_center()
        .child(text(name.to_owned()).font(SMALL).color(look.soft).w(58.0).pl(2.0))
        .child(row().grow(1.0).w(0.0).justify_end().child(it))
}

/// What a layer says about where a player can go, in a word.
fn short(it: Collision) -> &'static str {
    match it {
        Collision::Tiles => "From Tileset",
        Collision::All => "All Tiles",
        Collision::Nothing => "None",
        Collision::Open => "Walkable",
    }
}

/// What the tiles of a layer are tinted with, which is picked in a card.
fn tint(app: &App, look: &Look, tint: Rgba, layer: &mut Vec<El>) -> El {
    let trigger = row()
        .key("tint")
        .role("button")
        .focusable(true)
        .label("Tint")
        .help("Tint")
        .h(FIELD)
        .pl(4.0)
        .pr(5.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .border(1.0, look.line)
        .hover(look.hover)
        .child(el().size(26.0, 14.0).radius(4.0).fill(srgb(tint)).border(1.0, look.edge))
        .child(icon(&icons::CHEVRON_DOWN, 11.0).color(look.muted).a11y_hidden())
        .on_press(move |app: &mut App| {
            let tools = &mut app.map_art;
            let is_open = tools.popup == Some(MapPopup::Tint);
            tools.popup = (!is_open).then_some(MapPopup::Tint);
            tools.tint = Hsv::from_srgb8([tint[0], tint[1], tint[2]]);
        });
    if app.map_art.popup != Some(MapPopup::Tint) {
        return trigger;
    }
    let set = |app: &mut App, color: Rgba| {
        app.change_map(|it| it.editor.document.slide_layer("Tint", |it| it.tint = color));
    };
    let picker = ColorPicker::new(app.map_art.tint)
        .size(218.0, 130.0)
        .on_change(move |app: &mut App, picked: Hsv, _: &mut Tx| {
            app.map_art.tint = picked;
            let [r, g, b] = picked.to_srgb8();
            set(app, [r, g, b, 255]);
        })
        .build(&look.kit)
        .key("tint-picker")
        .label("Tint");
    let figures = field(app, look, "tint-hex", "Hex", &hex(tint), move |app, words| {
        if let Some([r, g, b, _]) = color(words) {
            app.map_art.tint = Hsv::from_srgb8([r, g, b]);
            set(app, [r, g, b, 255]);
        }
    });
    let reset = Button::new("Reset")
        .variant(ButtonVariant::Neutral)
        .disabled(tint == NO_TINT)
        .on_press(move |app: &mut App, _: &mut Tx| {
            app.map_art.tint = Hsv::from_srgb8([255; 3]);
            set(app, NO_TINT);
        })
        .build(&look.kit)
        .key("tint-reset");
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().w(92.0).child(figures))
        .child(el().grow(1.0))
        .child(reset);
    Popover::new("tint-card")
        .label("Tint")
        .trigger(trigger)
        .placement(Placement::BottomStart)
        .padding(10.0)
        .open(true)
        .on_close(|app: &mut App| app.map_art.popup = None)
        .child(col().w(218.0).gap(10.0).child(picker).child(foot))
        .build(&look.kit, layer)
}

fn of_tiles(
    app: &App,
    editor: &MapEditor,
    look: &Look,
    it: &MapLayer,
    collision: Collision,
    layer: &mut Vec<El>,
) -> El {
    let at = editor.document.layer();
    let opacity = Number {
        key: "layer-opacity",
        name: "Opacity",
        value: (i32::from(it.opacity) * 100 + 127) / 255,
        range: [0, 100],
        wide: 64.0,
        unit: "%",
    };
    let opacity = number(app, look, opacity, move |app, value| {
        app.change_map(|it| {
            let to = (value * 255 / 100) as u8;
            it.editor.document.slide_layer("Opacity", |it| it.opacity = to);
        });
    });
    let trigger = drop_down(look, short(collision), "Collision")
        .help("Which tiles on this layer block movement")
        .key("collision")
        .max_w(116.0);
    let mut menu = popup_menu(app, "collision", MapPopup::Collision, trigger).min_width(250.0);
    for one in Collision::ALL {
        let item = MenuItem::new(one.title()).radio(one == collision);
        menu = menu.item(item.on_select(move |app: &mut App| {
            app.map_art.popup = None;
            app.change_map(|it| {
                it.editor.document.edit_layer("Collision", at, |it| {
                    if let Content::Tiles { collision, .. } = &mut it.content {
                        *collision = one;
                    }
                });
            });
        }));
    }
    let speed = |side: usize| {
        let it = Number {
            key: ["parallax-x", "parallax-y"][side],
            name: ["Horizontal parallax", "Vertical parallax"][side],
            value: it.parallax[side],
            range: [0, MOST_PARALLAX],
            wide: 57.0,
            unit: "%",
        };
        number(app, look, it, move |app, value| {
            app.change_map(|it| {
                it.editor.document.slide_layer("Parallax", |it| it.parallax[side] = value);
            });
        })
    };
    let speeds = row().gap(4.0).child(speed(0)).child(speed(1));
    let tint = tint(app, look, it.tint, layer);
    part(look, &it.name)
        .key("about-layer")
        .child(named(look, "Opacity", opacity))
        .child(named(look, "Tint", tint))
        .child(named(look, "Parallax", speeds))
        .child(named(look, "Collision", menu.build(&look.kit, layer)))
}

/// What stands for an object: a point or a box, in the color of its kind.
pub fn dot(it: &MapObject, look: &Look) -> El {
    let color = color_of(if it.kind.is_empty() { &it.name } else { &it.kind }, look);
    el().size(8.0, 8.0).radius(if it.is_point() { 4.0 } else { 2.0 }).fill(color)
}

/// What an object is called where they are listed.
pub fn called(it: &MapObject) -> &str {
    match (it.name.as_str(), it.kind.as_str()) {
        ("", "") => "Object",
        ("", kind) => kind,
        (name, _) => name,
    }
}

fn of_objects(
    app: &App,
    editor: &MapEditor,
    look: &Look,
    it: &MapLayer,
    layer: &mut Vec<El>,
) -> El {
    let (document, objects) = (&editor.document, it.objects());
    let of = document.layer();
    let entry = |(at, it): (usize, &MapObject)| {
        let is_it = document.object() == Some(at);
        let (mark, name) = (objects::mark(app, it, MARK, look), called(it));
        let typed = object_field(at);
        let words = if is_it && app.art.typing.as_deref() == Some(&typed) {
            let field = field(app, look, &typed, "Object name", &it.name, move |app, words| {
                // Another may be chosen by now.
                app.change_map(|it| {
                    let edit = |map: &mut Map| map.rename_object(of, at, words);
                    it.editor.document.edit("Rename Object", edit);
                });
            });
            row().grow(1.0).w(0.0).child(field)
        } else {
            line(name, SMALL, if is_it { look.ink } else { look.soft }).grow(1.0)
        };
        row()
            .key(format!("object {at}"))
            .role("button")
            .focusable(true)
            .label(format!("Object {name}"))
            .a11y_selected(is_it)
            .w_full()
            .h(24.0)
            .px(6.0)
            .gap(6.0)
            .items_center()
            .radius(CONTROL)
            .fill(if is_it { look.select } else { Color::TRANSPARENT })
            .hover(if is_it { look.select } else { look.hover })
            .child(mark)
            .child(words)
            .on_press(move |app: &mut App| {
                app.change_map(|it| it.editor.document.choose_object(Some(at)));
            })
            .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
                app.change_map(|it| it.editor.document.choose_object(Some(at)));
                app.map_art.menu = Some((Listed::Object, point));
            })
            .on_double_press(move |app: &mut App, _: &mut Tx| app.go_to_object(at))
    };
    let list = roams(col().w_full().gap(1.0)).children(objects.iter().enumerate().map(entry));
    let list = menu(app, look, Listed::Object, list, layer);
    let hint = objects.is_empty().then(|| {
        let words = "Named places for the game to find, such as a start point or a door. Drag \
            with the Object tool to add one.";
        text(words).font(SMALL).color(look.muted).wrap()
    });
    // There can be many of them, and as many layers.
    part(look, "Objects")
        .key("objects")
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
        .children(hint)
        .scroll_bar_styled(look.bar())
}

/// Changes the object that is chosen.
pub fn change(app: &mut App, name: &'static str, edit: impl FnOnce(&mut MapObject)) {
    app.change_map(|it| it.editor.document.edit_object(name, edit));
}

/// The object that is chosen, under the map: what it is, and what else is to be known of it.
pub fn of_object(
    app: &App,
    editor: &MapEditor,
    look: &Look,
    it: &MapObject,
    layer: &mut Vec<El>,
) -> El {
    let name = field(app, look, "object-name", "Name", &it.name, |app, words| {
        app.change_map(|it| it.editor.document.rename_object(words));
    });
    let kind = objects::kind(app, editor, look, it, layer);
    let side = |key: &'static str,
                name: &'static str,
                value: i32,
                least: i32,
                set: fn(&mut MapObject, i32)| {
        let it = Number { key, name, value, range: [least, 1 << 20], wide: 66.0, unit: "" };
        let field = number(app, look, it, move |app, value| {
            app.change_map(|it| it.editor.document.slide_object(name, |it| set(it, value)));
        });
        let letter = &name[..1];
        row()
            .gap(4.0)
            .items_center()
            .child(text(letter.to_owned()).font(SMALL).color(look.muted).w(12.0))
            .child(field)
    };
    let least = -(1 << 20);
    let at = row()
        .w_full()
        .justify_between()
        .child(side("object-x", "X", it.at[0], least, |it, to| it.at[0] = to))
        .child(side("object-y", "Y", it.at[1], least, |it, to| it.at[1] = to));
    let size = row()
        .w_full()
        .justify_between()
        .child(side("object-w", "Width", it.size[0], 0, |it, to| it.resize([to, it.size[1]])))
        .child(side("object-h", "Height", it.size[1], 0, |it, to| it.resize([it.size[0], to])));
    let is = [it.is_point(), it.corners.is_empty(), true].iter().position(|it| *it);
    let tile = editor.map().tile;
    let shape = SegmentedControl::new(&["Point", "Box", "Polygon"], is)
        .key("object-shape")
        .label("Shape")
        .icons(&[Some(&icons::CIRCLE_DOT), Some(&icons::SQUARE), Some(&icons::POLYGON)])
        .icon_size(14.0)
        .icon_only(true)
        .fit()
        .on_pick(move |app: &mut App, at, _| {
            change(app, "Change Object Shape", |it| {
                if at == 0 {
                    return it.resize([0, 0]);
                }
                if it.is_point() {
                    it.size = tile;
                }
                if at == 1 {
                    it.corners.clear();
                } else if it.corners.is_empty() {
                    it.set_outline(&it.outline());
                }
            });
        })
        .build(&look.kit);
    let others = editor.map().layers.iter().flat_map(|it| it.objects());
    let others = others.filter(|other| !other.name.is_empty() && other.name != it.name);
    let mut others: Vec<String> = others.map(|it| it.name.clone()).collect();
    others.sort_unstable();
    others.dedup();
    let values = match app.objects.named(&it.kind) {
        Some(class) => objects::values(app, look, it, class, &others, layer),
        None => values(app, look, "object", &it.values, Some((&*others, layer)), |app, edit| {
            change(app, "Change Values", |it| edit(&mut it.values));
        }),
    };
    let column = || col().gap(8.0).px(14.0).py(12.0);
    let is = column()
        .key("about-object")
        .w(292.0)
        .child(named(look, "Name", name))
        .child(named(look, "Kind", kind))
        .child(named(look, "Shape", shape))
        .child(named(look, "Position", at))
        .child(named(look, "Size", size));
    let has = column()
        .key("object-values")
        .grow(1.0)
        .w(0.0)
        .child(line("Values", HEADING, look.soft).pl(2.0))
        .child(values.max_w(380.0));
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(is)
        .child(el().w(1.0).h_full().fill(look.line).a11y_hidden())
        .child(has)
        .scroll_bar_styled(look.bar())
}

/// Changes the values that something has.
pub type Edit = Box<dyn FnOnce(&mut Vec<(String, MapValue)>)>;

/// Which object a value leads to, to choose another.
fn link(
    app: &App,
    look: &Look,
    at: usize,
    to: &str,
    others: &[String],
    layer: &mut Vec<El>,
    set: impl Fn(&mut App, Edit) + Clone + 'static,
) -> El {
    let trigger = drop_down(look, to, "Object").key(format!("link {at}")).w_full();
    let popup = MapPopup::Link(at);
    let mut menu = popup_menu(app, "link-menu", popup, trigger).min_width(170.0);
    for name in others {
        let (set, name, is_it) = (set.clone(), name.clone(), *name == to);
        menu = menu.item(MenuItem::new(&*name.clone()).radio(is_it).on_select(
            move |app: &mut App| {
                app.map_art.popup = None;
                let to = MapValue::Object(name.clone());
                set(app, Box::new(move |all| all[at].1 = to));
            },
        ));
    }
    menu.build(&look.kit, layer).w_full()
}

/// Changes a value, unless it is gone since somebody began to type into it.
fn set_value(
    all: &mut [(String, MapValue)],
    at: usize,
    edit: impl FnOnce(&mut (String, MapValue)),
) {
    if let Some(it) = all.get_mut(at) {
        edit(it);
    }
}

/// A name for another value that none of them has.
fn free_name(name: &str, all: &[(String, MapValue)]) -> String {
    let mut names = (1..).map(|at| if at == 1 { name.to_owned() } else { format!("{name}{at}") });
    names.find(|it| all.iter().all(|(other, _)| other != it)).unwrap_or_default()
}

/// What else is to be known of something: names with values, which a game reads. `links` has the
/// names of the objects that a value can lead to.
pub fn values(
    app: &App,
    look: &Look,
    of: &str,
    all: &[(String, MapValue)],
    mut links: Option<(&[String], &mut Vec<El>)>,
    edit: impl Fn(&mut App, Edit) + Clone + 'static,
) -> El {
    let more = edit.clone();
    let entry = |(at, (name, value)): (usize, &(String, MapValue))| {
        let [first, other, gone] = [edit.clone(), edit.clone(), edit.clone()];
        let next = match value {
            MapValue::Object(_) => None,
            _ => Some((format!("{of}-value {at}"), value.text())),
        };
        let key = format!("{of}-value-name {at}");
        let set_name = move |app: &mut App, words: &str| {
            let words = words.to_owned();
            if !words.is_empty() {
                first(app, Box::new(move |all| set_value(all, at, |it| it.0 = words)));
            }
        };
        let key = field_before(app, look, &key, "Name", name, set_name, next);
        let value = match (value, &mut links) {
            (MapValue::Object(to), Some((others, layer))) => {
                link(app, look, at, to, others, layer, other)
            }
            _ => {
                let key = format!("{of}-value {at}");
                field(app, look, &key, "Value", &value.text(), move |app, words| {
                    let value = MapValue::typed(words);
                    other(app, Box::new(move |all| set_value(all, at, |it| it.1 = value)));
                })
            }
        };
        let close = row()
            .key(format!("value-gone {at}"))
            .role("button")
            .focusable(true)
            .label("Delete Value")
            .help("Delete Value")
            .size(20.0, 24.0)
            .center()
            .child(icon(&icons::CLOSE, 12.0).color(look.muted))
            .on_press(move |app: &mut App| {
                // What is still typed into it goes with it, and not to the one that comes after.
                app.art.typing = None;
                gone(app, Box::new(move |all| _ = all.remove(at)));
            });
        row()
            .key(format!("value {at}"))
            .w_full()
            .gap(4.0)
            .items_center()
            .child(row().grow(1.0).w(0.0).child(key))
            .child(row().grow(1.0).w(0.0).child(value))
            .child(close)
    };
    let button = |key: &'static str, label: &'static str, image, name: &str, value: MapValue| {
        let (more, name) = (more.clone(), free_name(name, all));
        let field = format!("{of}-value-name {}", all.len());
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(label)
            .h(24.0)
            .px(6.0)
            .gap(5.0)
            .items_center()
            .radius(6.0)
            .hover(look.hover)
            .child(icon(image, 12.0).color(look.muted))
            .child(text(label).font(SMALL).color(look.soft))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                let new = (name.clone(), value.clone());
                more(app, Box::new(move |all| all.push(new)));
                // Its name is the first thing that somebody wants to change.
                app.art.begin_typing(&field, &name);
                tx.focus_when_shown("typed-field", true);
            })
    };
    let rows: Vec<El> = all.iter().enumerate().map(entry).collect();
    let value = button("add-value", "Add Value", &icons::PLUS, "value", MapValue::Number(0.0));
    let link = links.and_then(|it| it.0.first()).map(|first| {
        button("add-link", "Add Link", &icons::CEL_LINK, "target", MapValue::Object(first.clone()))
    });
    col().w_full().gap(5.0).children(rows).child(row().gap(4.0).child(value).children(link))
}

/// What is asked before the map gets another size.
pub fn asking(app: &App, editor: &MapEditor, look: &Look) -> Option<El> {
    let (size, at) = app.map_art.asking?;
    let was = editor.map().size;
    let set = |app: &mut App, to: ([i32; 2], [i32; 2])| app.map_art.asking = Some(to);
    let side = |part: usize| {
        let it = Number {
            key: ["map-width", "map-height"][part],
            name: ["Width", "Height"][part],
            value: size[part],
            range: [1, MOST_TILES],
            wide: 84.0,
            unit: "tiles",
        };
        let field = number(app, look, it, move |app, value| {
            let mut size = size;
            size[part] = value;
            set(app, (size, at));
        });
        row()
            .w_full()
            .items_center()
            .child(text(it.name).font(SMALL).color(look.soft).grow(1.0))
            .child(field)
    };
    let signed = |it: i32| if it > 0 { format!("+{it}") } else { it.to_string() };
    let more = format!("{} × {}", signed(size[0] - was[0]), signed(size[1] - was[1]));
    let stays = row()
        .w_full()
        .items_center()
        .child(
            col()
                .grow(1.0)
                .child(text("Anchor").font(SMALL).color(look.soft))
                .child(text(more).font(SMALL).color(look.muted)),
        )
        .child(look.anchor(at, move |app, at| set(app, (size, at))));
    let button = |name: &'static str, variant, act: fn(&mut App)| {
        Button::new(name)
            .variant(variant)
            .on_press(move |app: &mut App, _: &mut Tx| act(app))
            .build(&look.kit)
            .key(name)
    };
    let card = col()
        .key("asking")
        .role("dialog")
        .label("Map Size")
        .w(236.0)
        .padding(14.0)
        .gap(12.0)
        .hit()
        .child(text("Map Size").font(PART).color(look.ink))
        .child(side(0))
        .child(side(1))
        .child(stays)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(button("Cancel", ButtonVariant::Neutral, |it| it.map_art.asking = None))
                .child(button("Resize", ButtonVariant::Contrast, |it| {
                    it.change_map(resize);
                })),
        );
    Some(look.raise(card, CARD).pin(Some(10.0), Some(10.0), None, None))
}

impl App {
    /// Brings an object into the middle of what is seen.
    pub fn go_to_object(&mut self, at: usize) {
        self.change_map(|it| {
            it.editor.document.choose_object(Some(at));
            let Some(object) = it.editor.document.at_object() else { return };
            let middle = [0, 1].map(|side| object.at[side] as f32 + object.size[side] as f32 / 2.0);
            it.camera.look_at(middle);
        });
    }
}
