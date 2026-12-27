//! Talks to servers on this computer that answer as the providers do, and looks at what they were
//! asked.

use lumen_tools::Player;
use lumen_tools::values::{list, text};
use rune_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use studio_chat::agent::{self, End, Event, Work};
use studio_chat::hands::Edits;
use studio_chat::net::Kind;
use studio_chat::provider::{Keeper, Speaks, models};
use studio_chat::speak::Piece;
use studio_chat::{Conversation, Hands, Message, Mode, Model, Net, Provider, Secret};

/// What a server was asked: the first line and the headers, and the body.
type Asked = Receiver<(String, Value)>;

/// A server that gives these answers one after the other: a status and a body each.
fn server(answers: Vec<(u16, String)>) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut stream = BufReader::new(stream);
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                if stream.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(it) = line.to_lowercase().strip_prefix("content-length:") {
                    length = it.trim().parse().unwrap();
                }
                head += &line;
            }
            let mut sent = vec![0; length];
            stream.read_exact(&mut sent).unwrap();
            let sent = String::from_utf8(sent).unwrap();
            _ = tell.send((head, rune_json::parse_owned(&sent).unwrap_or(Value::Null)));
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            _ = stream.get_mut().write_all(answer.as_bytes());
        }
    });
    (url, asked)
}

/// Lines of JSON as a server sends them bit by bit.
fn stream(events: &[&str]) -> (u16, String) {
    (200, events.iter().map(|it| format!("data: {it}\n\n")).collect())
}

struct Game(PathBuf);

impl Game {
    fn new(name: &str) -> Game {
        let folder = std::env::temp_dir().join(format!("lumen-chat-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("main.gs"), "let speed = 1;\n").unwrap();
        Game(folder)
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

fn provider(speaks: Speaks, url: &str) -> Provider {
    let word = |it: &str| it.to_owned();
    Provider {
        id: word("test"),
        maker: word("custom"),
        name: word("Test"),
        speaks,
        url: url.into(),
    }
}

fn work(game: &Game, provider: Provider, messages: Vec<Message>) -> Work {
    let edits = Arc::new(Mutex::new(Edits::default()));
    let player = Player { program: PathBuf::from("lumen"), flag: None };
    let mut model = Model::named("model-1");
    model.adapts = true;
    Work {
        net: Net::new().unwrap(),
        provider,
        keeper: Arc::new(Keeper::new(Secret::Key("sk-test".into()), |_| {})),
        model,
        effort: Some("high".into()),
        system: agent::instructions("Test", None),
        messages,
        mode: Mode::Agent,
        hands: Hands::new(&game.0, player, edits).unwrap(),
    }
}

/// Lets a model work to the end, and answers what happened.
fn run(work: Work) -> Vec<Event> {
    let ((_, more), (tell, told)) = (channel(), channel());
    agent::run(work, &more, &AtomicBool::new(false), &tell);
    drop(tell);
    told.into_iter().collect()
}

/// The conversation that comes of what happened.
fn talk(events: &[Event]) -> Vec<&Message> {
    let of = events.iter().filter_map(|it| match it {
        Event::Message(message) => Some(message),
        _ => None,
    });
    of.collect()
}

fn said(events: &[Event]) -> String {
    let of = |it: &Event| {
        if let Event::Piece(Piece::Text(text)) = it { Some(text.clone()) } else { None }
    };
    events.iter().filter_map(of).collect()
}

fn end(events: &[Event]) -> Result<End, Kind> {
    match events.last() {
        Some(Event::Ended(end)) => end.clone().map_err(|why| why.kind),
        _ => panic!("it has no end: {events:?}"),
    }
}

const EDIT: &str = r#"{\"path\": \"main.gs\", \"old\": \"speed = 1\", \"new\": \"speed = 2\"}"#;

fn speed(game: &Game) -> String {
    std::fs::read_to_string(game.0.join("main.gs")).unwrap()
}

/// The parts of a list in an object that are of one kind.
fn of_kind<'a>(all: &'a [Value], kind: &str) -> Vec<&'a Value> {
    all.iter().filter(|it| text(it, "type") == Some(kind)).collect()
}

#[test]
fn a_model_that_speaks_messages_edits_a_file() {
    let game = Game::new("messages");
    let call = format!(
        r#"{{"type":"content_block_delta","index":2,"delta":{{"type":"input_json_delta","partial_json":"{EDIT}"}}}}"#
    );
    let first = stream(&[
        r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"cache_read_input_tokens":90,"output_tokens":1}}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Hm."}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"abc"}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"I make it "}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"faster."}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"edit_file","input":{}}}"#,
        &call,
        r#"{"type":"content_block_stop","index":2}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":25}}"#,
        r#"{"type":"message_stop"}"#,
    ]);
    let second = stream(&[
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Done."}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":3}}"#,
        r#"{"type":"message_stop"}"#,
    ]);
    // The first server doesn't know a part of what it is asked, and the second is busy at first.
    let unknown = r#"{"type":"error","error":{"type":"invalid_request_error","message":"fallbacks: not supported by this model"}}"#;
    let busy = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
    let (url, asked) = server(vec![(400, unknown.into()), (529, busy.into()), first, second]);
    let events = run(work(&game, provider(Speaks::Messages, &url), vec![Message::user("Faster!")]));
    assert_eq!(end(&events), Ok(End::Done));
    assert_eq!(said(&events), "I make it faster.Done.");
    assert_eq!(speed(&game), "let speed = 2;\n");
    assert_eq!(talk(&events).len(), 3);
    let used = events.iter().find_map(|it| if let Event::Used(it) = it { Some(*it) } else { None });
    let used = used.unwrap();
    assert_eq!((used.read, used.known, used.written), (100, 90, 25));

    let (head, body) = asked.recv().unwrap();
    assert!(head.starts_with("POST /v1/messages HTTP/1.1"));
    let head = head.to_lowercase();
    assert!(head.contains("x-api-key: sk-test") && head.contains("anthropic-version: 2026-10-21"));
    assert!(head.contains("anthropic-beta: server-side-fallback"));
    assert_eq!(body.get("fallbacks").and_then(Value::as_str), Some("default"));
    let (head, body) = asked.recv().unwrap();
    assert!(!head.to_lowercase().contains("anthropic-beta") && body.get("fallbacks").is_none());
    let thinking = body.get("thinking").unwrap();
    assert_eq!(text(thinking, "type"), Some("adaptive"));
    assert_eq!(text(body.get("output_config").unwrap(), "effort"), Some("high"));

    // Nothing that was sent has changed, and the thoughts are given back as they were.
    let (_, before) = asked.recv().unwrap();
    let (_, after) = asked.recv().unwrap();
    for name in ["system", "tools", "thinking"] {
        assert_eq!(before.get(name), after.get(name), "{name}");
    }
    let messages = list(&after, "messages");
    assert_eq!(messages.len(), 3);
    assert_eq!(&messages[0], &list(&before, "messages")[0]);
    let answer = list(&messages[1], "content");
    assert_eq!(text(&answer[0], "signature"), Some("abc"));
    assert_eq!(text(&answer[0], "thinking"), Some("Hm."));
    assert_eq!(text(answer[2].get("input").unwrap(), "new"), Some("speed = 2"));
    let done = &list(&messages[2], "content")[0];
    assert_eq!(text(done, "tool_use_id"), Some("toolu_1"));
    assert_eq!(done.get("is_error").and_then(Value::as_bool), Some(false));
}

#[test]
fn a_model_that_speaks_responses_edits_a_file() {
    let game = Game::new("responses");
    let call = format!(
        r#"{{"type":"response.output_item.done","item":{{"type":"function_call","id":"fc_1","call_id":"call_1","name":"edit_file","arguments":"{EDIT}","status":"completed"}}}}"#
    );
    let first = stream(&[
        r#"{"type":"response.created","response":{}}"#,
        r#"{"type":"response.reasoning_summary_text.delta","delta":"Hm."}"#,
        r#"{"type":"response.output_item.done","item":{"type":"reasoning","id":"rs_1","summary":[],"encrypted_content":"xyz"}}"#,
        r#"{"type":"response.output_item.added","item":{"type":"function_call","name":"edit_file"}}"#,
        &call,
        r#"{"type":"response.completed","response":{"usage":{"input_tokens":100,"input_tokens_details":{"cached_tokens":80},"output_tokens":7}}}"#,
    ]);
    let second = stream(&[
        r#"{"type":"response.output_text.delta","delta":"Done."}"#,
        r#"{"type":"response.output_item.done","item":{"type":"message","id":"msg_1","role":"assistant","content":[{"type":"output_text","text":"Done."}]}}"#,
        r#"{"type":"response.completed","response":{"usage":{"input_tokens":1,"output_tokens":1}}}"#,
    ]);
    let (url, asked) = server(vec![first, second]);
    let events =
        run(work(&game, provider(Speaks::Responses, &url), vec![Message::user("Faster!")]));
    assert_eq!(end(&events), Ok(End::Done));
    assert_eq!(said(&events), "Done.");
    assert_eq!(speed(&game), "let speed = 2;\n");

    let (head, body) = asked.recv().unwrap();
    assert!(head.starts_with("POST /v1/responses HTTP/1.1"));
    assert!(head.to_lowercase().contains("authorization: bearer sk-test"));
    assert_eq!(body.get("store").and_then(Value::as_bool), Some(false));
    assert_eq!(text(body.get("reasoning").unwrap(), "effort"), Some("high"));
    let (_, body) = asked.recv().unwrap();
    let input = list(&body, "input");
    let thought = of_kind(input, "reasoning")[0];
    assert_eq!(text(thought, "encrypted_content"), Some("xyz"));
    assert!(thought.get("id").is_none());
    let done = of_kind(input, "function_call_output")[0];
    assert_eq!(text(done, "call_id"), Some("call_1"));
    assert_eq!(text(done, "output"), Some("Edited `main.gs` at line 1."));
}

#[test]
fn a_model_that_speaks_completions_edits_a_file() {
    let game = Game::new("completions");
    // What it is given comes in parts, and with something that only the server can read.
    let first = stream(&[
        r#"{"choices":[{"delta":{"role":"assistant","reasoning":"Hm."}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"edit_file","arguments":""},"extra_content":{"google":{"thought_signature":"sig"}}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"path\": \"main.gs\", \"old\": \"speed = 1\","}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":" \"new\": \"speed = 2\"}"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c2","type":"function","function":{"name":"read_file","arguments":"{oops"}}]}}]}"#,
        r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
        r#"{"choices":[],"usage":{"prompt_tokens":50,"completion_tokens":5}}"#,
        "[DONE]",
    ]);
    let second = stream(&[
        r#"{"choices":[{"delta":{"content":"Done."},"finish_reason":"stop"}]}"#,
        "[DONE]",
    ]);
    let (url, asked) = server(vec![first, second]);
    let events =
        run(work(&game, provider(Speaks::Completions, &url), vec![Message::user("Faster!")]));
    assert_eq!(end(&events), Ok(End::Done));
    assert_eq!(speed(&game), "let speed = 2;\n");
    let (head, _) = asked.recv().unwrap();
    assert!(head.starts_with("POST /v1/chat/completions HTTP/1.1"));
    let (_, body) = asked.recv().unwrap();
    let messages = list(&body, "messages");
    let roles: Vec<_> = messages.iter().filter_map(|it| text(it, "role")).collect();
    assert_eq!(roles, ["system", "user", "assistant", "tool", "tool"]);
    let calls = list(&messages[2], "tool_calls");
    assert_eq!(calls.len(), 2);
    let extra = calls[0].get("extra_content").and_then(|it| it.get("google")).unwrap();
    assert_eq!(text(extra, "thought_signature"), Some("sig"));
    assert!(text(calls[1].get("function").unwrap(), "arguments").unwrap().contains("INVALID"));
    assert!(text(&messages[4], "content").unwrap().starts_with("Error: "));
}

#[test]
fn a_model_without_tools_or_sight_still_talks() {
    let game = Game::new("simple");
    let no_tools = r#"{"error":{"message":"registry/tiny does not support tools"}}"#;
    let answer = stream(&[r#"{"choices":[{"delta":{"content":"Hi"},"finish_reason":"stop"}]}"#]);
    let (url, asked) = server(vec![(400, no_tools.into()), answer]);
    let events = run(work(&game, provider(Speaks::Completions, &url), vec![Message::user("Hi")]));
    assert_eq!((end(&events), said(&events)), (Ok(End::Done), "Hi".to_owned()));
    assert!(asked.recv().unwrap().1.get("tools").is_some());
    assert!(asked.recv().unwrap().1.get("tools").is_none());
}

#[test]
fn what_went_wrong_is_told() {
    let game = Game::new("wrong");
    let of = |answer| {
        let (url, _asked) = server(vec![answer]);
        let provider = provider(Speaks::Messages, &url);
        end(&run(work(&game, provider, vec![Message::user("Hi")])))
    };
    let key = r#"{"type":"error","error":{"type":"authentication_error","message":"no"}}"#;
    assert_eq!(of((401, key.into())), Err(Kind::Key));
    let half = stream(&[
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"I"}}"#,
    ]);
    assert_eq!(of(half), Err(Kind::Offline));
    let refused = stream(&[
        r#"{"type":"message_delta","delta":{"stop_reason":"refusal","stop_details":{"explanation":"No."}}}"#,
        r#"{"type":"message_stop"}"#,
    ]);
    assert_eq!(of(refused), Err(Kind::Refused));
    let nobody = provider(Speaks::Messages, "http://127.0.0.1:9/v1");
    assert_eq!(end(&run(work(&game, nobody, vec![Message::user("Hi")]))), Err(Kind::Offline));
}

#[test]
fn a_tool_waits_for_leave() {
    let game = Game::new("leave");
    let first = stream(&[
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"delete_file","arguments":"{\"path\":\"main.gs\"}"}}]},"finish_reason":"tool_calls"}]}"#,
    ]);
    let second = stream(&[r#"{"choices":[{"delta":{"content":"OK"},"finish_reason":"stop"}]}"#]);
    let (url, asked) = server(vec![first, second]);
    let work = work(&game, provider(Speaks::Completions, &url), vec![Message::user("Delete it")]);
    let ((say, more), (tell, told)) = (channel(), channel());
    let worker = std::thread::spawn(move || {
        agent::run(work, &more, &AtomicBool::new(false), &tell);
    });
    for event in told {
        if let Event::Leave(call, answer) = event {
            assert_eq!(call.name, "delete_file");
            // Something that is said meanwhile gets there with the answer of the tool.
            say.send(Message::user("Sorry, no")).unwrap();
            answer.send(false).unwrap();
        }
    }
    worker.join().unwrap();
    assert!(game.0.join("main.gs").exists());
    asked.recv().unwrap();
    let (_, body) = asked.recv().unwrap();
    let last = list(&body, "messages").last().unwrap();
    assert_eq!(text(last, "content"), Some("Sorry, no"));
}

#[test]
fn a_long_conversation_goes_on_with_a_summary() {
    let game = Game::new("long");
    let long = r#"{"error":{"code":"context_length_exceeded","message":"too long"}}"#;
    let summary = stream(&[
        r#"{"choices":[{"delta":{"content":"They want speed."},"finish_reason":"stop"}]}"#,
    ]);
    let answer = stream(&[r#"{"choices":[{"delta":{"content":"Yes"},"finish_reason":"stop"}]}"#]);
    let (url, asked) = server(vec![(400, long.into()), summary, answer]);
    let mut conversation = Conversation::default();
    conversation.all.push(Message::user("Faster!"));
    let provider = provider(Speaks::Completions, &url);
    for event in run(work(&game, provider, conversation.sent())) {
        match event {
            Event::Message(message) => conversation.all.push(message),
            Event::Shortened(summary) => conversation.shorten(summary),
            Event::Ended(end) => assert_eq!(end, Ok(End::Done)),
            _ => {}
        }
    }
    _ = (asked.recv(), asked.recv());
    let (_, body) = asked.recv().unwrap();
    let messages = list(&body, "messages");
    assert_eq!(messages.len(), 2);
    assert!(text(&messages[1], "content").unwrap().contains("They want speed."));
    assert_eq!((conversation.all.len(), conversation.sent().len()), (2, 2));
    assert_eq!(Conversation::of_json(&conversation.to_json()).sent().len(), 2);
    conversation.go_back(1);
    assert_eq!(conversation.sent().len(), 1);
}

#[test]
fn it_stops_when_somebody_wants_it_to() {
    let game = Game::new("stop");
    let busy = r#"{"error":{"message":"slow down"}}"#;
    let (url, _asked) = server(vec![(429, busy.into()); 4]);
    let work = work(&game, provider(Speaks::Completions, &url), vec![Message::user("Hi")]);
    let (stop, (tell, told)) = (Arc::new(AtomicBool::new(false)), channel());
    let (stops, (_, more)) = (stop.clone(), channel());
    let worker = std::thread::spawn(move || agent::run(work, &more, &stops, &tell));
    let first = told.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(first, Event::Piece(Piece::Again(why)) if why.kind == Kind::Busy));
    stop.store(true, Ordering::Relaxed);
    worker.join().unwrap();
    assert_eq!(end(&told.into_iter().collect::<Vec<_>>()), Err(Kind::Stopped));
}

#[test]
fn models_are_listed() {
    let all = r#"{"data": [{"id": "old", "created": 1}, {"id": "new", "created": 2}, {"id": "old", "created": 1}]}"#;
    let (url, asked) = server(vec![(200, all.into())]);
    let provider = provider(Speaks::Completions, &url);
    let found = models(&Net::new().unwrap(), &provider, &Secret::Key("k".into())).unwrap();
    assert_eq!(found.iter().map(|it| it.id.as_str()).collect::<Vec<_>>(), ["new", "old"]);
    assert!(asked.recv().unwrap().0.starts_with("GET /v1/models HTTP/1.1"));
}
