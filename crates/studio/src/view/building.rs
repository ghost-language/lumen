//! The window that builds a game: what it is made for, how far that is, and what came of it.
//!
//! Each platform has a row, which stays where it is from the first choice to the finished file.

use lumen::players::System;
use rune::{Cx, El, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Progress};
use studio_core::{shown, size_words};

use crate::app::App;
use crate::building::{Building, Made, Offer, Run, Shape};
use crate::explorer::FileAct;
use crate::icons;
use crate::parts::{line, sentence};
use crate::theme::*;

/// How tall the row of a platform is, unless it has more to say.
const ROW: f32 = 56.0;
/// How wide what stands at the end of one is.
const END: f32 = 76.0;
const BAR: f32 = 4.0;

pub fn window(app: &App, cx: &mut Cx<App>) -> El {
    cx.keyboard_focus_only();
    let look = super::look_of(app, cx);
    // A Mac draws its buttons over the window, which has to say itself what it is.
    let title = cfg!(target_os = "macos").then(|| {
        let name = line("Build", TITLE, look.soft);
        row().w_full().h(super::toolbar::TALL).center().window_drag().child(name)
    });
    let body = app.building.as_ref().map(|it| inside(app, it, &look));
    let whole = col().w_full().fill(look.shell).children(title).children(body);
    rune_kit::root(whole, Vec::new()).font(BODY).color(look.ink)
}

fn inside(app: &App, building: &Building, look: &Look) -> El {
    let is_running = building.run.is_some();
    let place = row()
        .w_full()
        .min_h(48.0)
        .px(14.0)
        .gap(12.0)
        .items_center()
        .child(text("Location").font(BODY).color(look.ink))
        .child(row().grow(1.0).w(0.0).justify_end().child(line(
            &shown(&app.builds_folder()),
            BODY,
            look.muted,
        )))
        .child(
            Button::new("Choose…")
                .variant(ButtonVariant::Neutral)
                .disabled(is_running)
                .on_press(App::ask_for_builds_folder)
                .build(&look.kit)
                .key("Choose…"),
        );
    let rows = building.offers.iter().map(|it| platform(it, is_running, look));
    let platforms = look.group(rows).key("platforms").role("group").label("Platforms");
    let problem = building.problem.as_ref().map(|why| {
        let why = format!("{}.", sentence(why));
        text(why).font(SMALL).color(look.red.ink).wrap().w_full().key("problem").role("alert")
    });
    col()
        .w_full()
        .px(20.0)
        .pt(if cfg!(target_os = "macos") { 8.0 } else { 20.0 })
        .pb(16.0)
        .gap(16.0)
        .child(head(building, look))
        .child(platforms)
        .child(look.group([place]))
        .children(problem)
        .child(foot(app, building, look))
}

/// The game, and how much of it is packed.
fn head(building: &Building, look: &Look) -> El {
    let (count, bytes) = building.size;
    let files = if count == 1 { "file" } else { "files" };
    let about = line(&format!("{count} {files}, {}", size_words(bytes)), BODY, look.muted);
    let packing = building.run.as_ref().and_then(|it| it.packing.as_ref());
    let about = match packing {
        None => row().w_full().h(20.0).child(about),
        Some((part, file)) => row()
            .w_full()
            .h(20.0)
            .gap(12.0)
            .items_center()
            .child(el().grow(1.0).w(0.0).child(bar(Some(*part), "Compressing files", look)))
            .child(row().w(150.0).child(line(
                &format!("Compressing {}", file.rsplit('/').next().unwrap_or_default()),
                SMALL,
                look.muted,
            ))),
    };
    row()
        .key("game")
        .w_full()
        .gap(14.0)
        .items_center()
        .child(look.solid(&icons::PACKAGE, BLUE, 44.0))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(1.0)
                .child(line(&building.name, PAGE, look.ink))
                .child(about),
        )
}

fn bar(part: Option<f32>, what: &str, look: &Look) -> El {
    Progress::new(part)
        .height(BAR)
        .color(look.blue.ink)
        .track_color(look.edge)
        .build(&look.kit)
        .label(what.to_owned())
}

/// Something that a game can be built as.
fn platform(offer: &Offer, is_running: bool, look: &Look) -> El {
    let shape = offer.shape;
    let is_in = offer.is_chosen || !is_running;
    let can_choose = offer.can() && !is_running;
    // A square fills its room, and looks larger than the others for that.
    let size = if shape == Shape::Game(System::Windows) { 18.0 } else { 22.0 };
    let image = icon(shape.icon(), size).color(look.ink).a11y_hidden();
    let said = match &offer.made {
        Made::Failed(why) => text(format!("{}.", sentence(why)))
            .font(SMALL)
            .color(look.red.ink)
            .wrap()
            .w_full()
            .role("alert"),
        Made::Writes(part) => row().w_full().h(16.0).items_center().child(bar(
            Some(*part),
            &format!("Building for {}", shape.name()),
            look,
        )),
        Made::Signs => row().w_full().h(16.0).items_center().child(bar(None, "Signing", look)),
        Made::Is { file, .. } => {
            line(&file.file_name().unwrap_or_default().to_string_lossy(), SMALL, look.muted)
        }
        Made::Not | Made::Waits => line(offer.about, SMALL, look.muted),
    };
    let words = |it: &str| Some(line(it, SMALL, look.muted));
    let end = match &offer.made {
        Made::Not => None,
        Made::Waits => words("Waiting"),
        Made::Writes(part) => words(&format!("{:.0}%", part * 100.0)),
        Made::Signs => words("Signing…"),
        Made::Is { size, .. } => words(&size_words(*size)),
        Made::Failed(_) => None,
    };
    let state = match &offer.made {
        Made::Is { .. } => Some(
            look.icon_button(
                "reveal",
                &icons::FOLDER_OPEN,
                FileAct::Reveal.title(),
                move |app: &mut App, tx: &mut Tx| app.reveal_build(shape, tx),
            )
            .key(format!("reveal {}", shape.name())),
        ),
        Made::Failed(_) => Some(icon(&icons::PROBLEM, 16.0).color(look.red.ink).label("Failed")),
        _ => None,
    };
    let is_done = matches!(offer.made, Made::Is { .. });
    let choice = row()
        .key(shape.name())
        .role("checkbox")
        .label(shape.name())
        .checked(offer.is_chosen)
        .focusable(can_choose)
        .disabled(!can_choose)
        .grow(1.0)
        .w(0.0)
        .min_h(ROW)
        .py(8.0)
        .pl(14.0)
        .gap(12.0)
        .items_center()
        .child(mark(offer.is_chosen, is_done, look))
        .child(row().size(28.0, 28.0).center().child(image))
        .child(
            col().grow(1.0).w(0.0).gap(1.0).child(line(shape.name(), TITLE, look.ink)).child(said),
        )
        .on_press(move |app: &mut App| app.choose_build(shape));
    row()
        .key(format!("row {}", shape.name()))
        .w_full()
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .opacity(if is_in && offer.can() { 1.0 } else { 0.45 })
        .child(choice)
        .children(end.map(|it| row().w(END).justify_end().child(it)))
        // It has its place before it is there, so that the words before it stay where they are.
        .child(row().w(26.0).center().children(state))
}

/// The box that says whether a platform is chosen, or that its file is there.
fn mark(is_chosen: bool, is_done: bool, look: &Look) -> El {
    let it = row().size(17.0, 17.0).center().radius(5.0).a11y_hidden();
    if !is_chosen {
        return it.fill(look.raised).border(1.0, look.edge);
    }
    let [top, bottom] = if is_done { GREEN } else { BLUE }.map(rune::Color::srgb);
    it.gradient(top, bottom).child(icon(&icons::CHECK, 13.0).color(rune::Color::WHITE))
}

/// What there is to say of the whole, and the button that begins it or ends it.
fn foot(app: &App, building: &Building, look: &Look) -> El {
    let why = app.why_no_build();
    let words = match (&building.run, why, building.last) {
        (Some(_), ..) => String::new(),
        (None, Some(why), _) => why.to_owned(),
        (None, None, Some((made, time))) => {
            let files = if made == 1 { "file" } else { "files" };
            format!("Built {made} {files} in {:.1} seconds", time.as_secs_f32())
        }
        (None, None, None) if app.replaces_build() => "Replaces the previous build".to_owned(),
        _ => String::new(),
    };
    let button = match &building.run {
        Some(run) => Button::new("Stop")
            .variant(ButtonVariant::Neutral)
            .disabled(Run::is_ending(run))
            .on_press(|app: &mut App, _: &mut Tx| app.stop_build()),
        None => Button::new("Build")
            .variant(ButtonVariant::Contrast)
            .disabled(why.is_some())
            .on_press(|app: &mut App, _: &mut Tx| app.build_game()),
    };
    let name = if building.run.is_some() { "Stop" } else { "Build" };
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(line(&words, SMALL, look.muted).key("said")))
        .child(button.build(&look.kit).key(name))
}
