//! The toolbar, which goes over the page and the panel, and the buttons for the sides.
//!
//! Nothing in it moves when a side opens or closes. The buttons for the sides are drawn once and
//! stay where they are, so that what is under the pointer after a press is what was there
//! before it.

use rune::{Cx, El, Tx, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Menu, MenuItem, Placement};
use studio_core::Panel;
use studio_core::update::Version;

use super::EDGE;
use super::panels::files::name_of;
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::parts::line;
use crate::theme::*;

/// How tall it is, and what is at the top of the sidebar.
pub const TALL: f32 = 38.0;
/// The button for the sidebar.
const BUTTON: f32 = 26.0;
/// How much of the window its name can have. One that is less wide than the other only names the game.
const NAME: f32 = 0.36;
const NARROW: f32 = 720.0;

/// What is at the top is quieter in a window that isn't in front, as on a Mac.
pub fn behind(app: &App, it: El) -> El {
    it.opacity(if app.is_in_front.get() { 1.0 } else { 0.5 })
}

/// Where the button for the sidebar ends. On a Mac it is beside the buttons of the window.
pub fn after_button(cx: &Cx<App>) -> f32 {
    before_button(cx) + BUTTON
}

fn before_button(cx: &Cx<App>) -> f32 {
    10.0_f32.max(cx.titlebar_inset() + 8.0)
}

/// The button that shows and hides the files. It lies over the window, in the same place
/// whether they are shown or not.
pub fn sidebar_button(app: &App, look: &Look, cx: &Cx<App>) -> El {
    look.command_button("toggle-sidebar", Command::Left, app)
        .absolute(before_button(cx), (TALL - BUTTON) / 2.0)
}

/// The name of the window, in the middle of it: the file that is seen, and the game, which has a
/// menu that opens another one.
pub fn name(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let game = app.project.as_ref().map_or("No Game", |it| &it.name);
    let file = app.opened().filter(|_| app.width.get() >= NARROW);
    let file = file.map(|it| line(it.name(), SMALL, look.muted).key("file-name"));
    let trigger = row()
        .key("game")
        .role("button")
        .label(format!("Game: {game}"))
        .h(BUTTON)
        .px(6.0)
        .gap(4.0)
        .radius(CONTROL)
        .items_center()
        .shrink()
        .min_w(0.0)
        .focusable(true)
        .hover(look.hover)
        .child(line(game, TITLE, look.ink))
        .child(icon(&icons::UP_DOWN, 12.0).color(look.muted));
    let menu = game_menu(app, trigger, look, layer).shrink().min_w(0.0);
    let name = row()
        .max_w(app.width.get() * NAME)
        .items_center()
        .children(file.map(|it| {
            let between = text("—").font(SMALL).color(look.faint).pl(5.0).a11y_hidden();
            row().shrink().min_w(0.0).items_center().child(it).child(between)
        }))
        .child(menu);
    let name = row().pin(Some(0.0), Some(0.0), Some(0.0), None).h(TALL).center().child(name);
    name.instant_changes()
}

/// What opens another game, and what there is where the system has no menu bar.
fn game_menu(app: &App, trigger: El, look: &Look, layer: &mut Vec<El>) -> El {
    let mut menu = Menu::new("game-menu")
        .label("Game")
        .trigger(trigger)
        .placement(Placement::Bottom)
        .min_width(236.0)
        .open(app.is_menu_open)
        .on_toggle(|app: &mut App| app.is_menu_open = !app.is_menu_open)
        .on_close(|app: &mut App| app.is_menu_open = false)
        .item(Command::New.item(app))
        .item(Command::Open.item(app));
    // The one that is open is the first of them.
    for (at, game) in app.other_games().take(5).enumerate() {
        if at == 0 {
            menu = menu.separator();
        }
        let folder = game.clone();
        menu = menu.item(
            MenuItem::new(name_of(game))
                .icon(&icons::GAME)
                .key(game.display().to_string())
                .on_select(move |app: &mut App| {
                    app.close_menus();
                    app.open_project(&folder);
                }),
        );
    }
    menu = menu.separator();
    if app.project.is_some() {
        menu =
            menu.item(Command::ReadAgain.item(app)).item(Command::ShowFolder.item(app)).separator();
    }
    menu.item(Command::Docs.item(app)).item(Command::Settings.item(app)).build(&look.kit, layer)
}

pub fn toolbar(app: &App, look: &Look) -> El {
    let bar = row()
        .key("toolbar")
        .w_full()
        .h(TALL)
        .pr(EDGE + 2.0)
        .gap(2.0)
        .items_center()
        .justify_end()
        .window_drag();
    let bar = bar.children(app.updating.ready().map(|version| update(version, look)));
    if app.project.is_none() {
        return bar;
    }
    // It is there only while a game runs, and comes first so that nothing moves for it.
    let again = app.is_running().then(|| {
        let play = |app: &mut App, tx: &mut Tx| Command::Play.run(app, tx);
        look.icon_button("play-again", &icons::AGAIN, Command::Play.name(app), play)
            .help_keys(Command::Play.keys())
    });
    bar.children(again)
        .child(play(app, look))
        .child(el().w(6.0))
        .child(look.command_button("open-outside", Command::OpenOutside, app))
        .child(look.command_button("toggle-chat", Command::Panel(Panel::Chat), app))
        .child(look.command_button("toggle-output", Command::Bottom, app))
        .child(look.command_button("toggle-panel", Command::Right, app))
}

/// What starts the new version that is there. It comes before everything else, so that nothing moves
/// for it.
fn update(version: Version, look: &Look) -> El {
    Button::new("Update")
        .variant(ButtonVariant::Neutral)
        .on_press(App::restart_to_update)
        .build(&look.kit)
        .key("update")
        .label("Restart to Update")
        .help(format!("Restarts Lumen Studio with version {version}"))
}

/// The button that runs the game, and stops it. It has nothing around it, as the logo has not: it
/// is solid and as bright as what is written, and the others are neither.
fn play(app: &App, look: &Look) -> El {
    let command = if app.is_running() { Command::Stop } else { Command::Play };
    let name = command.name(app);
    IconButton::new(command.icon())
        .variant(IconButtonVariant::Ghost)
        .label(name)
        .help(name)
        .on_press(move |app: &mut App, tx: &mut Tx| command.run(app, tx))
        .build(&look.kit)
        .key("play")
        .help_keys(command.keys())
}
