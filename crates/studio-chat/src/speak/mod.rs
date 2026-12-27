//! Sends a conversation to a model, and reads the answer while it is written.

mod completions;
mod messages;
mod responses;

use crate::net::{self, Kind, Net, Trouble};
use crate::provider::{Keeper, Model, Provider, Secret, Speaks, opened};
use crate::talk::{Call, Message, Picture};
use lumen_tools::base64;
use rune_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often something that may work in a moment is tried again, and after how many seconds.
const AGAIN: [u64; 3] = [1, 4, 10];
/// The longest that a server can make one wait before that.
const LONGEST_WAIT: u64 = 30;

/// What stands for a part of an answer that isn't there.
static NOTHING: Value = Value::Null;

/// A tool as a model is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// What it is known by.
    pub name: String,
    /// What it does.
    pub about: String,
    /// What it takes, as a JSON Schema.
    pub takes: Value,
}

/// Everything that is needed to ask a model.
pub struct Asking<'a> {
    /// What makes connections.
    pub net: &'a Net,
    /// Who has the model.
    pub provider: &'a Provider,
    /// What opens it.
    pub keeper: &'a Keeper,
    /// The model.
    pub model: &'a Model,
    /// How much it is to think, if not as much as it likes.
    pub effort: Option<&'a str>,
    /// What it always has to know.
    pub system: &'a str,
    /// What it can use.
    pub tools: &'a [Told],
    /// What was said.
    pub messages: &'a [Message],
    /// Says that nobody waits for the answer any more.
    pub stop: &'a AtomicBool,
}

/// Something that a model has just written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A part of its answer.
    Text(String),
    /// A part of what it tells of its thoughts.
    Thought(String),
    /// It begins to call the tool with this name.
    Call(String),
    /// It has to be asked again, because of this.
    Again(Trouble),
}

/// How many tokens an answer took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// Those of the conversation, all of them.
    pub read: u64,
    /// Those of them that cost less because they were read before.
    pub known: u64,
    /// Those of the answer.
    pub written: u64,
}

/// A whole answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// What it says and wants.
    pub message: Message,
    /// What it took.
    pub used: Used,
    /// Whether it had to stop because it got too long.
    pub is_cut: bool,
    /// Whether it wants to go on.
    pub goes_on: bool,
}

/// What a request can do without. If a server doesn't know such a part, it is asked again without
/// it, and is spared it from then on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Without(Vec<&'static str>);

impl Without {
    fn has(&self, name: &str) -> bool {
        self.0.contains(&name)
    }

    /// Finds what a server complains of, and whether it can be left out.
    fn add(&mut self, why: &Trouble, parts: &[(&'static str, &[&str])]) -> bool {
        if why.kind != Kind::Request {
            return false;
        }
        let text = why.text.to_ascii_lowercase();
        let of = |words: &[&str]| words.iter().any(|it| text.contains(it));
        let found = parts.iter().find(|it| !self.has(it.0) && of(it.1));
        self.0.extend(found.map(|it| it.0));
        found.is_some()
    }
}

/// Asks a model, and gives away each piece of its answer as it comes.
pub fn ask(
    asking: &Asking<'_>,
    without: &mut Without,
    each: &mut dyn FnMut(Piece),
) -> Result<Answer, Trouble> {
    let mut tries = AGAIN.into_iter();
    loop {
        let mut began = false;
        let mut each_one = |piece: Piece| {
            began = true;
            each(piece);
        };
        let secret = asking.keeper.fresh(asking.net)?;
        let answer = match asking.provider.speaks {
            Speaks::Messages => messages::ask(asking, &secret, without, &mut each_one),
            Speaks::Responses => responses::ask(asking, &secret, without, &mut each_one),
            Speaks::Completions => completions::ask(asking, &secret, without, &mut each_one),
        };
        let (why, wait) = match answer {
            Ok(answer) => return Ok(answer),
            Err(it) => it,
        };
        if asking.stop.load(Ordering::Relaxed) {
            return Err(Trouble::new(Kind::Stopped, "stopped"));
        }
        // What was already shown can't be taken back.
        if began {
            return Err(why);
        }
        let parts = match asking.provider.speaks {
            Speaks::Messages => messages::PARTS,
            Speaks::Responses => responses::PARTS,
            Speaks::Completions => completions::PARTS,
        };
        if without.add(&why, parts) {
            continue;
        }
        let Some(pause) = tries.next().filter(|_| why.kind == Kind::Busy) else { return Err(why) };
        let pause = wait.map_or(pause, |it| it.clamp(1, LONGEST_WAIT));
        each(Piece::Again(why));
        rest(Duration::from_secs(pause), asking.stop)?;
    }
}

/// Why there is no answer, and after how many seconds the server wants to be asked again.
type Failed = (Trouble, Option<u64>);

impl From<Trouble> for Failed {
    fn from(why: Trouble) -> Failed {
        (why, None)
    }
}

/// Waits, but not for longer than somebody wants to.
fn rest(time: Duration, stop: &AtomicBool) -> Result<(), Trouble> {
    let until = Instant::now() + time;
    while Instant::now() < until {
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::new(Kind::Stopped, "stopped"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Sends a request, and reads what comes back.
fn stream(
    asking: &Asking<'_>,
    secret: &Secret,
    path: &str,
    body: &Value,
    headers: &[(&str, &str)],
    each: impl FnMut(&str, &Value) -> Result<(), Trouble>,
) -> Result<(), Failed> {
    let request = net::post(&asking.provider.at(path), body).header("Accept", "text/event-stream");
    let request = headers.iter().fold(request, |it, (name, value)| it.header(*name, *value));
    let answer = asking.net.send(&opened(request, asking.provider, secret))?;
    let status = answer.status();
    if !(200..300).contains(&status) {
        let wait = answer.header("retry-after").and_then(|it| it.trim().parse().ok());
        let body = answer.read_to_end_limited(1 << 20).unwrap_or_default();
        return Err((Trouble::of(status, &String::from_utf8_lossy(&body)), wait));
    }
    Ok(net::events(answer, asking.stop, each)?)
}

/// An answer that stopped before its end.
fn broken_off() -> Trouble {
    Trouble::new(Kind::Offline, "the connection broke off before the end of the answer")
}

/// Reads what a tool is given. Nothing at all is an object without anything.
fn given(written: &str) -> Result<Value, String> {
    if written.trim().is_empty() {
        return Ok(Value::Object(Vec::new()));
    }
    let read = rune_json::parse_owned(written).ok().filter(|it| it.as_object().is_some());
    read.ok_or_else(|| written.to_owned())
}

/// What a call was given, as text.
fn written(call: &Call) -> String {
    match &call.given {
        Ok(given) => rune_json::to_string(given).unwrap_or_default(),
        // It wasn't JSON, which not every server takes back.
        Err(written) => {
            let broken = lumen_tools::values::object([("INVALID_JSON", written.as_str().into())]);
            rune_json::to_string(&broken).unwrap_or_default()
        }
    }
}

/// A picture as an address.
fn address(picture: &Picture) -> String {
    format!("data:{};base64,{}", picture.mime, base64::encode(&picture.data))
}

/// Adds a text at the end of one in an object.
fn append(to: &mut Value, name: &str, more: &str) {
    match to.get_mut(name) {
        Some(Value::String(text)) => text.push_str(more),
        Some(other) => *other = more.into(),
        None => {
            if let Some(fields) = to.as_object_mut() {
                fields.push((name.to_owned(), more.into()));
            }
        }
    }
}

/// Puts a field in an object, in place of the one that is there.
fn set(to: &mut Value, name: &str, value: impl Into<Value>) {
    let Some(fields) = to.as_object_mut() else { return };
    match fields.iter_mut().find(|it| it.0 == name) {
        Some(field) => field.1 = value.into(),
        None => fields.push((name.to_owned(), value.into())),
    }
}

/// A number in an object that may be in another one.
fn number(of: &Value, path: &[&str]) -> u64 {
    let found = path.iter().try_fold(of, |it, name| it.get(name));
    found.and_then(Value::as_u64).unwrap_or(0)
}
