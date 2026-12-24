//! What a game imports, as in `import "lumen:canvas"`.

mod audio;
mod canvas;
mod color;
mod editor;
mod filesystem;
mod font;
mod image;
mod joystick;
mod keyboard;
mod lumen;
mod map;
mod mouse;
mod system;
mod timer;
mod window;

use crate::engine::{Engine, Nowhere};
use crate::gamepad::Pads;
use crate::paint::software::Software;
use crate::sound::Sound;
use ghost_lang::host::Module;
use ghost_lang::{Checker, Interpreter};
use std::path::PathBuf;
use std::rc::Rc;

/// Every module, as it is for one game.
fn all(engine: &Rc<Engine>) -> impl Iterator<Item = Module> {
    let modules = [
        audio::module,
        canvas::module,
        color::module,
        editor::module,
        filesystem::module,
        font::module,
        image::module,
        joystick::module,
        keyboard::module,
        lumen::module,
        map::module,
        mouse::module,
        system::module,
        timer::module,
        window::module,
    ];
    modules.into_iter().map(|module| module(engine))
}

/// Adds every module to an interpreter.
pub fn register(engine: &Rc<Engine>, ghost: &mut Interpreter) {
    all(engine).for_each(|module| ghost.add_module("lumen", module));
}

/// Tells a checker what every module has, for a tool that looks for mistakes in a game
/// without running it. There is no window, and nothing is heard.
pub fn describe(checker: &mut Checker) {
    let painter = Box::new(Software::new(1, 1));
    let folder = PathBuf::new();
    let engine =
        Engine::new(folder, painter, Box::new(Nowhere), Pads::none(), Sound::new(true), [1, 1]);
    all(&engine).for_each(|module| checker.add_module("lumen", module));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_checked_without_running() {
        let mut checker = Checker::new();
        describe(&mut checker);
        let text = "import \"lumen:canvas\";\nimport \"lumen:image\" as pictures;\n\
                    canvas.setColor(1, 1, 1);\ncanvas.setColour(1);";
        checker.add_text("main.gs", text);
        let faults = checker.finish();
        let [fault] = &faults[..] else { panic!("{faults:?}") };
        assert!(fault.message.contains("setColour"), "{}", fault.message);
    }
}
