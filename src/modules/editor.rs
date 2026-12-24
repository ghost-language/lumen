//! `lumen:editor`: panels in the editor, for changing a game while it runs.
//!
//! All of it does nothing in a game that is played on its own, so it can stay in there.

use crate::bind::{self, Bound};
use crate::color;
use crate::engine::Engine;
use crate::panel::{Control, ControlKind, Filling};
use ghost_lang::host::{Answer, Call, Class, Kept, Module, Value};
use std::rc::Rc;

pub fn module(engine: &Rc<Engine>) -> Module {
    Bound::new(engine, Module::new("editor"))
        .function("panel", 2, |engine, call| {
            let (name, fill) = (call.string(0)?.to_owned(), call.function(1)?);
            engine.panels.set(&name, fill);
            Ok(())
        })
        // So that a panel changes when its function does.
        .with(|module| module.repeated("panel"))
        .property("isOpen", |engine| engine.panels.is_open.get())
        .class(class(engine))
        .done()
}

/// What the function of a panel is given.
fn class(engine: &Rc<Engine>) -> Class<Filling> {
    Bound::new(engine, Class::<Filling>::new("Panel", "a panel"))
        .method("group", 1, |_, panel, call| add(panel, call, ControlKind::Group, None))
        .method("show", 2, |_, panel, call| {
            let text = call.text(1)?;
            add(panel, call, ControlKind::Shown(text), None)
        })
        .method("slider", 5..=6, |_, panel, call| {
            let (value, [least, most]) = (call.number(1)?, [call.number(2)?, call.number(3)?]);
            if most <= least || !(most - least).is_finite() {
                let message = format!("can't make a slider from {least} to {most}");
                return bind::wrong(call, 3, message, "it goes from the least to the most");
            }
            let step = if call.count() == 6 {
                call.number(4)?
            } else {
                // Whole numbers stay whole, unless there would be only a few of them.
                let is_whole = [value, least, most].iter().all(|number| number.fract() == 0.0);
                if is_whole && most - least >= 10.0 { 1.0 } else { fine(most - least) }
            };
            if step <= 0.0 || step.is_nan() {
                let message = format!("can't move in steps of {step}");
                return bind::wrong(call, 4, message, "a step is above zero");
            }
            let kind = ControlKind::Slider { value, least, most, step };
            add_with_change(panel, call, kind)
        })
        .method("number", 3, |_, panel, call| {
            let kind = ControlKind::Number(call.number(1)?);
            add_with_change(panel, call, kind)
        })
        .method("toggle", 3, |_, panel, call| {
            let kind = ControlKind::Toggle(call.boolean(1)?);
            add_with_change(panel, call, kind)
        })
        .method("text", 3, |_, panel, call| {
            let kind = ControlKind::Text(call.string(1)?.to_owned());
            add_with_change(panel, call, kind)
        })
        .method("choice", 4, |_, panel, call| {
            let given = call.value(2)?;
            let words = match given {
                Value::List(items) => items.into_iter().map(|item| match item {
                    Value::String(word) => Some(word),
                    _ => None,
                }),
                _ => return Err(call.refuse(2, "a list of strings")),
            };
            let Some(words) = words.collect::<Option<Vec<_>>>() else {
                return Err(call.refuse(2, "a list of strings"));
            };
            let kind = ControlKind::Choice(call.string(1)?.to_owned(), words);
            add_with_change(panel, call, kind)
        })
        .method("color", 3, |_, panel, call| {
            let kind = ControlKind::Color(call.object::<color::Color>(1)?.0);
            add_with_change(panel, call, kind)
        })
        .method("button", 2, |_, panel, call| add_with_change(panel, call, ControlKind::Button))
        .done()
}

/// A power of ten that makes a hundred steps of a length, or somewhat more.
fn fine(length: f64) -> f64 {
    10.0_f64.powf((length / 100.0).log10().floor())
}

/// Adds something that calls the last argument when it is changed.
fn add_with_change(panel: &Filling, call: &Call, kind: ControlKind) -> Answer<()> {
    let change = call.function(call.count() - 1)?;
    add(panel, call, kind, Some(change))
}

fn add(panel: &Filling, call: &Call, kind: ControlKind, change: Option<Kept>) -> Answer<()> {
    let label = call.string(0)?.to_owned();
    panel.0.borrow_mut().push((Control { label, kind }, change));
    Ok(())
}
