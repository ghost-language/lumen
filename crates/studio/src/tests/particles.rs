//! Makes and changes particles in a window.

use std::path::Path;

use lumen::color::Color;
use lumen::particles::{Playback, Settings as Particles, Stop, file};
use rune::PointerButton;

use super::*;
use crate::particle_act::ParticleAct;
use crate::particles::templates::Template;
use crate::particles::{ParticleEditor, Point};

fn editor(window: &Runtime<App>) -> &ParticleEditor {
    window.state.particles().expect("particles are seen")
}

fn settings(window: &Runtime<App>) -> &Particles {
    editor(window).settings()
}

fn command(window: &mut Runtime<App>, key: char, shift: bool) {
    let mods = Mods { shift, cmd: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command(key), mods });
    settle(window);
}

/// Makes some through the dialog.
pub(super) fn made(game: &Game, template: Template, name: &str) -> Runtime<App> {
    let mut window = window_with(Settings::default(), None, Some(game));
    window.update(|app, tx| Command::NewParticles.run(app, tx));
    settle(&mut window);
    press(&mut window, template.name());
    window.update(|_, tx| tx.focus("typed", false));
    settle(&mut window);
    letters(&mut window, name);
    press(&mut window, "Create");
    window
}

fn pull(window: &mut Runtime<App>, from: (f32, f32), to: (f32, f32)) {
    window.pointer_down(from.0, from.1);
    window.frame(1.0 / 60.0);
    window.pointer_move((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    window.frame(1.0 / 60.0);
    window.pointer_move(to.0, to.1);
    window.frame(1.0 / 60.0);
    window.pointer_up(to.0, to.1);
    settle(window);
}

fn twice(window: &mut Runtime<App>, (x, y): (f32, f32)) {
    for _ in 0..2 {
        window.pointer_down(x, y);
        window.pointer_up(x, y);
        window.frame(1.0 / 60.0);
    }
    settle(window);
}

fn at(window: &Runtime<App>, key: &str, x: f32, y: f32) -> (f32, f32) {
    let [left, top, wide, tall] = rect(window, key);
    let x = if x < 0.0 { 0.5 } else { (14.0 + x * (wide - 28.0)) / wide };
    (left + x * wide, top + y * tall)
}

/// Types a number into one of the fields.
fn put(window: &mut Runtime<App>, field: &'static str, number: &str) {
    window.update(move |_, tx| tx.focus(field, false));
    settle(window);
    command(window, 'a', false);
    letters(window, number);
    type_key(window, Key::Enter);
    settle(window);
}

#[test]
fn particles_are_made_changed_and_saved() {
    let game = Game::new("particles-made");
    let mut window = made(&game, Template::Smoke, "smoke");
    assert_eq!(opened(&window), "resources/smoke.particles");
    assert!(*settings(&window) == Template::Smoke.settings() && !window.state.is_changed());
    assert!(editor(&window).system.count() > 0, "they are there by themselves");
    assert!(editor(&window).drawn.is_some());

    // Space holds them, and lets them go on.
    letters(&mut window, " ");
    let steps = editor(&window).steps;
    settle(&mut window);
    assert_eq!(editor(&window).steps, steps);
    letters(&mut window, "r");
    settle(&mut window);
    assert!(editor(&window).steps > steps);

    // Another template takes their place, as one step.
    press(&mut window, "Fire");
    assert!(*settings(&window) == Template::Fire.settings());
    command(&mut window, 'z', false);
    assert!(*settings(&window) == Template::Smoke.settings());

    // A minimum takes the maximum with it.
    put(&mut window, "life-least", "4.5");
    assert_eq!(settings(&window).lifetime, [4.5, 4.5]);
    put(&mut window, "rate", "30");
    assert_eq!(settings(&window).rate, 30.0);
    command(&mut window, 'z', false);
    assert_eq!(settings(&window).rate, 16.0, "one step for each");
    command(&mut window, 'z', true);

    command(&mut window, 's', false);
    assert!(!window.state.is_changed());
    let bytes = fs::read(game.0.join("resources/smoke.particles")).unwrap();
    assert!(file::read(&bytes).unwrap() == *settings(&window));
}

#[test]
fn the_size_and_the_color_change_over_the_life() {
    let game = Game::new("particles-life");
    let mut window = made(&game, Template::Rain, "rain");
    let sizes = |window: &Runtime<App>| -> Vec<(f32, f32)> {
        settings(window).sizes.iter().map(|it| (it.at, it.value)).collect()
    };
    assert_eq!(sizes(&window), [(0.0, 1.5)]);

    // Two presses add a point, which is pulled then.
    let middle = at(&window, "size-curve", 0.5, 0.3);
    twice(&mut window, middle);
    assert_eq!(editor(&window).point, Point::Size(1));
    let (moment, size) = sizes(&window)[1];
    assert!((moment - 0.5).abs() < 0.01 && size == 1.5);
    put(&mut window, "point-size", "3");
    put(&mut window, "point-time", "100");
    assert_eq!(sizes(&window), [(0.0, 1.5), (1.0, 3.0)]);
    let [left, top, wide, tall] = rect(&window, "size-curve");
    let top_size = 4.0;
    let from = (left + wide - 14.0, top + tall - 6.0 - 3.0 / top_size * (tall - 18.0));
    pull(&mut window, from, (from.0 - 60.0, top + tall - 6.0));
    let (moment, size) = sizes(&window)[1];
    assert!(moment < 1.0 && size == 0.0, "{moment} {size}");
    command(&mut window, 'z', false);
    assert_eq!(sizes(&window)[1], (1.0, 3.0), "a pull is one step");
    type_key(&mut window, Key::Delete);
    assert_eq!(sizes(&window), [(0.0, 1.5)]);
    type_key(&mut window, Key::Delete);
    assert_eq!(sizes(&window).len(), 1, "one of them stays");

    // A press on a color shows what to pick another one with, and a right-click takes it out.
    assert_eq!(settings(&window).colors.len(), 3);
    let stop = at(&window, "color-stops", 0.2, 0.75);
    window.pointer_down(stop.0, stop.1);
    window.pointer_up(stop.0, stop.1);
    settle(&mut window);
    assert_eq!(editor(&window).point, Point::Color(1));
    assert!(window.find("point-picker").is_some());
    window.update(|app, _| app.change_particles(|it| it.set_color([255, 0, 0])));
    assert_eq!(settings(&window).colors[1].value, Color([255, 0, 0, 0xc0]));
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("point-picker").is_none());
    window.button_down(stop.0, stop.1, PointerButton::Secondary);
    window.button_up(stop.0, stop.1, PointerButton::Secondary);
    settle(&mut window);
    assert_eq!(settings(&window).colors.len(), 2);
}

/// Presses what a list that is open has.
fn pick(window: &mut Runtime<App>, name: &str) {
    let roles = ["menuitem", "menuitemcheckbox", "menuitemradio"];
    let found = roles.iter().find_map(|role| window.find_by_role(role, name).ok());
    let [x, y, w, h] = found.unwrap_or_else(|| panic!("there is no `{name}`")).rect;
    window.pointer_down(x + w / 2.0, y + h / 2.0);
    window.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(window);
}

/// A sprite with frames that are one color each.
fn sprite(place: &Path, frames: &[[u8; 4]]) {
    use studio_core::sprite::{Begin, Cel, Image, Sprite, SpriteFile};
    let mut sprite = Sprite::new(8, 8);
    for (at, color) in frames.iter().enumerate() {
        if at > 0 {
            sprite.add_frame(at - 1, Begin::Empty);
        }
        let image = Image::from_fn(8, 8, |_| *color);
        sprite.put(0, at, Cel { at: [0, 0], image, opacity: 255 });
    }
    fs::write(place, SpriteFile::new(sprite).write().unwrap()).unwrap();
}

/// How many pixels of what is seen have a color.
fn count(editor: &ParticleEditor, of: impl Fn(&[u8; 4]) -> bool) -> usize {
    let (pixels, _) = editor.drawn.as_ref().unwrap();
    pixels.rgba().as_chunks::<4>().0.iter().filter(|it| of(it)).count()
}

#[test]
fn particles_show_a_sprite() {
    let game = Game::new("particles-sprite");
    let place = game.0.join("resources/dot.sprite");
    let (red, green) = (|it: &[u8; 4]| it[0] > 200 && it[1] < 60, |it: &[u8; 4]| it[1] > 200);
    sprite(&place, &[[255, 0, 0, 255], [0, 0, 255, 255]]);
    let mut window = made(&game, Template::Confetti, "dots");
    press(&mut window, "particle-image-button");
    pick(&mut window, "resources/dot.sprite");
    let now = settings(&window);
    assert_eq!(now.image.as_deref(), Some("dot.sprite"), "as from the folder of its own file");
    // It is as large as it was drawn, and has no color over it.
    assert_eq!(now.sizes, [Stop { at: 0.0, value: 8.0 }]);
    assert!(now.colors.iter().all(|it| it.value.0[..3] == [255; 3]));
    press(&mut window, "particle-playback-button");
    pick(&mut window, "Random Frame");
    assert_eq!(settings(&window).playback, Playback::Random);

    let burst = |window: &mut Runtime<App>| {
        window.update(|app, _| {
            app.change_particles(|it| {
                it.restart();
                it.stand_at(0.6);
            });
        });
        window.frame(1.0 / 60.0);
        window.frame(1.0 / 60.0);
    };
    burst(&mut window);
    let seen = editor(&window);
    assert!(count(seen, red) > 100 && count(seen, |it| it[2] > 200 && it[0] < 60) > 100);
    assert_eq!(count(seen, green), 0);

    // It is read again once it is saved, and what is wrong with it is said.
    sprite(&place, &[[0, 255, 0, 255]]);
    window.update(|app, _| app.catch_up());
    burst(&mut window);
    assert!(count(editor(&window), green) > 100 && count(editor(&window), red) == 0);
    fs::remove_file(&place).unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    let why = editor(&window).trouble().unwrap();
    assert_eq!(why, "Can't open `dot.sprite`: it doesn't exist.");
    press(&mut window, "particle-image-button");
    pick(&mut window, "None");
    assert_eq!(settings(&window).image, None);
}

#[test]
fn particles_have_their_image_inside() {
    let game = Game::new("particles-image");
    let mut window = made(&game, Template::Confetti, "dots");
    press(&mut window, "particle-image-button");
    pick(&mut window, "resources/hero.png");
    assert_eq!(settings(&window).image.as_deref(), Some("hero.png"));
    type_key(&mut window, Key::Command('s'));
    fs::remove_file(game.0.join("resources/hero.png")).unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert_eq!(editor(&window).trouble(), None, "it has a copy");

    // What a game plays has it as well.
    let place = game.0.join("resources/dots.particles");
    assert!(studio_core::pack::read(&place.join("hero.png")).is_ok());
}

#[test]
fn the_emitter_is_moved_and_bursts_come_again() {
    let game = Game::new("particles-emitter");
    let mut window = made(&game, Template::Explosion, "bang");
    let was = editor(&window).at;
    let from = window.find("emitter").unwrap();
    pull(&mut window, from, (from.0 + 40.0, from.1));
    let zoom = window.state.camera().unwrap().zoom();
    assert!((editor(&window).at[0] - was[0] - 40.0 / zoom).abs() < 0.5);
    assert!(!window.state.is_changed(), "where they are seen is not in the file");

    // It is over at some time, and comes again by itself.
    window.update(|app, _| {
        app.change_particles(|it| {
            it.restart();
            let mut counts = Vec::new();
            for _ in 0..240 {
                it.move_on(1.0 / 60.0);
                counts.push(it.system.count());
            }
            let bursts = counts.windows(2).filter(|it| it[0] == 0 && it[1] > 0).count();
            assert!(bursts >= 2, "{counts:?}");
        });
    });
    window.update(|app, tx| ParticleAct::Burst.run(app, tx));
    assert!(editor(&window).system.count() >= 120);
}

#[test]
fn others_begin_where_particles_end() {
    let game = Game::new("particles-sub-emitter");
    let sparks = game.0.join("resources/sparks.particles");
    let write = |color: Color, sub_emitter: Option<&str>| {
        let settings = Particles {
            burst: 30,
            lifetime: [5.0; 2],
            speed: [20.0, 40.0],
            sizes: vec![Stop { at: 0.0, value: 6.0 }],
            colors: vec![Stop { at: 0.0, value: color }],
            sub_emitter: sub_emitter.map(str::to_owned),
            ..Particles::default()
        };
        fs::write(&sparks, file::write(&settings)).unwrap();
    };
    let (red, green) = (|it: &[u8; 4]| it[0] > 200 && it[1] < 60, |it: &[u8; 4]| it[1] > 200);
    write(Color::rgb(255, 0, 0), None);
    let mut window = made(&game, Template::Smoke, "rocket");
    assert!(window.find("open-below").is_none());
    press(&mut window, "particle-below-button");
    let itself = window.find_by_role("menuitemcheckbox", "resources/rocket.particles");
    assert!(itself.is_err(), "it can't be its own");
    pick(&mut window, "resources/sparks.particles");
    assert_eq!(settings(&window).sub_emitter.as_deref(), Some("sparks.particles"));

    let burst = |window: &mut Runtime<App>| {
        window.update(|app, _| {
            app.change_particles(|it| {
                it.restart();
                it.stand_at(3.5);
            });
        });
        window.frame(1.0 / 60.0);
        window.frame(1.0 / 60.0);
    };
    burst(&mut window);
    assert!(count(editor(&window), red) > 100);

    // They are read again once they are saved, and one that leads back says so.
    write(Color::rgb(0, 255, 0), None);
    window.update(|app, _| app.catch_up());
    burst(&mut window);
    assert!(count(editor(&window), green) > 100 && count(editor(&window), red) == 0);
    write(Color::WHITE, Some("rocket.particles"));
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    let why = editor(&window).trouble().unwrap();
    assert_eq!(why, "Can't open `rocket.particles`: it leads back to the same file.");

    // The button beside it goes there, where the ones that use it are listed.
    command(&mut window, 's', false);
    press(&mut window, "open-below");
    assert_eq!(opened(&window), "resources/sparks.particles");
    assert!(window.find("used resources/rocket.particles").is_some());
}

#[test]
fn trails_and_turbulence_are_set_in_the_inspector() {
    let game = Game::new("particles-trail");
    let mut window = made(&game, Template::Rain, "rain");
    // What has no meaning yet isn't there.
    assert!(window.find("swirl-size").is_none() && window.find("trail-width").is_none());
    put(&mut window, "turbulence", "30");
    put(&mut window, "swirl-size", "80");
    put(&mut window, "trail", "0.25");
    put(&mut window, "trail-width", "50");
    let now = settings(&window);
    assert_eq!((now.turbulence, now.turbulence_size), (30.0, 80.0));
    assert_eq!((now.trail, now.trail_width), (0.25, 0.5));
    assert!(editor(&window).system.settings.trail > 0.0, "it is seen at once");
    command(&mut window, 'z', false);
    assert_eq!(settings(&window).trail_width, 1.0);
}
