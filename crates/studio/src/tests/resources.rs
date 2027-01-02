//! The list of what a game is made of, and what is done to all files of something at once.

use std::path::Path;

use rune::TextEdit;
use studio_core::resources::Part;

use super::*;
use crate::explorer::{FileAct, Place, Spot};

/// The game that the docs have, in a folder of its own.
fn game(name: &str) -> Game {
    let game = Game::new(name);
    fs::remove_dir_all(&game.0).unwrap();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/18_scenes"), &game.0);
    game
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

fn with_game(game: &Game) -> Runtime<App> {
    let mut window = window(Some(game));
    window.update(|app, _| app.find_objects_now());
    settle(&mut window);
    window
}

fn read(game: &Game, path: &str) -> String {
    fs::read_to_string(game.0.join(path)).unwrap_or_else(|_| format!("there is no {path}"))
}

/// What is in the list, without the groups that have nothing.
fn listed(app: &App) -> Vec<String> {
    let row = |it: Part| match it {
        Part::Group { is_empty: true, .. } => None,
        Part::Group { group, .. } => Some(group.title.to_owned()),
        Part::Other { .. } => Some("Other Files".to_owned()),
        Part::Folder { path, .. } => Some(format!("{path}/")),
        Part::Pack { path } => Some(format!("# {path}")),
        Part::Resource { name, .. } => Some(name),
        Part::Used { name, .. } => Some(format!("- {name}")),
    };
    app.parts().unwrap().into_iter().filter_map(row).collect()
}

/// Asks for another name of a row, and types it.
fn rename(window: &mut Runtime<App>, spot: Spot, name: &str) {
    window.update(|app, tx| FileAct::Rename.run(app, &[spot], tx));
    settle(window);
    // All of it is chosen, so the first letter takes its place.
    type_key(window, Key::Text(name.to_owned()));
    settle(window);
    type_key(window, Key::Enter);
}

#[test]
fn a_game_is_shown_as_what_it_is_made_of() {
    let game = game("as-resources");
    let mut window = with_game(&game);
    let first = [
        "main",
        "Scenes",
        "garden",
        "title",
        "Objects",
        "objects/garden/",
        "Cat",
        "Scripts",
        "Sprites",
        "Data",
        "Documents",
    ];
    assert_eq!(listed(&window.state), first);

    // The arrow opens what it uses, and a press on the name opens the file.
    press(&mut window, "uses scenes/garden.map");
    assert_eq!(opened(&window), "main.gs");
    let used = ["garden", "- garden.gs", "- Cat", "- Chest", "- Sign", "- Snail", "title"];
    assert_eq!(listed(&window.state)[2..9], used);
    press(&mut window, "objects/cat.gs in scenes/garden.map");
    assert_eq!(opened(&window), "objects/cat.gs");
    press(&mut window, "scenes/garden.map");
    assert_eq!(opened(&window), "scenes/garden.map");

    // The same with the keys.
    type_key(&mut window, Key::Left);
    assert_eq!(listed(&window.state), first);
    type_key(&mut window, Key::Right);
    type_key(&mut window, Key::Right);
    assert_eq!(opened(&window), "scenes/garden.gs");
    type_key(&mut window, Key::Left);
    assert_eq!(opened(&window), "scenes/garden.map");
    type_key(&mut window, Key::Up);
    type_key(&mut window, Key::Left);
    assert_eq!(listed(&window.state)[1..3], ["Scenes", "Objects"]);

    // A class that is opened from elsewhere is found at its scene.
    window.update(|app, tx| {
        app.explorer.choice.keeps_keys = false;
        tx.blur();
        app.open_and_keep("scenes/garden.gs");
    });
    settle(&mut window);
    assert_eq!(window.state.explorer.choice.at, Some(Spot::file("scenes/garden.map")));

    window.update(|app, _| app.settings.shows_files = true);
    settle(&mut window);
    assert!(window.state.parts().is_none() && window.find("scenes/garden.gs").is_some());
}

#[test]
fn a_new_resource_begins_with_its_class() {
    let game = game("new-resource");
    let mut window = with_game(&game);
    press(&mut window, "new-objects");
    type_key(&mut window, Key::Text("foes/Iron Gate".to_owned()));
    type_key(&mut window, Key::Enter);
    assert_eq!(opened(&window), "objects/foes/iron-gate.gs");
    assert!(read(&game, "objects/foes/iron-gate.gs").contains("class IronGate extends Object"));
    window.update(|app, _| app.find_objects_now());
    assert!(window.state.objects.named("IronGate").is_some());

    // What can't be the name of a class says so before anything is made.
    press(&mut window, "new-scripts");
    type_key(&mut window, Key::Text("2nd".to_owned()));
    settle(&mut window);
    assert!(window.find("why not").is_some());
    type_key(&mut window, Key::Escape);
    assert!(!game.0.join("scripts/2nd.gs").exists());

    // A scene is a map and a class, and goes as one again.
    press(&mut window, "new-scenes");
    assert!(window.state.over == Some(Over::NewMap));
    window.update(|app, tx| {
        app.typed = TextEdit::new("harbor");
        app.make_map(tx);
    });
    settle(&mut window);
    assert_eq!(opened(&window), "scenes/harbor.map");
    assert!(read(&game, "scenes/harbor.gs").contains("class Harbor extends Scene"));
    assert_eq!(listed(&window.state)[3], "harbor");
}

#[test]
fn a_resource_that_is_renamed_goes_on_being_found() {
    let game = game("renamed-resource");
    let mut window = with_game(&game);
    rename(&mut window, Spot::file("objects/cat.gs"), "Tiger");
    assert_eq!(window.state.problem, None);
    assert!(read(&game, "objects/tiger.gs").contains("export class Tiger extends Object"));
    let map = read(&game, "scenes/garden.map");
    assert!(map.contains("\"kind\": \"Tiger\"") && !map.contains("\"kind\": \"Cat\""));
    assert!(
        read(&game, "scenes/garden.gs").contains("Tiger")
            | !read(&game, "scenes/garden.gs").contains("Cat")
    );

    rename(&mut window, Spot::file("scenes/garden.map"), "Old Park");
    assert!(
        game.0.join("scenes/old-park.map").exists() && !game.0.join("scenes/garden.gs").exists()
    );
    assert!(read(&game, "scenes/old-park.gs").contains("class OldPark extends Scene"));
    assert!(read(&game, "scenes/title.gs").contains("\"old-park\""));
    // The engine says the same.
    let missing = studio_core::code::check(
        &game.0,
        &["main.gs", "scenes/title.gs", "scenes/old-park.gs", "objects/tiger.gs"]
            .map(str::to_owned),
        &Default::default(),
        lumen::modules::describe,
    );
    assert!(missing.values().all(Vec::is_empty), "{missing:?}");

    // One step takes all of it back.
    window.update(|app, tx| assert!(app.step_files(true, tx)));
    settle(&mut window);
    assert!(read(&game, "scenes/garden.gs").contains("class Garden extends Scene"));
    assert!(read(&game, "scenes/title.gs").contains("\"garden\""));
    window.update(|app, tx| assert!(app.step_files(true, tx)));
    assert!(read(&game, "scenes/garden.map").contains("\"kind\": \"Cat\""));
    settle(&mut window);

    rename(&mut window, Spot::file("objects/cat.gs"), "garden/Snail");
    assert!(window.state.explorer.why.is_some() && game.0.join("objects/cat.gs").exists());
}

#[test]
fn all_files_of_a_resource_move_and_go_together() {
    let game = game("moved-resource");
    let mut window = with_game(&game);
    let garden = Spot::file("scenes/garden.map");
    window.update(|app, _| app.put_all_into(std::slice::from_ref(&garden), "scenes/first"));
    assert!(game.0.join("scenes/first/garden.map").exists());
    assert!(game.0.join("scenes/first/garden.gs").exists());
    let garden = Spot::file("scenes/first/garden.map");
    assert_eq!(window.state.explorer.choice.all, std::slice::from_ref(&garden));

    // Each is only found in its own group.
    let app = &window.state;
    assert!(!app.can_go_into(&garden, "sprites"));
    assert!(!app.can_go_into(&Spot::file("objects/cat.gs"), "sounds"));
    assert!(app.can_go_into(&Spot::file("objects/cat.gs"), "objects/garden"));
    let group = Spot { place: Place::Group, ..Spot::folder("objects") };
    assert!(!app.can_go_into(&group, "scenes"));
    for act in [FileAct::Rename, FileAct::Trash, FileAct::Cut, FileAct::Duplicate] {
        assert!(!act.can(std::slice::from_ref(&group)), "{act:?}");
    }

    window.update(|app, tx| FileAct::Duplicate.run(app, std::slice::from_ref(&garden), tx));
    settle(&mut window);
    type_key(&mut window, Key::Escape);
    let copies = |name: &str| fs::read_dir(game.0.join(name)).unwrap().count();
    assert_eq!(copies("scenes/first"), 4);

    window.update(|app, tx| FileAct::Trash.run(app, &[garden], tx));
    let asked = window.take_trash_requests();
    assert_eq!(asked.iter().map(|it| it.paths.len()).sum::<usize>(), 2);
}

#[test]
fn what_has_changed_is_told_at_the_end_of_a_row() {
    let mut window = with_game(&game("resource-letters"));
    window.update(|app, _| {
        let all = ["main.gs", "scenes/garden.gs", "objects/cat.gs", "objects/garden/sign.gs"];
        let all = all.map(|it| (it.to_owned(), studio_core::Changed::Modified));
        app.comparing.sample(all.into_iter().collect());
    });
    settle(&mut window);
    let told = |window: &Runtime<App>| {
        let all = ["main.gs", "scenes", "scenes/garden.map", "objects", "objects/garden"];
        let more = ["objects/cat.gs", "scenes/title.gs", "scripts", "scenes/garden.gs"];
        let all = all.into_iter().chain(more);
        // `find` answers the middle of something.
        let all = all.filter_map(|it| Some((it, window.find(&format!("changed {it}"))?.0)));
        all.collect::<Vec<_>>()
    };
    // The class of the garden has no row while the garden is closed, so that has the dot.
    let all = told(&window);
    let names: Vec<&str> = all.iter().map(|it| it.0).collect();
    let wanted = ["main.gs", "scenes", "scenes/garden.map", "objects", "objects/garden"];
    assert_eq!(names, [&wanted[..], &["objects/cat.gs"]].concat());
    // All of it is in one column, where the button of a group is.
    let plus = window.find("new-objects").unwrap().0;
    assert!(all.iter().all(|it| it.1 == plus), "{all:?} {plus}");

    window.update(|app, _| app.toggle_folder("scenes/garden.map"));
    settle(&mut window);
    let names: Vec<&str> = told(&window).iter().map(|it| it.0).collect();
    assert!(!names.contains(&"scenes/garden.map") && names.contains(&"scenes/garden.gs"));
}

#[test]
fn what_comes_from_elsewhere_goes_to_its_kind() {
    let game = game("dropped-resource");
    let other = Game::new("dropped-from");
    let mut window = with_game(&game);
    let paths = [other.0.join("resources/hit.wav"), other.0.join("resources/hero.png")];
    window.update(|app, tx| app.open_dropped(&paths, tx));
    assert!(game.0.join("sounds/hit.wav").exists() && game.0.join("sprites/hero.png").exists());
    // Also where it was let go over another group.
    window.update(|app, _| app.take_in(&paths[..1], "objects"));
    assert!(!game.0.join("objects/hit.wav").exists());
}
