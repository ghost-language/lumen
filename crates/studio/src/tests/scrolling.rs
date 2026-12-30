//! What scrolls shows how far it is.

use rune::ScrollBars;

use super::*;
use crate::app::SCENES;

/// These wait for a game that runs.
pub const PLAYS: [&str; 2] = ["in-tab", "game-apart"];

/// The window as it is in one of the pictures of the app.
pub fn picture(show: fn(&mut App)) -> Runtime<App> {
    let mut app = App::new(Settings::default(), None);
    app.open_project(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/60_rpg"
    )));
    show(&mut app);
    let mut window = Runtime::new(app, seen, (1200.0, 760.0), Env::new(true, 1.0));
    window.on_key = Some(App::on_key);
    window.set_system_scroll_bars(ScrollBars::Always);
    for _ in 0..3 {
        window.frame(1.0 / 60.0);
    }
    window
}

/// What scrolls in the picture of the app with that name, and has nothing that shows it.
fn without_a_bar(show: fn(&mut App)) -> Vec<String> {
    let window = picture(show);
    let all = window.elements();
    let is = |path: &str, key: &str| path.rsplit('/').next().is_some_and(|it| it.starts_with(key));
    let without = all.iter().filter(|it| {
        // Rows of tools, tabs and what is one line fade at their ends instead, as in other editors, and long lines
        // have a bar at the lower edge of what is seen of them.
        let is_known = [
            "tabs of pane",
            "row of",
            "options-left",
            "tools",
            "timeline-tools",
            "sheet-tools",
            "fix-words",
            "across text",
        ]
        .iter()
        .any(|key| is(&it.path, key));
        let has_bar =
            || all.iter().any(|bar| bar.parent == it.parent && is(&bar.path, "scroll-bar"));
        it.scroll_axes != [false; 2] && !is_known && !has_bar()
    });
    let mut found: Vec<_> = without.map(|it| it.path.clone()).collect();
    // What goes on below the edge can be reached: the bar is as long as a part of it.
    for (at, it) in all.iter().enumerate().filter(|(_, it)| it.scroll_axes[1]) {
        let edge = it.rect[1] + it.rect[3];
        let goes_on = all.iter().any(|inner| {
            let mut outer = inner.parent;
            while let Some(parent) = outer.filter(|&parent| parent != at && !all[parent].clips) {
                outer = all[parent].parent;
            }
            outer == Some(at) && inner.rect[1] + inner.rect[3] > edge + 1.0
        });
        let thumb = all.iter().find(|bar| {
            it.parent.is_some_and(|area| {
                bar.path == format!("{}/scroll-bar/thumb-slot/thumb", all[area].path)
            })
        });
        if goes_on && thumb.is_some_and(|it| it.rect[3] < 1.0) {
            found.push(format!("{} doesn't scroll", it.path));
        }
    }
    found
}

#[test]
fn whatever_scrolls_has_a_bar() {
    let scenes: Vec<_> = SCENES.iter().filter(|it| !PLAYS.contains(&it.0)).collect();
    std::thread::scope(|scope| {
        for part in scenes.chunks(scenes.len().div_ceil(4)) {
            scope.spawn(move || {
                for (scene, show) in part {
                    assert_eq!(without_a_bar(*show), Vec::<String>::new(), "{scene}");
                }
            });
        }
    });
}

/// The bar under long lines is where they are, and takes them along.
#[test]
fn long_lines_have_a_bar_at_the_lower_edge() {
    let game = Game::new("long-lines");
    fs::write(game.0.join("main.gs"), format!("// {}\n{}", "wide ".repeat(100), "\n".repeat(99)))
        .unwrap();
    let mut window = window(Some(&game));
    let opacity = |window: &Runtime<App>| {
        let all = window.elements();
        all.iter().find(|it| it.path.ends_with("/across-bar/thumb")).unwrap().opacity
    };
    // Where the system hides bars it is seen while something scrolls, and always where it doesn't.
    assert_eq!(opacity(&window), 0.0);
    for (bars, seen) in [(ScrollBars::Always, 1.0), (ScrollBars::WhenScrolling, 0.0)] {
        window.set_system_scroll_bars(bars);
        window.update(|_, _| {});
        settle(&mut window);
        assert_eq!(opacity(&window), seen, "{bars:?}");
    }
    let rect = |window: &Runtime<App>, key: &str| {
        let all = window.elements();
        all.iter().find(|it| it.path.ends_with(key)).unwrap_or_else(|| panic!("no {key}")).rect
    };
    let thumb = |window: &Runtime<App>| rect(window, "/across-bar/thumb");
    // Where the text itself is: what stands in it goes along.
    let text = |window: &Runtime<App>| rect(window, &format!("/{}", view::code::SPOT))[0];
    let (bar, room) = (rect(&window, "/across-bar"), rect(&window, "/code-room"));
    let (first, start) = (thumb(&window), text(&window));
    assert_eq!((first[0], bar[1] + bar[3]), (bar[0], room[1] + room[3]));
    assert!(first[2] > 20.0 && first[2] < bar[2] / 2.0, "{first:?} in {bar:?}");
    // It goes along with the text, and the text with it.
    let wheel = WheelEvent::new(-300.0, 0.0).at(bar[0] + 80.0, room[1] + 60.0).precise(true);
    window.wheel_event(wheel);
    settle(&mut window);
    assert_eq!(text(&window), start - 300.0);
    let moved = thumb(&window);
    assert!(moved[0] > first[0] + 20.0, "{moved:?}");
    let y = bar[1] + bar[3] / 2.0;
    window.pointer_down(moved[0] + 5.0, y);
    window.pointer_move(bar[0] - 40.0, y);
    window.pointer_up(bar[0] - 40.0, y);
    settle(&mut window);
    assert_eq!((text(&window), thumb(&window)[0]), (start, bar[0]));
}
