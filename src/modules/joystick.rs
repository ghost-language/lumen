//! `lumen:joystick`: gamepads, which are counted from 1. One that is not there has
//! nothing pressed.

use crate::bind::{self, Bound};
use crate::engine::Engine;
use crate::gamepad::{AXES, BUTTONS};
use crate::input::Held;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Module, nearest};
use std::rc::Rc;
use std::time::Duration;

/// Which gamepad an argument means. There is none before the first.
fn pad(call: &Call) -> Answer<usize> {
    let index = call.number(0)? as i64;
    Ok(usize::try_from(index - 1).unwrap_or(usize::MAX))
}

fn button(call: &Call) -> Answer<usize> {
    let name = call.string(1)?;
    if let Some(button) = BUTTONS.iter().position(|button| *button == name) {
        return Ok(button);
    }
    let fault = call.fault_about(1, Kind::Value, format!("can't find a button called `{name}`"));
    let names = BUTTONS.map(|button| format!("`{button}`")).join(", ");
    Err(Box::new(match nearest(name, BUTTONS) {
        Some(meant) => fault.with_help(format!("did you mean `{meant}`?")),
        None => fault.with_help(format!("there are {names}")),
    }))
}

fn is(is: impl Fn(&Held<usize>, usize) -> bool) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<bool> {
    move |engine, call| {
        let (pad, button) = (pad(call)?, button(call)?);
        Ok(engine.pads.borrow().buttons(pad).is_some_and(|buttons| is(buttons, button)))
    }
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("joystick"))
        .function("isDown", 2, is(Held::is_down))
        .function("isUp", 2, is(|buttons, button| !buttons.is_down(button)))
        .function("wasPressed", 2, is(Held::was_pressed))
        .function("wasReleased", 2, is(Held::was_released))
        .function("getAxis", 2..=3, |engine, call| {
            let (pad, axis) = (pad(call)?, call.one_of(1, &AXES)?);
            let ignored = call.number_or(2, 0.15)?;
            let pushed = engine.pads.borrow().axis(pad, axis);
            Ok(if pushed.abs() < ignored { 0.0 } else { pushed })
        })
        .function("getName", 1, |engine, call| {
            Ok(engine.pads.borrow().name(pad(call)?).map(str::to_owned))
        })
        .function("isConnected", 1, |engine, call| {
            Ok(engine.pads.borrow().name(pad(call)?).is_some())
        })
        .function("vibrate", 2..=4, |engine, call| {
            let (pad, strong) = (pad(call)?, call.number(1)?);
            let weak = call.number_or(2, strong)?;
            let seconds = call.number_or(3, 0.2)?;
            let Ok(time) = Duration::try_from_secs_f64(seconds) else {
                return bind::wrong(
                    call,
                    3,
                    format!("can't shake for {seconds} seconds"),
                    "it takes 0 or more",
                );
            };
            engine.pads.borrow_mut().vibrate(pad, strong, weak, time);
            Ok(())
        })
        .property("count", |engine| engine.pads.borrow().count() as i64)
        .done()
}
