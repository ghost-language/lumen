//! Chats that nobody had, for pictures of the window.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;

use rune_json::parse_owned;
use studio_chat::speak::Used;
use studio_chat::{
    Added, Call, Chosen, Conversation, Done, Kind, Listed, Message, Model, Opened, Provider,
    Session, Trouble, provider,
};
use studio_core::Panel;

use super::{Attached, Menu, Running, Talk, blocks, compared, now};
use crate::app::App;

const ANSWER: &str = "The hero now has a dash. Press **Shift** while walking to move at three times \
the speed for 0.15 seconds, then wait 0.6 seconds for the next one.\n\n- `player.gs` has the \
timers and the speed\n- `sounds.gs` plays a short sweep when a dash starts\n\n```ghost\nif \
(keyboard.isPressed('shift') && this.rest <= 0) {\n  this.dash = 0.15;\n  this.rest = \
0.6;\n}\n```\n\nI played it for four seconds. The dash stops at walls, and nothing was \
reported.";

fn call(id: &str, name: &str, given: &str) -> Call {
    Call {
        id: id.to_owned(),
        name: name.to_owned(),
        given: parse_owned(given).map_err(|it| it.to_string()),
    }
}

fn done(id: &str, name: &str, text: &str) -> Done {
    let (id, name, text) = (id.to_owned(), name.to_owned(), text.to_owned());
    Done { id, name, text, pictures: Vec::new(), is_error: false }
}

fn model(id: &str, name: &str, room: u64, thinks: bool) -> Model {
    let efforts = ["low", "medium", "high"].map(str::to_owned);
    let efforts = if thinks { efforts.to_vec() } else { Vec::new() };
    Model { name: name.to_owned(), room: Some(room), efforts, ..Model::named(id) }
}

/// One that is listed, and was changed some days ago.
fn listed(id: &str, title: &str, days: u64) -> Listed {
    let changed = now().saturating_sub(days * 86_400 + 90);
    Listed { id: id.to_owned(), title: title.to_owned(), changed }
}

fn talk(all: Vec<Message>) -> Talk {
    let mut talk = Conversation::default();
    talk.all = all;
    let listed = listed("dash", "Add a dash to the hero", 0);
    Talk::new(Session { listed, game: PathBuf::new(), chosen: None, talk, thread: None })
}

fn running(text: &str, doing: Option<&str>, leave: Option<Call>) -> Running {
    let ((more, _), (tell, events)) = (channel(), channel());
    // As long as somebody could say more, it goes on.
    std::mem::forget(tell);
    Running {
        events,
        more,
        stop: Arc::default(),
        text: text.into(),
        thoughts: String::new(),
        steps: Vec::new(),
        doing: doing.map(str::to_owned),
        leave: leave.map(|it| (it, channel().0)),
        waiting: Vec::new(),
        calls: Vec::new(),
        is_claude: false,
    }
}

impl App {
    /// Has some providers, and the chat in sight.
    pub fn sample_chat(&mut self) {
        let of = |id: &str, opened: Opened, models: Vec<Model>| {
            let maker = provider::maker(id).unwrap_or(&provider::MAKERS[0]);
            Added { provider: Provider::of(maker), opened, models }
        };
        let choices = &mut self.chatting.choices;
        choices.added = vec![
            of(
                "anthropic",
                Opened::Key,
                vec![
                    model("large", "Large", 1_000_000, true),
                    model("medium", "Medium", 1_000_000, true),
                    model("small", "Small", 200_000, false),
                ],
            ),
            of(
                "openai",
                Opened::Account("ada@example.com".to_owned()),
                vec![model("coder", "Coder", 400_000, true), model("mini", "Mini", 400_000, true)],
            ),
            of("ollama", Opened::Free, vec![model("local:30b", "local:30b", 32_000, false)]),
        ];
        let (provider, model) = ("anthropic".to_owned(), "large".to_owned());
        choices.chosen = Some(Chosen { provider, model, effort: Some("high".to_owned()) });
        self.show("player.gs");
        self.make_room_for_chat();
        self.reveal(Panel::Chat);
    }

    /// The same with a conversation in which two files were changed.
    pub fn sample_talk(&mut self) {
        self.sample_chat();
        let context = "<mode>agent</mode>\n<open path=\"player.gs\"/>\n".to_owned();
        let text = "Let the hero dash with Shift, with a short cooldown and a sound".to_owned();
        let calls = vec![
            call("1", "read_file", r#"{"path": "player.gs"}"#),
            call("2", "search_docs", r#"{"words": "keyboard isPressed"}"#),
        ];
        let edits = vec![
            call("3", "edit_file", r#"{"path": "player.gs", "old": "a", "new": "a\nb\nc"}"#),
            call("4", "edit_file", r#"{"path": "sounds.gs", "old": "a", "new": "a\nb"}"#),
            call("5", "check_game", "{}"),
            call("6", "play_game", r#"{"steps": []}"#),
        ];
        let raw = None;
        let thoughts = "The player moves in update, so the dash has to go in there.".to_owned();
        let text_of = |it: &str| it.to_owned();
        let all = vec![
            Message::User { text, context, pictures: Vec::new() },
            Message::Model { text: String::new(), thoughts, calls, raw: raw.clone() },
            Message::Done(vec![
                done("1", "read_file", "1 import \"ghost:math\";"),
                done("2", "search_docs", "keyboard.isPressed(key)"),
            ]),
            Message::Model {
                text: text_of(
                    "The player’s speed is set in one place, so I’ll add the dash there.",
                ),
                thoughts: String::new(),
                calls: edits,
                raw: raw.clone(),
            },
            Message::Done(vec![
                done("3", "edit_file", "Replaced."),
                done("4", "edit_file", "Replaced."),
                done("5", "check_game", "No problems found."),
                done("6", "play_game", "It ran for 4 seconds."),
            ]),
            Message::Model {
                text: ANSWER.to_owned(),
                thoughts: String::new(),
                calls: Vec::new(),
                raw,
            },
        ];
        let mut talk = talk(all);
        talk.used = Some(Used { read: 61_000, known: 50_000, written: 2_000 });
        let folder = self.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
        let read = |path: &str| std::fs::read_to_string(folder.join(path)).unwrap_or_default();
        let after = read("player.gs")
            .replace("  speed = 52;\n", "  speed = 52;\n  dash = 0;\n  rest = 0;\n");
        let after = after.replace(
            "  input() {\n",
            "  input() {\n    if (keyboard.isPressed('shift') && this.rest <= 0) {\n      this.dash = 0.15;\n      this.rest = 0.6;\n    }\n\n",
        );
        let sounds = read("sounds.gs");
        let more = format!("{sounds}\nexport const DASH = sound.load(\"sounds/dash.sfx\");\n");
        talk.changes = vec![
            compared("player.gs", Some(read("player.gs").as_bytes()), Some(after.as_bytes())),
            compared("sounds.gs", Some(sounds.as_bytes()), Some(more.as_bytes())),
        ];
        self.chatting.listed = vec![
            talk.session.listed.clone(),
            listed("2", "Why does the camera jitter near walls?", 0),
            listed("3", "Plan a save system", 3),
            listed("4", "Balance the first boss", 5),
            listed("5", "Explain how battles choose a target", 19),
        ];
        self.chatting.shown = Some("dash".to_owned());
        self.chatting.talks.push(talk);
        self.show_diffs();
    }

    /// The same while the model still works on it. It asks for something, if it is to.
    pub fn sample_answering(&mut self, asks: bool) {
        self.sample_talk();
        let Some(talk) = self.chatting.talk_mut() else { return };
        talk.session.talk.all.truncate(if asks { 4 } else { 3 });
        talk.blocks = blocks::blocks(&talk.session.talk);
        let play = call("6", "play_game", "{}");
        let now = if asks { None } else { Some("Editing sounds.gs") };
        let mut running = running("", now, asks.then_some(play));
        if asks {
            talk.blocks.pop();
        } else {
            let edit =
                call("3", "edit_file", r#"{"path": "player.gs", "old": "a", "new": "a\nb"}"#);
            running.steps = vec![blocks::used(&edit, Some(&done("3", "edit_file", "Replaced.")))];
            running.waiting = vec![Message::user("Make the cooldown half as long")];
        }
        talk.running = Some(running);
    }

    /// The same while Claude Code wants to run a command.
    pub fn sample_command(&mut self) {
        self.sample_answering(true);
        let given = r#"{"command": "git log --oneline -5 -- player.gs", "about": "Look at what was changed in the player"}"#;
        let running = self.chatting.talk_mut().and_then(|it| it.running.as_mut());
        if let Some(running) = running {
            running.leave = Some((call("6", "run_command", given), channel().0));
        }
    }

    /// The same after something went wrong.
    pub fn sample_trouble(&mut self) {
        self.sample_talk();
        let Some(talk) = self.chatting.talk_mut() else { return };
        talk.session.talk.all.truncate(1);
        talk.blocks = blocks::blocks(&talk.session.talk);
        talk.changes.clear();
        let why = "Anthropic didn’t accept the API key. Check it in Manage Models";
        talk.trouble = Some(Trouble::new(Kind::Key, why));
    }

    /// The same while something is typed and a menu is open.
    pub fn sample_writing(&mut self, typed: &str, menu: Option<Menu>) {
        self.chatting.typed = rune::TextEdit::new(typed);
        self.chatting.typed.set_selection(typed.len(), typed.len());
        self.chatting.attached = vec![Attached::File("sounds.gs".to_owned()), Attached::Problems];
        self.chatting.menu = menu;
    }
}
