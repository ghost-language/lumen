//! A game from before is put into the folders of Lumen, in the app.

use super::*;

/// A game with folders of its own: a class that puts paths together, and something to draw.
fn game(name: &str) -> Game {
    let game = Game::new(name);
    let main =
        "import { Hero } from \"play/hero\";\nlet hit = new Source(\"resources/hit.wav\");\n";
    fs::write(game.0.join("main.gs"), main).unwrap();
    let hero = "export class Hero {\n    look = new Sprite(`resources/${this.name}.png`);\n    any = new Sprite(`resources/${this.name}`);\n}\n";
    fs::create_dir(game.0.join("play")).unwrap();
    fs::write(game.0.join("play/hero.gs"), hero).unwrap();
    game
}

fn read(game: &Game, path: &str) -> String {
    fs::read_to_string(game.0.join(path)).unwrap()
}

#[test]
fn a_game_is_organized_and_undone_with_one_step() {
    let game = game("organized");
    let [main, hero] = ["main.gs", "play/hero.gs"].map(|it| read(&game, it));
    let mut window = window(Some(&game));
    assert!(!window.state.sees_resources() && Command::Organize.can(&window.state));
    // What isn't saved yet goes along.
    press(&mut window, "main.gs");
    window.update(|app, _| assert!(app.text_mut().unwrap().edit.insert_text_at(0, "// Mine\n")));
    window.update(|app, _| app.tabs.keep("main.gs"));
    assert!(window.state.is_changed());
    window.update(|app, tx| Command::Organize.run(app, tx));
    settle(&mut window);
    assert_eq!(window.state.over, Some(Over::Organizing));
    press(&mut window, "Organize");
    assert_eq!((window.state.over, window.state.no_game.as_deref()), (None, None));
    assert!(window.state.sees_resources() && !Command::Organize.can(&window.state));
    let moved = main.replace("play/hero", "scripts/play/hero").replace("resources", "sounds");
    assert_eq!(read(&game, "main.gs"), moved);
    let of_main = |it: &&Shown| it.path() == "main.gs";
    let Content::Text(text) = &window.state.tabs.every().find(of_main).unwrap().opened.content
    else {
        panic!("it is a text")
    };
    assert!(text.text().starts_with("// Mine") && text.text().contains("\"scripts/play/hero\""));
    assert!(game.0.join("sounds/hit.wav").is_file() && game.0.join("sprites/hero.png").is_file());
    assert!(!game.0.join("resources").exists() && !game.0.join("play").exists());
    let now = read(&game, "scripts/play/hero.gs");
    assert_eq!(now, hero.replace("resources/${this.name}.png", "sprites/${this.name}.png"));
    // The one that can be anything is open, where it has to be looked at.
    let seen = window.state.tabs.shown().unwrap();
    assert_eq!((seen.path(), seen.line), ("scripts/play/hero.gs", Some(2)));

    window.update(|app, tx| assert!(app.step_files(true, tx)));
    settle(&mut window);
    assert_eq!(window.state.problem, None);
    assert_eq!(read(&game, "play/hero.gs"), hero);
    assert!(game.0.join("resources/hit.wav").is_file() && !game.0.join("sounds").exists());
    window.update(|app, tx| assert!(app.step_files(false, tx)));
    settle(&mut window);
    assert_eq!(read(&game, "scripts/play/hero.gs"), now);
}
