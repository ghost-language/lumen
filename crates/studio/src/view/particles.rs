//! The page of particles: they are seen in the middle, and around that is how they look and move.

mod inspect;
mod life;

use rune::{
    Cursor, Cx, Drag, El, ImageFilter, Key, KeyEvent, Phase, PointerButton, Tx, col, el, icon, row,
    text,
};

use super::sprite::{FIELD, bar, divider, srgb};
use super::viewport::{self, Sight};
use crate::app::App;
use crate::camera::Camera;
use crate::commands::Command;
use crate::icons;
use crate::particle_act::ParticleAct;
use crate::particles::ParticleEditor;
use crate::particles::templates::Template;
use crate::parts::{line, told};
use crate::previewing::Ground;
use crate::saving::Work;
use crate::theme::*;

/// How large the handle is of the place that particles come from.
const HANDLE: f32 = 26.0;

pub fn page(
    app: &App,
    editor: &ParticleEditor,
    camera: &Camera,
    look: &Look,
    cx: &Cx<App>,
    layer: &mut Vec<El>,
) -> El {
    let [wide, _] = cx.layout_size_in(&app.tabs.scope(), "particles").unwrap_or([900.0, 600.0]);
    let middle = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .child(stage(app, editor, camera, app.particle_art.ground, look))
        .child(life::life(app, editor, look, layer));
    let body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(middle)
        .child(inspect::inspector(app, editor, look, layer));
    col()
        .key("particles")
        .w_full()
        .h_full()
        .children(editor.upkeep().bar.as_ref().map(|it| bar(it, look)))
        .child(tools(app, editor, wide, look))
        .child(body)
        .child(status(app, editor, look))
}

/// The band over everything: what lets them go on, and others that can take their place.
fn tools(app: &App, editor: &ParticleEditor, wide: f32, look: &Look) -> El {
    let (image, name) =
        if editor.is_playing { (&icons::PAUSE, "Pause") } else { (&icons::PLAY, "Play") };
    let play = row()
        .key("play-particles")
        .role("button")
        .focusable(true)
        .label(name)
        .help(name)
        .help_keys(["Space"])
        .size(30.0, 26.0)
        .center()
        .radius(CONTROL)
        .fill(if editor.is_playing { look.select } else { look.hover })
        .hover(look.select)
        .child(icon(image, 13.0).color(if editor.is_playing { look.ink } else { look.green.ink }))
        .on_press(|app: &mut App, tx: &mut Tx| ParticleAct::Play.run(app, tx));
    let button = |key, act| look.command_button(key, Command::Particles(act), app);
    let chip = |it: Template| {
        row()
            .key(it.name())
            .role("button")
            .focusable(true)
            .label(it.name())
            .help(format!("Replace with the {} template", it.name()))
            .h(22.0)
            .px(8.0)
            .items_center()
            .radius(11.0)
            .border(1.0, look.line)
            .hover(look.select)
            .child(text(it.name()).font(SMALL).color(look.soft))
            .on_press(move |app: &mut App| {
                app.change_particles(|editor| editor.take(it.name(), it.settings()));
            })
    };
    // Where there is little room, the first ones are enough.
    let most = (((wide - 170.0) / 72.0).max(0.0) as usize).min(Template::ALL.len());
    let ground = look.icon_button(
        "particle-ground",
        &icons::CONTRAST,
        &format!("Background: {}", app.particle_art.ground.name()),
        |app, _| app.particle_art.ground = app.particle_art.ground.next(),
    );
    row()
        .key("particle-tools")
        .role("toolbar")
        .label("Particles")
        .w_full()
        .min_h(40.0)
        .px(8.0)
        .gap(3.0)
        .items_center()
        .child(play)
        .child(button("restart-particles", ParticleAct::Restart))
        .child(button("burst-particles", ParticleAct::Burst))
        .child(divider(look))
        .child(row().gap(4.0).children(Template::ALL[..most].iter().map(|it| chip(*it))))
        .child(el().grow(1.0))
        .child(ground)
}

/// The particles, with a handle on the place that they come from.
fn stage(app: &App, editor: &ParticleEditor, camera: &Camera, ground: Ground, look: &Look) -> El {
    let ([left, top, ..], zoom) = (camera.place(), camera.zoom());
    let [x, y] = [left + editor.at[0] * zoom, top + editor.at[1] * zoom];
    let [wide, tall] = editor.settings().area.map(|side| side * zoom);
    let drawn = editor.drawn.as_ref().map(|(it, [wide, tall])| {
        el().absolute(0.0, 0.0).size(*wide, *tall).pixels(it).image_filter(ImageFilter::Nearest)
    });
    // It has to be seen on what is behind it, whatever the window looks like.
    let ink = match ground {
        Ground::Dark => srgb([124, 192, 255, 255]),
        Ground::Light => srgb([11, 99, 184, 255]),
        Ground::Checks => look.blue.ink,
    };
    let area = (wide.max(tall) >= 1.0).then(|| {
        el().absolute(x - wide / 2.0 - 0.5, y - tall / 2.0 - 0.5)
            .size(wide + 1.0, tall + 1.0)
            .radius(1.0)
            .border(1.0, ink.alpha(0.45))
            .a11y_hidden()
    });
    let is_held = editor.held.is_some();
    let ring = row()
        .size(HANDLE, HANDLE)
        .center()
        .radius(HANDLE / 2.0)
        .border(1.5, ink.alpha(if is_held { 1.0 } else { 0.75 }))
        .fill(ink.alpha(if is_held { 0.22 } else { 0.10 }))
        .child(el().size(4.0, 4.0).radius(2.0).fill(ink));
    let handle = el()
        .key("emitter")
        .role("button")
        .focusable(true)
        .label("Emitter")
        .radius(HANDLE / 2.0)
        .on_key(|app: &mut App, key: &KeyEvent, _: &mut Tx| {
            if key.mods.cmd || key.mods.alt || key.mods.ctrl {
                return false;
            }
            let far = if key.mods.shift { 10.0 } else { 1.0 };
            let [x, y] = match key.key {
                Key::Left => [-far, 0.0],
                Key::Right => [far, 0.0],
                Key::Up => [0.0, -far],
                Key::Down => [0.0, far],
                _ => return false,
            };
            app.change_particles(|it| it.move_to([it.at[0] + x, it.at[1] + y]));
            true
        })
        .help("Drag to move the emitter")
        .absolute(x - HANDLE / 2.0, y - HANDLE / 2.0)
        .size(HANDLE, HANDLE)
        .cursor(Cursor::Move)
        .on_drag(move |app: &mut App, drag: &mut Drag, _: &mut Tx| {
            app.change_particles(|it| match drag.phase {
                Phase::Down => it.held = Some(it.at),
                _ => {
                    if let Some([x, y]) = it.held {
                        it.move_to([x + drag.dx / zoom, y + drag.dy / zoom]);
                    }
                    if drag.phase == Phase::Up {
                        it.held = None;
                    }
                }
            });
        })
        .child(ring);
    let stage = el()
        .key("stage")
        .label("Particles")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .focusable(true)
        .cursor(if camera.is_held() { Cursor::Grabbing } else { Cursor::Grab })
        .pointer_buttons([PointerButton::Middle])
        .on_drag(viewport::drag(Sight::Page))
        .children(drawn)
        .children(area)
        .child(handle);
    viewport::listen(stage, app, Sight::Page)
}

/// The line at the very bottom.
fn status(app: &App, editor: &ParticleEditor, look: &Look) -> El {
    let left = row().grow(1.0).w(0.0).gap(12.0).items_center();
    let trouble = app.art.note.clone().or_else(|| editor.trouble());
    let left = if let Some(why) = trouble {
        left.child(line(&told(&why), SMALL, look.red.ink).key("note").role("alert"))
    } else if let Some(said) = &app.art.said {
        left.child(line(said, SMALL, look.soft).key("said").role("status"))
    } else {
        let words = "Double-click the curve or the gradient to add a point. Right-click a point to \
                     delete it.";
        left.child(line(words, SMALL, look.muted))
    };
    let count = editor.system.count();
    let (words, ink) = if editor.is_full() {
        (format!("Limit of {count} reached"), look.amber.ink)
    } else {
        let what = if count == 1 { "particle" } else { "particles" };
        (format!("{count} {what}"), look.muted)
    };
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(left)
        .child(text(words).font(SMALL).color(ink))
}
