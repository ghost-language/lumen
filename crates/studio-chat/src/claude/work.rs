//! One answer of Claude Code: what it is sent, what it says, and what it asks for meanwhile.

use super::watch::Watch;
use super::words::{self, bare};
use super::{Heard, Line, NOT_IN, Thread, arguments, command, greeting, is_trusted};
use crate::agent::{End, Event};
use crate::hands::{Edits, Mode};
use crate::net::{Kind, Trouble};
use crate::speak::{Piece, Used};
use crate::talk::{Call, Done, Message, Picture};
use lumen_tools::base64;
use lumen_tools::values::{list, object, text};
use rune_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What it can't use here: nobody could answer it, or it is about what isn't there any more once
/// it has answered.
pub const WITHOUT: [&str; 11] = [
    "AskUserQuestion",
    "EnterPlanMode",
    "ExitPlanMode",
    "EnterWorktree",
    "ExitWorktree",
    "CronCreate",
    "CronDelete",
    "CronList",
    "ScheduleWakeup",
    "NotebookEdit",
    "mcp__lumen__create_game",
];

/// How long it may take to stop, before it is ended.
const PATIENCE: Duration = Duration::from_secs(3);
/// How often a login may be refused before that is believed. It is renewed by the first.
const REFUSED: u64 = 3;
/// How much of what was said before is told to a conversation that begins anew, and how much of
/// each thing that a tool said.
const TOLD: usize = 60_000;
const SAID: usize = 600;

/// What is before that.
const BEFORE: &str = "This conversation began elsewhere. This is what was said and done in it that you \
                      don't know of yet. It is over, and only here so that you can go on:";
/// What is before a summary.
const SHORTENED: &str = "The conversation until here was shortened. This is what happened:";

/// Everything that is needed to answer a message.
pub struct Errand {
    /// The program.
    pub program: PathBuf,
    /// The folder of the game, and what it is called.
    pub folder: PathBuf,
    /// What the game is called.
    pub game: String,
    /// The command that offers the tools of Lumen as an MCP server, with what it is given.
    pub tools: Vec<String>,
    /// The model, by its id.
    pub model: String,
    /// How much it is to think, if not as much as it likes.
    pub effort: Option<String>,
    /// What was said, as any model would be told it. The last one is to be answered.
    pub messages: Vec<Message>,
    /// How many messages the conversation has, also those that were shortened.
    pub count: usize,
    /// The same conversation at Claude Code, if it knows it.
    pub thread: Option<Thread>,
    /// What it may do.
    pub mode: Mode,
    /// What was changed.
    pub edits: Arc<Mutex<Edits>>,
    /// Whether it is only to shorten the conversation.
    pub only_shortens: bool,
}

/// Answers a message. What comes through `more` meanwhile is said to it at once, and it reads that
/// before its next step.
pub fn run(errand: Errand, more: &Receiver<Message>, stop: &AtomicBool, tell: &Sender<Event>) {
    let heard = errand.thread.as_ref().and_then(|it| {
        // It is one that it was given and has read, or one before that.
        it.heard(errand.count, errand.messages.len())
    });
    let end = match go(&errand, heard.as_ref(), more, stop, tell) {
        // It keeps a conversation for some weeks only, and forgets what it has shortened.
        Err(Ending::Lost) => go(&errand, None, more, stop, tell),
        end => end,
    };
    let lost = || Trouble::new(Kind::Request, "Claude Code can't open this conversation");
    _ = tell.send(Event::Ended(end.map_err(|it| match it {
        Ending::Failed(why) => why,
        Ending::Lost => lost(),
    })));
}

/// Why there is no answer.
enum Ending {
    /// It doesn't know the conversation any more.
    Lost,
    Failed(Trouble),
}

impl From<Trouble> for Ending {
    fn from(why: Trouble) -> Ending {
        // It has only words for this.
        let is_lost = ["No conversation found", "No message found"];
        if is_lost.iter().any(|it| why.text.contains(it)) {
            Ending::Lost
        } else {
            Ending::Failed(why)
        }
    }
}

fn stopped() -> Trouble {
    Trouble::new(Kind::Stopped, "stopped")
}

fn go(
    errand: &Errand,
    heard: Option<&Heard>,
    more: &Receiver<Message>,
    stop: &AtomicBool,
    tell: &Sender<Event>,
) -> Result<End, Ending> {
    let failed = |why: String| Trouble::new(Kind::Request, why);
    let known = errand.folder.canonicalize();
    let folder =
        known.map_err(|why| failed(format!("can't open `{}`: {why}", errand.folder.display())))?;
    let unheard = &errand.messages[heard.map_or(0, |it| it.count).min(errand.messages.len())..];
    if errand.only_shortens && (heard.is_none() || !unheard.is_empty()) {
        let why = "Claude Code can only shorten what it has read. Send it a message first";
        return Err(failed(why.to_owned()).into());
    }
    let is_trusted = is_trusted(&folder);
    let mut system = super::instructions(&errand.game);
    if !is_trusted {
        system.extend(super::own_words(&folder));
    }
    let mut command = command(&errand.program, &folder);
    command.args(arguments(errand, heard, is_trusted));
    let mut line = Line::open(command)?;
    let hook = |id: &str| -> Value {
        let ids: Vec<Value> = vec![id.into()];
        vec![object([("matcher", ".*".into()), ("hookCallbackIds", ids.into())])].into()
    };
    let hooks = object([
        ("PreToolUse", hook(BEFORE_USE)),
        ("PostToolUse", hook(AFTER_USE)),
        ("PostToolUseFailure", hook(AFTER_USE)),
    ]);
    line.say(&greeting(vec![
        ("appendSystemPrompt".to_owned(), system.into()),
        ("hooks".to_owned(), hooks),
    ]));
    let mut working = Working {
        errand,
        tell,
        watch: Watch::new(&folder),
        game: folder,
        line,
        thread: String::new(),
        pending: VecDeque::new(),
        was_read: false,
        writing: Writing::default(),
        calls: Vec::new(),
        done: Vec::new(),
        own_words: None,
        used: Used::default(),
        model: String::new(),
        is_shortened: false,
        questions: VecDeque::new(),
        asked: None,
        stopping: None,
    };
    if errand.only_shortens {
        working.line.say(&said(vec![words("/compact")]));
    } else if unheard.is_empty() {
        // It has read everything, but something went wrong before it could answer.
        working.line.say(&said(vec![words("Continue.")]));
        working.pending.push_back(None);
    } else {
        working.send(unheard);
    }
    let end = working.follow(more, stop);
    working.settle();
    // It writes down what was said before it ends, and the next answer begins with that.
    working.line.close();
    let mut edits = lock(&errand.edits);
    working.watch.end_all(&mut edits);
    end
}

/// What is asked for before and after a tool is used.
const BEFORE_USE: &str = "before";
const AFTER_USE: &str = "after";

fn lock(edits: &Mutex<Edits>) -> MutexGuard<'_, Edits> {
    edits.lock().unwrap_or_else(|it| it.into_inner())
}

/// A message that is still being written.
#[derive(Default)]
struct Writing {
    /// What the message is known by.
    id: String,
    /// The last line of it.
    at: String,
    texts: Vec<String>,
    thoughts: Vec<String>,
    calls: Vec<Call>,
    /// What was written of the part that isn't whole yet.
    begun: String,
}

/// Something that somebody has to allow.
struct Question {
    /// What the answer is matched with.
    id: String,
    call: Call,
    given: Value,
}

struct Working<'a> {
    errand: &'a Errand,
    tell: &'a Sender<Event>,
    watch: Watch,
    game: PathBuf,
    line: Line,
    /// What it calls the conversation.
    thread: String,
    /// What it was sent and hasn't read yet. Only what came later is new to the app.
    pending: VecDeque<Option<Message>>,
    /// Whether it has read something since it was done the last time.
    was_read: bool,
    writing: Writing,
    /// The tools that are used now, and what has come of them.
    calls: Vec<Call>,
    done: Vec<Done>,
    /// What the program says itself, and no model.
    own_words: Option<(String, String)>,
    used: Used,
    /// The model that answers, by its full name.
    model: String,
    /// Whether a summary comes next.
    is_shortened: bool,
    questions: VecDeque<Question>,
    /// The question that is before somebody now.
    asked: Option<(Question, Receiver<bool>)>,
    /// Until when it may stop by itself.
    stopping: Option<Instant>,
}

impl Working<'_> {
    fn follow(&mut self, more: &Receiver<Message>, stop: &AtomicBool) -> Result<End, Ending> {
        loop {
            if stop.load(Ordering::Relaxed) && self.stopping.is_none() {
                self.halt();
            }
            if self.stopping.is_some_and(|until| Instant::now() > until) {
                return Err(stopped().into());
            }
            if self.stopping.is_none() {
                while let Ok(message) = more.try_recv() {
                    self.line.say(&said(content(&message)));
                    self.pending.push_back(Some(message));
                }
                self.ask();
            }
            let said = match self.line.hear() {
                Ok(said) => said,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) if self.stopping.is_some() => {
                    return Err(stopped().into());
                }
                Err(RecvTimeoutError::Disconnected) => return Err(self.line.complaint().into()),
            };
            if let Some(end) = self.take(&said)? {
                return Ok(end);
            }
        }
    }

    fn tell(&self, event: Event) {
        // Nobody hears it once the app has stopped this, and it stops soon.
        _ = self.tell.send(event);
    }

    /// Asks it to stop. It says so once it has.
    fn halt(&mut self) {
        self.stopping = Some(Instant::now() + PATIENCE);
        self.line.say(&object([
            ("type", "control_request".into()),
            ("request_id", "halt".into()),
            ("request", object([("subtype", "interrupt".into())])),
        ]));
        let asked = self.asked.take().map(|it| it.0);
        for it in asked.into_iter().chain(std::mem::take(&mut self.questions)) {
            self.refuse(&it.id, "The person has stopped this.");
        }
    }

    /// Sends what it doesn't know yet, of which the last message is to be answered.
    fn send(&mut self, unheard: &[Message]) {
        let Some((last, before)) = unheard.split_last() else { return };
        let mut parts = Vec::new();
        if !before.is_empty() {
            parts.push(words(&format!("{BEFORE}\n\n{}", told(before))));
        }
        match last {
            Message::User { .. } => parts.extend(content(last)),
            // Somebody wants it to try again after something went wrong.
            _ => {
                parts.clear();
                parts.push(words(&format!("{BEFORE}\n\n{}", told(unheard))));
                parts.push(words("Continue."));
            }
        }
        self.line.say(&said(parts));
        self.pending.push_back(None);
    }

    /// Notes how far the conversation is there.
    fn mark(&self, at: &str) {
        if !self.thread.is_empty() && !at.is_empty() {
            self.tell(Event::Heard { thread: self.thread.clone(), at: at.to_owned() });
        }
    }

    /// Follows what it says. Answers the end, if it is that.
    fn take(&mut self, said: &Value) -> Result<Option<End>, Ending> {
        let is_own = text(said, "parent_tool_use_id").is_none();
        match text(said, "type").unwrap_or_default() {
            "system" => self.take_system(said)?,
            "stream_event" if is_own => self.take_piece(said.get("event").unwrap_or(&Value::Null)),
            "assistant" if is_own => self.take_part(said),
            // Another one works for it. Only what came of that is a part of this conversation.
            "user" => self.take_user(said, is_own),
            "control_request" => self.take_request(said),
            "control_cancel_request" => {
                let id = text(said, "request_id").unwrap_or_default();
                self.questions.retain(|it| it.id != id);
                self.asked.take_if(|it| it.0.id == id);
            }
            "result" => return self.take_result(said),
            _ => {}
        }
        Ok(None)
    }

    fn take_system(&mut self, said: &Value) -> Result<(), Trouble> {
        match text(said, "subtype").unwrap_or_default() {
            "init" => {
                self.thread = text(said, "session_id").unwrap_or_default().to_owned();
                self.model = text(said, "model").unwrap_or_default().to_owned();
            }
            "api_retry" => {
                let number = |name: &str| said.get(name).and_then(Value::as_u64).unwrap_or(0);
                if number("error_status") == 401 && number("attempt") >= REFUSED {
                    return Err(Trouble::new(Kind::Key, NOT_IN));
                }
                let why = text(said, "error").unwrap_or("no answer").replace('_', " ");
                self.tell(Event::Piece(Piece::Again(Trouble::new(Kind::Busy, why))));
            }
            "compact_boundary" => {
                self.flush();
                self.is_shortened = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// Something that the model has just written.
    fn take_piece(&mut self, event: &Value) {
        let nothing = Value::Null;
        let of = |name: &str| event.get(name).unwrap_or(&nothing);
        match text(event, "type").unwrap_or_default() {
            "message_start" => {
                self.flush();
                let usage = of("message").get("usage").unwrap_or(&nothing);
                let count = |name: &str| usage.get(name).and_then(Value::as_u64).unwrap_or(0);
                let known = count("cache_read_input_tokens");
                let read = count("input_tokens") + known + count("cache_creation_input_tokens");
                self.used = Used { read, known, written: 0 };
            }
            "content_block_start" => {
                self.writing.begun.clear();
                let block = of("content_block");
                if text(block, "type") == Some("tool_use") {
                    let name = text(block, "name").unwrap_or_default();
                    let name = words::call("", name, &nothing, &self.game).name;
                    self.tell(Event::Piece(Piece::Call(name)));
                } else if text(block, "type") == Some("text") && !self.writing.texts.is_empty() {
                    self.tell(Event::Piece(Piece::Text("\n\n".to_owned())));
                }
            }
            "content_block_delta" => {
                let delta = of("delta");
                // Also a space matters here.
                let word = |name: &str| delta.get(name).and_then(Value::as_str).map(str::to_owned);
                if let Some(more) = word("text") {
                    self.writing.begun += &more;
                    self.tell(Event::Piece(Piece::Text(more)));
                } else if let Some(more) = word("thinking") {
                    self.tell(Event::Piece(Piece::Thought(more)));
                }
            }
            "message_delta" => {
                let written = of("usage").get("output_tokens").and_then(Value::as_u64);
                self.used.written = written.unwrap_or(self.used.written);
            }
            "message_stop" => self.flush(),
            _ => {}
        }
    }

    /// A part of a message that is whole. Each comes on a line of its own.
    fn take_part(&mut self, said: &Value) {
        let nothing = Value::Null;
        let message = said.get("message").unwrap_or(&nothing);
        let word = |of: &Value, name: &str| text(of, name).unwrap_or_default().to_owned();
        let (id, at) = (word(message, "id"), word(said, "uuid"));
        let parts = list(message, "content");
        if text(message, "model") == Some("<synthetic>") {
            let texts: Vec<&str> = parts.iter().filter_map(|it| text(it, "text")).collect();
            self.own_words = Some((texts.join("\n\n"), at));
            return;
        }
        if self.writing.id != id {
            self.flush();
        }
        let writing = &mut self.writing;
        (writing.id, writing.at) = (id, at);
        writing.begun.clear();
        for part in parts {
            match text(part, "type").unwrap_or_default() {
                "text" => writing.texts.push(word(part, "text")),
                "thinking" => writing.thoughts.push(word(part, "thinking")),
                "tool_use" => {
                    let given = part.get("input").unwrap_or(&nothing);
                    let (id, name) = (word(part, "id"), word(part, "name"));
                    writing.calls.push(words::call(&id, &name, given, &self.game));
                }
                _ => {}
            }
        }
    }

    /// Gives the app a message once it is whole.
    fn flush(&mut self) {
        let it = std::mem::take(&mut self.writing);
        let has_words = it.texts.iter().any(|it| !it.trim().is_empty());
        if !has_words && it.calls.is_empty() {
            return;
        }
        self.close_calls();
        self.tell(Event::Used(self.used));
        self.tell(Event::Message(Message::Model {
            text: it.texts.join("\n\n"),
            thoughts: it.thoughts.join("\n\n"),
            calls: it.calls.clone(),
            raw: None,
        }));
        self.mark(&it.at);
        // What was quick is there already.
        for done in &self.done {
            self.tell(Event::Done(done.clone()));
        }
        self.calls = it.calls;
        self.close_if_done("");
    }

    /// Gives the app what came of the tools, once that is known of all.
    fn close_if_done(&mut self, at: &str) {
        let is_done = |call: &Call| self.done.iter().any(|it| it.id == call.id);
        if !self.calls.is_empty() && self.calls.iter().all(is_done) {
            self.close_calls();
            self.mark(at);
        }
    }

    fn close_calls(&mut self) {
        let calls = std::mem::take(&mut self.calls);
        if calls.is_empty() {
            return;
        }
        let place = |it: &Done| calls.iter().position(|call| call.id == it.id);
        // Those of the next message may be there already.
        let all = std::mem::take(&mut self.done).into_iter();
        let (mut done, next): (Vec<Done>, Vec<Done>) = all.partition(|it| place(it).is_some());
        self.done = next;
        done.sort_by_key(place);
        self.tell(Event::Message(Message::Done(done)));
    }

    /// Nothing more comes. What there is belongs to the conversation.
    fn settle(&mut self) {
        let begun = std::mem::take(&mut self.writing.begun);
        if !begun.trim().is_empty() {
            self.writing.texts.push(begun);
        }
        self.flush();
        self.close_calls();
    }

    /// Something that the model is told: what came of a tool, or what somebody said.
    fn take_user(&mut self, said: &Value, is_own: bool) {
        let nothing = Value::Null;
        let at = text(said, "uuid").unwrap_or_default();
        let is = |name: &str| said.get(name).and_then(Value::as_bool).unwrap_or(false);
        let content = said.get("message").and_then(|it| it.get("content")).unwrap_or(&nothing);
        let parts = content.as_array().unwrap_or_default();
        for part in parts.iter().filter(|it| text(it, "type") == Some("tool_result")) {
            let id = text(part, "tool_use_id").unwrap_or_default();
            self.watch.end(id, &mut lock(&self.errand.edits));
            if is_own {
                self.take_done(id, part, at);
            }
        }
        if !is_own {
            return;
        }
        if self.is_shortened && !is("isReplay") {
            let summary = match content.as_str() {
                Some(summary) => bare(summary),
                None => bare(&parts.iter().filter_map(|it| text(it, "text")).collect::<String>()),
            };
            if !summary.is_empty() {
                self.is_shortened = false;
                let context = format!("{SHORTENED}\n\n{summary}");
                let (text, pictures) = (String::new(), Vec::new());
                self.tell(Event::Shortened(Message::User { text, context, pictures }));
                self.mark(at);
            }
        } else if is("isReplay") {
            self.read_next(at);
        } else if self.stopping.is_some() && parts.iter().any(|it| text(it, "text").is_some()) {
            // It notes that it was stopped, and goes on from there.
            self.settle();
            self.mark(at);
        }
    }

    /// It has read the next of what it was sent.
    fn read_next(&mut self, at: &str) {
        let Some(next) = self.pending.pop_front() else { return };
        self.was_read = true;
        if let Some(message) = next {
            self.settle();
            self.tell(Event::Message(message));
        }
        self.mark(at);
    }

    fn take_done(&mut self, id: &str, said: &Value, at: &str) {
        if self.done.iter().any(|it| it.id == id) {
            return;
        }
        let of = |all: &[Call]| all.iter().find(|it| it.id == id).map(|it| it.name.clone());
        let is_told = self.calls.iter().any(|it| it.id == id);
        let name = of(&self.calls).or_else(|| of(&self.writing.calls)).unwrap_or_default();
        let nothing = Value::Null;
        let content = said.get("content").unwrap_or(&nothing);
        let parts = content.as_array().unwrap_or_default();
        let texts: Vec<&str> = match content.as_str() {
            Some(said) => vec![said],
            None => parts.iter().filter_map(|it| text(it, "text")).collect(),
        };
        let pictures = parts.iter().filter_map(|it| {
            let source = it.get("source")?;
            let mime = text(source, "media_type")?.to_owned();
            Some(Picture { mime, data: base64::decode(text(source, "data")?)? })
        });
        let done = Done {
            id: id.to_owned(),
            name,
            text: bare(&texts.join("\n\n")),
            pictures: pictures.collect(),
            is_error: said.get("is_error").and_then(Value::as_bool).unwrap_or(false),
        };
        if is_told {
            self.tell(Event::Done(done.clone()));
        }
        self.done.push(done);
        self.close_if_done(at);
    }

    /// It wants to know something from the app.
    fn take_request(&mut self, said: &Value) {
        let nothing = Value::Null;
        let id = text(said, "request_id").unwrap_or_default().to_owned();
        let request = said.get("request").unwrap_or(&nothing);
        match text(request, "subtype").unwrap_or_default() {
            "hook_callback" => {
                let about = request.get("input").unwrap_or(&nothing);
                let answer = match text(request, "callback_id") {
                    Some(BEFORE_USE) => self.before(about),
                    _ => {
                        let id = text(about, "tool_use_id").unwrap_or_default();
                        self.watch.end(id, &mut lock(&self.errand.edits));
                        None
                    }
                };
                self.answer(&id, answer.unwrap_or_else(|| object([])));
            }
            "can_use_tool" => {
                let given = request.get("input").cloned().unwrap_or(Value::Null);
                let name = text(request, "tool_name").unwrap_or_default();
                let of = text(request, "tool_use_id").unwrap_or_default();
                let call = words::call(of, name, &given, &self.game);
                let question = Question { id, call, given };
                match self.may(name, &question.call) {
                    May::Yes => self.allow(&question),
                    May::No(why) => self.refuse(&question.id, &why),
                    May::Ask => self.questions.push_back(question),
                }
            }
            _ => {
                let why = "Lumen Studio doesn't know this request";
                self.line.say(&object([
                    ("type", "control_response".into()),
                    (
                        "response",
                        object([
                            ("subtype", "error".into()),
                            ("request_id", id.into()),
                            ("error", why.into()),
                        ]),
                    ),
                ]));
            }
        }
    }

    /// A tool is about to be used. Keeps what it may change, and says no if it must not.
    fn before(&mut self, about: &Value) -> Option<Value> {
        let id = text(about, "tool_use_id").unwrap_or_default();
        let name = text(about, "tool_name").unwrap_or_default();
        let nothing = Value::Null;
        let given = about.get("tool_input").unwrap_or(&nothing);
        let call = words::call(id, name, given, &self.game);
        if changes(&call) && self.errand.mode != Mode::Agent {
            let no = object([
                ("hookEventName", "PreToolUse".into()),
                ("permissionDecision", "deny".into()),
                ("permissionDecisionReason", only_reads(self.errand.mode).into()),
            ]);
            return Some(object([("hookSpecificOutput", no)]));
        }
        if changes(&call) {
            if let Some(path) = words::file(&call, &self.game) {
                let before = fs::read(self.game.join(&path)).ok();
                lock(&self.errand.edits).note(&path, before);
            }
        } else if call.name == "run_command" {
            self.watch.begin(id);
        }
        self.tell(Event::Using(call));
        None
    }

    /// Whether it may do something that it asks for.
    fn may(&self, name: &str, call: &Call) -> May {
        let is_agent = self.errand.mode == Mode::Agent;
        let tool = words::own(name).and_then(crate::hands::tool);
        let only_reads_it =
            tool.map_or_else(|| crate::hands::only_reads(&call.name), |it| it.only_reads);
        match (tool, is_agent) {
            (Some(_), _) if only_reads_it => May::Yes,
            (Some(_), true) if crate::hands::needs_leave(&call.name) => May::Ask,
            (Some(_), true) => May::Yes,
            // Each change to a file of the game can be undone, but nothing else.
            (None, true) if changes(call) && words::file(call, &self.game).is_some() => May::Yes,
            (None, true) => May::Ask,
            (None, false) if only_reads_it => May::Ask,
            (_, false) => May::No(only_reads(self.errand.mode)),
        }
    }

    /// Asks the next question, if none is asked, and looks for the answer.
    fn ask(&mut self) {
        if let Some((question, answer)) = self.asked.take() {
            match answer.try_recv() {
                Ok(true) => {
                    // Somebody may have changed files until now, which the command didn't.
                    self.watch.renew(&question.call.id);
                    self.allow(&question);
                    self.tell(Event::Using(question.call));
                }
                Ok(false) => {
                    let why = "The person doesn't want this. Go on without it, or ask them why.";
                    self.refuse(&question.id, why);
                }
                Err(TryRecvError::Disconnected) => {
                    self.refuse(&question.id, "Nobody has answered.");
                }
                Err(TryRecvError::Empty) => self.asked = Some((question, answer)),
            }
        }
        if self.asked.is_none()
            && let Some(question) = self.questions.pop_front()
        {
            let (tell, answer) = channel();
            self.tell(Event::Leave(question.call.clone(), tell));
            self.asked = Some((question, answer));
        }
    }

    fn allow(&mut self, question: &Question) {
        let yes = object([("behavior", "allow".into()), ("updatedInput", question.given.clone())]);
        self.answer(&question.id, yes);
    }

    fn refuse(&mut self, id: &str, why: &str) {
        self.answer(id, object([("behavior", "deny".into()), ("message", why.into())]));
    }

    fn answer(&mut self, id: &str, answer: Value) {
        self.line.say(&object([
            ("type", "control_response".into()),
            (
                "response",
                object([
                    ("subtype", "success".into()),
                    ("request_id", id.into()),
                    ("response", answer),
                ]),
            ),
        ]));
    }

    /// It has said everything, or can't go on.
    fn take_result(&mut self, said: &Value) -> Result<Option<End>, Ending> {
        self.settle();
        if self.stopping.is_some() {
            return Err(stopped().into());
        }
        let own_words = self.own_words.take();
        if let Some(why) = trouble(said, own_words.as_ref().map(|it| it.0.as_str())) {
            return Err(why.into());
        }
        // Its own commands, such as `/cost`, are answered without a model.
        let at = own_words.as_ref().map(|it| it.1.clone()).unwrap_or_default();
        if !std::mem::take(&mut self.was_read) {
            self.read_next(&at);
            self.was_read = false;
        }
        if let Some((text, at)) = own_words.filter(|_| !self.errand.only_shortens) {
            let (text, thoughts) = (bare(&text), String::new());
            self.tell(Event::Message(Message::Model {
                text,
                thoughts,
                calls: Vec::new(),
                raw: None,
            }));
            self.mark(&at);
        }
        let uses = said.get("modelUsage");
        let own = uses.and_then(|it| it.get(&self.model));
        if let Some(room) = own.and_then(|it| it.get("contextWindow")).and_then(Value::as_u64) {
            self.tell(Event::Room(room));
        }
        let is_cut = text(said, "subtype") == Some("error_max_turns");
        // What came just now is answered next.
        Ok(self.pending.is_empty().then_some(if is_cut { End::Paused } else { End::Done }))
    }
}

enum May {
    Yes,
    No(String),
    Ask,
}

/// Whether a tool writes the file that it is given.
fn changes(call: &Call) -> bool {
    matches!(
        &*call.name,
        "edit_file" | "write_file" | "format_code" | "write_sprite" | "write_resource"
    )
}

fn only_reads(mode: Mode) -> String {
    format!(
        "This can't be done in the mode `{}`, in which nothing is changed. Say what you would do; \
         the person can choose `Agent` to have it done",
        mode.title()
    )
}

/// Why it couldn't answer, if it couldn't.
fn trouble(said: &Value, own_words: Option<&str>) -> Option<Trouble> {
    let is_error = said.get("is_error").and_then(Value::as_bool).unwrap_or(false);
    if !is_error || text(said, "subtype") == Some("error_max_turns") {
        return None;
    }
    let errors: Vec<&str> = list(said, "errors").iter().filter_map(Value::as_str).collect();
    let errors = errors.join("\n");
    let told = own_words.or(text(said, "result")).unwrap_or(&errors).trim().to_owned();
    let status = said.get("api_error_status").and_then(Value::as_u64).unwrap_or(0);
    let has = |words: &[&str]| words.iter().any(|it| told.contains(it));
    let kind = if has(&["/login", "Invalid API key", "Not logged in"]) || status == 401 {
        return Some(Trouble::new(Kind::Key, NOT_IN));
    } else if has(&["rompt is too long"]) || status == 413 {
        Kind::TooLong
    } else if status == 429 || has(&["limit reached", "hit your limit"]) {
        Kind::Limit
    } else if status >= 500 {
        Kind::Busy
    } else {
        Kind::Request
    };
    let told = if told.is_empty() { "Claude Code couldn't answer".to_owned() } else { told };
    Some(Trouble::new(kind, told))
}

fn words(said: &str) -> Value {
    object([("type", "text".into()), ("text", said.into())])
}

/// A message as it is sent.
fn said(content: Vec<Value>) -> Value {
    object([
        ("type", "user".into()),
        ("message", object([("role", "user".into()), ("content", content.into())])),
        ("parent_tool_use_id", Value::Null),
        ("session_id", "".into()),
    ])
}

/// What somebody wrote. The words are the last, as they may be a command of Claude Code.
fn content(message: &Message) -> Vec<Value> {
    let Message::User { text, context, pictures } = message else { return Vec::new() };
    let pictures = pictures.iter().map(|it| {
        let source = object([
            ("type", "base64".into()),
            ("media_type", it.mime.as_str().into()),
            ("data", base64::encode(&it.data).into()),
        ]);
        object([("type", "image".into()), ("source", source)])
    });
    let texts = [context, text].into_iter().filter(|it| !it.trim().is_empty());
    pictures.chain(texts.map(|it| words(it))).collect()
}

/// What was said elsewhere, to be read. The last of it matters most.
fn told(messages: &[Message]) -> String {
    let short = |said: &str| match said.char_indices().nth(SAID) {
        Some((at, _)) => format!("{} (…)", &said[..at]),
        None => said.to_owned(),
    };
    let one = |message: &Message| match message {
        Message::User { text, context, .. } if context.starts_with("The conversation until") => {
            format!("{context}\n{text}")
        }
        Message::User { text, .. } => format!("The person: {text}"),
        Message::Model { text, calls, .. } => {
            let mut said = format!("The assistant: {}", text.trim());
            for call in calls {
                let given = call.given.as_ref().ok().and_then(|it| rune_json::to_string(it).ok());
                said += &format!("\n[{} {}]", call.name, short(&given.unwrap_or_default()));
            }
            said
        }
        Message::Done(all) => {
            let all: Vec<String> =
                all.iter().map(|it| format!("[{} said: {}]", it.name, short(&it.text))).collect();
            all.join("\n")
        }
    };
    let mut all = Vec::new();
    let mut length = 0;
    for said in messages.iter().rev().map(one) {
        length += said.len();
        if length > TOLD && !all.is_empty() {
            all.push("(What was before that was left out.)".to_owned());
            break;
        }
        all.push(said);
    }
    all.reverse();
    all.join("\n\n")
}
