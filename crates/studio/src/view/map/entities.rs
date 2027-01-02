//! What a map shows of the entities of the game: which one is put down next, which one an object
//! is, and a field for each value that its class has.

use rune::{Color, El, ImageFilter, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{MenuItem, ScrollBar};
use studio_core::entities::{Declared, Entity, Usual};
use studio_core::map::{MapObject, MapTool, MapValue};

use super::layers::change;
use super::{act_button, color_of, popup_menu};
use crate::app::App;
use crate::entities::Face;
use crate::icons;
use crate::map_act::MapAct;
use crate::maps::{MapEditor, MapPopup};
use crate::parts::line;
use crate::theme::*;
use crate::view::field::{field, field_with_hint};
use crate::view::keys::roams;
use crate::view::sprite::drop_down;

/// How large the picture of one is where it is chosen, and the most a pixel of it is enlarged.
const PICTURE: f32 = 52.0;
const CLOSEST: f32 = 3.0;
/// How wide the names of values are.
const NAMES: f32 = 132.0;
/// The place for what puts a value back, which is there for each so that the fields are alike.
const BACK: f32 = 20.0;

/// A sprite, as large as there is room.
pub fn picture(face: &Face, side: f32) -> El {
    let [wide, tall] = face.size.map(|it| it as f32);
    let most = side / wide.max(tall);
    // Whole pixels, as long as one is at least as large as on the screen.
    let zoom = if most >= 1.0 { most.floor().min(CLOSEST) } else { most };
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    let it = el().size(wide * zoom, tall * zoom).pixels(&face.pixels).image_filter(filter);
    row().size(side, side).center().child(it).a11y_hidden()
}

/// What stands for an object where there is little room: the sprite of its kind, or its color.
pub fn mark(app: &App, it: &MapObject, side: f32, look: &Look) -> El {
    match app.entities.face(&it.kind) {
        Some(face) => picture(face, side),
        None => row().size(side, side).center().child(super::layers::dot(it, look)),
    }
}

/// The entities of the game, to choose which one is put down next.
pub fn palette(app: &App, look: &Look) -> El {
    let kind = &app.map_art.tools.kind;
    let taken = app.entities.named(kind).map_or("", |it| &it.name);
    let choice = |entity: Option<&Entity>| {
        let name = entity.map_or("", |it| it.name.as_str()).to_owned();
        let shown = match entity.and_then(|it| app.entities.face(&it.name)) {
            Some(face) => picture(face, PICTURE - 8.0),
            None if name.is_empty() => icon(&icons::OBJECT, 18.0).color(look.muted).a11y_hidden(),
            None => icon(&icons::OBJECT, 18.0).color(color_of(&name, look)).a11y_hidden(),
        };
        let shown = row().size(PICTURE, PICTURE).center().fill(look.block).child(shown);
        let title = if name.is_empty() { "Object" } else { &name };
        let about = match entity {
            Some(it) => first_sentence(&it.about),
            None => "A point or a box with a kind of your own".to_owned(),
        };
        let it = look.choice(title, shown, name == taken).key(format!("entity {name}"));
        let it = if about.is_empty() { it } else { it.help(about) };
        it.on_press(move |app: &mut App| app.take_entity(&name))
    };
    let all = std::iter::once(None).chain(app.entities.all.iter().map(Some)).map(choice);
    let list = roams(row().key("entity-list"))
        .focus_group_active(format!("entity {taken}"))
        .role("radiogroup")
        .label("Entity")
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .px(12.0)
        .py(12.0)
        .children(all);
    col()
        .key("entities")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
        .scroll_bar_styled(look.bar())
}

/// What the Object tool puts down, over the map.
pub fn taken(app: &App, look: &Look, layer: &mut Vec<El>) -> Option<El> {
    if app.entities.all.is_empty() {
        return None;
    }
    let kind = &app.map_art.tools.kind;
    let here = app.entities.named(kind);
    let words = here.map_or("Object", |it| &it.name);
    let trigger = drop_down(look, words, "Entity").key("map-entity").w(132.0);
    let mut menu = popup_menu(app, "entity-menu", MapPopup::Entity, trigger).min_width(170.0);
    let item = |name: &str, title: &str| {
        let (kind, is_it) = (name.to_owned(), here.map_or("", |it| &it.name) == name);
        MenuItem::new(title.to_owned())
            .radio(is_it)
            .on_select(move |app: &mut App| app.take_entity(&kind))
    };
    menu = menu.item(item("", "Object")).separator();
    for it in &app.entities.all {
        menu = menu.item(item(&it.name, &it.name));
    }
    let face = app
        .entities
        .face(words)
        .map(|it| picture(it, 24.0).radius(4.0).fill(look.block).clip_rounded(4.0));
    Some(row().gap(6.0).items_center().children(face).child(menu.build(&look.kit, layer)))
}

/// The entity that would be put down where the pointer is, unless there is an object to press.
pub fn ghost<'a>(app: &'a App, editor: &MapEditor) -> Option<(&'a Face, [i32; 2])> {
    let tools = &app.map_art.tools;
    let document = &editor.document;
    let at = editor.hover?;
    let is_free = || {
        let press = studio_core::map::Press { at, ..Default::default() };
        document.object_at(press).is_none() && document.grip_at(press).is_none()
    };
    let is_ready = tools.tool == MapTool::Object
        && !app.art.is_space
        && !document.is_busy()
        && document.at_layer().is_some_and(|it| !it.has_tiles())
        && document.why_not().is_none()
        && is_free();
    let face = app.entities.face(&tools.kind).filter(|_| is_ready)?;
    Some((face, document.stand(at)))
}

/// The kind of the object that is chosen: one of the entities, or something else that is typed.
pub fn kind(app: &App, editor: &MapEditor, look: &Look, it: &MapObject, layer: &mut Vec<El>) -> El {
    const KEY: &str = "object-kind";
    let set = |app: &mut App, kind: &str| {
        change(app, "Change Object Kind", |it| kind.clone_into(&mut it.kind));
    };
    if app.entities.all.is_empty() || app.art.typing.as_deref() == Some(KEY) {
        return field(app, look, KEY, "Kind, such as door", &it.kind, set);
    }
    let words = if it.kind.is_empty() { "None" } else { &it.kind };
    let trigger = drop_down(look, words, "Kind").key(KEY).w_full();
    let mut menu = popup_menu(app, "kind-menu", MapPopup::Kind, trigger).min_width(190.0);
    let item = |kind: &str| {
        let (title, kind, is_it) = (kind.to_owned(), kind.to_owned(), it.kind == kind);
        MenuItem::new(title).radio(is_it).on_select(move |app: &mut App| {
            app.map_art.popup = None;
            set(app, &kind);
        })
    };
    for entity in &app.entities.all {
        menu = menu.item(item(&entity.name));
    }
    // What else the map has: kinds that the code looks for by their names.
    let objects = editor.map().layers.iter().flat_map(|it| it.objects());
    let others = objects.map(|it| it.kind.as_str());
    let others: std::collections::BTreeSet<&str> =
        others.filter(|it| !it.is_empty() && app.entities.named(it).is_none()).collect();
    if !others.is_empty() {
        menu = menu.separator();
    }
    for it in others {
        menu = menu.item(item(it));
    }
    let now = it.kind.clone();
    menu = menu.separator().item(MenuItem::new("Other…").on_select_tx(
        move |app: &mut App, tx: &mut Tx| {
            app.map_art.popup = None;
            app.art.begin_typing(KEY, &now);
            tx.focus_when_shown("typed-field", true);
        },
    ));
    let open = app.entity_chosen().is_some();
    let open = open.then(|| {
        // As tall as the field beside it.
        act_button(app, look, "open-class", MapAct::OpenClass, false).size(24.0, 24.0)
    });
    row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(menu.build(&look.kit, layer).w_full()))
        .children(open)
}

/// What a comment begins with, as a tooltip has no room for all of it.
fn first_sentence(about: &str) -> String {
    about.split_once(". ").map_or_else(|| about.to_owned(), |it| format!("{}.", it.0))
}

/// A value that can't be changed, with its text where that of a field is.
fn plain(words: &str, look: &Look) -> El {
    let words = line(words, SMALL, look.muted);
    row().grow(1.0).w(0.0).px(6.0).border(1.0, Color::TRANSPARENT).child(words)
}

/// Says what is wrong with a value, beside it.
fn wrong(why: &str, look: &Look) -> El {
    row()
        .size(BACK, 24.0)
        .center()
        .role("image")
        .label(why.to_owned())
        .help(why.to_owned())
        .child(icon(&icons::PROBLEM, 12.0).color(look.red.ink))
}

/// A field for each value that the class of an object has, with what it is if the object doesn't
/// say. Values that the class doesn't have come after them.
pub fn values(
    app: &App,
    look: &Look,
    it: &MapObject,
    entity: &Entity,
    others: &[String],
    layer: &mut Vec<El>,
) -> El {
    let mut rows: Vec<El> = Vec::new();
    for value in &entity.values {
        let set = it.values.iter().find(|(name, _)| *name == value.name).map(|it| &it.1);
        rows.push(value_row(app, look, value, set, others, rows.len(), layer));
    }
    let strange = it.values.iter().enumerate().filter(|(_, it)| entity.value(&it.0).is_none());
    for (at, (name, value)) in strange {
        let why = format!("`{}` has no value `{name}`", entity.name);
        let delete = small(format!("value-gone {at}"), &icons::CLOSE, "Delete Value", look)
            .on_press(move |app: &mut App| {
                change(app, "Change Values", |it| _ = it.values.remove(at));
            });
        rows.push(
            row()
                .key(format!("strange {name}"))
                .w_full()
                .gap(4.0)
                .items_center()
                .child(row().w(NAMES).child(line(name, SMALL, look.muted).pl(2.0)))
                .child(plain(&value.text(), look))
                .child(wrong(&why, look))
                .child(delete),
        );
    }
    if rows.is_empty() {
        let words = format!("{} has no values to set.", entity.name);
        rows.push(text(words).font(SMALL).color(look.muted).wrap().pl(2.0));
    }
    col().w_full().gap(5.0).children(rows)
}

fn small(key: String, image: &'static rune::Icon, label: &'static str, look: &Look) -> El {
    row()
        .key(key)
        .role("button")
        .focusable(true)
        .label(label)
        .help(label)
        .size(BACK, 24.0)
        .center()
        .radius(6.0)
        .hover(look.hover)
        .child(icon(image, 12.0).color(look.muted))
}

/// Has the object say a value, or leave it to its class.
fn put(app: &mut App, name: &str, value: Option<MapValue>) {
    change(app, "Change Values", |it| {
        let at = it.values.iter().position(|it| it.0 == name);
        match (at, value) {
            (Some(at), Some(value)) => it.values[at].1 = value,
            (Some(at), None) => _ = it.values.remove(at),
            (None, Some(value)) => it.values.push((name.to_owned(), value)),
            (None, None) => {}
        }
    });
}

fn value_row(
    app: &App,
    look: &Look,
    value: &Declared,
    set: Option<&MapValue>,
    others: &[String],
    at: usize,
    layer: &mut Vec<El>,
) -> El {
    let Declared { name, usual, about } = value;
    let key = format!("value-of {name}");
    let misfit = set.filter(|it| !usual.fits(it));
    let own = name.clone();
    let control = match usual {
        Usual::Is(MapValue::Is(is_usual)) if misfit.is_none() => {
            let is_on = match set {
                Some(MapValue::Is(is_on)) => *is_on,
                _ => *is_usual,
            };
            let switch = look.switch(is_on, name, move |app: &mut App| {
                put(app, &own, Some(MapValue::Is(!is_on)));
            });
            row().w_full().h(24.0).items_center().child(switch.key(key))
        }
        Usual::Link if misfit.is_none() => {
            let to = match set {
                Some(MapValue::Object(to)) => to.as_str(),
                _ => "",
            };
            link(app, look, name, to, others, at, layer)
        }
        _ => typed(app, look, value, set, &key),
    };
    let back = match (misfit, set) {
        (Some(_), _) => wrong(&format!("`{name}` is {}", usual.sort()), look),
        (_, Some(_)) => {
            let name = name.clone();
            small(format!("value-back {name}"), &icons::UNDO, "Reset Value", look)
                .on_press(move |app: &mut App| put(app, &name, None))
        }
        _ => el().w(BACK),
    };
    let title = line(name, SMALL, if set.is_some() { look.ink } else { look.soft }).pl(2.0);
    let title = if about.is_empty() { title } else { title.help(first_sentence(about)) };
    row()
        .key(format!("declared {name}"))
        .w_full()
        .gap(4.0)
        .items_center()
        .child(row().w(NAMES).child(title))
        .child(row().grow(1.0).w(0.0).child(control))
        .child(back)
}

/// A field for a number or a text. Empty it has the object leave the value to its class.
fn typed(app: &App, look: &Look, value: &Declared, set: Option<&MapValue>, key: &str) -> El {
    let (name, usual) = (value.name.clone(), value.usual.clone());
    let words = set.map_or_else(String::new, MapValue::text);
    let hint = match usual.text() {
        it if it.is_empty() => "Empty".to_owned(),
        it => it,
    };
    let set = move |app: &mut App, words: &str| {
        if words.is_empty() {
            return put(app, &name, None);
        }
        let value = match &usual {
            Usual::Is(MapValue::Text(_)) | Usual::Empty(MapValue::Text(_)) => {
                MapValue::Text(words.to_owned())
            }
            _ => MapValue::typed(words),
        };
        if !usual.fits(&value) {
            return app.art.note = Some(format!("`{name}` is {}, not `{words}`", usual.sort()));
        }
        app.art.note = None;
        put(app, &name, Some(value));
    };
    field_with_hint(app, look, key, [&value.name, &hint], &words, set)
}

/// Which other object a value leads to, if any.
fn link(
    app: &App,
    look: &Look,
    name: &str,
    to: &str,
    others: &[String],
    at: usize,
    layer: &mut Vec<El>,
) -> El {
    let words = if to.is_empty() { "None" } else { to };
    let trigger = drop_down(look, words, name).key(format!("link {at}")).w_full();
    let popup = MapPopup::Link(at);
    let item = |title: &str, other: Option<&String>| {
        let (name, other) = (name.to_owned(), other.cloned());
        let is_it = other.as_deref().unwrap_or_default() == to;
        MenuItem::new(title.to_owned()).radio(is_it).on_select(move |app: &mut App| {
            app.map_art.popup = None;
            put(app, &name, other.clone().map(MapValue::Object));
        })
    };
    let mut menu = popup_menu(app, "link-menu", popup, trigger).min_width(170.0);
    menu = menu.item(item("None", None));
    if !others.is_empty() {
        menu = menu.separator();
    }
    for other in others {
        menu = menu.item(item(other, Some(other)));
    }
    menu.build(&look.kit, layer).w_full()
}
