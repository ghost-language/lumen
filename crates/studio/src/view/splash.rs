//! The splash: a picture, the last games, and where to begin. It is the page of a window without a game,
//! which is how the app starts. It is over the game for those who have the last one opened again.

use std::path::Path;
use std::sync::OnceLock;

use rune::{Color, El, Icon, Pixels, Tx, col, el, icon, row, text};
use rune_kit::Dialog;
use studio_core::Start;

use crate::app::{App, Over};
use crate::commands::Command;
use crate::files::decode;
use crate::icons;
use crate::parts::line;
use crate::theme::*;
use crate::view::panels::files::name_of;

/// How wide it is. The picture has two of its dots for each of these.
const WIDE: f32 = 660.0;
/// How tall the picture is where there is room for it, and where there is little.
const PICTURE: [f32; 2] = [300.0, 84.0];
/// Everything below the picture, and what is left free around it all.
const REST: f32 = 344.0;
const ROW: f32 = 28.0;
/// How many games are listed.
const GAMES: usize = 6;
/// A page of the documentation, and what is on the web.
const FIRST_GAME: &str = "docs:lumen/guides/first-game.md";
const RELEASES: &str = "https://github.com/ghost-language/lumen/releases";

/// The picture, which is only read once. Whose it is stands beside it, and in the settings under *About*.
fn picture() -> &'static Pixels {
    static PICTURE: OnceLock<Pixels> = OnceLock::new();
    PICTURE.get_or_init(|| {
        let bytes = include_bytes!("../../../../resources/app/splash/sunset-clouds.png");
        let it = decode(bytes).expect("the app comes with it");
        Pixels::from_rgba(it.width, it.height, it.pixels)
    })
}

/// Over the window, until something is chosen or somebody presses beside it.
pub fn splash(app: &App, look: &Look, layer: &mut Vec<El>) {
    // It is on the picture, which is as dark in either theme.
    let close = Look::of(true)
        .icon_button("close-splash", &icons::CLOSE, "Close", |app, tx| app.show_over(None, tx));
    let is_on = !app.settings.hides_splash;
    let shows = look.switch(is_on, "Show at startup", |app| {
        app.settings.hides_splash = !app.settings.hides_splash;
        app.keep_settings();
    });
    let foot = row()
        .w_full()
        .px(24.0)
        .h(44.0)
        .gap(8.0)
        .items_center()
        .child(text("Show at startup").font(BODY).color(look.soft))
        .child(shows.key("switch splash"));
    let whole = col()
        .w_full()
        .child(top(app).child(close.absolute(wide(app) - 40.0, 12.0)))
        .child(lists(app, look))
        .child(look.rule())
        .child(foot);
    Dialog::new("splash", "Welcome to Lumen Studio")
        .open(true)
        .header(false)
        .fit()
        .width(wide(app))
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(whole)
        .build(&look.kit, layer);
}

/// The same without a game, where there is nothing that it could be over.
pub fn page(app: &App, look: &Look) -> El {
    let card = col()
        .key("card")
        .w_full()
        .max_w(WIDE)
        .clip_rounded(CARD)
        .border(1.0, look.line)
        .child(top(app))
        .child(lists(app, look));
    col().key("welcome").w_full().grow(1.0).px(16.0).center().child(look.raise(card, CARD))
}

fn wide(app: &App) -> f32 {
    WIDE.min(app.width.get() - 32.0)
}

fn top(app: &App) -> El {
    let tall = (app.height.get() - REST).clamp(PICTURE[1], PICTURE[0]);
    let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
    let name = col()
        .child(text("Lumen Studio").font(HERO).color(Color::WHITE))
        .child(text(version).font(BODY).color(Color::WHITE));
    let brand = row()
        .gap(12.0)
        .items_center()
        .child(icon(&icons::LOGO, 32.0).color(Color::WHITE).a11y_hidden())
        .child(name);
    el().w_full()
        .h(tall)
        .clip_corners([CARD, CARD, 0.0, 0.0])
        .child(
            // Always as large as it is, so that its dots stay square. Where there is little room only
            // the sky is seen, which the name can be read on.
            el().key("picture")
                .size(WIDE, PICTURE[0])
                .pixels(picture())
                .a11y_hidden()
                .absolute(0.0, 0.0),
        )
        .child(brand.absolute(24.0, 20.0))
}

/// What can be done, beside the games that were open.
fn lists(app: &App, look: &Look) -> El {
    let start = part("Start", look)
        .child(entry(&icons::NEW, "New Empty Game…", look, |app, tx| {
            app.begin_game(Start::Empty, tx);
        }))
        .child(entry(&icons::PLAYER, "New Game from Template…", look, |app, tx| {
            app.begin_game(Start::Player, tx);
        }))
        .child(entry(&icons::FOLDER_OPEN, "Open Game…", look, |app, tx| {
            app.show_over(None, tx);
            Command::Open.run(app, tx);
        }));
    let learn = part("Learn", look)
        .child(entry(&icons::ROCKET, "Your First Game", look, |app, tx| {
            app.show_over(None, tx);
            app.go_to_doc(FIRST_GAME, 0..0, tx);
        }))
        .child(entry(&icons::PAGE, "Documentation", look, |app, tx| {
            app.show_over(None, tx);
            Command::Docs.run(app, tx);
        }))
        .child(entry(&icons::PARTICLES, "What's New", look, |app, tx| app.follow(RELEASES, tx)));
    let games = &app.settings.games;
    let side = || col().grow(1.0).w(0.0).gap(12.0);
    let sides = if games.is_empty() {
        [side().child(start), side().child(learn)]
    } else {
        let games = games.iter().take(GAMES).map(|it| game(app, it, look));
        [side().child(start).child(learn), side().child(part("Recent", look).children(games))]
    };
    row().w_full().px(16.0).pt(16.0).pb(16.0).gap(16.0).items_start().children(sides)
}

fn part(name: &'static str, look: &Look) -> El {
    let title = text(name).font(HEADING).color(look.soft).px(8.0).pb(4.0);
    col().key(name).role("group").label(name).w_full().child(title)
}

fn entry(
    image: &'static Icon,
    name: &str,
    look: &Look,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    row()
        .key(name.trim_end_matches('…').to_owned())
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .w_full()
        .h(ROW)
        .px(8.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .hover(look.hover)
        .child(icon(image, 16.0).color(look.soft).a11y_hidden())
        .child(row().shrink().min_w(0.0).child(line(name, BODY, look.ink)))
        .on_press(act)
}

/// A game, with the folder that it is in, as two can have the same name.
fn game(app: &App, it: &Path, look: &Look) -> El {
    let folder = it.to_owned();
    let is_open = app.project.as_ref().is_some_and(|project| project.folder == *it);
    let place = it.parent().map_or_else(String::new, studio_core::shown);
    entry(&icons::GAME, &name_of(it), look, move |app, tx| {
        app.show_over(None, tx);
        if !is_open {
            app.open_project(&folder);
        }
    })
    .key(it.display().to_string())
    .child(
        // The name comes first where there is little room.
        row().grow(1.0).w(0.0).pl(12.0).justify_end().child(line(&place, SMALL, look.muted)),
    )
}

/// Whether it is to be seen when the app starts with a game that it opened by itself.
pub fn at_start(app: &App) -> Option<Over> {
    (app.project.is_some() && !app.settings.hides_splash).then_some(Over::Splash)
}
