//! Functions of a game that wait, for a time or for a server, while the game goes on.

use lumen::engine::{Engine, Nowhere, SIZE};
use lumen::game::Game;
use lumen::gamepad::Pads;
use lumen::paint::software::Software;
use lumen::sound::Sound;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

struct Played {
    folder: PathBuf,
    game: Game,
}

impl Played {
    fn new(name: &str, program: &str) -> Played {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let painter = Box::new(Software::new(SIZE[0] as u32, SIZE[1] as u32));
        let sound = Sound::new(true);
        let engine =
            Engine::new(folder.clone(), painter, Box::new(Nowhere), Pads::none(), sound, SIZE);
        let mut played = Played { folder, game: Game::new(engine, true) };
        std::fs::write(played.folder.join("main.gs"), program).unwrap();
        played.game.start(&played.folder.join("main.gs"));
        played
    }

    /// Goes on for a tenth of a second.
    fn frame(&mut self) {
        self.game.frame_after(0.1, SIZE.map(|side| side as u32));
    }

    /// What the game wrote into its folder.
    fn note(&self) -> String {
        std::fs::read_to_string(self.folder.join("note")).unwrap_or_default()
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn program(folder: &str, rest: &str) -> String {
    format!(
        "import \"ghost:file\";\nimport {{ wait }} from \"ghost:timer\";\n\
         function note(text) {{ file.write(\"{folder}/note\", text); }}\n{rest}"
    )
}

fn place(name: &str) -> String {
    let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
    folder.to_string_lossy().replace('\\', "/")
}

#[test]
fn a_scene_waits_while_the_game_goes_on() {
    let rest = "let frames = 0;
        async function scene() { await wait(250); note(`after ${frames}`); }
        function load() { scene(); }
        function update(dt) { frames += 1; }";
    let mut played = Played::new("scene", &program(&place("scene"), rest));
    played.frame();
    played.frame();
    assert_eq!(played.note(), "");
    played.frame();
    // The third frame has only begun.
    assert_eq!(played.note(), "after 2");
}

#[test]
fn what_fails_later_is_reported() {
    let rest = "async function load() { await wait(150); missing(); }";
    let mut played = Played::new("late", &program(&place("late"), rest));
    played.frame();
    assert!(!played.game.has_report());
    played.frame();
    assert!(played.game.has_report());
}

#[test]
fn a_file_can_wait_before_it_has_everything() {
    let rest = "await wait(150);\nlet load = function () { note(\"loaded\"); };";
    let mut played = Played::new("slow", &program(&place("slow"), rest));
    played.frame();
    assert_eq!(played.note(), "");
    played.frame();
    assert_eq!(played.note(), "loaded");
}

#[test]
fn a_server_is_asked() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let answering = std::thread::spawn(move || {
        let (mut asked, _) = server.accept().unwrap();
        let mut question = [0; 1024];
        _ = asked.read(&mut question).unwrap();
        asked.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"best\": 7}").unwrap();
    });
    let rest = format!(
        "import {{ fetch }} from \"ghost:http\";
        async function load() {{
            let answer = await fetch(\"http://{address}/scores\");
            note(`${{answer.json().best}}`);
        }}"
    );
    let mut played = Played::new("fetch", &program(&place("fetch"), &rest));
    for _ in 0..200 {
        played.frame();
        if !played.note().is_empty() || played.game.has_report() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(played.note(), "7");
    answering.join().unwrap();
}
