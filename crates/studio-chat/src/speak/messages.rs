//! Anthropic's Messages API.

use super::{
    Answer, Asking, Failed, NOTHING, Piece, Used, Without, append, broken_off, given, set,
};
use crate::net::{Kind, Trouble};
use crate::provider::Secret;
use crate::talk::{Call, Message, Picture, Raw};
use lumen_tools::base64;
use lumen_tools::values::{object, text};
use rune_json::Value;

/// The longest answer that is asked for.
const LONGEST: u64 = 64_000;
/// What not every model takes, and the words of a complaint about it.
pub(super) const PARTS: &[(&str, &[&str])] = &[
    ("fallbacks", &["fallback"]),
    ("effort", &["effort", "output_config"]),
    ("eager", &["eager_input_streaming"]),
    ("thinking", &["thinking is not supported", "adaptive thinking"]),
];

pub(super) fn ask(
    asking: &Asking<'_>,
    secret: &Secret,
    without: &Without,
    each: &mut dyn FnMut(Piece),
) -> Result<Answer, Failed> {
    let body = body(asking, without);
    let mut headers = Vec::new();
    if body.get("fallbacks").is_some() {
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01"));
    }
    let mut answer = Written::default();
    super::stream(asking, secret, "messages", &body, &headers, |_, event| {
        answer.read(event, each)
    })?;
    Ok(answer.finish(&asking.provider.id)?)
}

fn body(asking: &Asking<'_>, without: &Without) -> Value {
    let model = asking.model;
    let tools: Vec<Value> = asking
        .tools
        .iter()
        .map(|it| {
            let mut tool = object([
                ("name", it.name.as_str().into()),
                ("description", it.about.as_str().into()),
                ("input_schema", it.takes.clone()),
            ]);
            if !without.has("eager") {
                set(&mut tool, "eager_input_streaming", true);
            }
            tool
        })
        .collect();
    let messages: Vec<Value> =
        asking.messages.iter().filter_map(|it| message(it, asking)).collect();
    let mut body = object([
        ("model", model.id.as_str().into()),
        ("max_tokens", model.longest.unwrap_or(LONGEST).min(LONGEST).into()),
        ("stream", true.into()),
        ("system", asking.system.into()),
        ("tools", tools.into()),
        ("messages", messages.into()),
        ("cache_control", object([("type", "ephemeral".into())])),
    ]);
    if model.adapts && !without.has("thinking") {
        let thinking = object([("type", "adaptive".into()), ("display", "summarized".into())]);
        set(&mut body, "thinking", thinking);
    }
    // Another model answers when this one doesn't want to. Only the newer ones have that.
    if model.adapts && !without.has("fallbacks") {
        set(&mut body, "fallbacks", "default");
    }
    if let Some(effort) = asking.effort.filter(|_| !without.has("effort")) {
        set(&mut body, "output_config", object([("effort", effort.into())]));
    }
    body
}

fn words(text: &str) -> Value {
    object([("type", "text".into()), ("text", text.into())])
}

fn picture(it: &Picture) -> Value {
    let source = object([
        ("type", "base64".into()),
        ("media_type", it.mime.as_str().into()),
        ("data", base64::encode(&it.data).into()),
    ]);
    object([("type", "image".into()), ("source", source)])
}

/// The names of calls can only have some letters here, but another provider may have made them.
fn id(of: &str) -> String {
    let fits = |it: char| it.is_ascii_alphanumeric() || it == '_' || it == '-';
    of.chars().map(|it| if fits(it) { it } else { '_' }).collect()
}

fn message(message: &Message, asking: &Asking<'_>) -> Option<Value> {
    let sees = asking.model.sees;
    let (role, content) = match message {
        Message::User { text, context, pictures } => {
            let mut content: Vec<Value> = pictures.iter().filter(|_| sees).map(picture).collect();
            let texts = [context, text].into_iter().filter(|it| !it.trim().is_empty());
            content.extend(texts.map(|it| words(it)));
            ("user", content)
        }
        Message::Model { raw: Some(raw), .. } if raw.by == asking.provider.id => {
            ("assistant", raw.value.as_array().unwrap_or_default().to_vec())
        }
        Message::Model { text, calls, .. } => {
            let mut content = Vec::new();
            if !text.trim().is_empty() {
                content.push(words(text.trim_end()));
            }
            content.extend(calls.iter().map(|it| {
                object([
                    ("type", "tool_use".into()),
                    ("id", id(&it.id).into()),
                    ("name", it.name.as_str().into()),
                    ("input", input(it)),
                ])
            }));
            ("assistant", content)
        }
        Message::Done(all) => {
            let content = all.iter().map(|it| {
                let said = if it.text.trim().is_empty() { "(nothing)" } else { &it.text };
                let mut parts = vec![words(said)];
                parts.extend(it.pictures.iter().filter(|_| sees).map(picture));
                object([
                    ("type", "tool_result".into()),
                    ("tool_use_id", id(&it.id).into()),
                    ("content", parts.into()),
                    ("is_error", it.is_error.into()),
                ])
            });
            ("user", content.collect())
        }
    };
    // One without anything isn't taken.
    let message = || object([("role", role.into()), ("content", content.clone().into())]);
    (!content.is_empty()).then(message)
}

/// What a call is given. It has to be an object, also when it was none.
fn input(call: &Call) -> Value {
    match &call.given {
        Ok(given) => given.clone(),
        Err(written) => object([("INVALID_JSON", written.as_str().into())]),
    }
}

/// An answer while it is read.
#[derive(Default)]
struct Written {
    blocks: Vec<Value>,
    /// What the call in the last block is given, as far as it was written.
    given: String,
    calls: Vec<Call>,
    used: Used,
    reason: Option<String>,
    refused: Option<String>,
    is_whole: bool,
}

impl Written {
    fn read(&mut self, event: &Value, each: &mut dyn FnMut(Piece)) -> Result<(), Trouble> {
        match text(event, "type").unwrap_or_default() {
            "message_start" => {
                let usage = event.get("message").and_then(|it| it.get("usage"));
                self.count(usage.unwrap_or(&NOTHING));
            }
            "content_block_start" => {
                let block = event.get("content_block").cloned().unwrap_or(Value::Null);
                match text(&block, "type") {
                    Some("tool_use") => {
                        each(Piece::Call(text(&block, "name").unwrap_or_default().to_owned()));
                    }
                    // Another one begins with thoughts.
                    Some("thinking") if self.has_thoughts() => {
                        each(Piece::Thought("\n\n".to_owned()));
                    }
                    _ => {}
                }
                self.given.clear();
                self.blocks.push(block);
            }
            "content_block_delta" => {
                let Some(delta) = event.get("delta") else { return Ok(()) };
                let Some(block) = self.blocks.last_mut() else { return Ok(()) };
                let more = |name: &str| delta.get(name).and_then(Value::as_str).unwrap_or_default();
                match text(delta, "type").unwrap_or_default() {
                    "text_delta" => {
                        append(block, "text", more("text"));
                        each(Piece::Text(more("text").to_owned()));
                    }
                    "thinking_delta" => {
                        append(block, "thinking", more("thinking"));
                        each(Piece::Thought(more("thinking").to_owned()));
                    }
                    "signature_delta" => append(block, "signature", more("signature")),
                    "input_json_delta" => self.given.push_str(more("partial_json")),
                    _ => {}
                }
            }
            "content_block_stop" => {
                let Some(block) = self.blocks.last_mut() else { return Ok(()) };
                if text(block, "type") == Some("tool_use") {
                    let word = |name: &str| text(block, name).unwrap_or_default().to_owned();
                    let given = given(&self.given);
                    let call = Call { id: word("id"), name: word("name"), given };
                    set(block, "input", input(&call));
                    self.calls.push(call);
                }
            }
            "message_delta" => {
                self.count(event.get("usage").unwrap_or(&NOTHING));
                let Some(delta) = event.get("delta") else { return Ok(()) };
                if let Some(reason) = text(delta, "stop_reason") {
                    self.reason = Some(reason.to_owned());
                }
                let why = delta.get("stop_details").and_then(|it| text(it, "explanation"));
                self.refused = why.map(str::to_owned);
            }
            "message_stop" => self.is_whole = true,
            "error" => {
                let body = rune_json::to_string(event).unwrap_or_default();
                let is = |it: &str| body.contains(it);
                let is_busy = is("overloaded_error") || is("api_error") || is("rate_limit_error");
                return Err(Trouble::of(if is_busy { 529 } else { 400 }, &body));
            }
            _ => {}
        }
        Ok(())
    }

    fn has_thoughts(&self) -> bool {
        self.blocks.iter().any(|it| text(it, "thinking").is_some())
    }

    fn count(&mut self, usage: &Value) {
        let number = |name: &str| usage.get(name).and_then(Value::as_u64);
        // Only the first count has all of what was read.
        if let Some(new) = number("input_tokens") {
            self.used.known = number("cache_read_input_tokens").unwrap_or(0);
            let kept = number("cache_creation_input_tokens").unwrap_or(0);
            self.used.read = self.used.read.max(new + self.used.known + kept);
        }
        self.used.written = number("output_tokens").unwrap_or(self.used.written);
    }

    fn finish(mut self, provider: &str) -> Result<Answer, Trouble> {
        let reason = self.reason.as_deref().unwrap_or_default();
        match reason {
            "refusal" => {
                let why = self.refused.take();
                let why = why.unwrap_or_else(|| "the model doesn't want to answer this".to_owned());
                return Err(Trouble::new(Kind::Refused, why));
            }
            "model_context_window_exceeded" => {
                return Err(Trouble::new(Kind::TooLong, "the conversation is too long"));
            }
            "schema_enforcement_failed" => {
                return Err(Trouble::new(Kind::Busy, "the model made a mistake. Try again"));
            }
            _ if !self.is_whole => return Err(broken_off()),
            _ => {}
        }
        // Where another model went on, it didn't see what the first one thought and wanted.
        let kind = |it: &Value| text(it, "type").unwrap_or_default().to_owned();
        if let Some(at) = self.blocks.iter().rposition(|it| kind(it) == "fallback") {
            let mut place = 0;
            self.blocks.retain(|it| {
                place += 1;
                place > at || matches!(kind(it).as_str(), "text" | "fallback")
            });
        }
        let is_there = |call: &Call| {
            self.blocks.iter().any(|it| text(it, "id") == Some(&call.id) && kind(it) == "tool_use")
        };
        let mut calls: Vec<Call> = self.calls.iter().filter(|it| is_there(it)).cloned().collect();
        let of = |name: &str, between: &str| {
            let all: Vec<&str> = self.blocks.iter().filter_map(|it| text(it, name)).collect();
            all.join(between)
        };
        let (said, thoughts) = (of("text", ""), of("thinking", "\n\n"));
        // An answer that was cut may have half a call at its end.
        let is_cut = reason == "max_tokens";
        if reason != "tool_use" {
            calls.clear();
            self.blocks.retain(|it| kind(it) != "tool_use");
        }
        // What is empty isn't taken back.
        self.blocks.retain(|it| kind(it) != "text" || text(it, "text").is_some());
        let raw = Raw { by: provider.to_owned(), value: self.blocks.into() };
        let message = Message::Model { text: said, thoughts, calls, raw: Some(raw) };
        Ok(Answer { message, used: self.used, is_cut, goes_on: reason == "pause_turn" })
    }
}
