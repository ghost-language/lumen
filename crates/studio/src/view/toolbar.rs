//! The toolbar, which goes over the page and the panel, and the buttons for the sides.
//!
//! Nothing in it moves when a side opens or closes. The buttons for the sides are drawn once and
//! stay where they are, so that what is under the pointer after a press is what was there
//! before it.

use rune::{Cx, El, Tx, el, row};
use rune_kit::{IconButton, IconButtonVariant};
use studio_core::Panel;

use super::EDGE;
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::parts::line;
use crate::theme::*;

/// How tall it is, and what is at the top of the sidebar.
pub const TALL: f32 = 38.0;
/// The button for the sidebar.
const BUTTON: f32 = 26.0;
/// How much of the window its name can have. One that is less wide than the other has none.
const NAME: f32 = 0.36;
const NARROW: f32 = 720.0;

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

/// The name of the window, in the middle of it.
pub fn name(app: &App, look: &Look) -> Option<El> {
    let project = app.project.as_ref().filter(|_| app.width.get() >= NARROW)?;
    let name = match app.opened() {
        Some(opened) => format!("{} — {}", opened.name(), project.name),
        None => project.name.clone(),
    };
    let name = line(&name, SMALL, look.muted).key("window-name");
    let name = el().max_w(app.width.get() * NAME).child(name);
    let name = row().pin(Some(0.0), Some(0.0), Some(0.0), None).h(TALL).center().child(name);
    Some(name.instant_changes())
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
