//! Where a game puts the pointer, and how it is held there.

use lumen::engine::{Engine, SIZE, Stage};
use lumen::game::Game;
use lumen::gamepad::Pads;
use lumen::paint::software::Software;
use lumen::sound::Sound;
use std::cell::Cell;
use std::rc::Rc;

/// A window on a Mac, where moving the pointer lets go of it.
#[derive(Default)]
struct Mac {
    is_held: Cell<bool>,
    at: Cell<[f64; 2]>,
}

struct Window(Rc<Mac>);

impl Stage for Window {
    fn move_cursor(&self, x: f64, y: f64) {
        self.0.at.set([x, y]);
        self.0.is_held.set(false);
    }

    fn hold_cursor(&self, _: bool, still: bool) {
        self.0.is_held.set(still);
    }
}

/// How the pointer is after a program has run.
fn after(name: &str, program: &str) -> Rc<Mac> {
    let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let main = folder.join("main.gs");
    std::fs::write(&main, format!("import \"lumen:mouse\";\n{program}")).unwrap();
    let mac = Rc::new(Mac::default());
    let painter = Box::new(Software::new(SIZE[0] as u32, SIZE[1] as u32));
    let window = Box::new(Window(mac.clone()));
    let engine = Engine::new(folder.clone(), painter, window, Pads::none(), Sound::new(true), SIZE);
    let mut game = Game::new(engine, true);
    game.start(&main);
    assert!(!game.has_report());
    _ = std::fs::remove_dir_all(&folder);
    mac
}

#[test]
fn a_pointer_that_is_locked_stays_locked_when_it_is_moved() {
    let mac = after("locked", "mouse.setRelativeMode(true);\nmouse.setPosition(100, 120);");
    assert_eq!(mac.at.get(), [100.0, 120.0]);
    assert!(mac.is_held.get());
}

#[test]
fn a_pointer_that_is_free_stays_free_when_it_is_moved() {
    let mac = after("free", "mouse.setPosition(100, 120);");
    assert!(!mac.is_held.get());
    let program =
        "mouse.setRelativeMode(true);\nmouse.setRelativeMode(false);\nmouse.setPosition(1, 2);";
    assert!(!after("freed", program).is_held.get());
}
