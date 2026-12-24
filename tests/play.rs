//! Plays every example with keys and clicks at random, for much longer than
//! `make examples` can wait, to reach the menus and battles that lie further in.
//! `SEEDS` and `FRAMES` make it play for longer.

use lumen::engine::{Engine, Nowhere, SIZE};
use lumen::game::{Event, Game};
use lumen::gamepad::Pads;
use lumen::input::Button;
use lumen::paint::{Filter, Frame, Painter, ShaderId, TextureId};
use lumen::sound::Sound;
use std::path::Path;

/// Draws nothing, which is fast.
struct Blind(u32);

impl Painter for Blind {
    fn make_texture(&mut self, _: u32, _: u32, _: Option<&[u8]>) -> Result<TextureId, String> {
        self.0 += 1;
        Ok(TextureId(self.0))
    }
    fn change_texture(&mut self, _: TextureId, _: [u32; 2], _: [u32; 2], _: &[u8]) {}
    fn set_filter(&mut self, _: TextureId, _: Filter) {}
    fn drop_texture(&mut self, _: TextureId) {}
    fn make_shader(&mut self, _: &str) -> Result<ShaderId, String> {
        self.0 += 1;
        Ok(ShaderId(self.0))
    }
    fn drop_shader(&mut self, _: ShaderId) {}
    fn resize(&mut self, _: u32, _: u32) {}
    fn paint(&mut self, _: &Frame) {}
    fn show(&mut self, _: [u32; 2]) {}
    fn pixels(&mut self) -> Result<Vec<u8>, String> {
        Err("there are none".to_owned())
    }
    fn describe(&self) -> String {
        "nothing".to_owned()
    }
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

/// The keys that the examples use, but for Escape, which ends some of them.
const KEYS: [&str; 18] = [
    "Up",
    "Down",
    "Left",
    "Right",
    "W",
    "A",
    "S",
    "D",
    "Space",
    "Return",
    "E",
    "Space",
    "Backspace",
    "Tab",
    "F1",
    "F5",
    "F9",
    "M",
];

fn play(folder: &Path, seed: u64, frames: usize) {
    let window = SIZE.map(|side| side as u32);
    let engine = Engine::new(
        folder.to_owned(),
        Box::new(Blind(0)),
        Box::new(Nowhere),
        Pads::none(),
        Sound::new(true),
        SIZE,
    );
    let mut game = Game::new(engine, false);
    game.start(&folder.join("main.gs"));
    let mut dice = Dice(seed);
    let mut held = None;
    for frame in 0..frames {
        if game.is_over() {
            break;
        }
        if frame % 8 == 0 {
            // Most are let go at once. A few are held, so that a player gets somewhere.
            if held.is_some() && dice.below(3) > 0 {
                let name = held.take().expect("it was checked");
                game.handle(Event::Key { name, is_down: false, is_repeat: false });
            }
            if held.is_none() {
                let key = KEYS[dice.below(KEYS.len())];
                let name =
                    lumen::keys::find(key).unwrap_or_else(|| panic!("there is no key {key}"));
                game.handle(Event::Key { name, is_down: true, is_repeat: false });
                held = Some(name);
            }
        }
        if frame % 30 == 0 {
            let to = [dice.below(800) as f64, dice.below(600) as f64];
            game.handle(Event::Moved { to: Some(to), by: [1.0, 1.0] });
            game.handle(Event::Button {
                button: Button::Left,
                is_down: dice.below(2) == 0,
                clicks: 1,
            });
        }
        game.frame_after(1.0 / 60.0, window);
    }
    assert_eq!(game.status(), 0, "{} fails with seed {seed}", folder.display());
}

#[test]
fn examples_can_be_played() {
    // What they save goes where it is thrown away.
    let home = std::env::temp_dir().join(format!("lumen-play-{}", std::process::id()));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "every_example", "--nocapture"])
        .env("HOME", &home)
        .env("APPDATA", &home)
        .env("XDG_DATA_HOME", &home)
        .status()
        .unwrap();
    _ = std::fs::remove_dir_all(home);
    assert!(status.success());
}

#[test]
#[ignore = "examples_can_be_played runs it, with a home of its own"]
fn every_example() {
    let frames = std::env::var("FRAMES").map_or(3000, |frames| frames.parse().unwrap());
    let seeds = std::env::var("SEEDS").map_or(2, |seeds| seeds.parse().unwrap());
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    std::thread::scope(|threads| {
        for example in std::fs::read_dir(examples).unwrap() {
            let folder = example.unwrap().path();
            threads.spawn(move || (1..=seeds).for_each(|seed| play(&folder, seed, frames)));
        }
    });
}
