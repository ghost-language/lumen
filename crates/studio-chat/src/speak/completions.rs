//! The Chat Completions API, which OpenAI began with and nearly everybody understands.

use super::{
    Answer, Asking, Failed, NOTHING, Piece, Used, Without, address, append, broken_off, given,
    number, set, written,
};
use crate::net::{Kind, Trouble};
use crate::provider::Secret;
use crate::talk::{Call, Message, Picture, Raw};
use lumen_tools::values::{list, object, text};
use rune_json::Value;

/// What not every server takes, and the words of a complaint about it.
pub(super) const PARTS: &[(&str, &[&str])] = &[
    ("stream_options", &["stream_options", "include_usage"]),
    ("effort", &["reasoning_effort", "reasoning effort", "thinking"]),
    ("image", &["image", "vision", "multimodal", "content must be a string"]),
    ("tools", &["support tools", "support tool", "tool use", "function calling"]),
];

pub(super) fn ask(
    asking: &Asking<'_>,
    secret: &Secret,
    without: &Without,
    each: &mut dyn FnMut(Piece),
) -> Result<Answer, Failed> {
    let body = body(asking, without);
    let mut answer = Written::default();
    super::stream(asking, secret, "chat/completions", &body, &[], |_, event| {
        answer.read(event, each)
    })?;
    Ok(answer.finish(by(asking))?)
}

/// Whose thoughts are given back.
fn by(asking: &Asking<'_>) -> String {
    format!("{} {}", asking.provider.id, asking.model.id)
}

fn body(asking: &Asking<'_>, without: &Without) -> Value {
    let sees = asking.model.sees && !without.has("image");
    let mut messages = vec![said("system", asking.system.into())];
    for message in asking.messages {
        add(&mut messages, message, &by(asking), sees);
    }
    let mut body = object([
        ("model", asking.model.id.as_str().into()),
        ("messages", messages.into()),
        ("stream", true.into()),
    ]);
    if !without.has("stream_options") {
        set(&mut body, "stream_options", object([("include_usage", true.into())]));
    }
    if !without.has("tools") {
        let tools = asking.tools.iter().map(|it| {
            let function = object([
                ("name", it.name.as_str().into()),
                ("description", it.about.as_str().into()),
                ("parameters", it.takes.clone()),
            ]);
            object([("type", "function".into()), ("function", function)])
        });
        set(&mut body, "tools", tools.collect::<Vec<Value>>());
    }
    if let Some(effort) = asking.effort.filter(|_| !without.has("effort")) {
        set(&mut body, "reasoning_effort", effort);
    }
    body
}

fn said(role: &str, content: Value) -> Value {
    object([("role", role.into()), ("content", content)])
}

/// Words, and pictures if there are some. Not every server takes a list where words are enough.
fn content(words: &str, pictures: &[Picture]) -> Value {
    if pictures.is_empty() {
        return words.into();
    }
    let mut parts = vec![object([("type", "text".into()), ("text", words.into())])];
    parts.extend(pictures.iter().map(|it| {
        let url = object([("url", address(it).into())]);
        object([("type", "image_url".into()), ("image_url", url)])
    }));
    parts.into()
}

fn add(messages: &mut Vec<Value>, message: &Message, by: &str, sees: bool) {
    match message {
        Message::User { text, context, pictures } => {
            let texts = [context, text].into_iter().filter(|it| !it.trim().is_empty());
            let texts: Vec<&str> = texts.map(String::as_str).collect();
            let pictures = if sees { &pictures[..] } else { &[] };
            messages.push(said("user", content(&texts.join("\n\n"), pictures)));
        }
        Message::Model { raw: Some(raw), .. } if raw.by == by => messages.push(raw.value.clone()),
        Message::Model { text, calls, .. } => {
            if text.trim().is_empty() && calls.is_empty() {
                return;
            }
            let mut message = said("assistant", text.as_str().into());
            if !calls.is_empty() {
                let calls: Vec<Value> = calls.iter().map(call).collect();
                set(&mut message, "tool_calls", calls);
            }
            messages.push(message);
        }
        Message::Done(all) => {
            for it in all {
                let said =
                    if it.is_error { format!("Error: {}", it.text) } else { it.text.clone() };
                messages.push(object([
                    ("role", "tool".into()),
                    ("tool_call_id", it.id.as_str().into()),
                    ("content", said.into()),
                ]));
            }
            // A tool can only answer with words, so its pictures come after all answers.
            let shown: Vec<&str> = all
                .iter()
                .filter(|it| sees && !it.pictures.is_empty())
                .map(|it| it.name.as_str())
                .collect();
            if !shown.is_empty() {
                let pictures: Vec<Picture> =
                    all.iter().flat_map(|it| it.pictures.iter().cloned()).collect();
                let words = format!("This is what `{}` showed.", shown.join("`, `"));
                messages.push(said("user", content(&words, &pictures)));
            }
        }
    }
}

fn call(it: &Call) -> Value {
    let function = object([("name", it.name.as_str().into()), ("arguments", written(it).into())]);
    object([("id", it.id.as_str().into()), ("type", "function".into()), ("function", function)])
}

/// An answer while it is read.
#[derive(Default)]
struct Written {
    said: String,
    thoughts: String,
    /// What a server calls the thoughts, if it wants them back.
    thought_name: Option<&'static str>,
    /// Those of OpenRouter, which only it can read.
    details: Vec<Value>,
    /// The calls as they are written, each with everything a server adds to them, and the number
    /// that the server counts it with.
    calls: Vec<(u64, Value)>,
    used: Used,
    reason: Option<String>,
}

impl Written {
    fn read(&mut self, event: &Value, each: &mut dyn FnMut(Piece)) -> Result<(), Trouble> {
        if let Some(error) = event.get("error").filter(|it| !matches!(it, Value::Null)) {
            let status = error.get("code").and_then(Value::as_u64).unwrap_or(500);
            let body = rune_json::to_string(event).unwrap_or_default();
            return Err(Trouble::of(u16::try_from(status).unwrap_or(500), &body));
        }
        if let Some(usage) = event.get("usage").filter(|it| it.as_object().is_some()) {
            self.used = Used {
                read: number(usage, &["prompt_tokens"]),
                known: number(usage, &["prompt_tokens_details", "cached_tokens"]),
                written: number(usage, &["completion_tokens"]),
            };
        }
        let Some(choice) = list(event, "choices").first() else { return Ok(()) };
        if let Some(reason) = text(choice, "finish_reason") {
            self.reason = Some(reason.to_owned());
        }
        let Some(delta) = choice.get("delta") else { return Ok(()) };
        for name in ["reasoning_content", "reasoning"] {
            if let Some(more) = delta.get(name).and_then(Value::as_str).filter(|it| !it.is_empty())
            {
                self.thought_name = Some(name);
                self.thoughts.push_str(more);
                each(Piece::Thought(more.to_owned()));
                break;
            }
        }
        self.details.extend_from_slice(list(delta, "reasoning_details"));
        if let Some(more) = delta.get("content").and_then(Value::as_str)
            && !more.is_empty()
        {
            self.said.push_str(more);
            each(Piece::Text(more.to_owned()));
        }
        for part in list(delta, "tool_calls") {
            self.read_call(part, each);
        }
        Ok(())
    }

    /// Reads a part of a call. The first one has its name, and the others more of what it is given.
    fn read_call(&mut self, part: &Value, each: &mut dyn FnMut(Piece)) {
        let index = part.get("index").and_then(Value::as_u64);
        let id = text(part, "id");
        // Some servers count all of them as the first, and only their ids differ.
        let is_same = |it: &(u64, Value)| {
            index.is_none_or(|index| index == it.0)
                && id.is_none_or(|id| text(&it.1, "id") == Some(id))
        };
        let function = part.get("function").unwrap_or(&NOTHING);
        let at = self.calls.iter().rposition(is_same);
        if let Some(at) = at {
            let more = function.get("arguments").and_then(Value::as_str).unwrap_or_default();
            if let Some(there) = self.calls[at].1.get_mut("function") {
                append(there, "arguments", more);
            }
            for (name, value) in part.as_object().unwrap_or_default() {
                if !matches!(name.as_str(), "index" | "id" | "type" | "function") {
                    set(&mut self.calls[at].1, name, value.clone());
                }
            }
            return;
        }
        let Some(name) = text(function, "name") else { return };
        each(Piece::Call(name.to_owned()));
        let mut call = part.clone();
        call.remove("index");
        set(&mut call, "type", "function");
        if id.is_none() {
            set(&mut call, "id", format!("call_{}", self.calls.len() + 1));
        }
        self.calls.push((index.unwrap_or(self.calls.len() as u64), call));
    }

    fn finish(self, by: String) -> Result<Answer, Trouble> {
        let reason = self.reason.as_deref();
        if reason == Some("content_filter") {
            return Err(Trouble::new(Kind::Refused, "the model doesn't want to answer this"));
        }
        if reason.is_none() {
            return Err(broken_off());
        }
        let is_cut = reason == Some("length");
        let mut written: Vec<Value> = self.calls.into_iter().map(|it| it.1).collect();
        if is_cut {
            written.clear();
        }
        let mut calls = Vec::new();
        for call in &mut written {
            let id = text(call, "id").unwrap_or_default().to_owned();
            let Some(function) = call.get_mut("function") else { continue };
            let name = text(function, "name").unwrap_or_default().to_owned();
            let it = Call { id, name, given: given(text(function, "arguments").unwrap_or("")) };
            // What isn't JSON isn't taken back, and neither is nothing.
            set(function, "arguments", super::written(&it));
            calls.push(it);
        }
        let mut message = said("assistant", self.said.as_str().into());
        if !calls.is_empty() {
            set(&mut message, "tool_calls", written);
            if let Some(name) = self.thought_name.filter(|_| self.details.is_empty()) {
                set(&mut message, name, self.thoughts.as_str());
            }
        }
        if !self.details.is_empty() {
            set(&mut message, "reasoning_details", self.details);
        }
        let is_empty = self.said.is_empty() && calls.is_empty();
        let raw = (!is_empty).then_some(Raw { by, value: message });
        let message = Message::Model { text: self.said, thoughts: self.thoughts, calls, raw };
        Ok(Answer { message, used: self.used, is_cut, goes_on: false })
    }
}
