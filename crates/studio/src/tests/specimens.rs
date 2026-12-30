//! The page of a font, as somebody uses it who looks for one.

use super::*;
use crate::specimen::FontView;
use crate::view::specimen::WORDS;

fn open_font(name: &str) -> (Game, Runtime<App>) {
    let game = Game::new(name);
    fs::write(game.0.join("resources/silver.ttf"), lumen::text::SILVER).unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/silver.ttf");
    assert_eq!(opened(&window), "resources/silver.ttf");
    (game, window)
}

fn font(window: &Runtime<App>) -> &FontView {
    window.state.font().unwrap()
}

#[test]
fn a_font_is_tried_with_a_text_at_several_sizes() {
    let (_game, mut window) = open_font("fonts-tried");
    assert_eq!((font(&window).size, font(&window).is_smooth), (38, false));
    press(&mut window, "font size 19");
    assert_eq!(font(&window).size, 19);
    press(&mut window, "font-larger");
    assert_eq!(font(&window).size, 38);
    press(&mut window, "font-smooth");
    assert!(font(&window).is_smooth);

    // What is typed is written, and no key of the page is taken for one of the text.
    press(&mut window, WORDS);
    letters(&mut window, "Hi-");
    assert_eq!(window.state.specimen.words(), "Hi-");
    assert_eq!(font(&window).size, 38);
    type_key(&mut window, Key::Escape);
    type_key(&mut window, Key::Text("-".to_owned()));
    assert_eq!(font(&window).size, 19);
}

#[test]
fn a_character_is_chosen_with_the_mouse_or_the_arrows() {
    let (_game, mut window) = open_font("fonts-chosen");
    assert_eq!(font(&window).chosen, Some('A'));
    // The arrows are those of the list of files until something here was pressed.
    press(&mut window, "character 21");
    assert_eq!(font(&window).chosen, Some('!'));
    type_key(&mut window, Key::Right);
    assert_eq!(font(&window).chosen, Some('"'));
    let across = font(&window).columns.get() as u32;
    assert!(across > 4);
    type_key(&mut window, Key::Down);
    assert_eq!(font(&window).chosen, char::from_u32('"' as u32 + across));
    press(&mut window, "copy-font");
    assert_eq!(window.state.example.0, "new Font(\"resources/silver.ttf\", 38)");
}

#[test]
fn what_is_no_font_says_so() {
    let game = Game::new("fonts-broken");
    fs::write(game.0.join("resources/broken.ttf"), "no font").unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/broken.ttf");
    let content = &window.state.opened().unwrap().content;
    assert!(matches!(content, Content::Nothing(why) if why.starts_with("can't read this file: ")));
}
