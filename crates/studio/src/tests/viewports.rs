//! Zooms and pans everything that can be, each in the same ways.

use lumen::synth::{BAR, Note};
use rune::PointerButton;

use super::*;
use crate::camera::View;
use crate::map_act::MapAct;
use crate::particles::templates::Template;
use crate::view::viewport::Sight;

/// Draws it again, without waiting for what fades or slides.
fn soon(window: &mut Runtime<App>) {
    for _ in 0..2 {
        window.frame(1.0 / 60.0);
    }
}

fn key(window: &mut Runtime<App>, key: Key) {
    let mods = Mods { cmd: matches!(key, Key::Command(_)), ..Mods::default() };
    window.key(KeyEvent { key, mods });
    soon(window);
}

/// How large something is drawn, and where a point of it is.
fn seen(window: &mut Runtime<App>, place: Sight) -> (f32, [f32; 2]) {
    let of_time = |it: &crate::timeline::Timeline| (it.zoom(), it.at.map(|it| -it));
    match place {
        Sight::Notes => of_time(&window.state.song().unwrap().roll),
        Sight::Clips => {
            let editor = window.state.song().unwrap();
            let (zoom, [x, _]) = of_time(&editor.lanes);
            (zoom, [x, -editor.scrolled.get()])
        }
        _ => {
            let app = &mut window.state;
            let camera = match place {
                Sight::Page => app.camera().unwrap(),
                Sight::Preview => app.previewing.looking.camera_mut().unwrap(),
                _ => app.map_art.looking.camera_mut().unwrap(),
            };
            let [left, top, ..] = camera.place();
            (camera.zoom(), [left, top])
        }
    }
}

fn look(window: &mut Runtime<App>, place: Sight, act: fn(&mut dyn View)) {
    window.update(|app, tx| _ = app.look(place, tx, |it| act(it)));
    soon(window);
}

fn wheel(window: &mut Runtime<App>, wheel: WheelEvent) {
    window.wheel_event(wheel);
    soon(window);
}

/// Draws it large enough to go in every direction, and says where it is.
fn start(window: &mut Runtime<App>, place: Sight) -> (f32, [f32; 2]) {
    look(window, place, |it| {
        it.fit();
        it.usual();
    });
    for _ in 0..if place == Sight::Tiles { 9 } else { 5 } {
        look(window, place, |it| it.closer(None));
    }
    if !matches!(place, Sight::Page | Sight::Preview) {
        look(window, place, |it| it.move_by([9000.0, 9000.0]));
    }
    look(window, place, |it| it.move_by([-40.0, -30.0]));
    seen(window, place)
}

/// Does everything that zooms and pans to what is at `name`.
fn all(window: &mut Runtime<App>, place: Sight, name: &str) {
    let what = format!("{place:?}");
    let [left, top, wide, tall] = rect(window, name);
    let (x, y) = (left + wide * 0.6, top + tall * 0.6);
    window.pointer_move(x, y);
    soon(window);
    let cmd = Mods { cmd: true, ..Mods::default() };
    let shift = Mods { shift: true, ..Mods::default() };
    let at = |dx: f32, dy: f32| WheelEvent::new(dx, dy).at(x, y);

    // Two fingers move it, also while it coasts.
    let (zoom, before) = start(window, place);
    wheel(window, at(-24.0, -15.0).precise(true));
    let (is, after) = seen(window, place);
    assert_eq!(is, zoom, "{what}: two fingers don't zoom");
    assert!(after[0] < before[0] && after[1] < before[1], "{what}: {before:?} {after:?}");
    wheel(window, at(24.0, 15.0).precise(true).momentum(true));
    let (_, back) = seen(window, place);
    assert!([0, 1].iter().all(|it| (back[*it] - before[*it]).abs() < 0.1), "{what}: {back:?}");

    // They zoom with the command key, and by pinching. So does a wheel, with it and without.
    let zooms = [at(0.0, 40.0).precise(true).mods(cmd), at(0.0, 40.0), at(0.0, 40.0).mods(cmd)];
    for event in zooms {
        let (zoom, _) = start(window, place);
        wheel(window, event);
        assert!(seen(window, place).0 > zoom, "{what}: {event:?}");
    }
    // Every click is a step, and there is no waiting for a second one.
    let (zoom, _) = start(window, place);
    wheel(window, at(0.0, 4.0).ticks(Some(1.0)));
    let (once, _) = seen(window, place);
    wheel(window, at(0.0, 4.0).ticks(Some(1.0)));
    assert!(zoom < once && once < seen(window, place).0, "{what}: each click of a wheel");
    let (zoom, _) = start(window, place);
    window.magnify_event(MagnifyEvent::new(-0.25).at(x, y));
    soon(window);
    assert!(seen(window, place).0 < zoom, "{what}: pinching");

    // With Shift a wheel goes sideways.
    let (zoom, before) = start(window, place);
    wheel(window, at(0.0, -40.0).mods(shift));
    let (is, after) = seen(window, place);
    assert!(
        is == zoom && after[0] < before[0] && after[1] == before[1],
        "{what}: {before:?} {after:?}"
    );

    // The middle button takes hold of it.
    let (zoom, before) = start(window, place);
    window.button_down(x, y, PointerButton::Middle);
    soon(window);
    window.pointer_move(x - 20.0, y - 12.0);
    soon(window);
    window.button_up(x - 20.0, y - 12.0, PointerButton::Middle);
    soon(window);
    let (is, after) = seen(window, place);
    assert!(
        is == zoom && after[0] < before[0] && after[1] < before[1],
        "{what}: {before:?} {after:?}"
    );
    window.pointer_move(x, y);
    soon(window);

    // The keys are for what the pointer is over.
    let (zoom, _) = start(window, place);
    key(window, Key::Command('='));
    assert!(seen(window, place).0 > zoom, "{what}: larger");
    key(window, Key::Command('-'));
    key(window, Key::Command('-'));
    assert!(seen(window, place).0 < zoom, "{what}: smaller");
    key(window, Key::Command('0'));
    look(window, place, |it| assert!(it.is_fitting()));
    let mods = Mods { cmd: true, alt: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command('0'), mods });
    soon(window);
    assert_eq!(seen(window, place).0, 1.0, "{what}: its own size");
}

/// Has Space move it, with the button that does something else otherwise.
fn with_space(window: &mut Runtime<App>, place: Sight, name: &str) {
    let [left, top, wide, tall] = rect(window, name);
    let (x, y) = (left + wide * 0.6, top + tall * 0.6);
    let (zoom, before) = start(window, place);
    window.pointer_move(x, y);
    key(window, Key::Text(" ".to_owned()));
    assert!(window.state.art.is_space);
    window.pointer_down(x, y);
    soon(window);
    window.pointer_move(x - 20.0, y - 12.0);
    soon(window);
    window.pointer_up(x - 20.0, y - 12.0);
    window.state.art.is_space = false;
    soon(window);
    let (is, after) = seen(window, place);
    // It is drawn on whole points.
    let is_near = |side: usize, by: f32| (after[side] - before[side] - by).abs() <= 1.0;
    assert!(
        is == zoom && is_near(0, -20.0) && is_near(1, -12.0),
        "{place:?}: {before:?} {after:?}"
    );
}

#[test]
fn a_picture_and_the_panel_beside_it_are_looked_at_in_the_same_ways() {
    let game = Game::new("viewport-picture");
    let mut window = preview(&game);
    all(&mut window, Sight::Page, "stage");
    with_space(&mut window, Sight::Page, "stage");
}

#[test]
fn a_map_its_tiles_and_its_preview_are_looked_at_in_the_same_ways() {
    let game = maps::game("viewport-map");
    let mut window = maps::with_map(&game);
    let stamp = window.state.map_art.tools.stamp.clone();
    for (place, key) in
        [(Sight::Page, "stage"), (Sight::Tiles, "tiles-stage"), (Sight::Preview, "preview-stage")]
    {
        all(&mut window, place, key);
        with_space(&mut window, place, key);
    }
    assert!(!window.state.is_changed(), "nothing was drawn");
    assert_eq!(window.state.map_art.tools.stamp, stamp, "no tile was chosen");

    // The sheet by itself, and what the keys are for once the pointer has gone.
    window.pointer_move(2.0, 2.0);
    settle(&mut window);
    assert_eq!(window.state.viewed(), Some(Sight::Page));
    window.update(|app, tx| MapAct::OpenTiles.run(app, tx));
    settle(&mut window);
    assert!(window.state.tiles().is_some());
    all(&mut window, Sight::Page, "stage");
    with_space(&mut window, Sight::Page, "stage");
    assert!(!window.state.is_changed(), "nothing was marked");
}

#[test]
fn a_song_is_looked_at_in_the_same_ways() {
    let game = Game::new("viewport-song");
    let mut window = songs::made(&game, Command::NewSong, "town");
    window.update(|app, _| {
        app.change_song(|it| {
            for _ in 0..7 {
                it.add_track("More", crate::song::presets::kit(""));
            }
            it.choose_track(0);
            it.set_length(BAR * 8);
            it.change_notes("Notes", false, |it| it.notes.push(Note::new(0, 24, 60)));
        });
    });
    settle(&mut window);
    let was = window.state.song().unwrap().song().clone();
    all(&mut window, Sight::Clips, "lanes");
    all(&mut window, Sight::Notes, "roll");
    assert!(*window.state.song().unwrap().song() == was, "nothing was written");
}

#[test]
fn particles_are_looked_at_in_the_same_ways() {
    let game = Game::new("viewport-particles");
    let mut window = particles::made(&game, Template::Fire, "fire");
    all(&mut window, Sight::Page, "stage");
}
