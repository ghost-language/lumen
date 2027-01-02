//! Packs from elsewhere: how they are taken in, looked through, and made into resources.

use std::time::{Duration, Instant};

use rune::TextEdit;
use studio_core::library::{As, CREDITS};
use studio_core::sprite;
use studio_core::zip;

use super::*;

const PACK: &str = "library/tiny-foes";
const ZIP: &str = "Tiny Foes v1.2.zip";

/// A sheet with two rows of a square that moves.
fn sheet() -> Vec<u8> {
    let mut image = Image::new(64, 32);
    for (x, y) in [(0, 0), (1, 0), (2, 0), (3, 0), (0, 1), (1, 1)] {
        for (right, down) in (4..12).flat_map(|it| (4..12).map(move |down| (it, down))) {
            image.set([x * 16 + right, y * 16 + down], [200, 80, 40, 255]);
        }
    }
    sprite::png(&image).unwrap()
}

/// A game in the folders of Lumen, and a pack beside it.
fn game(name: &str) -> (Game, Game) {
    let game = Game::new(name);
    fs::create_dir_all(game.0.join("entities")).unwrap();
    let entry = |name: &str, bytes: &[u8]| (format!("Tiny Foes v1.2/{name}"), bytes.to_vec());
    let pack = zip::write(&[
        entry("Art/Slime.png", &sheet()),
        entry("Art/Bat.png", &sheet()),
        entry("Ground.png", &sheet()),
        entry("Notes.psd", b"not for a game"),
        entry("License.txt", b"Use it as you like."),
    ]);
    let beside = Game(std::env::temp_dir().join(format!("lumen-{name}-{}", std::process::id())));
    fs::create_dir_all(&beside.0).unwrap();
    fs::write(beside.0.join(ZIP), pack.unwrap()).unwrap();
    (game, beside)
}

/// Waits for the threads that read.
fn until(window: &mut Runtime<App>, is_done: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is_done(&window.state) {
        assert!(Instant::now() < end, "it never happened: {:?}", window.state.problem);
        std::thread::sleep(Duration::from_millis(5));
        settle(window);
    }
}

fn with_pack(game: &Game, pack: &Game) -> Runtime<App> {
    let mut window = window(Some(game));
    window.update(|app, tx| app.open_dropped(&[pack.0.join(ZIP)], tx));
    until(&mut window, |app| {
        app.pack().is_some_and(|(_, it)| it.read().is_some() && !it.is_reading())
    });
    window
}

fn choose(window: &mut Runtime<App>, paths: &[&str]) {
    window.update(|app, _| {
        let looked = app.pack_mut().unwrap();
        let items = &looked.read().unwrap().items;
        let at = |path: &&str| items.iter().position(|it| it.path == **path).unwrap();
        looked.chosen = paths.iter().map(at).collect();
    });
}

fn take(window: &mut Runtime<App>, change: impl FnOnce(&mut App)) {
    window.update(|app, tx| app.begin_taking(tx));
    settle(window);
    window.update(|app, _| change(app));
    window.update(|app, tx| app.take_from_pack(tx));
    settle(window);
}

#[test]
fn a_zip_that_is_dropped_is_a_pack_that_can_be_looked_through() {
    let (game, pack) = game("pack-comes-in");
    let window = with_pack(&game, &pack);
    let app = &window.state;
    assert_eq!(app.opened().unwrap().name(), "Tiny Foes");
    let (folder, looked) = app.pack().unwrap();
    assert_eq!(folder, PACK);
    let read = looked.read().unwrap();
    let paths: Vec<&str> = read.items.iter().map(|it| &*it.path).collect();
    assert_eq!(paths, ["Ground.png", "License.txt", "Notes.psd", "Art/Bat.png", "Art/Slime.png"]);
    assert_eq!(read.license.as_ref().unwrap().1, "Use it as you like.");
    let slime = &looked.thumbs[&4];
    assert_eq!((slime.frame, slime.count), ([16, 16], 6));
    // None of it is a part of the game, and Git hears nothing of it.
    let project = app.project.as_ref().unwrap();
    assert!(project.files.iter().all(|it| !it.path.starts_with("library/")));
    let ignored = fs::read_to_string(game.0.join("library/.gitignore")).unwrap();
    assert_eq!(ignored.lines().last(), Some("*"));
}

#[test]
fn something_from_a_pack_becomes_an_entity_and_can_be_undone() {
    let (game, pack) = game("pack-entity");
    let mut window = with_pack(&game, &pack);
    choose(&mut window, &["Art/Slime.png"]);
    take(&mut window, |app| {
        assert_eq!(app.typed.text, "slime");
        app.take_as(As::Entity);
    });
    let app = &window.state;
    assert_eq!((app.over, app.no_game.as_deref()), (None, None));
    assert_eq!(app.opened().unwrap().file.path, "entities/slime.gs");
    let sprite = fs::read(game.0.join("sprites/slime.sprite")).unwrap();
    let sprite = sprite::SpriteFile::read(&sprite).unwrap().sprite;
    assert_eq!((sprite.frames.len(), sprite.animations.len()), (6, 2));
    let credits = fs::read_to_string(game.0.join(CREDITS)).unwrap();
    assert!(credits.contains("`sprites/slime.sprite` from `Art/Slime.png`"), "{credits}");
    // The name is taken now, and the next one gets another.
    window.update(|app, _| app.open_pack(PACK));
    window.update(|app, tx| app.begin_taking(tx));
    assert_eq!(window.state.typed.text, "slime-2");
    window.update(|app, _| {
        app.typed = TextEdit::new("slime");
        app.check_taking();
    });
    assert_eq!(window.state.no_game.as_deref(), Some("`slime` already exists."));
    window.update(|app, tx| {
        app.show_over(None, tx);
        app.step_files(true, tx);
    });
    settle(&mut window);
    explorer::empty_trash(&mut window);
    assert!(!game.0.join("entities/slime.gs").exists());
    assert!(!game.0.join("sprites/slime.sprite").exists());
}

#[test]
fn several_are_added_at_once_as_what_all_of_them_can_be() {
    let (game, pack) = game("pack-many");
    let mut window = with_pack(&game, &pack);
    choose(&mut window, &["Art/Bat.png", "Art/Slime.png", "Notes.psd"]);
    take(&mut window, |app| {
        assert_eq!(app.ways_to_take(), [As::Sprite, As::Tileset]);
        assert_eq!(app.takes().len(), 2);
    });
    assert!(game.0.join("sprites/bat.sprite").is_file());
    assert!(game.0.join("sprites/slime.sprite").is_file());
    // The pack is still seen, and nothing in it is chosen any more.
    assert!(matches!(window.state.opened().unwrap().content, Content::Pack(_)));
    assert!(window.state.pack().unwrap().1.chosen.is_empty());
    choose(&mut window, &["Ground.png"]);
    take(&mut window, |app| {
        app.take_as(As::Tileset);
        app.cut_by(0, 8);
        app.cut_by(1, 8);
    });
    assert!(game.0.join("tilesets/ground.tiles").is_file());
}

#[test]
fn a_pack_is_found_chosen_and_added_from_the_keyboard() {
    let (game, pack) = game("pack-keys");
    let mut window = with_pack(&game, &pack);
    window.update(|app, _| app.pack_mut().unwrap().typed = TextEdit::new("art png"));
    settle(&mut window);
    window.update(|app, tx| app.go_to_first_item(tx));
    settle(&mut window);
    let chosen = |window: &Runtime<App>| -> Vec<String> {
        let (_, looked) = window.state.pack().unwrap();
        let items = &looked.read().unwrap().items;
        looked.chosen.iter().map(|at| items[*at].path.clone()).collect()
    };
    assert_eq!(chosen(&window), ["Art/Bat.png"]);
    type_key(&mut window, Key::Right);
    assert_eq!(chosen(&window), ["Art/Slime.png"]);
    type_key(&mut window, Key::Right);
    assert_eq!(chosen(&window), ["Art/Slime.png"]);
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.over, Some(Over::Taking));
}

#[test]
fn a_pack_that_is_thrown_away_has_no_tab_any_more() {
    let (game, pack) = game("pack-goes");
    let mut window = with_pack(&game, &pack);
    fs::remove_dir_all(game.0.join(PACK)).unwrap();
    window.update(|app, _| app.catch_up());
    assert!(window.state.pack().is_none());
    assert!(window.state.tabs.all().iter().all(|it| it.path() != PACK));
}
