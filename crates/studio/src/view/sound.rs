//! A sound that is open: its shape, which is pressed to go to a part of it, and its buttons.

use rune::{Cursor, Cx, Drag, El, Tx, col, el, icon, row, text};
use studio_core::wave;

use super::toolbar::TALL;
use crate::app::App;
use crate::icons;
use crate::sound::Sound;
use crate::theme::*;
use crate::view::keys::{Turn, turns};

/// How wide a bar of the shape is, and what is between two.
const BAR: f32 = 2.0;
const GAP: f32 = 2.0;
/// How tall the shape is.
const HIGH: f32 = 150.0;

pub fn page(app: &App, sound: &Sound, look: &Look, cx: &Cx<App>) -> El {
    let page = col().w_full().h_full().center().pb(TALL / 2.0);
    let heard = match sound.heard() {
        Some(Ok(heard)) => heard,
        Some(Err(why)) => {
            return page.child(look.empty(&icons::SOUND, "Can't play this file", why));
        }
        None => return page.child(text("Loading…").font(BODY).color(look.muted)),
    };
    let width = cx.layout_size_in(&app.tabs.scope(), "shape").map_or(0.0, |size| size[0]);
    let count = ((width + GAP) / (BAR + GAP)) as usize;
    let length = sound.length().max(f64::MIN_POSITIVE);
    let played = (sound.place() / length * count as f64) as usize;
    let bar = |(at, [low, high]): (usize, [f32; 2])| {
        // A bar is as far up as the sound is loud. What is silent is still a dot.
        let tall = (high.max(-low).min(1.0) * HIGH).max(BAR);
        let color = if at < played { look.ink } else { look.faint };
        el().w(BAR).h(tall).radius(BAR / 2.0).fill(color)
    };
    let shape = row()
        .key("shape")
        .focus_ring(RING, -RING, look.blue.ink)
        .role("slider")
        .label("Playback position")
        .w_full()
        .h(HIGH)
        .gap(GAP)
        .items_center()
        .cursor(Cursor::Pointer)
        .children(heard.bars(count).into_iter().enumerate().map(bar))
        .on_drag(|app: &mut App, drag: &mut Drag, _: &mut Tx| {
            if let Some(sound) = app.sound_mut() {
                sound.go_to(f64::from(drag.x / drag.w.max(1.0)));
            }
        });
    let shape = turns(shape, |app, turn| {
        if let Some(sound) = app.sound_mut() {
            let now = sound.place() / sound.length().max(f64::MIN_POSITIVE);
            sound.go_to(match turn {
                Turn::By(steps) => now + f64::from(steps) * 0.05,
                Turn::Other(steps) => now + f64::from(steps) * 0.01,
                Turn::Start | Turn::Reset => 0.0,
                Turn::End => 1.0,
            });
        }
    });
    let buttons = row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(play(sound, look))
        .child(text(wave::time(sound.place())).font(CODE).color(look.ink).key("place"))
        .child(text(wave::time(sound.length())).font(CODE).color(look.muted))
        .child(el().grow(1.0))
        .child(repeat(sound, look));
    let mut inside = col().w_full().max_w(760.0).px(32.0).gap(22.0).child(shape).child(buttons);
    if let Some(why) = &sound.trouble {
        inside = inside.child(text(why.clone()).font(SMALL).color(look.red.ink).wrap());
    }
    page.child(inside)
}

fn act(act: fn(&mut Sound)) -> impl Fn(&mut App, &mut Tx) {
    move |app, _| {
        if let Some(sound) = app.sound_mut() {
            act(sound);
        }
    }
}

fn play(sound: &Sound, look: &Look) -> El {
    let (image, name) =
        if sound.is_playing() { (&icons::PAUSE, "Pause") } else { (&icons::PLAY, "Play") };
    let button = row()
        .key("play-sound")
        .role("button")
        .label(name)
        .help(name)
        .help_keys(["Space"])
        .size(38.0, 38.0)
        .center()
        .focusable(true)
        .child(icon(image, 16.0).color(look.ink));
    look.raise(button, 19.0).on_press(act(Sound::play_or_pause))
}

fn repeat(sound: &Sound, look: &Look) -> El {
    let it = look.icon_button("loop", &icons::LOOP, "Loop", act(Sound::toggle_loop));
    let it = it.checked(sound.is_looping());
    if sound.is_looping() { it.fill(look.select) } else { it }
}
