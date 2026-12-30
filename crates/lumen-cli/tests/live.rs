//! Changes games while they run, and looks into them as the editor does.

use lumen::engine::{Engine, Nowhere, SIZE};
use lumen::game::{Event, Game};
use lumen::gamepad::Pads;
use lumen::input::Button;
use lumen::live::link::{ADDRESS, Desk, Place, Pointer, Spot, ToEditor, ToGame};
use lumen::live::screen::SCREEN;
use lumen::live::{Followed, color};
use lumen::paint::software::Software;
use lumen::panel::{Control, ControlKind};
use lumen::sound::Sound;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A folder for one test, which is gone after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn save(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn paint(&self, name: &str, size: [u32; 2], color: [u8; 4]) {
        let pixels = color.repeat((size[0] * size[1]) as usize);
        let picture = lumen::picture::encode(size[0], size[1], &pixels).unwrap();
        std::fs::write(self.0.join(name), picture).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A game that is told of its files by the test.
struct Played {
    folder: Folder,
    game: Game,
    engine: Rc<Engine>,
}

impl Played {
    fn new(folder: Folder) -> Played {
        let painter = Box::new(Software::new(SIZE[0] as u32, SIZE[1] as u32));
        let sound = Sound::new(true);
        let engine =
            Engine::new(folder.0.clone(), painter, Box::new(Nowhere), Pads::none(), sound, SIZE);
        // As if there were a window, or a report would end it.
        let mut game = Game::new(engine.clone(), true);
        game.start(&folder.0.join("main.gs"));
        Played { folder, game, engine }
    }

    fn follow(&mut self, names: &[&str]) -> Followed {
        let paths: Vec<PathBuf> = names.iter().map(|name| self.folder.0.join(name)).collect();
        self.game.follow(&paths)
    }

    fn change(&mut self, name: &str, text: &str) -> Followed {
        self.folder.save(name, text);
        self.follow(&[name])
    }

    fn frame(&mut self) {
        self.game.frame_after(0.1, SIZE.map(|side| side as u32));
    }

    fn pixel(&mut self, x: usize, y: usize) -> [u8; 3] {
        self.frame();
        let pixels = self.engine.canvas.borrow_mut().pixels().unwrap();
        let start = (y * SIZE[0] as usize + x) * 4;
        [pixels[start], pixels[start + 1], pixels[start + 2]]
    }

    fn title(&mut self) -> String {
        self.frame();
        self.engine.window.title.borrow().clone()
    }
}

fn went_on(files: &[&str]) -> Followed {
    Followed { files: files.iter().map(|file| (*file).into()).collect(), ..Followed::default() }
}

const COUNTING: &str = r#"
import "lumen:window";
let frames = 0;
function load() { frames = 10; }
function update(dt) { frames += 1; window.setTitle(`${frames}`); }
function reloaded(files) { frames += 100 * files.length(); }
"#;

#[test]
fn a_game_goes_on_with_what_was_saved() {
    let folder = Folder::new("goes-on");
    folder.save("main.gs", COUNTING);
    let mut played = Played::new(folder);
    assert_eq!(played.title(), "11");
    let done = played.change("main.gs", &COUNTING.replace("frames += 1;", "frames += 5;"));
    assert_eq!(done, went_on(&["main.gs"]));
    assert_eq!(played.title(), "116");
    // What the program doesn't use may still be something that the game reads.
    assert_eq!(played.change("other.gs", "oops"), Followed::default());
    assert_eq!(played.change("map.json", "{}"), went_on(&["map.json"]));
    assert_eq!(played.title(), "221");
    let more = COUNTING.replace("let frames = 0;", "let frames = 0;\nfor (let i in 0..2) {}");
    assert_eq!(played.change("main.gs", &more).later, [("main.gs".to_owned(), 4)]);
}

#[test]
fn a_mistake_leaves_it_as_it_was_until_it_is_right_again() {
    let folder = Folder::new("mistake");
    folder.save("main.gs", COUNTING);
    let mut played = Played::new(folder);
    let done = played.change("main.gs", &COUNTING.replace("frames += 1;", "frames += ;"));
    assert_eq!((done.files.len(), &*done.refused), (0, &["main.gs".to_owned()][..]));
    assert!(!played.game.has_report());
    assert_eq!(played.title(), "11");

    // One that is found while it runs stops it, and saving what is right goes on.
    played.change("main.gs", &COUNTING.replace("frames += 1;", "frames += null;"));
    played.frame();
    assert!(played.game.has_report());
    assert!(!played.change("main.gs", COUNTING).has_restarted);
    assert!(!played.game.has_report());
    assert_eq!(played.title(), "212");
}

#[test]
fn one_that_never_started_starts_again() {
    let folder = Folder::new("never-started");
    folder.save("main.gs", &COUNTING.replace("frames = 10;", "frames = null + 1;"));
    let mut played = Played::new(folder);
    assert!(played.game.has_report());
    assert!(played.change("main.gs", COUNTING).has_restarted);
    assert!(!played.game.has_report());
    assert_eq!(played.title(), "11");
}

#[test]
fn files_that_need_each_other_can_be_saved_at_once() {
    let folder = Folder::new("at-once");
    let main = r#"
import "lumen:window";
import { name } from "names";
function update(dt) { window.setTitle(name()); }
"#;
    folder.save("main.gs", main);
    folder.save("names.gs", "export function name() { return \"old\"; }");
    let mut played = Played::new(folder);
    assert_eq!(played.title(), "old");
    let new = main.replace("{ name }", "{ name, more }").replace("name()", "name() + more");
    played.folder.save("main.gs", &new);
    played
        .folder
        .save("names.gs", "export const more = \"er\"; export function name() { return \"new\"; }");
    let done = played.follow(&["main.gs", "names.gs"]);
    assert!(done.refused.is_empty());
    assert_eq!(done.files, ["names.gs", "main.gs"]);
    assert_eq!(played.title(), "newer");
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

#[test]
fn a_picture_changes_for_everything_that_draws_it() {
    let folder = Folder::new("picture");
    folder.paint("small.png", [16, 16], RED);
    folder.paint("large.png", [600, 32], RED);
    folder.save(
        "main.gs",
        r#"
import { Image, Spritesheet } from "lumen:image";
import "lumen:window";
let small = new Image("small.png"); let part = small.clip(0, 0, 8, 8);
let sheet = new Spritesheet("small.png", 8); let large = new Image("large.png");
let smooth = new Image("small.png");
function draw() {
    small.draw(0, 0); part.draw(100, 0); sheet.draw(0, 200, 0); large.draw(0, 100);
    window.setTitle(`${small.getWidth()} ${sheet.getCount()} ${large.getHeight()}`);
}
"#,
    );
    let mut played = Played::new(folder);
    let places = [[2, 2], [102, 2], [202, 2], [2, 102]];
    let look = |played: &mut Played| places.map(|[x, y]| played.pixel(x, y));
    assert_eq!(look(&mut played), [[255, 0, 0]; 4]);
    for name in ["small.png", "large.png"] {
        let size = if name == "small.png" { [16, 16] } else { [600, 32] };
        played.folder.paint(name, size, GREEN);
        assert_eq!(played.follow(&[name]), went_on(&[name]));
    }
    assert_eq!(look(&mut played), [[0, 255, 0]; 4]);
    assert_eq!(played.title(), "16 4 32");

    // They can get another size too, and go from one texture to another.
    played.folder.paint("small.png", [700, 24], RED);
    played.folder.paint("large.png", [20, 10], RED);
    played.follow(&["small.png", "large.png"]);
    assert_eq!(look(&mut played), [[255, 0, 0]; 4]);
    assert_eq!(played.title(), "700 261 10");
    played.folder.paint("small.png", [4, 4], GREEN);
    played.follow(&["small.png"]);
    assert_eq!(played.pixel(2, 2), [0, 255, 0]);
    assert_eq!(played.title(), "4 1 10");

    played.folder.save("small.png", "not a picture");
    assert_eq!(played.follow(&["small.png"]).refused, ["small.png"]);
    assert_eq!(played.pixel(2, 2), [0, 255, 0]);
}

#[test]
fn a_layer_moves_at_its_own_speed() {
    let folder = Folder::new("parallax");
    folder.paint("land.png", [8, 8], [255; 4]);
    let tiles = r#"{ "version": 1, "image": "land.png", "tileWidth": 8, "tileHeight": 8 }"#;
    folder.save("land.tiles", tiles);
    folder.save(
        "land.map",
        r##"{ "version": 1, "width": 9, "height": 1, "tileWidth": 8, "tileHeight": 8, "layers": [
            { "name": "hills", "type": "tiles", "tileset": "land.tiles", "tint": "#ff0000",
              "parallax": [0.5, 1], "rows": [". . . . 0"] },
            { "name": "ground", "type": "tiles", "tileset": "land.tiles", "rows": ["0 . . . 0"] }
        ] }"##,
    );
    folder.save(
        "main.gs",
        r#"
import "lumen:canvas";
import { Tilemap } from "lumen:map";
let land = new Tilemap("land.map");
function draw() { canvas.translate(-20, 0); land.draw(); }
"#,
    );
    let mut played = Played::new(folder);
    // The ground went by 20 and the hills by 10.
    let seen = [2, 13, 23, 29].map(|x| played.pixel(x, 2));
    assert_eq!(seen, [[0; 3], [255; 3], [255, 0, 0], [255, 0, 0]]);
}

#[test]
fn a_sprite_goes_on_with_the_frames_that_it_has_now() {
    let sprite = |folder: &Folder, side: u32, colors: &[[u8; 4]], times: &str, name: &str| {
        let across = side * colors.len() as u32;
        let pixels: Vec<u8> =
            (0..side * across).flat_map(|at| colors[(at % across / side) as usize]).collect();
        let sheet = lumen::picture::encode(across, side, &pixels).unwrap();
        let last = colors.len() - 1;
        let about = format!(
            r#"{{ "version": 1, "width": {side}, "height": {side}, "frames": [{times}],
                "animations": [{{ "name": "{name}", "from": 0, "to": {last} }}] }}"#
        );
        let files =
            [("sprite.json".to_owned(), about.into_bytes()), ("sheet.png".to_owned(), sheet)];
        let file = lumen::archive::write_zip(&files).unwrap();
        std::fs::write(folder.0.join("hero.sprite"), file).unwrap();
    };
    let folder = Folder::new("sprite");
    let (short, long) = (r#"{ "duration": 50 }"#, r#"{ "duration": 5000 }"#);
    sprite(&folder, 8, &[RED, GREEN], &format!("{short}, {long}"), "walk");
    folder.save(
        "main.gs",
        r#"
import { Sprite } from "lumen:image";
import "lumen:window";
let hero = new Sprite("hero.sprite"); let other = hero.clone();
function load() { hero.play("walk"); }
function update(dt) { hero.update(dt); }
function draw() {
    hero.draw(0, 0); other.draw(100, 0);
    window.setTitle(`${hero.getFrame()} ${hero.getWidth()} ${hero.getAnimations()[0]}`);
}
"#,
    );
    let mut played = Played::new(folder);
    let look = |played: &mut Played| [[2, 2], [102, 2]].map(|[x, y]| played.pixel(x, y));
    assert_eq!(look(&mut played), [[0, 255, 0], [255, 0, 0]]);
    assert_eq!(played.title(), "1 8 walk");

    // Other colours, a third frame, and larger ones.
    let times = format!("{short}, {long}, {long}");
    sprite(&played.folder, 12, &[GREEN, RED, RED], &times, "walk");
    assert_eq!(played.follow(&["hero.sprite"]), went_on(&["hero.sprite"]));
    assert_eq!(look(&mut played), [[255, 0, 0], [0, 255, 0]]);
    assert_eq!(played.title(), "1 12 walk");

    // The animation is gone, and the frame that was shown as well.
    sprite(&played.folder, 8, &[RED], short, "run");
    played.follow(&["hero.sprite"]);
    assert_eq!(look(&mut played), [[255, 0, 0]; 2]);
    assert_eq!(played.title(), "0 8 run");

    played.folder.save("hero.sprite", "not a sprite");
    assert_eq!(played.follow(&["hero.sprite"]).refused, ["hero.sprite"]);
    assert_eq!(played.title(), "0 8 run");
}

#[test]
fn a_map_goes_on_with_its_new_tiles_and_what_the_game_has_changed() {
    let folder = Folder::new("map");
    folder.paint("red.png", [8, 8], RED);
    folder.paint("green.png", [8, 8], GREEN);
    let tiles = |picture: &str, solid: &str| {
        format!(
            r#"{{ "version": 1, "image": "{picture}", "tileWidth": 8, "tileHeight": 8, "solid": [{solid}] }}"#
        )
    };
    let map = |rows: &str| {
        format!(
            r#"{{ "version": 1, "width": 3, "height": 1, "tileWidth": 8, "tileHeight": 8, "layers": [
                {{ "name": "ground", "type": "tiles", "tileset": "a.tiles", "rows": ["{rows}"] }}] }}"#
        )
    };
    folder.save("a.tiles", &tiles("red.png", ""));
    folder.save("town.map", &map("0 . ."));
    folder.save(
        "main.gs",
        r#"
import { Tilemap } from "lumen:map";
import "lumen:window";
let town = new Tilemap("town.map");
function load() { town.setTile("ground", 2, 0, 0); }
function draw() { town.draw(); window.setTitle(`${town.isSolid(1, 1)}`); }
"#,
    );
    let mut played = Played::new(folder);
    let look = |played: &mut Played| [2, 10, 18].map(|x| played.pixel(x, 2));
    let [none, red, green] = [[0, 0, 0], [255, 0, 0], [0, 255, 0]];
    assert_eq!(look(&mut played), [red, none, red]);
    assert_eq!(played.title(), "false");

    let done = played.change("town.map", &map("0 0 ."));
    assert_eq!(done, went_on(&["town.map"]));
    assert_eq!(look(&mut played), [red, red, red], "the game has put the last one there itself");
    played.change("a.tiles", &tiles("green.png", "0"));
    assert_eq!(look(&mut played), [green; 3]);
    assert_eq!(played.title(), "true");

    assert_eq!(played.change("town.map", "{}").refused, ["town.map"]);
    assert_eq!(look(&mut played), [green; 3]);
}

/// A file with others inside of it.
fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
    let files: Vec<_> = files.iter().map(|(name, it)| ((*name).to_owned(), it.to_vec())).collect();
    lumen::archive::write_zip(&files).unwrap()
}

fn painted([r, g, b, a]: [u8; 4]) -> Vec<u8> {
    lumen::picture::encode(8, 8, &[r, g, b, a].repeat(64)).unwrap()
}

#[test]
fn a_map_has_what_it_needs_inside() {
    let tiles = |color: [u8; 4], solid: &str| {
        let about = format!(
            r#"{{ "version": 1, "image": "sheet.png", "tileWidth": 8, "tileHeight": 8, "solid": [{solid}] }}"#
        );
        packed(&[("tileset.json", about.as_bytes()), ("sheet.png", &painted(color))])
    };
    let map = |own: &[u8]| {
        let layer = |name: &str, tileset: &str, rows: &str| {
            format!(
                r#"{{ "name": "{name}", "type": "tiles", "tileset": "{tileset}", "rows": ["{rows}"] }}"#
            )
        };
        let (own_one, shared) =
            (layer("own", "own.tiles", "0 . ."), layer("shared", "shared.tiles", ". 0 ."));
        let about = format!(
            r#"{{ "version": 1, "width": 3, "height": 1, "tileWidth": 8, "tileHeight": 8, "layers": [{own_one}, {shared}] }}"#
        );
        packed(&[("map.json", about.as_bytes()), ("own.tiles", own)])
    };
    let folder = Folder::new("packed-map");
    let save = |folder: &Folder, name: &str, bytes: &[u8]| {
        std::fs::write(folder.0.join(name), bytes).unwrap();
    };
    save(&folder, "shared.tiles", &tiles(GREEN, ""));
    save(&folder, "town.map", &map(&tiles(RED, "")));
    folder.save(
        "main.gs",
        r#"
import { Tilemap } from "lumen:map";
import "lumen:window";
let town = new Tilemap("town.map");
function draw() { town.draw(); window.setTitle(`${town.isSolid(1, 1)}`); }
"#,
    );
    let mut played = Played::new(folder);
    let look = |played: &mut Played| [2, 10, 18].map(|x| played.pixel(x, 2));
    let [none, red, green] = [[0, 0, 0], [255, 0, 0], [0, 255, 0]];
    assert_eq!(look(&mut played), [red, green, none]);
    assert_eq!(played.title(), "false");

    // What is inside changes with the file that it is in, and the other one with its own.
    save(&played.folder, "town.map", &map(&tiles(GREEN, "0")));
    assert_eq!(played.follow(&["town.map"]), went_on(&["town.map"]));
    assert_eq!(look(&mut played), [green, green, none]);
    assert_eq!(played.title(), "true");
    save(&played.folder, "shared.tiles", &tiles(RED, ""));
    assert_eq!(played.follow(&["shared.tiles"]), went_on(&["shared.tiles"]));
    assert_eq!(look(&mut played), [green, red, none]);
}

#[test]
fn particles_have_what_they_need_inside() {
    let file = |image: [u8; 4], below: &str| {
        let about = |rest: &str| {
            format!(
                r##"{{ "format": "lumen-particles", "version": 1, "sizes": [8], "speed": 0,
                    "rate": 0, "burst": 1, "colors": ["#ffffff"], {rest} }}"##
            )
        };
        let first =
            about(r#""lifetime": 0.01, "image": "own.png", "subEmitter": "spark.particles""#);
        let spark = about(&format!(r##""lifetime": 100, "image": "own.png", "sizes": [{below}]"##));
        let spark = packed(&[("particles.json", spark.as_bytes()), ("own.png", &painted(image))]);
        packed(&[
            ("particles.json", first.as_bytes()),
            ("own.png", &painted(RED)),
            ("spark.particles", &spark),
        ])
    };
    let folder = Folder::new("packed-particles");
    std::fs::write(folder.0.join("rocket.particles"), file(GREEN, "8")).unwrap();
    folder.save(
        "main.gs",
        r#"
import { Particles } from "lumen:canvas";
let rocket = new Particles("rocket.particles");
function load() { rocket.setPosition(20, 20); rocket.emit(1); }
function update(dt) { rocket.update(dt); }
function draw() { rocket.draw(); }
"#,
    );
    let mut played = Played::new(folder);
    for _ in 0..5 {
        played.pixel(0, 0);
    }
    assert_eq!(played.pixel(20, 20), [0, 255, 0], "it has a picture of its own with that name");
    std::fs::write(played.folder.0.join("rocket.particles"), file(RED, "8")).unwrap();
    assert_eq!(played.follow(&["rocket.particles"]), went_on(&["rocket.particles"]));
    assert_eq!(played.pixel(20, 20), [255, 0, 0]);
}

#[test]
fn particles_go_on_as_their_file_says_now() {
    let folder = Folder::new("particles");
    folder.paint("red.png", [8, 8], RED);
    folder.paint("green.png", [8, 8], GREEN);
    let file = |image: &str, size: u32| {
        format!(
            r##"{{ "format": "lumen-particles", "version": 1, "image": "{image}", "sizes": [{size}],
                "lifetime": 100, "speed": 0, "rate": 0, "burst": 1, "colors": ["#ffffff"] }}"##
        )
    };
    folder.save("spark.particles", &file("red.png", 8));
    folder.save(
        "main.gs",
        r#"
import { Particles } from "lumen:canvas";
let sparks = new Particles("spark.particles");
let large = new Particles("spark.particles", { sizes: 40 });
function load() {
    sparks.setPosition(20, 20); sparks.emit();
    large.setPosition(100, 100); large.emit();
}
function draw() { sparks.draw(); large.draw(); }
"#,
    );
    let mut played = Played::new(folder);
    let places = [[20, 20], [28, 20], [100, 100], [115, 100]];
    let look = |played: &mut Played| places.map(|[x, y]| played.pixel(x, y));
    let [none, red, green] = [[0, 0, 0], [255, 0, 0], [0, 255, 0]];
    assert_eq!(look(&mut played), [red, none, red, red]);
    let done = played.change("spark.particles", &file("green.png", 20));
    assert_eq!(done, went_on(&["spark.particles"]));
    assert_eq!(look(&mut played), [green; 4], "the game has said itself how large the other is");
    played.folder.paint("green.png", [8, 8], RED);
    assert_eq!(played.follow(&["green.png"]), went_on(&["green.png"]));
    assert_eq!(look(&mut played), [red; 4]);
    assert_eq!(played.change("spark.particles", "{}").refused, ["spark.particles"]);
    assert_eq!(look(&mut played), [red; 4]);
}

#[test]
fn particles_from_particles_follow_their_files_too() {
    let folder = Folder::new("sub-emitters");
    let file = |rest: &str| {
        format!(
            r##"{{ "format": "lumen-particles", "version": 1, "sizes": 10, "speed": 0, "rate": 0,
                "burst": 1, {rest} }}"##
        )
    };
    let rocket = |rest: &str| file(&format!(r##""lifetime": 0.01{rest}"##));
    let spark = |color: &str| file(&format!(r##""lifetime": 100, "colors": ["{color}"]"##));
    folder.save("rocket.particles", &rocket(r#", "subEmitter": "spark.particles""#));
    folder.save("spark.particles", &spark("#ff0000"));
    folder.save(
        "main.gs",
        r#"
import { Particles } from "lumen:canvas";
let rockets = new Particles("rocket.particles");
// A copy of those of a file is one that the file still has a say in.
let own = new Particles({
    rate: 0, lifetime: 0.01, speed: 0, subEmitter: new Particles("spark.particles", { burst: 1 }),
});
function load() {
    rockets.setPosition(20, 20); rockets.emit(1);
    own.setPosition(100, 100); own.emit(1);
}
function update(dt) { rockets.update(0.02); own.update(0.02); }
function draw() { rockets.draw(); own.draw(); }
"#,
    );
    let mut played = Played::new(folder);
    let look = |played: &mut Played| [[20, 20], [100, 100]].map(|[x, y]| played.pixel(x, y));
    let [none, red, green] = [[0, 0, 0], [255, 0, 0], [0, 255, 0]];
    assert_eq!(look(&mut played), [red; 2]);
    assert_eq!(played.change("spark.particles", &spark("#00ff00")), went_on(&["spark.particles"]));
    assert_eq!(look(&mut played), [green; 2]);
    // One that would lead back is refused, whichever of the files says so.
    let round = file(r#""subEmitter": "rocket.particles""#);
    assert_eq!(played.change("spark.particles", &round).refused, ["spark.particles"]);
    assert_eq!(look(&mut played), [green; 2]);
    // Without a sub-emitter, what came from it is gone.
    assert_eq!(played.change("rocket.particles", &rocket("")), went_on(&["rocket.particles"]));
    assert_eq!(look(&mut played), [none, green]);
}

#[test]
fn a_shader_is_read_again_and_keeps_its_numbers() {
    let folder = Folder::new("shader");
    let old = "struct Numbers { much: f32, tint: vec4f }
fn paint(pixel: Pixel) -> vec4f { return numbers.tint * numbers.much; }";
    folder.save("glow.wgsl", old);
    folder.save(
        "main.gs",
        r#"
import canvas, { Shader } from "lumen:canvas";
let glow = new Shader("glow.wgsl");
glow.send("much", 0.5);
glow.send("tint", [0.25, 0.5, 0.75, 1]);
function draw() { canvas.setShader(glow); canvas.rectangle("fill", 0, 0, 10, 10); }
"#,
    );
    let mut played = Played::new(folder);
    played.frame();
    let numbers = |played: &Played| {
        let shaders = played.engine.shaders.borrow();
        let program = shaders[0].1.upgrade().unwrap();
        let bytes = program.borrow().numbers();
        bytes.chunks(4).map(|it| f32::from_ne_bytes(it.try_into().unwrap())).collect::<Vec<_>>()
    };
    let before = numbers(&played);
    assert_eq!((before[0], &before[4..]), (0.5, &[0.25, 0.5, 0.75, 1.0][..]));
    let new = "struct Numbers { more: f32, tint: vec4f, much: f32 }
fn paint(pixel: Pixel) -> vec4f { return numbers.tint * numbers.much * numbers.more; }";
    assert_eq!(played.change("glow.wgsl", new), went_on(&["glow.wgsl"]));
    let after = numbers(&played);
    assert_eq!((after[0], &after[4..9]), (0.0, &[0.25, 0.5, 0.75, 1.0, 0.5][..]));

    // One with a mistake changes nothing.
    let refused = played.change("glow.wgsl", "fn paint(pixel: Pixel) -> vec4f { return no; }");
    assert_eq!(refused.refused, ["glow.wgsl"]);
    assert_eq!(numbers(&played), after);
    played.frame();
}

#[test]
fn a_font_is_read_again_for_what_is_written_in_it() {
    let folder = Folder::new("font");
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lumen/resources");
    let copy = |folder: &Folder, name: &str| {
        std::fs::copy(fonts.join(name), folder.0.join("mine.ttf")).unwrap();
    };
    copy(&folder, "mono.ttf");
    folder.save(
        "main.gs",
        r#"
import { Font } from "lumen:font";
import "lumen:window";
let font = new Font("mine.ttf", 20);
function draw() {
    font.print("Hi", 0, 0);
    window.setTitle(`${font.getWidth("il")} ${font.getWidth("WW")} ${font.getSize()}`);
}
"#,
    );
    let mut played = Played::new(folder);
    played.frame();
    assert_eq!(played.title(), "24 24 20");
    copy(&played.folder, "inter.ttf");
    assert_eq!(played.follow(&["mine.ttf"]), went_on(&["mine.ttf"]));
    played.frame();
    let title = played.title();
    let sizes: Vec<i32> = title.split(' ').map(|it| it.parse().unwrap()).collect();
    assert!(sizes[0] < 15 && sizes[1] > 30 && sizes[2] == 20, "{title}");
}

#[test]
fn a_font_of_pixels_is_as_large_as_it_was_drawn() {
    let font = |ascent: i32, wide: &str| {
        let rows = vec![format!("\"{wide}\""); ascent as usize].join(", ");
        format!(
            "{{\"format\": \"lumen-font\", \"version\": 1, \"ascent\": {ascent}, \"descent\": 0, \
             \"characters\": {{\"i\": [{rows}]}}}}"
        )
    };
    let folder = Folder::new("pixel-font");
    folder.save("mine.font", &font(5, "#"));
    folder.save(
        "main.gs",
        r#"
import { Font } from "lumen:font";
import "lumen:window";
let font = new Font("mine.font");
let large = new Font("mine.font", 10);
function draw() {
    font.print("ii", 0, 0);
    let of = (it) => `${it.getSize()} ${it.getWidth("ii")} ${it.isSmooth()}`;
    window.setTitle(`${of(font)} ${of(large)}`);
}
"#,
    );
    let mut played = Played::new(folder);
    played.frame();
    assert_eq!(played.title(), "5 4 false 10 8 false");
    played.folder.save("mine.font", &font(8, "##"));
    assert_eq!(played.follow(&["mine.font"]), went_on(&["mine.font"]));
    played.frame();
    assert!(played.title().starts_with("8 6 false 10 "), "{}", played.title());
}

#[test]
fn a_sound_is_read_again() {
    let folder = Folder::new("sound");
    let blip = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/everything/blip.wav");
    std::fs::copy(blip, folder.0.join("blip.wav")).unwrap();
    folder.save(
        "main.gs",
        r#"
import { Source } from "lumen:audio";
let blip = new Source("blip.wav");
function update(dt) { blip.play(); }
"#,
    );
    let mut played = Played::new(folder);
    played.frame();
    assert_eq!(played.follow(&["blip.wav"]), went_on(&["blip.wav"]));
    played.folder.save("blip.wav", "silence");
    assert_eq!(played.follow(&["blip.wav"]).refused, ["blip.wav"]);
    played.frame();
    assert!(!played.game.has_report());
}

/// A song with one track that has so many notes to a beat.
fn song(name: &str, notes: u32) -> String {
    use lumen::synth::{Clip, Instrument, Note, Pattern, Song, Track, file};
    let mut track = Track::new(name, Instrument::Synth(Box::default()));
    let mut pattern = Pattern::new("", 384);
    pattern.notes = (0..notes * 4).map(|at| Note::new(at * 96 / notes, 24, 60)).collect();
    track.patterns.push(pattern);
    track.clips.push(Clip { pattern: 0, at: 0, length: 384 });
    file::write(&Song { tracks: vec![track], ..Song::default() })
}

#[test]
fn a_song_is_changed_while_it_plays() {
    let folder = Folder::new("song");
    folder.save("theme.song", &song("Lead", 1));
    folder.save("jump.sound", &song("Jump", 1));
    folder.save(
        "main.gs",
        r#"
import { Source } from "lumen:audio";
let theme = new Source("theme.song");
let jump = new Source("jump.sound");
theme.setLooping(true);
theme.play();
jump.play();
assert theme.isPlaying() and jump.isPlaying();
theme.setTrackVolume("Lead", 0.25);
theme.setTempo(150);
theme.goTo(2);
assert theme.getTrackVolume("Lead") == 0.25;
assert theme.getTempo() == 150;
assert theme.getBeat() >= 2;
function update(dt) { assert theme.isPlaying(); }
"#,
    );
    let mut played = Played::new(folder);
    played.frame();
    assert!(!played.game.has_report());
    assert_eq!(played.change("theme.song", &song("Lead", 4)), went_on(&["theme.song"]));
    assert_eq!(played.change("jump.sound", &song("Jump", 2)), went_on(&["jump.sound"]));
    played.frame();
    assert!(!played.game.has_report());
    assert_eq!(played.change("theme.song", "{}").refused, ["theme.song"]);
}

/// A game in a process of its own, as the editor plays it.
struct Process {
    desk: Desk,
    child: Child,
    folder: Folder,
    /// What it said and nobody has asked for yet.
    said: RefCell<Vec<ToEditor>>,
}

impl Drop for Process {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Process {
    fn new(folder: Folder) -> Process {
        Process::shown(folder, false)
    }

    /// One that the editor shows, if it `has_screen`.
    fn shown(folder: Folder, has_screen: bool) -> Process {
        let desk = Desk::open(has_screen, || {}).unwrap();
        let mut game = Command::new(env!("CARGO_BIN_EXE_lumen"));
        game.arg(&folder.0).env("LUMEN_HEADLESS", "1").env(ADDRESS, desk.address());
        if has_screen {
            game.env(SCREEN, "1");
        }
        let child = game.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        Process { desk, child, folder, said: RefCell::default() }
    }

    /// Waits for something that it says, and answers the last of it. What was said before that
    /// is of no use any more, and is forgotten.
    #[track_caller]
    fn until<T>(&self, find: impl Fn(ToEditor) -> Option<T>) -> T {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            let mut said = self.said.borrow_mut();
            said.extend(self.desk.heard());
            let last = (0..said.len()).rev().find_map(|at| Some((at, find(said[at].clone())?)));
            if let Some((at, found)) = last {
                said.drain(..=at);
                return found;
            }
            drop(said);
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the game never said it");
    }

    #[track_caller]
    fn ask(&self, message: ToGame, answer: ToEditor) {
        self.desk.say(&message);
        self.until(|heard| (heard == answer).then_some(()));
    }

    fn run(&self, line: &str, answer: &str) {
        self.ask(ToGame::Run(line.into()), ToEditor::Answered(Some(answer.into())));
    }
}

fn place(path: &[&str]) -> Place {
    let path = path.iter().map(|step| (*step).to_owned()).collect();
    Place { file: "main.gs".into(), path }
}

const TUNED: &str = r##"
import "lumen:editor";
import "lumen:color";
class Player { speed = 100; name = "Fido"; }
const MOST = 400;
let player = new Player();
let game = { "player": player };
class Camera { zoom = 1.5; }
let world = { "views": { "first": new Camera() } };
let tint = color.red;
let isOpen = editor.isOpen;
editor.panel("Player", (panel) => {
    panel.group("Moving");
    panel.slider("Speed", player.speed, 0, MOST, (value) => { player.speed = value; });
    panel.slider("Share", 0.5, 0, 1, (value) => {});
    panel.slider("Steps", 4, 0, 100, 5, (value) => {});
    panel.number("Any", world.views.first.zoom, (value) => { world.views.first.zoom = value; });
    panel.toggle("Is fast", game.player.speed > 200, (value) => { game.player.speed = value ? 300 : 100; });
    panel.text("Name", player.name, (value) => { game.player.name = value; });
    panel.choice("Kind", "dog", ["dog", "cat"], (value) => { player.name = value; });
    panel.color("Tint", tint, (value) => { tint = value; });
    panel.show("Doubled", player.speed * 2);
    panel.button("Reset", () => { player = new Player(); game.player = player; });
});
function update(dt) {}
"##;

/// A game that shows what it hears.
const PLAYED: &str = r#"
import "lumen:canvas";
import "lumen:color";
import "lumen:mouse";
import "lumen:window";
import "lumen:lumen";
let shade = color.red;
function load() { window.setSize(40, 20); }
function keypressed(key) {
    if (key == "Space") { shade = color.rgb(0, 255, 0); }
    if (key == "Escape") { lumen.quit(); }
}
function mousepressed(x, y, button) {
    if (button == "right" and x == 30 and y == 5) { mouse.hideCursor(); }
}
function update(dt) {}
function draw() { canvas.clear(shade); }
"#;

#[test]
fn the_editor_shows_a_game_and_plays_it() {
    let folder = Folder::new("shown");
    folder.save("main.gs", PLAYED);
    let mut game = Process::shown(folder, true);
    let picture = |game: &Process, color: [u8; 4]| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            if let Some(it) = game.desk.picture().filter(|it| it.pixels[..4] == color) {
                return assert_eq!((it.size, it.pixels.len()), ([40, 20], 40 * 20 * 4));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the game never looked like {color:?}");
    };
    picture(&game, [224, 60, 60, 255]);
    let happened = |game: &Process, event| _ = game.desk.say(&ToGame::Happened(event));
    let press = |name| Event::Key { name, is_down: true, is_repeat: false };
    happened(&game, press("Space"));
    picture(&game, [0, 255, 0, 255]);
    happened(&game, Event::Moved { to: Some([30.0, 5.0]), by: [0.0, 0.0] });
    happened(&game, Event::Button { button: Button::Right, is_down: true, clicks: 1 });
    game.until(|heard| (heard == ToEditor::Pointer(Pointer::Hidden)).then_some(()));
    happened(&game, press("Escape"));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if let Some(status) = game.child.try_wait().unwrap() {
            return assert!(status.success());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the game goes on");
}

#[test]
fn the_editor_can_look_into_a_game_and_change_it() {
    let folder = Folder::new("editor");
    folder.save("main.gs", TUNED);
    let game = Process::new(folder);
    game.until(|heard| (heard == ToEditor::Began(vec!["main.gs".into()])).then_some(()));
    game.run("isOpen", "true");

    // Variables
    game.desk.say(&ToGame::Look(vec![place(&[]), place(&["player"])]));
    let rows = game.until(|heard| match heard {
        ToEditor::Has(at, rows) if at == place(&["player"]) => Some(rows),
        _ => None,
    });
    assert_eq!((&*rows[0].name, &rows[0].value), ("speed", &Some(100.into())));
    let speed = place(&["player", "speed"]);
    game.desk.say(&ToGame::Set(speed.clone(), 150.into()));
    let spot = game.until(|heard| match heard {
        ToEditor::Found(at, spot) if at == speed => Some(spot),
        _ => None,
    });
    let at = TUNED.find("100").unwrap();
    let written =
        Spot { file: "main.gs".into(), range: [at, at + 3], text: "100".into(), value: 100.into() };
    assert_eq!(spot.as_ref(), Some(&written));
    game.run("player.speed", "150");
    let why = "`MOST` is a constant, so it can't be changed".to_owned();
    game.ask(ToGame::Set(place(&["MOST"]), 1.into()), ToEditor::NotSet(place(&["MOST"]), why));

    // Panels
    game.desk.say(&ToGame::LookAtPanels(true));
    let panels = || {
        game.until(|heard| match heard {
            ToEditor::Panels(panels) => Some(panels),
            _ => None,
        })
    };
    let shown = panels();
    assert_eq!((shown.len(), &*shown[0].0), (1, "Player"));
    let slider = |value, least, most, step| ControlKind::Slider { value, least, most, step };
    let expected = [
        ("Moving", ControlKind::Group),
        ("Speed", slider(150.0, 0.0, 400.0, 1.0)),
        ("Share", slider(0.5, 0.0, 1.0, 0.01)),
        ("Steps", slider(4.0, 0.0, 100.0, 5.0)),
        ("Any", ControlKind::Number(1.5)),
        ("Is fast", ControlKind::Toggle(false)),
        ("Name", ControlKind::Text("Fido".into())),
        ("Kind", ControlKind::Choice("dog".into(), vec!["dog".into(), "cat".into()])),
        ("Tint", ControlKind::Color([224, 60, 60, 255])),
        ("Doubled", ControlKind::Shown("300".into())),
        ("Reset", ControlKind::Button),
    ];
    let expected = expected.map(|(label, kind)| Control { label: label.into(), kind });
    assert_eq!(shown[0].1, expected);
    let change = |at: usize, label: &str, value| {
        game.desk.say(&ToGame::Change("Player".into(), at, label.into(), value));
    };
    change(5, "Is fast", true.into());
    // It says which variable that was, for an editor that keeps it in the program.
    let led = game.until(|heard| match heard {
        ToEditor::Led(_, label, led) => Some((label, led)),
        _ => None,
    });
    assert_eq!(led, ("Is fast".into(), vec![(speed, (300.into(), written))]));
    assert_eq!(panels()[0].1[1].kind, slider(300.0, 0.0, 400.0, 1.0));
    // However deep it is, and as often as it changes.
    for zoom in [2, 3] {
        change(4, "Any", zoom.into());
        let led = game.until(|heard| match heard {
            ToEditor::Led(_, _, led) => Some(led),
            _ => None,
        });
        let (at, (value, spot)) = &led[0];
        assert_eq!((led.len(), at), (1, &place(&["world", "views", "first", "zoom"])));
        assert_eq!((value, &*spot.text), (&zoom.into(), "1.5"));
        assert_eq!(panels()[0].1[4].kind, ControlKind::Number(f64::from(zoom)));
    }
    change(8, "Tint", color([1, 2, 3, 255]));
    assert_eq!(panels()[0].1[8].kind, ControlKind::Color([1, 2, 3, 255]));
    // It isn't there any more.
    change(5, "Something else", false.into());
    change(10, "Reset", false.into());
    assert_eq!(panels()[0].1[1].kind, slider(100.0, 0.0, 400.0, 1.0));
    // A button does something, which isn't a value to keep.
    change(5, "Is fast", true.into());
    game.until(|heard| match heard {
        ToEditor::Led(_, label, _) => {
            assert_ne!(label, "Reset");
            (label == "Is fast").then_some(())
        }
        _ => None,
    });
    change(10, "Reset", false.into());

    // Files
    let new = TUNED
        .replace("speed = 100", "speed = 120")
        .replace("    panel.group(\"Moving\");\n", "")
        .replace("MOST = 400", "MOST = 500");
    game.folder.save("main.gs", &new);
    game.until(|heard| {
        (heard == ToEditor::Reloaded(vec!["main.gs".into()], Vec::new())).then_some(())
    });
    game.desk.say(&ToGame::LookAtPanels(true));
    assert_eq!(panels()[0].1[0].kind, slider(120.0, 0.0, 500.0, 1.0));
    game.folder.save("main.gs", "let x = ;");
    game.until(|heard| (heard == ToEditor::Refused(vec!["main.gs".into()])).then_some(()));
    game.ask(ToGame::Run("nobody".into()), ToEditor::Answered(None));
    game.run("player.speed", "120");
}

#[test]
fn a_game_that_is_played_on_its_own_has_no_panels() {
    let folder = Folder::new("alone");
    let quits = "import \"lumen:lumen\";\nfunction load() { assert !isOpen; lumen.quit(); }\n";
    folder.save("main.gs", &(TUNED.to_owned() + quits));
    let status = Command::new(env!("CARGO_BIN_EXE_lumen"))
        .arg("--watch")
        .arg(&folder.0)
        .env("LUMEN_HEADLESS", "1")
        .env_remove(ADDRESS)
        .status()
        .unwrap();
    assert!(status.success());
}
