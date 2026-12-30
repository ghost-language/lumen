//! A conversation as it is seen: what somebody said, what the model answered, and what it did in
//! between, which takes little room.

use std::sync::Arc;

use rune::{Icon, Pixels};
use rune_json::Value;
use rune_kit::diff::FileDiff;
use studio_chat::{Call, Conversation, Done, Message, Picture};

use crate::{files, icons};

/// How much of what a tool said is shown.
const MOST: usize = 2_000;

/// A picture that can be drawn, and how many pixels it has.
pub struct Drawn {
    pub pixels: Pixels,
    pub size: [f32; 2],
}

/// A part of a conversation.
pub enum Block {
    /// What somebody said, by its number in the conversation.
    Said { at: usize, text: Arc<str>, attached: Vec<String>, pictures: Vec<Drawn> },
    /// What the model said.
    Text(Arc<str>),
    /// What it did and thought until it said something again.
    Steps(Vec<Step>),
    /// How a game looked that it played.
    Picture(Drawn),
    /// All before this was shortened.
    Shortened,
}

/// Something that a model did.
pub struct Step {
    pub image: &'static Icon,
    /// What it was, such as "Edited".
    pub done: String,
    /// What it was done to, such as a file.
    pub what: String,
    /// The file that a press goes to.
    pub path: Option<String>,
    /// How many lines came and went.
    pub counts: Option<(usize, usize)>,
    /// What else there is to say, which is seen once it is opened.
    pub more: Arc<str>,
    pub is_error: bool,
}

/// Reads a picture.
pub fn pixels(picture: &Picture) -> Option<Drawn> {
    let it = files::decode(&picture.data).ok()?;
    let size = [it.width as f32, it.height as f32];
    Some(Drawn { pixels: Pixels::from_rgba(it.width, it.height, it.pixels), size })
}

/// The whole conversation.
pub fn blocks(talk: &Conversation) -> Vec<Block> {
    let mut blocks = Vec::new();
    let all = &talk.all;
    for (at, message) in all.iter().enumerate() {
        if talk.shortened() == Some(at) {
            blocks.push(Block::Shortened);
        }
        match message {
            Message::User { text, context, pictures } => blocks.push(Block::Said {
                at,
                text: text.as_str().into(),
                attached: super::context::named(context),
                pictures: pictures.iter().filter_map(pixels).collect(),
            }),
            Message::Model { text, thoughts, calls, .. } => {
                if !thoughts.trim().is_empty() {
                    step(&mut blocks, thought(thoughts));
                }
                if !text.trim().is_empty() {
                    blocks.push(Block::Text(text.as_str().into()));
                }
                let done = all.get(at + 1).and_then(|it| match it {
                    Message::Done(all) => Some(all),
                    _ => None,
                });
                let mut seen = None;
                for call in calls {
                    let done = done.and_then(|all| all.iter().find(|it| it.id == call.id));
                    step(&mut blocks, used(call, done));
                    if let Some(done) = done.filter(|it| it.name == "play_game") {
                        seen = done.pictures.last().and_then(pixels).or(seen);
                    }
                }
                blocks.extend(seen.map(Block::Picture));
            }
            Message::Done(_) => {}
        }
    }
    if talk.shortened() == Some(all.len()) {
        blocks.push(Block::Shortened);
    }
    blocks
}

/// Adds a step to those before it, if nothing was said since.
fn step(blocks: &mut Vec<Block>, step: Step) {
    match blocks.last_mut() {
        Some(Block::Steps(steps)) => steps.push(step),
        _ => blocks.push(Block::Steps(vec![step])),
    }
}

pub fn thought(thoughts: &str) -> Step {
    Step {
        image: &icons::THOUGHT,
        done: "Thought".to_owned(),
        what: String::new(),
        path: None,
        counts: None,
        more: thoughts.trim().into(),
        is_error: false,
    }
}

/// What is said of a tool while it is used, and once it was.
fn words(tool: &str) -> [&'static str; 2] {
    match tool {
        "list_files" => ["Listing files", "Listed files"],
        "read_file" => ["Reading", "Read"],
        "search_files" => ["Searching for", "Searched for"],
        "edit_file" => ["Editing", "Edited"],
        "write_file" => ["Writing", "Wrote"],
        "delete_file" => ["Deleting", "Deleted"],
        "search_docs" => ["Searching documentation for", "Searched documentation for"],
        "read_docs" => ["Reading documentation", "Read documentation"],
        "check_game" => ["Checking for problems", "Checked for problems"],
        "format_code" => ["Formatting", "Formatted"],
        "play_game" => ["Playing the game", "Played the game"],
        "view_file" => ["Looking at", "Looked at"],
        "read_sprite" | "read_resource" => ["Reading", "Read"],
        "write_sprite" => ["Drawing", "Drew"],
        "write_resource" => ["Writing", "Wrote"],
        // What only Claude Code has.
        "run_command" => ["Running", "Ran"],
        "fetch_page" => ["Opening", "Opened"],
        "search_web" => ["Searching the web for", "Searched the web for"],
        "ask_agent" => ["Working on", "Worked on"],
        "use_skill" => ["Using skill", "Used skill"],
        "find_tools" => ["Looking for tools", "Looked for tools"],
        "note_steps" => ["Planning", "Planned"],
        _ => ["Using a tool", "Used a tool"],
    }
}

fn image_of(tool: &str) -> &'static Icon {
    match tool {
        "list_files" => &icons::FOLDER,
        "read_file" | "read_sprite" | "read_resource" => &icons::FILE,
        "search_files" => &icons::SEARCH,
        "edit_file" | "write_file" | "format_code" | "write_sprite" | "write_resource" => {
            &icons::PENCIL
        }
        "delete_file" => &icons::DELETE,
        "search_docs" | "read_docs" => &icons::PAGE,
        "check_game" => &icons::PROBLEM,
        "play_game" => &icons::PLAY,
        "view_file" => &icons::EYE,
        "run_command" => &icons::OUTPUT,
        "fetch_page" | "search_web" => &icons::OPEN_OUTSIDE,
        "ask_agent" => &icons::CHAT,
        "note_steps" => &icons::THOUGHT,
        _ => &icons::PUZZLE,
    }
}

/// What is done now, as in "Reading `main.gs`".
pub fn doing(call: &Call) -> String {
    let [doing, _] = words(&call.name);
    let (what, _) = object_of(call);
    if what.is_empty() { doing.to_owned() } else { format!("{doing} {what}") }
}

/// What a model has begun to ask for, before it is known what for.
pub fn preparing(tool: &str) -> &'static str {
    words(tool)[0]
}

/// What a tool was used for, and the file if it was one.
fn object_of(call: &Call) -> (String, Option<String>) {
    let Ok(given) = &call.given else { return Default::default() };
    let text = |name: &str| given.get(name).and_then(Value::as_str).map(str::to_owned);
    if let Some(path) = text("path") {
        return (path.clone(), Some(path));
    }
    // Of a command only what it begins with fits.
    if let Some(command) = text("command") {
        let first = command.lines().next().unwrap_or_default().to_owned();
        return (text("about").unwrap_or(first), None);
    }
    let words =
        text("text").or_else(|| text("url")).or_else(|| text("words")).or_else(|| text("query"));
    let words = words.or_else(|| text("page")).or_else(|| text("name")).unwrap_or_default();
    (words, None)
}

/// What a model did, with what came of it. Without that it was stopped before.
pub fn used(call: &Call, done: Option<&Done>) -> Step {
    let (what, path) = object_of(call);
    let is_error = done.is_none_or(|it| it.is_error);
    let text = |name: &str| call.given.as_ref().ok()?.get(name)?.as_str();
    let counts = match &*call.name {
        "edit_file" => text("old").zip(text("new")).map(|(old, new)| {
            let diff = FileDiff::from_texts("", old, new);
            (diff.additions(), diff.deletions())
        }),
        "write_file" => text("text").map(|it| (it.lines().count(), 0)),
        _ => None,
    };
    let mut more: String = match done {
        Some(done) => done.text.chars().take(MOST).collect(),
        None => "This was stopped.".to_owned(),
    };
    if let Some(command) = text("command") {
        let command: String = command.chars().take(MOST).collect();
        more = format!("{command}\n\n{more}").trim_end().to_owned();
    }
    Step {
        image: image_of(&call.name),
        done: words(&call.name)[1].to_owned(),
        what,
        path: path.filter(|_| call.name != "delete_file"),
        counts: counts.filter(|_| !is_error),
        more: more.into(),
        is_error,
    }
}
