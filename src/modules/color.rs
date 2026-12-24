//! `lumen:color`: ways to make a colour, and some that are there already.

use crate::bind::{self, Bound};
use crate::color::{self, Color};
use crate::engine::Engine;
use ghost_lang::host::Module;
use std::rc::Rc;

const NAMED: [(&str, Color); 15] = [
    ("black", Color::BLACK),
    ("white", Color::WHITE),
    ("transparent", Color([0, 0, 0, 0])),
    ("red", Color::rgb(224, 60, 60)),
    ("green", Color::rgb(72, 184, 96)),
    ("blue", Color::rgb(64, 128, 224)),
    ("yellow", Color::rgb(240, 200, 72)),
    ("orange", Color::rgb(232, 136, 56)),
    ("purple", Color::rgb(150, 96, 208)),
    ("cyan", Color::rgb(72, 200, 208)),
    ("magenta", Color::rgb(216, 88, 168)),
    ("brown", Color::rgb(128, 88, 56)),
    ("gray", Color::rgb(128, 128, 128)),
    ("lightGray", Color::rgb(192, 192, 192)),
    ("darkGray", Color::rgb(64, 64, 64)),
];

pub fn module(engine: &Rc<Engine>) -> Module {
    let mut module = Bound::new(engine, Module::new("color"))
        .class(color::class())
        .function("rgb", 3..=4, |_, call| Ok(color::components(call)?.value()))
        .function("rgba", 3..=4, |_, call| Ok(color::components(call)?.value()))
        .function("hex", 1, |_, call| match color::from_hex(call.string(0)?) {
            Some(color) => Ok(color.value()),
            None => {
                let help = "colors are written as `#f0a`, `#f0ac`, `#ff00aa` or `#ff00aacc`";
                bind::wrong(call, 0, format!("can't read `{}` as a color", call.string(0)?), help)
            }
        })
        .function("hsl", 3..=4, |_, call| {
            let ([hue, saturation, lightness], alpha) = (call.numbers()?, call.number_or(3, 1.0)?);
            Ok(color::from_hsl(hue, saturation, lightness, alpha).value())
        });
    for (name, color) in NAMED {
        module = module.property(name, move |_| color.value());
    }
    module.done()
}
