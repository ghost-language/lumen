//! Plays a game by steps that another program sends, such as pressing a key for a second and then
//! taking a picture. There is no window and no sound, and time passes only while a step is done, so
//! the same steps always play the same game.
//!
//! The other program sets [`STEPS`] to a word that it made up. It writes a line of JSON with a list
//! of steps, and what the game answers are lines that begin with the word, between those that the
//! game prints itself.

use crate::engine::{Engine, Nowhere, SIZE};
use crate::game::{Event, Game};
use crate::gamepad::Pads;
use crate::input::Button;
use crate::json::{self, Value};
use crate::keys;
use crate::paint::Painter;
use crate::paint::gpu::Gpu;
use crate::paint::software::Software;
use crate::picture;
use crate::sound::Sound;
use ghost_lang::host::nearest;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// The variable with the word that answers begin with.
pub const STEPS: &str = "LUMEN_STEPS";

/// How many frames there are in a second of a game that is played like this.
const FPS: f64 = 60.0;
/// For how many frames a key is down that is only pressed.
const TAP: usize = 3;
/// The longest that a step can take, in seconds.
pub const LONGEST: f64 = 60.0;

/// One thing that is done to a game.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Lets time pass.
    Wait(f64),
    /// Holds keys down together for a time, or for a moment.
    Press(Vec<&'static str>, Option<f64>),
    /// Puts a key down, and leaves it there.
    Down(&'static str),
    /// Lets one go again.
    Up(&'static str),
    /// Types a text.
    Type(String),
    /// Moves the mouse to a pixel of the window.
    Move([f64; 2]),
    /// Presses a button of the mouse there, for a time or for a moment.
    Click([f64; 2], Button, Option<f64>),
    /// Holds the left button down from one place to another.
    Drag([f64; 2], [f64; 2]),
    /// Turns the wheel: up, or down if it is less than nothing.
    Scroll(f64),
    /// Takes a picture of the window.
    Picture,
}

/// What each step is called.
pub const NAMES: [&str; 10] =
    ["wait", "press", "down", "up", "type", "move", "click", "drag", "scroll", "picture"];

impl Step {
    /// Reads a step, or says what is wrong with it.
    pub fn read(from: &Value) -> Result<Step, String> {
        let number =
            |name: &str| from.get(name).and_then(Value::as_f64).filter(|it| it.is_finite());
        let needed = |name: &str, step: &str| {
            number(name).ok_or_else(|| format!("`{step}` needs a number called `{name}`"))
        };
        let time = match number("seconds") {
            Some(time) if !(0.0..=LONGEST).contains(&time) => {
                return Err(format!("`seconds` has to be from 0 to {LONGEST}"));
            }
            time => time,
        };
        let key = |name: &str| {
            keys::find(name.trim()).ok_or_else(|| {
                let help = nearest(name, keys::NAMES.iter().copied());
                let help = help.map_or(String::new(), |it| format!("; did you mean `{it}`?"));
                format!("there is no key `{name}`{help}")
            })
        };
        let given = |step: &str| {
            let name = json::text(from, "key");
            name.ok_or_else(|| format!("`{step}` needs a `key`, such as `Space` or `Left`"))
        };
        let action = json::text(from, "action").unwrap_or_default();
        Ok(match action {
            "wait" => Step::Wait(needed("seconds", action)?),
            "press" => {
                let name = given(action)?;
                // The name of a key can have a `+` in it, on the keypad.
                let all: Result<Vec<_>, _> = match keys::find(name) {
                    Some(one) => Ok(vec![one]),
                    None => name.split('+').map(key).collect(),
                };
                Step::Press(all?, time)
            }
            "down" => Step::Down(key(given(action)?)?),
            "up" => Step::Up(key(given(action)?)?),
            "type" => {
                let text = json::text(from, "text");
                Step::Type(text.ok_or("`type` needs a `text`")?.to_owned())
            }
            "move" => Step::Move([needed("x", action)?, needed("y", action)?]),
            "click" => {
                let button = match json::text(from, "button") {
                    None | Some("left") => Button::Left,
                    Some("right") => Button::Right,
                    Some("middle") => Button::Middle,
                    Some(other) => {
                        return Err(format!(
                            "there is no button `{other}`; use `left`, `right` or `middle`"
                        ));
                    }
                };
                Step::Click([needed("x", action)?, needed("y", action)?], button, time)
            }
            "drag" => Step::Drag(
                [needed("x", action)?, needed("y", action)?],
                [needed("toX", action)?, needed("toY", action)?],
            ),
            "scroll" => Step::Scroll(needed("y", action)?),
            "picture" => Step::Picture,
            "" => return Err("a step needs an `action`".to_owned()),
            other => {
                return Err(format!("there is no action `{other}`; use {}", NAMES.join(", ")));
            }
        })
    }

    /// How many seconds of the game it takes.
    pub fn time(&self) -> f64 {
        match self {
            Step::Wait(time) | Step::Press(_, Some(time)) | Step::Click(_, _, Some(time)) => *time,
            Step::Press(..) | Step::Click(..) | Step::Drag(..) => (TAP + 1) as f64 / FPS,
            Step::Type(text) => text.chars().count() as f64 / FPS,
            _ => 0.0,
        }
    }
}

/// A game that is played by steps.
struct Played {
    game: Game,
    word: String,
    /// Where the mouse was last.
    mouse: [f64; 2],
}

/// Plays the game that starts with a file, until nobody sends steps any longer.
pub fn run(main: &Path, folder: PathBuf, word: String, is_bare: bool) -> Result<i32, String> {
    let [width, height] = SIZE.map(|side| side as u32);
    let software = || Box::new(Software::new(width, height));
    let painter: Box<dyn Painter> = match (!is_bare).then(|| Gpu::new(None, width, height)) {
        Some(Ok(gpu)) => Box::new(gpu),
        // It is worth no remark, as only a shader is missed, and that says so itself.
        _ => software(),
    };
    let engine =
        Engine::new(folder, painter, Box::new(Nowhere), Pads::none(), Sound::new(true), SIZE);
    let mut played = Played { game: Game::new(engine, false), word, mouse: [0.0, 0.0] };
    played.game.start(main);
    // What `load` draws is seen from the first frame on.
    played.pass(1);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if played.game.is_over() {
            break;
        }
        let steps = json::read(line.as_bytes())?;
        for step in steps.as_array().unwrap_or_default() {
            played.follow(&Step::read(step)?)?;
        }
        if played.game.is_over() {
            break;
        }
        played.answer(&format!("{{\"time\": {}}}", played.game.engine.clock.elapsed.get()));
    }
    Ok(played.game.status())
}

impl Played {
    fn answer(&self, what: &str) {
        // Its errors go another way, and are read up to here as well.
        eprintln!("{}", self.word);
        // Whoever would read it is gone if this fails, and then there are no more steps.
        _ = writeln!(std::io::stdout().lock(), "{} {what}", self.word);
        _ = std::io::stdout().flush();
    }

    /// Has some frames pass.
    fn pass(&mut self, frames: usize) {
        for _ in 0..frames {
            if self.game.is_over() {
                return;
            }
            let size = self.game.engine.canvas.borrow().view.window.map(|side| side as u32);
            self.game.frame_after(1.0 / FPS, size);
        }
    }

    fn pass_for(&mut self, time: Option<f64>) {
        self.pass(time.map_or(TAP, |time| ((time * FPS).round() as usize).max(1)));
    }

    fn key(&mut self, name: &'static str, is_down: bool) {
        self.game.handle(Event::Key { name, is_down, is_repeat: false });
    }

    fn button(&mut self, button: Button, is_down: bool) {
        self.game.handle(Event::Button { button, is_down, clicks: 1 });
    }

    fn point(&mut self, to: [f64; 2]) {
        let by = [to[0] - self.mouse[0], to[1] - self.mouse[1]];
        self.mouse = to;
        self.game.handle(Event::Moved { to: Some(to), by });
    }

    fn follow(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::Wait(time) => self.pass_for(Some(*time)),
            Step::Press(names, time) => {
                names.iter().for_each(|name| self.key(name, true));
                self.pass_for(*time);
                names.iter().for_each(|name| self.key(name, false));
                self.pass(1);
            }
            Step::Down(name) => self.key(name, true),
            Step::Up(name) => self.key(name, false),
            Step::Type(text) => {
                for letter in text.chars() {
                    let key = keys::find(letter.encode_utf8(&mut [0; 4]));
                    let key = if letter == ' ' { Some("Space") } else { key };
                    key.inspect(|key| self.key(key, true));
                    self.game.handle(Event::Typed(letter.to_string()));
                    key.inspect(|key| self.key(key, false));
                    self.pass(1);
                }
            }
            Step::Move(to) => self.point(*to),
            Step::Click(at, button, time) => {
                self.point(*at);
                self.button(*button, true);
                self.pass_for(*time);
                self.button(*button, false);
                self.pass(1);
            }
            Step::Drag(from, to) => {
                self.point(*from);
                self.button(Button::Left, true);
                self.pass(1);
                for part in 1..=TAP {
                    let part = part as f64 / TAP as f64;
                    self.point([0, 1].map(|side| from[side] + (to[side] - from[side]) * part));
                    self.pass(1);
                }
                self.button(Button::Left, false);
                self.pass(1);
            }
            Step::Scroll(up) => {
                self.game.handle(Event::Wheel([0.0, *up]));
                self.pass(1);
            }
            Step::Picture => {
                if self.game.is_over() {
                    return Ok(());
                }
                let engine = self.game.engine.clone();
                let mut canvas = engine.canvas.borrow_mut();
                let [width, height] = canvas.view.window.map(|side| side as u32);
                let png = picture::encode(width, height, &canvas.pixels()?)?;
                drop(canvas);
                // Two figures for each byte: it is read by a program beside this one.
                let bytes: String = png.iter().map(|it| format!("{it:02x}")).collect();
                self.answer(&format!("{{\"picture\": \"{bytes}\"}}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(step: &str) -> Result<Step, String> {
        Step::read(&json::read(step.as_bytes()).unwrap())
    }

    #[test]
    fn steps_are_read() {
        let press = read(r#"{"action": "press", "key": "right+space", "seconds": 0.5}"#);
        assert_eq!(press, Ok(Step::Press(vec!["Right", "Space"], Some(0.5))));
        assert_eq!(read(r#"{"action": "wait", "seconds": 2}"#).map(|it| it.time()), Ok(2.0));
        let click = read(r#"{"action": "click", "x": 3, "y": 4, "button": "right"}"#);
        assert_eq!(click, Ok(Step::Click([3.0, 4.0], Button::Right, None)));
    }

    #[test]
    fn a_wrong_step_says_what_is_wrong() {
        let why = |step| read(step).unwrap_err();
        assert_eq!(
            why(r#"{"action": "press", "key": "Spce"}"#),
            "there is no key `Spce`; did you mean `Space`?"
        );
        assert_eq!(why(r#"{"action": "wait"}"#), "`wait` needs a number called `seconds`");
        assert_eq!(why(r#"{"action": "wait", "seconds": 99}"#), "`seconds` has to be from 0 to 60");
        assert_eq!(why("{}"), "a step needs an `action`");
        assert!(why(r#"{"action": "jump"}"#).starts_with("there is no action `jump`; use wait, "));
    }
}
