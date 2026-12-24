//! `lumen:image`: images, and what is made of them.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::{image, sprite};
use ghost_lang::host::Module;
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("image"))
        .class(image::image_class(engine))
        .class(image::spritesheet_class(engine))
        .class(image::animation_class(engine))
        .class(sprite::sprite_class(engine))
        .done()
}
