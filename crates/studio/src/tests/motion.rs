//! How long things move. Each is filmed frame by frame, on a clock that isn't the real one.

use rune::motion_gate::{Recording, Run};

use super::*;
use crate::view::settings::Page;

const HZ: f64 = 120.0;
/// Nobody waits for something that is over by then, in milliseconds.
const SOON: f64 = 250.0;

/// A window with a game whose folders have eight files each, as it is once it is at rest.
fn filmed(name: &str) -> (Game, Run<App>) {
    let game = Game::new(name);
    for folder in ["enemies", "levels", "scenes"] {
        fs::create_dir_all(game.0.join(folder)).unwrap();
        for at in 0..8 {
            fs::write(game.0.join(folder).join(format!("{folder}{at}.gs")), "let x = 1;\n")
                .unwrap();
        }
    }
    let mut run = Run::new(window(Some(&game)), HZ);
    run.idle(1.0);
    run.step();
    (game, run)
}

/// For how many milliseconds after the last thing that was done anything moves or fades, and what
/// does so for the longest.
fn moves(rec: &Recording) -> (f64, String) {
    let from = rec.inputs.last().map_or(0, |it| it.0);
    let mut last = (0.0, String::new());
    for track in &rec.tracks {
        for pair in track.frames.windows(2) {
            let ((at, was), (next, is)) = (pair[0], pair[1]);
            let is_seen = [was, is].iter().any(|it| it.vis[2] * it.vis[3] > 1.0);
            if next <= from || next != at + 1 || !is_seen {
                continue;
            }
            let (then, now) = (was.effective_op(), is.effective_op());
            let has_moved = was.rect.iter().zip(is.rect).any(|(a, b)| (a - b).abs() > 0.25);
            if then.max(now) > 0.03 && (has_moved || (then - now).abs() > 0.01) {
                let time = (next - from) as f64 * 1000.0 / HZ;
                if time > last.0 {
                    last = (time, track.path.clone());
                }
            }
        }
    }
    last
}

fn after(run: &mut Run<App>, act: impl FnOnce(&mut Runtime<App>)) -> (f64, String) {
    run.act("it", act);
    run.play(0.8);
    let moved = moves(&run.rec);
    // The next one is told apart from this.
    run.idle(0.2);
    moved
}

fn pressed(run: &mut Run<App>, key: Key, shift: bool) -> (f64, String) {
    let mods = Mods { cmd: matches!(key, Key::Command(_)), shift, ..Mods::default() };
    after(run, |window| window.key(KeyEvent { key, mods }))
}

#[test]
fn what_is_read_is_there_at_once() {
    let (_game, mut run) = filmed("at-once");
    let none = (0.0, String::new());
    // A folder that opens, and one that closes. They took a third and half of a second.
    assert_eq!(after(&mut run, |window| Run::tap(window, "enemies/")), none);
    assert!(run.rt.find("enemies/enemies7.gs").is_some());
    assert_eq!(after(&mut run, |window| Run::tap(window, "enemies/")), none);
    assert!(run.rt.find("enemies/enemies7.gs").is_none());
    // Another tab, also if the right side has nothing for it and makes way.
    assert!(run.rt.state.is_open(Dock::Right));
    assert_eq!(pressed(&mut run, Key::Command('t'), false), none);
    assert!(!run.rt.state.is_open(Dock::Right));
    assert_eq!(pressed(&mut run, Key::Command('w'), false), none);
    // The text under the bar that finds.
    assert_eq!(pressed(&mut run, Key::Command('f'), false), none);
    assert_eq!(pressed(&mut run, Key::Escape, false), none);
    // What is found while somebody types, and a page of the settings.
    pressed(&mut run, Key::Command('k'), false);
    assert_eq!(pressed(&mut run, Key::Text("e".to_owned()), false), none);
    pressed(&mut run, Key::Escape, false);
    pressed(&mut run, Key::Command(','), false);
    let moved = after(&mut run, |window| Run::tap(window, &Page::Appearance.key()));
    assert_eq!(moved, none);
}

#[test]
fn what_opens_is_open_soon() {
    let (_game, mut run) = filmed("soon");
    for letter in ['b', 'i', 'y', 'k', ','] {
        // The palette and the settings are closed with another key than the one that opens them.
        let closes = if letter == ',' { Key::Command('w') } else { Key::Command(letter) };
        for key in [Key::Command(letter), closes] {
            let (time, what) = pressed(&mut run, key, letter == 'y');
            assert!(time > 0.0, "nothing moves for `{letter}`");
            assert!(time <= SOON, "`{letter}` moves {what} for {time} ms");
        }
    }
}

#[test]
fn nothing_slides_for_whoever_wants_less_motion() {
    let (_game, mut run) = filmed("less");
    run.rt.set_system_reduced_motion(true);
    for letter in ['b', 'i', 'y'] {
        let slid = |it: &(f64, String)| it.1.ends_with("-pane") || it.1.ends_with("under");
        let moved = pressed(&mut run, Key::Command(letter), letter == 'y');
        assert!(!slid(&moved), "`{letter}` moves {moved:?}");
    }
}
