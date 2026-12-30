//! Makes and draws a font of pixels in a window.

use lumen::pixel_font::{Glyph, file};

use super::*;
use crate::font_act::FontAct;
use crate::pixel_fonts::{First, FontEditor};
use crate::view::specimen::WORDS;

fn editor(window: &Runtime<App>) -> &FontEditor {
    window.state.pixel_font().expect("a font is seen")
}

fn glyph(window: &Runtime<App>, it: char) -> &Glyph {
    &editor(window).font().glyphs[&it]
}

fn command(window: &mut Runtime<App>, key: char, shift: bool) {
    let mods = Mods { shift, cmd: true, ..Mods::default() };
    window.key(KeyEvent { key: Key::Command(key), mods });
    settle(window);
}

fn act(window: &mut Runtime<App>, act: FontAct) {
    window.update(move |app, tx| act.run(app, tx));
    settle(window);
}

/// Makes one through the dialog.
fn made(game: &Game, first: First) -> Runtime<App> {
    let mut window = window_with(Settings::default(), None, Some(game));
    window.update(|app, tx| Command::NewFont.run(app, tx));
    settle(&mut window);
    press(&mut window, first.name());
    window.update(|_, tx| tx.focus("typed", false));
    settle(&mut window);
    letters(&mut window, "hero");
    press(&mut window, "Create");
    assert_eq!(opened(&window), "resources/hero.font");
    window
}

/// Pulls from a pixel of the character to others.
fn draw(window: &mut Runtime<App>, places: &[[i32; 2]]) {
    let [left, top, _, tall] = rect(window, "font-picture");
    let zoom = tall / editor(window).font().height() as f32;
    let at = |[x, y]: [i32; 2]| (left + (x as f32 + 0.5) * zoom, top + (y as f32 + 0.5) * zoom);
    let (x, y) = at(places[0]);
    window.pointer_down(x, y);
    window.frame(1.0 / 60.0);
    for it in places {
        let (x, y) = at(*it);
        window.pointer_move(x, y);
        window.frame(1.0 / 60.0);
    }
    let (x, y) = at(places[places.len() - 1]);
    window.pointer_up(x, y);
    settle(window);
}

#[test]
fn a_font_is_drawn_and_saved() {
    let game = Game::new("pixel-font-drawn");
    let mut window = made(&game, First::Small);
    assert!(editor(&window).font().glyphs.is_empty() && !window.state.is_changed());
    assert_eq!(editor(&window).chosen, 'A');

    // A line down, one across, and what is outside of the width makes it wider.
    draw(&mut window, &[[0, 0], [0, 5]]);
    draw(&mut window, &[[1, 5], [5, 5]]);
    let rows = ["#.....", "#.....", "#.....", "#.....", "#.....", "######", "......", "......"];
    assert_eq!(*glyph(&window, 'A'), Glyph::of(&rows));
    // It takes away if it begins on a pixel.
    draw(&mut window, &[[5, 5], [4, 5]]);
    assert!(!glyph(&window, 'A').get([4, 5]) && glyph(&window, 'A').get([3, 5]));
    command(&mut window, 'z', false);
    assert!(glyph(&window, 'A').get([4, 5]), "each pull is one step");
    command(&mut window, 'z', true);
    act(&mut window, FontAct::Fit);
    assert_eq!(glyph(&window, 'A').width, 4);

    // A character that is typed is the next one. The other tools draw as well.
    letters(&mut window, "b");
    assert_eq!(editor(&window).chosen, 'b');
    press(&mut window, "font-rectangle");
    draw(&mut window, &[[0, 1], [2, 3]]);
    let rows = ["....", "###.", "#.#.", "###.", "....", "....", "....", "...."];
    assert_eq!(*glyph(&window, 'b'), Glyph::of(&rows));
    press(&mut window, "font-move");
    draw(&mut window, &[[0, 1], [1, 3]]);
    assert!(glyph(&window, 'b').get([1, 3]) && !glyph(&window, 'b').get([0, 1]));
    let keys = |key| KeyEvent { key, mods: Mods { shift: true, ..Mods::default() } };
    window.key(keys(Key::Up));
    settle(&mut window);
    assert!(glyph(&window, 'b').get([1, 2]));

    command(&mut window, 's', false);
    assert!(!window.state.is_changed());
    let kept = fs::read(game.0.join("resources/hero.font")).unwrap();
    assert_eq!(file::read(&kept).unwrap(), *editor(&window).font());
}

#[test]
fn a_character_is_copied_cleared_and_deleted() {
    let game = Game::new("pixel-font-copied");
    let mut window = made(&game, First::Silver);
    let e = glyph(&window, 'e').clone();
    letters(&mut window, "e");
    command(&mut window, 'c', false);
    letters(&mut window, "é");
    command(&mut window, 'v', false);
    assert_eq!(*glyph(&window, 'é'), e);
    type_key(&mut window, Key::Backspace);
    assert!(glyph(&window, 'é').is_blank());
    act(&mut window, FontAct::Remove);
    assert!(editor(&window).glyph().is_none());
    command(&mut window, 'z', false);
    assert!(editor(&window).glyph().is_some());

    // The arrows go through the list, and what is typed as a text is no character to go to.
    letters(&mut window, "A");
    type_key(&mut window, Key::Right);
    assert_eq!(editor(&window).chosen, 'B');
    press(&mut window, WORDS);
    letters(&mut window, "Hi");
    assert_eq!((window.state.specimen.words(), editor(&window).chosen), ("Hi", 'B'));
}

#[test]
fn its_width_and_kerning_are_changed() {
    let game = Game::new("pixel-font-width");
    let mut window = made(&game, First::Small);
    draw(&mut window, &[[1, 1]]);
    let width = glyph(&window, 'A').width;
    let [x, y, wide, tall] = rect(&window, "font-width");
    let zoom = rect(&window, "font-picture")[3] / 8.0;
    let from = (x + wide / 2.0, y + tall / 2.0);
    window.pointer_down(from.0, from.1);
    window.pointer_move(from.0 + zoom, from.1);
    window.frame(1.0 / 60.0);
    window.pointer_move(from.0 + zoom * 2.0, from.1);
    window.frame(1.0 / 60.0);
    window.pointer_up(from.0 + zoom * 2.0, from.1);
    settle(&mut window);
    assert_eq!(glyph(&window, 'A').width, width + 2);
    command(&mut window, 'z', false);
    assert_eq!(glyph(&window, 'A').width, width);

    press(&mut window, "add-kerning");
    letters(&mut window, "V");
    type_key(&mut window, Key::Enter);
    settle(&mut window);
    press(&mut window, "closer 56");
    assert_eq!(editor(&window).font().kerning[&('A', 'V')], -2);
    press(&mut window, "remove-pair 56");
    assert!(editor(&window).font().kerning.is_empty());
}

#[test]
fn all_kerning_is_deleted_in_one_step() {
    let game = Game::new("pixel-font-kerning");
    let mut window = made(&game, First::Silver);
    assert!(!FontAct::DeleteKerning.can(&window.state), "there is none yet");
    press(&mut window, "delete-kerning");
    assert!(!window.state.is_changed() && window.state.art.said.is_none());

    // It is about the pairs of every character, not only of the one that is seen.
    window.update(|app, _| {
        app.change_font(|it| {
            let pairs = [(('A', 'V'), -2), (('A', 'T'), -1), (('T', 'o'), -2)];
            it.edit("Kerning", |font| font.kerning.extend(pairs));
        });
    });
    settle(&mut window);
    let before = editor(&window).font().clone();
    press(&mut window, "delete-kerning");
    assert_eq!(editor(&window).font().kerning.len(), 0);
    assert_eq!(editor(&window).font().glyphs, before.glyphs);
    assert_eq!(window.state.art.said.as_deref(), Some("Deleted 3 kerning pairs."));
    let undo = Command::Font(FontAct::Undo).step(&window.state);
    assert_eq!(undo.as_deref(), Some("Undo Delete All Kerning"));

    // One step brings back all of them, and what was said is no longer so.
    command(&mut window, 'z', false);
    assert_eq!(*editor(&window).font(), before);
    assert!(window.state.art.said.is_none());
    command(&mut window, 'z', true);
    assert!(editor(&window).font().kerning.is_empty());
}

#[test]
fn it_is_written_as_a_truetype_unless_that_is_of_somebody_else() {
    let game = Game::new("pixel-font-export");
    let mut window = made(&game, First::Silver);
    let place = game.0.join("resources/hero.ttf");
    act(&mut window, FontAct::Export);
    assert_eq!(window.state.art.said.as_deref(), Some("Exported `resources/hero.ttf`."));
    let font = lumen::glyphs::Face::new(fs::read(&place).unwrap().into(), 21.0).unwrap();
    assert_eq!((font.about().family.as_str(), font.pixel_size()), ("hero", Some(21)));
    act(&mut window, FontAct::Export);
    assert!(window.state.art.note.is_none(), "its own is written over");
    fs::write(&place, lumen::text::SILVER).unwrap();
    act(&mut window, FontAct::Export);
    let why = "can't write `resources/hero.ttf`: another font already uses that name";
    assert_eq!(window.state.art.note.as_deref(), Some(why));
    assert_eq!(fs::read(&place).unwrap(), lumen::text::SILVER);
}

#[test]
fn a_font_that_is_read_becomes_one_to_draw_on() {
    let game = Game::new("pixel-font-converted");
    fs::write(game.0.join("resources/silver.ttf"), lumen::text::SILVER).unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/silver.ttf");
    press(&mut window, "convert-font");
    assert_eq!(opened(&window), "resources/silver.font");
    let font = editor(&window).font();
    assert_eq!((font.name.as_str(), font.height()), ("Silver", 21));
    assert!(font.glyphs.len() > 500 && font.glyphs.keys().all(|it| *it < '\u{3000}'));
    let said = window.state.art.said.clone().unwrap();
    assert!(said.starts_with("Copied ") && said.ends_with(" of 13581 characters."), "{said}");
}

#[test]
fn the_other_button_only_takes_away() {
    let mut editor = FontEditor::new(First::Small.font("a"));
    editor.press([1, 1], false);
    editor.pull([3, 1]);
    editor.let_go();
    editor.press([0, 1], true);
    editor.pull([2, 1]);
    editor.let_go();
    let glyph = editor.glyph().unwrap();
    assert_eq!([0, 1, 2, 3].map(|x| glyph.get([x, 1])), [false, false, false, true]);
    // A press beside everything changes nothing.
    let before = editor.document.revision();
    editor.press([-4, -4], false);
    editor.let_go();
    assert_eq!(editor.document.revision(), before);
}
