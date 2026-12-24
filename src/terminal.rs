//! What Lumen itself says in a terminal, in the same words and colours as `ghost`.
//! Anywhere but in a terminal it is the same text without the colours.

use ghost_lang::color::{Profile, Role};
use std::fmt::Display;
use std::io::{stderr, stdout};

/// Says why something can't be done at all.
pub fn complain(why: impl Display) {
    eprintln!("{} {why}", Profile::detect(&stderr()).paint(Role::Error, "error:"));
}

/// Says something that is not worth stopping for.
pub fn warn(what: impl Display) {
    eprintln!("{} {what}", Profile::detect(&stderr()).paint(Role::Warning, "warning:"));
}

/// Adds something to what was said before.
pub fn note(what: &str) {
    eprintln!("{}", Profile::detect(&stderr()).paint(Role::Dim, what));
}

/// Says that something was made, and out of what.
pub fn made(done: &str, from: impl Display, to: impl Display) {
    let profile = Profile::detect(&stdout());
    let (done, arrow) = (profile.paint(Role::Success, done), profile.paint(Role::Dim, "->"));
    println!("{done} {from} {arrow} {to}");
}
