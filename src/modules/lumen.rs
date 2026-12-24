//! `lumen:lumen`: the engine itself.

use crate::bind::{self, Bound};
use crate::engine::{Engine, VERSION};
use ghost_lang::host::Module;
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("lumen"))
        .function("quit", 0, |engine, _| {
            engine.is_running.set(false);
            Ok(())
        })
        .function("setTargetFps", 1, |engine, call| {
            let fps = call.number(0)? as i64;
            if fps < 0 {
                let message = format!("can't draw {fps} frames a second");
                return bind::wrong(call, 0, message, "use 0 for as many frames as possible");
            }
            engine.clock.target_fps.set(fps);
            Ok(())
        })
        .function("getTargetFps", 0, |engine, _| Ok(engine.clock.target_fps.get()))
        .property("version", |_| VERSION)
        .done()
}
