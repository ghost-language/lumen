//! What was said in a conversation, whoever the model was.

use lumen_tools::base64;
use lumen_tools::values::{list, object, text};
use rune_json::Value;

/// A picture in a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// What it is, such as `image/png`.
    pub mime: String,
    /// The file.
    pub data: Vec<u8>,
}

/// A tool that a model wants to use.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// What its answer is matched with.
    pub id: String,
    /// The name of the tool.
    pub name: String,
    /// What it is given, or how the model wrote that if it can't be read.
    pub given: Result<Value, String>,
}

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    /// Which call this is of.
    pub id: String,
    /// The name of the tool.
    pub name: String,
    /// What it said.
    pub text: String,
    /// What it showed.
    pub pictures: Vec<Picture>,
    /// Whether it failed.
    pub is_error: bool,
}

/// How a model wrote its answer, with whatever only it can read. Such a thing is given back as it
/// is, but only to the one it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    /// The provider and the model.
    pub by: String,
    /// What it wrote.
    pub value: Value,
}

/// A part of a conversation.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// What somebody wrote.
    User {
        /// The words.
        text: String,
        /// What the editor adds for the model, such as the open file.
        context: String,
        /// What was attached.
        pictures: Vec<Picture>,
    },
    /// What a model answered.
    Model {
        /// The words.
        text: String,
        /// What it told of its thoughts.
        thoughts: String,
        /// The tools it wants to use.
        calls: Vec<Call>,
        /// As it was written.
        raw: Option<Raw>,
    },
    /// What came of its calls, in the same order.
    Done(Vec<Done>),
}

impl Message {
    /// Something that somebody wrote, without anything else.
    pub fn user(text: &str) -> Message {
        Message::User { text: text.to_owned(), context: String::new(), pictures: Vec::new() }
    }

    /// The message to be kept in a file. What only the model can read is left out, and so are
    /// pictures that tools have shown.
    pub fn to_json(&self) -> Value {
        match self {
            Message::User { text, context, pictures } => {
                let pictures: Vec<Value> = pictures
                    .iter()
                    .map(|it| {
                        let data = base64::encode(&it.data);
                        object([("type", it.mime.as_str().into()), ("data", data.into())])
                    })
                    .collect();
                object([
                    ("user", text.as_str().into()),
                    ("context", context.as_str().into()),
                    ("pictures", pictures.into()),
                ])
            }
            Message::Model { text, thoughts, calls, .. } => {
                let calls: Vec<Value> = calls
                    .iter()
                    .map(|it| {
                        let given = match &it.given {
                            Ok(given) => given.clone(),
                            Err(written) => written.as_str().into(),
                        };
                        object([
                            ("id", it.id.as_str().into()),
                            ("name", it.name.as_str().into()),
                            ("given", given),
                        ])
                    })
                    .collect();
                object([
                    ("model", text.as_str().into()),
                    ("thoughts", thoughts.as_str().into()),
                    ("calls", calls.into()),
                ])
            }
            Message::Done(all) => {
                let all: Vec<Value> = all
                    .iter()
                    .map(|it| {
                        object([
                            ("id", it.id.as_str().into()),
                            ("name", it.name.as_str().into()),
                            ("text", it.text.as_str().into()),
                            ("isError", it.is_error.into()),
                        ])
                    })
                    .collect();
                object([("done", all.into())])
            }
        }
    }

    /// Reads one from a file, if it is one.
    pub fn of_json(from: &Value) -> Option<Message> {
        let word = |of: &Value, name: &str| {
            of.get(name).and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        if let Some(words) = from.get("user").and_then(Value::as_str) {
            let pictures = list(from, "pictures").iter().filter_map(|it| {
                let data = base64::decode(text(it, "data")?)?;
                Some(Picture { mime: word(it, "type"), data })
            });
            return Some(Message::User {
                text: words.to_owned(),
                context: word(from, "context"),
                pictures: pictures.collect(),
            });
        }
        if let Some(words) = from.get("model").and_then(Value::as_str) {
            let calls = list(from, "calls").iter().map(|it| Call {
                id: word(it, "id"),
                name: word(it, "name"),
                given: match it.get("given") {
                    Some(Value::String(written)) => Err(written.to_string()),
                    Some(given) => Ok(given.clone()),
                    None => Err(String::new()),
                },
            });
            return Some(Message::Model {
                text: words.to_owned(),
                thoughts: word(from, "thoughts"),
                calls: calls.collect(),
                raw: None,
            });
        }
        from.get("done")?;
        let all = list(from, "done").iter().map(|it| Done {
            id: word(it, "id"),
            name: word(it, "name"),
            text: word(it, "text"),
            pictures: Vec::new(),
            is_error: it.get("isError").and_then(Value::as_bool).unwrap_or(false),
        });
        Some(Message::Done(all.collect()))
    }
}

/// A conversation. Everything that was said stays, but the model may be told a summary of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conversation {
    /// All that was said.
    pub all: Vec<Message>,
    /// The summary, and how many messages it is in the place of.
    summary: Option<(usize, Message)>,
}

impl Conversation {
    /// How many messages a model is told only the summary of.
    pub fn shortened(&self) -> Option<usize> {
        self.summary.as_ref().map(|it| it.0)
    }

    /// What the model is told.
    pub fn sent(&self) -> Vec<Message> {
        let (from, first) = match &self.summary {
            Some((from, summary)) => (*from, Some(summary.clone())),
            None => (0, None),
        };
        let mut sent: Vec<Message> = first.into_iter().collect();
        sent.extend_from_slice(self.all.get(from..).unwrap_or_default());
        sent
    }

    /// Puts a summary in the place of everything until here.
    pub fn shorten(&mut self, summary: Message) {
        self.summary = Some((self.all.len(), summary));
    }

    /// Goes back to when there were only so many messages.
    pub fn go_back(&mut self, count: usize) {
        self.all.truncate(count);
        if self.summary.as_ref().is_some_and(|it| it.0 > count) {
            self.summary = None;
        }
    }

    /// The conversation to be kept in a file.
    pub fn to_json(&self) -> Value {
        let all: Vec<Value> = self.all.iter().map(Message::to_json).collect();
        let summary = self.summary.as_ref().map_or(Value::Null, |(from, summary)| {
            object([("from", (*from).into()), ("message", summary.to_json())])
        });
        object([("messages", all.into()), ("summary", summary)])
    }

    /// Reads one from a file.
    pub fn of_json(from: &Value) -> Conversation {
        let summary = from.get("summary").and_then(|it| {
            let from = usize::try_from(it.get("from").and_then(Value::as_u64)?).ok()?;
            Some((from, Message::of_json(it.get("message")?)?))
        });
        let all = list(from, "messages").iter().filter_map(Message::of_json).collect();
        Conversation { all, summary }
    }
}

/// Makes a conversation one that can be sent: every call has an answer right after it. One may
/// lack it because somebody stopped the model, or because the app was closed.
pub fn complete(messages: &mut Vec<Message>) {
    let mut at = 0;
    while at < messages.len() {
        if let Message::Model { calls, .. } = &messages[at]
            && !calls.is_empty()
        {
            let missing = |it: &Call| Done {
                id: it.id.clone(),
                name: it.name.clone(),
                text: "This was stopped before it was done.".to_owned(),
                pictures: Vec::new(),
                is_error: true,
            };
            let all: Vec<Done> = calls.iter().map(missing).collect();
            match messages.get_mut(at + 1) {
                Some(Message::Done(done)) => {
                    for (place, one) in all.into_iter().enumerate() {
                        if !done.iter().any(|it| it.id == one.id) {
                            done.insert(place.min(done.len()), one);
                        }
                    }
                }
                _ => messages.insert(at + 1, Message::Done(all)),
            }
        }
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_kept() {
        let given = rune_json::parse_owned(r#"{"path": "main.gs"}"#).unwrap();
        let png = Picture { mime: "image/png".to_owned(), data: vec![1, 2, 3, 4] };
        let all = vec![
            Message::User { text: "Hi".into(), context: "Mode: Ask".into(), pictures: vec![png] },
            Message::Model {
                text: "Hello".into(),
                thoughts: "Hm".into(),
                calls: vec![
                    Call { id: "1".into(), name: "read_file".into(), given: Ok(given) },
                    Call { id: "2".into(), name: "read_file".into(), given: Err("{\"pa".into()) },
                ],
                raw: None,
            },
            Message::Done(vec![Done {
                id: "1".into(),
                name: "read_file".into(),
                text: "let a = 1;".into(),
                pictures: Vec::new(),
                is_error: false,
            }]),
        ];
        let again: Vec<Message> =
            all.iter().filter_map(|it| Message::of_json(&it.to_json())).collect();
        assert_eq!(again, all);

        // The second call has no answer, and can't be sent without one.
        let mut whole = again;
        complete(&mut whole);
        let Message::Done(done) = &whole[2] else { panic!("no answers") };
        assert_eq!(done.iter().map(|it| it.id.as_str()).collect::<Vec<_>>(), ["1", "2"]);
        let mut stopped = all[..2].to_vec();
        complete(&mut stopped);
        assert_eq!(stopped.len(), 3);
        complete(&mut stopped);
        assert_eq!(stopped.len(), 3);
    }
}
