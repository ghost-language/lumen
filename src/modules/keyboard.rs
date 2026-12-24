//! `lumen:keyboard`: keys, by their names.

use crate::bind::Bound;
use crate::engine::Engine;
use crate::input::Held;
use crate::keys;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Module, nearest};
use std::rc::Rc;

/// Whether something is so of any of the keys that were given.
fn any(
    is: impl Fn(&Held<&'static str>, &'static str) -> bool,
) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<bool> {
    move |engine, call| {
        let input = engine.input.borrow();
        let mut found = false;
        // A name that is wrong is wrong even after one that is down.
        for index in 0..call.count() {
            let name = call.string(index)?;
            let Some(key) = keys::find(name) else {
                let fault = call.fault_about(
                    index,
                    Kind::Value,
                    format!("can't find a key called `{name}`"),
                );
                return Err(Box::new(match nearest(name, keys::NAMES.iter().copied()) {
                    Some(meant) => fault.with_help(format!("did you mean `{meant}`?")),
                    None => fault.with_help(
                        "a key is named for what is printed on it, as in `A`, `Space` or `Left`",
                    ),
                }));
            };
            found |= is(&input.keys, key);
        }
        Ok(found)
    }
}

fn set_typing(engine: &Engine, enabled: bool) -> Answer<()> {
    engine.input.borrow_mut().is_typing = enabled;
    engine.stage.set_typing(enabled);
    Ok(())
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("keyboard"))
        .function("isDown", 1.., any(|keys, key| keys.is_down(key)))
        .function("isUp", 1.., any(|keys, key| !keys.is_down(key)))
        .function("wasPressed", 1.., any(|keys, key| keys.was_pressed(key)))
        .function("wasReleased", 1.., any(|keys, key| keys.was_released(key)))
        .function("startTextInput", 0, |engine, _| set_typing(engine, true))
        .function("stopTextInput", 0, |engine, _| set_typing(engine, false))
        .function("isTextInputActive", 0, |engine, _| Ok(engine.input.borrow().is_typing))
        .done()
}
