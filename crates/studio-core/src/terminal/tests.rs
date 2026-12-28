use std::time::{Duration, Instant};

use super::*;

const PALETTE: Palette = Palette { text: [1, 2, 3], page: [4, 5, 6], tints: [[7, 8, 9]; 16] };

const fn size(columns: usize, lines: usize) -> Size {
    Size { columns, lines, letter: [8, 16] }
}

/// A shell that has nothing of whoever runs the tests.
fn start(size: Size, does: &str) -> Terminal {
    let shell = ["/bin/sh", "-c", does];
    Terminal::start(&std::env::temp_dir(), &shell, size, PALETTE, || {}).unwrap()
}

/// Waits until something is on the screen.
fn wait(it: &Terminal, what: &str, is_it: impl Fn(&Screen) -> bool) -> Screen {
    let start = Instant::now();
    loop {
        let screen = it.screen();
        if is_it(&screen) {
            return screen;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: {}", screen.text());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What is on the screen once a program has written that.
fn written(size: Size, says: &str) -> (Terminal, Screen) {
    let it = start(size, &format!("printf '{says}'; printf '\\033[5 q'; sleep 60"));
    let is_beam = |it: &Screen| it.cursor.as_ref().is_some_and(|it| it.shape == Shape::Beam);
    let screen = wait(&it, "it is written", is_beam);
    (it, screen)
}

const PLAIN: Style =
    Style { ink: Ink::Text, back: Ink::Page, is_bold: false, is_italic: false, is_dim: false };

#[test]
fn a_shell_starts_in_the_folder_and_answers() {
    let folder = std::env::temp_dir().canonicalize().unwrap();
    let it = Terminal::start(&folder, &["/bin/sh"], size(80, 24), PALETTE, || {}).unwrap();
    it.write(&b"echo \"$TERM in $(pwd)\"\r"[..]);
    let says = format!("xterm-256color in {}", folder.display());
    wait(&it, "it answers", |it| it.text().contains(&says));
    it.write(&b"exit\r"[..]);
    let begun = Instant::now();
    while !it.heard().contains(&Heard::Ended) {
        assert!(begun.elapsed() < Duration::from_secs(20), "it ends");
        std::thread::sleep(Duration::from_millis(5));
    }
    // Nobody is there to hear that, and nothing comes of it.
    it.write(&b"hello"[..]);
    it.resize(size(20, 5));
}

#[test]
fn letters_have_the_colours_that_were_asked_for() {
    let says =
        "ab \\033[1;31mred\\033[0m \\033[48;5;21;38;2;9;8;7mown\\033[0m \\033[7mback\\033[0m";
    let (_it, screen) = written(size(40, 5), says);
    let row = &screen.rows[0];
    assert_eq!(row.text, "ab red own back");
    let part = |columns, style| Part { columns, style };
    let red = Style { ink: Ink::Tint(1), is_bold: true, ..PLAIN };
    let own = Style { ink: Ink::Own([9, 8, 7]), back: Ink::Own([0, 0, 255]), ..PLAIN };
    let back = Style { ink: Ink::Page, back: Ink::Text, ..PLAIN };
    assert_eq!(
        row.parts,
        [part(0..2, PLAIN), part(3..6, red), part(7..10, own), part(11..15, back)]
    );
    assert_eq!(row.backs, [(7..10, Ink::Own([0, 0, 255])), (11..15, Ink::Text)]);
}

#[test]
fn what_is_no_plain_letter_stands_by_itself() {
    let (_it, screen) = written(size(40, 5), "a日b é\\033[4mxy\\033[9mz");
    let row = &screen.rows[0];
    assert_eq!(row.text, "a  b  xyz");
    let signs: Vec<_> =
        row.signs.iter().map(|it| (it.column, it.text.as_str(), it.is_wide)).collect();
    assert_eq!(signs, [(1, "日", true), (5, "é", false)]);
    assert_eq!(row.strokes, [(6..9, Stroke::Under, Ink::Text), (8..9, Stroke::Through, Ink::Text)]);
    assert_eq!(screen.text(), "a日b éxyz");
}

#[test]
fn the_cursor_knows_what_is_under_it() {
    let (_it, screen) = written(size(40, 5), "one\\ntwo\\033[2D");
    let cursor = screen.cursor.unwrap();
    assert_eq!((cursor.line, cursor.column, cursor.under.as_str()), (1, 1, "w"));
    let it = start(size(40, 5), "printf 'x\\033[?25l'; sleep 60");
    wait(&it, "it is hidden", |it| it.cursor.is_none() && it.text() == "x");
}

#[test]
fn lines_go_up_and_can_be_looked_at_again() {
    let it = start(size(20, 4), "seq 1 30; printf end; sleep 60");
    let screen = wait(&it, "all is written", |it| it.text().ends_with("end"));
    assert_eq!((screen.text().as_str(), screen.above, screen.back), ("28\n29\n30\nend", 27, 0));
    it.scroll(5);
    let screen = it.screen();
    assert_eq!((screen.text().as_str(), screen.back), ("23\n24\n25\n26", 5));
    // The cursor is where nobody looks.
    assert_eq!(screen.cursor, None);
    it.scroll_to(0);
    assert_eq!(it.screen().text(), "1\n2\n3\n4");
    it.scroll_to_end();
    assert_eq!(it.screen().back, 0);

    it.clear();
    let screen = it.screen();
    assert_eq!((screen.text().as_str(), screen.above), ("end", 0));
    assert_eq!(screen.cursor.unwrap().line, 0);
}

#[test]
fn what_is_selected_can_be_copied() {
    let (it, _) = written(size(20, 5), "print hello\\nsome more");
    let at = |column, line, is_right| At { column, line, is_right };
    it.choose(at(8, 0, false), Choose::Words);
    assert_eq!(it.chosen().as_deref(), Some("hello"));
    assert_eq!(it.screen().rows[0].chosen, Some(6..11));
    it.choose(at(8, 0, false), Choose::Letters);
    assert_eq!(it.chosen(), None);
    it.choose_to(at(3, 1, true));
    assert_eq!(it.chosen().as_deref(), Some("llo\nsome"));
    let chosen: Vec<_> = it.screen().rows.into_iter().map(|it| it.chosen).collect();
    assert_eq!(chosen[..3], [Some(8..20), Some(0..4), None]);
    it.choose_all();
    assert!(it.chosen().unwrap().starts_with("print hello\nsome more"));
    it.choose_nothing();
    assert_eq!(it.chosen(), None);
    // Outside of it is as good as the last there is.
    it.choose(at(99, 99, true), Choose::Lines);
}

#[test]
fn a_word_goes_on_in_the_next_line() {
    let (it, _) = written(size(12, 5), "see https://example.com/page now");
    let at = |column, line| At { column, line, is_right: false };
    let whole = Some("https://example.com/page".to_owned());
    assert_eq!(it.word_at(at(6, 0)), whole);
    assert_eq!(it.word_at(at(3, 1)), whole);
    assert_eq!(it.word_at(at(1, 0)).as_deref(), Some("see"));
    assert_eq!(it.word_at(at(3, 0)), None);
    let (it, _) = written(
        size(30, 5),
        "\\033]8;;https://a.example/\\033\\\\\\\\here\\033]8;;\\033\\\\\\\\ there",
    );
    assert_eq!(it.word_at(at(2, 0)).as_deref(), Some("https://a.example/"));
}

#[test]
fn a_program_gets_an_answer_to_what_it_asks() {
    // What its terminal says comes as if it was typed. `dd` reads exactly that much.
    let ask = |says: &str, length: usize| {
        let does = format!(
            "stty raw -echo; printf '{says}'; dd bs=1 count={length} 2>/dev/null | tr '\\033' E; sleep 60"
        );
        start(size(60, 5), &does)
    };
    let it = ask("\\033]11;?\\033\\\\", 25);
    wait(&it, "the page has a colour", |it| it.text().contains("E]11;rgb:0404/0505/0606E\\"));
    let it = ask("\\033[6n", 6);
    wait(&it, "the cursor is somewhere", |it| it.text().contains("E[1;1R"));
}

#[test]
fn a_program_is_told_what_it_wants_to_hear() {
    let (it, _) = written(size(20, 5), "\\033[?1h\\033[?1049h\\033[?1002h\\033[?1006h\\033[?2004h");
    let wants = it.wants();
    assert!(wants.arrows && wants.whole_screen && wants.presses && wants.drags);
    assert!(wants.wheel_as_arrows && !wants.focus);
    let (it, _) = written(size(20, 5), "x");
    assert!(!it.wants().presses && !it.wants().whole_screen);
}

#[test]
fn a_paste_can_not_say_that_it_is_over() {
    let does = "stty raw -echo; printf '\\033[?2004hgo'; dd bs=1 count=19 2>/dev/null | tr '\\033' E; sleep 60";
    let it = start(size(60, 5), does);
    wait(&it, "it is ready", |it| it.text() == "go");
    it.paste("a\u{1b}[201~b");
    wait(&it, "it is pasted", |it| it.text() == "goE[200~a[201~bE[201~");
}

#[test]
fn a_program_can_have_another_cursor_than_was_chosen() {
    let it = start(size(20, 4), "sleep 60");
    let shape = |it: &Terminal| it.screen().cursor.unwrap().shape;
    assert_eq!(shape(&it), Shape::Block);
    it.set_cursor(Shape::Beam);
    assert_eq!(shape(&it), Shape::Beam);
    let it = start(size(20, 4), "printf '\\033[3 q'; read x; printf '\\033[0 q'; sleep 60");
    it.set_cursor(Shape::Beam);
    let is = |shape| move |it: &Screen| it.cursor.as_ref().is_some_and(|it| it.shape == shape);
    wait(&it, "the program has its own", is(Shape::Under));
    it.write(&b"\r"[..]);
    wait(&it, "it is as was chosen again", is(Shape::Beam));
}
