//! What a game is built as, and how that goes.

use std::path::Path;

use lumen::players::System;
use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Dialog};
use studio_core::shown;

use crate::app::App;
use crate::building::{Building, Offer, Shape};
use crate::explorer::FileAct;
use crate::icons;
use crate::parts::{line, sentence};
use crate::theme::*;

/// How large the picture of a system is.
const TILE: [f32; 2] = [96.0, 72.0];

pub fn building(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(building) = &app.building else { return };
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let foot = row().w_full().gap(8.0).items_center();
    let (image, colors, title, about) = match building {
        Building::Asked(offers) => return asking(app, offers, look, layer),
        Building::Running { .. } => (&icons::PACKAGE, BLUE, "Building…".to_owned(), String::new()),
        Building::Done(made) => (&icons::PACKAGE, GREEN, built(made), said_of(made)),
        Building::Failed(why) => (
            &icons::PROBLEM,
            RED,
            "Couldn't build the game".to_owned(),
            format!("{}.", sentence(why)),
        ),
    };
    let foot = match building {
        Building::Asked(_) | Building::Running { .. } => None,
        Building::Done(_) => {
            let show = FileAct::Reveal.title();
            Some(
                foot.child(el().grow(1.0))
                    .child(button(show, ButtonVariant::Neutral, App::reveal_build))
                    .child(button("Done", ButtonVariant::Contrast, |app, _| app.end_build())),
            )
        }
        Building::Failed(_) => Some(foot.child(el().grow(1.0)).child(button(
            "OK",
            ButtonVariant::Contrast,
            |app, _| app.end_build(),
        ))),
    };
    let inside = col()
        .w_full()
        .px(20.0)
        .pt(26.0)
        .pb(18.0)
        .gap(22.0)
        .child(look.hero(image, colors, &title, &about))
        .children(foot);
    Dialog::new("building", title)
        .open(true)
        .header(false)
        .fit()
        .width(400.0)
        .on_close(|app: &mut App| app.end_build())
        .child(inside)
        .build(&look.kit, layer);
}

fn name(file: &Path) -> String {
    file.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn built(made: &[std::path::PathBuf]) -> String {
    match made {
        [one] => format!("Building {}", name(one)),
        _ => format!("Building {} files", made.len()),
    }
}

fn said_of(made: &[std::path::PathBuf]) -> String {
    let is_package = |it: &Path| lumen::archive::is_archive(it);
    match made {
        [one] if is_package(one) => "Players need Lumen to run it.".to_owned(),
        [_] => "Players don't need Lumen to run it.".to_owned(),
        _ => made.iter().map(|it| name(it)).collect::<Vec<_>>().join("\n"),
    }
}

/// Asks what the game is to be built as, and where to.
fn asking(app: &App, offers: &[Offer], look: &Look, layer: &mut Vec<El>) {
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let tiles = row()
        .key("formats")
        .role("group")
        .label("Formats")
        .w_full()
        .justify_between()
        .children(offers.iter().map(|it| tile(it, look)));
    let place = row()
        .w_full()
        .min_h(48.0)
        .px(14.0)
        .gap(12.0)
        .items_center()
        .child(row().w(72.0).child(text("Location").font(BODY).color(look.ink)))
        .child(row().grow(1.0).w(0.0).child(line(&shown(&app.builds_folder()), BODY, look.muted)))
        .child(button("Choose…", ButtonVariant::Neutral, App::ask_for_builds_folder));
    let why = app.why_no_build();
    let words = match why {
        Some(why) => why,
        None if app.replaces_build() => "Replaces the previous build",
        None => "",
    };
    let build = Button::new("Build")
        .variant(ButtonVariant::Contrast)
        .disabled(why.is_some())
        .on_press(|app: &mut App, _: &mut Tx| app.build_game())
        .build(&look.kit)
        .key("Build");
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(line(words, SMALL, look.muted).key("no-build")))
        .child(button("Cancel", ButtonVariant::Neutral, |app, _| app.end_build()))
        .child(build);
    let missing = app.no_offer().map(|why| {
        text(why.to_owned()).font(SMALL).color(look.muted).wrap().w_full().key("missing")
    });
    let hero = look.hero(
        &icons::PACKAGE,
        BLUE,
        "Build Game",
        "Players don't need Lumen, except to open a package.",
    );
    Dialog::new("building", "Build Game")
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close(|app: &mut App| app.end_build())
        .child(
            col()
                .w_full()
                .px(24.0)
                .pt(28.0)
                .pb(20.0)
                .gap(20.0)
                .child(hero)
                .child(tiles)
                .children(missing)
                .child(look.group([place]))
                .child(foot),
        )
        .build(&look.kit, layer);
}

/// Something that a game can be built as.
fn tile(offer: &Offer, look: &Look) -> El {
    let (shape, is_chosen, can) = (offer.shape, offer.is_chosen, offer.can());
    let color = if is_chosen { look.ink } else { look.soft };
    // A square fills its room, and looks larger than the others for that.
    let size = if shape == Shape::Game(System::Windows) { 23.0 } else { 28.0 };
    let [wide, tall] = TILE;
    let picture = row()
        .size(wide, tall)
        .fill(look.hover)
        .center()
        .child(icon(shape.icon(), size).color(color));
    look.choice(shape.name(), picture, is_chosen)
        .role("checkbox")
        .child(text(offer.about).font(SMALL).color(look.muted).mt(-4.0))
        .opacity(if can { 1.0 } else { 0.4 })
        .disabled(!can)
        .on_press(move |app: &mut App| app.choose_build(shape))
}
