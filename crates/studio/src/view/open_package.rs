//! What asks where the game in a package is to go.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, TextInput};
use studio_core::shown;

use crate::app::App;
use crate::icons;
use crate::parts::{line, sentence};
use crate::theme::*;

pub fn open_package(app: &App, look: &Look, layer: &mut Vec<El>) {
    let input = TextInput::new(&app.typed)
        .label("Name")
        .placeholder("My Game")
        .invalid(app.no_game.is_some())
        .width(None)
        .on_edit(|app: &mut App| &mut app.typed)
        .on_change(|app: &mut App, _| app.check_name())
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            let is_enter = key.key == Key::Enter;
            if is_enter {
                app.extract_package(tx);
            }
            is_enter
        })
        .build(&look.kit)
        .key("typed");
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let entry = |name: &str| {
        row()
            .w_full()
            .min_h(48.0)
            .px(14.0)
            .gap(12.0)
            .items_center()
            .child(row().w(72.0).child(text(name).font(BODY).color(look.ink)))
    };
    let fields = look.group([
        entry("Name").child(el().grow(1.0).w(0.0).child(input)),
        entry("Location")
            .child(row().grow(1.0).w(0.0).child(line(
                &shown(&app.games_folder()),
                BODY,
                look.muted,
            )))
            .child(button("Choose…", ButtonVariant::Neutral, App::ask_for_games_folder)),
    ]);
    let said = app.no_game.as_ref().map(|why| {
        let why = format!("{}.", sentence(why));
        text(why).font(SMALL).color(look.red.ink).wrap().w_full().key("no-game").role("alert")
    });
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0))
        .child(button("Cancel", ButtonVariant::Neutral, |app, tx| app.show_over(None, tx)))
        .child(button("Open", ButtonVariant::Contrast, App::extract_package));
    let file = app.package.as_ref().and_then(|it| it.file_name()).unwrap_or_default();
    let title = format!("Open {}", file.to_string_lossy());
    let hero = look.hero(
        &icons::PACKAGE,
        PURPLE,
        &title,
        "Extracts the game to a folder that you can edit.",
    );
    Dialog::new("open-package", title.clone())
        .open(true)
        .header(false)
        .fit()
        .width(440.0)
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
                .children(said)
                .child(foot),
        )
        .build(&look.kit, layer);
}
