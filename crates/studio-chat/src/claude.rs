//! Talks to Claude Code, which is a program of its own that somebody has on their computer.
//!
//! It isn't a provider like the others: it has its own login, its own tools and its own way to
//! work, and nothing of that is changed or looked at here. It is started as it is, in the folder
//! of the game, and gets the tools of Lumen as an MCP server. What it does is told with the same
//! [`Event`](crate::agent::Event)s as [`agent::run`](crate::agent::run) tells them, so the chat
//! shows it like any other model, and every change to a file can be undone.
//!
//! It is spoken to with a line of JSON for each message, as its Agent SDK does it.

mod watch;
mod words;
mod work;

pub use work::{Errand, run};

use crate::net::{Kind, Trouble};
use crate::provider::Model;
use lumen_tools::values::{list, object, text};
use rune_json::Value;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// What it is known by among the providers.
pub const ID: &str = "claude-code";
/// The model that it has when none is chosen.
const DEFAULT: &str = "default";
/// How long it may take to say who is signed in and which models there are.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long it may take to end once nobody has anything to say any more.
const FAREWELL: Duration = Duration::from_secs(3);
/// How often it is looked whether somebody wants it to stop.
const TICK: Duration = Duration::from_millis(40);
/// How much is kept of what it complains about.
const COMPLAINTS: usize = 4_000;

/// Where it usually is, from the folder of the user. An app that was opened in the Finder isn't
/// told the `PATH` of a terminal, so that alone wouldn't find it.
const USUAL: [&str; 7] = [
    ".local/bin",
    ".claude/local",
    ".npm-global/bin",
    ".bun/bin",
    ".volta/bin",
    ".local/share/pnpm",
    "AppData/Roaming/npm",
];
/// The same for all users.
const SHARED: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// How to get it.
const NOT_THERE: &str = "can't find Claude Code on this computer. Get it at claude.com/claude-code, \
                         or say where the program is";
/// What helps when nobody is signed in. It has its own page for that, and nobody else may ask.
const NOT_IN: &str =
    "Claude Code isn't signed in. Run `claude auth login` in a terminal, and try again";

fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|it| !it.as_os_str().is_empty())
}

/// The folders in which it may be, the likeliest first.
fn folders() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut all: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if let Some(home) = home() {
        all.extend(USUAL.iter().map(|it| home.join(it)));
        // Each version of Node has programs of its own there, and the newest is the last.
        let versions = std::fs::read_dir(home.join(".nvm/versions/node")).into_iter().flatten();
        let mut versions: Vec<PathBuf> = versions.flatten().map(|it| it.path()).collect();
        versions.sort();
        all.extend(versions.into_iter().rev().map(|it| it.join("bin")));
    }
    all.extend(SHARED.iter().map(PathBuf::from));
    all
}

/// Looks for the program.
pub fn find() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let all = folders();
    let mut all = all.iter().filter(|it| it.is_absolute());
    all.find_map(|folder| names.iter().map(|it| folder.join(it)).find(|it| it.is_file()))
}

/// The program that is meant: the one that somebody named, or the one that is found.
pub fn program(named: &str) -> Result<PathBuf, Trouble> {
    let lost = |why: String| Trouble::new(Kind::Request, why);
    match named.trim() {
        "" => find().ok_or_else(|| lost(NOT_THERE.to_owned())),
        named => {
            let path = match (named.strip_prefix("~/"), home()) {
                (Some(rest), Some(home)) => home.join(rest),
                _ => PathBuf::from(named),
            };
            let is_there = path.is_file();
            is_there.then_some(path).ok_or_else(|| lost(format!("there is no program `{named}`")))
        }
    }
}

/// A path as other programs know it. Windows writes one in a way that many can't read.
fn plain(path: &Path) -> PathBuf {
    let written = path.to_string_lossy();
    match written.strip_prefix(r"\\?\") {
        Some(rest) if cfg!(windows) && !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_owned(),
    }
}

/// The program, ready to be started in a folder.
fn command(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    // Some of them are programs for Node, which has to be found as well.
    let mut path: Vec<PathBuf> = program.parent().map(Path::to_owned).into_iter().collect();
    path.extend(folders());
    let mut seen = std::collections::HashSet::new();
    path.retain(|it| seen.insert(it.clone()));
    if let Ok(path) = std::env::join_paths(path) {
        command.env("PATH", path);
    }
    command
        .current_dir(plain(folder))
        // Somebody may have started this app from Claude Code, but it isn't a part of that.
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT")
        // An answer has an end here, and what still ran after it would be lost.
        .env("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    studio_core::hide_terminal(&mut command);
    command
}

/// Claude Code while it runs. It ends with this.
struct Line {
    child: Child,
    /// What is said to it, until nothing more is.
    to: Option<ChildStdin>,
    /// What it says, one object after the other.
    heard: Receiver<Value>,
    complaints: Arc<Mutex<String>>,
    /// The thread that reads those, which can still be at it when the program has ended.
    listens: JoinHandle<Option<()>>,
}

impl Line {
    fn open(mut command: Command) -> Result<Line, Trouble> {
        let failed = |why| Trouble::new(Kind::Request, format!("can't start Claude Code: {why}"));
        let mut child = command.spawn().map_err(failed)?;
        let (to, out, err) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (tell, heard) = channel();
        thread::spawn(move || {
            let mut lines = BufReader::new(out?);
            let mut line = Vec::new();
            while lines.read_until(b'\n', &mut line).ok()? > 0 {
                // What isn't JSON wasn't meant for us.
                if let Ok(said) = rune_json::parse_owned(&String::from_utf8_lossy(&line)) {
                    tell.send(said).ok()?;
                }
                line.clear();
            }
            Some(())
        });
        let complaints = Arc::new(Mutex::new(String::new()));
        let kept = Arc::clone(&complaints);
        let listens = thread::spawn(move || {
            let (mut err, mut bytes) = (err?, [0; 1024]);
            while let Some(count) = err.read(&mut bytes).ok().filter(|it| *it > 0) {
                let mut kept = kept.lock().ok()?;
                if kept.len() < COMPLAINTS {
                    kept.push_str(&String::from_utf8_lossy(&bytes[..count]));
                }
            }
            Some(())
        });
        Ok(Line { child, to, heard, complaints, listens })
    }

    fn say(&mut self, what: &Value) {
        let Ok(mut line) = rune_json::to_string(what) else { return };
        line.push('\n');
        // If it has ended, that is heard from it soon.
        if let Some(to) = &mut self.to {
            _ = to.write_all(line.as_bytes()).and_then(|()| to.flush());
        }
    }

    /// The next thing that it says, if there is one within a moment.
    fn hear(&self) -> Result<Value, RecvTimeoutError> {
        self.heard.recv_timeout(TICK)
    }

    /// Lets it write down what it has to, and end.
    fn close(&mut self) {
        self.to = None;
        let until = Instant::now() + FAREWELL;
        while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
            // It can't end as long as nobody hears what it says.
            _ = self.hear();
        }
    }

    /// Why it ended without having said so.
    fn complaint(&mut self) -> Trouble {
        self.close();
        // What it has started itself can go on and keep that open, so this has an end.
        let until = Instant::now() + FAREWELL;
        while Instant::now() < until && !self.listens.is_finished() {
            thread::sleep(Duration::from_millis(5));
        }
        let said = self.complaints.lock().map(|it| it.trim().to_owned()).unwrap_or_default();
        let why = match said.lines().next() {
            Some(line) if line.contains("unknown option") => {
                "this Claude Code is too old. Run `claude update` in a terminal".to_owned()
            }
            Some(line) => format!("Claude Code has stopped: {line}"),
            None => "Claude Code has stopped without a reason".to_owned(),
        };
        Trouble::new(Kind::Request, why)
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        // It can only fail if it has ended by itself.
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

/// What begins to speak to it. It answers with its models and its commands.
fn greeting(more: Vec<(String, Value)>) -> Value {
    let mut request = vec![("subtype".to_owned(), "initialize".into())];
    request.extend(more);
    object([
        ("type", "control_request".into()),
        ("request_id", HELLO.into()),
        ("request", request.into()),
    ])
}

/// What the answer to the greeting is known by.
const HELLO: &str = "hello";

/// What it says to the greeting, if this is that.
fn greeted(said: &Value) -> Option<&Value> {
    let answer = said.get("response").filter(|_| text(said, "type") == Some("control_response"))?;
    let is_it = text(answer, "request_id") == Some(HELLO);
    answer.get("response").filter(|_| is_it)
}

/// Who somebody is for Claude Code, and which models they have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Met {
    /// The account, or whatever else is used in its place.
    pub account: String,
    /// The models.
    pub models: Vec<Model>,
}

/// Asks the program whether somebody is signed in, and for its models. That costs nothing, as no
/// model is asked for anything.
pub fn meet(program: &Path, stop: &AtomicBool) -> Result<Met, Trouble> {
    let folder = home().unwrap_or_else(std::env::temp_dir);
    let account = signed_in(program, &folder, stop)?;
    let mut command = command(program, &folder);
    command.args(SPEAKS).args(["--setting-sources", "user", "--strict-mcp-config"]);
    let mut line = Line::open(command)?;
    line.say(&greeting(Vec::new()));
    let until = Instant::now() + PATIENCE;
    loop {
        match line.hear() {
            Ok(said) => {
                if let Some(answer) = greeted(&said) {
                    let models = models(answer);
                    line.close();
                    return Ok(Met { account, models });
                }
            }
            Err(RecvTimeoutError::Timeout) => wait(until, stop)?,
            Err(RecvTimeoutError::Disconnected) => return Err(line.complaint()),
        }
    }
}

fn wait(until: Instant, stop: &AtomicBool) -> Result<(), Trouble> {
    if stop.load(Ordering::Relaxed) {
        return Err(Trouble::new(Kind::Stopped, "stopped"));
    }
    if Instant::now() > until {
        return Err(Trouble::new(Kind::Request, "Claude Code doesn't answer"));
    }
    Ok(())
}

/// The account that is signed in, as the program itself tells it.
fn signed_in(program: &Path, folder: &Path, stop: &AtomicBool) -> Result<String, Trouble> {
    let mut command = command(program, folder);
    command.args(["auth", "status"]).stdin(Stdio::null()).stderr(Stdio::null());
    let failed = |why| Trouble::new(Kind::Request, format!("can't start Claude Code: {why}"));
    let mut child = command.spawn().map_err(failed)?;
    let out = child.stdout.take();
    let read = thread::spawn(move || {
        let mut said = String::new();
        out.map(|mut it| it.read_to_string(&mut said));
        said
    });
    let until = Instant::now() + PATIENCE;
    while matches!(child.try_wait(), Ok(None)) {
        if let Err(why) = wait(until, stop) {
            _ = child.kill();
            _ = child.wait();
            return Err(why);
        }
        thread::sleep(TICK);
    }
    let said = rune_json::parse_owned(&read.join().unwrap_or_default()).unwrap_or(Value::Null);
    match said.get("loggedIn").and_then(Value::as_bool) {
        Some(false) => Err(Trouble::new(Kind::Key, NOT_IN)),
        // One that doesn't know the question tells it with the first message.
        None => Ok(String::new()),
        Some(true) => Ok(match (text(&said, "email"), text(&said, "authMethod")) {
            (Some(email), _) => email.to_owned(),
            (None, Some("api_key" | "api_key_helper")) => "API key".to_owned(),
            (None, Some("third_party")) => "Cloud provider".to_owned(),
            _ => String::new(),
        }),
    }
}

fn models(from: &Value) -> Vec<Model> {
    let mut all: Vec<Model> = list(from, "models")
        .iter()
        .filter_map(|it| {
            let mut model = Model::named(text(it, "value")?);
            if let Some(name) = text(it, "displayName") {
                name.clone_into(&mut model.name);
            }
            let efforts = list(it, "supportedEffortLevels").iter();
            model.efforts = efforts.filter_map(|it| it.as_str().map(str::to_owned)).collect();
            Some(model)
        })
        .collect();
    if all.is_empty() {
        all.push(Model { name: "Default".to_owned(), ..Model::named(DEFAULT) });
    }
    all
}

/// How every one is started that messages are sent to.
const SPEAKS: [&str; 6] =
    ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];

/// Whether somebody has told Claude Code that they trust a folder. Only then what is in it may say
/// what runs on this computer: a game can come from anywhere, and without a terminal Claude Code
/// starts what its settings name without asking.
fn is_trusted(folder: &Path) -> bool {
    let own = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(home);
    let file = own.and_then(|it| std::fs::read_to_string(it.join(".claude.json")).ok());
    let Some(known) = file.and_then(|it| rune_json::parse_owned(&it).ok()) else { return false };
    let folder = plain(folder);
    // It asks about the whole repository, if there is one.
    let place = folder.ancestors().find(|it| it.join(".git").exists()).unwrap_or(&folder);
    let place = place.to_string_lossy();
    let of = |name: &str| known.get("projects")?.get(name)?.get("hasTrustDialogAccepted");
    let found = of(&place).or_else(|| of(&place.replace('\\', "/")));
    found.and_then(Value::as_bool).unwrap_or(false)
}

/// What the game says of itself. Claude Code reads that by itself in a folder that is trusted.
fn own_words(folder: &Path) -> Option<String> {
    let mut all = ["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"].into_iter();
    all.find_map(|it| {
        let said = std::fs::read_to_string(folder.join(it)).ok()?;
        (!said.trim().is_empty())
            .then(|| format!("\n\nThe game has instructions of its own, in its `{it}`:\n\n{said}"))
    })
}

/// What it has to know besides all that it knows already.
fn instructions(game: &str) -> String {
    format!(
        "You are used from the chat of Lumen Studio, the editor of the game engine Lumen, and not \
         from a terminal. You work with a person on their game `{game}`, which is open in the \
         editor and is the folder you are in. The MCP server `lumen` has the tools of the engine, \
         for this game.\n\n{}\n\n\
         The person sees each of your changes in the editor, and can keep or undo it. Keep to the \
         style of the files that are there. Programs are indented by two spaces unless the game \
         does it differently. A game that is played with `play_game` isn't the one that the person \
         may have open.\n\n\
         Each message tells the mode that the person has chosen, and may tell what they have open. \
         That is only there to understand what they mean. If you have a question, ask it in your \
         answer.\n\n\
         Answer in Markdown and in the language of the person. Be short: say what you did and what \
         they should know, not each step.",
        lumen_tools::ADVICE
    )
}

/// The command that offers the tools of Lumen, as Claude Code reads it.
fn server(tools: &[String]) -> String {
    let command = tools.first().map(String::as_str).unwrap_or_default();
    let more: Vec<Value> = tools.iter().skip(1).map(|it| it.as_str().into()).collect();
    let lumen = object([
        ("type", "stdio".into()),
        ("command", command.into()),
        ("args", more.into()),
        // They are what it is here for, so it needn't look for them first.
        ("alwaysLoad", true.into()),
    ]);
    let all = object([("mcpServers", object([(SERVER, lumen)]))]);
    rune_json::to_string(&all).unwrap_or_default()
}

/// What Claude Code calls the tools of Lumen.
const SERVER: &str = "lumen";

/// What it is started with for a conversation.
fn arguments(errand: &Errand, thread: Option<&Heard>, is_trusted: bool) -> Vec<OsString> {
    let mut all: Vec<OsString> = SPEAKS.iter().map(OsString::from).collect();
    let mut add = |name: &str, value: &str| all.extend([name.into(), value.into()]);
    add("--permission-mode", "default");
    add("--permission-prompt-tool", "stdio");
    add("--mcp-config", &server(&errand.tools));
    add("--disallowedTools", &work::WITHOUT.join(","));
    if errand.model != DEFAULT {
        add("--model", &errand.model);
    }
    if let Some(effort) = &errand.effort {
        add("--effort", effort);
    }
    if !is_trusted {
        add("--setting-sources", "user");
    }
    if let Some(thread) = thread {
        add("--resume", &thread.id);
        if let Some(at) = &thread.at {
            add("--resume-session-at", at);
        }
    }
    all.extend(["--include-partial-messages".into(), "--replay-user-messages".into()]);
    all
}

/// Where a conversation goes on that Claude Code keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// What it calls the conversation.
    pub id: String,
    /// The last message that still counts, if some after it don't.
    pub at: Option<String>,
    /// How many of the messages it is given it has heard already.
    pub count: usize,
}

/// The same conversation as Claude Code keeps it, which is only good for itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thread {
    /// What it is known by there.
    pub id: String,
    /// How many messages there were here when it had written which one there.
    marks: Vec<(usize, String)>,
    /// Whether it goes on from the last mark, and not from where it ended.
    is_back: bool,
}

impl Thread {
    /// Notes how far it is.
    pub fn mark(&mut self, id: String, count: usize, at: String) {
        if self.id != id {
            (self.id, self.marks) = (id, Vec::new());
        }
        self.is_back = false;
        self.marks.push((count, at));
    }

    /// Goes back to when there were only so many messages here.
    pub fn go_back(&mut self, count: usize) {
        self.marks.retain(|it| it.0 <= count);
        self.is_back = true;
    }

    /// Where it goes on, if so many messages of all of them are given to it. Nothing if it has to
    /// begin anew.
    pub fn heard(&self, all: usize, given: usize) -> Option<Heard> {
        let (count, at) = self.marks.last()?;
        let left = all.checked_sub(*count)?;
        Some(Heard {
            id: self.id.clone(),
            at: self.is_back.then(|| at.clone()),
            count: given.checked_sub(left)?,
        })
    }

    /// The thread to be kept in a file.
    pub fn to_json(&self) -> Value {
        let marks = self.marks.iter();
        let marks: Vec<Value> = marks
            .map(|(count, at)| object([("count", (*count).into()), ("at", at.as_str().into())]))
            .collect();
        object([
            ("id", self.id.as_str().into()),
            ("marks", marks.into()),
            ("back", self.is_back.into()),
        ])
    }

    /// Reads one from a file.
    pub fn of_json(from: &Value) -> Option<Thread> {
        let marks = list(from, "marks").iter().filter_map(|it| {
            let count = usize::try_from(it.get("count").and_then(Value::as_u64)?).ok()?;
            Some((count, text(it, "at")?.to_owned()))
        });
        Some(Thread {
            id: text(from, "id")?.to_owned(),
            marks: marks.collect(),
            is_back: from.get("back").and_then(Value::as_bool).unwrap_or(false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_goes_on_and_back() {
        let mut thread = Thread::default();
        assert_eq!(thread.heard(1, 1), None);
        thread.mark("a".into(), 2, "m2".into());
        thread.mark("a".into(), 4, "m4".into());
        assert_eq!(Thread::of_json(&thread.to_json()), Some(thread.clone()));

        // There is a fifth message, and it has heard four.
        let heard = |count, at: Option<&str>| {
            Some(Heard { id: "a".into(), at: at.map(str::to_owned), count })
        };
        assert_eq!(thread.heard(5, 5), heard(4, None));
        // Two of them are only given as a summary.
        assert_eq!(thread.heard(5, 4), heard(3, None));

        thread.go_back(3);
        assert_eq!(thread.heard(3, 3), heard(2, Some("m2")));
        assert_eq!(Thread::of_json(&thread.to_json()), Some(thread.clone()));
        thread.mark("a".into(), 4, "m5".into());
        assert_eq!(thread.heard(5, 5), heard(4, None));
        thread.go_back(0);
        assert_eq!(thread.heard(1, 1), None);
        // It began anew, where the old marks mean nothing.
        thread.mark("b".into(), 2, "n2".into());
        assert_eq!(thread.heard(2, 2).unwrap().id, "b");
    }
}
