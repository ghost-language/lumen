//! A document is written on as it looks, and its file is the Markdown that anybody would write.

use super::*;
use crate::page_act::PageAct;
use crate::writing::field_key;

const PAGE: &str = "# Garden\n\nA cat *walks* here.\n\n- one\n- two\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n```ghost\nlet x = 1;\n```\n";

fn with(name: &str, text: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    fs::create_dir_all(game.0.join("documents")).unwrap();
    fs::write(game.0.join("documents/page.md"), text).unwrap();
    let mut window = window(Some(&game));
    window.update(|app, _| {
        let files = &app.project.as_ref().unwrap().files;
        let file = files.iter().find(|it| it.path == "documents/page.md").cloned();
        app.open_file(&file.unwrap());
    });
    settle(&mut window);
    (game, window)
}

fn words(window: &Runtime<App>) -> &str {
    window.state.page().or(window.state.text()).unwrap().text()
}

/// Which block somebody is in, and where in its words.
fn here(window: &Runtime<App>) -> (usize, usize) {
    let writing = window.state.writing().unwrap();
    let focused: Vec<usize> =
        (0..writing.rows.len()).filter(|it| writing.rows[*it].edit.focused).collect();
    assert_eq!(focused.len(), 1, "only one block has the keys");
    (focused[0], writing.rows[focused[0]].edit.focus)
}

fn key_of(window: &Runtime<App>, block: usize) -> String {
    field_key(window.state.writing().unwrap().rows[block].id)
}

fn go_to(window: &mut Runtime<App>, block: usize, at: usize) {
    window.update(|app, _| app.go_to_block(block, at));
    settle(window);
}

fn run(window: &mut Runtime<App>, act: PageAct) {
    window.update(|app, tx| Command::Page(act).run(app, tx));
    settle(window);
}

fn held(window: &mut Runtime<App>, key: Key, mods: Mods) {
    window.key(KeyEvent { key, mods });
    settle(window);
}

#[test]
fn a_page_is_written_undone_and_saved() {
    let (game, mut window) = with("written", PAGE);
    let second = key_of(&window, 1);
    press(&mut window, &second);
    assert_eq!(here(&window).0, 1);
    type_key(&mut window, Key::End);
    letters(&mut window, " It sings");
    let changed = PAGE.replace("here.", "here. It sings");
    assert_eq!(words(&window), changed);
    assert!(window.state.is_changed());
    type_key(&mut window, Key::Enter);
    letters(&mut window, "Now");
    let more = changed.replace("sings", "sings\n\nNow");
    assert_eq!(words(&window), more);
    assert_eq!(here(&window), (2, 3));
    type_key(&mut window, Key::Command('s'));
    assert_eq!(fs::read_to_string(game.0.join("documents/page.md")).unwrap(), more);
    // What was typed goes at once, then the block that was begun, and then the words before.
    let mut steps = 0;
    while words(&window) != PAGE {
        type_key(&mut window, Key::Command('z'));
        steps += 1;
        assert!(steps < 6, "{}", words(&window));
    }
    assert_eq!(here(&window).0, 1, "the caret is where something was undone");
    held(&mut window, Key::Command('z'), Mods { shift: true, ..Mods::CMD });
    assert_ne!(words(&window), PAGE);
}

#[test]
fn what_is_typed_begins_blocks() {
    let (_game, mut window) = with("begins", "");
    go_to(&mut window, 0, 0);
    letters(&mut window, "# Ideas");
    type_key(&mut window, Key::Enter);
    letters(&mut window, "- rain");
    type_key(&mut window, Key::Enter);
    letters(&mut window, "snow");
    type_key(&mut window, Key::Tab);
    assert_eq!(words(&window).trim_end(), "# Ideas\n\n- rain\n  - snow");
    held(&mut window, Key::Tab, Mods::SHIFT);
    type_key(&mut window, Key::Enter);
    type_key(&mut window, Key::Enter);
    letters(&mut window, "/quo");
    assert!(window.find("offer Quote").is_some() && window.find("offer Text").is_none());
    type_key(&mut window, Key::Enter);
    letters(&mut window, "Hm");
    assert_eq!(words(&window).trim_end(), "# Ideas\n\n- rain\n- snow\n\n> Hm");
    type_key(&mut window, Key::Enter);
    letters(&mut window, "/");
    type_key(&mut window, Key::Escape);
    assert!(window.find("offer Quote").is_none());
    letters(&mut window, "x");
    assert!(words(&window).trim_end().ends_with("/x"), "{}", words(&window));
}

#[test]
fn the_caret_goes_from_block_to_block() {
    let (_game, mut window) = with("goes", PAGE);
    go_to(&mut window, 1, 0);
    type_key(&mut window, Key::Left);
    assert_eq!(here(&window), (0, 6));
    type_key(&mut window, Key::Right);
    assert_eq!(here(&window), (1, 0));
    type_key(&mut window, Key::Down);
    assert_eq!(here(&window), (2, 0));
    type_key(&mut window, Key::Down);
    type_key(&mut window, Key::Down);
    // The table is written as its source while somebody is in it.
    assert_eq!(here(&window).0, 4);
    type_key(&mut window, Key::End);
    letters(&mut window, "x");
    assert!(words(&window).contains("| a | b |x\n"));
    type_key(&mut window, Key::Backspace);
    assert_eq!(words(&window), PAGE);
    for _ in 0..3 {
        type_key(&mut window, Key::Down);
    }
    assert_eq!(here(&window).0, 5);
    type_key(&mut window, Key::Enter);
    assert!(words(&window).contains("```ghost\n"), "{}", words(&window));
    for _ in 0..8 {
        type_key(&mut window, Key::Up);
    }
    assert_eq!(here(&window).0, 0);
}

#[test]
fn blocks_are_joined_moved_and_taken_out() {
    let (_game, mut window) = with("joined", PAGE);
    go_to(&mut window, 3, 0);
    type_key(&mut window, Key::Backspace);
    type_key(&mut window, Key::Backspace);
    assert!(words(&window).contains("- onetwo\n"), "{}", words(&window));
    type_key(&mut window, Key::Command('z'));
    type_key(&mut window, Key::Command('z'));
    assert_eq!(words(&window), PAGE);
    go_to(&mut window, 1, 5);
    held(&mut window, Key::Up, Mods { alt: true, ..Mods::default() });
    assert!(words(&window).starts_with("A cat *walks* here.\n\n# Garden\n"));
    assert_eq!(here(&window), (0, 5));
    run(&mut window, PageAct::BlockDown);
    assert_eq!(words(&window), PAGE);
    run(&mut window, PageAct::Duplicate);
    assert_eq!(words(&window).matches("walks").count(), 2);
    run(&mut window, PageAct::RemoveBlock);
    assert_eq!(words(&window), PAGE);
}

#[test]
fn words_are_made_bold_and_links() {
    let (_game, mut window) = with("bold", "A cat walks.\n");
    go_to(&mut window, 0, 2);
    for _ in 0..3 {
        held(&mut window, Key::Right, Mods::SHIFT);
    }
    type_key(&mut window, Key::Command('b'));
    assert_eq!(words(&window), "A **cat** walks.\n");
    assert!(
        window
            .state
            .writing()
            .unwrap()
            .marks()
            .iter()
            .any(|it| it.mark == studio_core::blocks::Mark::Bold)
    );
    type_key(&mut window, Key::Command('b'));
    assert_eq!(words(&window), "A cat walks.\n");
    type_key(&mut window, Key::Command('k'));
    assert!(window.state.over.is_none(), "it isn't the palette's key here");
    letters(&mut window, "cat.md");
    type_key(&mut window, Key::Enter);
    assert_eq!(words(&window), "A [cat](cat.md) walks.\n");
    // Where nobody writes, they are the app's again.
    window.update(|_, tx| tx.blur());
    settle(&mut window);
    type_key(&mut window, Key::Command('k'));
    assert!(window.state.over == Some(Over::Palette));
}

#[test]
fn tasks_are_ticked_and_what_is_pasted_becomes_blocks() {
    let (_game, mut window) = with("ticked", "- [ ] rain\n\nend\n");
    let id = window.state.writing().unwrap().rows[0].id;
    window.update(|app, _| app.tick(id));
    assert_eq!(words(&window), "- [x] rain\n\nend\n");
    go_to(&mut window, 1, 3);
    type_key(&mut window, Key::Command('v'));
    let asked = window.take_paste_requests();
    let pasted = rune::ClipboardContent::new("s\n\n## More\n\n- it");
    assert!(window.complete_paste(asked[0].id, Some(pasted)));
    settle(&mut window);
    assert_eq!(words(&window), "- [x] rain\n\nends\n\n## More\n\n- it\n");
    assert_eq!(here(&window), (3, 2), "after what was pasted");
}

#[test]
fn what_changes_elsewhere_is_seen() {
    let (game, mut window) = with("elsewhere", PAGE);
    go_to(&mut window, 1, 3);
    let id = window.state.writing().unwrap().rows[4].id;
    fs::write(game.0.join("documents/page.md"), PAGE.replace("# Garden", "# The garden")).unwrap();
    window.update(|app, _| app.read_again());
    settle(&mut window);
    let writing = window.state.writing().unwrap();
    assert_eq!(writing.blocks[0].words, "The garden");
    assert_eq!(writing.rows[4].id, id, "it is the same field as before");
    window.update(|app, tx| Command::Source.run(app, tx));
    settle(&mut window);
    assert!(window.state.writing().is_none() && window.state.text().is_some());
}
