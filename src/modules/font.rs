//! `lumen:font`: what a game writes with.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::text::{self, Font};
use ghost_lang::host::{Module, Value};
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("font"))
        .class(text::class(engine))
        .function("system", 0..=1, |engine, call| {
            if call.count() == 0 {
                return Ok(Value::object(engine.first_font.clone()));
            }
            let size = text::size(call, 0)?;
            Ok(Value::object(Rc::new(Font::silver(size, engine.canvas.borrow().bin()))))
        })
        .done()
}
