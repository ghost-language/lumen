//! Plays small games that are made of scenes, each in a folder of its own.

use super::*;
use crate::engine::{Nowhere, SIZE};
use crate::game::Game;
use crate::gamepad::Pads;
use crate::paint::software::Software;
use crate::sound::Sound;
use std::path::PathBuf;

/// What every game here has, so that a test can read what has happened.
const LOG: &str = "export const log = [];\nexport function note(text) { log.push(text); }\n";

const MAIN: &str = "import { game } from \"lumen:scene\";\ngame.first = \"harbor\";\n";

struct Played {
    folder: PathBuf,
    game: Game,
    engine: Rc<Engine>,
}

impl Played {
    /// A game of these files, with `harbor` as the objects on `scenes/harbor.map`.
    fn new(name: &str, harbor: &str, files: &[(&str, &str)]) -> Played {
        let folder =
            std::env::temp_dir().join(format!("lumen-scene-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let painter = Box::new(Software::new(SIZE[0] as u32, SIZE[1] as u32));
        let (pads, sound) = (Pads::none(), Sound::new(true));
        let engine = Engine::new(folder.clone(), painter, Box::new(Nowhere), pads, sound, SIZE);
        let mut played = Played { folder, game: Game::new(engine.clone(), true), engine };
        played.write("scripts/log.gs", LOG);
        played.write("main.gs", MAIN);
        played.write(
            "scenes/harbor.map",
            &format!(
                r#"{{"version": 1, "width": 20, "height": 10, "tileWidth": 16, "tileHeight": 16,
                "layers": [{{"name": "All", "type": "objects", "objects": [{harbor}]}}]}}"#
            ),
        );
        let all = files.iter().filter(|(name, _)| name.ends_with(".gs"));
        all.for_each(|(name, text)| played.write(name, text));
        let pictures = files.iter().filter(|(name, _)| name.ends_with(".png"));
        for (name, size) in pictures {
            let side: u32 = size.parse().unwrap();
            let pixels = [255, 0, 0, 255].repeat((side * side) as usize);
            played.place(name);
            let picture = crate::picture::encode(side, side, &pixels).unwrap();
            std::fs::write(played.folder.join(name), picture).unwrap();
        }
        played.game.start(&played.folder.join("main.gs"));
        played
    }

    fn place(&self, name: &str) {
        std::fs::create_dir_all(self.folder.join(name).parent().unwrap()).unwrap();
    }

    fn write(&self, name: &str, text: &str) {
        self.place(name);
        let text = text.replace("LOG", "import { note } from \"../scripts/log\";");
        std::fs::write(self.folder.join(name), text).unwrap();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.game.frame_after(0.1, SIZE.map(|side| side as u32));
        }
    }

    /// Updates the scenes as a frame does, and answers what was wrong with its help.
    fn mistake(&mut self) -> String {
        let run = self.engine.scenes.borrow().as_ref().unwrap()[0].clone();
        let fault = self.game.ghost.call_kept(&run, &[0.1.into()]).expect_err("it has to fail");
        format!("{}; {}", fault.message, fault.help.unwrap_or_default())
    }

    fn read(&mut self, text: &str) -> String {
        let text = format!(
            "import {{ game }} from \"lumen:scene\";\nimport {{ log }} from \"./scripts/log\";\n{text}"
        );
        match self.game.ghost.evaluate("main.gs", &text) {
            Ok(answer) => answer.unwrap_or_default(),
            Err(faults) => faults[0].message.to_string(),
        }
    }

    fn log(&mut self) -> String {
        assert!(!self.game.has_report(), "it has a report");
        self.read("let all = log.join(\" \"); while (!log.isEmpty()) { log.pop(); } all")
            .trim_matches('"')
            .to_owned()
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn object(name: &str, kind: &str, at: [i32; 2], values: &str) -> String {
    let [x, y] = at;
    format!(r#"{{"name": "{name}", "kind": "{kind}", "x": {x}, "y": {y}, "values": {{{values}}}}}"#)
}

/// Notes everything that happens to it.
fn noting(class: &str, parent: &str, more: &str) -> String {
    format!(
        "LOG\nimport {{ {parent} }} from \"lumen:scene\";\nexport class {class} extends {parent} {{\n\
         begin() {{ note(\"{class}.begin\"); {more} }}\nupdate(dt) {{ note(\"{class}.update\"); }}\n\
         draw() {{ note(\"{class}.draw\"); }}\nend() {{ note(\"{class}.end\"); }}\n}}\n"
    )
}

#[test]
fn everything_happens_in_its_order() {
    let wind = noting("Wind", "Script", "");
    let hat = noting("Hat", "Script", "");
    let sun = noting("Sun", "Script", "") + "export const sun = new Sun();\n";
    let orc = "import { Hat } from \"../../scripts/hat\";\n".to_owned()
        + &noting("Orc", "Entity", "this.add(new Hat());");
    let harbor = "import { Wind } from \"../scripts/wind\";\n".to_owned()
        + &noting("Harbor", "Scene", "this.add(new Wind());");
    let orc = orc.replace("LOG", "import { note } from \"../../scripts/log\";");
    let main = "import { game } from \"lumen:scene\";\nimport { sun } from \"./scripts/sun\";\n\
        import { note } from \"./scripts/log\";\ngame.first = \"harbor\";\ngame.add(sun);\n\
        function load() { note(\"load\"); }\nfunction update(dt) { note(\"update\"); }\n\
        function draw() { note(\"draw\"); }\n";
    let mut played = Played::new(
        "order",
        &object("One", "Orc", [20, 20], ""),
        &[
            ("main.gs", main),
            ("scripts/wind.gs", &wind),
            ("scripts/hat.gs", &hat),
            ("scripts/sun.gs", &sun),
            ("entities/enemies/orc.gs", &orc),
            ("scenes/harbor.gs", &harbor),
            ("scenes/cave.gs", &noting("Cave", "Scene", "")),
        ],
    );
    let updates = "update Sun.update Harbor.update Wind.update Orc.update Hat.update";
    let draws = "Orc.draw Hat.draw Harbor.draw Wind.draw Sun.draw draw";
    assert_eq!(played.log(), "load");
    played.frames(1);
    let begins = "Orc.begin Hat.begin Harbor.begin Wind.begin";
    let first = updates.replace("update Sun", &format!("update Sun.begin {begins} Sun"));
    assert_eq!(played.log(), format!("{first} {draws}"));
    played.frames(1);
    assert_eq!(played.log(), format!("{updates} {draws}"));
    // The frame is finished before the game goes somewhere else.
    played.read("game.go(\"cave\");");
    played.frames(1);
    let ends = "Orc.end Hat.end Harbor.end Wind.end Cave.begin";
    let expected = format!("update {ends} Sun.update Cave.update Cave.draw Sun.draw draw");
    assert_eq!(played.log(), expected);
}

#[test]
fn nobody_tints_who_is_drawn_next() {
    let coin = |class: &str, parent: &str| {
        format!(
            "LOG\nimport \"lumen:canvas\";\nimport \"lumen:color\";\n\
             import {{ {parent} }} from \"lumen:scene\";\nexport class {class} extends {parent} {{\n\
             draw() {{\nnote(`${{`${{canvas.getColor()}}` == `${{color.white}}`}}`);\n\
             canvas.setColor(color.red);\ncanvas.translate(5, 5);\n}}\n}}\n"
        )
    };
    let two = [object("One", "Coin", [20, 20], ""), object("Two", "Coin", [20, 40], "")];
    let (entity, scene) = (coin("Coin", "Entity"), coin("Harbor", "Scene"));
    let files = [("entities/coin.gs", &*entity), ("scenes/harbor.gs", &*scene)];
    let mut played = Played::new("tint", &two.join(", "), &files);
    played.frames(2);
    assert_eq!(played.log(), "true true true true true true");
}

const DOOR: &str = r#"
LOG
import { Entity } from "lumen:scene";
export class Door extends Entity {
    isLocked = false;
    key = null;
    private secret = 1;
    steps: number = 1;
    begin() { note(`${this.name}:${this.isLocked}:${this.key?.name}:${this.steps}:${this.scene.name}`); }
}
"#;

#[test]
fn objects_become_entities_with_their_values() {
    let objects = [
        object("Front", "Door", [20, 40], r#""isLocked": true, "key": {"object": "Small Key"}"#),
        object("Small Key", "", [60, 40], ""),
        object("Back", "Door", [80, 40], r#""key": {"object": "Front"}, "steps": 3"#),
        r#"{"name": "Gate", "kind": "IronGate", "x": 100, "y": 20, "width": 32, "height": 24}"#
            .to_owned(),
    ];
    let gate = "import { Door } from \"./door\";\nexport class IronGate extends Door {}\n\
        export class Other {}\n";
    let files = [
        ("entities/door.gs", DOOR),
        ("entities/iron-gate.gs", gate),
        ("sprites/old/door.png", "16"),
    ];
    let mut played = Played::new("values", &objects.join(","), &files);
    played.frames(1);
    assert_eq!(
        played.log(),
        "Front:true:Small Key:1:harbor Back:false:Front:3:harbor Gate:false:null:1:harbor"
    );
    for (text, expected) in [
        ("game.scene.entities.length()", "3"),
        // A box stands in the middle of its lower side, and is as large as it was drawn.
        (
            "let it = game.scene.find(\"Gate\"); [it.x, it.y, it.width, it.height]",
            "[116, 44, 32, 24]",
        ),
        // The others are as large as their sprite, which the gate has from the class it extends.
        (
            "let it = game.scene.find(\"Front\"); [it.x, it.y, it.width, it.height]",
            "[20, 40, 16, 16]",
        ),
        ("game.scene.find(\"Gate\").sprite.getWidth()", "16"),
        ("game.scene.find(\"Back\").key == game.scene.find(\"Front\")", "true"),
        (
            "import { IronGate } from \"./entities/iron-gate\"; game.scene.find(IronGate).name",
            "Gate",
        ),
        ("game.scene.find(\"Nobody\")", ""),
    ] {
        assert_eq!(played.read(text), expected, "{text}");
    }
}

#[test]
fn objects_can_have_the_same_name() {
    let objects = [
        object("Door", "Door", [20, 40], "\"steps\": 1"),
        object("Door", "Door", [60, 40], "\"steps\": 2"),
        object("", "Door", [80, 40], "\"steps\": 3, \"key\": {\"object\": \"Door\"}"),
        object("", "Door", [90, 40], "\"steps\": 4"),
    ];
    let mut played = Played::new("same", &objects.join(","), &[("entities/door.gs", DOOR)]);
    played.frames(1);
    let all = "game.scene.entities.map((it) => it.steps)";
    assert_eq!(played.read(all), "[1, 2, 3, 4]");
    assert_eq!(played.read("game.scene.entities[2].key.steps"), "1");
}

#[test]
fn what_is_wrong_with_a_map_is_said() {
    let door = |values: &str| object("Front", "Door", [20, 40], values);
    for (name, objects, expected) in [
        (
            "kind",
            object("Front", "Dor", [0, 0], ""),
            "can't find the entity `Dor`, which `Front` is on `harbor`; did you mean `door`?",
        ),
        (
            "kind-two",
            object("Front", "Table", [0, 0], ""),
            "can't find the entity `Table`, which `Front` is on `harbor`; \
             Lumen looks for `table.gs` in `entities`",
        ),
        (
            "value",
            door("\"lockd\": true"),
            "can't set `lockd` of `Front`: class `Door` has no property `lockd`; ",
        ),
        (
            "private",
            door("\"secret\": true"),
            "can't set `secret` of `Front`: `secret` is private to `Door`; ",
        ),
        (
            "link",
            door("\"key\": {\"object\": \"Key\"}"),
            "`key` of `Front` is linked to `Key`, which isn't on `harbor`; \
             link it to another object of the map",
        ),
        (
            "class",
            object("Front", "Stone", [0, 0], ""),
            "`Stone` is no entity, so `Front` can't be one; write `extends Entity` after its name",
        ),
    ] {
        let files = [("entities/door.gs", DOOR), ("entities/stone.gs", "export class Stone {}\n")];
        let mut played = Played::new(name, &objects, &files);
        let found = played.mistake();
        assert!(found.starts_with(expected), "{name}: {found}");
    }
}

#[test]
fn a_scene_has_a_map_or_a_class_or_both() {
    let main = "import { game } from \"lumen:scene\";\ngame.first = \"title\";\n";
    let title = "import { Scene } from \"lumen:scene\";\n\
        export class Title extends Scene { from = null; private count = 1; }\n";
    let files = [("main.gs", main), ("scenes/menus/title.gs", title), ("scenes/old/cave.gs", "")];
    let mut played = Played::new("scenes", "", &files);
    played.frames(1);
    assert_eq!(played.read("[game.scene.name, game.scene.map]"), "[\"title\", null]");
    played.read("game.go(\"harbor\");");
    played.frames(1);
    assert_eq!(played.read("[game.scene.name, game.scene.map != null]"), "[\"harbor\", true]");
    played.read("game.go(\"title\", { from: \"harbor\" });");
    played.frames(1);
    assert_eq!(played.read("game.scene.from"), "harbor");
    // Where it is asked for, so that the report shows that.
    assert_eq!(played.read("game.go(\"titel\")"), "can't find the scene `titel`");
    played.read("game.go(\"title\", { form: 1 });");
    let expected = "can't set `form` of `title`: class `Title` has no property `form`; ";
    assert!(played.mistake().starts_with(expected));
    played.read("game.go(\"cave\");");
    assert_eq!(played.mistake(), "module `scenes/old/cave` does not define `Cave`; ");
}

#[test]
fn entities_come_and_go() {
    let coin = "LOG\nimport { Entity } from \"lumen:scene\";\nexport class Coin extends Entity {\n\
        width = 10;\nheight = 10;\nbegin() { note(`begin:${this.x}`); }\n\
        touch(other) { note(`${this.name}-${other.name}`); if (this.name == \"A\") { this.remove(); } }\n\
        end() { note(`end:${this.name}`); }\n}\n";
    let objects = [
        object("A", "Coin", [20, 40], ""),
        object("B", "Coin", [26, 40], ""),
        object("C", "Coin", [60, 40], ""),
    ];
    let mut played = Played::new("coins", &objects.join(","), &[("entities/coin.gs", coin)]);
    played.frames(1);
    // The first one is gone at once, so nobody touches it any more.
    assert_eq!(played.log(), "begin:20 begin:26 begin:60 A-B end:A");
    played.frames(1);
    assert_eq!(played.log(), "");
    let made = "import { Coin } from \"./entities/coin\";\n\
        let coin = game.scene.add(new Coin());\ncoin.name = \"D\";\ncoin.x = 24;\ncoin.y = 41;";
    played.read(made);
    played.frames(1);
    assert_eq!(played.log(), "begin:24 B-D D-B");
    assert_eq!(played.read("game.scene.entities.map((it) => it.name)"), "[\"B\", \"C\", \"D\"]");
    for (text, expected) in [
        ("game.scene.add(game.scene.find(\"C\"))", "can't add the same `Coin` twice"),
        ("game.scene.add(5)", "can't add a number"),
        ("game.add(game.scene.find(\"C\"))", "can't add the same `Coin`"),
        ("game.scene.camera.follow(game.scene.find(\"C\")); game.scene.find(\"C\").remove()", ""),
    ] {
        assert_eq!(played.read(text), expected, "{text}");
    }
    played.frames(2);
    assert_eq!(
        played.log(),
        "B-D D-B B-D D-B end:C".replacen(" B-D D-B end:C", " end:C B-D D-B", 1)
    );
}

#[test]
fn a_game_goes_on_after_a_mistake() {
    let orc = "LOG\nimport { Entity } from \"lumen:scene\";\nexport class Orc extends Entity {\n\
        begin() { note(`begin:${this.name}`); null.broken; }\n\
        update(dt) { note(`update:${this.name}`); }\n}\n";
    let objects = [object("A", "Orc", [20, 40], ""), object("B", "Orc", [90, 40], "")];
    let mut played = Played::new("mistakes", &objects.join(","), &[("entities/orc.gs", orc)]);
    played.frames(1);
    assert!(played.game.has_report());
    // It is put right while the game runs, which then has the class that is there now.
    played.write("entities/orc.gs", &orc.replace(" null.broken;", ""));
    let saved = played.folder.join("entities/orc.gs");
    played.game.follow(&[saved]);
    played.frames(1);
    assert_eq!(played.log(), "begin:A begin:B update:A update:B");
    // From the beginning, nothing is left of what was there.
    played.game.restart();
    played.frames(1);
    assert_eq!(played.log(), "begin:A begin:B update:A update:B");
}

#[test]
fn a_camera_stays_on_the_map() {
    let main = "import { game } from \"lumen:scene\";\nimport \"lumen:window\";\n\
        window.setLogicalSize(160, 200);\ngame.first = \"harbor\";\n";
    let mut played = Played::new("camera", "", &[("main.gs", main)]);
    played.frames(1);
    // The map has 320 by 160 pixels, and is lower than the window.
    for (text, expected) in [
        ("c.follow({ x: 100, y: 30 })", "[20, -20]"),
        ("c.lookAt(10, 30)", "[0, -20]"),
        ("c.lookAt(900, 30)", "[160, -20]"),
        ("c.zoom = 2; c.lookAt(100, 30)", "[60, 0]"),
        ("c.zoom = 2; c.lookAt(100, 90)", "[60, 40]"),
    ] {
        let text = format!("let c = game.scene.camera; {text}; [c.x, c.y]");
        assert_eq!(played.read(&text), expected, "{text}");
    }
    assert_eq!(played.read("game.scene.camera.toWorld(20, 10)"), "[70, 45]");
    assert_eq!(played.read("game.scene.camera.toScreen(70, 45)"), "[20, 10]");
}

#[test]
fn a_name_is_enough_for_a_file() {
    let main = "import { Image, Sprite } from \"lumen:image\";\nfunction load() {}\n";
    let files = [
        ("main.gs", main),
        ("sprites/enemies/orc.png", "4"),
        ("sprites/flowers/rose.png", "5"),
        ("sprites/garden/rose.png", "6"),
        ("old/hero.png", "7"),
    ];
    let mut played = Played::new("names", "", &files);
    for (text, expected) in [
        ("new Sprite(\"orc\").getWidth()", "4"),
        ("new Image(\"orc\").getWidth()", "4"),
        ("new Image(\"garden/rose\").getWidth()", "6"),
        ("new Image(\"old/hero.png\").getWidth()", "7"),
        ("new Sprite(\"rose\")", "can't tell which sprite `rose` is meant"),
        ("new Sprite(\"ork\")", "can't find the sprite `ork`"),
        // Only what is in the folder for it has a short name.
        ("new Sprite(\"hero\")", "can't find the sprite `hero`"),
    ] {
        let found =
            played.read(&format!("import {{ Image, Sprite }} from \"lumen:image\";\n{text}"));
        assert!(found.ends_with(expected), "{text}: {found}");
    }
}

#[test]
fn boxes_touch_only_if_they_overlap() {
    let boxes = [
        [0.0, 0.0, 10.0, 10.0],
        [10.0, 0.0, 20.0, 10.0],
        [5.0, 5.0, 15.0, 15.0],
        [5.0, 20.0, 15.0, 30.0],
        // One without a size, as that of an object that is a point.
        [7.0, 7.0, 7.0, 7.0],
    ];
    assert_eq!(pairs(&boxes), [(0, 2), (0, 4), (1, 2), (2, 4)]);
}

#[test]
fn all_that_touch_are_found() {
    // Compared with each other one by one.
    let mut seed = 7_u64;
    let mut dice = |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % most) as f64
    };
    for _ in 0..200 {
        let boxes: Vec<[f64; 4]> = (0..30)
            .map(|_| {
                let [x, y] = [dice(100), dice(100)];
                [x, y, x + dice(25), y + dice(25)]
            })
            .collect();
        let mut slow = Vec::new();
        for (at, a) in boxes.iter().enumerate() {
            for (next, b) in boxes.iter().enumerate().skip(at + 1) {
                if a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] {
                    slow.push((at, next));
                }
            }
        }
        assert_eq!(pairs(&boxes), slow);
    }
}
