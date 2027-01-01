//! Gives what a game calls the engine it belongs to, and reads what it was given.

use crate::canvas::Place;
use crate::engine::Engine;
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Module, Takes, Value};
use std::any::Any;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// A module or a class whose functions are all given the engine.
pub struct Bound<T> {
    engine: Rc<Engine>,
    what: T,
}

impl<T> Bound<T> {
    /// Starts binding something to an engine.
    pub fn new(engine: &Rc<Engine>, what: T) -> Bound<T> {
        Bound { engine: engine.clone(), what }
    }

    /// Changes what has nothing to do with the engine.
    pub fn with(self, change: impl FnOnce(T) -> T) -> Bound<T> {
        Bound { engine: self.engine, what: change(self.what) }
    }

    /// The module or the class.
    pub fn done(self) -> T {
        self.what
    }
}

impl Bound<Module> {
    /// Adds a function.
    pub fn function<R: Into<Value>>(
        self,
        name: &'static str,
        takes: impl Into<Takes>,
        run: impl Fn(&Rc<Engine>, &mut Call) -> Answer<R> + 'static,
    ) -> Self {
        let engine = self.engine.clone();
        self.with(|module| module.function(name, takes, move |call| Ok(run(&engine, call)?.into())))
    }

    /// Adds a property.
    pub fn property<R: Into<Value>>(
        self,
        name: &'static str,
        read: impl Fn(&Rc<Engine>) -> R + 'static,
    ) -> Self {
        let engine = self.engine.clone();
        self.with(|module| module.property(name, move |_| Ok(read(&engine).into())))
    }

    /// Adds a class.
    pub fn class<T: Any>(self, class: Class<T>) -> Self {
        self.with(|module| module.class(class))
    }
}

impl<T: Any> Bound<Class<T>> {
    /// Says what `new` does.
    pub fn made_by<M: Into<Rc<T>>>(
        self,
        takes: impl Into<Takes>,
        make: impl Fn(&Rc<Engine>, &mut Call) -> Answer<M> + 'static,
    ) -> Self {
        let engine = self.engine.clone();
        self.with(|class| class.made_by(takes, move |call| make(&engine, call)))
    }

    /// Adds a method.
    pub fn method<R: Into<Value>>(
        self,
        name: &'static str,
        takes: impl Into<Takes>,
        run: impl Fn(&Rc<Engine>, &Rc<T>, &mut Call) -> Answer<R> + 'static,
    ) -> Self {
        let engine = self.engine.clone();
        self.with(|class| {
            class.method(name, takes, move |object, call| Ok(run(&engine, object, call)?.into()))
        })
    }

    /// Adds a method that takes nothing and only answers something.
    pub fn getter<R: Into<Value>>(
        self,
        name: &'static str,
        read: impl Fn(&Rc<T>) -> R + 'static,
    ) -> Self {
        self.with(|class| class.method(name, 0, move |object, _| Ok(read(object).into())))
    }
}

/// A list of whatever becomes a value.
pub fn list<T: Into<Value>>(items: impl IntoIterator<Item = T>) -> Value {
    Value::List(items.into_iter().map(Into::into).collect())
}

/// A number for a game, which is a whole one if nothing is after its point.
pub fn tidy(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        Value::Integer(number as i64)
    } else {
        Value::Decimal(number)
    }
}

/// How many arguments say where something is drawn: `x`, `y`, and then a rotation,
/// a scale across and down, and an origin.
pub const PLACE: RangeInclusive<u8> = 2..=7;

/// Reads where something is drawn, from an argument on.
pub fn place(call: &Call, first: usize) -> Answer<Place> {
    let more = |index: usize, otherwise: f64| call.number_or(first + index, otherwise);
    let across = more(3, 1.0)?;
    Ok(Place {
        x: call.number(first)?,
        y: call.number(first + 1)?,
        turn: more(2, 0.0)?,
        scale: [across, more(4, across)?],
        origin: [more(5, 0.0)?, more(6, 0.0)?],
    })
}

/// A number of pixels: what is after its point is left out.
pub fn pixels(call: &Call, index: usize) -> Answer<i32> {
    Ok(call.number(index)? as i32)
}

/// One of some names. A game may also write the ones after them, which messages do
/// not mention.
pub fn choice<T: Copy>(
    call: &Call,
    index: usize,
    names: &[(&str, T)],
    others: &[(&str, T)],
) -> Answer<T> {
    let given = call.string(index)?;
    if let Some((_, choice)) = others.iter().find(|(name, _)| *name == given) {
        return Ok(*choice);
    }
    let only: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
    Ok(names[call.one_of(index, &only)?].1)
}

/// Something that is not a value the call can use.
pub fn wrong<T>(
    call: &Call,
    index: usize,
    message: impl std::fmt::Display,
    help: impl Into<String>,
) -> Answer<T> {
    Err(Box::new(call.fault_about(index, Kind::Value, message).with_help(help)))
}

/// Something that the machine refused.
pub fn failed<T>(call: &Call, why: impl std::fmt::Display) -> Answer<T> {
    Err(Box::new(call.fault(Kind::System, format!("failed: {why}"))))
}
