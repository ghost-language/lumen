//! Talks in the window to a model that isn't one: a server on this computer that says what the
//! test wants to hear.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};

use rune::TextEdit;
use studio_chat::{Kind, Mode};

use super::*;
use crate::chatting::{Attached, HowLong, Menu, path_of};
use crate::commands::Command::{AddToChat, NewChat};

/// A server that gives these answers one after the other. It waits with each until it is there,
/// and tells what it was asked.
fn server() -> (String, Sender<String>, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (say, answers) = channel::<String>();
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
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
            _ = tell.send(String::from_utf8(sent).unwrap());
            // One that looks which models there are is never kept waiting.
            let body = if head.starts_with("GET") {
                r#"{"data":[{"id":"tiny"},{"id":"huge"}]}"#.to_owned()
            } else {
                let Ok(body) = answers.recv() else { return };
                body
            };
            let status = if body.starts_with("{\"error\"") { "401 Unauthorized" } else { "200 OK" };
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            _ = stream.get_mut().write_all(answer.as_bytes());
        }
    });
    (url, say, asked)
}

/// A model that says something and has done with it.
fn says(text: &str) -> String {
    let text = text.replace('\n', "\\n");
    let one =
        format!(r#"{{"choices":[{{"delta":{{"content":"{text}"}},"finish_reason":"stop"}}]}}"#);
    format!("data: {one}\n\ndata: [DONE]\n\n")
}

/// A model that uses a tool.
fn uses(tool: &str, given: &str) -> String {
    let given = given.replace('"', "\\\"");
    let call = format!(
        r#"{{"index":0,"id":"c1","type":"function","function":{{"name":"{tool}","arguments":"{given}"}}}}"#
    );
    let one = format!(
        r#"{{"choices":[{{"delta":{{"tool_calls":[{call}]}},"finish_reason":"tool_calls"}}]}}"#
    );
    format!("data: {one}\n\ndata: [DONE]\n\n")
}

/// Whether these words are somewhere in the window.
fn shows(window: &Runtime<App>, words: &str) -> bool {
    let has = |it: &Option<String>| it.as_ref().is_some_and(|it| it.contains(words));
    window.elements().iter().any(|it| has(&it.text) || has(&it.label))
}

/// Presses the button with these words.
fn choose_one(window: &mut Runtime<App>, name: &str) {
    settle(window);
    let [x, y, wide, tall] = window.find_by_role("button", name).unwrap().rect;
    window.pointer_down(x + wide / 2.0, y + tall / 2.0);
    window.pointer_up(x + wide / 2.0, y + tall / 2.0);
    settle(window);
}

const EDIT: &str = r#"{"path": "main.gs", "old": "x = 1", "new": "x = 2"}"#;

/// A window with a game, to which somebody has just added a provider.
fn talking(name: &str) -> (Game, Runtime<App>, Sender<String>, Receiver<String>) {
    let (url, say, asked) = server();
    let game = Game::new(name);
    let mut window = window(Some(&game));
    window.update(|app, tx| Command::Panel(Panel::Chat).run(app, tx));
    settle(&mut window);
    choose_one(&mut window, "Add Custom Endpoint");
    settle(&mut window);
    assert!(matches!(window.state.over, Some(Over::Provider)));
    window.update(|app, _| app.chatting.adding.as_mut().unwrap().url = TextEdit::new(url));
    settle(&mut window);
    choose_one(&mut window, "Add");
    wait_until(&mut window, "it is added", |app| {
        let why = app.chatting.adding.as_ref().and_then(|it| it.why.as_ref());
        assert_eq!(why, None);
        !app.chatting.choices.added.is_empty()
    });
    assert!(window.state.over.is_none());
    asked.recv().unwrap();
    (game, window, say, asked)
}

fn send(window: &mut Runtime<App>, text: &str) {
    window.state.chatting.typed = TextEdit::new(text);
    window.update(|app, tx| app.send_chat(tx));
    window.frame(1.0 / 60.0);
}

fn is_done(app: &App) -> bool {
    app.chatting.talk().is_some_and(|it| it.running.is_none())
}

fn main_of(game: &Game) -> String {
    fs::read_to_string(game.0.join("main.gs")).unwrap()
}

#[test]
fn a_provider_is_added_and_a_model_answers() {
    let (_game, mut window, say, asked) = talking("chat-answers");
    let chosen = window.state.chatting.chosen().unwrap().clone();
    assert_eq!(chosen.model, "tiny");
    assert!(shows(&window, "Build with Agent"));

    // It is written where the caret is after the provider was added.
    type_key(&mut window, Key::Text("What is x?".to_owned()));
    assert_eq!(window.state.chatting.typed.text, "What is x?");
    type_key(&mut window, Key::Enter);
    say.send(says("It is **one**.")).unwrap();
    wait_until(&mut window, "the answer is there", is_done);
    assert!(shows(&window, "What is x?"));
    let body = asked.recv().unwrap();
    assert!(body.contains("What is x?"));
    // Nobody had to say which file is open.
    assert!(body.contains("main.gs"), "{body}");

    // The next message has all of what was said.
    send(&mut window, "And then?");
    say.send(says("Two.")).unwrap();
    wait_until(&mut window, "the second answer is there", is_done);
    let body = asked.recv().unwrap();
    assert!(body.contains("It is **one**.") && body.contains("And then?"));

    let listed = &window.state.chatting.listed;
    assert_eq!(listed.iter().map(|it| &*it.title).collect::<Vec<_>>(), ["What is x?"]);
}

#[test]
fn changes_are_kept_or_undone() {
    let (game, mut window, say, _asked) = talking("chat-changes");
    let before = main_of(&game);
    say.send(uses("edit_file", EDIT)).unwrap();
    say.send(says("Done.")).unwrap();
    send(&mut window, "Make x two");
    wait_until(&mut window, "it has changed the file", is_done);
    assert_eq!(main_of(&game), before.replace("x = 1", "x = 2"));
    // The file that is open has it as well.
    assert!(window.state.text().unwrap().text().contains("x = 2"));
    let changes = &window.state.chatting.talk().unwrap().changes;
    assert_eq!(changes.iter().map(path_of).collect::<Vec<_>>(), ["main.gs"]);
    assert!(shows(&window, "Undo"));

    window.update(|app, tx| Command::ChatChanges.run(app, tx));
    settle(&mut window);
    assert!(shows(&window, "1 file changed"));
    window.update(|app, _| app.undo_changes(None));
    settle(&mut window);
    assert_eq!(main_of(&game), before);
    assert!(window.state.chatting.talk().unwrap().changes.is_empty());
    assert!(shows(&window, "No Changes"));

    // What is kept is nothing that could still be undone.
    say.send(uses("edit_file", EDIT)).unwrap();
    say.send(says("Again.")).unwrap();
    send(&mut window, "Once more");
    wait_until(&mut window, "it has changed the file again", is_done);
    window.update(|app, _| app.keep_changes(None));
    settle(&mut window);
    assert!(window.state.chatting.talk().unwrap().changes.is_empty());
    assert!(main_of(&game).contains("x = 2"));

    // Even so it can go back to before a message.
    let at = window.state.chatting.talk().unwrap().session.talk.all.len();
    window.update(|app, tx| app.restore_chat(0, tx));
    settle(&mut window);
    assert_eq!(main_of(&game), before);
    assert_eq!(window.state.chatting.typed.text, "Make x two");
    assert!(window.state.chatting.talk().unwrap().session.talk.all.len() < at);
}

#[test]
fn files_are_only_deleted_if_somebody_allows_it() {
    let (game, mut window, say, asked) = talking("chat-leave");
    let delete = r#"{"path": "resources/hit.wav"}"#;
    say.send(uses("delete_file", delete)).unwrap();
    send(&mut window, "Clean up");
    let asks = |app: &App| {
        app.chatting.talk().and_then(|it| it.running.as_ref()).is_some_and(|it| it.leave.is_some())
    };
    wait_until(&mut window, "it asks", asks);
    choose_one(&mut window, "Skip");
    say.send(says("Then not.")).unwrap();
    wait_until(&mut window, "it goes on without", is_done);
    assert!(game.0.join("resources/hit.wav").exists());

    say.send(uses("delete_file", delete)).unwrap();
    send(&mut window, "Do it");
    wait_until(&mut window, "it asks again", asks);
    window.update(|app, _| app.answer_leave(true, HowLong::Here));
    say.send(says("Gone.")).unwrap();
    wait_until(&mut window, "it is deleted", is_done);
    assert!(!game.0.join("resources/hit.wav").exists());

    // For the rest of the conversation it doesn't ask.
    say.send(uses("delete_file", r#"{"path": "resources/hero.png"}"#)).unwrap();
    say.send(says("Gone too.")).unwrap();
    send(&mut window, "The other as well");
    wait_until(&mut window, "both are deleted", is_done);
    assert!(!game.0.join("resources/hero.png").exists());
    assert!(!window.state.chatting.choices.deletes);
    window.update(|app, _| app.undo_changes(None));
    assert!(game.0.join("resources/hero.png").exists());
    drop(asked);
}

#[test]
fn an_answer_is_stopped_and_messages_wait_for_it() {
    let (_game, mut window, say, asked) = talking("chat-stops");
    send(&mut window, "First");
    asked.recv().unwrap();
    send(&mut window, "Second");
    settle(&mut window);
    assert!(shows(&window, "Queued"));
    say.send(says("One.")).unwrap();
    say.send(says("Two.")).unwrap();
    wait_until(&mut window, "both are answered", is_done);
    let talk = &window.state.chatting.talk().unwrap().session.talk;
    assert_eq!(talk.all.len(), 4);

    // The model says nothing at all, and is stopped.
    send(&mut window, "Third");
    choose_one(&mut window, "Stop");
    wait_until(&mut window, "it has stopped", is_done);
    let talk = window.state.chatting.talk().unwrap();
    assert!(talk.trouble.is_none());
    assert_eq!(talk.session.talk.all.len(), 5);
}

#[test]
fn what_goes_wrong_is_said_and_can_be_tried_again() {
    let (_game, mut window, say, _asked) = talking("chat-trouble");
    say.send(r#"{"error":{"message":"Incorrect API key"}}"#.to_owned()).unwrap();
    send(&mut window, "Hello");
    wait_until(&mut window, "it fails", is_done);
    let trouble = window.state.chatting.talk().unwrap().trouble.as_ref().unwrap();
    assert_eq!(trouble.kind, Kind::Key);
    say.send(says("Hi.")).unwrap();
    choose_one(&mut window, "Try Again");
    wait_until(&mut window, "it works", is_done);
    let talk = window.state.chatting.talk().unwrap();
    assert!(talk.trouble.is_none());
    assert_eq!(talk.session.talk.all.len(), 2);
}

#[test]
fn chats_are_listed_renamed_and_deleted() {
    let (game, mut window, say, _asked) = talking("chat-list");
    for text in ["Older", "Newer"] {
        window.update(|app, tx| NewChat.run(app, tx));
        say.send(says("Yes.")).unwrap();
        send(&mut window, text);
        wait_until(&mut window, "it is answered", is_done);
    }
    let titles = |window: &Runtime<App>| {
        let all = window.state.chatting.listed.iter();
        all.map(|it| it.title.clone()).collect::<Vec<_>>()
    };
    let mut all = titles(&window);
    all.sort();
    assert_eq!(all, ["Newer", "Older"]);

    let id = |window: &Runtime<App>, title: &str| {
        let all = &window.state.chatting.listed;
        all.iter().find(|it| it.title == title).unwrap().id.clone()
    };
    let older = id(&window, "Older");
    window.update(|app, tx| app.open_chat(&older, tx));
    settle(&mut window);
    assert_eq!(window.state.chatting.talk().unwrap().id(), older);
    window.update(|app, _| app.chatting.has_list = true);
    settle(&mut window);
    let ask = |window: &mut Runtime<App>, chat: &str, name: &str| {
        let (x, y) = window.find(chat).unwrap();
        window.secondary_down(x, y);
        window.secondary_up(x, y);
        settle(window);
        choose(window, name);
    };
    ask(&mut window, &older, "Rename");
    window.state.chatting.renaming.as_mut().unwrap().1 = TextEdit::new("Oldest");
    window.update(|app, _| app.rename_chat());
    let newer = id(&window, "Newer");
    // It asks first, as nothing brings a chat back.
    ask(&mut window, &newer, "Delete…");
    press(&mut window, "Cancel");
    assert_eq!(titles(&window).len(), 2);
    window.update(|app, _| app.ask_to_delete_chat(&newer));
    settle(&mut window);
    press(&mut window, "Delete");
    assert_eq!(titles(&window), ["Oldest"]);

    // Closing a game closes its chats.
    window.update(|app, _| app.open_project(&game.0));
    settle(&mut window);
    assert!(window.state.chatting.talk().is_none());
    // `/clear` begins one, without sending anything.
    send(&mut window, "/clear");
    assert!(window.state.chatting.talk().is_none());
}

#[test]
fn context_is_added_by_typing_and_from_the_code() {
    let (_game, mut window, say, asked) = talking("chat-context");
    type_key(&mut window, Key::Text("Look at #hero".to_owned()));
    settle(&mut window);
    assert!(shows(&window, "hero.png"));
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    let attached = &window.state.chatting.attached;
    // The model sees a picture, and not only its name.
    assert!(matches!(&attached[..], [Attached::Picture(name, _)] if name == "hero.png"));
    assert_eq!(window.state.chatting.typed.text, "Look at #hero.png ");
    window.state.chatting.attached.clear();

    window.state.text_mut().unwrap().set_carets(&[[0, 10]]);
    window.update(|app, tx| AddToChat.run(app, tx));
    settle(&mut window);
    assert_eq!(window.state.chatting.attached.len(), 1);
    say.send(says("A number.")).unwrap();
    send(&mut window, "What is this?");
    wait_until(&mut window, "it is answered", is_done);
    let body = asked.recv().unwrap();
    assert!(body.contains("let x = 1;"), "{body}");

    // An error is sent at once, in a chat of its own.
    say.send(says("Fixed.")).unwrap();
    window.update(|app, tx| app.fix_in_chat("name error: `y` is not defined".to_owned(), tx));
    wait_until(&mut window, "it is fixed", is_done);
    let body = asked.recv().unwrap();
    assert!(body.contains("`y` is not defined") && !body.contains("What is this?"));
    assert!(window.state.chatting.attached.is_empty());
}

#[test]
fn a_model_and_a_mode_are_chosen() {
    let (_game, mut window, say, asked) = talking("chat-choices");
    window.update(|app, _| app.chatting.menu = Some(Menu::Models));
    settle(&mut window);
    let [x, y, wide, tall] = window.find_by_role("option", "huge").unwrap().rect;
    window.pointer_down(x + wide / 2.0, y + tall / 2.0);
    window.pointer_up(x + wide / 2.0, y + tall / 2.0);
    settle(&mut window);
    assert_eq!(window.state.chatting.chosen().unwrap().model, "huge");
    assert!(window.state.chatting.menu.is_none());

    window.update(|app, _| app.choose_mode(Mode::Ask));
    say.send(says("Yes.")).unwrap();
    send(&mut window, "Is it fun?");
    wait_until(&mut window, "it is answered", is_done);
    let body = asked.recv().unwrap();
    assert!(body.contains(r#""model":"huge""#) || body.contains(r#""model": "huge""#));

    // Without the provider there is nobody to talk to.
    let id = window.state.chatting.choices.added[0].provider.id.clone();
    window.update(|app, tx| {
        app.remove_provider(&id);
        app.new_chat(tx);
    });
    settle(&mut window);
    assert!(shows(&window, "Custom Endpoint"));
}

#[test]
fn it_is_shown_with_its_keys() {
    let game = Game::new("chat-keys");
    let mut window = window(Some(&game));
    assert!(!shows(&window, "OpenRouter"));
    // Control and Command on a Mac, Ctrl and Alt elsewhere.
    let is_mac = cfg!(target_os = "macos");
    let mods = Mods { cmd: true, ctrl: true, alt: !is_mac, logo: is_mac, shift: false };
    window.key(KeyEvent { key: Key::Command('i'), mods });
    settle(&mut window);
    assert!(shows(&window, "OpenRouter") && shows(&window, "Ollama"));
}

/// A Claude Code that isn't one, which plays what a test has written down.
#[cfg(unix)]
const CLAUDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../studio-chat/tests/claude.sh");

#[cfg(unix)]
#[test]
fn claude_code_is_added_and_asks_before_it_runs_a_command() {
    let game = Game::new("chat-claude");
    let folder = game.0.canonicalize().unwrap();
    let plays = std::path::PathBuf::from(format!("{}.play", folder.display()));
    _ = fs::remove_dir_all(&plays);
    fs::create_dir_all(&plays).unwrap();
    let before = main_of(&game);
    let command = r#"{"command":"make faster","description":"Make the hero faster"}"#;
    let steps = [
        "> Make it faster",
        r#"< {"type":"system","subtype":"init","session_id":"s1","model":"claude-large"}"#,
        r#"< {"type":"user","isReplay":true,"uuid":"u1","message":{"content":[]}}"#,
        r#"< {"type":"assistant","uuid":"a1","message":{"id":"m1","content":[{"type":"tool_use","id":"t1","name":"Bash","input":COMMAND}]}}"#,
        r#"< {"type":"stream_event","event":{"type":"message_stop"}}"#,
        r#"< {"type":"control_request","request_id":"r1","request":{"subtype":"hook_callback","callback_id":"before","input":{"tool_name":"Bash","tool_input":COMMAND,"tool_use_id":"t1"}}}"#,
        "> r1",
        r#"< {"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"Bash","input":COMMAND,"tool_use_id":"t1"}}"#,
        "> r2",
        "! echo 'let speed = 9;' > main.gs",
        r#"< {"type":"user","uuid":"u2","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"Done"}]}}"#,
        r#"< {"type":"assistant","uuid":"a2","message":{"id":"m2","content":[{"type":"text","text":"It is faster."}]}}"#,
        r#"< {"type":"result","is_error":false,"modelUsage":{"claude-large":{"contextWindow":200000}}}"#,
    ];
    let steps = steps.join("\n").replace("COMMAND", command) + "\n";
    fs::write(plays.join("1"), steps).unwrap();

    let mut window = window(Some(&game));
    window.update(|app, tx| Command::Panel(Panel::Chat).run(app, tx));
    settle(&mut window);
    assert!(shows(&window, "Add Claude Code"));
    // The one that may be on this computer is never asked for anything.
    window.update(|app, _| {
        app.sample_adding("claude-code");
        app.chatting.adding.as_mut().unwrap().url = TextEdit::new(CLAUDE);
    });
    settle(&mut window);
    assert!(shows(&window, "Program"));
    choose_one(&mut window, "Add");
    wait_until(&mut window, "it is added", |app| {
        let why = app.chatting.adding.as_ref().and_then(|it| it.why.as_ref());
        assert_eq!(why, None);
        !app.chatting.choices.added.is_empty()
    });
    let added = &window.state.chatting.choices.added[0];
    assert_eq!(added.opened, studio_chat::Opened::Account("ada@example.com".to_owned()));
    assert_eq!(window.state.chatting.chosen().unwrap().model, "default");

    send(&mut window, "Make it faster");
    wait_until(&mut window, "it asks", |app| {
        let running = app.chatting.talk().and_then(|it| it.running.as_ref());
        running.is_some_and(|it| it.leave.is_some())
    });
    settle(&mut window);
    assert!(shows(&window, "Run this command?") && shows(&window, "make faster"));
    assert_eq!(main_of(&game), before);
    choose_one(&mut window, "Allow");
    wait_until(&mut window, "the answer is there", is_done);
    settle(&mut window);
    assert!(shows(&window, "It is faster.") && shows(&window, "Make the hero faster"));
    assert_eq!(main_of(&game), "let speed = 9;\n");

    // It is known how much it can read, and where the conversation goes on.
    let chat = &window.state.chatting;
    assert_eq!(chat.choices.added[0].models[0].room, Some(200_000));
    assert_eq!(chat.talk().unwrap().session.thread.as_ref().unwrap().id, "s1");
    // What the command changed is undone like any other change.
    window.update(|app, _| app.undo_changes(None));
    assert_eq!(main_of(&game), before);
    let given = fs::read_to_string(plays.join("1.args")).unwrap();
    assert!(given.contains(crate::chatting::TOOLS), "{given}");
    fs::remove_dir_all(&plays).unwrap();
}
