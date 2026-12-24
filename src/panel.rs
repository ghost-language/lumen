//! Panels: what a game shows in the editor, to be changed while it runs.
//!
//! A panel is a function of the game. It is called again and again while somebody looks,
//! and each time it says what is in there, with the values that the game has then.

use ghost_lang::host::{Kept, Value};
use std::cell::{Cell, RefCell};
use std::fmt;

/// The panels of a game.
#[derive(Default)]
pub struct Panels {
    /// Whether there is an editor to show them.
    pub is_open: Cell<bool>,
    /// Each with its name and the function that fills it, in the order they were made.
    pub all: RefCell<Vec<(String, Kept)>>,
}

impl Panels {
    /// Adds a panel, or gives one another function.
    pub fn set(&self, name: &str, fill: Kept) {
        let mut all = self.all.borrow_mut();
        match all.iter_mut().find(|(known, _)| known == name) {
            Some((_, old)) => *old = fill,
            None => all.push((name.to_owned(), fill)),
        }
    }
}

/// What the function of a panel is given, to say what is in there.
#[derive(Default)]
pub struct Filling(pub RefCell<Vec<(Control, Option<Kept>)>>);

/// One thing in a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// What it is called.
    pub label: String,
    /// What it is.
    pub kind: ControlKind,
}

/// What there can be in a panel, with what the game has now.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// A title for what comes after it.
    Group,
    /// Something that can only be read.
    Shown(String),
    /// A number between two others, which changes in steps.
    Slider {
        /// What it is.
        value: f64,
        /// The least it can be.
        least: f64,
        /// The most.
        most: f64,
        /// How much it changes at once.
        step: f64,
    },
    /// Any number.
    Number(f64),
    /// Yes or no.
    Toggle(bool),
    /// Something to type.
    Text(String),
    /// One of some words.
    Choice(String, Vec<String>),
    /// A colour: red, green, blue and alpha.
    Color([u8; 4]),
    /// Something to do.
    Button,
}

/// A value as a program has it written out, if it can be.
pub fn literal(value: &Value) -> Option<String> {
    struct Quoted<'a>(&'a str);
    impl fmt::Display for Quoted<'_> {
        fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
            out.write_str("\"")?;
            for character in self.0.chars() {
                match character {
                    '"' => out.write_str("\\\"")?,
                    '\\' => out.write_str("\\\\")?,
                    '\n' => out.write_str("\\n")?,
                    '\t' => out.write_str("\\t")?,
                    '\r' => out.write_str("\\r")?,
                    _ => write!(out, "{character}")?,
                }
            }
            out.write_str("\"")
        }
    }
    Some(match value {
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Integer(value) => value.to_string(),
        Value::Decimal(value) if value.is_finite() => value.to_string(),
        Value::String(text) => Quoted(text).to_string(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_written_as_a_program_has_it() {
        let written = |value: Value| literal(&value);
        assert_eq!(written(Value::Null).as_deref(), Some("null"));
        assert_eq!(written(true.into()).as_deref(), Some("true"));
        assert_eq!(written((-4).into()).as_deref(), Some("-4"));
        assert_eq!(written(0.25.into()).as_deref(), Some("0.25"));
        assert_eq!(written(f64::NAN.into()), None);
        assert_eq!(written("a \"b\"\n\\".into()).as_deref(), Some(r#""a \"b\"\n\\""#));
        assert_eq!(written(Value::List(Vec::new())), None);
    }
}
