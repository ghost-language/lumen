//! What asks for the name and the size of a new sprite, and what becomes of unsaved changes.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, TextInput};
use studio_core::map::TILES_ENDING;
use studio_core::sprite::{ENDING, MOST_SIDE};

use super::sprite::{Number, number};
use crate::app::App;
use crate::explorer::{FileAct, Spot, THROW};
use crate::icons;
use crate::parts::line;
use crate::theme::*;

/// The sizes that are offered.
const SIZES: [i32; 6] = [8, 16, 24, 32, 48, 64];

fn button(
    name: &'static str,
    variant: ButtonVariant,
    look: &Look,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
}

/// Asks for a sprite, or for a sheet of tiles.
pub fn new_sprite(app: &App, look: &Look, layer: &mut Vec<El>, is_tiles: bool) {
    let example = if is_tiles { "ground" } else { "hero" };
    let input = TextInput::new(&app.typed)
        .label("Name")
        .placeholder(example)
        .invalid(app.no_game.is_some())
        .width(None)
        .on_edit(|app: &mut App| &mut app.typed)
        .on_change(move |app: &mut App, _| {
            let is_typed = !app.typed.text.trim().is_empty();
            app.no_game = if is_tiles { app.why_no_tiles() } else { app.why_no_sprite() }
                .filter(|_| is_typed);
        })
        .on_key_preview(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            let is_enter = key.key == Key::Enter;
            if is_enter {
                make(app, tx, is_tiles);
            }
            is_enter
        })
        .build(&look.kit)
        .key("typed");
    let entry = |name: &str| {
        row()
            .w_full()
            .min_h(48.0)
            .px(14.0)
            .gap(12.0)
            .items_center()
            .child(row().w(72.0).child(text(name).font(BODY).color(look.ink)))
    };
    let folder = app.sprites_folder();
    let folder = if folder.is_empty() { "Game folder" } else { &folder };
    let side = |part: usize| {
        let it = Number {
            key: ["new-width", "new-height"][part],
            name: ["Width", "Height"][part],
            value: app.art.new_size[part],
            range: [1, MOST_SIDE],
            wide: 78.0,
            unit: "px",
        };
        number(app, look, it, move |app, value| app.art.new_size[part] = value)
    };
    let of_tiles = |what: usize, part: usize| {
        let it = Number {
            key: [["tile-wide", "tile-tall"], ["tiles-across", "tiles-down"]][what][part],
            name: [["Tile width", "Tile height"], ["Columns", "Rows"]][what][part],
            value: app.art.new_tiles[what][part],
            range: [1, [256, 64][what]],
            wide: 78.0,
            unit: ["px", ""][what],
        };
        number(app, look, it, move |app, value| app.art.new_tiles[what][part] = value)
    };
    let times = || text("×").font(BODY).color(look.muted);
    let mut fields = vec![
        entry("Name").child(el().grow(1.0).w(0.0).child(input)),
        entry("Location").child(row().grow(1.0).w(0.0).child(line(folder, BODY, look.muted))),
    ];
    if is_tiles {
        let [tile, count] = app.art.new_tiles;
        let size = format!("{} × {} px", tile[0] * count[0], tile[1] * count[1]);
        let size = text(size).font(SMALL).color(look.muted);
        fields.push(entry("Tile size").child(of_tiles(0, 0)).child(times()).child(of_tiles(0, 1)));
        let count = entry("Tiles").child(of_tiles(1, 0)).child(times()).child(of_tiles(1, 1));
        fields.push(count.child(el().grow(1.0)).child(size));
    } else {
        fields.push(entry("Size").child(side(0)).child(times()).child(side(1)));
    }
    let fields = look.group(fields);
    let now = if is_tiles { app.art.new_tiles[0] } else { app.art.new_size };
    let size = |side: i32| {
        let is_it = now == [side, side];
        let name = format!("{side} × {side}");
        // The square is as large as the sprite is beside the others.
        let square = 6.0 + side as f32 * 0.4;
        let color = if is_it { look.blue.ink } else { look.faint };
        let it = col()
            .key(name.clone())
            .role("radio")
            .label(name.clone())
            .checked(is_it)
            .grow(1.0)
            .h(66.0)
            .items_center()
            .radius(CONTROL)
            .child(
                row()
                    .h(42.0)
                    .center()
                    .child(el().size(square, square).radius(2.0).border(1.5, color)),
            )
            .child(text(name).font(SMALL).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| {
                let art = &mut app.art;
                *(if is_tiles { &mut art.new_tiles[0] } else { &mut art.new_size }) = [side, side];
            });
        if is_it { look.raise(it, CONTROL) } else { it.hover(look.hover) }
    };
    let sizes = row()
        .key("sizes")
        .role("radiogroup")
        .label("Size")
        .w_full()
        .gap(4.0)
        .children(SIZES.map(size));
    let (words, color) = match &app.no_game {
        Some(why) => (why.clone(), look.red.ink),
        None => {
            let name = app.typed.text.trim();
            let name = if name.is_empty() { example } else { name };
            let words = if is_tiles {
                format!("Creates {name}.png and {name}.{TILES_ENDING}.")
            } else {
                format!("Creates {name}.{ENDING} and {name}.png.")
            };
            (words, look.muted)
        }
    };
    let mut said = line(&words, SMALL, color).key("no-game");
    if app.no_game.is_some() {
        said = said.role("alert");
    }
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(said))
        .child(button("Cancel", ButtonVariant::Neutral, look, |app, tx| {
            app.show_over(None, tx);
        }))
        .child(button("Create", ButtonVariant::Contrast, look, move |app, tx| {
            make(app, tx, is_tiles);
        }));
    let hero = if is_tiles {
        look.hero(&icons::TILES, GREEN, "New Tileset", "An image of tiles for maps.")
    } else {
        look.hero(
            &icons::SPRITE,
            PURPLE,
            "New Sprite",
            "An image with layers, frames and \
            animations.",
        )
    };
    Dialog::new("new-sprite", if is_tiles { "New Tileset" } else { "New Sprite" })
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(
            col()
                .w_full()
                .px(24.0)
                .pt(28.0)
                .pb(20.0)
                .gap(20.0)
                .child(hero)
                .child(fields)
                .child(sizes)
                .child(foot),
        )
        .build(&look.kit, layer);
}

fn make(app: &mut App, tx: &mut Tx, is_tiles: bool) {
    if is_tiles { app.make_tiles(tx) } else { app.make_sprite(tx) }
}

/// Asks what is to become of the changes in files that are to be closed.
pub fn closing(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(paths) = &app.closing else { return };
    let unsaved = app.unsaved(paths);
    let title = match &*unsaved {
        [one] => format!("Do you want to save the changes to {}?", one.name()),
        all => format!("Do you want to save the changes to {} files?", all.len()),
    };
    let about = match &*unsaved {
        [_] => "Your changes will be lost if you don't save them.".to_owned(),
        all => all.iter().map(|it| it.name()).collect::<Vec<_>>().join(", "),
    };
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(button("Don't Save", ButtonVariant::Neutral, look, |app, _| {
            app.answer_closing(Some(false));
        }))
        .child(el().grow(1.0))
        .child(button("Cancel", ButtonVariant::Neutral, look, |app, _| {
            app.answer_closing(None);
        }))
        .child(
            button("Save", ButtonVariant::Contrast, look, |app, _| {
                app.answer_closing(Some(true));
            })
            // Return presses it, wherever the keys are.
            .default_button(),
        );
    Dialog::new("closing", title.clone())
        .open(true)
        .header(false)
        .fit()
        .width(400.0)
        .on_close(|app: &mut App| app.answer_closing(None))
        .child(
            col()
                .w_full()
                .px(20.0)
                .pt(26.0)
                .pb(18.0)
                .gap(22.0)
                .child(look.hero(&icons::SAVE, ORANGE, &title, &about))
                .child(foot),
        )
        .build(&look.kit, layer);
}

/// Asks whether files are to be moved to the trash.
pub fn throwing(app: &App, look: &Look, layer: &mut Vec<El>) {
    let spots = &*app.explorer.throwing;
    let title = match spots {
        [] => return,
        [one] if one.is_folder => {
            format!("Are you sure you want to delete {} and its contents?", one.name())
        }
        [one] => format!("Are you sure you want to delete {}?", one.name()),
        all => format!("Are you sure you want to delete these {} items?", all.len()),
    };
    let trash = if cfg!(windows) { "Recycle Bin" } else { "Trash" };
    let about = match spots {
        [_] => format!("You can restore it from the {trash}."),
        all => {
            // As many names as there is room for.
            let mut names: Vec<&str> = all.iter().take(4).map(Spot::name).collect();
            let more = format!("{} more", all.len() - names.len());
            if all.len() > names.len() {
                names.push(&more);
            }
            format!("{}. You can restore them from the {trash}.", names.join(", "))
        }
    };
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0))
        .child(button("Cancel", ButtonVariant::Neutral, look, |app, tx| {
            app.answer_throwing(false, tx);
        }))
        .child(
            button(FileAct::Trash.title(), ButtonVariant::Contrast, look, |app, tx| {
                app.answer_throwing(true, tx);
            })
            .key(THROW)
            .press_on_return(),
        );
    Dialog::new("throwing", title.clone())
        .open(true)
        .header(false)
        .fit()
        .width(400.0)
        .on_close(|app: &mut App| app.explorer.throwing.clear())
        .child(
            col()
                .w_full()
                .px(20.0)
                .pt(26.0)
                .pb(18.0)
                .gap(22.0)
                .child(look.hero(&icons::DELETE, RED, &title, &about))
                .child(foot),
        )
        .build(&look.kit, layer);
}
