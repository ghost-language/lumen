//! Moving the panels, and what they show.

use studio_core::map::Map;
use studio_core::{Dock, Panels};

use super::texts::{editing, put_caret};
use super::*;
use crate::docks::name;
use crate::windows::Beside;

/// The panels of a side as they are seen, with `|` between groups and `[]` around the one that is
/// shown.
fn seen(window: &Runtime<App>, dock: Dock) -> String {
    if !window.state.is_open(dock) {
        return "closed".to_owned();
    }
    let group = |it: &crate::docks::Seen| {
        let one = |(_, panel): &(usize, Panel)| {
            if *panel == it.shown { format!("[{}]", name(*panel)) } else { name(*panel).to_owned() }
        };
        it.panels.iter().map(one).collect::<Vec<_>>().join(" ")
    };
    window.state.side(dock).iter().map(group).collect::<Vec<_>>().join(" | ")
}

/// Takes a tab by its name, and moves it to a place. It isn't let go.
fn pull(window: &mut Runtime<App>, tab: &str, to: (f32, f32)) {
    let (x, y) = window.find(tab).unwrap_or_else(|| panic!("no {tab}"));
    window.pointer_down(x, y);
    for part in 1..=10 {
        let part = part as f32 / 10.0;
        window.pointer_move(x + (to.0 - x) * part, y + (to.1 - y) * part);
        window.frame(1.0 / 60.0);
    }
    window.pointer_move(to.0, to.1);
    window.frame(1.0 / 60.0);
}

fn drop_at(window: &mut Runtime<App>, to: (f32, f32)) {
    window.pointer_up(to.0, to.1);
    settle(window);
}

/// Where one of the groups that are seen is, and how large.
fn group(window: &Runtime<App>, dock: Dock, at: usize) -> [f32; 4] {
    let shown = name(window.state.side(dock)[at].shown);
    window.find_by_role("region", shown).expect("the group is seen").rect
}

#[test]
fn a_panel_is_dragged_to_every_side() {
    let (game, mut window) = editing("panels");
    assert_eq!(seen(&window, Dock::Left), "[Resources]");
    assert_eq!(seen(&window, Dock::Right), "[Outline] Details");

    // The files go under what is on the right, and the left side closes without them.
    let [x, y, wide, tall] = group(&window, Dock::Right, 0);
    let low = (x + wide / 2.0, y + tall - 20.0);
    pull(&mut window, "Resources", low);
    assert!(window.find("mark").is_some());
    drop_at(&mut window, low);
    assert!(window.find("mark").is_none());
    assert_eq!(seen(&window, Dock::Right), "[Outline] Details | [Resources]");
    assert_eq!(seen(&window, Dock::Left), "closed");
    // They work there as they did.
    assert!(window.find("resources/hero.png").is_none());
    press(&mut window, "resources/");
    assert!(window.find("resources/hero.png").is_some());

    // A side that is closed has a place at the edge of the page while something is held.
    assert!(window.find("edge Left").is_none());
    pull(&mut window, "Details", (640.0, 400.0));
    let edge = window.find("edge Left").expect("the left side can be reached");
    window.pointer_move(edge.0, edge.1);
    window.frame(1.0 / 60.0);
    drop_at(&mut window, edge);
    assert_eq!(seen(&window, Dock::Left), "[Details]");
    assert_eq!(seen(&window, Dock::Right), "[Outline] | [Resources]");

    // Among the tabs it goes where the pointer is, here before the first.
    let first = window.find_by_role("tab", "Outline").unwrap().rect;
    let before = (first[0] + 4.0, first[1] + 10.0);
    pull(&mut window, "Resources", before);
    drop_at(&mut window, before);
    assert_eq!(seen(&window, Dock::Right), "[Resources] Outline");

    // And under the page.
    pull(&mut window, "Outline", (640.0, 400.0));
    let edge = window.find("edge Bottom").unwrap();
    window.pointer_move(edge.0, edge.1);
    window.frame(1.0 / 60.0);
    drop_at(&mut window, edge);
    assert_eq!(seen(&window, Dock::Bottom), "[Output] Problems Terminal | [Outline]");

    // The next window has them there too.
    let file = game.0.join(".settings/settings");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    window.state.settings.write(&file).unwrap();
    let kept = Settings::read(&file);
    assert_eq!(kept.panels, window.state.settings.panels);
    let window = window_with(kept, None, Some(&game));
    assert_eq!(seen(&window, Dock::Right), "[Resources]");
}

#[test]
fn a_panel_that_is_let_go_nowhere_stays() {
    let (_game, mut window) = editing("panels-stay");
    pull(&mut window, "Outline", (640.0, 300.0));
    assert!(window.state.moving.held.is_some());
    drop_at(&mut window, (640.0, 300.0));
    assert!(window.state.moving.held.is_none());
    assert_eq!(window.state.settings.panels, Panels::default());
    // Over its own place there is nothing to show either.
    let tab = window.find("Resources").unwrap();
    let list = (tab.0, tab.1 + 200.0);
    pull(&mut window, "Resources", list);
    assert!(window.find("mark").is_none());
    drop_at(&mut window, list);
    assert_eq!(window.state.settings.panels, Panels::default());
}

#[test]
fn the_menu_of_a_tab_moves_hides_and_puts_back() {
    let (_game, mut window) = editing("panels-menu");
    let open = |window: &mut Runtime<App>, tab: &str| {
        let (x, y) = window.find(tab).unwrap();
        window.secondary_down(x, y);
        window.secondary_up(x, y);
        settle(window);
    };
    open(&mut window, "Outline");
    choose(&mut window, "Move to Left Sidebar");
    assert_eq!(seen(&window, Dock::Left), "[Resources] | [Outline]");
    open(&mut window, "Outline");
    let there = window.find_by_role("menuitemcheckbox", "Details").unwrap().rect;
    let there = (there[0] + there[2] / 2.0, there[1] + there[3] / 2.0);
    window.pointer_down(there.0, there.1);
    window.pointer_up(there.0, there.1);
    settle(&mut window);
    assert_eq!(seen(&window, Dock::Right), "closed");
    assert!(window.state.panels().find(Panel::Details).is_none());
    // The palette brings it back, to the one it is with at first.
    window.update(|app, tx| Command::Panel(Panel::Details).run(app, tx));
    settle(&mut window);
    assert_eq!(seen(&window, Dock::Left), "[Resources] | Outline [Details]");
    window.update(|app, tx| Command::ResetPanels.run(app, tx));
    settle(&mut window);
    assert_eq!(window.state.settings.panels, Panels::default());
    assert_eq!(seen(&window, Dock::Right), "[Outline] Details");
}

#[test]
fn a_panel_is_closed_with_the_button_on_its_tab() {
    let (_game, mut window) = editing("panels-close");
    let opacity = |window: &Runtime<App>, name: &str| {
        window.find_by_role("button", &format!("Close {name}")).expect("it has a button").opacity
    };
    // The one that is seen always shows it, and another only under the pointer.
    assert_eq!([opacity(&window, "Outline"), opacity(&window, "Details")], [1.0, 0.0]);
    let (x, y) = window.find("Details").unwrap();
    window.pointer_move(x, y);
    settle(&mut window);
    assert_eq!([opacity(&window, "Outline"), opacity(&window, "Details")], [1.0, 1.0]);
    press(&mut window, "Details/close");
    assert_eq!(seen(&window, Dock::Right), "[Outline]");
    assert!(window.state.panels().find(Panel::Details).is_none());
    window.update(|app, tx| Command::Panel(Panel::Details).run(app, tx));
    settle(&mut window);
    assert!(window.state.is_in_sight(Panel::Details));

    // The last one of a side closes the side, whose key brings it back.
    press(&mut window, "Resources/close");
    assert_eq!(seen(&window, Dock::Left), "closed");
    assert!(Command::Left.can(&window.state));
    window.update(|app, tx| Command::Left.run(app, tx));
    settle(&mut window);
    assert_eq!(seen(&window, Dock::Left), "[Resources]");
}

#[test]
fn a_narrow_group_keeps_its_tabs_and_what_closes_the_one_that_is_seen() {
    let (_game, mut window) = editing("panels-close-narrow");
    window.update(|app, _| app.panel.set_width(200.0));
    settle(&mut window);
    assert!(window.find("Details/close").is_none());
    let close = window.find_by_role("button", "Close Outline").unwrap().rect;
    let [x, _, wide, _] = group(&window, Dock::Right, 0);
    assert!(close[0] + close[2] < x + wide);
}

#[test]
fn a_panel_gets_a_window_and_goes_back() {
    let (game, mut window) = editing("panels-apart");
    let outline = Beside::Panel(Panel::Outline);
    // Let go outside of the window it has one of its own, and the others stay.
    pull(&mut window, "Outline", (1500.0, 300.0));
    drop_at(&mut window, (1500.0, 300.0));
    assert!(window.state.is_there(outline));
    assert_eq!(seen(&window, Dock::Right), "[Details]");
    assert!(window.state.is_in_sight(Panel::Outline));
    assert_eq!(Command::Panel(Panel::Outline).name(&window.state), "Show Outline");
    assert!(!Command::TakeOut(Panel::Outline).can(&window.state));

    // The settings remember it, and closing the window puts it back where it was.
    let kept = window.state.settings.clone();
    let again = window_with(kept, None, Some(&game));
    assert!(again.state.is_there(outline));
    window.update(|app, _| app.has_closed(Some(outline)));
    settle(&mut window);
    assert!(!window.state.is_there(outline));
    assert_eq!(window.state.settings.panels, Panels::default());
    assert_eq!(seen(&window, Dock::Right), "[Outline] Details");

    // The menu does it too, and all are back with the usual layout.
    let (x, y) = window.find("Details").unwrap();
    window.secondary_down(x, y);
    window.secondary_up(x, y);
    settle(&mut window);
    choose(&mut window, "Move into New Window");
    window.update(|app, tx| Command::TakeOut(Panel::Files).run(app, tx));
    settle(&mut window);
    assert!(window.state.is_there(Beside::Panel(Panel::Details)));
    assert_eq!(seen(&window, Dock::Left), "closed");
    window.update(|app, tx| Command::ResetPanels.run(app, tx));
    settle(&mut window);
    assert!(window.state.windows.open.is_empty());
    assert_eq!(seen(&window, Dock::Left), "[Resources]");

    // What everything ends with isn't somebody who closes a window.
    window.update(|app, tx| Command::TakeOut(Panel::Files).run(app, tx));
    settle(&mut window);
    window.update(|app, _| {
        app.close();
        app.has_closed(Some(Beside::Panel(Panel::Files)));
    });
    assert!(window.state.panels().is_apart(Panel::Files));
}

#[test]
fn a_panel_in_a_window_shows_what_it_has_or_that_it_has_nothing() {
    let game = Game::new("panels-alone");
    fs::write(game.0.join("main.gs"), "let speed = 4;\n").unwrap();
    let shown = |view: fn(&App, &mut rune::Cx<App>) -> rune::El| {
        let mut app = App::new(Settings::default(), None);
        app.open_project(&game.0);
        let mut window = Runtime::new(app, view, (320.0, 400.0), Env::new(true, 1.0));
        settle(&mut window);
        window
    };
    let files = shown(|app, cx| view::panel_alone(app, Panel::Files, cx));
    assert!(files.find("main.gs").is_some());
    let colors = shown(|app, cx| view::panel_alone(app, Panel::Colors, cx));
    assert!(colors.find("empty").is_some());
}

#[test]
fn the_edge_between_two_groups_is_moved() {
    let (_game, mut window) = editing("panels-share");
    window.update(|app, _| {
        app.move_panel(Panel::Details, studio_core::Spot::Own { dock: Dock::Right, at: 1 });
    });
    settle(&mut window);
    let before = group(&window, Dock::Right, 0)[3];
    let (x, y) = window.find("grip Right 0").unwrap();
    pull(&mut window, "grip Right 0", (x, y + 60.0));
    drop_at(&mut window, (x, y + 60.0));
    let after = group(&window, Dock::Right, 0)[3];
    assert!((after - before - 60.0).abs() < 3.0, "{before} {after}");
    // Neither goes away.
    pull(&mut window, "grip Right 0", (x, y + 2_000.0));
    drop_at(&mut window, (x, y + 2_000.0));
    assert!(group(&window, Dock::Right, 1)[3] > 80.0);
}

#[test]
fn the_outline_follows_the_caret_and_leads_somewhere() {
    let (_game, mut window) = editing("panels-outline");
    let path = window.state.shown_path().to_owned();
    window.update(|app, _| {
        let text = "class Hero {\n  speed = 3;\n  walk(by) { return by; }\n}\n";
        app.text_mut().unwrap().set_text(text);
    });
    put_caret(&mut window, "return");
    settle(&mut window);
    assert!(window.find("outline 0").is_some());
    press(&mut window, "outline 1");
    assert_eq!(window.state.shown_path(), path);
    let text = window.state.text().unwrap();
    assert!(text.text()[text.caret()[0]..].starts_with("speed") || text.caret()[1] == 20);
}

#[test]
fn problems_are_listed_also_of_files_that_are_not_open() {
    let game = Game::new("panels-problems");
    fs::write(game.0.join("other.gs"), "let a = 1;\nlet b = a.nothing();\n").unwrap();
    let mut window = window(Some(&game));
    window.update(|app, _| app.reveal(Panel::Problems));
    let count = |app: &App| app.problems.get("other.gs").map_or(0, Vec::len);
    wait_until(&mut window, "it is checked", |app| count(app) == 1);
    settle(&mut window);
    press(&mut window, "problem other.gs 0");
    assert_eq!(window.state.shown_path(), "other.gs");
    assert_eq!(
        window.state.text().unwrap().known().line_of(window.state.text().unwrap().caret()[1]),
        1
    );
}

#[test]
fn the_preview_shows_what_a_program_names() {
    let (game, mut window) = editing("preview-program");
    fs::copy(game.0.join("resources/hero.png"), game.0.join("resources/tree.png")).unwrap();
    window.update(|app, _| app.catch_up());
    assert!(!window.state.has(Panel::Preview));
    window.update(|app, _| {
        let text = "let a = \"resources/hero.png\";\nlet b = 'tree.png';\n";
        app.text_mut().unwrap().set_text(text);
    });
    settle(&mut window);
    let beside = |window: &Runtime<App>| {
        window.state.previewing.beside.as_ref().map(|it| it.file.path.clone())
    };
    assert_eq!(seen(&window, Dock::Right), "[Outline] Details | [Preview]");
    put_caret(&mut window, "hero");
    settle(&mut window);
    assert_eq!(beside(&window).as_deref(), Some("resources/hero.png"));

    // The keys that make letters larger zoom the preview while the pointer is over it.
    let sizes = |window: &mut Runtime<App>| {
        type_key(window, Key::Command('='));
        let app = &mut window.state;
        (
            crate::fonts::Use::Code.style(&app.settings).size,
            app.previewing.looking.camera_mut().unwrap().zoom(),
        )
    };
    let first = sizes(&mut window);
    let at = window.find("preview-stage").unwrap();
    window.pointer_move(at.0, at.1);
    settle(&mut window);
    let second = sizes(&mut window);
    assert!(second.0 == first.0 && second.1 > first.1, "{first:?} {second:?}");
    window.pointer_move(2.0, 2.0);
    settle(&mut window);
    let third = sizes(&mut window);
    assert!(third.0 > second.0 && third.1 == second.1, "{second:?} {third:?}");
    put_caret(&mut window, "tree");
    settle(&mut window);
    assert_eq!(beside(&window).as_deref(), Some("resources/tree.png"));
    press(&mut window, "named resources/hero.png");
    assert_eq!(beside(&window).as_deref(), Some("resources/hero.png"));
    press(&mut window, "preview-open");
    assert_eq!(window.state.shown_path(), "resources/hero.png");
}

#[test]
fn a_press_on_the_whole_map_goes_there() {
    let game = Game::new("preview-map");
    let map = Map::new([200, 200], [16, 16]);
    fs::write(game.0.join("world.map"), map.write()).unwrap();
    let mut window = window(Some(&game));
    press_twice(&mut window, "world.map");
    window.update(|app, _| app.camera_mut().unwrap().zoom_to(2.0, None));
    settle(&mut window);
    assert!(window.find("sight").is_some());
    let [x, y, wide, tall] = window.find_by_role("image", "world.map").unwrap().rect;
    let at = (x + wide * 0.25, y + tall * 0.75);
    window.pointer_down(at.0, at.1);
    settle(&mut window);
    window.pointer_up(at.0, at.1);
    settle(&mut window);
    let [left, top, across, down] = window.state.camera().unwrap().sight();
    let middle = [left + across / 2.0, top + down / 2.0];
    assert!((middle[0] - 800.0).abs() < 40.0 && (middle[1] - 2400.0).abs() < 40.0, "{middle:?}");
}

#[test]
fn details_say_which_files_name_one() {
    let game = Game::new("details-used");
    fs::write(game.0.join("player.gs"), "\nlet it = \"resources/hero.png\";\n").unwrap();
    let mut window = window(Some(&game));
    press(&mut window, "resources/");
    press(&mut window, "resources/hero.png");
    settle(&mut window);
    press(&mut window, "used player.gs");
    assert_eq!(window.state.shown_path(), "player.gs");
}
