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

use crate::engine::Engine;
use ghost_lang::Interpreter;
use std::rc::Rc;

/// Adds every module to an interpreter.
pub fn register(engine: &Rc<Engine>, ghost: &mut Interpreter) {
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
    for module in modules {
        ghost.add_module("lumen", module(engine));
    }
}
