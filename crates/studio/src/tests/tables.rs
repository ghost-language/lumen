//! Data is read and changed as a table, and its file stays as it was otherwise.

use rune_kit::CellCoord;

use super::*;
use crate::page_act::PageAct;

const FOES: &str = "name,health,says\nsnail,3,\"Slow, but sure\"\ncrow,5,\nowl,8,Who\n";

fn with(name: &str, file: &str, text: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    fs::create_dir_all(game.0.join("data")).unwrap();
    fs::write(game.0.join("data").join(file), text).unwrap();
    let mut window = window(Some(&game));
    let path = format!("data/{file}");
    window.update(|app, _| {
        let file = app.project.as_ref().unwrap().files.iter().find(|it| it.path == path).cloned();
        app.open_file(&file.unwrap());
    });
    settle(&mut window);
    (game, window)
}

fn words(window: &Runtime<App>) -> &str {
    window.state.page().or(window.state.text()).unwrap().text()
}

fn cell(window: &Runtime<App>) -> (usize, usize) {
    let (from, _) = window.state.page().unwrap().chosen_cells().unwrap();
    (from.row, from.col)
}

fn run(window: &mut Runtime<App>, act: PageAct) {
    window.update(|app, tx| Command::Page(act).run(app, tx));
    settle(window);
}

#[test]
fn a_cell_is_typed_into_undone_and_saved() {
    let (game, mut window) = with("cells", "foes.csv", FOES);
    assert!(window.state.page().unwrap().table().is_some());
    press(&mut window, "cell 1 1");
    assert_eq!(cell(&window), (1, 1));
    letters(&mut window, "12");
    assert!(window.state.is_changed(), "what is typed can be saved already");
    type_key(&mut window, Key::Enter);
    let changed = FOES.replace("crow,5", "crow,12");
    assert_eq!(words(&window), changed);
    assert_eq!(cell(&window), (2, 1));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(words(&window), FOES);
    window.key(KeyEvent { key: Key::Command('z'), mods: Mods { shift: true, ..Mods::CMD } });
    settle(&mut window);
    assert_eq!(words(&window), changed);

    // What is still being typed is saved too.
    press(&mut window, "cell 0 2");
    letters(&mut window, "Hm, \"no\"");
    type_key(&mut window, Key::Command('s'));
    let changed = changed.replace("Slow, but sure", "Hm, \"\"no\"\"");
    assert_eq!(fs::read_to_string(game.0.join("data/foes.csv")).unwrap(), changed);
    assert!(!window.state.is_changed());
}

#[test]
fn cells_are_pasted_and_cleared() {
    let (_game, mut window) = with("pasted", "foes.csv", FOES);
    press(&mut window, "cell 0 0");
    window.key(KeyEvent { key: Key::Right, mods: Mods::SHIFT });
    window.key(KeyEvent { key: Key::Down, mods: Mods::SHIFT });
    settle(&mut window);
    type_key(&mut window, Key::Command('c'));
    let copied = window.take_copy_request().unwrap();
    assert_eq!(copied.content().text(), "snail\t3\ncrow\t5");
    type_key(&mut window, Key::Delete);
    assert_eq!(words(&window), "name,health,says\n,,\"Slow, but sure\"\n,,\nowl,8,Who\n");
    type_key(&mut window, Key::Command('z'));
    assert_eq!(words(&window), FOES);
    press(&mut window, "cell 1 1");
    type_key(&mut window, Key::Command('v'));
    let asked = window.take_clipboard_read_requests();
    let pasted = rune::ClipboardContent::new("6\tCaw\n9\tHoo, hoo");
    assert!(window.complete_clipboard_read(asked[0].id, pasted));
    settle(&mut window);
    let changed = FOES.replace("crow,5,", "crow,6,Caw").replace("owl,8,Who", "owl,9,\"Hoo, hoo\"");
    assert_eq!(words(&window), changed);
}

#[test]
fn rows_and_columns_come_and_go() {
    let (_game, mut window) = with("rows", "foes.csv", FOES);
    press(&mut window, "cell 0 0");
    window.key(KeyEvent { key: Key::Enter, mods: Mods::CMD });
    settle(&mut window);
    assert_eq!(cell(&window), (1, 0));
    letters(&mut window, "bat");
    type_key(&mut window, Key::Enter);
    assert!(words(&window).contains("sure\"\nbat,,\ncrow"));
    press(&mut window, "cell 1 0");
    run(&mut window, PageAct::RemoveRow);
    assert_eq!(words(&window), FOES);

    press(&mut window, "cell 0 1");
    run(&mut window, PageAct::AddColumn);
    assert_eq!(cell(&window), (0, 2));
    let first = words(&window).lines().next().unwrap().to_owned();
    assert!(first.starts_with("name,health,") && first.ends_with(",says"), "{first}");
    window.update(|app, _| app.name_column(2, "health"));
    assert!(window.state.art.note.is_some(), "there is one of that name");
    window.update(|app, _| app.name_column(2, "speed"));
    assert_eq!(window.state.art.note, None);
    assert!(words(&window).starts_with("name,health,speed,says\n"));
    run(&mut window, PageAct::RemoveColumn);
    assert_eq!(words(&window), FOES);
}

#[test]
fn json_keeps_its_kinds_and_is_shown_as_it_is_written() {
    let text = "[\n  { \"name\": \"snail\", \"health\": 3 },\n  { \"name\": \"crow\", \"health\": 5 }\n]\n";
    let (_game, mut window) = with("json", "foes.json", text);
    press(&mut window, "cell 1 1");
    letters(&mut window, "7");
    type_key(&mut window, Key::Enter);
    assert_eq!(words(&window), text.replace("5 }", "7 }"));
    window.update(|app, tx| Command::Source.run(app, tx));
    settle(&mut window);
    assert!(window.state.page().is_none() && window.state.text().is_some());
    // What can't be read isn't a table, until it can be again.
    window.update(|app, _| {
        app.text_mut().unwrap().set_text("[ { ");
        app.show_source(false);
    });
    assert!(window.state.page().is_none() && window.state.text().is_some());
}

#[test]
fn what_is_looked_for_is_found_in_the_source() {
    let (_game, mut window) = with("looked-for", "foes.csv", FOES);
    press(&mut window, "cell 0 0");
    type_key(&mut window, Key::Command('f'));
    assert!(window.state.is_source() && window.state.finding.is_open);
}

#[test]
fn new_data_is_a_table_with_a_column() {
    for file in ["new.json", "new.csv"] {
        let (_, text) = studio_core::resources::template("data", file).unwrap();
        let (_game, mut window) = with(&format!("new-{file}"), file, &text);
        assert_eq!(window.state.page().unwrap().table().unwrap().columns, ["name"]);
        run(&mut window, PageAct::AddRow);
        let at = CellCoord::new(window.state.page().unwrap().table().unwrap().len() - 1, 0);
        assert_eq!(cell(&window), (at.row, at.col));
    }
}
