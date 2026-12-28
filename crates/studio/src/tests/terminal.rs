//! The terminal, with a real shell in it. It is the plainest one there is.

use super::*;
use crate::terminal::TERMINAL;

/// A window with a game, whose shell is there and has the keys.
fn shell(name: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    let mut window = window(Some(&game));
    hold(&mut window, Key::Text("`".to_owned()), Mods { ctrl: true, ..Mods::default() });
    wait_until(&mut window, "the shell is there", |app| !said(app).is_empty());
    (game, window)
}

fn hold(window: &mut Runtime<App>, key: Key, mods: Mods) {
    window.key(KeyEvent { key, mods });
    settle(window);
}

fn said(app: &App) -> String {
    app.terminal.screen.text()
}

/// Types a line, and waits until something is on the screen.
fn run(window: &mut Runtime<App>, line: &str, until: &str) {
    letters(window, line);
    type_key(window, Key::Enter);
    wait_until(window, until, |app| said(app).lines().any(|it| it.trim() == until));
}

#[test]
fn a_shell_runs_in_the_folder_of_the_game() {
    let (game, mut window) = shell("shell");
    assert!(window.state.is_in_sight(Panel::Terminal) && window.state.terminal.has_keys);
    let folder = game.0.file_name().unwrap().to_string_lossy().into_owned();
    run(&mut window, "basename \"$PWD\"", &folder);
    // Tab and Escape are the shell's, and what is open hasn't heard of any of it.
    type_key(&mut window, Key::Tab);
    assert!(window.state.terminal.has_keys);
    assert!(!window.state.tabs.all()[0].is_changed());
    // What a program makes is in the list of files soon.
    letters(&mut window, "touch made-there.gs");
    type_key(&mut window, Key::Enter);
    wait_until(&mut window, "the file is listed", |app| {
        let project = app.project.as_ref().unwrap();
        project.files.iter().any(|it| it.path == "made-there.gs")
    });
}

#[test]
fn its_key_shows_it_and_hides_it() {
    let (_game, mut window) = shell("shell-key");
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    run(&mut window, "echo stays; x=here", "stays");
    hold(&mut window, Key::Text("`".to_owned()), ctrl);
    assert!(!window.state.is_in_sight(Panel::Terminal) && !window.state.terminal.has_keys);
    hold(&mut window, Key::Text("`".to_owned()), ctrl);
    assert!(window.state.is_in_sight(Panel::Terminal) && window.state.terminal.has_keys);
    // It is the same shell.
    run(&mut window, "echo $x", "here");
    // Something else has the keys, so it is only gone to.
    press(&mut window, "code");
    assert!(!window.state.terminal.has_keys);
    hold(&mut window, Key::Text("`".to_owned()), ctrl);
    assert!(window.state.is_in_sight(Panel::Terminal) && window.state.terminal.has_keys);
}

#[test]
fn a_shell_that_ends_can_be_started_again() {
    let (_game, mut window) = shell("shell-ends");
    letters(&mut window, "exit");
    type_key(&mut window, Key::Enter);
    wait_until(&mut window, "it has ended", |app| app.terminal.has_ended);
    assert!(window.find("terminal-notice").is_some());
    // Nothing but Enter does anything now.
    letters(&mut window, "x");
    assert!(window.state.terminal.has_ended);
    type_key(&mut window, Key::Enter);
    wait_until(&mut window, "there is another", |app| app.terminal.is_running());
    run(&mut window, "echo again", "again");
    // Another game has another one, as soon as somebody looks.
    let other = Game::new("shell-other");
    window.update(|app, _| app.open_project(&other.0));
    settle(&mut window);
    assert!(!window.state.terminal.is_there() && !window.state.terminal.has_keys);
    hold(&mut window, Key::Text("`".to_owned()), Mods { ctrl: true, ..Mods::default() });
    let folder = other.0.file_name().unwrap().to_string_lossy().into_owned();
    wait_until(&mut window, "it is there", |app| app.terminal.is_running());
    run(&mut window, "basename \"$PWD\"", &folder);
}

#[test]
fn what_is_dragged_over_is_selected_and_files_are_opened() {
    let (_game, mut window) = shell("shell-drag");
    run(&mut window, "clear; echo; echo main.gs:2", "main.gs:2");
    let line = said(&window.state).lines().position(|it| it.trim() == "main.gs:2").unwrap();
    let [x, y, ..] = rect(&window, "terminal-letters");
    let look = crate::theme::Look::of(window.state.theme.get().is_dark);
    let [wide, tall] = crate::terminal::letter_of(&look);
    let at = |column: f32| (x + column * wide, y + (line as f32 + 0.5) * tall);
    let (from, to) = (at(0.1), at(6.9));
    drag_to(&mut window, from, to);
    let chosen = window.state.terminal.screen.rows[line].chosen.clone();
    assert_eq!(chosen, Some(0..7));
    // Typing leaves it.
    letters(&mut window, "x");
    assert!(!window.state.terminal.has_chosen());

    window.update(|app, tx| app.open_word("(resources/hero.png)", tx));
    assert_eq!(opened(&window), "resources/hero.png");
    window.update(|app, tx| app.open_word("main.gs:2:", tx));
    settle(&mut window);
    assert_eq!(opened(&window), "main.gs");
    let editor = window.state.text().unwrap();
    assert_eq!(editor.caret()[1], editor.line_start(1));
}

#[test]
fn it_is_as_large_as_its_panel() {
    let (_game, mut window) = shell("shell-size");
    let columns = window.state.terminal.screen.columns;
    let rows = window.state.terminal.screen.rows.len();
    let size = format!("{rows} {columns}");
    run(&mut window, "stty size", &size);
    window.update(|app, _| app.output += 100.0);
    wait_until(&mut window, "it is larger", |app| app.terminal.screen.rows.len() > rows);
    assert!(window.find(TERMINAL).is_some());
}

#[test]
fn its_menu_leaves_everything_where_it_is() {
    let (_game, mut window) = shell("shell-menu");
    run(&mut window, "echo one", "one");
    let before = rect(&window, "terminal-letters");
    let [x, y, ..] = before;
    window.secondary_down(x + 40.0, y + 10.0);
    window.secondary_up(x + 40.0, y + 10.0);
    settle(&mut window);
    assert!(window.state.terminal.menu.is_some());
    assert_eq!(rect(&window, "terminal-letters"), before);
    let [x, y, wide, tall] = window.find_by_role("menuitem", "Select All").unwrap().rect;
    let (x, y) = (x + wide / 2.0, y + tall / 2.0);
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    settle(&mut window);
    assert!(window.state.terminal.menu.is_none());
    assert!(window.state.terminal.has_chosen() && window.state.terminal.has_keys);
}
