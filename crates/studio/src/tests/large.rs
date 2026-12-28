//! Texts that are much longer than what somebody writes, such as the data that a program learns from.

use super::texts::text;
use super::*;
use crate::view::code::CODE_FIELD;

/// Stories, each a line of some hundred letters, as long as that in all.
fn stories(long: usize) -> String {
    let words = "Once upon a time there was a little girl named Lily who loved to play outside in the \
                 park with her red ball ";
    let mut all = String::with_capacity(long + 1000);
    let mut at = 0;
    while all.len() < long {
        let from = at * 7 % 50;
        all.push_str(&format!("{at} {}{}\n", &words[from..], words.repeat(at % 5)));
        if at % 4 == 3 {
            all.push_str("<|endoftext|>\n");
        }
        at += 1;
    }
    all
}

/// A text of some megabytes is one like any other.
#[test]
fn a_large_text_is_opened_and_written() {
    let game = Game::new("large");
    let file = game.0.join("stories.txt");
    let all = stories(6_000_000);
    fs::write(&file, &all).unwrap();
    let mut window = window(Some(&game));
    window.update(|app, _| app.open_and_keep("stories.txt"));
    settle(&mut window);
    assert_eq!(text(&window).text().len(), all.len());
    window.update(|app, tx| {
        let editor = app.text_mut().unwrap();
        let end = editor.text().len();
        editor.go_to(end..end);
        app.follow_spot(tx);
        tx.focus(CODE_FIELD, false);
    });
    settle(&mut window);
    for letter in ["T", "h", "e"] {
        window.key(KeyEvent { key: Key::Text(letter.to_owned()), mods: Mods::default() });
        window.frame(1.0 / 60.0);
    }
    window.update(|app, tx| Command::Save.run(app, tx));
    settle(&mut window);
    assert_eq!(fs::read_to_string(&file).unwrap(), all + "The");
}

/// The number of a line stands beside it, however long the text is and whatever is in it.
#[test]
fn numbers_stand_beside_their_lines() {
    let game = Game::new("numbers");
    let words = ["one", "\u{4e00}\u{4e8c} \u{1f600}", "", "\u{e01}\u{e33} \u{627}\u{644}"];
    let all: String = (0..3000).map(|at| format!("{}\n", words[at % 4])).collect();
    fs::write(game.0.join("words.txt"), all).unwrap();
    let mut window = window(Some(&game));
    window.update(|app, _| app.open_and_keep("words.txt"));
    settle(&mut window);
    let tall = rect(&window, "gutter")[3];
    let layout = text(&window).layout.snapshot().unwrap();
    let last = layout.y_for_byte(text(&window).text().len());
    assert!((tall - last).abs() < 60.0, "the numbers are {tall} tall, the lines {last}");
}

/// Says how long everything takes: `STORIES=10 cargo test -p studio how_long -- --ignored --nocapture`
#[test]
#[ignore = "it measures, and says nothing about right and wrong"]
fn how_long_a_large_text_takes() {
    let sizes = std::env::var("STORIES").unwrap_or("1,4,10".to_owned());
    for mega in sizes.split(',').map(|it| it.parse::<usize>().unwrap()) {
        let game = Game::new(&format!("large-{mega}"));
        fs::write(game.0.join("stories.txt"), stories(mega * 1_000_000)).unwrap();
        let mut window = window(Some(&game));
        let time = |what: &str,
                    window: &mut Runtime<App>,
                    act: &mut dyn FnMut(&mut Runtime<App>)| {
            let start = Instant::now();
            act(window);
            println!("{mega:3} MB  {what:22} {:8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        };
        let frame = |window: &mut Runtime<App>| _ = window.frame(1.0 / 60.0);
        time("open", &mut window, &mut |it| {
            it.update(|app, _| app.open_and_keep("stories.txt"));
        });
        time("first frame", &mut window, &mut |it| frame(it));
        time("second frame", &mut window, &mut |it| frame(it));
        time("60 frames", &mut window, &mut |it| (0..60).for_each(|_| frame(it)));
        assert!(window.state.text().is_some(), "{mega} MB can't be opened");
        time("20 frames made again", &mut window, &mut |it| {
            for _ in 0..20 {
                it.update(|_, _| {});
                frame(it);
            }
        });
        window.update(|_, tx| tx.focus(CODE_FIELD, false));
        settle(&mut window);
        time("20 letters", &mut window, &mut |it| {
            for _ in 0..20 {
                it.key(KeyEvent { key: Key::Text("x".to_owned()), mods: Mods::default() });
                frame(it);
            }
        });
        time("down a line", &mut window, &mut |it| {
            it.key(KeyEvent { key: Key::Down, mods: Mods::default() });
            frame(it);
        });
        time("20 wheels", &mut window, &mut |it| {
            for _ in 0..20 {
                it.wheel_event(WheelEvent::new(0.0, 300.0).at(700.0, 400.0));
                frame(it);
            }
        });
        time("to the end", &mut window, &mut |it| {
            it.update(|app, tx| {
                let editor = app.text_mut().unwrap();
                let end = editor.text().len();
                editor.go_to(end..end);
                app.follow_spot(tx);
            });
            frame(it);
            frame(it);
        });
        time("a letter at the end", &mut window, &mut |it| {
            it.key(KeyEvent { key: Key::Text("x".to_owned()), mods: Mods::default() });
            frame(it);
        });
        assert!(text(&window).text().ends_with('x'));
    }
}
