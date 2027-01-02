//! What a game imports, as in `import "lumen:canvas"`.

mod audio;
mod canvas;
pub mod color;
mod editor;
mod filesystem;
mod font;
mod image;
mod joystick;
mod keyboard;
mod lumen;
mod map;
mod mouse;
mod scene;
mod system;
mod timer;
mod window;

use crate::engine::{Engine, Nowhere};
use crate::gamepad::Pads;
use crate::paint::software::Software;
use crate::sound::Sound;
use ghost_lang::host::Module;
use ghost_lang::reference::Page;
use ghost_lang::{Checker, Interpreter};
use std::path::PathBuf;
use std::rc::Rc;

macro_rules! pages {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../../../../docs/", $path)))),*]
    };
}

/// The pages about Lumen, for people to read: the path in `docs` that each has, and its text.
/// What they are made of is in [`ghost_lang::reference`]. The guides come first.
pub const PAGES: &[(&str, &str)] = pages![
    "guides/first-game.md",
    "guides/game-loop.md",
    "guides/scenes.md",
    "guides/cameras.md",
    "guides/pathfinding.md",
    "guides/changing.md",
    "reference/modules/scene.md",
    "reference/modules/canvas.md",
    "reference/modules/color.md",
    "reference/modules/image.md",
    "reference/modules/font.md",
    "reference/modules/audio.md",
    "reference/modules/keyboard.md",
    "reference/modules/mouse.md",
    "reference/modules/joystick.md",
    "reference/modules/map.md",
    "reference/modules/window.md",
    "reference/modules/timer.md",
    "reference/modules/filesystem.md",
    "reference/modules/system.md",
    "reference/modules/editor.md",
    "reference/modules/lumen.md",
    "reference/classes/game.md",
    "reference/classes/scene.md",
    "reference/classes/object.md",
    "reference/classes/script.md",
    "reference/classes/camera.md",
    "reference/classes/image.md",
    "reference/classes/sprite.md",
    "reference/classes/spritesheet.md",
    "reference/classes/animation.md",
    "reference/classes/tilemap.md",
    "reference/classes/path-grid.md",
    "reference/classes/font.md",
    "reference/classes/color.md",
    "reference/classes/source.md",
    "reference/classes/quad.md",
    "reference/classes/target.md",
    "reference/classes/shader.md",
    "reference/classes/particles.md",
    "reference/classes/panel.md",
];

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
        scene::module,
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
    PAGES.iter().for_each(|(path, text)| checker.add_page(&Page::read(path, text)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ghost_lang::fault::Fault;

    #[test]
    fn pages_are_true() {
        let mut checker = Checker::new();
        describe(&mut checker);
        let pages: Vec<Page> = PAGES.iter().map(|(path, text)| Page::read(path, text)).collect();
        let mut wrong = checker.untrue(&pages, "lumen");
        for (path, text) in PAGES {
            for example in Page::examples(text) {
                let mut checker = Checker::new();
                describe(&mut checker);
                checker.add_text("main.gs", &example.text);
                // Another file of the game isn't here. `tests/tutorials.rs` makes the whole game.
                let is_wrong = |it: &&Fault| !it.message.starts_with("no module found at `./");
                let found = checker.finish();
                wrong.extend(
                    found
                        .iter()
                        .filter(is_wrong)
                        .map(|it| format!("{path}:{}: {}", example.line, it.message)),
                );
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_game_is_checked_without_running() {
        let mut checker = Checker::new();
        describe(&mut checker);
        let text = "import \"lumen:canvas\";\nimport \"lumen:image\" as pictures;\n\
                    new pictures.Image(\"a.png\");\ncanvas.setColor(1, 1, 1);\ncanvas.setColour(1);";
        checker.add_text("main.gs", text);
        let faults = checker.finish();
        let [fault] = &faults[..] else { panic!("{faults:?}") };
        assert!(fault.message.contains("setColour"), "{}", fault.message);
    }
}
