//! OpenAI's Responses API, with a key or with the plan of ChatGPT.

use super::{
    Answer, Asking, Failed, NOTHING, Piece, Used, Without, address, broken_off, given, number, set,
    written,
};
use crate::net::{Kind, Trouble};
use crate::provider::Secret;
use crate::talk::{Call, Message, Raw};
use lumen_tools::values::{object, text};
use rune_json::Value;

/// What not every model takes, and the words of a complaint about it.
pub(super) const PARTS: &[(&str, &[&str])] = &[
    ("summary", &["reasoning.summary", "verified to generate reasoning"]),
    ("effort", &["reasoning.effort"]),
    ("reasoning", &["reasoning", "encrypted_content"]),
    ("image", &["image"]),
];
/// The tools are in a group with this name, as one has to have for ChatGPT.
const GROUP: &str = "lumen";

pub(super) fn ask(
    asking: &Asking<'_>,
    secret: &Secret,
    without: &Without,
    each: &mut dyn FnMut(Piece),
) -> Result<Answer, Failed> {
    let is_plan = matches!(secret, Secret::Login(_));
    let body = body(asking, without, is_plan);
    let mut answer = Written::default();
    super::stream(asking, secret, "responses", &body, &[], |_, event| answer.read(event, each))?;
    Ok(answer.finish(by(asking))?)
}

/// Whose thoughts are given back.
fn by(asking: &Asking<'_>) -> String {
    format!("{} {}", asking.provider.id, asking.model.id)
}

fn body(asking: &Asking<'_>, without: &Without, is_plan: bool) -> Value {
    let tools = asking.tools.iter().map(|it| {
        object([
            ("type", "function".into()),
            ("name", it.name.as_str().into()),
            ("description", it.about.as_str().into()),
            ("parameters", it.takes.clone()),
            ("strict", false.into()),
        ])
    });
    let mut tools: Vec<Value> = tools.collect();
    if is_plan {
        tools = vec![object([
            ("type", "namespace".into()),
            ("name", GROUP.into()),
            ("description", "Work on the game that is open in Lumen Studio.".into()),
            ("tools", tools.into()),
        ])];
    }
    let sees = asking.model.sees && !without.has("image");
    let by = by(asking);
    let mut input = Vec::new();
    for message in asking.messages {
        add(&mut input, message, &by, sees, is_plan);
    }
    let mut body = object([
        ("model", asking.model.id.as_str().into()),
        ("instructions", asking.system.into()),
        ("input", input.into()),
        ("tools", tools.into()),
        ("store", false.into()),
        ("stream", true.into()),
    ]);
    if !without.has("reasoning") {
        let mut reasoning = Value::Object(Vec::new());
        if !without.has("summary") {
            set(&mut reasoning, "summary", "auto");
        }
        if let Some(effort) = asking.effort.filter(|_| !without.has("effort")) {
            set(&mut reasoning, "effort", effort);
        }
        set(&mut body, "reasoning", reasoning);
        // Nothing is kept there, so what it thought has to be given back.
        set(&mut body, "include", vec![Value::from("reasoning.encrypted_content")]);
    }
    body
}

fn add(input: &mut Vec<Value>, message: &Message, by: &str, sees: bool, is_plan: bool) {
    let words = |kind: &str, text: &str| object([("type", kind.into()), ("text", text.into())]);
    let picture = |it| object([("type", "input_image".into()), ("image_url", address(it).into())]);
    match message {
        Message::User { text, context, pictures } => {
            let mut content: Vec<Value> = pictures.iter().filter(|_| sees).map(picture).collect();
            let texts = [context, text].into_iter().filter(|it| !it.trim().is_empty());
            content.extend(texts.map(|it| words("input_text", it)));
            input.push(object([("role", "user".into()), ("content", content.into())]));
        }
        Message::Model { raw: Some(raw), .. } if raw.by == by => {
            input.extend_from_slice(raw.value.as_array().unwrap_or_default());
        }
        Message::Model { text, calls, .. } => {
            if !text.trim().is_empty() {
                let content = vec![words("output_text", text)];
                input.push(object([
                    ("type", "message".into()),
                    ("role", "assistant".into()),
                    ("content", content.into()),
                ]));
            }
            for call in calls {
                let mut item = object([
                    ("type", "function_call".into()),
                    ("call_id", call.id.as_str().into()),
                    ("name", call.name.as_str().into()),
                    ("arguments", written(call).into()),
                ]);
                if is_plan {
                    set(&mut item, "namespace", GROUP);
                }
                input.push(item);
            }
        }
        Message::Done(all) => {
            for it in all {
                // It has no place for whether something failed.
                let said =
                    if it.is_error { format!("Error: {}", it.text) } else { it.text.clone() };
                let output = if it.pictures.is_empty() || !sees {
                    said.into()
                } else {
                    let mut parts = vec![words("input_text", &said)];
                    parts.extend(it.pictures.iter().map(picture));
                    parts.into()
                };
                input.push(object([
                    ("type", "function_call_output".into()),
                    ("call_id", it.id.as_str().into()),
                    ("output", output),
                ]));
            }
        }
    }
}

/// An answer while it is read.
#[derive(Default)]
struct Written {
    items: Vec<Value>,
    said: String,
    thoughts: String,
    calls: Vec<Call>,
    used: Used,
    /// Why it stopped before the end.
    cut: Option<String>,
    is_whole: bool,
}

impl Written {
    fn read(&mut self, event: &Value, each: &mut dyn FnMut(Piece)) -> Result<(), Trouble> {
        let delta = || event.get("delta").and_then(Value::as_str).unwrap_or_default();
        match text(event, "type").unwrap_or_default() {
            "response.output_text.delta" | "response.refusal.delta" => {
                self.said.push_str(delta());
                each(Piece::Text(delta().to_owned()));
            }
            "response.reasoning_summary_text.delta" => {
                self.thoughts.push_str(delta());
                each(Piece::Thought(delta().to_owned()));
            }
            "response.reasoning_summary_part.added" if !self.thoughts.is_empty() => {
                self.thoughts.push_str("\n\n");
                each(Piece::Thought("\n\n".to_owned()));
            }
            "response.output_item.added" => {
                let item = event.get("item").unwrap_or(&NOTHING);
                match text(item, "type") {
                    Some("function_call") => {
                        each(Piece::Call(text(item, "name").unwrap_or_default().to_owned()));
                    }
                    // It can say something more than once, before and after it thinks.
                    Some("message") if !self.said.is_empty() => {
                        self.said.push_str("\n\n");
                        each(Piece::Text("\n\n".to_owned()));
                    }
                    _ => {}
                }
            }
            "response.output_item.done" => {
                let mut item = event.get("item").cloned().unwrap_or(Value::Null);
                if text(&item, "type") == Some("function_call") {
                    let word = |name: &str| text(&item, name).unwrap_or_default().to_owned();
                    let given = given(&word("arguments"));
                    self.calls.push(Call { id: word("call_id"), name: word("name"), given });
                }
                // It would be looked for there, where nothing is kept.
                item.remove("id");
                item.remove("status");
                self.items.push(item);
            }
            "response.completed" => {
                self.count(event);
                self.is_whole = true;
            }
            "response.incomplete" => {
                self.count(event);
                self.is_whole = true;
                let why = event.get("response").and_then(|it| it.get("incomplete_details"));
                let why = why.and_then(|it| text(it, "reason")).unwrap_or("max_output_tokens");
                self.cut = Some(why.to_owned());
            }
            "response.failed" => return Err(failed(event.get("response").unwrap_or(event))),
            "error" => return Err(failed(event)),
            _ => {}
        }
        Ok(())
    }

    fn count(&mut self, event: &Value) {
        let Some(usage) = event.get("response").and_then(|it| it.get("usage")) else { return };
        self.used = Used {
            read: number(usage, &["input_tokens"]),
            known: number(usage, &["input_tokens_details", "cached_tokens"]),
            written: number(usage, &["output_tokens"]),
        };
    }

    fn finish(mut self, by: String) -> Result<Answer, Trouble> {
        if !self.is_whole {
            return Err(broken_off());
        }
        if self.cut.as_deref() == Some("content_filter") {
            return Err(Trouble::new(Kind::Refused, "the model doesn't want to answer this"));
        }
        let is_cut = self.cut.is_some();
        if is_cut {
            self.calls.clear();
        }
        // Thoughts can't be given back without what followed them.
        let raw = (!is_cut).then(|| Raw { by, value: self.items.into() });
        let (text, thoughts, calls) = (self.said, self.thoughts, self.calls);
        let message = Message::Model { text, thoughts, calls, raw };
        Ok(Answer { message, used: self.used, is_cut, goes_on: false })
    }
}

/// What went wrong after the answer has begun.
fn failed(event: &Value) -> Trouble {
    let error = event.get("error").filter(|it| it.as_object().is_some()).unwrap_or(event);
    let code = text(error, "code").unwrap_or_default();
    let is_busy = code.contains("server_error")
        || code.contains("rate_limit")
        || code.contains("overloaded")
        || code == "subscription_sharing_usage_unavailable";
    let body = object([("error", error.clone())]);
    let body = rune_json::to_string(&body).unwrap_or_default();
    Trouble::of(if is_busy { 503 } else { 400 }, &body)
}
