//! What asks how a new map is to be.

use rune::{El, Key, KeyEvent, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, MenuItem, TextInput};
use studio_core::map::{MAP_ENDING, MOST_TILES};

use super::map::{popup_menu, tile_items};
use super::sprite::{Number, drop_down, number};
use crate::app::App;
use crate::icons;
use crate::maps::{MapPopup, Tiles};
use crate::parts::line;
use crate::theme::*;

pub fn new_map(app: &App, look: &Look, layer: &mut Vec<El>) {
    let new = &app.map_art.new;
    let input = TextInput::new(&app.typed)
        .label("Name")
        .placeholder("village")
        .invalid(app.no_game.is_some())
        .width(None)
        .on_edit(|app: &mut App| &mut app.typed)
        .on_change(|app: &mut App, _| {
            let is_typed = !app.typed.text.trim().is_empty();
            app.no_game = app.why_no_map().filter(|_| is_typed);
        })
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            let is_enter = key.key == Key::Enter;
            if is_enter {
                app.make_map(tx);
            }
            is_enter
        })
        .build(&look.kit)
        .key("typed");
    let entry = |name: &str| {
        row()
            .w_full()
            .min_h(48.0)
            .px(INSET)
            .gap(12.0)
            .items_center()
            .child(row().w(72.0).child(text(name).font(BODY).color(look.ink)))
    };
    let side = |part: usize, is_tile: bool| {
        let (value, most, unit) = if is_tile {
            (new.tile[part], 1024, "px")
        } else {
            (new.size[part], MOST_TILES, "tiles")
        };
        let key = match (is_tile, part) {
            (false, 0) => "new-map-width",
            (false, _) => "new-map-height",
            (true, 0) => "new-tile-width",
            (true, _) => "new-tile-height",
        };
        let name = ["Width", "Height"][part];
        let it = Number { key, name, value, range: [1, most], wide: 88.0, unit };
        number(app, look, it, move |app, value| {
            let new = &mut app.map_art.new;
            if is_tile { new.tile[part] = value } else { new.size[part] = value }
        })
    };
    let times = || text("×").font(BODY).color(look.muted);
    let folder = app.maps_folder();
    let folder = if folder.is_empty() { "Game folder" } else { &folder };
    let name = new.tiles.as_ref().map(Tiles::name);
    let trigger = drop_down(look, name.unwrap_or("None"), "Tileset").key("first-tiles");
    let mut menu = popup_menu(app, "first-tiles", MapPopup::First, trigger).min_width(220.0);
    menu = tile_items(app, menu, |app, tiles| {
        app.choose_first_tiles(Some(tiles.clone()));
    });
    let none = MenuItem::new("None").on_select(|it: &mut App| it.choose_first_tiles(None));
    let menu = menu.separator().item(none);
    let fields = look.group([
        entry("Name").child(el().grow(1.0).w(0.0).child(input)),
        entry("Location").child(row().grow(1.0).w(0.0).child(line(folder, BODY, look.muted))),
        entry("Tileset").child(menu.build(&look.kit, layer)),
        entry("Map size").child(side(0, false)).child(times()).child(side(1, false)),
        entry("Tile size").child(side(0, true)).child(times()).child(side(1, true)),
    ]);
    let (words, color) = match &app.no_game {
        Some(why) => (why.clone(), look.red.ink),
        None => {
            let name = app.typed.text.trim();
            let name = if name.is_empty() { "village" } else { name };
            let [wide, tall] = [0, 1].map(|side| new.size[side] * new.tile[side]);
            (format!("{name}.{MAP_ENDING}, {wide} × {tall} pixels"), look.muted)
        }
    };
    let mut said = line(&words, SMALL, color).key("no-game");
    if app.no_game.is_some() {
        said = said.role("alert");
    }
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(said))
        .child(button("Cancel", ButtonVariant::Neutral, |app, tx| app.show_over(None, tx)))
        .child(button("Create", ButtonVariant::Contrast, App::make_map));
    let hint = new.tiles.as_ref().map(|it| {
        let words = match it {
            Tiles::Blank => "The tileset is in the map. Draw its tiles there, or import an image.",
            it if it.is_copied() => "The map gets its own copy of the image.",
            _ => "Other maps can use this tileset too.",
        };
        row()
            .gap(7.0)
            .px(4.0)
            .items_center()
            .child(icon(&icons::HELP, 13.0).color(look.muted))
            .child(text(words).font(SMALL).color(look.muted))
    });
    let hero = look.hero(&icons::MAP, TEAL, "New Map", "A map with tile and object layers.");
    Dialog::new("new-map", "New Map")
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(look.asking(col().w_full().gap(20.0).child(hero).child(fields).children(hint), foot))
        .build(&look.kit, layer);
}
