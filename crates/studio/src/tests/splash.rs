//! What is seen when the app starts.

use super::*;
use crate::view::splash;
use studio_core::Start;

fn with_splash(game: &Game) -> Runtime<App> {
    let mut window = window(Some(game));
    window.update(|app, _| app.over = splash::at_start(app));
    settle(&mut window);
    window
}

#[test]
fn is_over_the_game_until_something_is_chosen() {
    let (game, other) = (Game::new("splash"), Game::new("splash-other"));
    let mut window = with_splash(&game);
    assert!(window.find("close-splash").is_some());
    type_key(&mut window, Key::Escape);
    assert_eq!(window.state.over, None);

    window.update(|app, tx| Command::Welcome.run(app, tx));
    settle(&mut window);
    press(&mut window, "New Empty Game");
    assert_eq!((window.state.over, window.state.start), (Some(Over::NewGame), Start::Empty));
    window.update(|app, tx| app.show_over(Some(Over::Splash), tx));
    settle(&mut window);
    press(&mut window, "New Game from Template");
    assert_eq!((window.state.over, window.state.start), (Some(Over::NewGame), Start::Player));

    window.update(|app, tx| {
        app.settings.games.push(other.0.clone());
        app.show_over(Some(Over::Splash), tx);
    });
    settle(&mut window);
    press(&mut window, &other.0.display().to_string());
    assert_eq!(window.state.over, None);
    assert_eq!(window.state.project.as_ref().unwrap().folder, other.0);
}

#[test]
fn is_not_in_the_way_of_the_keys() {
    let game = Game::new("splash-keys");
    let mut window = with_splash(&game);
    // The one that closes a file closes only this.
    type_key(&mut window, Key::Command('w'));
    assert_eq!((window.state.over, opened(&window)), (None, "main.gs"));

    window.update(|app, tx| Command::Welcome.run(app, tx));
    settle(&mut window);
    type_key(&mut window, Key::Command('p'));
    assert_eq!(window.state.over, Some(Over::Palette));
}

#[test]
fn leads_to_the_documentation() {
    let game = Game::new("splash-docs");
    let mut window = with_splash(&game);
    press(&mut window, "Your First Game");
    assert_eq!(window.state.over, None);
    assert_eq!(window.state.tabs.shown().unwrap().path(), "docs:lumen/guides/first-game.md");
}

#[test]
fn is_the_page_without_a_game_and_one_is_made_from_it() {
    let game = Game::new("splash-page");
    let settings = Settings { games_folder: Some(game.0.join("games")), ..Settings::default() };
    let mut window = window_with(settings, None, None);
    assert!(window.find("welcome").is_some());
    press(&mut window, "New Empty Game");
    // There is a name already, so Enter is enough.
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.project.as_ref().unwrap().name, "My Game");
    assert_eq!(window.state.tabs.shown().unwrap().path(), "scenes/start.gs");
    window.update(|app, tx| Command::New.run(app, tx));
    assert_eq!(window.state.typed.text, "My Game 2");
    // The other one begins with a map, and shows who is on it.
    window.update(|app, _| app.start = Start::Player);
    type_key(&mut window, Key::Enter);
    assert_eq!(window.state.tabs.shown().unwrap().path(), "scenes/start.map");
    assert!(window.state.sees_resources());
}

#[test]
fn can_be_turned_off() {
    let game = Game::new("splash-off");
    let mut window = with_splash(&game);
    press(&mut window, "switch splash");
    assert!(window.state.settings.hides_splash);
    assert_eq!(splash::at_start(&window.state), None);
    // Without a game it is the page, and nothing has to be closed.
    assert_eq!(splash::at_start(&App::new(Settings::default(), None)), None);
}

#[test]
fn everything_in_it_can_be_reached_with_tab() {
    let game = Game::new("splash-tab");
    let mut window = with_splash(&game);
    let mut seen = Vec::new();
    for _ in 0..12 {
        type_key(&mut window, Key::Tab);
        window.update(|_, tx| seen.extend(tx.focused().map(str::to_owned)));
    }
    let last = game.0.display().to_string();
    for key in [
        "New Empty Game",
        "New Game from Template",
        "Open Game",
        "Your First Game",
        "Documentation",
        "What's New",
        &last,
    ] {
        assert!(seen.iter().any(|it| it.ends_with(key)), "Tab never came to {key}: {seen:?}");
    }
}
