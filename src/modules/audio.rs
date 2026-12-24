//! `lumen:audio`: sounds, one by one and all together.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::sound::{self, Source};
use ghost_lang::host::Module;
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("audio"))
        .class(sound::class(engine))
        .function("play", 1, |engine, call| {
            call.object::<Source>(0)?.play(&engine.sound, 0.0);
            Ok(())
        })
        .function("stop", 0..=1, |engine, call| {
            if call.count() == 0 {
                engine.sound.stop();
            } else {
                call.object::<Source>(0)?.stop(&engine.sound);
            }
            Ok(())
        })
        .function("pause", 0, |engine, _| {
            engine.sound.pause(true);
            Ok(())
        })
        .function("resume", 0, |engine, _| {
            engine.sound.pause(false);
            Ok(())
        })
        .function("setVolume", 1, |engine, call| {
            engine.sound.set_volume(call.number(0)?);
            Ok(())
        })
        .function("getVolume", 0, |engine, _| Ok(engine.sound.volume()))
        .done()
}
