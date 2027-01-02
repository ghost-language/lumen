//! What asks for the name of a new game, and what it is to start with.

use std::sync::OnceLock;

use rune::{Color, El, Key, KeyEvent, Pixels, Shape, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, TextInput};
use studio_core::{Start, shown};

use crate::app::App;
use crate::files::decode;
use crate::icons;
use crate::parts::{line, told};
use crate::theme::*;

/// How large the picture of what a game starts with is.
const PICTURE: [f32; 2] = [196.0, 110.0];
/// How many dots the one that is played has across and down.
const PLAYER: f32 = 32.0;

pub fn new_game(app: &App, look: &Look, layer: &mut Vec<El>) {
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
                app.make_game(tx);
            }
            is_enter
        })
        .build(&look.kit)
        .key("typed");
    let folder = app.games_folder();
    let entry = |name: &str| {
        row()
            .w_full()
            .min_h(48.0)
            .px(INSET)
            .gap(12.0)
            .items_center()
            .child(row().w(72.0).child(text(name).font(BODY).color(look.ink)))
    };
    let choose = button("Choose…", ButtonVariant::Neutral, look, App::ask_for_games_folder);
    let fields = look.group([
        entry("Name").child(el().grow(1.0).w(0.0).child(input)),
        entry("Location")
            .child(row().grow(1.0).w(0.0).child(line(&shown(&folder), BODY, look.muted)))
            .child(choose),
    ]);
    let starts = Start::ALL.map(|start| {
        let picture = picture(start);
        look.choice(start.name(), picture, app.start == start)
            .on_press(move |app: &mut App| app.start = start)
    });
    let starts = row()
        .key("starts")
        .role("radiogroup")
        .label("Template")
        .w_full()
        .justify_between()
        .children(starts);
    // It has its line also when there is nothing to say, so that nothing moves while one types.
    let (words, color) = match &app.no_game {
        Some(why) => (told(why), look.red.ink),
        None => (app.start.about().to_owned(), look.muted),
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
        .child(button("Create", ButtonVariant::Contrast, look, App::make_game).default_button());
    let hero = look.hero(
        &icons::PLAYER,
        GREEN,
        "New Game",
        "Creates a folder with a scene to start from.",
    );
    Dialog::new("new-game", "New Game")
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(look.asking(col().w_full().gap(20.0).child(hero).child(fields).child(starts), foot))
        .build(&look.kit, layer);
}

fn button(
    name: &'static str,
    variant: ButtonVariant,
    look: &Look,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
}

/// The first frame of `games/player/player.sprite`, which is only read once.
fn player() -> &'static Pixels {
    static PICTURE: OnceLock<Pixels> = OnceLock::new();
    PICTURE.get_or_init(|| {
        let bytes = include_bytes!("../../../../resources/app/player.png");
        let it = decode(bytes).expect("the app comes with it");
        Pixels::from_rgba(it.width, it.height, it.pixels)
    })
}

/// What is to be seen when the game is played the first time. A game is dark at first,
/// whatever the theme is.
fn picture(start: Start) -> El {
    let [wide, tall] = PICTURE;
    let (paper, dot) = (Color::srgb(0x101014), Color::WHITE.alpha(0.09));
    let mut dots = Shape::new();
    for across in 1..14 {
        for down in 1..8 {
            let (x, y) = (across as f32 * 14.0, down as f32 * 13.75);
            dots = dots.fill(
                vec![
                    [x - 0.75, y - 0.75],
                    [x + 0.75, y - 0.75],
                    [x + 0.75, y + 0.75],
                    [x - 0.75, y + 0.75],
                ],
                dot,
            );
        }
    }
    let game = el().size(wide, tall).fill(paper).shape(dots).a11y_hidden();
    if start == Start::Empty {
        return game;
    }
    let size = 2.0 * PLAYER;
    let middle = [(wide - size) / 2.0, (tall - size) / 2.0];
    let arrow = |image, left: f32, top: f32| {
        icon(image, 12.0)
            .color(Look::of(true).muted)
            .absolute(middle[0] + size / 2.0 - 6.0 + left, middle[1] + size / 2.0 - 6.0 + top)
    };
    game.child(el().size(size, size).pixels(player()).absolute(middle[0], middle[1]))
        .child(arrow(&icons::UP, 0.0, -40.0))
        .child(arrow(&icons::DOWN, 0.0, 40.0))
        .child(arrow(&icons::LEFT, -40.0, 0.0))
        .child(arrow(&icons::RIGHT, 40.0, 0.0))
}
