//! Talks to `lumen mcp` as an editor does.

use rune_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Talk {
    server: Child,
    say: Option<ChildStdin>,
    hear: BufReader<ChildStdout>,
    folder: PathBuf,
}

impl Drop for Talk {
    fn drop(&mut self) {
        _ = self.server.kill();
        _ = self.server.wait();
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

const NEW: &str = r#""_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}}"#;

impl Talk {
    fn new(name: &str, files: &[(&str, &str)]) -> Talk {
        let folder = std::env::temp_dir().join(format!("lumen-mcp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let mut server = Command::new(env!("CARGO_BIN_EXE_lumen"))
            .arg("mcp")
            .current_dir(&folder)
            .env("LUMEN_HEADLESS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let say = server.stdin.take();
        let hear = BufReader::new(server.stdout.take().unwrap());
        Talk { server, say, hear, folder }
    }

    fn say(&mut self, line: &str) {
        let line = line.replace('\n', " ");
        writeln!(self.say.as_mut().unwrap(), "{line}").unwrap();
    }

    fn ask(&mut self, line: &str) -> Value {
        self.say(line);
        let mut answer = String::new();
        self.hear.read_line(&mut answer).unwrap();
        rune_json::parse_owned(&answer).unwrap_or_else(|why| panic!("{why}: {answer}"))
    }

    /// Uses a tool. Answers what it said, whether that is an error, and how many pictures came.
    fn call(&mut self, tool: &str, given: &str) -> (String, bool, usize) {
        let answer = self.ask(&format!(
            r#"{{"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {{"name": "{tool}", "arguments": {given}, {NEW}}}}}"#
        ));
        let result = &answer["result"];
        let blocks = result["content"].as_array().unwrap_or_else(|| panic!("{answer:?}"));
        let of =
            |sort: &'static str| blocks.iter().filter(move |it| it["type"].as_str() == Some(sort));
        for picture in of("image") {
            // How every PNG begins, in base 64.
            assert!(picture["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
        }
        let text: Vec<&str> = of("text").filter_map(|it| it["text"].as_str()).collect();
        (text.join("\n"), result["isError"] == true, of("image").count())
    }
}

const GAME: &str = "import \"lumen:canvas\";
let x = 10;
function load() { console.log(\"ready\"); }
function update(dt) { if (x > 200) { console.log(\"far\", 1 / nothing); } }
function keypressed(key) { x += 100; console.log(\"pressed\", key); }
function draw() { canvas.filledRectangle(x, 10, 20, 20); }
";

#[test]
fn every_version_is_spoken() {
    let mut talk = Talk::new("versions", &[]);
    let found = talk.ask(&format!(
        r#"{{"jsonrpc": "2.0", "id": "a", "method": "server/discover", "params": {{{NEW}}}}}"#
    ));
    assert_eq!(found["id"].as_str(), Some("a"));
    let result = &found["result"];
    assert_eq!(result["supportedVersions"][0].as_str(), Some("2026-07-28"));
    assert_eq!(result["resultType"].as_str(), Some("complete"));
    assert!(result["capabilities"].get("tools").is_some());

    let other = NEW.replace("2026-07-28", "2030-01-01");
    let wrong = talk.ask(&format!(
        r#"{{"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {{{other}}}}}"#
    ));
    assert_eq!(wrong["error"]["code"].as_i64(), Some(-32022));
    assert_eq!(wrong["error"]["data"]["requested"].as_str(), Some("2030-01-01"));

    // One from before that.
    let hello = r#"{"jsonrpc": "2.0", "id": 0, "method": "initialize", "params":
        {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "a", "version": "1"}}}"#;
    let hello = talk.ask(hello);
    assert_eq!(hello["result"]["protocolVersion"].as_str(), Some("2025-06-18"));
    assert_eq!(hello["result"]["serverInfo"]["name"].as_str(), Some("lumen"));
    talk.say(r#"{"jsonrpc": "2.0", "method": "notifications/initialized"}"#);
    let tools = talk.ask(r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}"#);
    assert_eq!(tools["result"]["tools"].as_array().map(<[_]>::len), Some(11));
    assert!(tools["result"].get("resultType").is_none());
    let pong = talk.ask(r#"{"jsonrpc": "2.0", "id": 2, "method": "ping"}"#);
    assert_eq!(pong["result"].as_object().map(<[_]>::len), Some(0));

    let code = |answer: Value| answer["error"]["code"].as_i64();
    assert_eq!(code(talk.ask("{")), Some(-32700));
    assert_eq!(code(talk.ask(r#"{"jsonrpc": "2.0", "id": 3}"#)), Some(-32600));
    assert_eq!(code(talk.ask(r#"{"jsonrpc": "2.0", "id": 3, "method": "dance"}"#)), Some(-32601));
    let unknown =
        r#"{"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "dance"}}"#;
    assert_eq!(code(talk.ask(unknown)), Some(-32602));

    // It ends when nobody has more to say.
    talk.say = None;
    assert!(talk.server.wait().unwrap().success());
}

#[test]
fn a_game_is_played() {
    let mut talk = Talk::new("play", &[("main.gs", GAME)]);
    let (said, is_error, pictures) = talk.call("play_game", "{}");
    assert!(said.starts_with("The game is running, 1.0 seconds in."), "{said}");
    assert!(said.ends_with("Printed:\n\nready"), "{said}");
    assert_eq!((is_error, pictures), (false, 1));

    let on = r#"{"continue": true, "steps": [{"action": "press", "key": "right"},
        {"action": "picture"}, {"action": "wait", "seconds": 0.5}, {"action": "picture"}]}"#;
    let (said, _, pictures) = talk.call("play_game", on);
    assert!(said.contains("1.6 seconds in") && said.ends_with("pressed Right"), "{said}");
    assert_eq!(pictures, 2);

    // The second time it goes too far, and fails.
    let (said, is_error, pictures) = talk.call("play_game", on);
    assert!(said.starts_with("The game stopped with an error."), "{said}");
    assert!(said.contains("no variable called `nothing`"), "{said}");
    assert_eq!((is_error, pictures), (false, 0));
    let (said, is_error, _) = talk.call("play_game", on);
    assert!(is_error && said.starts_with("no game is running"), "{said}");

    let (said, is_error, _) =
        talk.call("play_game", r#"{"steps": [{"action": "press", "key": "Rigth"}]}"#);
    assert!(is_error);
    assert_eq!(said, "step 1: there is no key `Rigth`; did you mean `Right`?");
}

#[test]
fn mistakes_are_found_in_every_file() {
    let map = r#"{"version": 1, "width": 1, "height": 1, "tileWidth": 8, "tileHeight": 8, "layers":
        [{"name": "Ground", "type": "tiles", "tileset": "gone.tiles", "rows": ["0"]}]}"#;
    let game = GAME.replace("x = 10", "x=10");
    let mut talk = Talk::new("check", &[("main.gs", &game), ("a.map", map), ("b.sound", "{}")]);
    let (said, is_error, _) = talk.call("check_game", "{}");
    assert!(!is_error && said.starts_with("3 problems in 3 files:"), "{said}");
    assert!(said.contains("no variable called `nothing`") && said.contains("main.gs:4:"), "{said}");
    assert!(said.contains("`a.map`: there is no `gone.tiles`"), "{said}");
    assert!(said.contains("`b.sound`: "), "{said}");

    let (said, ..) = talk.call("format_code", r#"{"path": "main.gs"}"#);
    assert_eq!(said, "Formatted `main.gs`.");
    let (said, ..) = talk.call("format_code", r#"{"path": "main.gs"}"#);
    assert_eq!(said, "`main.gs` was formatted already.");
}

#[test]
fn names_are_checked_in_a_game_of_scenes() {
    let main = "import { game } from \"lumen:scene\";\n\ngame.first = \"harbor\";\n";
    let orc = "import { Entity } from \"lumen:scene\";\n\nexport class Orc extends Entity {}\n";
    let map = r#"{"version": 1, "width": 1, "height": 1, "tileWidth": 8, "tileHeight": 8, "layers":
        [{"name": "All", "type": "objects", "objects": [{"name": "A", "kind": "Orc", "x": 0, "y": 0},
        {"name": "B", "kind": "Ork", "x": 0, "y": 0}, {"name": "C", "kind": "", "x": 0, "y": 0}]}]}"#;
    let files = [
        ("main.gs", main),
        ("entities/orc.gs", orc),
        ("entities/big-orc.gs", &orc.replace("Orc", "BigOrk")),
        ("scenes/harbor.map", map),
    ];
    let mut talk = Talk::new("names", &files);
    let (said, ..) = talk.call("check_game", "{}");
    assert!(said.starts_with("2 problems in 4 files:"), "{said}");
    assert!(said.contains("`entities/big-orc.gs` has no class `BigOrc`"), "{said}");
    let wanted = "`scenes/harbor.map`: `B` is a `Ork`, which is no entity; did you mean `orc`?";
    assert!(said.contains(wanted), "{said}");
}

#[test]
fn a_tileset_has_its_image_and_a_map_its_tileset() {
    let mut talk = Talk::new("inside", &[("main.gs", "function draw() {}\n")]);
    let drawn = r##"{"path": "art/ground.tiles", "palette": {"a": "#ffcc00"},
        "frames": [{"rows": ["aa..", "aa.."]}]}"##;
    let (said, is_error, pictures) = talk.call("write_sprite", drawn);
    assert!(!is_error && pictures == 1, "{said}");
    let set = r#"{"path": "art/ground.tiles", "text":
        "{\"version\": 1, \"image\": \"sheet.png\", \"tileWidth\": 2, \"tileHeight\": 2, \"solid\": [0]}"}"#;
    assert_eq!(talk.call("write_resource", set).0, "Saved `art/ground.tiles`.");
    let (said, ..) = talk.call("view_file", r#"{"path": "art/ground.tiles"}"#);
    assert!(said.contains("2 tiles of 2 by 2 pixels") && said.contains("Solid: 0"), "{said}");
    let map = r#"{"path": "town.map", "add": ["art/ground.tiles"], "text":
        "{\"version\": 1, \"width\": 1, \"height\": 1, \"tileWidth\": 2, \"tileHeight\": 2, \"layers\": [{\"name\": \"a\", \"type\": \"tiles\", \"tileset\": \"ground.tiles\", \"rows\": [\"1\"]}]}"}"#;
    let (said, is_error, _) = talk.call("write_resource", map);
    assert!(!is_error, "{said}");
    assert_eq!(said, "Created `town.map`. It has its own copy of `ground.tiles` now.");
    std::fs::remove_file(talk.folder.join("art/ground.tiles")).unwrap();
    let (said, ..) = talk.call("read_resource", r#"{"path": "town.map"}"#);
    assert!(said.ends_with("Inside of the file: `ground.tiles`."), "{said}");
    assert_eq!(talk.call("check_game", "{}").0, "No problems in 2 files.");
    assert!(!talk.call("view_file", r#"{"path": "town.map"}"#).0.contains("missing"));
    // What a game couldn't read is not written.
    let wrong = r#"{"path": "town.map", "text": "{}"}"#;
    assert!(talk.call("write_resource", wrong).1);
    let (said, is_error, _) = talk.call("write_resource", r#"{"path": "new.tiles"}"#);
    assert!(is_error && said.contains("needs an image"), "{said}");
}

#[test]
fn sprites_are_drawn_and_read() {
    let mut talk = Talk::new("draw", &[("main.gs", "")]);
    let two = r##"{"path": "art/coin.sprite", "palette": {"a": "#ffcc00", "b": "#805000"},
        "frames": [{"rows": [".aa.", "abba", ".aa."]}, {"rows": ["..a.", "..b.", "..a."], "duration": 50}],
        "animations": [{"name": "spin", "from": 0, "to": 1, "direction": "ping-pong"}]}"##;
    let (said, is_error, pictures) = talk.call("write_sprite", two);
    assert!(!is_error, "{said}");
    assert!(said.contains("4 by 3 pixels, 2 frames. Animation `spin`: frames 0 to 1"), "{said}");
    assert_eq!(pictures, 1);

    let (said, ..) = talk.call("read_sprite", r#"{"path": "art/coin.sprite"}"#);
    let sprite = rune_json::parse_owned(&said).unwrap();
    assert_eq!(sprite["frames"][0]["rows"][1].as_str(), Some("abba"));
    assert_eq!(sprite["frames"][1]["duration"].as_i64(), Some(50));
    assert_eq!(sprite["palette"]["b"].as_str(), Some("#805000"));

    // Another layer goes over the first, which stays as it is.
    let more = two.replace("\"path\"", "\"layer\": \"Shine\", \"path\"").replace("abba", "a..a");
    let (said, ..) = talk.call("write_sprite", &more);
    assert!(said.contains("Layers from the bottom: `Layer 1`, `Shine`."), "{said}");
    let (said, is_error, _) = talk.call("write_sprite", two);
    assert!(is_error && said.contains("say which `layer` to draw on"), "{said}");
    let (said, ..) = talk.call("read_sprite", r#"{"path": "art/coin.sprite"}"#);
    assert!(said.contains("abba"), "{said}");
    assert_eq!(talk.call("view_file", r#"{"path": "art/coin.sprite"}"#).2, 1);
    assert!(talk.call("check_game", "{}").0.starts_with("No problems in 2 files"));

    let (said, is_error, _) = talk.call("write_sprite", &two.replace("abba", "abca"));
    assert!(is_error);
    assert_eq!(said, "frame 0, row 1 has the letter `c`, which isn't in `palette`");
}

#[test]
fn nothing_is_written_elsewhere() {
    let mut talk = Talk::new("outside", &[("one/main.gs", ""), ("two/main.gs", "")]);
    for path in ["../coin.png", "/tmp/coin.png", "one/../../coin.png"] {
        let given = format!(
            r##"{{"path": "{path}", "palette": {{"a": "#fff"}}, "frames": [{{"rows": ["a"]}}]}}"##
        );
        let (said, is_error, _) = talk.call("write_sprite", &given);
        assert!(is_error && said.contains("is outside of"), "{said}");
    }
    let (said, is_error, _) = talk.call("check_game", "{}");
    assert!(is_error);
    assert_eq!(said, "there are several games; say which `game`: `one`, `two`");
    assert!(!talk.call("check_game", r#"{"game": "two"}"#).1);
    let (said, ..) = talk.call("create_game", r#"{"name": "three", "start": "player"}"#);
    assert!(said.starts_with("Created `three` with 5 files"), "{said}");
    assert!(said.contains("- `three/scenes/start.map`"), "{said}");
    let (said, is_error, _) = talk.call("check_game", r#"{"game": "three"}"#);
    assert!(!is_error && said == "No problems in 5 files.", "{said}");
}

#[test]
fn objects_are_held_to_the_classes_of_the_game() {
    let map = |kind: &str, value: &str| {
        format!(
            r#"{{"version": 1, "width": 1, "height": 1, "tileWidth": 2, "tileHeight": 2, "layers": [
            {{"name": "a", "type": "objects", "objects": [{{"name": "Anna", "kind": "{kind}", "x": 1, "y": 1,
            "values": {{"{value}": 9}}}}]}}]}}"#
        )
    };
    let snail = "import { Entity } from \"lumen:scene\";\n\n\
        export class Snail extends Entity {\n    static sprite = \"snial\";\n\n    health = 3;\n}\n";
    let files = [
        ("main.gs", "import { game } from \"lumen:scene\";\n\ngame.first = \"fine\";\n"),
        ("entities/snail.gs", snail),
        ("scenes/fine.map", &map("Snail", "health")),
        ("scenes/bad.map", &map("Snial", "health")),
        ("scenes/other.map", &map("Snail", "helth")),
        ("elsewhere.map", &map("Door", "")),
    ];
    let mut talk = Talk::new("entities", &files);
    let (said, is_error, _) = talk.call("check_game", "{}");
    assert!(!is_error, "{said}");
    for it in [
        "3 problems in 6 files",
        "`entities/snail.gs`: can't find the sprite `snial`; Lumen looks for `snial.sprite` in `sprites`",
        "`scenes/bad.map`: `Anna` is a `Snial`, which is no entity; did you mean `snail`?",
        "`scenes/other.map`: `Anna` has a value `helth`, but `Snail` doesn't. Did you mean `health`?",
    ] {
        assert!(said.contains(it), "{it} isn't in:\n{said}");
    }

    // The same from a terminal, where a script sees it from what the program ends with.
    let check =
        || Command::new(env!("CARGO_BIN_EXE_lumen")).arg("check").arg(&talk.folder).output();
    let out = check().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim_end(), said.trim_end());
    assert_eq!(out.status.code(), Some(1));
    for wrong in ["bad", "other"] {
        std::fs::remove_file(talk.folder.join(format!("scenes/{wrong}.map"))).unwrap();
    }
    let snail = snail.replace("    static sprite = \"snial\";\n\n", "");
    std::fs::write(talk.folder.join("entities/snail.gs"), snail).unwrap();
    let out = check().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "No problems in 4 files.\n");
    assert_eq!(out.status.code(), Some(0));
}
