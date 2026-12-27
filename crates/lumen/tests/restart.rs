//! Starts games again after they failed, as the button in the error window does.

use lumen::engine::{Engine, Nowhere, SIZE};
use lumen::game::{Event, Game};
use lumen::gamepad::Pads;
use lumen::paint::software::Software;
use lumen::sound::Sound;
use std::path::PathBuf;
use std::rc::Rc;

/// A game in a folder of its own, which is gone after the test.
struct Played {
    folder: PathBuf,
    game: Game,
    engine: Rc<Engine>,
}

impl Played {
    /// As if there were a window, or a report would end it.
    fn new(name: &str, program: &str) -> Played {
        Played::start(name, program, true)
    }

    fn start(name: &str, program: &str, has_window: bool) -> Played {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let painter = Box::new(Software::new(SIZE[0] as u32, SIZE[1] as u32));
        let sound = Sound::new(true);
        let engine =
            Engine::new(folder.clone(), painter, Box::new(Nowhere), Pads::none(), sound, SIZE);
        let mut played = Played { folder, game: Game::new(engine.clone(), has_window), engine };
        played.paint("block.png", [255, 0, 0, 255]);
        played.write(program);
        played.game.start(&played.folder.join("main.gs"));
        played
    }

    fn write(&self, program: &str) {
        std::fs::write(self.folder.join("main.gs"), program).unwrap();
    }

    fn paint(&self, name: &str, color: [u8; 4]) {
        let pixels: Vec<u8> = color.repeat(16 * 16);
        let picture = lumen::picture::encode(16, 16, &pixels).unwrap();
        std::fs::write(self.folder.join(name), picture).unwrap();
    }

    fn frame(&mut self) {
        self.game.frame_after(0.1, SIZE.map(|side| side as u32));
    }

    fn press(&mut self, name: &'static str) {
        for is_down in [true, false] {
            self.game.handle(Event::Key { name, is_down, is_repeat: false });
        }
    }

    fn corner(&self) -> Vec<u8> {
        self.engine.canvas.borrow_mut().pixels().unwrap()[..4].to_vec()
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

const GAME: &str = r#"
import { Image } from "lumen:image";
import "lumen:canvas";
import "lumen:window";
import "lumen:mouse";
import "lumen:audio";

let image = null;
let frames = 0;

function load() {
    image = new Image("block.png");
    window.setTitle("Before");
    window.setSize(400, 300);
    window.setLogicalSize(200, 150);
    canvas.setBackgroundColor(0, 0, 255);
    audio.setVolume(0.5);
    mouse.hideCursor();
}

function update(delta) {
    frames += 1;
    if (frames == 3) { null.broken; }
}

function draw() { image.draw(0, 0); }
"#;

/// Shows a number by chance as a color, of which there are 16 million.
const CHANCE: &str = r#"
import "ghost:random";
import "lumen:canvas";

let parts = [1, 2, 3].map((part) => random.integer(0, 255));

function draw() {
    canvas.setColor(...parts);
    canvas.filledRectangle(0, 0, 10, 10);
}
"#;

#[test]
fn chance_is_another_one_each_time_a_game_is_played() {
    let mut played = Played::new("chance", CHANCE);
    played.frame();
    let first = played.corner();
    played.game.restart();
    played.frame();
    let again = played.corner();
    let mut other = Played::new("chance-other", CHANCE);
    other.frame();
    assert!(first != again && first != other.corner() && again != other.corner());
}

#[test]
fn chance_is_the_same_without_a_window() {
    let [mut one, mut two] =
        ["same-one", "same-two"].map(|name| Played::start(name, CHANCE, false));
    one.frame();
    two.frame();
    assert_eq!(one.corner(), two.corner());
    one.game.restart();
    one.frame();
    assert_eq!(one.corner(), two.corner());
}

#[test]
fn a_game_starts_again_with_what_was_changed() {
    let mut played = Played::new("again", GAME);
    played.frame();
    assert_eq!(played.corner(), [255, 0, 0, 255]);
    played.frame();
    played.frame();
    assert!(played.game.has_report());

    // The program and the picture are both mended.
    played.write(&GAME.replace("null.broken;", ""));
    played.paint("block.png", [0, 255, 0, 255]);
    played.press("R");
    assert!(!played.game.has_report() && !played.game.is_over());
    assert!(played.game.has_restarted() && !played.game.has_restarted());
    for _ in 0..5 {
        played.frame();
    }
    assert_eq!(played.corner(), [0, 255, 0, 255]);
    assert_eq!(played.engine.clock.frame.get(), 5);
    assert_eq!(played.game.status(), 0, "what failed before is over");
}

#[test]
fn nothing_of_the_old_game_is_left() {
    let mut played = Played::new("fresh", GAME);
    for _ in 0..3 {
        played.frame();
    }
    played.write("function update(delta) {}");
    played.press("R");
    let engine = &played.engine;
    assert_eq!(engine.canvas.borrow().view.window, SIZE);
    assert_eq!(engine.canvas.borrow().view.size(), SIZE);
    assert_eq!(*engine.window.title.borrow(), "Lumen");
    assert_eq!(engine.sound.volume(), 1.0);
    assert!(!engine.input.borrow().is_cursor_hidden);
    played.frame();
    assert_eq!(played.corner(), [0, 0, 0, 255]);
}

#[test]
fn a_program_that_can_not_be_read_can_be_mended() {
    let mut played = Played::new("mended", "let speed = 120\nlet name = 2;");
    played.frame();
    assert!(played.game.has_report());
    // Nothing was changed, so it is still wrong.
    played.press("Return");
    played.frame();
    assert!(played.game.has_report());
    played.write("let speed = 120;\nlet name = 2;");
    played.press("Return");
    played.frame();
    assert!(!played.game.has_report());
    assert_eq!(played.game.status(), 0);
}
