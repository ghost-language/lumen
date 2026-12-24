//! `lumen:map`: maps made in the editor.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::tilemap;
use ghost_lang::host::Module;
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("map")).class(tilemap::tilemap_class(engine)).done()
}
