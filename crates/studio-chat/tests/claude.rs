//! Talks to a Claude Code that isn't one: `claude.sh` says what a test wants to hear, in the words
//! that the real one uses.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use studio_chat::agent::{End, Event};
use studio_chat::claude::{Errand, Thread, meet, program, run};
use studio_chat::hands::Edits;
use studio_chat::{Conversation, Kind, Message, Mode, Trouble};

const PROGRAM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/claude.sh");

/// It has begun, in the conversation `s1`.
const INIT: &str =
    r#"< {"type":"system","subtype":"init","session_id":"s1","model":"claude-large"}"#;
/// It has done everything.
const DONE: &str = r#"< {"type":"result","subtype":"success","is_error":false,"result":"","modelUsage":{"claude-large":{"contextWindow":200000}}}"#;

/// It has read a message.
fn read(at: &str) -> String {
    format!(
        r#"< {{"type":"user","isReplay":true,"uuid":"{at}","message":{{"role":"user","content":[]}}}}"#
    )
}

/// It says something, in one piece and then as a whole.
fn says(id: &str, text: &str) -> String {
    let event = |it: &str| format!(r#"< {{"type":"stream_event","event":{it}}}"#);
    let usage = r#"{"input_tokens":10,"cache_read_input_tokens":90}"#;
    [
        event(&format!(r#"{{"type":"message_start","message":{{"usage":{usage}}}}}"#)),
        event(&format!(
            r#"{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{text}"}}}}"#
        )),
        part(id, &format!(r#"{{"type":"text","text":"{text}"}}"#)),
        event(r#"{"type":"message_delta","usage":{"output_tokens":7}}"#),
        event(r#"{"type":"message_stop"}"#),
    ]
    .join("\n")
}

/// A part of a message.
fn part(id: &str, content: &str) -> String {
    format!(
        r#"< {{"type":"assistant","uuid":"at-{id}","message":{{"id":"{id}","content":[{content}]}}}}"#
    )
}

/// It wants to use a tool, whose call has the same number as the message.
fn uses(id: &str, name: &str, given: &str) -> String {
    let call = format!(r#"{{"type":"tool_use","id":"{id}","name":"{name}","input":{given}}}"#);
    format!(
        "{}\n{}",
        part(id, &call),
        r#"< {"type":"stream_event","event":{"type":"message_stop"}}"#
    )
}

/// It tells that it is about to use it, and waits for the answer.
fn begins(id: &str, name: &str, given: &str) -> String {
    let input = format!(r#"{{"tool_name":"{name}","tool_input":{given},"tool_use_id":"{id}"}}"#);
    let request =
        format!(r#"{{"subtype":"hook_callback","callback_id":"before","input":{input}}}"#);
    format!(
        "< {{\"type\":\"control_request\",\"request_id\":\"b-{id}\",\"request\":{request}}}\n> b-{id}"
    )
}

/// It asks whether it may, and waits for the answer.
fn asks(id: &str, name: &str, given: &str) -> String {
    let request = format!(
        r#"{{"subtype":"can_use_tool","tool_name":"{name}","input":{given},"tool_use_id":"{id}"}}"#
    );
    format!(
        "< {{\"type\":\"control_request\",\"request_id\":\"q-{id}\",\"request\":{request}}}\n> q-{id}"
    )
}

/// What came of it.
fn done(id: &str, text: &str) -> String {
    let result = format!(r#"{{"type":"tool_result","tool_use_id":"{id}","content":"{text}"}}"#);
    format!(r#"< {{"type":"user","uuid":"done-{id}","message":{{"content":[{result}]}}}}"#)
}

/// A game, and somebody who talks about it.
struct Game {
    folder: PathBuf,
    talk: Conversation,
    thread: Option<Thread>,
    edits: Arc<Mutex<Edits>>,
    mode: Mode,
    starts: usize,
}

impl Game {
    fn new(name: &str) -> Game {
        let folder = std::env::temp_dir();
        let folder = folder.join(format!("lumen-claude-{name}-{}", std::process::id()));
        let game = Game {
            talk: Conversation::default(),
            thread: None,
            edits: Arc::default(),
            mode: Mode::Agent,
            starts: 0,
            folder,
        };
        game.clear();
        fs::create_dir_all(&game.folder).unwrap();
        fs::create_dir_all(game.plays()).unwrap();
        fs::write(game.folder.join("main.gs"), "let speed = 1;\n").unwrap();
        game
    }

    fn clear(&self) {
        _ = fs::remove_dir_all(&self.folder);
        _ = fs::remove_dir_all(self.plays());
    }

    fn plays(&self) -> PathBuf {
        let folder = self.folder.canonicalize().unwrap_or_else(|_| self.folder.clone());
        PathBuf::from(format!("{}.play", folder.display()))
    }

    /// What it is to do when it is started the next time.
    fn play(&mut self, steps: &[&str]) {
        self.starts += 1;
        let folder = self.folder.canonicalize().unwrap();
        let steps = steps.join("\n").replace("GAME", &folder.to_string_lossy());
        fs::write(self.plays().join(self.starts.to_string()), steps + "\n").unwrap();
    }

    /// What it was started with, or told, the last time.
    fn noted(&self, what: &str) -> String {
        let at = fs::read_to_string(self.plays().join("count")).unwrap();
        fs::read_to_string(self.plays().join(format!("{}.{what}", at.trim()))).unwrap()
    }

    fn main(&self) -> String {
        fs::read_to_string(self.folder.join("main.gs")).unwrap()
    }

    fn errand(&self) -> Errand {
        Errand {
            program: PathBuf::from(PROGRAM),
            folder: self.folder.clone(),
            game: "Test".to_owned(),
            tools: ["lumen", "mcp", "."].map(str::to_owned).to_vec(),
            model: "default".to_owned(),
            effort: None,
            messages: self.talk.sent(),
            count: self.talk.all.len(),
            thread: self.thread.clone(),
            mode: self.mode,
            edits: Arc::clone(&self.edits),
            only_shortens: false,
        }
    }

    /// Says something, and lets it work to the end. Everything that it asks for is answered with
    /// this, and it is stopped if there is no answer.
    fn say(&mut self, text: &str, allows: Option<bool>) -> Vec<Event> {
        self.talk.all.push(Message::user(text));
        self.edits.lock().unwrap().begin(self.talk.all.len() - 1);
        self.go(self.errand(), allows)
    }

    fn go(&mut self, errand: Errand, allows: Option<bool>) -> Vec<Event> {
        let ((more, asked), (tell, heard)) = (channel(), channel());
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let runs = std::thread::spawn(move || run(errand, &asked, &stop, &tell));
        let mut events = Vec::new();
        for mut event in heard {
            match &mut event {
                Event::Message(it) => self.talk.all.push(it.clone()),
                Event::Shortened(it) => self.talk.shorten(it.clone()),
                Event::Heard { thread, at } => {
                    let count = self.talk.all.len();
                    self.thread.get_or_insert_default().mark(thread.clone(), count, at.clone());
                }
                Event::Leave(_, answer) => match allows {
                    Some(allows) => _ = answer.send(allows),
                    None => stopped.store(true, Ordering::Relaxed),
                },
                // Somebody says something while it works.
                Event::Using(call) if call.name == "fetch_page" => {
                    more.send(Message::user("Also this.")).unwrap();
                }
                _ => {}
            }
            events.push(event);
        }
        runs.join().unwrap();
        events
    }

    fn last(&self) -> &str {
        match self.talk.all.last() {
            Some(Message::Model { text, .. }) => text,
            it => panic!("no answer: {it:?}"),
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.clear();
    }
}

fn end(events: Vec<Event>) -> Result<End, Trouble> {
    match events.into_iter().last() {
        Some(Event::Ended(end)) => end,
        it => panic!("it has no end: {it:?}"),
    }
}

fn asked(events: &[Event]) -> Vec<&str> {
    let of = events.iter().filter_map(|it| match it {
        Event::Leave(call, _) => Some(call.name.as_str()),
        _ => None,
    });
    of.collect()
}

#[test]
fn it_says_who_is_signed_in_and_which_models_it_has() {
    let never = AtomicBool::new(false);
    let met = meet(Path::new(PROGRAM), &never).unwrap();
    assert_eq!(met.account, "ada@example.com");
    let names: Vec<_> = met.models.iter().map(|it| (&*it.id, &*it.name)).collect();
    assert_eq!(names, [("default", "Default"), ("small", "Small")]);
    assert_eq!(met.models[0].efforts, ["low", "high"]);

    let out = std::env::temp_dir().join(format!("lumen-{}-signed-out", std::process::id()));
    std::os::unix::fs::symlink(PROGRAM, &out).unwrap();
    let why = meet(&out, &never).unwrap_err();
    fs::remove_file(&out).unwrap();
    assert_eq!(why.kind, Kind::Key);
    assert!(why.text.contains("Run `claude auth login` in a terminal"), "{}", why.text);

    let why = program("/nowhere/claude").unwrap_err();
    assert_eq!(why.text, "there is no program `/nowhere/claude`");
}

#[test]
fn it_answers_and_goes_on_with_what_it_knows() {
    let mut game = Game::new("answers");
    fs::write(game.folder.join("CLAUDE.md"), "Call the hero Mo.").unwrap();
    game.play(&["> Hello", INIT, &read("u1"), &says("m1", "Hi."), DONE]);
    let events = game.say("Hello", None);
    let used = events.iter().find_map(|it| match it {
        Event::Used(used) => Some((used.read, used.known, used.written)),
        _ => None,
    });
    assert_eq!(used, Some((100, 90, 7)));
    assert!(events.iter().any(|it| matches!(it, Event::Room(200_000))));
    assert_eq!(end(events), Ok(End::Done));
    assert_eq!(game.last(), "Hi.");
    // Nobody has said that this game is trusted, so nothing of it runs by itself. What it says of
    // itself is only told.
    assert!(game.noted("args").contains("--setting-sources\nuser\n"));
    assert!(game.noted("args").contains("--permission-mode\ndefault\n"));
    assert!(!game.noted("args").contains("--resume"));
    assert!(game.noted("told").contains("Call the hero Mo."));

    // It is only told what is new.
    game.play(&["> More", INIT, &read("u2"), &says("m2", "Yes."), DONE]);
    assert_eq!(end(game.say("More", None)), Ok(End::Done));
    assert!(game.noted("args").contains("--resume\ns1\n"));
    assert!(!game.noted("args").contains("--resume-session-at"));
    assert!(!game.noted("told").contains("Hello"));

    // After going back it goes on from there.
    game.talk.go_back(2);
    game.thread.as_mut().unwrap().go_back(2);
    game.play(&["> Else", INIT, &read("u3"), &says("m3", "No."), DONE]);
    assert_eq!(end(game.say("Else", None)), Ok(End::Done));
    assert!(game.noted("args").contains("--resume-session-at\nat-m1\n"));
}

#[test]
fn a_conversation_that_it_does_not_know_is_told_anew() {
    let mut game = Game::new("anew");
    // Another model has answered before.
    game.talk.all.push(Message::user("Make it jump"));
    let (text, thoughts) = ("It jumps.".to_owned(), String::new());
    game.talk.all.push(Message::Model { text, thoughts, calls: Vec::new(), raw: None });
    game.play(&["> Higher", INIT, &read("u1"), &says("m1", "Done."), DONE]);
    assert_eq!(end(game.say("Higher", None)), Ok(End::Done));
    let told = game.noted("told");
    assert!(told.contains("The person: Make it jump"), "{told}");
    assert!(told.contains("The assistant: It jumps."), "{told}");

    // It keeps its conversations for some weeks only.
    game.play(&[
        "> Lower",
        r#"< {"type":"result","is_error":true,"errors":["No conversation found with session ID: s1"]}"#,
    ]);
    game.play(&["> Lower", INIT, &read("u2"), &says("m2", "Lower now."), DONE]);
    assert_eq!(end(game.say("Lower", None)), Ok(End::Done));
    assert_eq!(game.last(), "Lower now.");
    assert!(!game.noted("args").contains("--resume"));
    assert!(game.noted("told").contains("The person: Higher"));
}

#[test]
fn it_changes_files_and_asks_before_it_does_more() {
    let mut game = Game::new("changes");
    let edit = r#"{"file_path":"GAME/main.gs","old_string":"1","new_string":"2"}"#;
    let hidden = r#"{"file_path":"GAME/.git/hooks/x","content":"x"}"#;
    let clean = r#"{"command":"make clean","description":"Clean up"}"#;
    let steps = [
        "> Faster".to_owned(),
        INIT.to_owned(),
        read("u1"),
        uses("t1", "Edit", edit),
        begins("t1", "Edit", edit),
        asks("t1", "Edit", edit),
        "! echo 'let speed = 2;' > main.gs".to_owned(),
        done("t1", "Updated."),
        uses("t2", "Bash", clean),
        begins("t2", "Bash", clean),
        asks("t2", "Bash", clean),
        "! echo 'let speed = 3;' > main.gs; echo new > new.gs".to_owned(),
        done("t2", ""),
        uses("t3", "Write", hidden),
        begins("t3", "Write", hidden),
        asks("t3", "Write", hidden),
        done("t3", "Written."),
        uses("t4", "mcp__lumen__check_game", "{}"),
        asks("t4", "mcp__lumen__check_game", "{}"),
        done("t4", "No problems."),
        uses("t5", "mcp__lumen__play_game", "{}"),
        asks("t5", "mcp__lumen__play_game", "{}"),
        done("t5", "It runs."),
        says("m2", "Faster."),
        DONE.to_owned(),
    ];
    game.play(&steps.each_ref().map(String::as_str));
    let events = game.say("Faster", Some(true));
    // What can be undone is done, and so is what only looks.
    assert_eq!(asked(&events), ["run_command", "write_file", "play_game"]);
    assert_eq!(end(events), Ok(End::Done));
    assert!(game.noted("told").contains(r#""behavior":"allow""#));

    let Message::Model { calls, .. } = &game.talk.all[1] else { panic!("no call") };
    let given = calls[0].given.as_ref().unwrap();
    let path = given.get("path").and_then(|it| it.as_str());
    assert_eq!((&*calls[0].name, path), ("edit_file", Some("main.gs")));

    // Also what the command did is known, and undone with the rest.
    let mut edits = game.edits.lock().unwrap();
    let open: Vec<_> = edits.open().map(|it| it.0.to_owned()).collect();
    assert_eq!(open, ["main.gs", "new.gs"]);
    edits.restore(&game.folder, 0).unwrap();
    assert_eq!(game.main(), "let speed = 1;\n");
    assert!(!game.folder.join("new.gs").exists());
}

#[test]
fn nothing_is_changed_in_the_other_modes() {
    let mut game = Game::new("modes");
    game.mode = Mode::Ask;
    let edit = r#"{"file_path":"GAME/main.gs","old_string":"1","new_string":"2"}"#;
    let steps = [
        "> Why".to_owned(),
        INIT.to_owned(),
        uses("t1", "Edit", edit),
        begins("t1", "Edit", edit),
        done("t1", "Not now."),
        uses("t2", "Bash", r#"{"command":"rm main.gs"}"#),
        asks("t2", "Bash", r#"{"command":"rm main.gs"}"#),
        done("t2", "Not now."),
        says("m2", "Because."),
        DONE.to_owned(),
    ];
    game.play(&steps.each_ref().map(String::as_str));
    let events = game.say("Why", Some(true));
    assert!(asked(&events).is_empty());
    assert_eq!(end(events), Ok(End::Done));
    let told = game.noted("told");
    assert!(told.contains(r#""permissionDecision":"deny""#), "{told}");
    assert!(told.contains(r#""behavior":"deny""#), "{told}");
    assert_eq!(game.edits.lock().unwrap().open().count(), 0);
}

#[test]
fn it_hears_more_while_it_works() {
    let mut game = Game::new("more");
    let page = r#"{"url":"https://example.com"}"#;
    let steps = [
        "> Look".to_owned(),
        INIT.to_owned(),
        read("u1"),
        uses("t1", "WebFetch", page),
        begins("t1", "WebFetch", page),
        "> Also this.".to_owned(),
        done("t1", "A page."),
        // It is done before it has read that, and then goes on.
        DONE.to_owned(),
        read("u2"),
        says("m2", "Both."),
        DONE.to_owned(),
    ];
    game.play(&steps.each_ref().map(String::as_str));
    assert_eq!(end(game.say("Look", Some(true))), Ok(End::Done));
    let kinds = game.talk.all.iter().map(|it| match it {
        Message::User { .. } => 'u',
        Message::Model { .. } => 'm',
        Message::Done(_) => 'd',
    });
    assert_eq!(kinds.collect::<String>(), "umdum");
    assert_eq!(game.last(), "Both.");
}

#[test]
fn it_stops_when_somebody_wants_it_to() {
    let mut game = Game::new("stops");
    let sleep = r#"{"command":"sleep 100"}"#;
    let steps = [
        "> Wait".to_owned(),
        INIT.to_owned(),
        read("u1"),
        uses("t1", "Bash", sleep),
        begins("t1", "Bash", sleep),
        r#"< {"type":"control_request","request_id":"q","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{},"tool_use_id":"t1"}}"#.to_owned(),
        r#"> "interrupt""#.to_owned(),
        done("t1", "Stopped."),
        r#"< {"type":"user","uuid":"u2","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#.to_owned(),
        r#"< {"type":"result","is_error":true,"errors":["aborted"]}"#.to_owned(),
    ];
    game.play(&steps.each_ref().map(String::as_str));
    // Nobody answers its question.
    let events = game.say("Wait", None);
    assert_eq!(end(events).unwrap_err().kind, Kind::Stopped);
    assert!(matches!(game.talk.all.last(), Some(Message::Done(_))));
    // It has noted that, so the next message is all it has to be told.
    let thread = game.thread.as_ref().unwrap();
    assert_eq!(thread.heard(4, 4).unwrap().count, 3);
}

#[test]
fn a_conversation_is_shortened() {
    let mut game = Game::new("shortens");
    let mut errand = game.errand();
    errand.only_shortens = true;
    let why = end(game.go(errand, None)).unwrap_err();
    assert!(why.text.contains("Send it a message first"), "{}", why.text);

    game.play(&["> Hello", INIT, &read("u1"), &says("m1", "Hi."), DONE]);
    assert_eq!(end(game.say("Hello", None)), Ok(End::Done));
    game.play(&[
        "> /compact",
        INIT,
        r#"< {"type":"system","subtype":"compact_boundary"}"#,
        r#"< {"type":"user","isSynthetic":true,"uuid":"c1","message":{"content":"They greeted."}}"#,
        DONE,
    ]);
    let errand = Errand { only_shortens: true, ..game.errand() };
    assert_eq!(end(game.go(errand, None)), Ok(End::Done));
    let [Message::User { context, .. }] = &game.talk.sent()[..] else { panic!("not shorter") };
    assert!(context.ends_with("They greeted."), "{context}");

    // It knows that itself, so only what is new is said to it.
    game.play(&["> Next", INIT, &read("u2"), &says("m2", "Yes."), DONE]);
    assert_eq!(end(game.say("Next", None)), Ok(End::Done));
    assert!(!game.noted("told").contains("They greeted."));
}

#[test]
fn what_goes_wrong_is_said() {
    let mut game = Game::new("wrong");
    let mut fails = |steps: &[&str]| {
        game.play(steps);
        let why = end(game.say("Go", None)).unwrap_err();
        (why.kind, why.text)
    };
    let failed = |status: u16, text: &str| {
        format!(
            r#"< {{"type":"result","is_error":true,"api_error_status":{status},"result":"{text}"}}"#
        )
    };
    let (kind, text) = fails(&["> Go", INIT, &failed(401, "Please run /login")]);
    assert_eq!(kind, Kind::Key);
    assert!(text.contains("isn't signed in"), "{text}");
    let (kind, text) = fails(&["> Go", INIT, &failed(429, "You've hit your limit")]);
    assert_eq!((kind, &*text), (Kind::Limit, "You've hit your limit"));
    let (kind, _) = fails(&["> Go", INIT, &failed(400, "Prompt is too long")]);
    assert_eq!(kind, Kind::TooLong);
    let (kind, text) = fails(&["! echo 'error: unknown option --x' >&2; exit 1"]);
    assert_eq!(kind, Kind::Request);
    assert!(text.contains("claude update"), "{text}");
    let (_, text) = fails(&["! echo 'out of memory' >&2; exit 1"]);
    assert_eq!(text, "Claude Code has stopped: out of memory");
}
