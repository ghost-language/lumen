//! How long games take for a frame, without what the painter does:
//!
//! ```text
//! cargo bench -p lumen                    # those in `benchmarks/`, and two examples
//! cargo bench -p lumen -- examples/60_rpg # one game
//! ```
//!
//! The first number is what half of the frames stay under, and the second the mean, which has a part
//! in it of work that only some frames have. The last is the longest one, which is what a player sees
//! as a jerk.

use lumen::engine::{Engine, Nowhere, SIZE};
use lumen::game::Game;
use lumen::gamepad::Pads;
use lumen::paint::{Filter, Frame, Painter, ShaderId, TextureId};
use lumen::sound::Sound;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How many frames a game gets to know itself, and how many are timed.
const WARM: usize = 60;
const TIMED: usize = 400;

const GAMES: [&str; 6] = [
    BATTLE,
    "benchmarks/bunnies",
    "benchmarks/shapes",
    "benchmarks/text",
    "examples/60_rpg",
    "examples/70_rts",
];

/// This one has only its beginning in its folder. Everything else is that of a game.
const BATTLE: &str = "benchmarks/battle";
const BATTLE_IN: &str = "examples/70_rts";

fn main() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Cargo adds a flag of its own.
    let asked: Vec<String> = std::env::args().skip(1).filter(|it| !it.starts_with('-')).collect();
    let games = if asked.is_empty() { GAMES.map(String::from).to_vec() } else { asked };
    println!("{:24}{:>10}{:>10}{:>10}", "", "half", "mean", "longest");
    for name in games {
        let [half, mean, longest] = time(&top, &name).map(|time| time.as_secs_f64() * 1000.0);
        println!("{name:24}{half:7.2} ms{mean:7.2} ms{longest:7.2} ms");
    }
}

fn time(top: &Path, name: &str) -> [Duration; 3] {
    let size = SIZE.map(|side| side as u32);
    let find = |name| -> PathBuf { top.join(name).canonicalize().expect("there is such a game") };
    let main = find(name).join("main.gs");
    let folder = find(if name == BATTLE { BATTLE_IN } else { name });
    let engine = Engine::new(
        folder,
        Box::new(Nothing(0)),
        Box::new(Nowhere),
        Pads::none(),
        Sound::new(true),
        SIZE,
    );
    let mut game = Game::new(engine, false);
    game.start(&main);
    let mut times = Vec::new();
    for _ in 0..WARM + TIMED {
        let start = Instant::now();
        game.frame_after(1.0 / 60.0, size);
        times.push(start.elapsed());
        assert!(!game.is_over(), "the game has ended");
    }
    let mut times = times.split_off(WARM);
    times.sort_unstable();
    let mean = times.iter().sum::<Duration>() / TIMED as u32;
    [times[TIMED / 2], mean, times[TIMED - 1]]
}

/// A painter that paints nothing.
struct Nothing(u32);

impl Painter for Nothing {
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

    fn paint(&mut self, frame: &Frame) {
        std::hint::black_box(frame);
    }

    fn show(&mut self, _: [u32; 2]) {}

    fn pixels(&mut self) -> Result<Vec<u8>, String> {
        Err("nothing was painted".into())
    }

    fn describe(&self) -> String {
        "nothing".into()
    }
}
