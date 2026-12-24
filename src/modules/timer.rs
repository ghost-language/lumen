//! `lumen:timer`: the time, in seconds.

use crate::bind::{self, Bound};
use crate::engine::Engine;
use ghost_lang::host::Module;
use std::rc::Rc;
use std::time::Duration;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("timer"))
        .function("sleep", 1, |_, call| {
            let seconds = call.number(0)?;
            let Ok(time) = Duration::try_from_secs_f64(seconds) else {
                return bind::wrong(
                    call,
                    0,
                    format!("can't wait for {seconds} seconds"),
                    "it takes 0 or more",
                );
            };
            std::thread::sleep(time);
            Ok(())
        })
        .function("getDelta", 0, |engine, _| Ok(engine.clock.delta.get()))
        .function("getFps", 0, |engine, _| Ok(engine.clock.fps.get()))
        .function("getTime", 0, |engine, _| Ok(engine.clock.elapsed.get()))
        .property("delta", |engine| engine.clock.delta.get())
        .property("fps", |engine| engine.clock.fps.get())
        .property("time", |engine| engine.clock.elapsed.get())
        .property("averageDelta", |engine| engine.clock.average.get())
        .property("frame", |engine| engine.clock.frame.get())
        .done()
}
