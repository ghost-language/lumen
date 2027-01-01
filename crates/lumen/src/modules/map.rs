//! `lumen:map`: maps made in the editor, and ways through a game.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::{path, tilemap};
use ghost_lang::host::Module;
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    let module = Bound::new(engine, Module::new("map"));
    module.class(tilemap::tilemap_class(engine)).class(path::grid_class(engine)).done()
}
