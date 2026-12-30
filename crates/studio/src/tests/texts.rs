//! Writing in a file, as somebody with a keyboard and a mouse does it.

use super::*;
use crate::text::TextEditor;
use crate::text_act::TextAct;
use crate::view::code::CODE_FIELD;

const PLAYER: &str = "import \"lumen:canvas\";\n\nclass Player {\n  speed = 90;\n\n  draw() \
                      {\n    canvas.setColor(1, 1, 1);\n  }\n}\n\nlet player = new Player();\n";

pub fn editing(name: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    fs::write(game.0.join("main.gs"), PLAYER).unwrap();
    let mut window = window(Some(&game));
    settle(&mut window);
    (game, window)
}

pub fn text(window: &Runtime<App>) -> &TextEditor {
    window.state.text().unwrap()
}

pub fn put_caret(window: &mut Runtime<App>, after: &str) {
    window.update(|app, tx| {
        let editor = app.text_mut().unwrap();
        let at = editor.text().find(after).unwrap() + after.len();
        editor.go_to(at..at);
        tx.focus(CODE_FIELD, false);
    });
    settle(window);
}

fn run(window: &mut Runtime<App>, act: TextAct) {
    window.update(|app, tx| act.run(app, tx));
    settle(window);
}

fn type_words(window: &mut Runtime<App>, words: &str) {
    for letter in words.chars() {
        type_key(window, if letter == '\n' { Key::Enter } else { Key::Text(letter.to_string()) });
    }
    settle(window);
}

/// What is typed is written, can be undone and is saved.
#[test]
fn a_program_is_written_and_saved() {
    let (game, mut window) = editing("written");
    let file = game.0.join("main.gs");
    put_caret(&mut window, "speed = 90;");
    type_words(&mut window, "\nname = \"Ada");
    // The line begins where the one before does, and a quote is closed.
    assert!(text(&window).text().contains("speed = 90;\n  name = \"Ada\"\n"));
    let shown = window.state.tabs.shown().unwrap();
    assert!(shown.is_changed() && shown.is_kept);
    assert_eq!(fs::read_to_string(&file).unwrap(), PLAYER);

    window.update(|app, tx| Command::Save.run(app, tx));
    settle(&mut window);
    assert_eq!(fs::read_to_string(&file).unwrap(), text(&window).text());
    assert!(!window.state.tabs.shown().unwrap().is_changed());

    for _ in 0..40 {
        run(&mut window, TextAct::Undo);
    }
    assert_eq!(text(&window).text(), PLAYER);
    assert!(window.state.tabs.shown().unwrap().is_changed());
}

/// A program is put in Ghost's style when it is saved, if somebody wants that.
#[test]
fn a_program_is_formatted_as_it_is_saved() {
    let (game, mut window) = editing("formatted");
    window.state.settings.code.is_formatted = true;
    put_caret(&mut window, "new Player();");
    type_words(&mut window, "\nlet  a=1;");
    window.update(|app, tx| Command::Save.run(app, tx));
    settle(&mut window);
    let saved = fs::read_to_string(game.0.join("main.gs")).unwrap();
    assert!(saved.ends_with("\nlet a = 1;\n"), "{saved:?}");
    let editor = text(&window);
    assert_eq!(&editor.text()[..editor.caret()[1]], saved.trim_end());

    // One that isn't whole is saved as it is.
    type_words(&mut window, "\nlet  b=");
    window.update(|app, tx| Command::Save.run(app, tx));
    settle(&mut window);
    let saved = fs::read_to_string(game.0.join("main.gs")).unwrap();
    assert!(saved.contains("let  b="), "{saved:?}");
    assert!(!window.state.tabs.shown().unwrap().is_changed());
}

/// A mistake is said beside its line without anything being saved or run, and its report opens
/// under it.
#[test]
fn what_is_wrong_is_said_while_somebody_writes() {
    let (_game, mut window) = editing("problems");
    let count = |app: &App| app.text().map_or(0, |it| it.known().problems.len());
    put_caret(&mut window, "canvas.setColor(1, 1, 1);");
    type_words(&mut window, "\nthis.sped");
    wait_until(&mut window, "it is found", |app| count(app) > 0);
    // A name that is still being written is no mistake yet.
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("said 0").is_some() && window.find("open-report").is_none());
    press(&mut window, "said 0");
    settle(&mut window);
    assert!(window.find("open-report").is_some());
    window.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    settle(&mut window);
    assert!(window.find("open-report").is_none());

    // It goes once it is put right.
    put_caret(&mut window, "this.sp");
    type_words(&mut window, "e");
    put_caret(&mut window, "this.speed");
    type_words(&mut window, " = 1;");
    wait_until(&mut window, "it is right", |app| count(app) == 0);
}

#[test]
fn words_are_found_and_others_written_instead() {
    let (_game, mut window) = editing("found");
    run(&mut window, TextAct::Find);
    type_words(&mut window, "player");
    let found = |window: &Runtime<App>| {
        let found = window.state.finding.look(text(window));
        (found.at.map(|it| it + 1), found.all.len())
    };
    assert_eq!(found(&window), (Some(1), 3));
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    assert_eq!(found(&window), (Some(2), 3));
    press(&mut window, "case");
    assert_eq!(found(&window).1, 1);
    press(&mut window, "case");
    press(&mut window, "replace-too");
    press(&mut window, "replace-words");
    type_words(&mut window, "hero");
    press(&mut window, "replace-all");
    assert!(text(&window).text().contains("class hero {"));
    assert!(text(&window).text().contains("let hero = new hero();"));
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("finding").is_none());
    run(&mut window, TextAct::Undo);
    assert_eq!(text(&window).text(), PLAYER);
}

#[test]
fn a_line_is_gone_to_and_what_is_in_it_folded() {
    let (_game, mut window) = editing("folded");
    run(&mut window, TextAct::GoToLine);
    assert!(window.find("to-line").is_some());
    type_words(&mut window, "3");
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    assert!(window.find("to-line").is_none());
    assert_eq!(text(&window).known().line_of(text(&window).caret()[1]), 2);

    // Escape goes back to where it began, also if it was asked for twice.
    for line in ["6", "9"] {
        run(&mut window, TextAct::GoToLine);
        type_words(&mut window, line);
        settle(&mut window);
    }
    assert_eq!(text(&window).known().line_of(text(&window).caret()[1]), 8);
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("to-line").is_none());
    assert_eq!(text(&window).known().line_of(text(&window).caret()[1]), 2);

    run(&mut window, TextAct::Fold);
    assert!(text(&window).known().is_folded(2));
    press(&mut window, "folded 2");
    assert!(!text(&window).has_folded());
}

/// A page is shown as one, and what it is made of can be written in.
#[test]
fn the_source_of_a_page_is_written_in() {
    let (game, mut window) = editing("page");
    fs::write(game.0.join("notes.md"), "# Notes\n").unwrap();
    window.update(|app, tx| Command::ReadAgain.run(app, tx));
    settle(&mut window);
    press(&mut window, "notes.md");
    assert!(window.state.text().is_none());
    window.update(|app, tx| Command::Source.run(app, tx));
    settle(&mut window);
    put_caret(&mut window, "# Notes");
    type_words(&mut window, "\n\nHello");
    window.update(|app, tx| Command::Source.run(app, tx));
    settle(&mut window);
    assert!(window.state.text().is_none());
    window.update(|app, tx| Command::Save.run(app, tx));
    assert_eq!(fs::read_to_string(game.0.join("notes.md")).unwrap(), "# Notes\n\nHello\n");
}

/// A press in what is small goes there, and the part that is seen can be pulled.
#[test]
fn the_text_is_gone_through_in_the_minimap() {
    let game = Game::new("minimap");
    let long: String = (0..400).map(|at| format!("let name{at} = {at};\n")).collect();
    fs::write(game.0.join("main.gs"), &long).unwrap();
    let mut window = window(Some(&game));
    settle(&mut window);
    assert_eq!(top_line(&window), 0);

    let (x, middle) = window.find("minimap").unwrap();
    window.pointer_down(x, middle);
    settle(&mut window);
    let there = top_line(&window);
    assert!((60..200).contains(&there), "{there}");
    // What was pressed is held.
    window.pointer_move(x, middle + 60.0);
    settle(&mut window);
    let further = top_line(&window);
    assert!(further > there + 10, "{there}, then {further}");
    window.pointer_move(x, 5000.0);
    window.pointer_up(x, 5000.0);
    settle(&mut window);
    assert!(top_line(&window) >= 390 - 40);

    let mut settings = window.state.settings.clone();
    settings.code.has_map = false;
    window.update(|app, _| app.settings = settings);
    settle(&mut window);
    assert!(window.find("minimap").is_none());
}

fn names(window: &Runtime<App>) -> Vec<String> {
    let Some(names) = window.state.names() else { return Vec::new() };
    (0..names.found.len()).map(|it| names.meaning(it).unwrap().name.clone()).collect()
}

/// What fits is listed while it is typed, and is written with what it needs.
#[test]
fn what_could_be_written_is_suggested() {
    let (game, mut window) = editing("suggested");
    let town = "/// Where all of them live.\nexport class Town { open(gate, wide) {} }\n";
    fs::write(game.0.join("town.gs"), town).unwrap();
    window.update(|app, tx| Command::ReadAgain.run(app, tx));
    settle(&mut window);

    put_caret(&mut window, "setColor(1, 1, 1);");
    type_words(&mut window, "\nthis.");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    settle(&mut window);
    assert_eq!(names(&window), ["draw", "speed", "toString"]);
    assert!(window.find("names").is_some() && window.find("name 1").is_some());
    type_words(&mut window, "sp");
    assert_eq!(names(&window), ["speed"]);
    type_key(&mut window, Key::Tab);
    settle(&mut window);
    assert!(text(&window).text().contains("\n    this.speed\n"));
    assert!(window.find("names").is_none());

    // The one that is meant is gone to with the arrows, and Escape closes the list.
    type_words(&mut window, " = this.");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    type_key(&mut window, Key::Down);
    assert_eq!(window.state.names().unwrap().at, 1);
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("names").is_none());
    type_words(&mut window, "speed;");
    assert!(text(&window).text().contains("this.speed = this.speed;\n"));

    // One from another file comes with its import, and both are undone at once.
    let before = text(&window).text().to_owned();
    type_words(&mut window, "\nnew To");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    assert_eq!(names(&window)[0], "Town");
    settle(&mut window);
    press(&mut window, "name 0");
    settle(&mut window);
    let made = text(&window).text();
    assert!(made.starts_with("import \"lumen:canvas\";\nimport { Town } from \"town\";\n"));
    assert!(made.contains("    new Town\n"));
    run(&mut window, TextAct::Undo);
    assert!(!text(&window).text().contains("import { Town"));
    window.update(|app, _| app.text_mut().unwrap().set_text(&before));

    // Words are no code, and nobody who doesn't want it has it.
    put_caret(&mut window, "this.speed;");
    type_words(&mut window, " // this.");
    assert!(window.state.names().is_none());
    window.update(|app, _| app.settings.code.suggests = false);
    type_words(&mut window, "\nthis.");
    std::thread::sleep(std::time::Duration::from_millis(100));
    settle(&mut window);
    assert!(window.state.names().is_none());
    run(&mut window, TextAct::Suggest);
    wait_until(&mut window, "it was asked for", |app| app.names().is_some());
}

/// The list is all there under the last line too, where nothing else is, and can be pressed. A word
/// that is there already isn't suggested.
#[test]
fn what_is_suggested_on_the_last_line_is_all_there() {
    let (_game, mut window) = editing("suggested-last");
    put_caret(&mut window, "new Player();");
    type_words(&mut window, "\n\ns");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    let (last, name) = (4, names(&window)[4].clone());
    press(&mut window, &format!("name {last}"));
    assert!(window.state.names().is_none());
    let text_now = text(&window).text();
    assert!(text_now.trim_end().contains(&format!("\n\n{name}")), "{name}: {text_now}");

    window.update(|app, _| app.text_mut().unwrap().set_text(PLAYER));
    put_caret(&mut window, "new Player();");
    type_words(&mut window, "\nne");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    assert_eq!(names(&window)[0], "new");
    type_words(&mut window, "w");
    assert!(names(&window).is_empty(), "{:?}", names(&window));
}

/// What is suggested at the right edge of a page goes over what is beside it, and is never beyond
/// the window.
#[test]
fn what_is_suggested_goes_over_the_panels() {
    let (_game, mut window) = editing("suggested-over");
    let page = rect(&window, "code-room");
    let right = page[0] + page[2];
    assert!(right < 1200.0 - 100.0, "there is no side on the right: {page:?}");
    put_caret(&mut window, "new Player();");
    // As long as the page is wide, but for a few letters.
    let editor = text(&window);
    let layout = editor.layout.snapshot().unwrap();
    let letter = layout.position_for_byte(1)[0] - layout.position_for_byte(0)[0];
    let long = "a".repeat(((page[2] - 200.0) / letter) as usize - 12);
    type_words(&mut window, &format!("\nlet b = '{long}"));
    type_key(&mut window, Key::Right);
    type_words(&mut window, " + p");
    wait_until(&mut window, "there are names", |app| app.names().is_some());
    settle(&mut window);
    let list = rect(&window, "names");
    assert!(list[0] + list[2] > right, "it ends before the page does: {list:?} in {page:?}");
    assert!(list[0] + list[2] <= 1200.0 && list[1] + list[3] <= 760.0, "{list:?}");
    // What sticks out is pressed like the rest of it.
    let name = names(&window)[0].clone();
    let [x, y, wide, tall] = rect(&window, "name 0");
    let at = (x + wide - 10.0, y + tall / 2.0);
    assert!(at.0 > right);
    window.pointer_down(at.0, at.1);
    window.pointer_up(at.0, at.1);
    settle(&mut window);
    assert!(window.state.names().is_none());
    assert!(text(&window).text().contains(&format!(" + {name}")), "{}", text(&window).text());
}

/// A call says what it takes until it is left.
#[test]
fn a_call_says_what_it_takes() {
    let (_game, mut window) = editing("called");
    put_caret(&mut window, "speed = 90;");
    type_words(&mut window, "\njump(high, far) {}");
    put_caret(&mut window, "setColor(1, 1, 1);");
    type_words(&mut window, "\nthis.jump(");
    let argument = |app: &App| app.call().map(|it| it.argument);
    wait_until(&mut window, "it is known", |app| argument(app) == Some(0));
    settle(&mut window);
    assert!(window.find("call").is_some());
    assert_eq!(window.state.call().unwrap().meaning.written, "jump(high, far)");
    type_words(&mut window, "1, ");
    wait_until(&mut window, "it is the second", |app| argument(app) == Some(1));
    type_words(&mut window, "2);");
    wait_until(&mut window, "it is left", |app| app.call().is_none());
}

/// What a name is can be asked for, and gone to, and come back from.
#[test]
fn a_name_is_explained_and_gone_to() {
    let (game, mut window) = editing("explained");
    fs::write(game.0.join("town.gs"), "\n/// Where they live.\nexport class Town {}\n").unwrap();
    window.update(|app, tx| Command::ReadAgain.run(app, tx));
    put_caret(&mut window, "import \"lumen:canvas\";");
    type_words(&mut window, "\nimport { Town } from \"town\";");
    let at = text(&window).text().find("Town").unwrap() + 2;

    // Going past a name says nothing.
    window.update(|app, tx| app.point_at(Some(at), tx));
    std::thread::sleep(std::time::Duration::from_millis(700));
    settle(&mut window);
    assert!(window.state.card().is_none());
    // It is asked for with a key, and stays when that is let go.
    let held = Mods { cmd: true, ..Mods::default() };
    window.update(|app, tx| app.hold(held, tx));
    wait_until(&mut window, "it is said", |app| app.card().is_some());
    assert_eq!(window.state.leading(), Some(at - 2..at + 2));
    window.update(|app, tx| app.hold(Mods::default(), tx));
    settle(&mut window);
    assert!(window.state.card().is_some() && window.state.leading().is_none());
    assert!(window.find("made").is_some(), "it leads to where that is made");
    let meaning = window.state.card().unwrap().meaning.as_ref().unwrap();
    assert_eq!((meaning.about.as_str(), meaning.name.as_str()), ("Where they live.", "Town"));
    window.update(|app, tx| app.point_at(None, tx));
    wait_until(&mut window, "it goes", |app| app.card().is_none());

    window.update(|app, _| app.text_mut().unwrap().set_carets(&[[at, at]]));
    run(&mut window, TextAct::ToMade);
    wait_until(&mut window, "it is there", |app| app.text().unwrap().path == "town.gs");
    let [from, to] = text(&window).caret();
    assert_eq!(&text(&window).text()[from..to], "Town");
    run(&mut window, TextAct::Back);
    assert_eq!((text(&window).path.as_str(), text(&window).caret()), ("main.gs", [at, at]));
    run(&mut window, TextAct::Forth);
    assert_eq!(text(&window).path, "town.gs");
}

/// A key that begins like the one that asks isn't it.
#[test]
fn copying_asks_nothing_of_what_the_pointer_is_on() {
    let (_game, mut window) = editing("held");
    let at = text(&window).text().find("import").unwrap() + 2;
    window.update(|app, tx| app.point_at(Some(at), tx));
    window.update(|app, tx| app.hold(Mods { cmd: true, ..Mods::default() }, tx));
    let copy = KeyEvent { key: Key::Command('c'), mods: Mods { cmd: true, ..Mods::default() } };
    window.update(|app, tx| _ = app.suggest_on_key(&copy, tx));
    std::thread::sleep(std::time::Duration::from_millis(400));
    settle(&mut window);
    assert!(window.state.card().is_none());
}

/// What is wrong is said without a key.
#[test]
fn a_problem_says_what_it_is_when_the_pointer_rests_on_it() {
    let (_game, mut window) = editing("wrong");
    put_caret(&mut window, "import \"lumen:canvas\";");
    type_words(&mut window, "\nlet it = nowhere;");
    wait_until(&mut window, "it is found", |app| {
        app.text().is_some_and(|it| !it.known().problems.is_empty())
    });
    let at = text(&window).text().find("nowhere").unwrap() + 2;
    window.update(|app, tx| app.point_at(Some(at), tx));
    wait_until(&mut window, "it is said", |app| {
        app.card().is_some_and(|it| it.problem.is_some() && it.meaning.is_none())
    });
}

/// What a file declares is a list to go through.
#[test]
fn something_in_the_file_is_gone_to() {
    let (_game, mut window) = editing("listed");
    run(&mut window, TextAct::ToName);
    assert_eq!(crate::view::palette::found(&window.state, &window.state.typed.text).len(), 4);
    type_words(&mut window, "dr");
    assert_eq!(crate::view::palette::found(&window.state, &window.state.typed.text).len(), 1);
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    let [from, to] = text(&window).caret();
    assert_eq!(&text(&window).text()[from..to], "draw");
    assert!(window.state.over.is_none());
}

/// A game with its hero in a file of its own, and something that Ghost can't be sure of.
fn with_a_hero(name: &str) -> (Game, Runtime<App>, [String; 2]) {
    let game = Game::new(name);
    let main = "import { Hero } from \"hero\";\nlet ada = new Hero();\nada.speed += 1;\n\
                function slow(it) { it.speed = 1; }\n";
    let hero = "export class Hero {\n  speed = 90;\n  walk() { return this.speed; }\n}\n";
    fs::write(game.0.join("main.gs"), main).unwrap();
    fs::write(game.0.join("hero.gs"), hero).unwrap();
    let mut window = window(Some(&game));
    settle(&mut window);
    (game, window, [main.to_owned(), hero.to_owned()])
}

#[test]
fn a_name_is_changed_in_every_file_and_back() {
    let (game, mut window, [main, hero]) = with_a_hero("rename");
    let read = |file: &str| fs::read_to_string(game.0.join(file)).unwrap();
    put_caret(&mut window, "ada.spe");
    run(&mut window, TextAct::Rename);
    wait_until(&mut window, "its uses are found", |app| !app.is_renaming());
    let card = window.state.renaming_card().unwrap();
    let uses = card.found.as_ref().unwrap().as_ref().unwrap();
    assert_eq!((uses.sure.len(), uses.files(), uses.maybe.len()), (3, 2, 1));

    // The old name is selected, so what is typed takes its place.
    type_words(&mut window, "walk\n");
    wait_until(&mut window, "it is refused", |app| !app.is_renaming());
    assert!(window.state.renaming_card().unwrap().why.as_ref().unwrap().contains("already"));
    assert_eq!((read("main.gs"), read("hero.gs")), (main.clone(), hero.clone()));

    type_key(&mut window, Key::Command('a'));
    type_words(&mut window, "pace");
    press(&mut window, "rename-maybe");
    window.update(|_, tx| tx.focus(crate::renaming::NAME, false));
    settle(&mut window);
    type_words(&mut window, "\n");
    wait_until(&mut window, "it is renamed", |app| app.renaming_card().is_none());
    assert_eq!(read("main.gs"), main.replace("speed", "pace"));
    assert_eq!(read("hero.gs"), hero.replace("speed", "pace"));

    // The keys are with the program again, and one step takes back all of it.
    run(&mut window, TextAct::Undo);
    assert_eq!((read("main.gs"), read("hero.gs")), (main.clone(), hero.clone()));
    run(&mut window, TextAct::Redo);
    assert_eq!(read("hero.gs"), hero.replace("speed", "pace"));
    type_words(&mut window, "r");
    run(&mut window, TextAct::Undo);
    assert_eq!(read("hero.gs"), hero.replace("speed", "pace"), "only the letter was taken back");
}

#[test]
fn what_comes_with_lumen_keeps_its_name() {
    let (_game, mut window) = editing("rename-lumen");
    put_caret(&mut window, "canvas.setCol");
    run(&mut window, TextAct::Rename);
    wait_until(&mut window, "it is known", |app| !app.is_renaming());
    type_words(&mut window, "paint\n");
    assert_eq!(text(&window).text(), PLAYER);
    assert!(window.state.renaming_card().is_some());
    type_key(&mut window, Key::Escape);
    assert!(window.state.renaming_card().is_none());
}

#[test]
fn every_use_of_a_name_is_listed_and_leads_there() {
    let (_game, mut window, _) = with_a_hero("uses");
    put_caret(&mut window, "ada.spe");
    run(&mut window, TextAct::Uses);
    wait_until(&mut window, "they are listed", |app| app.searching.uses.is_some());
    let files = &window.state.searching.looked.files;
    let count = |path: &str| files.iter().find(|it| it.0 == path).unwrap().1.len();
    assert_eq!((count("hero.gs"), count("main.gs")), (2, 2));
    assert!(!files[1].1[1].is_sure);
    press(&mut window, "found hero.gs 1");
    assert_eq!(text(&window).path, "hero.gs");
    let [from, to] = text(&window).caret();
    assert_eq!(&text(&window).text()[from..to], "speed");
    // Searching has the panel again.
    press(&mut window, "end-uses");
    assert!(window.state.searching.uses.is_none() && window.find("search-words").is_some());
}

#[test]
fn a_color_in_the_code_is_changed_with_the_picker() {
    let (_game, mut window) = editing("swatches");
    let before = "import \"lumen:color\";\nlet sky = [color.rgb(1, 2, 3), color.white];\n";
    window.update(|app, _| app.text_mut().unwrap().set_text(before));
    settle(&mut window);
    assert_eq!(text(&window).known().swatches.len(), 2);
    let now = |window: &Runtime<App>| text(window).text().lines().nth(1).unwrap().to_owned();

    press(&mut window, "swatch 0");
    settle(&mut window);
    window.update(|app, _| app.pick(rune_kit::Hsv::from_srgb8([0, 0, 200]), 255));
    window.update(|app, _| app.pick(rune_kit::Hsv::from_srgb8([0, 0, 255]), 128));
    settle(&mut window);
    assert_eq!(now(&window), "let sky = [color.rgb(0, 0, 255, 0.5), color.white];");
    // The figures can be typed as well.
    type_key(&mut window, Key::Command('a'));
    type_words(&mut window, "#ff8800");
    assert_eq!(now(&window), "let sky = [color.rgb(255, 136, 0), color.white];");
    type_key(&mut window, Key::Enter);
    assert!(window.state.picking_now().is_none());
    // All that was tried is one step.
    run(&mut window, TextAct::Undo);
    assert_eq!(text(&window).text(), before);

    // One with a name is written with its figures.
    press(&mut window, "swatch 1");
    window.update(|app, _| app.pick(rune_kit::Hsv::from_srgb8([255, 0, 0]), 255));
    settle(&mut window);
    assert_eq!(now(&window), "let sky = [color.rgb(1, 2, 3), color.hex(\"#ff0000\")];");
    assert!(window.state.picking_now().is_some());
    press(&mut window, "swatch 1");
    assert!(window.state.picking_now().is_none(), "it closes it too");
    // Writing somewhere closes it.
    press(&mut window, "swatch 0");
    put_caret(&mut window, "let ");
    assert!(window.state.picking_now().is_none());
}

/// An import is written as soon as it is certain that a name needs it.
#[test]
fn an_import_is_added_while_somebody_types() {
    let (_game, mut window) = editing("imported");
    put_caret(&mut window, "setColor(1, 1, 1);");
    type_words(&mut window, "\nkeyboard.");
    let has = |app: &App, words: &str| app.text().unwrap().text().contains(words);
    wait_until(&mut window, "it is there", |app| has(app, "import \"lumen:keyboard\";"));
    assert!(
        text(&window).text().starts_with("import \"lumen:canvas\";\nimport \"lumen:keyboard\"")
    );
    wait_until(&mut window, "its names are listed", |app| app.names().is_some());
    type_words(&mut window, "isDo");
    assert_eq!(names(&window)[0], "isDown");
    type_key(&mut window, Key::Tab);
    settle(&mut window);
    assert!(text(&window).text().contains("    keyboard.isDown()\n"));

    // Nothing is written by itself for somebody who doesn't want that.
    window.update(|app, _| app.settings.code.adds_imports = false);
    put_caret(&mut window, "speed = 90;");
    type_words(&mut window, "\nother = mouse.");
    wait_until(&mut window, "it was asked", |app| {
        !app.names().is_none_or(|it| it.found.is_empty())
    });
    assert!(!text(&window).text().contains("lumen:mouse"));
}

/// What is wrong is put right from a menu at the caret, or from its report.
#[test]
fn a_problem_is_fixed_at_once() {
    let (_game, mut window) = editing("fixed");
    put_caret(&mut window, "setColor(1, 1, 1);");
    type_words(&mut window, "\nlet place = mouse;\nconsole.log(place);\nthis.sped = 3;");
    let problems = |app: &App| app.text().unwrap().known().problems.len();
    wait_until(&mut window, "both are found", |app| problems(app) == 2);
    put_caret(&mut window, "let place = mo");
    run(&mut window, TextAct::Fix);
    wait_until(&mut window, "the menu is open", |app| app.fix_menu().is_some());
    settle(&mut window);
    assert!(window.find("fixes").is_some());
    type_key(&mut window, Key::Escape);
    settle(&mut window);
    assert!(window.find("fixes").is_none());
    run(&mut window, TextAct::Fix);
    settle(&mut window);
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    assert!(text(&window).text().contains("import \"lumen:mouse\";\n"));

    wait_until(&mut window, "one is left", |app| problems(app) == 1);
    run(&mut window, TextAct::NextProblem);
    wait_until(&mut window, "it is known what helps", |app| {
        let at = app.text().unwrap().known().problems[0].range.start;
        !app.fixes_of(at).is_empty()
    });
    settle(&mut window);
    press(&mut window, "fix 0");
    settle(&mut window);
    assert!(text(&window).text().contains("this.speed = 3;"));
    wait_until(&mut window, "nothing is wrong", |app| problems(app) == 0);
}

/// New files are indented as the settings say, and others stay as they are.
#[test]
fn how_a_file_is_indented_can_be_chosen() {
    let (game, mut window) = editing("indented");
    fs::write(game.0.join("new.gs"), "").unwrap();
    fs::write(game.0.join("wide.gs"), "function a() {\n    return 1;\n}\n").unwrap();
    window.update(|app, tx| Command::ReadAgain.run(app, tx));
    settle(&mut window);
    let open = |window: &mut Runtime<App>, path: &str| {
        let files = &window.state.project.as_ref().unwrap().files;
        let file = files.iter().find(|it| it.path == path).unwrap().clone();
        window.update(|app, _| app.open_file(&file));
        settle(window);
        window.update(|_, tx| tx.focus(CODE_FIELD, false));
        settle(window);
    };
    open(&mut window, "new.gs");
    type_words(&mut window, "function a() {\nb();");
    assert!(text(&window).text().starts_with("function a() {\n  b();"));
    assert!(window.find("indentation").is_some());
    open(&mut window, "wide.gs");
    put_caret(&mut window, "return 1;");
    type_words(&mut window, "\nif (b) {\nc();");
    assert!(text(&window).text().contains("\n    if (b) {\n        c();"));
    run(&mut window, TextAct::ToSpaces);
    assert!(text(&window).text().contains("\n  if (b) {\n    c();"));
    run(&mut window, TextAct::ToTabs);
    assert!(text(&window).text().contains("\n\tif (b) {\n\t\tc();"));
}

/// Files are saved by themselves for somebody who wants that.
#[test]
fn what_is_written_is_saved_after_a_moment() {
    let (game, mut window) = editing("saved-alone");
    window.update(|app, _| app.settings.is_saving = true);
    put_caret(&mut window, "speed = 90;");
    type_words(&mut window, " // it");
    assert_eq!(fs::read_to_string(game.0.join("main.gs")).unwrap(), PLAYER);
    wait_until(&mut window, "it is saved", |app| !app.is_changed());
    let saved = fs::read_to_string(game.0.join("main.gs")).unwrap();
    assert!(saved.contains("speed = 90; // it\n"));
}

#[test]
fn keys_mean_in_code_what_they_mean_in_every_text_on_a_mac() {
    let game = Game::new("mac-keys");
    fs::write(game.0.join("far.gs"), format!("let far = 1;\n{}far = 2;\n", "\n".repeat(400)))
        .unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "far.gs");
    window.update(|app, _| app.text_mut().unwrap().set_carets(&[[4, 7]]));
    settle(&mut window);

    // ⌘E looks for what is selected, without the bar, and ⌘G goes on from there.
    type_key(&mut window, Key::Command('e'));
    assert_eq!(window.state.finding.search.words, "far");
    assert!(!window.state.finding.is_open);
    window.update(|app, tx| TextAct::Next.run(app, tx));
    settle(&mut window);
    let at = window.state.text().unwrap().caret()[1];
    assert!(at > 400, "{at}");

    // ⌘J comes back to it, wherever somebody has scrolled to. It opens no panel.
    let was = window.state.is_open(studio_core::Dock::Bottom);
    type_key(&mut window, Key::Command('j'));
    assert_eq!(window.state.is_open(studio_core::Dock::Bottom), was);
    let mods = Mods { cmd: true, shift: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command('y'), mods });
    settle(&mut window);
    assert_ne!(window.state.is_open(studio_core::Dock::Bottom), was);

    // The old names still find what was called so.
    let known = |it: TextAct| crate::commands::Command::Text(it).known_as();
    assert_eq!(known(TextAct::Suggest), "Trigger Suggest");
}
