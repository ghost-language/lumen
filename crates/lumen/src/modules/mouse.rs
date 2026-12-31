//! `lumen:mouse`: where the mouse is, and its buttons and wheel.

use super::canvas::inverse;
use crate::bind::{self, Bound};
use crate::engine::Engine;
use crate::game;
use crate::input::{BUTTONS, Button, Held};
use ghost_lang::host::{Answer, Call, Module};
use std::rc::Rc;

/// The buttons as numbers, as some games know them.
const NUMBERED: [(&str, Button); 5] = [
    ("1", Button::Left),
    ("2", Button::Right),
    ("3", Button::Middle),
    ("4", Button::Back),
    ("5", Button::Forward),
];

fn is(
    is: impl Fn(&Held<Button>, Button) -> bool,
) -> impl Fn(&Rc<Engine>, &mut Call) -> Answer<bool> {
    move |engine, call| {
        Ok(is(&engine.input.borrow().buttons, bind::choice(call, 0, &BUTTONS, &NUMBERED)?))
    }
}

fn show(engine: &Engine, is_shown: bool) -> Answer<()> {
    engine.input.borrow_mut().is_cursor_hidden = !is_shown;
    engine.stage.show_cursor(is_shown);
    Ok(())
}

fn hold(engine: &Engine) -> Answer<()> {
    engine.stage.hold_cursor(engine.window.is_grabbed.get(), engine.window.is_relative.get());
    Ok(())
}

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("mouse"))
        .function("showCursor", 0, |engine, _| show(engine, true))
        .function("hideCursor", 0, |engine, _| show(engine, false))
        .function("isVisible", 0, |engine, _| Ok(!engine.input.borrow().is_cursor_hidden))
        .function("isButtonDown", 1, is(|buttons, button| buttons.is_down(button)))
        .function("isButtonUp", 1, is(|buttons, button| !buttons.is_down(button)))
        .function("wasButtonPressed", 1, is(|buttons, button| buttons.was_pressed(button)))
        .function("wasButtonReleased", 1, is(|buttons, button| buttons.was_released(button)))
        .function("getPosition", 0, |engine, _| Ok(bind::list(<[f64; 2]>::from(engine.mouse()))))
        .function("setPosition", 2, |engine, call| {
            let [x, y] = call.numbers()?;
            let (x, y) = engine.canvas.borrow().view.to_window(x, y);
            engine.input.borrow_mut().mouse = [x, y];
            engine.stage.move_cursor(x, y);
            // A Mac lets go of a locked pointer when it is moved.
            if engine.window.is_relative.get() { hold(engine) } else { Ok(()) }
        })
        .function("getWorldPosition", 0, |engine, call| {
            let [x, y] = engine.input.borrow().mouse;
            Ok(bind::list(<[f64; 2]>::from(inverse(engine, call)?.apply(x, y))))
        })
        .function("setRelativeMode", 1, |engine, call| {
            engine.window.is_relative.set(call.boolean(0)?);
            hold(engine)
        })
        .function("setGrabbed", 1, |engine, call| {
            engine.window.is_grabbed.set(call.boolean(0)?);
            hold(engine)
        })
        .property("x", |engine| engine.mouse().0)
        .property("y", |engine| engine.mouse().1)
        .property("wheel", |engine| game::number(engine.input.borrow().wheel[1]))
        .property("wheelX", |engine| game::number(engine.input.borrow().wheel[0]))
        .done()
}
