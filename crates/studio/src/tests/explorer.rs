//! What is done to files in the list of them, the new tab, and the menus.

use std::collections::HashSet;

use rune::{MenuItem, TextEdit};

use studio_core::Changed;
use studio_core::code::LineAct;

use super::*;
use crate::explorer::{FileAct, Naming, Spot};
use crate::menus::{self, Line};
use crate::new_tab;
use crate::text_act::TextAct;

fn read(game: &Game, path: &str) -> String {
    fs::read_to_string(game.0.join(path)).unwrap_or_else(|_| format!("there is no {path}"))
}

fn words(window: &mut Runtime<App>, words: &str) {
    type_key(window, Key::Text(words.to_owned()));
    settle(window);
}

/// Presses a row with the other button, and chooses from the menu.
fn ask(window: &mut Runtime<App>, row: &str, name: &str) {
    let (x, y) = window.find(row).unwrap_or_else(|| panic!("there is no `{row}`"));
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(window);
    choose(window, name);
}

#[test]
fn a_file_is_made_where_its_name_is_typed() {
    let game = Game::new("made");
    let mut window = window(Some(&game));
    type_key(&mut window, Key::Command('n'));
    assert!(window.find("naming").is_some());
    words(&mut window, "player");
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), "player.gs");
    assert_eq!(read(&game, "player.gs"), "");
    assert!(window.find("naming").is_none());

    // Folders in the name are made, and are open then.
    type_key(&mut window, Key::Command('n'));
    words(&mut window, "enemies/slime.json");
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), "enemies/slime.json");
    assert_eq!(read(&game, "enemies/slime.json"), "{}\n");

    // The next goes beside it. What is there already can't be made again, and it is said why.
    type_key(&mut window, Key::Command('n'));
    words(&mut window, "slime.json");
    assert!(window.find("why not").is_some());
    type_key(&mut window, Key::Enter);
    assert!(window.find("naming").is_some());
    type_key(&mut window, Key::Escape);
    assert!(window.find("naming").is_none());
    assert!(window.find("why not").is_none());

    // What can't begin empty has questions of its own.
    window.update(|app, tx| app.begin_new(Some("resources".to_owned()), false, tx));
    settle(&mut window);
    words(&mut window, "coin.sprite");
    type_key(&mut window, Key::Enter);
    assert!(window.state.over == Some(Over::NewSprite));
    assert_eq!(window.state.typed.text, "coin");
    assert_eq!(window.state.sprites_folder(), "resources");
}

#[test]
fn the_menu_of_a_folder_makes_things_in_it() {
    let game = Game::new("inside");
    let mut window = window(Some(&game));
    let (x, y) = window.find("resources/").unwrap();
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(&mut window);
    assert!(window.find_by_role("menuitem", FileAct::Trash.title()).is_ok());
    choose(&mut window, "New Folder");
    words(&mut window, "tiles");
    type_key(&mut window, Key::Enter);
    assert!(game.0.join("resources/tiles").is_dir());
    assert!(window.find("resources/tiles/").is_some());
}

#[test]
fn a_file_gets_another_name_and_what_names_it_follows() {
    let game = Game::new("renamed");
    let program = "import { Hero } from \"hero\";\nlet it = \"resources/hero.png\";\n";
    fs::write(game.0.join("main.gs"), program).unwrap();
    fs::write(game.0.join("hero.gs"), "class Hero {}\n").unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "main.gs");
    press_twice(&mut window, "hero.gs");
    ask(&mut window, "hero.gs", "Rename");
    // The ending stays unless it is typed over.
    let typed = &window.state.explorer.typed;
    assert_eq!(&typed.text[typed.range().0..typed.range().1], "hero");
    words(&mut window, "knight");
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.problem, None);
    assert_eq!(tabs(&window), "main.gs [knight.gs]");
    assert!(read(&game, "main.gs").contains("from \"knight\""));
    assert!(!game.0.join("hero.gs").exists());

    // What is typed and not saved is changed as well, and still isn't saved.
    press(&mut window, "tab main.gs");
    window.update(|app, _| {
        let editor = app.text_mut().unwrap();
        editor.edit.set_selection(0, 0);
        editor.edit.insert("// mine\n");
    });
    window.update(|app, _| {
        app.put_all_into(&[Spot::file("knight.gs")], "resources");
        assert_eq!(app.problem, None);
    });
    settle(&mut window);
    assert_eq!(tabs(&window), "[main.gs] knight.gs");
    let typed = window.state.text().unwrap().whole();
    assert!(typed.starts_with("// mine\n"), "{typed}");
    assert!(typed.contains("from \"resources/knight\""), "{typed}");
    assert!(window.state.tabs.all()[0].is_changed());

    // A folder takes everything in it along.
    window.update(|app, _| {
        app.save("main.gs");
        let to = studio_core::Move { from: "resources".into(), to: "art".into() };
        assert_eq!(app.put_elsewhere(to), Ok(()));
    });
    settle(&mut window);
    assert!(read(&game, "main.gs").contains("\"art/hero.png\""));
    assert_eq!(window.state.tabs.all()[1].path(), "art/knight.gs");
}

#[test]
fn a_file_is_copied_and_the_copy_is_named() {
    let game = Game::new("copied");
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    ask(&mut window, "resources/hero.png", "Duplicate");
    let copy = Spot::file("resources/hero-2.png");
    assert_eq!(window.state.explorer.naming, Some(Naming::Of(copy)));
    words(&mut window, "villain");
    type_key(&mut window, Key::Enter);
    let same = |path: &str| fs::read(game.0.join(path)).unwrap();
    assert_eq!(same("resources/hero.png"), same("resources/villain.png"));
    assert!(!game.0.join("resources/hero-2.png").exists());
}

#[test]
fn a_file_is_let_go_over_a_folder() {
    let game = Game::new("dropped");
    fs::write(game.0.join("hero.gs"), "class Hero {}\n").unwrap();
    let mut window = window(Some(&game));
    let ((x, y), (to_x, to_y)) =
        (window.find("hero.gs").unwrap(), window.find("resources/").unwrap());
    window.pointer_down(x, y);
    for part in 1..=10 {
        let part = part as f32 / 10.0;
        window.pointer_move(x + (to_x - x) * part, y + (to_y - y) * part);
        window.frame(1.0 / 60.0);
    }
    assert_eq!(window.state.explorer.over.as_deref(), Some("resources"));
    window.pointer_up(to_x, to_y);
    settle(&mut window);
    assert!(game.0.join("resources/hero.gs").is_file());
    assert_eq!(window.state.explorer.over, None);
    // The game starts with that one, wherever anybody puts it.
    assert!(!FileAct::Rename.can(&[Spot::file("main.gs")]));
    assert!(!window.state.can_go_into(&Spot::file("main.gs"), "resources"));
    assert!(!window.state.can_go_into(&Spot::folder("resources"), "resources"));
}

/// The names of what is chosen in the list, in its order.
fn chosen(window: &Runtime<App>) -> String {
    let all = window.state.all_chosen();
    all.iter().map(|it| it.path.clone()).collect::<Vec<_>>().join(" ")
}

fn press_with(window: &mut Runtime<App>, row: &str, mods: Mods) {
    let (x, y) = window.find(row).unwrap_or_else(|| panic!("there is no `{row}`"));
    window.physical_input(rune::PhysicalInput::Modifiers(mods));
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    window.physical_input(rune::PhysicalInput::Modifiers(Mods::default()));
    settle(window);
}

pub(super) fn type_with(window: &mut Runtime<App>, key: Key, mods: Mods) {
    window.key(KeyEvent { key, mods });
    settle(window);
}

const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
pub(super) const CMD: Mods = Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), ..Mods::NONE };

/// A game with `resources/`, `a.gs`, `b.gs`, `c.gs` and `main.gs`.
fn several(name: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    for name in ["a.gs", "b.gs", "c.gs"] {
        fs::write(game.0.join(name), format!("let {} = 1;\n", &name[..1])).unwrap();
    }
    let window = window(Some(&game));
    (game, window)
}

#[test]
fn the_arrows_go_through_the_list_of_files() {
    let (_game, mut window) = several("arrows");
    press(&mut window, "a.gs");
    assert_eq!((opened(&window), &*chosen(&window)), ("a.gs", "a.gs"));
    // Each is seen in the tab that makes way for the next one, and the list keeps the keys.
    let tabs = window.state.tabs.all().len();
    for (key, path) in [(Key::Down, "b.gs"), (Key::Down, "c.gs"), (Key::Up, "b.gs")] {
        type_key(&mut window, key);
        assert_eq!((opened(&window), &*chosen(&window)), (path, path));
        assert!(!window.state.tabs.shown().unwrap().is_kept);
        assert_eq!(window.state.tabs.all().len(), tabs);
    }
    // Several that are chosen are not opened.
    type_with(&mut window, Key::Down, SHIFT);
    assert_eq!((opened(&window), &*chosen(&window)), ("b.gs", "b.gs c.gs"));

    // Folders open and close, and are gone out of.
    type_key(&mut window, Key::Home);
    assert_eq!((opened(&window), &*chosen(&window)), ("b.gs", "resources"));
    type_key(&mut window, Key::Right);
    assert!(window.state.folders.contains("resources"));
    type_key(&mut window, Key::Right);
    assert_eq!(chosen(&window), "resources/hero.png");
    type_key(&mut window, Key::Left);
    assert_eq!(chosen(&window), "resources");
    type_key(&mut window, Key::Left);
    assert!(!window.state.folders.contains("resources"));

    // The start of a name goes to it.
    type_key(&mut window, Key::Text("m".to_owned()));
    assert_eq!(chosen(&window), "main.gs");

    // One that is opened to be worked on has the keys, and the list doesn't.
    let (key, mods) =
        if cfg!(target_os = "macos") { (Key::Down, CMD) } else { (Key::Enter, Mods::NONE) };
    type_with(&mut window, key, mods);
    assert_eq!(opened(&window), "main.gs");
    letters(&mut window, "// hi");
    assert!(window.state.text().unwrap().text().starts_with("// hi"));
    assert!(!window.state.explorer.choice.has_keys);
}

#[test]
fn the_arrows_pass_a_sound_and_a_new_tab() {
    let (game, mut window) = several("arrows-pass");
    fs::create_dir(game.0.join("audio")).unwrap();
    fs::write(game.0.join("audio/hit.wav"), "no sound").unwrap();
    window.update(|app, _| app.catch_up());
    press(&mut window, "a.gs");
    let tabs = window.state.tabs.all().len();
    // What they open in a new tab makes way as well, and is the only one that does.
    window.update(|app, tx| Command::NewTab.run(app, tx));
    window.update(|app, tx| app.go_to_files(tx));
    settle(&mut window);
    for path in ["b.gs", "c.gs"] {
        type_key(&mut window, Key::Down);
        assert_eq!(opened(&window), path);
        assert_eq!(window.state.tabs.all().len(), tabs);
    }
    // They go out of a folder also from a sound, which would hear them if it had been pressed.
    type_key(&mut window, Key::Home);
    type_key(&mut window, Key::Right);
    type_key(&mut window, Key::Right);
    assert_eq!((opened(&window), &*chosen(&window)), ("audio/hit.wav", "audio/hit.wav"));
    type_key(&mut window, Key::Left);
    assert_eq!((opened(&window), &*chosen(&window)), ("audio/hit.wav", "audio"));
}

#[test]
fn arrows_that_are_held_are_not_held_up_by_slow_files() {
    let (_game, mut window) = several("arrows-held");
    press(&mut window, "a.gs");
    window.state.explorer.choice.took = 1.0;
    for _ in 0..2 {
        window.key(KeyEvent { key: Key::Down, mods: Mods::NONE });
        window.frame(1.0 / 60.0);
    }
    assert_eq!((opened(&window), &*chosen(&window)), ("a.gs", "c.gs"));
    settle(&mut window);
    assert_eq!(opened(&window), "c.gs");
}

#[test]
fn several_files_are_chosen_and_moved_together() {
    let (game, mut window) = several("several");
    press(&mut window, "a.gs");
    press_with(&mut window, "c.gs", CMD);
    assert_eq!((opened(&window), &*chosen(&window)), ("a.gs", "a.gs c.gs"));
    press_with(&mut window, "c.gs", CMD);
    assert_eq!(chosen(&window), "a.gs");
    press(&mut window, "a.gs");
    press_with(&mut window, "c.gs", SHIFT);
    assert_eq!(chosen(&window), "a.gs b.gs c.gs");
    type_with(&mut window, Key::Up, SHIFT);
    assert_eq!(chosen(&window), "a.gs b.gs");

    // What is cut goes where it is pasted, and is chosen there.
    let files: Vec<PathBuf> =
        ["a.gs", "b.gs"].map(|it| window.state.project.as_ref().unwrap().folder.join(it)).to_vec();
    type_key(&mut window, Key::Command('x'));
    assert_eq!(window.state.explorer.choice.cut.len(), 2);
    window.update(|app, _| app.take_pasted(&files, &Spot::folder("resources")));
    settle(&mut window);
    assert_eq!(window.state.problem, None);
    assert_eq!(chosen(&window), "resources/a.gs resources/b.gs");
    assert!(game.0.join("resources/b.gs").is_file() && !game.0.join("b.gs").exists());

    // What is copied is there twice then.
    let files = files.iter().map(|it| game.0.join("resources").join(it.file_name().unwrap()));
    let files: Vec<PathBuf> = files.collect();
    window.update(|app, _| app.take_pasted(&files, &Spot::file("resources/a.gs")));
    settle(&mut window);
    assert_eq!(chosen(&window), "resources/a-2.gs resources/b-2.gs");

    // The menu of one of them is about all.
    let (x, y) = window.find("resources/a-2.gs").unwrap();
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(&mut window);
    choose(&mut window, FileAct::Trash.title());
    let asked = window.take_trash_requests();
    let names: Vec<_> = asked[0].paths.iter().filter_map(|it| it.file_name()).collect();
    assert_eq!((asked.len(), names), (1, vec!["a-2.gs".as_ref(), "b-2.gs".as_ref()]));
}

/// Does what the system does with its trash, but for keeping what is in it.
pub fn empty_trash(window: &mut Runtime<App>) {
    for asked in window.take_trash_requests() {
        for path in &asked.paths {
            if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.unwrap();
        }
        assert!(window.complete_trash(asked.id, Ok(())));
    }
    settle(window);
}

/// Undoes with the keys, or does it again.
fn step(window: &mut Runtime<App>, is_back: bool) {
    type_with(window, Key::Command('z'), Mods { shift: !is_back, ..CMD });
    settle(window);
    empty_trash(window);
    assert_eq!(window.state.problem, None);
}

#[test]
fn what_is_done_to_files_can_be_undone() {
    let game = Game::new("undone");
    fs::write(game.0.join("hero.gs"), "class Hero {}\n").unwrap();
    fs::write(game.0.join("main.gs"), "import { Hero } from \"hero\";\n").unwrap();
    let mut window = window(Some(&game));
    let is_there = |path: &str| game.0.join(path).exists();
    let undone = |window: &Runtime<App>| window.state.explorer.steps.title(true);
    assert_eq!(undone(&window), None);

    // A name goes back, and with it what names the file.
    ask(&mut window, "hero.gs", FileAct::Rename.title());
    words(&mut window, "player");
    type_key(&mut window, Key::Enter);
    assert_eq!(read(&game, "main.gs"), "import { Hero } from \"player\";\n");
    assert_eq!(undone(&window).as_deref(), Some("Undo Rename"));
    step(&mut window, true);
    assert_eq!(read(&game, "main.gs"), "import { Hero } from \"hero\";\n");
    assert_eq!((is_there("hero.gs"), chosen(&window)), (true, "hero.gs".to_owned()));
    step(&mut window, false);
    assert!(is_there("player.gs") && !is_there("hero.gs"));

    // Nobody is asked before something is thrown away, as it is there again at once. A folder comes
    // back with all that is in it.
    let before = read(&game, "player.gs");
    window.update(|app, tx| {
        app.put_all_into(&[Spot::file("player.gs")], "resources");
        FileAct::Trash.run(app, &[Spot::folder("resources")], tx);
    });
    settle(&mut window);
    empty_trash(&mut window);
    assert!(!is_there("resources"));
    assert_eq!(undone(&window), Some(format!("Undo {}", FileAct::Trash.title())));
    step(&mut window, true);
    assert_eq!(read(&game, "resources/player.gs"), before);
    assert!(is_there("resources/hit.wav") && chosen(&window) == "resources");
    step(&mut window, true);
    assert!(is_there("player.gs") && !is_there("resources/player.gs"));
    step(&mut window, false);
    step(&mut window, false);
    assert!(!is_there("resources"));
    step(&mut window, true);
    assert!(is_there("resources/player.gs"));

    // What is made is thrown away, and something new leaves nothing to do again.
    window.update(|app, tx| app.begin_new(Some(String::new()), true, tx));
    settle(&mut window);
    words(&mut window, "levels");
    type_key(&mut window, Key::Enter);
    assert!(is_there("levels") && window.state.explorer.steps.title(false).is_none());
    step(&mut window, true);
    assert!(!is_there("levels"));
    step(&mut window, false);
    assert!(is_there("levels"));

    // Another game begins with nothing to undo.
    let other = Game::new("undone-other");
    window.update(|app, _| app.open_project(&other.0));
    assert_eq!(undone(&window), None);
}

#[test]
fn undo_says_when_it_cannot_and_leaves_newer_changes_of_a_page_first() {
    let game = Game::new("undone-not");
    let mut window = sprite(&game);
    window.update(|app, _| app.put_all_into(&[Spot::file("resources/hit.wav")], ""));
    settle(&mut window);
    assert!(game.0.join("hit.wav").is_file());
    // Something else has the old name by now, and is left as it is.
    fs::write(game.0.join("resources/hit.wav"), "other").unwrap();
    window.update(|app, tx| assert!(app.step_files(true, tx)));
    settle(&mut window);
    assert!(window.state.problem.as_ref().unwrap().contains("already exists"));
    window.update(|app, _| app.problem = None);
    assert_eq!(read(&game, "resources/hit.wav"), "other");
    fs::remove_file(game.0.join("resources/hit.wav")).unwrap();

    // What was drawn after that is undone first, though the list still has the keys.
    press(&mut window, "resources/hero.png");
    let was = color_at(&window, [0, 0]);
    window.update(|app, _| app.art.set_color(BLACK, false));
    drag(&mut window, [0, 0], [0, 0]);
    assert_eq!(color_at(&window, [0, 0]), BLACK);
    step(&mut window, true);
    assert_eq!(color_at(&window, [0, 0]), was);
    assert!(game.0.join("hit.wav").is_file());
    window.update(|app, tx| assert!(app.step_files(true, tx)));
    settle(&mut window);
    assert!(game.0.join("resources/hit.wav").is_file() && !game.0.join("hit.wav").exists());
}

#[test]
fn a_sprite_that_is_copied_has_a_picture_of_its_own() {
    let game = Game::new("own-picture");
    let mut window = window(Some(&game));
    window.update(|app, tx| app.begin_made(Over::NewSprite, "", "coin", tx));
    settle(&mut window);
    press(&mut window, "Create");
    let place = window.state.project.as_ref().unwrap().folder.join("coin.sprite");
    window.update(|app, _| {
        app.sprite_mut().unwrap().file.exports = Some("coin.png".to_owned());
        assert!(app.save("coin.sprite"));
    });
    window.update(|app, _| app.take_pasted(&[place], &Spot::folder("")));
    settle(&mut window);
    let copy =
        studio_core::sprite::SpriteFile::read(&fs::read(game.0.join("coin-2.sprite")).unwrap());
    assert_eq!(copy.unwrap().exports.as_deref(), Some("coin-2.png"));
}

#[test]
fn files_from_elsewhere_are_taken_in_and_a_game_is_opened() {
    let (game, other) = (Game::new("takes"), Game::new("taken"));
    let mut window = window(Some(&game));
    window.update(|app, _| app.take_in(&[other.0.join("resources/hit.wav")], ""));
    settle(&mut window);
    assert_eq!(opened(&window), "hit.wav");
    window.update(|app, tx| app.open_dropped(std::slice::from_ref(&other.0), tx));
    settle(&mut window);
    let folder = window.state.project.as_ref().unwrap().folder.clone();
    assert_eq!(folder, fs::canonicalize(&other.0).unwrap());
}

#[test]
fn what_is_thrown_away_has_no_tab() {
    let game = Game::new("thrown");
    fs::write(game.0.join("hero.gs"), "class Hero {}\n").unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "main.gs");
    press_twice(&mut window, "hero.gs");
    // The trash belongs to the system, so only what comes after it is tried.
    fs::remove_file(game.0.join("hero.gs")).unwrap();
    window.update(|app, _| app.is_thrown_away(&["hero.gs".to_owned()], Ok(())));
    settle(&mut window);
    assert_eq!(tabs(&window), "[main.gs]");
    assert!(window.find("hero.gs").is_none());
}

#[test]
fn a_new_tab_finds_what_is_to_be_opened_in_it() {
    let game = Game::new("new-tab");
    let mut window = window(Some(&game));
    press_twice(&mut window, "main.gs");
    type_key(&mut window, Key::Command('t'));
    assert_eq!(opened(&window), new_tab::PLACE);
    assert_eq!(window.state.tabs.all().len(), 2);
    // There is only one of them, and it isn't kept for the next time.
    type_key(&mut window, Key::Command('t'));
    assert_eq!(window.state.tabs.all().len(), 2);
    window.update(|app, _| app.keep_settings());
    assert_eq!(window.state.settings.tabs.len(), 1);

    words(&mut window, "hit");
    type_key(&mut window, Key::Enter);
    assert_eq!(tabs(&window), "main.gs [hit.wav]");

    // What has a tab already is gone to, and nothing empty is left behind.
    type_key(&mut window, Key::Command('t'));
    words(&mut window, "main");
    type_key(&mut window, Key::Enter);
    assert_eq!(tabs(&window), "[main.gs] hit.wav");
    press(&mut window, "new-tab");
    type_key(&mut window, Key::Command('w'));
    assert_eq!(window.state.tabs.all().len(), 2);

    type_key(&mut window, Key::Command('1'));
    assert_eq!(tabs(&window), "[main.gs] hit.wav");
    type_key(&mut window, Key::Command('9'));
    assert_eq!(tabs(&window), "main.gs [hit.wav]");
}

/// The menu bar of a Mac isn't there to try, but what it is made of is.
/// `build.rs` puts it there, and these tests are linked as the program is.
#[test]
#[cfg(target_os = "macos")]
fn a_mac_finds_the_name_of_the_app_in_the_program() {
    let place = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/app/Info.plist");
    let names = fs::read(place).unwrap();
    let program = fs::read(std::env::current_exe().unwrap()).unwrap();
    assert!(program.windows(names.len()).any(|it| it == names));
}

#[test]
fn the_menu_bar_has_every_command_that_can_be_done() {
    let game = Game::new("menus");
    let mut window = window(Some(&game));
    press_twice(&mut window, "main.gs");
    let ids = |items: &[MenuItem<App>]| {
        fn all(items: &[MenuItem<App>], ids: &mut Vec<String>) {
            for it in items.iter().filter(|it| !it.is_separator()) {
                ids.push(it.item_id().to_owned());
                all(it.children().unwrap_or_default(), ids);
            }
        }
        let mut found = Vec::new();
        all(items, &mut found);
        found
    };
    let was = menus::all(&window.state);
    let found = ids(&menus::items(&was));
    let alone: HashSet<&String> = found.iter().collect();
    assert_eq!(alone.len(), found.len());

    // They say what can be done now, and do it.
    let save = |all: &[(&str, Vec<Line>)]| {
        let file = all.iter().find(|it| it.0 == "File").unwrap();
        file.1.iter().any(|it| matches!(it, Line::Do(Command::Save, _, true, _)))
    };
    assert!(!save(&was));
    window.update(|app, _| app.text_mut().unwrap().edit.insert("// new\n"));
    settle(&mut window);
    let now = menus::all(&window.state);
    assert!(save(&now));
    let items = menus::items(&now);
    let item = items.iter().find(|it| it.title() == "Save").unwrap();
    assert_eq!(item.location(), &rune::MenuLocation::Named("File".to_owned()));
    window.update(|app, tx| assert!(item.invoke(app, tx)));
    settle(&mut window);
    assert!(read(&game, "main.gs").contains("// new"));
    assert_eq!(menus::all(&window.state), was);

    // The menus stay when something else is open, and one of them has what can be done to it.
    window.update(|app, _| app.open_and_keep("resources/hero.png"));
    settle(&mut window);
    let of_sprite = menus::all(&window.state);
    let names = |all: &[(&'static str, Vec<Line>)]| all.iter().map(|it| it.0).collect::<Vec<_>>();
    assert_eq!(names(&of_sprite), names(&was));
    let editor = |all: &[(&str, Vec<Line>)]| {
        let editor = all.iter().find(|it| it.0 == "Editor").unwrap();
        inside(&editor.1)
    };
    assert!(editor(&of_sprite).contains(&Command::Sprite(Act::Onion)));
    assert!(editor(&was).contains(&Command::Text(TextAct::Format)));
}

/// Every command in some lines, and in the menus among them.
fn inside(lines: &[Line]) -> Vec<Command> {
    let mut all = Vec::new();
    for line in lines {
        match line {
            Line::Do(it, ..) => all.push(*it),
            Line::More(_, lines) => all.extend(inside(lines)),
            Line::Game(_) | Line::Gap => {}
        }
    }
    all
}

#[test]
fn every_command_is_in_the_menu_bar() {
    let game = Game::new("every-command");
    let mut window = window(Some(&game));
    let bar = |window: &Runtime<App>| {
        let all = menus::all(&window.state);
        all.iter().flat_map(|it| inside(&it.1)).collect::<Vec<Command>>()
    };
    let mut found = bar(&window);
    let new = [Command::NewSong, Command::NewMap, Command::NewFont, Command::NewParticles];
    window.update(|app, _| app.open_and_keep("resources/hero.png"));
    settle(&mut window);
    found.extend(bar(&window));
    for command in new {
        window.update(|app, tx| command.run(app, tx));
        settle(&mut window);
        window.update(|_, tx| tx.focus("typed", false));
        settle(&mut window);
        type_key(&mut window, Key::Text("it".to_owned()));
        press(&mut window, "Create");
        settle(&mut window);
        found.extend(bar(&window));
    }
    fs::write(game.0.join("foes.csv"), "name\n").unwrap();
    window.update(|app, _| app.read_again());
    settle(&mut window);
    window.update(|app, _| app.open_and_keep("foes.csv"));
    settle(&mut window);
    found.extend(bar(&window));
    fs::write(game.0.join("page.md"), "# A page\n").unwrap();
    window.update(|app, _| app.read_again());
    settle(&mut window);
    window.update(|app, _| app.open_and_keep("page.md"));
    settle(&mut window);
    found.extend(bar(&window));
    window.update(|app, tx| Command::NewTiles.run(app, tx));
    settle(&mut window);
    window.update(|_, tx| tx.focus("typed", false));
    settle(&mut window);
    type_key(&mut window, Key::Text("it".to_owned()));
    press(&mut window, "Create");
    for command in [Command::SetUpTiles, Command::DrawTiles] {
        found.extend(bar(&window));
        window.update(|app, tx| command.run(app, tx));
        settle(&mut window);
    }
    // Rune has these in *Edit*, for whatever has the keys.
    let is_in_edit = |it: &Command| ["Undo", "Redo", "Cut", "Copy", "Paste"].contains(&it.title());
    let missing: Vec<&str> = Command::all()
        .filter(|it| !found.contains(it) && !is_in_edit(it))
        .map(Command::title)
        .collect();
    assert!(missing.is_empty(), "not in the menu bar: {missing:?}");
}

#[test]
fn a_name_says_what_will_happen() {
    for command in Command::all() {
        assert!(!command.title().contains("Toggle"), "{}", command.title());
    }
    let game = Game::new("names");
    let mut window = sprite(&game);
    let name = |window: &Runtime<App>, it: Command| it.name(&window.state);
    let grid = Command::Sprite(Act::Grid);
    let first = name(&window, grid);
    window.update(|app, tx| grid.run(app, tx));
    let then = name(&window, grid);
    assert_ne!(first, then);
    assert!([first, then].contains(&"Hide Pixel Grid"));
    let onion = Command::Sprite(Act::Onion);
    let was = onion.is_on(&window.state).unwrap();
    window.update(|app, tx| onion.run(app, tx));
    assert_eq!(onion.is_on(&window.state), Some(!was));

    press_twice(&mut window, "main.gs");
    let comment = Command::Text(TextAct::Line(LineAct::Comment));
    assert_eq!(name(&window, comment), "Comment Line");
    window.update(|app, tx| comment.run(app, tx));
    assert_eq!(name(&window, comment), "Uncomment Line");
}

#[test]
fn the_games_from_before_can_be_forgotten() {
    let (game, other) = (Game::new("open-now"), Game::new("from-before"));
    let mut window = window(Some(&game));
    window.update(|app, _| app.settings.games.push(other.0.clone()));
    let recent = |window: &Runtime<App>| {
        let all = menus::all(&window.state);
        let file = all.iter().find(|it| it.0 == "File").unwrap();
        let found = file.1.iter().find_map(|it| match it {
            Line::More("Open Recent", lines) => Some(lines.clone()),
            _ => None,
        });
        found.unwrap()
    };
    assert!(recent(&window).contains(&Line::Game(other.0.clone())));
    window.update(|app, tx| Command::ClearGames.run(app, tx));
    assert_eq!(recent(&window), [Line::Do(Command::ClearGames, "Clear Menu", false, None)]);
    assert_eq!(
        window.state.settings.games,
        std::slice::from_ref(&game.0),
        "the open one is there next time"
    );
}

#[test]
fn letters_of_code_grow_and_shrink() {
    let game = Game::new("letters");
    let mut window = window(Some(&game));
    let size = |window: &Runtime<App>| Use::Code.style(&window.state.settings).size;
    let was = size(&window);
    type_key(&mut window, Key::Command('='));
    type_key(&mut window, Key::Command('='));
    assert_eq!(size(&window), was + 2.0);
    type_key(&mut window, Key::Command('-'));
    assert_eq!(size(&window), was + 1.0);
    type_key(&mut window, Key::Command('0'));
    assert_eq!(size(&window), was);
}

#[test]
fn everything_that_can_be_done_is_found_by_itself() {
    let game = Game::new("commands");
    let mut window = window(Some(&game));
    window.update(|app, tx| app.find_command(tx));
    settle(&mut window);
    window.state.typed = TextEdit::new("> new tab");
    settle(&mut window);
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), new_tab::PLACE);
}

/// A repository of the game's own, so that nothing of whoever runs this is touched.
#[test]
fn files_changed_since_the_last_commit_are_marked() {
    let game = Game::new("changed");
    let git = |words: &[&str]| {
        let mut git = std::process::Command::new("git");
        git.args(["-c", "user.name=Test", "-c", "user.email=test@example.com"]);
        git.args(["-c", "commit.gpgsign=false", "-C"]).arg(&game.0).args(words);
        assert!(git.output().expect("Git is there").status.success(), "{words:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "All"]);
    fs::write(game.0.join("resources/new.gs"), "").unwrap();
    let mut window = window(Some(&game));
    let of = |app: &App, path: &str| app.comparing.of(path);
    wait_until(&mut window, "Git answers", |app| {
        of(app, "resources/new.gs") == Some(Changed::New) && of(app, "main.gs").is_none()
    });
    assert_eq!(window.state.comparing.within("resources"), Some(Changed::New));

    fs::write(game.0.join("main.gs"), "let x = 2;\n").unwrap();
    window.update(|app, _| app.catch_up());
    wait_until(&mut window, "Git answers again", |app| {
        of(app, "main.gs") == Some(Changed::Modified)
    });
    git(&["add", "."]);
    git(&["commit", "-qm", "More"]);
    window.update(|app, _| app.catch_up());
    wait_until(&mut window, "nothing is changed", |app| of(app, "main.gs").is_none());
}

#[test]
fn a_menu_closes_once_something_is_chosen() {
    let game = Game::new("chosen");
    let mut window = window(Some(&game));
    press(&mut window, "game");
    assert!(window.state.is_menu_open);
    choose(&mut window, "New Game…");
    assert!(!window.state.is_menu_open && window.find("typed").is_some());
    type_key(&mut window, Key::Escape);

    press(&mut window, "files-more");
    let [x, y, w, h] = window.find_by_role("menuitemradio", "View as Files").unwrap().rect;
    window.pointer_down(x + w / 2.0, y + h / 2.0);
    window.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut window);
    assert!(!window.state.is_more_open && window.state.settings.shows_files);
}

/// The lines of the menu that is open, from its top to its bottom.
fn lines(window: &mut Runtime<App>, row: &str) -> Vec<&'static str> {
    let (x, y) = window.find(row).unwrap_or_else(|| panic!("there is no `{row}`"));
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(window);
    let others = ["New File", "New Folder", "New Resource", "Add to Chat", "Open"];
    let names = FileAct::ALL.map(FileAct::title).into_iter().chain(others);
    let line = |name: &'static str| {
        window.find_by_role("menuitem", name).ok().map(|it| (it.rect[1] as i32, name))
    };
    let mut all: Vec<(i32, &str)> = names.filter_map(line).collect();
    all.sort_unstable();
    type_key(window, Key::Escape);
    all.into_iter().map(|it| it.1).collect()
}

#[test]
fn the_menu_of_the_files_is_in_the_order_of_vs_code() {
    let (_game, mut window) = several("order");
    let reveal = FileAct::Reveal.title();
    let trash = FileAct::Trash.title();
    let file = lines(&mut window, "a.gs");
    let of_file = [
        "Open to the Side",
        "Open in Default App",
        reveal,
        "Add to Chat",
        "Cut",
        "Copy",
        "Copy Path",
        "Copy Relative Path",
        "Rename",
        "Duplicate",
        trash,
    ];
    assert_eq!(file, of_file);
    let folder = lines(&mut window, "resources/");
    let begins = ["New File", "New Folder", "New Resource", reveal, "Find in Folder…"];
    let of_folder = ["Cut", "Copy", "Paste"].iter().chain(&of_file[6..]);
    assert_eq!(folder, begins.iter().chain(of_folder).copied().collect::<Vec<_>>());
    // The game's own folder can't be cut, renamed or thrown away.
    let game = lines(&mut window, "rest");
    assert_eq!(game, begins.into_iter().chain(["Paste", "Copy Path"]).collect::<Vec<_>>());
}

#[test]
fn what_is_new_goes_into_the_folder_that_is_chosen() {
    let (game, mut window) = several("quick");
    press(&mut window, "resources/");
    press(&mut window, "new-file");
    words(&mut window, "slime");
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), "resources/slime.gs");
    // The file that was made is chosen now, so the next goes beside it.
    press(&mut window, "new-folder");
    words(&mut window, "tiles");
    type_key(&mut window, Key::Enter);
    assert!(game.0.join("resources/tiles").is_dir());
    press(&mut window, "a.gs");
    press(&mut window, "new-file");
    words(&mut window, "d");
    type_key(&mut window, Key::Enter);
    assert!(game.0.join("d.gs").is_file());

    // One command closes every folder.
    assert!(window.find("resources/slime.gs").is_some());
    window.update(|app, tx| Command::CloseFolders.run(app, tx));
    settle(&mut window);
    assert!(window.find("resources/slime.gs").is_none());
    assert!(window.state.folders.is_empty());
}

#[test]
fn something_is_looked_for_in_one_folder() {
    let (game, mut window) = several("within");
    fs::write(game.0.join("resources/words.json"), "{ \"let\": 1 }\n").unwrap();
    fs::create_dir(game.0.join("resources-old")).unwrap();
    fs::write(game.0.join("resources-old/more.json"), "{ \"let\": 2 }\n").unwrap();
    window.update(|app, _| app.catch_up());
    settle(&mut window);
    let found = |window: &mut Runtime<App>| {
        window.update(|app, _| app.search_here());
        settle(window);
        let files = &window.state.searching.looked.files;
        files.iter().map(|it| it.0.clone()).collect::<Vec<_>>().join(" ")
    };
    ask(&mut window, "resources/", "Find in Folder…");
    words(&mut window, "let");
    assert_eq!(found(&mut window), "resources/words.json");
    // It goes with the folder, and the whole game is a press away.
    window.update(|app, _| {
        let to = studio_core::Move { from: "resources".into(), to: "art".into() };
        assert_eq!(app.put_elsewhere(to), Ok(()));
    });
    assert_eq!(found(&mut window), "art/words.json");
    press(&mut window, "search-all");
    assert_eq!(window.state.searching.folder, None);
    assert!(found(&mut window).contains("a.gs b.gs c.gs"));

    // A folder that is gone holds nobody up.
    window.update(|app, tx| app.search_in("art", tx));
    fs::remove_dir_all(game.0.join("art")).unwrap();
    window.update(|app, _| app.catch_up());
    assert!(found(&mut window).contains("main.gs"));
    assert_eq!(window.state.searching.folder, None);
}

#[test]
fn the_keys_of_vs_code_work_in_the_list_of_files() {
    let (_game, mut window) = several("chords");
    press_twice(&mut window, "a.gs");
    press(&mut window, "b.gs");
    type_with(&mut window, Key::Enter, Mods { ctrl: true, ..Mods::NONE });
    assert!(window.state.tabs.is_split());
    press(&mut window, "resources/");
    let held = Mods { alt: true, shift: true, ..Mods::NONE };
    type_with(&mut window, Key::Text("F".to_owned()), held);
    assert_eq!(window.state.searching.folder.as_deref(), Some("resources"));
}

#[test]
fn a_context_menu_only_has_what_can_be_done() {
    let (_game, mut window) = several("offered");
    press(&mut window, "a.gs");
    press_with(&mut window, "c.gs", CMD);
    // Two files can't be renamed together, and `main.gs` never goes away.
    assert!(!lines(&mut window, "a.gs").contains(&"Rename"));
    press(&mut window, "main.gs");
    let of_main = lines(&mut window, "main.gs");
    assert!(of_main.contains(&"Cut") && of_main.contains(&"Duplicate"));
    assert!(!of_main.contains(&"Rename") && !of_main.contains(&FileAct::Trash.title()));
}

#[test]
fn files_are_copied_while_option_is_held() {
    let (game, mut window) = several("copied");
    let root = window.state.project.as_ref().unwrap().folder.clone();
    let has = |path: &str| game.0.join(path).exists();
    // Also what stays where it is when it is moved, and beside itself.
    let all = [Spot::file("main.gs"), Spot::file("a.gs")];
    window.update(|app, _| app.copy_all_into(&all, "resources"));
    assert!(has("main.gs") && has("a.gs") && has("resources/main.gs") && has("resources/a.gs"));
    window.update(|app, _| app.copy_all_into(&[Spot::file("b.gs")], ""));
    assert!(has("b.gs") && has("b-2.gs"), "{:?}", window.state.problem);
    window.update(|app, _| app.copy_all_into(&[Spot::folder("resources")], "resources"));
    assert!(!has("resources/resources"));
    // What comes back from another window of the system is known.
    let own = window.state.own_spots(&[root.join("resources/hit.wav"), root.join("resources")]);
    assert_eq!(own.unwrap(), [Spot::file("resources/hit.wav"), Spot::folder("resources")]);
    assert_eq!(
        window.state.own_spots(&[root.join("a.gs"), PathBuf::from("/elsewhere/a.gs")]),
        None
    );
}
