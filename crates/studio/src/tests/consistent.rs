//! Holds the whole window to the guides in `docs/`: every scene is drawn, measured and read.
//!
//! What is wrong is a [`Finding`]. Those that were there before a rule was made are in `consistent/known.txt`, each
//! with its reason, and that list only gets shorter: what is new fails, and so does a line for what is no longer so.
//!
//! `LUMEN_UI_SCENES=song,map` looks at those scenes only. `LUMEN_UI_REPORT=file` writes everything that was found
//! there, also what is known. `LUMEN_UI_TIDY=1` takes the lines out of the list that are no longer so. Nothing
//! writes new ones: whoever adds one says why.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use rune::{Env, Runtime, ScrollBars};
use rune_json::Value;

use super::scrolling::PLAYS;
use super::*;
use crate::app::SCENES;
use crate::theme::FAMILIES;

mod measured;
mod worded;

/// Something that isn't as a guide says.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// The name of the rule, such as `gap`.
    pub rule: &'static str,
    /// Where it is, in a way that stays the same while something else changes: the keys around it, without numbers.
    pub place: String,
    /// What is wrong, without what a scene happens to have in it.
    pub what: String,
    /// Which element it is, where the place is a whole view. So a second one in the same view is new.
    pub of: String,
}

/// How the window is while it is looked at.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum How {
    Dark,
    Light,
    /// The smallest that the window can be.
    Small,
}

/// A scene as it was drawn.
pub struct Drawn {
    pub scene: &'static str,
    pub how: How,
    pub all: Vec<rune::ElementInfo>,
    /// What VoiceOver has of it.
    pub heard: Value,
}

/// Where an element is, for a [`Finding`]: the last of the keys it is in, each number as `N`.
pub fn place_of(path: &str) -> String {
    let steps = path.split('/').filter(|it| it.starts_with("#!") || !it.starts_with('#'));
    let steps: Vec<_> = steps.map(|it| it.trim_start_matches("#!")).collect();
    let mut place = String::new();
    for it in steps[steps.len().saturating_sub(3)..].join(" > ").chars() {
        match it {
            '0'..='9' if place.ends_with('N') => {}
            '0'..='9' => place.push('N'),
            _ => place.push(it),
        }
    }
    place
}

fn draw(scene: &'static str, show: fn(&mut App), how: How) -> Drawn {
    let mut app = App::new(Settings::default(), None);
    // Only one example has classes that are placed on a map.
    let game = if ["map-class", "resources", "library", "table", "document"]
        .iter()
        .any(|it| scene.starts_with(it))
    {
        "18_scenes"
    } else {
        "60_rpg"
    };
    let examples = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    app.open_project(&std::path::Path::new(examples).join(game));
    show(&mut app);
    let size = if how == How::Small { crate::view::LEAST } else { (1200.0, 760.0) };
    let mut window = Runtime::new(app, seen, size, Env::new(how != How::Light, 1.0));
    // With its own fonts, so that everything is as wide on each computer, and in front.
    FONTS.iter().for_each(|font| drop(window.add_static_font(font)));
    window.set_font_families(FAMILIES.0, FAMILIES.1);
    window.window_focus(true);
    window.on_key = Some(App::on_key);
    window.set_system_scroll_bars(ScrollBars::Always);
    for _ in 0..3 {
        window.frame(1.0 / 60.0);
    }
    Drawn { scene, how, all: window.elements(), heard: window.accessibility_json() }
}

/// Every scene in every way, drawn once for all rules.
pub fn drawn() -> &'static [Drawn] {
    static ALL: OnceLock<Vec<Drawn>> = OnceLock::new();
    ALL.get_or_init(|| {
        let asked = std::env::var("LUMEN_UI_SCENES").ok();
        let is_asked =
            |name: &str| asked.as_ref().is_none_or(|it| it.split(',').any(|it| it == name));
        let scenes = SCENES.iter().filter(|it| !PLAYS.contains(&it.0) && it.0 != "alone");
        let scenes = scenes.filter(|it| is_asked(it.0));
        let work = scenes.flat_map(|it| [How::Dark, How::Light, How::Small].map(|how| (it, how)));
        let work = Mutex::new(work.collect::<Vec<_>>().into_iter());
        let all = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
                scope.spawn(|| {
                    loop {
                        let next = work.lock().unwrap().next();
                        let Some((&(name, show), how)) = next else { break };
                        let it = draw(name, show, how);
                        all.lock().unwrap().push(it);
                    }
                });
            }
        });
        let mut all = all.into_inner().unwrap();
        all.sort_by_key(|it| (it.scene, it.how));
        all
    })
}

const KNOWN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tests/consistent/known.txt");

/// A line of the list: what it says, and which elements it is about. Without one it is about its place.
fn parts(line: &str) -> (&str, Vec<&str>) {
    match line.match_indices(" | ").nth(2) {
        Some((at, _)) => (&line[..at], line[at + 3..].split("; ").collect()),
        None => (line, vec![""]),
    }
}

fn whole(line: &str, of: &[&str]) -> String {
    if of == [""] { line.to_owned() } else { format!("{line} | {}", of.join("; ")) }
}

/// Compares what was found, each with the scene it was found in, with what is known of those rules.
pub fn hold(rules: &[&'static str], found: impl IntoIterator<Item = (Finding, String)>) {
    // Two tests may tidy the same file.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // Each line, with the scenes it is in and which elements it is about.
    let mut all: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for (it, scene) in found {
        assert!(rules.contains(&it.rule), "`{}` isn't among the rules it is held to", it.rule);
        let line = format!("{} | {} | {}", it.rule, it.place, it.what);
        let one = all.entry(line).or_default();
        one.0.insert(scene);
        one.1.insert(it.of);
    }
    let known = std::fs::read_to_string(KNOWN).unwrap_or_default();
    let is_ours = |line: &str| rules.contains(&line.split(" | ").next().unwrap_or_default());
    let known_of = |line: &str| known.lines().map(parts).find(|it| it.0 == line).map(|it| it.1);
    let mut report = String::new();
    let mut new = 0;
    for (line, (scenes, of)) in &all {
        let before = known_of(line).unwrap_or_default();
        let is_new = |it: &&String| !before.contains(&it.as_str());
        let fresh: Vec<_> = of.iter().filter(is_new).map(String::as_str).collect();
        let mark = if fresh.is_empty() { "known" } else { "NEW" };
        let of = if fresh.is_empty() { before } else { fresh };
        new += usize::from(mark == "NEW");
        let some: Vec<_> = scenes.iter().take(4).map(String::as_str).collect();
        let more = scenes.len() - some.len();
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        let line = whole(line, &of);
        let _ = writeln!(report, "{mark} {line}   (in {}{more})", some.join(", "));
    }
    if let Ok(place) = std::env::var("LUMEN_UI_REPORT") {
        use std::io::Write as _;
        let file = std::fs::OpenOptions::new().create(true).append(true).open(place);
        file.unwrap().write_all(report.as_bytes()).unwrap();
    }
    // Only who saw everything can say that something is gone.
    let saw_all = std::env::var_os("LUMEN_UI_SCENES").is_none();
    let gone_of = |line: &str| -> Vec<String> {
        let (line, of) = parts(line);
        let is_there = |it: &&str| all.get(line).is_some_and(|all| all.1.contains(*it));
        of.into_iter().filter(|it| !is_there(it)).map(str::to_owned).collect()
    };
    let gone = known.lines().filter(|it| saw_all && is_ours(it)).map(|it| (it, gone_of(it)));
    let gone: BTreeMap<&str, Vec<String>> = gone.filter(|it| !it.1.is_empty()).collect();
    if !gone.is_empty() && std::env::var_os("LUMEN_UI_TIDY").is_some() {
        let left = |line: &str| {
            let Some(gone) = gone.get(line) else { return Some(line.to_owned()) };
            let (line, of) = parts(line);
            let is_left = |it: &&str| !gone.iter().any(|gone| gone == it);
            let of: Vec<_> = of.into_iter().filter(is_left).collect();
            (!of.is_empty()).then(|| whole(line, &of))
        };
        let rest: Vec<_> = known.lines().filter_map(left).collect();
        std::fs::write(KNOWN, rest.join("\n") + "\n").unwrap();
    } else {
        assert!(
            gone.is_empty(),
            "This was put right. Take it out of consistent/known.txt, or run this again with LUMEN_UI_TIDY=1:\n{}",
            gone.iter()
                .map(|(line, of)| whole(
                    parts(line).0,
                    &of.iter().map(|it| &**it).collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    let new_ones: Vec<_> = report.lines().filter(|it| it.starts_with("NEW")).collect();
    assert!(new == 0, "{new} things aren't as the guides in docs/ say:\n{}", new_ones.join("\n"));
}
