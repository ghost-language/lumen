//! What asks for the name of a new sound or a new song, and with what a sound begins.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, TextInput};

use crate::app::App;
use crate::icons;
use crate::parts::{line, told};
use crate::song::make::Sort;
use crate::theme::*;
use crate::view::keys::roams;

pub fn new_song(app: &App, look: &Look, layer: &mut Vec<El>, is_sound: bool) {
    let example = if is_sound { "coin" } else { "meadow" };
    let input = TextInput::new(&app.typed)
        .label("Name")
        .placeholder(example)
        .invalid(app.no_game.is_some())
        .width(None)
        .on_edit(|app: &mut App| &mut app.typed)
        .on_change(move |app: &mut App, _| {
            let is_typed = !app.typed.text.trim().is_empty();
            app.no_game = app.why_no_song(is_sound).filter(|_| is_typed);
        })
        .on_key_preview(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            let is_enter = key.key == Key::Enter;
            if is_enter {
                app.make_song(is_sound, tx);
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
    let folder = app.songs_folder(is_sound);
    let folder = if folder.is_empty() { "Game folder" } else { &folder };
    let mut fields = vec![
        entry("Name").child(el().grow(1.0).w(0.0).child(input)),
        entry("Location").child(row().grow(1.0).w(0.0).child(line(folder, BODY, look.muted))),
    ];
    if is_sound {
        let sort = |it: Sort| {
            let is_it = app.song_art.first == it;
            let chip = row()
                .key(it.name())
                .role("radio")
                .focusable(true)
                .label(it.name())
                .checked(is_it)
                .h(26.0)
                .px(11.0)
                .items_center()
                .radius(13.0)
                .border(1.0, if is_it { look.blue.ink } else { look.line })
                .child(text(it.name()).font(SMALL).color(if is_it { look.ink } else { look.soft }))
                .on_press(move |app: &mut App| app.song_art.first = it);
            if is_it { chip.fill(look.blue.back) } else { chip.hover(look.hover) }
        };
        let rows = Sort::ALL
            .chunks(4)
            .map(|those| row().gap(6.0).children(those.iter().map(|it| sort(*it))));
        fields.push(
            entry("Template")
                .py(11.0)
                .items_start()
                .child(roams(col().grow(1.0).w(0.0).gap(6.0)).children(rows)),
        );
    }
    let ending = if is_sound { "sound" } else { "song" };
    let (words, color) = match &app.no_game {
        Some(why) => (told(why), look.red.ink),
        None => {
            let name = app.typed.text.trim();
            let name = if name.is_empty() { example } else { name };
            (format!("{name}.{ending}"), look.muted)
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
        .child(
            Button::new("Cancel")
                .variant(ButtonVariant::Neutral)
                .on_press(|app: &mut App, tx: &mut Tx| app.show_over(None, tx))
                .build(&look.kit)
                .key("Cancel"),
        )
        .child(
            Button::new("Create")
                .variant(ButtonVariant::Contrast)
                .on_press(move |app: &mut App, tx: &mut Tx| app.make_song(is_sound, tx))
                .build(&look.kit)
                .key("Create")
                .default_button(),
        );
    let hero = if is_sound {
        look.hero(
            &icons::SOUND,
            PURPLE,
            "New Sound",
            "A short sound, such as a jump or a \
            hit.",
        )
    } else {
        look.hero(&icons::MUSIC, RED, "New Song", "Starts with drums, bass, chords and a lead.")
    };
    Dialog::new("new-song", if is_sound { "New Sound" } else { "New Song" })
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(look.asking(col().w_full().gap(20.0).child(hero).child(look.group(fields)), foot))
        .build(&look.kit, layer);
}
