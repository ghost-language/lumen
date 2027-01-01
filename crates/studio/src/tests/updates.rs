//! What is seen of a new version of the app. None of this asks a server.

use super::*;
use crate::updating::State;

#[test]
fn the_button_is_only_there_when_it_can_be_used() {
    let game = Game::new("update");
    let mut window = window(Some(&game));
    assert!(window.find("update").is_none());
    assert_eq!(Command::Update.name(&window.state), "Check for Updates…");
    window.update(|app, _| app.sample_update(|version, _| State::Coming(version, 0.5)));
    settle(&mut window);
    assert!(window.find("update").is_none());

    window.update(|app, _| app.sample_update(State::Ready));
    settle(&mut window);
    assert!(window.find("update").is_some());
    assert_eq!(Command::Update.name(&window.state), "Restart to Update");
}

#[test]
fn it_looks_by_itself_only_in_an_installed_app() {
    let game = Game::new("update-alone");
    let mut window = window(Some(&game));
    window.update(|app, _| {
        app.update_alone(false);
        app.update_alone(true);
    });
    settle(&mut window);
    assert!(!window.state.updating.is_busy());
    assert!(matches!(window.state.updating.state, State::Quiet));
}

#[test]
fn closing_twice_is_closing_once() {
    let game = Game::new("update-close");
    let mut window = window(Some(&game));
    // The version that is ready is nowhere, so there is nothing to put in place.
    window.update(|app, _| app.sample_update(State::Ready));
    window.update(|app, _| app.close());
    assert!(window.state.updating.ready().is_none());
    window.update(|app, _| app.close());
}
