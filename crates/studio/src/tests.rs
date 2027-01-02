//! Uses the window without having one.

use std::fs;
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ghost_lang::host::Value;
use rune::{
    Cx, El, Env, Key, KeyEvent, MagnifyEvent, Mods, PhysicalInput, PhysicalKeyCode, Runtime,
    WheelEvent, WindowPlacement,
};
use rune_codecs::png;
use rune_kit::syntax::Syntax;

#[cfg(unix)]
use lumen::panel::{Control, ControlKind};
#[cfg(unix)]
use studio_core::print::{Item, Note, NoteKind, Report};
use studio_core::sprite::{Begin, Image, Picked, SpriteFile, Tool, from_png, gif, png};
use studio_core::{Dock, End, Panel, Settings, Side};

use crate::act::Act;
use crate::app::{App, Over};
use crate::camera::Camera;
use crate::commands::Command;
use crate::files::Content;
use crate::fonts::{self, Use};
use crate::live;
#[cfg(unix)]
use crate::live::Live;
use crate::playing;
use crate::tabs::Shown;
use crate::theme::{FONTS, Look};
use crate::view;
#[cfg(unix)]
use crate::view::panels::output;
use crate::view::settings::Page;
use crate::windows::{Beside, last_place};

mod chat;
mod consistent;
mod docs;
mod explorer;
mod heard;
mod keyboard;
mod large;
mod library;
mod maps;
mod motion;
mod organizing;
mod outside;
mod panels;
mod particles;
mod pixel_fonts;
mod resources;
mod scrolling;
mod songs;
mod specimens;
mod splash;
#[cfg(unix)]
mod tables;
mod terminal;
mod texts;
mod updates;
mod viewports;
mod writing;

/// A small game, which is there for one test.
struct Game(PathBuf);

impl Game {
    fn new(name: &str) -> Game {
        let folder = std::env::temp_dir().join(format!("lumen-app-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("resources")).unwrap();
        fs::write(folder.join("main.gs"), "let x = 1;\n\tprint(x);\n").unwrap();
        fs::write(folder.join("resources/hit.wav"), wav(4_000)).unwrap();
        let pixels = [[255, 0, 0, 255], [0, 0, 255, 255], [0, 0, 0, 0], [255, 0, 0, 255]].concat();
        let picture = png::encode_rgba8(2, 2, &pixels).unwrap();
        fs::write(folder.join("resources/hero.png"), picture).unwrap();
        Game(folder)
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A sound at 8000 samples a second.
fn wav(samples: u32) -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + samples * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend([1_u16, 1].map(u16::to_le_bytes).concat());
    bytes.extend([8_000_u32, 16_000].map(u32::to_le_bytes).concat());
    bytes.extend([2_u16, 16].map(u16::to_le_bytes).concat());
    bytes.extend(b"data");
    bytes.extend((samples * 2).to_le_bytes());
    bytes.extend((0..samples).flat_map(|at| ((at % 40) as i16 * 500).to_le_bytes()));
    bytes
}

fn window(game: Option<&Game>) -> Runtime<App> {
    window_with(Settings::default(), None, game)
}

/// None of these reads or writes the settings of whoever runs the tests.
fn window_with(mut settings: Settings, file: Option<PathBuf>, game: Option<&Game>) -> Runtime<App> {
    // Nor do they start the shell that somebody has, with all that it does.
    if cfg!(unix) && settings.shell.is_none() {
        settings.shell = Some("/bin/sh".to_owned());
    }
    let mut app = App::new(settings, file);
    if let Some(game) = game {
        app.open_project(&game.0);
    }
    let mut window = Runtime::new(app, seen, (1200.0, 760.0), Env::new(true, 1.0));
    // The app has fonts of its own, which it can't count on finding on this system.
    window.poll = Some(|app, time, tx| {
        FONTS.iter().for_each(|font| drop(tx.add_static_font(font)));
        app.poll(time, tx)
    });
    window.on_key = Some(App::on_key);
    settle(&mut window);
    window
}

/// What is in front. There is one window here, so once the settings are open they are in it.
fn seen(app: &App, cx: &mut Cx<App>) -> El {
    if app.windows.has_settings { view::settings::window(app, cx) } else { view::window(app, cx) }
}

/// Waits for something that another thread or program does.
fn wait_until(window: &mut Runtime<App>, what: &str, is_done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !is_done(&window.state) {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.update(|_, _| {});
        window.frame(1.0 / 60.0);
    }
    settle(window);
}

fn settle(window: &mut Runtime<App>) {
    for _ in 0..90 {
        window.frame(1.0 / 60.0);
    }
}

fn press(window: &mut Runtime<App>, key: &str) {
    let (x, y) = window.find(key).unwrap_or_else(|| panic!("there is no `{key}`"));
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    settle(window);
}

fn letters(window: &mut Runtime<App>, words: &str) {
    words.chars().for_each(|it| type_key(window, Key::Text(it.to_string())));
}

fn opened(window: &Runtime<App>) -> &str {
    window.state.opened().map_or("", |opened| &opened.file.path)
}

#[test]
fn starts_with_main_and_opens_what_is_pressed() {
    let game = Game::new("opens");
    still(&game);
    let mut window = window(Some(&game));
    assert_eq!(opened(&window), "main.gs");
    let content = &window.state.opened().unwrap().content;
    let Content::Text(editor) = content else { panic!() };
    assert!(!editor.has_page());
    assert!(editor.text().starts_with("let x = 1;\n\tprint(x);"), "{:?}", editor.text());
    let parts = [
        (0..3, Syntax::Keyword),
        (8..9, Syntax::Number),
        (9..10, Syntax::Punctuation),
        (12..17, Syntax::Function),
    ];
    assert!(parts.iter().all(|part| editor.known().colors.contains(part)));

    // Its folder is closed to begin with.
    assert!(window.find("resources/still.gif").is_none());
    press(&mut window, "resources/");
    press(&mut window, "resources/still.gif");
    assert_eq!(opened(&window), "resources/still.gif");
    let content = &window.state.opened().unwrap().content;
    let Content::Picture { width: 2, height: 2, colors, .. } = content else { panic!() };
    assert_eq!(colors[..], [[255, 0, 0, 255], [0, 0, 255, 255]]);
    assert!(window.find("picture").is_some());

    press(&mut window, "Colors");
    assert!(window.state.is_in_sight(Panel::Colors));
    press(&mut window, "#0000ff");
    assert_eq!(window.state.copied, Some([0, 0, 255, 255]));

    // A sound has no colours, so the panel goes back to what every file has.
    press(&mut window, "resources/hit.wav");
    assert!(window.state.is_in_sight(Panel::Details));
    assert!(window.state.sound().is_some());
}

#[test]
fn finds_files_and_commands_by_what_is_typed() {
    let game = Game::new("finds");
    let mut window = window(Some(&game));
    press(&mut window, "find");
    assert!(window.state.over == Some(Over::Palette));
    for typed in ["h", "i", "t"] {
        type_key(&mut window, Key::Text(typed.to_owned()));
    }
    assert!(window.find("open resources/hit.wav").is_some());
    assert!(window.find("open resources/hero.png").is_none());
    type_key(&mut window, Key::Enter);
    assert!(window.state.over.is_none());
    assert_eq!(opened(&window), "resources/hit.wav");

    // Down goes to the next, and what is typed then starts at the first again.
    type_key(&mut window, Key::Command('k'));
    type_key(&mut window, Key::Text("resources".to_owned()));
    type_key(&mut window, Key::Down);
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), "resources/hit.wav");
    type_key(&mut window, Key::Command('k'));
    type_key(&mut window, Key::Down);
    type_key(&mut window, Key::Text("hide files".to_owned()));
    type_key(&mut window, Key::Enter);
    assert!(!window.state.is_open(Dock::Left));

    type_key(&mut window, Key::Command('k'));
    type_key(&mut window, Key::Escape);
    assert!(window.state.over.is_none());
}

#[test]
fn the_folders_of_a_file_that_is_opened_are_open() {
    let game = Game::new("folders");
    let mut window = window(Some(&game));
    window.update(|app, tx| app.follow("resources/hit.wav", tx));
    settle(&mut window);
    assert!(window.find("resources/hero.png").is_some());
    press(&mut window, "resources/");
    assert!(window.find("resources/hero.png").is_none());
}

/// No two commands have the same key, and each key does what the list says it does.
#[test]
fn every_command_has_a_key_of_its_own() {
    // What is done to a picture, to a map, to a text, to a song, to particles, to a font and to a page are never
    // there together.
    let of_maps = |it: &Command| matches!(it, Command::Map(_));
    let of_sprites = |it: &Command| matches!(it, Command::Sprite(_));
    let of_texts = |it: &Command| matches!(it, Command::Text(_));
    let of_songs = |it: &Command| matches!(it, Command::Song(_));
    let of_particles = |it: &Command| matches!(it, Command::Particles(_));
    let of_fonts = |it: &Command| matches!(it, Command::Font(_));
    let of_pages = |it: &Command| matches!(it, Command::Page(_));
    let all = [of_maps, of_sprites, of_texts, of_songs, of_particles, of_fonts, of_pages];
    for those in all {
        let others = |it: &Command| all.iter().any(|is| is(it)) && !those(it);
        let mut keys: Vec<String> = Command::all()
            // The key that saves keeps what was changed in a game when there is nothing to save.
            // F1 reads about what is at the caret, and opens the list of pages elsewhere.
            .filter(|it| *it != Command::Keep && *it != Command::Docs && !others(it))
            // The keys that zoom change how large letters are where there is nothing to zoom.
            .filter(|it| !matches!(it, Command::Larger | Command::Smaller | Command::UsualSize))
            // These are about words while somebody writes a document, as everywhere on a Mac.
            .filter(|it| {
                use crate::page_act::PageAct::{Bold, Italic, Link};
                !matches!(it, Command::Page(Bold | Italic | Link))
            })
            .filter_map(Command::keys)
            .collect();
        keys.sort();
        let twice = keys.windows(2).find(|it| it[0] == it[1]);
        assert_eq!(twice, None);
    }
    // Every one of them can be read, and does what it stands beside.
    let mut window = window(None);
    for (keys, command) in [
        ("r", Command::Play),
        ("R", Command::ReadAgain),
        ("p", Command::Find),
        ("P", Command::Commands),
        ("t", Command::NewTab),
        ("n", Command::NewFile),
    ] {
        let letter = keys.chars().next().unwrap();
        let mods = Mods { cmd: true, shift: letter.is_uppercase(), ..Mods::default() };
        let key = KeyEvent { key: Key::Command(letter.to_ascii_lowercase()), mods };
        window.update(|app, tx| assert_eq!(Command::of(&key, app, tx), Some(command)));
    }
}

#[test]
fn a_new_game_is_made_and_opened() {
    let game = Game::new("makes");
    let settings = Settings { games_folder: Some(game.0.join("games")), ..Settings::default() };
    let mut window = window_with(settings, None, Some(&game));
    window.update(|app, tx| Command::New.run(app, tx));
    settle(&mut window);
    type_key(&mut window, Key::Text("a/b".to_owned()));
    assert_eq!(window.state.no_game.as_deref(), Some("a name can't contain `/`"));
    type_key(&mut window, Key::Enter);
    assert!(window.state.over == Some(Over::NewGame));
    for _ in 0..2 {
        type_key(&mut window, Key::Backspace);
    }
    press(&mut window, "Empty");
    press(&mut window, "Create");
    assert!(window.state.over.is_none());
    assert_eq!(window.state.project.as_ref().unwrap().name, "a");
    let program = fs::read_to_string(game.0.join("games/a/main.gs")).unwrap();
    assert!(program.contains("game.title = \"a\";"), "{program}");
    assert!(game.0.join("games/a/scenes/start.gs").is_file());

    // A name that is taken is said while it is typed.
    window.update(|app, tx| Command::New.run(app, tx));
    settle(&mut window);
    type_key(&mut window, Key::Text("a".to_owned()));
    assert_eq!(window.state.no_game.as_deref(), Some("`a` already exists in that folder"));
}

#[test]
fn a_sound_is_read_and_played() {
    let game = Game::new("hears");
    fs::write(game.0.join("broken.ogg"), "not a sound").unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/hit.wav");
    let has_read = |app: &App| app.sound().is_some_and(|it| it.heard().is_some());
    wait_until(&mut window, "the sound is read", has_read);
    assert_eq!(window.state.sound().unwrap().length(), 0.5);
    assert!(window.find("shape").is_some());

    type_key(&mut window, Key::Right);
    let place = window.state.sound().unwrap().place();
    assert!((place - 0.025).abs() < 0.001, "it is at {place}");
    type_key(&mut window, Key::Text(" ".to_owned()));
    let has_ended = |app: &App| app.sound().is_some_and(|it| !it.is_playing());
    wait_until(&mut window, "the sound ends", has_ended);
    assert_eq!(window.state.sound().unwrap().place(), 0.5);

    press(&mut window, "broken.ogg");
    wait_until(&mut window, "the sound is read", has_read);
    assert!(window.state.sound().unwrap().heard().unwrap().is_err());
    assert!(window.find("empty").is_some());
}

#[test]
fn what_is_changed_in_another_app_is_read_and_the_rest_stays() {
    let game = Game::new("outside");
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/hero.png");
    press(&mut window, "closer");
    fs::write(game.0.join("world.gs"), "").unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert!(window.find("world.gs").is_some());
    assert_eq!(camera(&window).zoom(), 40.0);

    press(&mut window, "main.gs");
    fs::write(game.0.join("main.gs"), "let much = \"longer than before\";\n").unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    let content = &window.state.opened().unwrap().content;
    let Content::Text(editor) = content else { panic!() };
    assert_eq!(editor.text(), "let much = \"longer than before\";\n");
}

#[test]
fn remembers_the_window_and_the_last_games() {
    let [one, two] = ["first", "second"].map(Game::new);
    let file = one.0.join("kept/settings");
    let mut window = window_with(Settings::default(), Some(file.clone()), Some(&one));
    window.update(|app, _| app.open_project(&two.0));
    window.update(|app, tx| app.change_theme(Some(false), tx));
    type_key(&mut window, Key::Command('b'));
    window.state.close();
    let kept = Settings::read(&file);
    let place = |game: &Game| game.0.canonicalize().unwrap();
    assert_eq!(kept.games, [place(&two), place(&one)]);
    assert_eq!(kept.is_dark, Some(false));
    assert_eq!(kept.sidebar, Some(Side { is_open: false, size: 232.0 }));
    let window = window_with(kept, None, None);
    assert!(!window.state.sidebar.is_open());
    // The game that was open is offered where there is none.
    assert!(window.find(&place(&two).display().to_string()).is_some());
}

/// A program that stands in for Lumen.
#[cfg(unix)]
fn pretend_lumen(game: &Game, script: &str) -> Settings {
    let lumen = game.0.join("lumen");
    // Another program writes it. If this one did, a program that another test starts at the same
    // time would have the file open for a moment, and then Linux doesn't start it.
    let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod 755 \"$0\"";
    let mut shell = std::process::Command::new("/bin/sh");
    assert!(shell.args(["-c", write]).arg(&lumen).arg(script).status().unwrap().success());
    Settings { lumen: Some(lumen), ..Settings::default() }
}

/// The Lumen that is built in, as these tests are no program that can be told to be it.
#[cfg(unix)]
fn real_lumen(game: &Game) -> Settings {
    let tests = std::env::current_exe().unwrap();
    let script = format!(
        "GAME_OF_A_TEST=\"$1\" LUMEN_HEADLESS=1 exec {} --exact tests::is_lumen --nocapture",
        tests.display()
    );
    pretend_lumen(game, &script)
}

/// Not a test, but the game of one that uses `real_lumen`.
#[test]
fn is_lumen() {
    if let Some(folder) = std::env::var_os("GAME_OF_A_TEST") {
        lumen::cli::run(vec![folder]);
    }
}

/// What the notes in the output say.
#[cfg(unix)]
fn notes(window: &Runtime<App>) -> Vec<(NoteKind, String)> {
    let all = window.state.printed.iter().filter_map(|item| match item {
        Item::Note(note) => Some((note.kind, note.words.clone())),
        _ => None,
    });
    all.collect()
}

/// What the first report says, if there is one.
#[cfg(unix)]
fn reported(window: &Runtime<App>) -> Option<(usize, Report)> {
    let printed = &window.state.printed;
    (0..printed.len()).filter_map(|at| printed.get(at)).find_map(|(at, it)| match it {
        Item::Report { report, .. } => Some((at, report.clone())),
        Item::Line(_) | Item::Note(_) => None,
    })
}

#[cfg(unix)]
#[test]
fn plays_a_game_and_leads_to_what_went_wrong() {
    let game = Game::new("plays");
    let drawn = include_str!("report.txt").replace("main.gs:4", "resources/world.gs:40");
    fs::write(game.0.join("drawn"), drawn.replace('^', "\u{1b}[")).unwrap();
    let settings = pretend_lumen(&game, "seq 100; cat \"$1/drawn\" >&2; exit 1");
    let world: String = (1..=80).map(|at| format!("let line{at} = {at};\n")).collect();
    fs::write(game.0.join("resources/world.gs"), world).unwrap();
    let mut window = window_with(settings, None, Some(&game));
    assert!(window.find("output").is_none());
    press(&mut window, "play");
    wait_until(&mut window, "the game ends", |app| app.end.is_some());
    assert_eq!(window.state.end, Some(End::Failed));
    assert_eq!(window.state.printed.len(), 101);
    settle(&mut window);
    let (at, report) = reported(&window).unwrap();
    assert_eq!(report.badge, "TYPE ERROR");
    // It is seen from its start, though it is taller than the output.
    let top = window.find("message").unwrap().1;
    let head = window.find("copy-output").unwrap();
    assert!(
        top >= head.1 && top < head.1 + 70.0,
        "{top} under {head:?}, {at} of {}",
        window.state.printed.len()
    );

    press(&mut window, "copy-report");
    let text = window.state.report_text(at).unwrap();
    assert!(text.starts_with(" TYPE ERROR   Can't add") && text.contains("╰ number  24"));

    press(&mut window, "go resources/world.gs:40");
    settle(&mut window);
    assert_eq!(
        (opened(&window), window.state.tabs.shown().unwrap().line),
        ("resources/world.gs", Some(39))
    );
    // It isn't only open, the line is to be seen: the first one is out of sight.
    assert!((10..39).contains(&top_line(&window)), "{}", top_line(&window));

    // It leads there too where the file is open already, and was left somewhere else.
    press_twice(&mut window, "tab resources/world.gs");
    let (x, y) = window.find("body").unwrap();
    window.wheel(x, y, 9_000.0);
    settle(&mut window);
    assert_eq!(top_line(&window), 0);
    press(&mut window, "main.gs");
    press(&mut window, "go resources/world.gs:40");
    assert!((10..39).contains(&top_line(&window)), "{}", top_line(&window));

    press(&mut window, "clear-output");
    assert!(window.state.printed.is_empty());
}

#[cfg(unix)]
#[test]
fn a_plain_report_leads_there_too() {
    let game = Game::new("plain");
    let report = "echo 'type error: no' >&2; echo ' --> resources/world.gs:2:3' >&2";
    let settings = pretend_lumen(&game, &format!("{report}; exit 1"));
    fs::write(game.0.join("resources/world.gs"), "let a = 1;\nlet b = 2;\n").unwrap();
    let mut window = window_with(settings, None, Some(&game));
    press(&mut window, "play");
    wait_until(&mut window, "the game ends", |app| app.end.is_some());
    settle(&mut window);
    let (at, _) = window.state.printed.get(1).unwrap();
    press(&mut window, &output::name(at));
    assert_eq!(
        (opened(&window), window.state.tabs.shown().unwrap().line),
        ("resources/world.gs", Some(1))
    );
}

#[cfg(unix)]
#[test]
fn the_play_button_stops_a_game_and_stays_where_it_is() {
    let game = Game::new("stops");
    let settings = pretend_lumen(&game, "echo here; exec sleep 60");
    let mut window = window_with(settings, None, Some(&game));
    let before = window.find("play").unwrap();
    assert!(window.find("play-again").is_none());
    press(&mut window, "play");
    assert!(window.find("play-again").is_some());
    wait_until(&mut window, "the game prints", |app| !app.printed.is_empty());
    assert!(window.state.is_running());
    let after = window.find("play").unwrap();
    assert!((before.0 - after.0).abs() < 0.6, "it went from {before:?} to {after:?}");

    // Once somebody has closed the output, only a report opens it again.
    press(&mut window, "close-output");
    type_key(&mut window, Key::Command('r'));
    wait_until(&mut window, "the game prints again", |app| !app.printed.is_empty());
    assert!(!window.state.is_output_open);
    press(&mut window, "play");
    wait_until(&mut window, "the game stops", |app| !app.is_running());
    assert_eq!(window.state.end, Some(End::Stopped));
}

/// A game that shows some of what it has, and says what it is told.
#[cfg(unix)]
const TUNED: &str = r#"import "lumen:editor";
class Player { speed = 100; name = "Moth"; }
let player = new Player();
let lives = 3;
editor.panel("Player", (panel) => {
    panel.slider("Speed", player.speed, 0, 300, (value) => { player.speed = value; });
    panel.show("Lives", lives);
    panel.button("Lose one", () => { lives -= 1; });
});
"#;

/// A game that says what it hears.
#[cfg(unix)]
const HEARD: &str = r#"
import "ghost:console";
import "lumen:window";
function load() { window.setSize(80, 40); }
function keypressed(key) { console.log("key " + key); }
function textinput(text) { console.log("text " + text); }
function mousepressed(x, y, button) { console.log(`${button} ${x} ${y}`); }
function update(dt) {}
function draw() {}
"#;

#[cfg(unix)]
#[test]
fn a_game_is_played_in_a_tab() {
    let game = Game::new("tab");
    fs::write(game.0.join("main.gs"), HEARD).unwrap();
    let settings = Settings { plays_in_tab: true, ..real_lumen(&game) };
    let mut window = window_with(settings, None, Some(&game));
    press_twice(&mut window, "main.gs");
    press(&mut window, "play");
    wait_until(&mut window, "the game is seen", |app| {
        app.screen.as_ref().is_some_and(|it| it.size == [80.0, 40.0])
    });
    assert_eq!(opened(&window), playing::PLACE);
    settle(&mut window);

    // What is typed goes to the game, and a shortcut doesn't.
    let key = |key, mods, text: &str| PhysicalInput::Key {
        key,
        mods,
        pressed: true,
        repeat: false,
        text: Some(text.to_owned()),
        consumed_mods: Mods::default(),
    };
    window.physical_input(key(PhysicalKeyCode::KeyW, Mods::default(), "w"));
    let held = Mods { cmd: true, ..Mods::default() };
    window.physical_input(key(PhysicalKeyCode::KeyR, held, "r"));
    let (x, y) = window.find(playing::STAGE).unwrap();
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    let said = |app: &App, words: &str| {
        app.printed.iter().any(|it| matches!(it, Item::Line(line) if line.line.words == words))
    };
    wait_until(&mut window, "the game hears of the mouse", |app| said(app, "left 40 20"));
    let app = &window.state;
    assert!(said(app, "key W") && said(app, "text w") && !said(app, "key R"));

    // It ends with its tab, or leads back to what was open.
    press(&mut window, "play");
    wait_until(&mut window, "the game stops", |app| !app.is_running());
    assert_eq!(opened(&window), "main.gs");
    assert!(window.state.screen.is_none());
    press(&mut window, "play");
    wait_until(&mut window, "the game is seen again", |app| app.screen.is_some());
    assert_eq!(opened(&window), playing::PLACE);
    window.update(|app, _| app.close_shown());
    wait_until(&mut window, "the game ends with its tab", |app| !app.is_running());
    assert_eq!(opened(&window), "main.gs");
}

#[cfg(unix)]
#[test]
fn a_game_that_runs_gets_a_window_and_ends_with_it() {
    let game = Game::new("own-window");
    fs::write(game.0.join("main.gs"), HEARD).unwrap();
    let settings = Settings { plays_in_tab: true, ..real_lumen(&game) };
    let mut window = window_with(settings, None, Some(&game));
    press_twice(&mut window, "main.gs");
    press(&mut window, "play");
    wait_until(&mut window, "the game is seen", |app| app.screen.is_some());
    window.update(|app, _| app.take_out_game(None));
    settle(&mut window);
    // Its tab is gone, and it goes on.
    assert!(window.state.is_there(Beside::Play) && window.state.is_running());
    assert_eq!(tabs(&window), "[main.gs]");
    // Played again it is in its window at once.
    window.update(|app, tx| Command::Play.run(app, tx));
    wait_until(&mut window, "the game is seen again", |app| app.screen.is_some());
    assert_eq!(tabs(&window), "[main.gs]");
    window.update(|app, _| app.has_closed(Some(Beside::Play)));
    wait_until(&mut window, "the game ends with its window", |app| !app.is_running());
    assert!(!window.state.windows.plays);
}

#[cfg(unix)]
#[test]
fn a_game_is_changed_while_it_runs_and_the_changes_are_kept() {
    let game = Game::new("live");
    let main = game.0.join("main.gs");
    fs::write(&main, TUNED).unwrap();
    let mut window = window_with(real_lumen(&game), None, Some(&game));
    press(&mut window, "play");
    let live = |app: &App| app.live.as_ref().map_or(0, |live| live.panels().len());
    wait_until(&mut window, "the game shows its panel", |app| live(app) == 1);
    assert!(window.state.is_in_sight(Panel::Game));
    assert!(!Command::Keep.can(&window.state));

    // What a slider is dragged to can be written where the program has the value.
    let (x, y) = window.find("slide control Player/0").unwrap();
    window.pointer_down(x + 40.0, y);
    window.pointer_up(x + 40.0, y);
    let has_unkept = |app: &App| app.live.as_ref().is_some_and(Live::has_unkept);
    wait_until(&mut window, "the speed isn't in the code", has_unkept);
    let speed = {
        let change = window.state.live.as_ref().unwrap().unkept().next().unwrap();
        assert_eq!((&*change.name, &*change.from), ("player.speed", "100"));
        change.to
    };
    assert_ne!(speed, "100");
    window.update(|app, tx| Command::Keep.run(app, tx));
    let kept = format!("speed = {speed};");
    assert_eq!(fs::read_to_string(&main).unwrap(), TUNED.replace("speed = 100;", &kept));
    let good = (NoteKind::Good, "Reloaded main.gs".to_owned());
    let has_note = |app: &App| app.printed.iter().any(|it| matches!(it, Item::Note(_)));
    wait_until(&mut window, "the game reads it", has_note);
    wait_until(&mut window, "nothing is left to keep", |app| !has_unkept(app));
    assert!(notes(&window).contains(&good), "{:?}", notes(&window));

    // A button does something in the game, and what it shows says so.
    press(&mut window, "control Player/2");
    let shown = |app: &App, words: &str| {
        let Some(live) = &app.live else { return false };
        let is = |it: &Control| matches!(&it.kind, ControlKind::Shown(it) if it == words);
        live.panels().iter().any(|(_, controls)| controls.iter().any(is))
    };
    wait_until(&mut window, "a life is lost", |app| shown(app, "2"));

    // What is typed runs in the game, and the field is ready for more.
    press(&mut window, "line");
    for line in ["player.speed = 7", "lives * 10"] {
        window.state.line.replace_text(line);
        type_key(&mut window, Key::Enter);
        assert_eq!(&*window.state.line.text, "");
    }
    wait_until(&mut window, "it is answered", |app| {
        let is = |note: &Note| note.kind == NoteKind::Answer && note.words == "20";
        app.printed.iter().any(|it| matches!(it, Item::Note(note) if is(note)))
    });
    wait_until(&mut window, "the slider moves", |app| {
        let is = |kind: &ControlKind| matches!(kind, ControlKind::Slider { value: 7.0, .. });
        app.live.as_ref().is_some_and(|live| is(&live.panels()[0].1[0].kind))
    });
    type_key(&mut window, Key::Up);
    type_key(&mut window, Key::Up);
    assert_eq!(&*window.state.line.text, "player.speed = 7");
    type_key(&mut window, Key::Down);
    type_key(&mut window, Key::Down);
    assert_eq!(&*window.state.line.text, "");

    // A mistake leaves the game as it is, and is reported.
    fs::write(&main, TUNED.replace("lives = 3;", "lives = ;")).unwrap();
    wait_until(&mut window, "the mistake is told", |app| {
        app.printed.iter().any(|it| matches!(it, Item::Report { .. }))
    });
    wait_until(&mut window, "the game goes on", |app| {
        let said = "Can't reload main.gs. The game still runs the previous version.";
        app.printed.iter().any(|it| matches!(it, Item::Note(note) if note.words == said))
    });
    assert!(window.state.is_running());

    // Once it ends without anything to keep, there is nothing of it to see.
    press(&mut window, "play");
    wait_until(&mut window, "the game stops", |app| !app.is_running());
    assert!(window.state.live.is_none());
    assert!(window.state.is_in_sight(Panel::Outline));
}

#[test]
fn what_was_changed_can_be_kept_after_the_game_has_ended() {
    let game = Game::new("ended");
    let file = game.0.join("player.gs");
    fs::write(&file, "100;").unwrap();
    let mut window = window(Some(&game));
    window.update(|app, _| {
        app.live = live::sample();
        app.reveal(Panel::Game);
        app.live.as_mut().unwrap().end();
    });
    settle(&mut window);
    assert!(window.find("unkept").is_some());

    // The file isn't what the game was started from, so nothing is written over.
    press(&mut window, "keep-all");
    assert!(window.state.problem.as_ref().is_some_and(|why| why.contains("player.gs")));
    assert_eq!(fs::read_to_string(&file).unwrap(), "100;");
    press(&mut window, "put-back");
    assert!(window.state.live.is_none());
    assert!(window.state.is_in_sight(Panel::Outline));
}

#[test]
fn values_are_changed_with_what_fits_them() {
    let game = Game::new("values");
    let mut window = window(Some(&game));
    window.update(|app, _| {
        app.live = live::sample();
        app.reveal(Panel::Game);
    });
    settle(&mut window);
    let has = |window: &Runtime<App>, at: usize| {
        let live = window.state.live.as_ref().unwrap();
        let had = live::value_of(&live.panels()[0].1[at].kind).unwrap();
        live.shown(&live::control_key("Player", at), &had).clone()
    };
    // Nothing answers here, so each is seen as it was changed for a while.
    window.update(|app, _| {
        let live = app.live.as_mut().unwrap();
        live.change("Player", 1, "Jump", live::number(6.0));
    });
    assert_eq!(has(&window, 1), Value::Integer(6));
    press(&mut window, "control Player/5");
    assert_eq!(has(&window, 5), Value::String("#f9b04cff".into()));
}

#[test]
fn another_lumen_can_be_used_and_the_one_in_here_again() {
    let game = Game::new("without");
    let settings = Settings { lumen: Some(game.0.join("nowhere")), ..Settings::default() };
    let mut window = window_with(settings, None, Some(&game));
    press(&mut window, "play");
    assert!(!window.state.is_running());
    assert!(window.find("problem").is_some());
    type_key(&mut window, Key::Command(','));
    press(&mut window, &Page::Games.key());
    // The engine comes last on it.
    let (x, y) = window.find("plays-in").unwrap();
    window.wheel(x, y, -400.0);
    settle(&mut window);
    press(&mut window, "Use Built-in");
    assert!(window.state.settings.lumen.is_none());
}

#[test]
fn the_settings_are_found_and_changed() {
    let game = Game::new("settings");
    let mut window = window_with(Settings::default(), None, Some(&game));
    type_key(&mut window, Key::Command(','));
    for page in Page::GROUPS.concat() {
        press(&mut window, &page.key());
        assert_eq!(window.state.page, page);
    }
    // It goes back the way it came, and forward again.
    for (key, page) in [("back", Page::Chat), ("back", Page::Games), ("forward", Page::Chat)] {
        press(&mut window, key);
        assert_eq!(window.state.page, page);
    }
    // What isn't on a page takes it out of the list, and the first that is left is shown.
    press(&mut window, "asked");
    for letter in "theme".chars() {
        type_key(&mut window, Key::Text(letter.to_string()));
    }
    assert_eq!(window.state.page, Page::Appearance);
    assert!(window.find(&Page::General.key()).is_none());
    press(&mut window, "Dark");
    assert_eq!(window.state.settings.is_dark, Some(true));
}

#[test]
fn a_color_theme_is_seen_before_it_is_chosen() {
    let game = Game::new("themes");
    let mut window = window_with(Settings::default(), None, Some(&game));
    let seen = |window: &Runtime<App>| window.state.theme.get().name;
    let open = |window: &mut Runtime<App>| {
        window.update(|app, tx| Command::Themes.run(app, tx));
        settle(window);
    };
    assert_eq!(seen(&window), "Lumen Dark");
    open(&mut window);
    assert_eq!(seen(&window), "Lumen Dark");
    // The one that is used is in sight, however far down the list it is.
    assert!(window.find("theme Lumen Dark").is_some());
    type_key(&mut window, Key::Down);
    assert_eq!(seen(&window), "Ayu Dark");
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert_eq!(seen(&window), "Lumen Dark");
    assert!(window.state.over.is_none());
    // Enter keeps it, and the system still says whether it is dark.
    open(&mut window);
    for letter in "tokyo dark".chars() {
        type_key(&mut window, Key::Text(letter.to_string()));
    }
    for _ in "dark".chars() {
        type_key(&mut window, Key::Backspace);
    }
    let names = ["Tokyo Night Light", "Tokyo Night"];
    assert_eq!(seen(&window), names[0]);
    type_key(&mut window, Key::Down);
    assert_eq!(seen(&window), names[1]);
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    assert_eq!(seen(&window), names[1]);
    assert_eq!(window.state.settings.dark_theme.as_deref(), Some(names[1]));
    assert_eq!(window.state.settings.is_dark, None);
    // One of the other half changes to that.
    open(&mut window);
    for letter in "latte".chars() {
        type_key(&mut window, Key::Text(letter.to_string()));
    }
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    assert_eq!(seen(&window), "Catppuccin Latte");
    assert_eq!(window.state.settings.is_dark, Some(false));
    // It goes between the two that were chosen.
    window.update(|app, tx| app.change_theme(Some(true), tx));
    settle(&mut window);
    assert_eq!(seen(&window), names[1]);
}

#[test]
fn the_interface_is_as_large_as_somebody_wants() {
    let game = Game::new("interface-size");
    let mut window = window(Some(&game));
    let wide = window.state.width.get();
    let shown = |window: &Runtime<App>| {
        let app = &window.state;
        let own = if app.windows.has_settings { &app.settings_zoom } else { &app.zoom };
        assert!((window.zoom() - own.get().asked).abs() < 0.001);
        (window.state.interface.get(), window.zoom())
    };
    assert_eq!(shown(&window), (1.0, 1.0));
    // It begins as the system says, with the nearest size that there is.
    window.set_system_text_scale(1.22);
    settle(&mut window);
    assert_eq!((shown(&window), window.state.settings.interface_size), ((1.25, 1.25), None));
    assert!((window.state.width.get() - wide / 1.25).abs() < 0.5);

    type_key(&mut window, Key::Command(','));
    press(&mut window, &Page::Appearance.key());
    press(&mut window, "Smaller interface");
    assert_eq!((shown(&window), window.state.settings.interface_size), ((1.1, 1.1), Some(110)));
    press(&mut window, "Use System Size");
    assert_eq!((shown(&window), window.state.settings.interface_size), ((1.25, 1.25), None));

    // Everything still has its room in a window that is too small for that.
    window.update(|app, _| {
        app.has_closed(Some(Beside::Settings));
        app.settings.interface_size = Some(200);
    });
    settle(&mut window);
    let (large, zoom) = shown(&window);
    let (wide_now, tall_now) = (window.state.width.get(), window.state.height.get());
    assert!(large == 2.0 && zoom < 2.0 && zoom > 1.0, "{zoom}");
    assert!(wide_now >= view::LEAST.0 - 0.5 && tall_now >= view::LEAST.1 - 0.5);
    // It is the same at every drawing, and on another screen.
    for scale in [1.0, 2.0, 1.5] {
        window.set_viewport(window.window_viewport(), scale);
        (0..5).for_each(|_| settle(&mut window));
        assert_eq!(shown(&window), (large, zoom));
    }
}

#[test]
fn each_half_has_a_theme_in_the_settings() {
    let mut window = window_with(Settings::default(), None, None);
    type_key(&mut window, Key::Command(','));
    press(&mut window, &Page::Appearance.key());
    // The dark ones are shown first, as it is dark now.
    let (x, y) = window.find("themes of").unwrap();
    window.pointer_down(x - 20.0, y);
    window.pointer_up(x - 20.0, y);
    settle(&mut window);
    press(&mut window, "Alucard");
    // It is for the light, and it is dark now.
    assert_eq!(window.state.theme.get().name, "Lumen Dark");
    assert_eq!(window.state.settings.light_theme.as_deref(), Some("Alucard"));
    press(&mut window, "Light");
    assert_eq!(window.state.theme.get().name, "Alucard");
    press(&mut window, "Lumen Light");
    assert_eq!(window.state.settings.light_theme, None);
    assert_eq!(window.state.theme.get().name, "Lumen Light");
}

#[test]
fn code_and_output_have_letters_of_their_own() {
    let game = Game::new("letters");
    let mut window = window_with(Settings::default(), None, Some(&game));
    type_key(&mut window, Key::Command(','));
    press(&mut window, &Page::Editor.key());
    let sizes = |window: &Runtime<App>| {
        [Use::Code, Use::Output].map(|it| it.style(&window.state.settings).size)
    };
    assert_eq!(sizes(&window), [12.0, 12.0]);
    press(&mut window, "more Code Size");
    press(&mut window, "more Code Size");
    press(&mut window, "more Code Line height");
    // The output's are where a game is played.
    press(&mut window, &Page::Games.key());
    press(&mut window, "less Output Size");
    assert_eq!(sizes(&window), [14.0, 11.0]);
    assert_eq!(Use::Code.line(&window.state.settings), 1.8);
    // A line of code is as tall as was said, and a letter as wide.
    let look = Look::of(window.state.theme.get().is_dark);
    assert_eq!((look.code.line_height, look.output.size), (25.0, 11.0));
    assert!((look.letter() - 6.6).abs() < 0.01, "{}", look.letter());
    // The font that is used until another is chosen comes first, and going back leaves it.
    press(&mut window, "choose Output");
    assert_eq!(window.state.page, Page::Font(Use::Output));
    // What is typed there looks for a font at once.
    for (key, sought) in [(Key::Text("x".to_owned()), "x"), (Key::Backspace, "")] {
        type_key(&mut window, key);
        assert_eq!(window.state.sought.text, sought);
    }
    press(&mut window, "font standard");
    assert_eq!(window.state.settings.output_letters.family, None);
    press(&mut window, "back");
    assert_eq!(window.state.page, Page::Games);
}

#[test]
fn the_app_can_have_another_icon() {
    let mut window = window_with(Settings::default(), None, None);
    type_key(&mut window, Key::Command(','));
    press(&mut window, &Page::Appearance.key());
    // They come last on it.
    let (x, y) = window.find("Lumen Dark").unwrap();
    window.wheel(x, y, -2000.0);
    settle(&mut window);
    press(&mut window, "icon Wisp");
    assert_eq!(window.state.settings.app_icon.as_deref(), Some("Wisp"));
    press(&mut window, "icon Graphite");
    assert_eq!(window.state.settings.app_icon, None);
}

#[test]
fn a_font_is_used_with_what_stands_in_for_it() {
    let mut settings = Settings::default();
    let (inter, mono) = ("Inter".to_owned(), "JetBrains Mono".to_owned());
    assert_eq!(fonts::families(&settings), (inter, mono));
    settings.code_letters.family = Some("Menlo".to_owned());
    assert_eq!(fonts::families(&settings).1, "\"Menlo\", JetBrains Mono");
    // What is printed is as code is, unless it has a font of its own.
    assert_eq!(Use::Output.family(&settings), "Menlo");
    settings.output_letters.family = Some("Monaco".to_owned());
    assert_eq!(Use::Output.family(&settings), "Monaco");
    // What makes no sense in the file is brought to what can be read.
    settings.code_letters.size = Some(900.0);
    assert_eq!(Use::Code.style(&settings).size, 20.0);
}

/// The files that are open, with the one that is seen in brackets.
fn tabs(window: &Runtime<App>) -> String {
    let tabs = &window.state.tabs;
    let name = |(at, it): (usize, &Shown)| {
        let name = it.opened.file.name();
        if at == tabs.at() { format!("[{name}]") } else { name.to_owned() }
    };
    tabs.all().iter().enumerate().map(name).collect::<Vec<_>>().join(" ")
}

/// Presses what a menu that is open has.
fn choose(window: &mut Runtime<App>, name: &str) {
    let [x, y, w, h] = window.find_by_role("menuitem", name).unwrap().rect;
    window.pointer_down(x + w / 2.0, y + h / 2.0);
    window.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(window);
}

fn press_twice(window: &mut Runtime<App>, key: &str) {
    let (x, y) = window.find(key).unwrap();
    for _ in 0..2 {
        window.pointer_down(x, y);
        window.pointer_up(x, y);
        window.frame(1.0 / 60.0);
    }
    settle(window);
}

#[test]
fn files_have_tabs() {
    let game = Game::new("tabs");
    for name in ["a.gs", "b.gs", "c.gs"] {
        fs::write(game.0.join(name), "let x = 1;\n".repeat(200)).unwrap();
    }
    let mut window = window(Some(&game));
    // Those that are only looked at make way for each other.
    press(&mut window, "a.gs");
    press(&mut window, "b.gs");
    assert_eq!(tabs(&window), "[b.gs]");
    press_twice(&mut window, "b.gs");
    press(&mut window, "c.gs");
    press_twice(&mut window, "tab c.gs");
    press(&mut window, "a.gs");
    assert_eq!(tabs(&window), "b.gs c.gs [a.gs]");
    press(&mut window, "tab b.gs");
    assert_eq!(tabs(&window), "[b.gs] c.gs a.gs");

    let tab =
        |shift| KeyEvent { key: Key::Tab, mods: Mods { ctrl: true, shift, ..Mods::default() } };
    window.key(tab(true));
    settle(&mut window);
    assert_eq!(tabs(&window), "b.gs c.gs [a.gs]");
    window.key(tab(false));
    settle(&mut window);
    assert_eq!(tabs(&window), "[b.gs] c.gs a.gs");

    // One is pulled past the next, and stays there.
    let (x, y) = window.find("tab b.gs").unwrap();
    let step = window.find("tab c.gs").unwrap().0 - x;
    window.pointer_down(x, y);
    for part in 1..=10 {
        window.pointer_move(x + step * part as f32 / 10.0, y);
        window.frame(1.0 / 60.0);
    }
    window.pointer_up(x + step, y);
    settle(&mut window);
    assert_eq!(tabs(&window), "c.gs [b.gs] a.gs");

    type_key(&mut window, Key::Command('w'));
    assert_eq!(tabs(&window), "c.gs [a.gs]");
    press(&mut window, "tab c.gs/close");
    assert_eq!(tabs(&window), "[a.gs]");
    let again = Mods { shift: true, cmd: true, ..Mods::default() };
    for _ in 0..2 {
        window.key(KeyEvent { key: Key::Command('t'), mods: again });
    }
    settle(&mut window);
    assert_eq!(tabs(&window), "c.gs [b.gs] a.gs");

    // The menu of one leaves the toolbar as it is.
    let was = window.find("tab b.gs").unwrap();
    window.secondary_down(was.0, was.1);
    window.secondary_up(was.0, was.1);
    settle(&mut window);
    assert_eq!(window.find("tab b.gs"), Some(was));
    choose(&mut window, "Close to the Right");
    assert_eq!(tabs(&window), "c.gs [b.gs]");
    window.secondary_down(was.0, was.1);
    window.secondary_up(was.0, was.1);
    settle(&mut window);
    choose(&mut window, "Close Others");
    assert_eq!(tabs(&window), "[b.gs]");

    window.update(|app, _| app.close_all());
    settle(&mut window);
    assert!(window.find("new-tab-page").is_some());
    assert!(!window.state.right().is_open());
}

#[test]
fn a_tab_shows_what_closes_it_under_the_pointer() {
    let game = Game::new("tabs-close");
    for name in ["a.gs", "b.gs"] {
        fs::write(game.0.join(name), "let x = 1;\n").unwrap();
    }
    let mut window = window(Some(&game));
    press_twice(&mut window, "a.gs");
    press_twice(&mut window, "b.gs");
    let opacity = |window: &Runtime<App>, name: &str| {
        window.find_by_role("button", &format!("Close {name}")).unwrap().opacity
    };
    assert_eq!([opacity(&window, "a.gs"), opacity(&window, "b.gs")], [0.0, 1.0]);
    let (x, y) = window.find("tab a.gs").unwrap();
    window.pointer_move(x, y);
    settle(&mut window);
    assert_eq!([opacity(&window, "a.gs"), opacity(&window, "b.gs")], [1.0, 1.0]);

    // One that isn't saved has a dot there, until the pointer comes.
    window.update(|app, _| app.text_mut().unwrap().set_text("let x = 2;\n"));
    settle(&mut window);
    assert_eq!(opacity(&window, "b.gs"), 0.0);
    let (x, y) = window.find("tab b.gs").unwrap();
    window.pointer_move(x, y);
    settle(&mut window);
    assert_eq!([opacity(&window, "a.gs"), opacity(&window, "b.gs")], [0.0, 1.0]);
}

/// Every tab of every page. The page that has the keys has a star.
fn panes(window: &Runtime<App>) -> String {
    let all = &window.state.tabs;
    let one = |pane| {
        let before = all.mean(Some(pane));
        let named = format!("{}{}", if all.is_here() { "*" } else { "" }, tabs(window));
        all.mean(before);
        named
    };
    all.pages().all().into_iter().map(one).collect::<Vec<_>>().join(" | ")
}

fn drag_to(window: &mut Runtime<App>, from: (f32, f32), to: (f32, f32)) {
    window.pointer_down(from.0, from.1);
    for part in 1..=10 {
        let part = part as f32 / 10.0;
        window.pointer_move(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
        window.frame(1.0 / 60.0);
    }
    window.pointer_up(to.0, to.1);
    settle(window);
}

fn rect(window: &Runtime<App>, key: &str) -> [f32; 4] {
    let all = window.elements();
    all.iter().find(|it| it.key.as_deref() == Some(key) && !it.exiting).unwrap().rect
}

/// Where a part of a page is, in the window.
fn part_of(window: &Runtime<App>, pane: u32, x: f32, y: f32) -> (f32, f32) {
    let [left, top, wide, tall] = rect(window, &format!("pane {pane}"));
    (left + wide * x, top + tall * y)
}

#[test]
fn files_are_beside_each_other() {
    let game = Game::new("beside");
    for name in ["a.gs", "b.gs", "c.gs"] {
        fs::write(game.0.join(name), format!("let name = \"{name}\";\n").repeat(200)).unwrap();
    }
    fs::write(game.0.join("page.md"), "# A page\n\nWith words.\n").unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "a.gs");
    press_twice(&mut window, "b.gs");
    // A tab that is let go near the right gets a page there.
    let tab = window.find("tab a.gs").unwrap();
    let first = window.state.tabs.here();
    let right = part_of(&window, first, 0.95, 0.5);
    drag_to(&mut window, tab, right);
    assert_eq!(panes(&window), "[b.gs] | *[a.gs]");
    let second = window.state.tabs.here();
    // Both are seen, and whoever types writes in the one that has the keys.
    assert!(window.find("page of a.gs").is_some() && window.find("page of b.gs").is_some());
    window.key(KeyEvent { key: Key::Text("x".to_owned()), mods: Mods::default() });
    settle(&mut window);
    let text = |window: &Runtime<App>, path: &str| {
        let mut all = window.state.tabs.every();
        let shown = all.find(|it| it.path() == path).unwrap();
        let Content::Text(editor) = &shown.opened.content else { panic!("{path}") };
        editor.text().to_owned()
    };
    assert!(text(&window, "a.gs").starts_with("xlet"));
    // A press on the other gives it the keys, and does what it does.
    let at = part_of(&window, first, 0.6, 0.5);
    window.pointer_move(at.0, at.1);
    window.frame(1.0 / 60.0);
    window.pointer_down(at.0, at.1);
    window.pointer_up(at.0, at.1);
    settle(&mut window);
    assert_eq!(panes(&window), "*[b.gs] | [a.gs]");
    window.key(KeyEvent { key: Key::Text("y".to_owned()), mods: Mods::default() });
    settle(&mut window);
    assert!(text(&window, "b.gs").contains('y') && !text(&window, "a.gs").contains('y'));
    // A key goes to the next one, and what is pressed in the list opens there.
    let mods = Mods { cmd: true, alt: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Right, mods });
    settle(&mut window);
    assert_eq!(panes(&window), "[b.gs] | *[a.gs]");
    window.key(KeyEvent { key: Key::Text("z".to_owned()), mods: Mods::default() });
    settle(&mut window);
    assert!(text(&window, "a.gs").contains('z'));
    press(&mut window, "page.md");
    assert_eq!(panes(&window), "[b.gs] | *a.gs [page.md]");
    // A file from the list goes under a page.
    let file = window.find("c.gs").unwrap();
    let under = part_of(&window, first, 0.5, 0.97);
    drag_to(&mut window, file, under);
    assert_eq!(panes(&window), "[b.gs] | *[c.gs] | a.gs [page.md]");
    // Among the tabs of another page.
    let tab = window.find("tab c.gs").unwrap();
    let before = window.find("tab a.gs").unwrap();
    drag_to(&mut window, tab, (before.0 - 12.0, before.1));
    assert_eq!(panes(&window), "[b.gs] | *[c.gs] a.gs page.md");
    // What is between them can be moved.
    let [_, _, was, _] = rect(&window, &format!("pane {first}"));
    let [left, top, _, tall] = rect(&window, &format!("pane {second}"));
    drag_to(&mut window, (left, top + tall / 2.0), (left - 90.0, top + tall / 2.0));
    let [_, _, now, _] = rect(&window, &format!("pane {first}"));
    assert!((was - now - 90.0).abs() < 2.0, "{was} {now}");
    // Closing the last tab of a page gives the room to the other.
    press(&mut window, "tab b.gs/close");
    assert_eq!(panes(&window), "[b.gs] | *[c.gs] a.gs page.md");
    window.update(|app, _| app.answer_closing(Some(false)));
    settle(&mut window);
    assert_eq!(panes(&window), "*[c.gs] a.gs page.md");
}

#[test]
fn every_file_is_searched_and_replaced_in() {
    let game = Game::new("search-all");
    fs::write(game.0.join("a.gs"), "let slime = 1;\n// A slime.\n").unwrap();
    fs::write(game.0.join("b.gs"), "let other = 2;\r\nlet slime = 3;\r\n").unwrap();
    fs::write(game.0.join("page.md"), "# Slime\n").unwrap();
    let mut window = window(Some(&game));
    let found = |window: &Runtime<App>| {
        let all = &window.state.searching.looked.files;
        all.iter().map(|it| format!("{} {}", it.0, it.1.len())).collect::<Vec<_>>().join(", ")
    };
    press_twice(&mut window, "a.gs");
    let mods = Mods { cmd: true, shift: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command('f'), mods });
    settle(&mut window);
    type_key(&mut window, Key::Text("slime".to_owned()));
    wait_until(&mut window, "nothing was found", |app| app.searching.looked.count() == 4);
    assert_eq!(found(&window), "a.gs 2, b.gs 1, page.md 1");
    // One that is pressed is opened, and what was found is selected.
    press(&mut window, "found b.gs 0");
    assert_eq!(opened(&window), "b.gs");
    let chosen = |window: &Runtime<App>| {
        let editor = window.state.text().unwrap();
        let (from, to) = editor.edit.range();
        (editor.known().line_of(from), editor.text()[from..to].to_owned())
    };
    assert_eq!(chosen(&window), (1, "slime".to_owned()));
    // What is typed and not saved is looked through as well.
    press(&mut window, "tab a.gs");
    window.update(|app, _| app.text_mut().unwrap().set_text("let slime = 1;\n"));
    window.update(|app, _| app.has_typed());
    wait_until(&mut window, "it still finds the old text", |app| {
        app.searching.looked.count() == 3 && !app.searching.is_busy()
    });
    // Only capitals that are the same, and all of them become something else.
    window.update(|app, _| {
        app.change_searching(|it| it.is_exact = true);
        app.searching.is_replacing = true;
        app.searching.with = rune::TextEdit::new("ghost");
    });
    wait_until(&mut window, "capitals don't matter", |app| {
        app.searching.looked.count() == 2 && !app.searching.is_busy()
    });
    settle(&mut window);
    press(&mut window, "replace-everywhere");
    let read = |path: &str| fs::read_to_string(game.0.join(path)).unwrap();
    // The one with changes that aren't saved still has them, and is not written.
    assert_eq!(window.state.text().unwrap().text(), "let ghost = 1;\n");
    assert_eq!(read("a.gs"), "let slime = 1;\n// A slime.\n");
    assert_eq!(read("b.gs"), "let other = 2;\r\nlet ghost = 3;\r\n");
    assert_eq!(read("page.md"), "# Slime\n");
    wait_until(&mut window, "it is still found", |app| {
        app.searching.looked.count() == 0 && !app.searching.is_busy()
    });
    settle(&mut window);
    // All of it can be taken back.
    press(&mut window, "take-back");
    assert_eq!(window.state.text().unwrap().text(), "let slime = 1;\n");
    assert_eq!(read("b.gs"), "let other = 2;\r\nlet slime = 3;\r\n");
    assert!(window.state.problem.is_none());
    // Only one of them, with the button in its row.
    wait_until(&mut window, "it isn't found again", |app| {
        app.searching.looked.count() == 2 && !app.searching.is_busy()
    });
    press(&mut window, "found b.gs 0/replace-these");
    assert_eq!(read("b.gs"), "let other = 2;\r\nlet ghost = 3;\r\n");
    assert_eq!(window.state.text().unwrap().text(), "let slime = 1;\n");
    // The panel goes away, and is empty of nothing when it comes back.
    press(&mut window, "Search/close");
    assert!(window.find("search").is_none());
    window.key(KeyEvent { key: Key::Command('f'), mods });
    settle(&mut window);
    assert!(window.find("search").is_some());
    assert_eq!(window.state.searching.words.text, "slime");
}

#[test]
fn a_page_is_split_by_keys_and_kept() {
    let game = Game::new("split-keys");
    fs::write(game.0.join("a.gs"), "let x = 1;\n").unwrap();
    fs::write(game.0.join("b.gs"), "let y = 1;\n").unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "a.gs");
    type_key(&mut window, Key::Command('\\'));
    assert_eq!(window.state.tabs.pages().all().len(), 2);
    assert!(window.find("new-tab-page").is_some());
    press_twice(&mut window, "b.gs");
    assert_eq!(panes(&window), "[a.gs] | *[b.gs]");
    let was = window.state.tabs.pages().clone();
    window.update(|app, _| app.keep_settings());
    let mut again = window_with(window.state.settings.clone(), None, Some(&game));
    settle(&mut again);
    assert_eq!(panes(&again), "[a.gs] | *[b.gs]");
    assert_eq!(again.state.tabs.pages(), &was);
    window.update(|app, _| app.join_pages());
    settle(&mut window);
    assert_eq!(panes(&window), "*a.gs [b.gs]");
}

/// Nothing of the file before is seen through the next one, and nothing flies across the tabs.
#[test]
fn the_next_tab_is_there_at_once() {
    let game = Game::new("at-once");
    fs::write(game.0.join("page.md"), "# A page\n\nWith words.\n").unwrap();
    fs::write(game.0.join("a.gs"), "let x = 1;\n").unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "a.gs");
    press_twice(&mut window, "page.md");
    press(&mut window, "tab a.gs");
    let places = |window: &Runtime<App>| {
        ["a.gs", "page.md"].map(|it| window.find(&format!("tab {it}/icon")))
    };
    let was = places(&window);
    assert!(was.iter().all(Option::is_some));
    let (x, y) = window.find("tab page.md").unwrap();
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    window.frame(1.0 / 60.0);
    assert!(window.find("page of page.md").is_some());
    assert!(window.find("page of a.gs").is_none());
    assert_eq!(places(&window), was);
    let controls = window.find("page-or-source");
    settle(&mut window);
    assert_eq!(window.find("page-or-source"), controls);
    assert_eq!(places(&window), was);
}

#[test]
fn the_tab_that_is_seen_is_in_sight() {
    let game = Game::new("many");
    let names: Vec<String> = (0..20).map(|at| format!("file{at:02}.gs")).collect();
    for name in &names {
        fs::write(game.0.join(name), "").unwrap();
    }
    let mut window = window(Some(&game));
    let (right, _) = window.find("play").unwrap();
    for name in &names {
        window.update(|app, _| {
            let files = &app.project.as_ref().unwrap().files;
            let file = files.iter().find(|file| file.path == *name).unwrap().clone();
            app.open_file(&file);
            app.tabs.keep(name);
        });
        settle(&mut window);
        let (x, _) = window.find(&format!("tab {name}")).unwrap();
        assert!(x < right, "{name} is at {x}, past {right}");
    }
    window.update(|app, _| app.go_to_tab("file00.gs"));
    settle(&mut window);
    let (left, _) = window.find("tab file00.gs").unwrap();
    let (body, _) = window.find("tab file01.gs").unwrap();
    assert!(left > 0.0 && left < body);
}

/// The number of the first line of a text that is seen, from 0.
fn top_line(window: &Runtime<App>) -> usize {
    window.state.text().unwrap().top.get()
}

/// Whoever comes back to a file finds it as it was left.
#[test]
fn a_file_is_as_it_was_left() {
    let game = Game::new("left");
    fs::write(game.0.join("long.gs"), "let x = 1;\n".repeat(300)).unwrap();
    let mut window = preview(&game);
    window.update(|app, _| app.tabs.keep("resources/still.gif"));
    press(&mut window, "closer");
    let zoom = camera(&window).zoom();
    press_twice(&mut window, "long.gs");
    let (x, y) = window.find("body").unwrap();
    window.pointer_move(x, y);
    window.wheel(x, y, -2_000.0);
    settle(&mut window);
    let place = |window: &Runtime<App>| (window.find("lines"), top_line(window));
    let was = place(&window);
    assert!(was.1 > 50, "{was:?}");
    press(&mut window, "tab resources/still.gif");
    assert_eq!(camera(&window).zoom(), zoom);
    press(&mut window, "tab long.gs");
    assert_eq!(place(&window), was);
}

#[test]
fn the_last_game_has_its_files_open_again() {
    let game = Game::new("open-again");
    let file = game.0.join("kept/settings");
    fs::write(game.0.join("gone.gs"), "").unwrap();
    let mut window = window_with(Settings::default(), Some(file.clone()), Some(&game));
    for key in ["main.gs", "gone.gs", "resources/", "resources/hero.png", "resources/hit.wav"] {
        press_twice(&mut window, key);
        if key.ends_with('/') {
            press(&mut window, key);
        }
    }
    press(&mut window, "tab resources/hero.png");
    window.state.close();
    fs::remove_file(game.0.join("gone.gs")).unwrap();
    let window = window_with(Settings::read(&file), None, Some(&game));
    assert_eq!(tabs(&window), "main.gs [hero.png] hit.wav");
}

/// What is in the toolbar has to be where it was, also on the way.
#[test]
fn the_toolbar_stays_where_it_is_when_a_side_closes_or_opens() {
    let game = Game::new("still");
    let mut window = preview(&game);
    let keys = ["toggle-sidebar", "game", "play", "open-outside", "toggle-output", "toggle-panel"];
    let places = |window: &Runtime<App>| keys.map(|key| window.find(key).unwrap());
    let before = places(&window);
    let sides =
        |window: &Runtime<App>| (window.state.sidebar.is_open(), window.state.right().is_open());
    for (key, after) in [
        ("toggle-panel", (true, false)),
        ("toggle-sidebar", (false, false)),
        ("toggle-panel", (false, true)),
        ("toggle-sidebar", (true, true)),
    ] {
        let (x, y) = window.find(key).unwrap();
        window.pointer_down(x, y);
        window.pointer_up(x, y);
        for _ in 0..60 {
            window.frame(1.0 / 60.0);
            for (key, (is, was)) in keys.iter().zip(places(&window).iter().zip(&before)) {
                let far = (is.0 - was.0).abs().max((is.1 - was.1).abs());
                assert!(far < 0.6, "`{key}` went from {was:?} to {is:?}");
            }
        }
        assert_eq!(sides(&window), after);
    }
}

#[test]
fn markdown_is_a_page_until_its_source_is_asked_for() {
    let game = Game::new("page");
    let links =
        "# Hi\n\n![Hero](resources/hero.png)\n\n| a |\n| --- |\n| ![Small](resources/hero.png) |\n";
    fs::write(game.0.join("README.md"), links).unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "README.md");
    assert!(window.find("page README.md").is_some());
    let page = window.state.opened().unwrap().file.clone();
    let picture = |link: &str| window.state.pictures.get(&page, link);
    assert!(picture("resources/hero.png").is_some_and(|it| it.image.is_ready()));
    assert!(picture("../hero.png").is_none());

    let source = Mods { cmd: true, alt: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command('p'), mods: source });
    settle(&mut window);
    assert!(window.find("page README.md").is_none());
    assert!(window.find("lines").is_some());
    window.key(KeyEvent { key: Key::Command('p'), mods: source });
    settle(&mut window);
    assert!(window.find("page README.md").is_some());

    window.update(|app, tx| app.follow("no.png", tx));
    settle(&mut window);
    assert!(window.find("problem").is_some());
    window.update(|app, tx| app.follow("resources/hero.png", tx));
    settle(&mut window);
    assert_eq!(opened(&window), "resources/hero.png");
    assert!(window.find("problem").is_none());
}

#[test]
fn a_file_that_is_gone_is_closed_when_the_folder_is_read_again() {
    let game = Game::new("reads");
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/hero.png");
    fs::remove_file(game.0.join("resources/hero.png")).unwrap();
    fs::write(game.0.join("world.gs"), "").unwrap();
    window.update(|app, _| app.read_again());
    settle(&mut window);
    assert_eq!(opened(&window), "");
    assert!(window.find("world.gs").is_some());
}

#[test]
fn says_why_a_folder_is_not_a_game_and_keeps_the_one_that_is_open() {
    let game = Game::new("keeps");
    let mut window = window(Some(&game));
    window.update(|app, _| app.open_project(&game.0.join("resources")));
    settle(&mut window);
    assert!(window.find("problem").is_some());
    assert_eq!(opened(&window), "main.gs");
}

#[test]
fn asks_for_a_game_when_there_is_none() {
    let window = window(None);
    assert!(window.find("welcome").is_some());
}

#[test]
fn a_narrow_window_shows_one_side_at_a_time() {
    let game = Game::new("narrow");
    let mut app = App::new(Settings::default(), None);
    app.open_project(&game.0);
    let mut window = Runtime::new(app, view::window, (660.0, 500.0), Env::new(true, 1.0));
    settle(&mut window);
    // A side that is closed stays in the tree, so this asks the state.
    let sides =
        |window: &Runtime<App>| (window.state.sidebar.is_open(), window.state.right().is_open());
    assert_eq!(sides(&window), (true, false));
    press(&mut window, "toggle-panel");
    assert_eq!(sides(&window), (false, true));
    press(&mut window, "toggle-sidebar");
    assert_eq!(sides(&window), (true, false));
}

/// Makes a picture that can be looked at and not drawn on.
fn still(game: &Game) {
    let image = from_png(&fs::read(game.0.join("resources/hero.png")).unwrap()).unwrap();
    fs::write(game.0.join("resources/still.gif"), gif::write(&[(image, 100)])).unwrap();
}

/// A window that shows the picture of a game.
fn preview(game: &Game) -> Runtime<App> {
    still(game);
    let mut window = window(Some(game));
    press(&mut window, "resources/");
    press(&mut window, "resources/still.gif");
    assert_eq!(opened(&window), "resources/still.gif");
    window
}

fn camera(window: &Runtime<App>) -> &Camera {
    window.state.camera().unwrap()
}

fn type_key(window: &mut Runtime<App>, key: Key) {
    // Such a key is only ever heard with the one that is held for it.
    let mods = Mods { cmd: matches!(key, Key::Command(_)), ..Mods::default() };
    window.key(KeyEvent { key, mods });
    settle(window);
}

#[test]
fn a_preview_is_drawn_larger_and_smaller() {
    let game = Game::new("zoom");
    let mut window = preview(&game);
    assert_eq!((camera(&window).zoom(), camera(&window).is_fitting()), (32.0, true));
    press(&mut window, "closer");
    assert_eq!(camera(&window).zoom(), 40.0);
    press(&mut window, "further");
    press(&mut window, "further");
    assert_eq!(camera(&window).zoom(), 24.0);
    press(&mut window, "actual-size");
    assert_eq!(camera(&window).zoom(), 1.0);
    press(&mut window, "fit");
    assert!(camera(&window).is_fitting());

    type_key(&mut window, Key::Command('-'));
    assert_eq!(camera(&window).zoom(), 24.0);
    type_key(&mut window, Key::Text("+".to_owned()));
    assert_eq!(camera(&window).zoom(), 32.0);
    type_key(&mut window, Key::Text("1".to_owned()));
    assert_eq!(camera(&window).zoom(), 1.0);
    type_key(&mut window, Key::Text("0".to_owned()));
    assert!(camera(&window).is_fitting());
}

#[test]
fn a_preview_is_moved_and_follows_the_wheel() {
    let game = Game::new("pan");
    let mut window = preview(&game);
    let (x, y) = window.find("stage").unwrap();
    let before = camera(&window).place();
    window.pointer_down(x, y);
    settle(&mut window);
    window.pointer_move(x + 30.0, y + 12.0);
    settle(&mut window);
    assert!(camera(&window).is_held());
    window.pointer_up(x + 30.0, y + 12.0);
    settle(&mut window);
    let after = camera(&window).place();
    assert!(!camera(&window).is_held());
    assert_eq!([after[0] - before[0], after[1] - before[1]], [30.0, 12.0]);

    // Two fingers move it. With the command key they zoom, and what is under them stays there.
    window.wheel_event(WheelEvent::new(-10.0, -20.0).at(x, y).precise(true));
    settle(&mut window);
    let moved = camera(&window).place();
    assert_eq!([moved[0] - after[0], moved[1] - after[1]], [-10.0, -20.0]);
    assert_eq!(camera(&window).zoom(), 32.0);
    for (down, is_larger) in [(60.0, true), (-60.0, false)] {
        let before = camera(&window).zoom();
        let mods = Mods { cmd: true, ..Mods::default() };
        window.wheel_event(WheelEvent::new(3.0, down).at(x, y).precise(true).mods(mods));
        settle(&mut window);
        assert_eq!(camera(&window).zoom() > before, is_larger);
    }
    let back = camera(&window).place();
    assert!((camera(&window).zoom() - 32.0).abs() < 0.01);
    assert!((back[0] - moved[0]).abs() < 0.1 && (back[1] - moved[1]).abs() < 0.1);
    window.update(|app, _| app.camera_mut().unwrap().zoom_to(32.0, None));
    settle(&mut window);

    window.wheel_event(WheelEvent::new(0.0, 40.0).at(x, y));
    settle(&mut window);
    assert_eq!(camera(&window).zoom(), 40.0);
    window.magnify_event(MagnifyEvent::new(-0.5).at(x, y));
    settle(&mut window);
    assert_eq!(camera(&window).zoom(), 20.0);

    let before = camera(&window).place();
    type_key(&mut window, Key::Left);
    assert_eq!(camera(&window).place()[0] - before[0], 48.0);
}

#[test]
fn what_is_typed_to_find_a_file_does_not_move_a_preview() {
    let game = Game::new("typed");
    let mut window = preview(&game);
    press(&mut window, "find");
    for typed in ["1", "-", "0"] {
        type_key(&mut window, Key::Text(typed.to_owned()));
    }
    type_key(&mut window, Key::Left);
    assert_eq!(window.state.typed.text, "1-0");
    assert!(camera(&window).is_fitting());
}

#[test]
fn a_picture_that_is_read_again_is_seen_from_the_same_place() {
    let game = Game::new("again");
    let mut window = preview(&game);
    press(&mut window, "closer");
    window.update(|app, _| app.read_again());
    settle(&mut window);
    assert_eq!(camera(&window).zoom(), 40.0);
    press(&mut window, "main.gs");
    assert!(window.state.camera().is_none());
    press(&mut window, "resources/hero.png");
    assert!(camera(&window).is_fitting());
}

/// A window that shows a picture to draw on, whose settings are kept in the game's folder.
fn sprite(game: &Game) -> Runtime<App> {
    let settings = game.0.join(".settings/settings");
    let mut window = window_with(Settings::default(), Some(settings), Some(game));
    press(&mut window, "resources/");
    press(&mut window, "resources/hero.png");
    assert_eq!(opened(&window), "resources/hero.png");
    window
}

#[test]
fn a_number_is_typed_with_two_sprites_beside_each_other() {
    let game = Game::new("numbers-beside");
    fs::copy(game.0.join("resources/hero.png"), game.0.join("resources/other.png")).unwrap();
    let mut window = sprite(&game);
    window.set_viewport((2400.0, 900.0), 1.0);
    window.update(|app, tx| Command::SplitRight.run(app, tx));
    window.update(|app, _| app.open_and_keep("resources/other.png"));
    settle(&mut window);
    let within = format!("pane {}/", window.state.tabs.here());
    let all = window.elements();
    let is_it = |it: &&rune::ElementInfo| it.path.contains(&within) && it.path.ends_with("/size");
    let [x, y, wide, tall] = all.iter().find(is_it).unwrap().rect;
    window.pointer_down(x + wide / 2.0, y + tall / 2.0);
    window.pointer_up(x + wide / 2.0, y + tall / 2.0);
    settle(&mut window);
    letters(&mut window, "7");
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.art.tools.brush.size, 7);
}

#[test]
fn a_frame_is_brought_into_sight_for_a_layer_in_a_closed_group() {
    let game = Game::new("closed-frame");
    let mut window = sprite(&game);
    window.update(|app, tx| Act::NewGroup.run(app, tx));
    let change = |window: &mut Runtime<App>, change: fn(&mut studio_core::sprite::Document)| {
        window.update(|app, _| _ = app.change_sprite(|editor, _| change(&mut editor.document)));
        settle(window);
    };
    change(&mut window, |document| {
        document.edit("Frames", |sprite| {
            (0..59).for_each(|at| sprite.add_frame(at, Begin::Copy));
            let group = sprite.layers.iter().position(|it| it.is_group).unwrap();
            sprite.layers[group].is_open = false;
        });
        document.go_to_layer(0);
    });
    assert!(!window.state.sprite().unwrap().sprite().is_listed(0), "it is in the group");
    assert!(window.find("frame 37").is_none());
    change(&mut window, |document| document.go_to_frame(36));
    assert!(window.find("frame 37").is_some());
}

/// Where a pixel of the sprite is in the window.
fn pixel(window: &Runtime<App>, [x, y]: [i32; 2]) -> (f32, f32) {
    let (middle_x, middle_y) = window.find("stage").unwrap();
    let (camera, area) = (camera(window), window.state.sprite().unwrap().sprite().area());
    let ([left, top, wide, tall], zoom) = (camera.place(), camera.zoom());
    // It is in the middle of its room, as nobody has moved it.
    let _ = (left, top, area);
    let from = [middle_x - wide / 2.0, middle_y - tall / 2.0];
    (from[0] + (x as f32 + 0.5) * zoom, from[1] + (y as f32 + 0.5) * zoom)
}

fn drag(window: &mut Runtime<App>, from: [i32; 2], to: [i32; 2]) {
    let ((x, y), (to_x, to_y)) = (pixel(window, from), pixel(window, to));
    window.pointer_down(x, y);
    settle(window);
    window.pointer_move((x + to_x) / 2.0, (y + to_y) / 2.0);
    window.pointer_move(to_x, to_y);
    settle(window);
    window.pointer_up(to_x, to_y);
    settle(window);
}

fn color_at(window: &Runtime<App>, at: [i32; 2]) -> [u8; 4] {
    window.state.sprite().unwrap().document.color_at(at, true)
}

fn on_disk(game: &Game, path: &str) -> SpriteFile {
    SpriteFile::read(&fs::read(game.0.join(path)).unwrap()).unwrap()
}

const BLACK: [u8; 4] = [26, 28, 44, 255];

#[test]
fn a_picture_is_drawn_on_and_stays_a_picture() {
    let game = Game::new("draw");
    let mut window = sprite(&game);
    window.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut window, [0, 0], [1, 0]);
    assert_eq!([color_at(&window, [0, 0]), color_at(&window, [1, 0])], [BLACK; 2]);
    assert_eq!(color_at(&window, [1, 1]), [255, 0, 0, 255]);
    assert!(window.find("unsaved").is_some());

    type_key(&mut window, Key::Command('z'));
    assert_eq!(color_at(&window, [0, 0]), [255, 0, 0, 255]);
    assert!(window.find("unsaved").is_none(), "it is again as it was");
    let shift = Mods { shift: true, cmd: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command('z'), mods: shift });
    settle(&mut window);
    assert_eq!(color_at(&window, [0, 0]), BLACK);

    type_key(&mut window, Key::Command('s'));
    assert!(window.find("unsaved").is_none());
    let image = from_png(&fs::read(game.0.join("resources/hero.png")).unwrap()).unwrap();
    assert_eq!([image.get([0, 0]), image.get([1, 1])], [BLACK, [255, 0, 0, 255]]);
    assert_eq!(opened(&window), "resources/hero.png");
    // What was saved here isn't taken for a change from elsewhere.
    window.update(|app, _| app.catch_up());
    assert!(window.state.sprite().unwrap().document.can_undo().is_some());
}

#[test]
fn a_picture_with_layers_becomes_a_sprite_that_writes_the_picture() {
    let game = Game::new("layers");
    let mut window = sprite(&game);
    press(&mut window, "new-layer");
    window.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut window, [0, 1], [0, 1]);
    assert_eq!(window.state.sprite().unwrap().sprite().layers.len(), 2);
    press(&mut window, "save");
    assert_eq!(opened(&window), "resources/hero.sprite");
    let file = on_disk(&game, "resources/hero.sprite");
    assert_eq!((file.sprite.layers.len(), file.exports.as_deref()), (2, Some("hero.png")));
    let picture = || from_png(&fs::read(game.0.join("resources/hero.png")).unwrap()).unwrap();
    assert_eq!(picture().get([0, 1]), BLACK);

    // A second frame makes the picture wider, as a sheet has them beside each other.
    press(&mut window, "new-frame");
    type_key(&mut window, Key::Command('s'));
    assert_eq!(picture().area().w * picture().area().h, 8);

    // The picture says who writes it, and leads there.
    press(&mut window, "resources/hero.png");
    press(&mut window, "Open Sprite");
    assert_eq!(opened(&window), "resources/hero.sprite");
}

#[test]
fn a_sprite_never_writes_outside_its_folder() {
    let game = Game::new("outside");
    let mut file = SpriteFile::new(studio_core::sprite::Sprite::new(2, 2));
    file.exports = Some("../main.png".to_owned());
    fs::write(game.0.join("resources/bad.sprite"), file.write().unwrap()).unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/bad.sprite");
    drag(&mut window, [0, 0], [1, 1]);
    type_key(&mut window, Key::Command('s'));
    assert!(!window.state.is_changed());
    assert!(!game.0.join("main.png").exists());
}

#[test]
fn asks_before_changes_are_lost() {
    let game = Game::new("closing");
    let mut window = sprite(&game);
    window.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut window, [0, 0], [0, 0]);
    type_key(&mut window, Key::Command('w'));
    assert!(window.state.closing.is_some());
    press(&mut window, "Cancel");
    assert_eq!((opened(&window), window.state.is_changed()), ("resources/hero.png", true));
    type_key(&mut window, Key::Command('w'));
    press(&mut window, "Don't Save");
    assert!(window.state.sprite().is_none());
    press(&mut window, "resources/hero.png");
    assert_eq!(color_at(&window, [0, 0]), [255, 0, 0, 255], "they are gone for good");

    drag(&mut window, [0, 0], [0, 0]);
    type_key(&mut window, Key::Command('w'));
    press(&mut window, "Save");
    assert!(window.state.sprite().is_none());
    press(&mut window, "resources/hero.png");
    assert_eq!(color_at(&window, [0, 0]), BLACK);

    // Return saves, as it does in any app on a Mac.
    window.update(|app, _| app.art.set_color([0, 0, 255, 255], false));
    drag(&mut window, [0, 0], [0, 0]);
    type_key(&mut window, Key::Command('w'));
    type_key(&mut window, Key::Enter);
    assert!(window.state.closing.is_none() && window.state.sprite().is_none());
    press(&mut window, "resources/hero.png");
    assert_eq!(color_at(&window, [0, 0]), [0, 0, 255, 255]);
}

#[test]
fn what_is_not_saved_is_there_again_the_next_time() {
    let game = Game::new("aside");
    let mut first = sprite(&game);
    first.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut first, [0, 0], [0, 0]);
    first.update(|app, _| app.close());
    drop(first);

    let mut window = sprite(&game);
    assert_eq!((color_at(&window, [0, 0]), window.state.is_changed()), (BLACK, true));
    assert!(window.find("bar").is_some());
    press(&mut window, "Discard Changes");
    assert_eq!(color_at(&window, [0, 0]), [255, 0, 0, 255]);
    assert!(!window.state.is_changed() && window.find("bar").is_none());
    let kept = fs::read_dir(game.0.join(".settings/unsaved")).unwrap().count();
    assert_eq!(kept, 0);
}

#[test]
fn a_change_from_elsewhere_is_shown_and_nothing_is_lost() {
    let game = Game::new("elsewhere");
    let mut window = sprite(&game);
    let green = [0, 200, 0, 255];
    let paint = |color: [u8; 4], count: usize| {
        let pixels = color.repeat(count);
        let picture = png::encode_rgba8(2, count as u32 / 2, &pixels).unwrap();
        fs::write(game.0.join("resources/hero.png"), picture).unwrap();
    };
    paint(green, 6);
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert_eq!(color_at(&window, [1, 2]), green);

    window.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut window, [0, 0], [0, 0]);
    paint([1, 2, 3, 255], 8);
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert_eq!(color_at(&window, [0, 0]), BLACK, "it is still here");
    press(&mut window, "Reload from Disk");
    assert_eq!(color_at(&window, [0, 3]), [1, 2, 3, 255]);

    drag(&mut window, [0, 0], [0, 0]);
    fs::remove_file(game.0.join("resources/hero.png")).unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    assert!(window.find("bar").is_some());
    press(&mut window, "Save");
    assert!(game.0.join("resources/hero.png").exists());
}

#[test]
fn the_menus_of_a_sprite_close_once_something_is_chosen() {
    let game = Game::new("sprite-menus");
    let mut window = sprite(&game);
    let all = [
        ("palette-menu-button", "menuitem", "Endesga 32"),
        ("ink", "menuitemradio", "Replace"),
        ("blend", "menuitemradio", "Multiply"),
    ];
    for (button, role, choice) in all {
        press(&mut window, button);
        assert!(window.state.art.popup.is_some(), "{button}");
        let [x, y, w, h] = window.find_by_role(role, choice).unwrap().rect;
        window.pointer_down(x + w / 2.0, y + h / 2.0);
        window.pointer_up(x + w / 2.0, y + h / 2.0);
        settle(&mut window);
        assert!(window.state.art.popup.is_none(), "{button} is still open");
    }
    assert_eq!(window.state.art.tools.ink.title(), "Replace");
    assert_eq!(window.state.sprite().unwrap().sprite().palette.len(), 32);
}

#[test]
fn a_sprite_is_made_and_animated() {
    let game = Game::new("new-sprite");
    fs::write(game.0.join("resources/hero.sprite"), "").unwrap();
    let mut window = sprite(&game);
    window.update(|app, tx| Command::NewSprite.run(app, tx));
    settle(&mut window);
    for letter in ["h", "e", "r", "o"] {
        type_key(&mut window, Key::Text(letter.to_owned()));
    }
    assert!(window.state.no_game.is_some(), "there is a hero already");
    type_key(&mut window, Key::Text("2".to_owned()));
    press(&mut window, "16 × 16");
    press(&mut window, "Create");
    assert_eq!(opened(&window), "resources/hero2.sprite");
    assert!(!game.0.join("resources/hero2.png").exists(), "it is one file");

    // Two more frames, and an animation of the last two.
    drag(&mut window, [2, 2], [5, 2]);
    press(&mut window, "new-frame");
    press(&mut window, "new-frame");
    let (x, y) = window.find("cel 0 1").unwrap();
    let (to, _) = window.find("cel 0 2").unwrap();
    window.pointer_down(x, y);
    window.pointer_move(to, y);
    window.pointer_up(to, y);
    settle(&mut window);
    assert_eq!(window.state.sprite().unwrap().document.frames(), 1..3);
    type_key(&mut window, Key::Function(2));
    press(&mut window, "animation-name");
    for letter in ["r", "u", "n"] {
        type_key(&mut window, Key::Text(letter.to_owned()));
    }
    press(&mut window, "ping-pong");
    type_key(&mut window, Key::Command('s'));
    let it = &on_disk(&game, "resources/hero2.sprite").sprite;
    let animation = &it.animations[0];
    assert!(animation.name.ends_with("run"), "{}", animation.name);
    assert_eq!((animation.from, animation.to, it.frames.len()), (1, 2, 3));

    // Playing goes through them, and stops where it began.
    let is_playing = |window: &Runtime<App>| window.state.sprite().unwrap().play.is_some();
    press(&mut window, "play-frames");
    assert!(is_playing(&window));
    press(&mut window, "play-frames");
    assert!(!is_playing(&window));
}

#[test]
fn the_keys_take_tools_and_do_things() {
    let game = Game::new("sprite-keys");
    let mut window = sprite(&game);
    let tool = |window: &Runtime<App>| window.state.art.tools.tool;
    for (key, is) in
        [("e", Tool::Eraser), ("m", Tool::Select), ("g", Tool::Fill), ("b", Tool::Pencil)]
    {
        type_key(&mut window, Key::Text(key.to_owned()));
        assert_eq!(tool(&window), is);
    }
    type_key(&mut window, Key::Command('a'));
    let document =
        |window: &Runtime<App>| window.state.sprite().unwrap().document.chosen().is_some();
    assert!(document(&window));
    type_key(&mut window, Key::Escape);
    assert!(!document(&window));
    type_key(&mut window, Key::Text("]".to_owned()));
    assert_eq!(window.state.art.tools.brush.size, 2);
    // The timeline can be hidden, and a number typed into a field takes no tool.
    assert!(window.find("timeline").is_some());
    let key = KeyEvent {
        key: Key::Command('j'),
        mods: Mods { cmd: true, shift: true, ..Mods::default() },
    };
    window.key(key);
    settle(&mut window);
    assert!(window.find("timeline").is_none());
    press(&mut window, "size");
    type_key(&mut window, Key::Text("5".to_owned()));
    type_key(&mut window, Key::Enter);
    assert_eq!((window.state.art.tools.brush.size, tool(&window)), (5, Tool::Pencil));
}

/// Everything that can be done is done, and none of it fails or leaves anything broken.
#[test]
fn a_part_of_a_sprite_gets_a_name() {
    let game = Game::new("slices");
    let mut window = sprite(&game);
    window.update(|app, _| app.art.take(Tool::Slice));
    window.update(|app, _| {
        app.change_sprite(|editor, _| editor.document.edit("Size", |it| it.scale(16, 16)));
    });
    settle(&mut window);
    drag(&mut window, [1, 1], [2, 3]);
    press(&mut window, "slice-name 0");
    letters(&mut window, "hand");
    type_key(&mut window, Key::Enter);
    type_key(&mut window, Key::Command('s'));
    let file = on_disk(&game, "resources/hero.sprite").sprite;
    let it = file.slice("hand").unwrap();
    assert_eq!((it.area.x, it.area.y, it.area.w, it.area.h), (1, 1, 2, 3));
    // The key that deletes takes the slice, and not what is drawn.
    type_key(&mut window, Key::Delete);
    let is = window.state.sprite().unwrap().sprite();
    assert!(is.slices.is_empty());
    assert_eq!(is.flatten(0, is.area()), file.flatten(0, file.area()));
}

#[test]
fn text_is_typed_on_a_sprite() {
    let game = Game::new("lettering");
    let mut window = sprite(&game);
    window.update(|app, _| {
        app.change_sprite(|editor, art| {
            editor.document.edit("Clear", |it| {
                it.scale(48, 24);
                it.take(0, 0);
            });
            art.set_color([200, 10, 10, 255], false);
            art.take(Tool::Text);
        });
    });
    settle(&mut window);
    let red = |window: &Runtime<App>| {
        let sprite = window.state.sprite().unwrap().sprite();
        let image = sprite.flatten(0, sprite.area());
        let bounds = image.bounds();
        let is_red =
            image.area().pixels().all(|at| [[0; 4], [200, 10, 10, 255]].contains(&image.get(at)));
        assert!(is_red);
        (bounds.x, bounds.w)
    };
    let (x, y) = pixel(&window, [4, 2]);
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    settle(&mut window);
    letters(&mut window, "Hi");
    let first = red(&window);
    assert!(first.0 >= 4 && first.1 > 2, "{first:?}");
    // A click somewhere else takes it there.
    let (x, y) = pixel(&window, [14, 2]);
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    settle(&mut window);
    assert_eq!(red(&window), (first.0 + 10, first.1));
    type_key(&mut window, Key::Enter);
    assert_eq!(red(&window), (first.0 + 10, first.1));
    let document = &window.state.sprite().unwrap().document;
    assert!(document.is_lifted() && window.state.art.asking.is_none());
    type_key(&mut window, Key::Command('z'));
    let sprite = window.state.sprite().unwrap().sprite();
    assert!(sprite.flatten(0, sprite.area()).is_clear());
}

#[test]
fn a_reference_image_is_moved_and_never_in_the_picture() {
    let game = Game::new("reference");
    let mut window = sprite(&game);
    let was = window.state.sprite().unwrap().sprite().sheet();
    let photo = Image::from_fn(40, 20, |_| [9, 200, 9, 255]);
    fs::write(game.0.join("photo.png"), png(&photo).unwrap()).unwrap();
    window.update(|app, _| app.take_reference(&game.0.join("photo.png")));
    settle(&mut window);
    let area = |window: &Runtime<App>| {
        window.state.sprite().unwrap().sprite().reference.as_ref().unwrap().area()
    };
    let before = area(&window);
    drag(&mut window, [1, 1], [3, 2]);
    assert_eq!(area(&window), before.moved([2, 1]));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(area(&window), before);
    press(&mut window, "asking-done");
    type_key(&mut window, Key::Command('s'));
    let file = on_disk(&game, "resources/hero.sprite").sprite;
    assert_eq!((file.sheet(), file.reference.unwrap().area()), (was, before));
}

#[test]
fn everything_in_the_list_can_be_done_to_a_sprite() {
    for act in crate::act::ALL.iter().map(|it| it.0) {
        if matches!(act, Act::ExportGif | Act::ExportSheet | Act::Reference) {
            continue;
        }
        let mut app = App::new(Settings::default(), None);
        app.sample();
        let mut window = Runtime::new(app, view::window, (1200.0, 760.0), Env::new(true, 1.0));
        window.frame(1.0 / 60.0);
        window.update(|app, tx| {
            app.change_sprite(|editor, _| {
                editor.document.edit("Frame", |sprite| sprite.add_frame(0, Begin::Link));
                editor.document.go_to_frame(1);
                editor.document.choose_all();
            });
            act.run(app, tx);
        });
        window.frame(1.0 / 60.0);
        window.update(|app, _| {
            assert_eq!(app.art.note, None, "{act:?}");
            app.change_sprite(crate::act::answer);
            app.change_sprite(|editor, _| {
                while editor.document.can_undo().is_some() {
                    editor.document.undo();
                }
            });
            let was = &crate::art::sample().sprite;
            let is = app.sprite().unwrap().sprite();
            assert_eq!(is.flatten(0, is.area()), was.flatten(0, was.area()), "{act:?}");
        });
        window.frame(1.0 / 60.0);
    }
}

#[test]
fn a_long_animation_is_only_made_where_it_is_seen() {
    let game = Game::new("long-animation");
    let mut window = sprite(&game);
    window.update(|app, _| {
        app.change_sprite(|editor, _| {
            editor.document.edit("Frames", |sprite| {
                (0..199).for_each(|at| sprite.add_frame(at, Begin::Copy));
            });
            editor.document.go_to_frame(0);
        });
    });
    settle(&mut window);
    assert!(window.find("cel 0 1").is_some() && window.find("cel 0 199").is_none());
    // Going there brings it into sight, and what was there is gone.
    window.update(|app, tx| Act::ToEnd.run(app, tx));
    settle(&mut window);
    assert!(window.find("cel 0 199").is_some() && window.find("cel 0 1").is_none());
    press(&mut window, "cel 0 198");
    let editor = window.state.sprite().unwrap();
    assert_eq!(editor.document.frame(), 198);
}

/// A window with an animation of 60 frames, and what `⌃G` does there, which is Ctrl and G elsewhere.
fn long_animation(game: &Game) -> Runtime<App> {
    let mut window = sprite(game);
    window.update(|app, _| {
        app.change_sprite(|editor, _| {
            editor.document.edit("Frames", |sprite| {
                (0..59).for_each(|at| sprite.add_frame(at, Begin::Copy));
            });
            editor.document.go_to_frame(4);
        });
    });
    settle(&mut window);
    window
}

fn ask_for_frame(window: &mut Runtime<App>) {
    let is_mac = cfg!(target_os = "macos");
    let key = if is_mac { Key::Text("g".to_owned()) } else { Key::Command('g') };
    window.key(KeyEvent { key, mods: Mods { ctrl: true, cmd: !is_mac, ..Mods::default() } });
    settle(window);
}

/// The number of the frame that is seen, and whether the field for another is open.
fn frame(window: &Runtime<App>) -> (usize, bool) {
    let frame = window.state.sprite().unwrap().document.frame() + 1;
    (frame, window.find("to-frame").is_some())
}

#[test]
fn a_frame_is_gone_to_by_its_number() {
    let game = Game::new("to-frame");
    let mut window = long_animation(&game);
    let steps = window.state.sprite().unwrap().document.can_undo().map(str::to_owned);
    assert!(window.find("frame 36").is_none(), "it is too far away to be seen");
    ask_for_frame(&mut window);
    assert_eq!(frame(&window), (5, true));
    // The number that is there is selected, so what is typed takes its place.
    letters(&mut window, "37");
    assert_eq!(frame(&window), (37, true));
    // It is in sight, and so are some of those after it.
    let [left, _, wide, _] = rect(&window, "timeline-scroll");
    for at in ["frame 36", "frame 39"] {
        let (x, _) = window.find(at).unwrap();
        assert!(left < x && x < left + wide, "{at} is at {x}");
    }
    type_key(&mut window, Key::Enter);
    assert_eq!(frame(&window), (37, false));
    // The canvas has the keys again, and nothing was changed that could be undone.
    type_key(&mut window, Key::Text(".".to_owned()));
    assert_eq!(frame(&window), (38, false));
    assert_eq!(window.state.sprite().unwrap().document.can_undo().map(str::to_owned), steps);
    assert_eq!(window.state.art.tools.tool, Tool::Pencil, "G alone takes another tool");
}

#[test]
fn a_number_that_no_frame_has_goes_to_the_nearest() {
    let game = Game::new("no-frame");
    let mut window = long_animation(&game);
    for (typed, is) in [("999", 60), ("0", 1), ("x", 1)] {
        ask_for_frame(&mut window);
        letters(&mut window, typed);
        type_key(&mut window, Key::Enter);
        assert_eq!(frame(&window), (is, false), "{typed}");
    }
}

#[test]
fn the_field_for_a_frame_is_left() {
    let game = Game::new("left-frame");
    let mut window = long_animation(&game);
    // Escape goes back to where it began, also if it was asked for twice.
    ask_for_frame(&mut window);
    letters(&mut window, "20");
    ask_for_frame(&mut window);
    letters(&mut window, "30");
    type_key(&mut window, Key::Escape);
    assert_eq!(frame(&window), (5, false));
    // A press on the canvas takes it, and so does going to another control.
    ask_for_frame(&mut window);
    letters(&mut window, "41");
    press(&mut window, "stage");
    assert_eq!(frame(&window), (41, false));
    ask_for_frame(&mut window);
    letters(&mut window, "42");
    type_key(&mut window, Key::Tab);
    assert_eq!(frame(&window), (42, false));
    // What plays stops, or it would go on from there.
    window.update(|app, tx| Act::Play.run(app, tx));
    ask_for_frame(&mut window);
    assert!(window.state.sprite().unwrap().play.is_none());
    // It is about the file that is seen, so it closes with another one.
    window.update(|app, _| app.open_and_keep("main.gs"));
    settle(&mut window);
    window.update(|app, _| app.go_to_tab("resources/hero.png"));
    settle(&mut window);
    assert_eq!(frame(&window), (42, false));
}

#[test]
fn what_was_picked_elsewhere_is_not_after_going_to_a_frame() {
    let game = Game::new("picked-frame");
    let mut window = long_animation(&game);
    let picks = |window: &mut Runtime<App>| {
        window.update(|app, _| {
            app.change_sprite(|editor, _| {
                let layers = vec![editor.sprite().layers[0].id];
                editor.document.pick(Some(Picked { layers, from: 1, to: 4 }));
            });
        });
        ask_for_frame(window);
        letters(window, "50");
    };
    let frames = |window: &Runtime<App>| window.state.sprite().unwrap().document.frames();
    picks(&mut window);
    type_key(&mut window, Key::Escape);
    assert_eq!(frames(&window), 1..5);
    picks(&mut window);
    type_key(&mut window, Key::Enter);
    assert_eq!(frames(&window), 49..50);
}

#[test]
fn only_what_has_frames_can_go_to_one() {
    let game = Game::new("one-frame");
    let mut window = sprite(&game);
    assert!(!Act::ToFrame.can(&window.state));
    let keys = if cfg!(target_os = "macos") { "⌃G" } else { "Ctrl G" };
    assert_eq!(Act::ToFrame.keys().as_deref(), Some(keys));
    ask_for_frame(&mut window);
    assert_eq!(frame(&window), (1, false));
    // Without room for the timeline it can be used just as well.
    let mut window = long_animation(&game);
    window.update(|app, tx| Act::Timeline.run(app, tx));
    settle(&mut window);
    ask_for_frame(&mut window);
    letters(&mut window, "12");
    type_key(&mut window, Key::Enter);
    assert_eq!(frame(&window), (12, false));
}

#[test]
fn the_first_sprite_goes_into_the_folder_for_pictures() {
    let game = Game::new("first-sprite");
    fs::remove_dir_all(game.0.join("resources")).unwrap();
    assert_eq!(window(Some(&game)).state.sprites_folder(), "");
    fs::create_dir(game.0.join("resources")).unwrap();
    assert_eq!(window(Some(&game)).state.sprites_folder(), "resources");
}

#[test]
fn what_is_new_goes_where_the_pictures_are_and_not_deeper() {
    let game = Game::new("deeper");
    let picture = fs::read(game.0.join("resources/hero.png")).unwrap();
    fs::create_dir(game.0.join("resources/blue")).unwrap();
    fs::write(game.0.join("resources/blue/tank.png"), picture).unwrap();
    let mut window = window(Some(&game));
    assert_eq!(window.state.songs_folder(false), "resources");
    // One that is open says where the next one goes, but not where sounds do.
    window.update(|app, _| app.open_and_keep("resources/blue/tank.png"));
    let app = &window.state;
    assert_eq!([app.sprites_folder(), app.songs_folder(false)], ["resources/blue", "resources"]);
}

/// The window that builds a game, for one with this Lumen. It isn't made of a real one.
#[cfg(target_os = "linux")]
fn build_window(game: &Game) -> (Runtime<App>, PathBuf) {
    let builds = game.0.with_extension("builds");
    _ = fs::remove_dir_all(&builds);
    fs::create_dir_all(&builds).unwrap();
    let lumen = builds.join("lumen");
    fs::write(&lumen, b"\x7fELF and more of it").unwrap();
    let settings =
        Settings { lumen: Some(lumen), builds_folder: Some(builds.clone()), ..Settings::default() };
    let mut app = App::new(settings, None);
    app.open_project(&game.0);
    app.offer_builds();
    let mut window = Runtime::new(app, view::build_window, (480.0, 460.0), Env::new(true, 1.0));
    window.poll = Some(|app, _, tx| app.watch_build(tx));
    settle(&mut window);
    (window, builds)
}

#[cfg(target_os = "linux")]
fn is_built(app: &App) -> bool {
    app.building.as_ref().is_some_and(|it| it.run.is_none())
}

#[cfg(target_os = "linux")]
#[test]
fn a_game_is_built_as_what_was_chosen() {
    use crate::building::Made;
    use lumen::archive;

    let game = Game::new("build");
    let (mut window, builds) = build_window(&game);
    // In its own folder it would be a part of the game.
    window.update(|app, _| {
        app.settings.builds_folder = Some(app.project.as_ref().unwrap().folder.join("made"))
    });
    settle(&mut window);
    assert!(window.state.why_no_build().unwrap().contains("outside"));
    press(&mut window, "Build");
    assert!(is_built(&window.state));
    window.update(|app, _| app.settings.builds_folder = Some(builds.clone()));
    settle(&mut window);
    // This system is chosen at first, and a Mac makes the ones for Macs.
    press(&mut window, "macOS");
    press(&mut window, "Package");
    press(&mut window, "Build");
    wait_until(&mut window, "the build ends", is_built);
    let name = game.0.file_name().unwrap().to_str().unwrap();
    let made = [".x86_64", ".lumen"].map(|it| builds.join(format!("{name}{it}")));
    assert!(made.iter().all(|it| archive::is_game(it)));
    let building = window.state.building.as_ref().unwrap();
    assert_eq!(building.last.unwrap().0, 2);
    let size = fs::metadata(&made[1]).unwrap().len();
    assert_eq!(building.offers[3].made, Made::Is { file: made[1].clone(), size });
    assert!(window.find("reveal Package").is_some() && window.find("reveal macOS").is_none());
    assert_eq!(window.state.settings.builds.as_deref(), Some("linux package"));

    // What isn't a build is never written over, and doesn't keep the others from being made.
    fs::write(&made[0], "a diary").unwrap();
    fs::remove_file(&made[1]).unwrap();
    press(&mut window, "Build");
    wait_until(&mut window, "the build ends", is_built);
    let building = window.state.building.as_ref().unwrap();
    let Made::Failed(why) = &building.offers[2].made else { panic!("it was built") };
    assert!(why.ends_with("already exists, and isn't a built game"), "{why}");
    assert_eq!(fs::read(&made[0]).unwrap(), b"a diary");
    assert!(archive::is_game(&made[1]));
    assert_eq!(building.last.unwrap().0, 1);
    fs::remove_dir_all(builds).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn a_build_is_stopped_and_goes_on_without_its_window() {
    let game = Game::new("build-stopped");
    let (mut window, builds) = build_window(&game);
    let before = fs::read_dir(&builds).unwrap().count();
    // The thread says how far it is before it asks whether to go on, and is held there until it was
    // told to stop. It would be done with such a small game now and then.
    let gate = Arc::new(Mutex::new(()));
    let closed = gate.lock().unwrap();
    let waits = Arc::clone(&gate);
    window.update(|app, _| {
        app.set_up(Arc::new(move || drop(waits.lock())));
        app.build_game();
        app.stop_build();
        // Closing the window forgets nothing that still runs.
        app.end_build();
        assert!(app.building.is_some());
    });
    drop(closed);
    wait_until(&mut window, "the build stops", is_built);
    let building = window.state.building.as_ref().unwrap();
    assert!(building.last.is_none() && building.problem.is_none());
    assert_eq!(fs::read_dir(&builds).unwrap().count(), before);
    // Another game has builds of its own.
    let other = Game::new("build-other");
    window.update(|app, tx| {
        app.open_window(Beside::Build, tx);
        app.open_project(&other.0);
    });
    settle(&mut window);
    let name = other.0.file_name().unwrap().to_str().unwrap();
    assert_eq!(window.state.building.as_ref().unwrap().name, name);
    window.update(|app, _| app.end_build());
    assert!(window.state.building.is_none());
    fs::remove_dir_all(builds).unwrap();
}

#[test]
fn a_package_is_opened_as_a_game() {
    let game = Game::new("package");
    let folder = game.0.with_extension("games");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("Moss")).unwrap();
    // On a Mac the folder for what is temporary is reached through a link.
    let folder = folder.canonicalize().unwrap();
    let file = folder.join("Moss.lumen");
    lumen::archive::package(&game.0, &file).unwrap();
    let settings = Settings { games_folder: Some(folder.clone()), ..Settings::default() };
    let mut window = window_with(settings, None, None);
    let dropped = [file];
    window.update(move |app, tx| app.open_dropped(&dropped, tx));
    settle(&mut window);
    // There is another with that name.
    assert_eq!(window.state.typed.text, "Moss 2");
    press(&mut window, "Open");
    assert!(window.state.over.is_none());
    let project = window.state.project.as_ref().unwrap();
    assert_eq!(project.folder, folder.join("Moss 2"));
    assert!(project.folder.join("resources/hero.png").is_file());

    // Something else says why, and stays where it is.
    let other = folder.join("other.lumen");
    fs::write(&other, "not a game").unwrap();
    window.update(move |app, tx| app.open_package(&other, tx));
    settle(&mut window);
    press(&mut window, "Open");
    assert_eq!(window.state.no_game.as_deref(), Some("it is damaged, or not a game"));
    assert!(!folder.join("other").exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_settings_are_a_window_that_remembers_its_page() {
    let game = Game::new("settings-window");
    let folder = game.0.join("kept");
    let file = folder.join("settings");
    let mut window = window_with(Settings::default(), Some(file.clone()), Some(&game));
    window.update(|app, tx| app.manage_models(tx));
    settle(&mut window);
    assert!(window.state.windows.has_settings && window.state.over.is_none());
    assert!(window.find("settings-header").is_some());
    // The size of the interface has its say there too.
    let wide = window.state.settings_width.get();
    window.update(|app, _| app.settings.interface_size = Some(125));
    settle(&mut window);
    assert!((window.state.settings_width.get() - wide / 1.25).abs() < 0.5);
    press(&mut window, &Page::Games.key());
    window.update(|app, _| app.has_closed(Some(Beside::Settings)));
    settle(&mut window);
    assert!(window.find("toolbar").is_some());
    let kept = Settings::read(&file);
    assert_eq!(kept.page.as_deref(), Some("Games"));
    assert_eq!(App::new(kept, None).page, Page::Games);
}

#[test]
fn the_system_knows_what_the_window_shows() {
    let game = Game::new("known");
    let mut window = window(Some(&game));
    let known = |window: &Runtime<App>| window.state.windows.known.clone();
    let name = window.state.project.as_ref().unwrap().name.clone();
    let app = if cfg!(target_os = "macos") { "" } else { " — Lumen Studio" };
    assert_eq!(known(&window).title, format!("main.gs — {name}{app}"));
    assert_eq!(known(&window).file, Some(game.0.join("main.gs")));
    assert!(!known(&window).is_changed);
    window.update(|app, _| app.text_mut().unwrap().edit.insert("x"));
    settle(&mut window);
    assert!(known(&window).is_changed);
    // A page of the app is no file.
    window.update(|app, tx| Command::Docs.run(app, tx));
    settle(&mut window);
    assert_eq!(known(&window).file, None);
    // Where it is stays for the next time, but not how a full one is.
    let place = |maximized| WindowPlacement {
        position: (40, 60),
        content_size: (900, 700),
        scale: 2.0,
        maximized,
        ..WindowPlacement::default()
    };
    window.update(move |app, _| app.has_moved(None, place(false)));
    window.update(move |app, _| {
        app.has_moved(None, WindowPlacement { content_size: (3000, 2000), ..place(true) });
    });
    let last = last_place(&window.state.settings).unwrap();
    assert_eq!((last.content_size, last.maximized), ((900, 700), true));
}

#[test]
fn the_menu_of_a_layer_leaves_the_timeline_as_it_is() {
    let game = Game::new("layer-menu");
    let mut window = sprite(&game);
    // More of them than there is room for.
    for _ in 0..12 {
        window.update(|app, tx| Act::NewLayer.run(app, tx));
    }
    settle(&mut window);
    let key = |window: &Runtime<App>, at: usize| {
        crate::act::layer_field(window.state.sprite().unwrap().sprite().layers[at].id)
    };
    let row = key(&window, 5);
    window.update({
        let row = row.clone();
        move |_, tx| tx.scroll_into_view(row)
    });
    settle(&mut window);
    let (x, y) = window.find(&row).unwrap();
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(&mut window);
    assert_eq!(window.find(&row), Some((x, y)), "the rows stay where they are");
    choose(&mut window, "Rename Layer");
    window.update(|app, _| app.art.words = rune::TextEdit::new("shine"));
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.sprite().unwrap().sprite().layers[5].name, "shine");
    assert_eq!(window.find(&row), Some((x, y)));
}
