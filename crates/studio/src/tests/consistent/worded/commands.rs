//! Everything that can be done, as the menu bar, the palette and the tooltips say it. This asks each command itself, also
//! those that no scene shows, while each kind of file is open.

use std::collections::btree_map::{BTreeMap, Entry};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use studio_core::Panel;

use super::super::*;
use crate::act::Act;
use crate::map_act::MapAct;
use crate::menus::{self, Line};
use crate::particle_act::ParticleAct;
use crate::song_act::SongAct;

/// One scene for each kind of file, and one without a game. What can be done, and what that is called, changes with them.
const KINDS: [&str; 12] = [
    "text",
    "text-folded",
    "sprite",
    "sprite-move",
    "map",
    "tiles",
    "sheet",
    "sound-laser",
    "song",
    "pixel-font",
    "particles",
    "welcome",
];

/// These begin another program, or show something in one. They aren't done here.
const LEAVES: [Command; 6] = [
    Command::Play,
    Command::Build,
    Command::ShowFolder,
    Command::OpenOutside,
    Command::EditOutside,
    Command::Panel(Panel::Terminal),
];

/// A command as it was found.
pub struct Said {
    pub command: Command,
    /// Its title, and every name it had.
    pub names: BTreeSet<&'static str>,
    /// What it is called in the menu bar, and what it was called everywhere else then.
    pub in_menus: BTreeSet<(&'static str, &'static str)>,
    /// Where the palette offers it, and what it is called there.
    pub offered: BTreeSet<(&'static str, &'static str)>,
    /// Whether it asked for something before it did its work, each time that it was tried.
    pub asks: BTreeSet<bool>,
    /// What *Undo* called it after it was done.
    pub steps: BTreeSet<String>,
}

impl Said {
    fn add(&mut self, more: Said) {
        self.names.extend(more.names);
        self.in_menus.extend(more.in_menus);
        self.offered.extend(more.offered);
        self.asks.extend(more.asks);
        self.steps.extend(more.steps);
    }
}

/// Every command, asked and tried once.
pub fn all() -> &'static [Said] {
    static ALL: OnceLock<Vec<Said>> = OnceLock::new();
    ALL.get_or_init(|| {
        let all: BTreeMap<String, Said> = std::thread::scope(|scope| {
            // Each has a game of its own, as some commands write files.
            let looks =
                KINDS.map(|scene| scope.spawn(move || look_at(scene, &Copied::new(scene).0)));
            let mut all: BTreeMap<String, Said> = BTreeMap::new();
            for one in looks.into_iter().flat_map(|it| it.join().unwrap()) {
                match all.entry(format!("{:?}", one.command)) {
                    Entry::Vacant(it) => _ = it.insert(one),
                    Entry::Occupied(it) => it.into_mut().add(one),
                }
            }
            all
        });
        all.into_values().collect()
    })
}

/// A copy of a game, as some commands write files.
struct Copied(PathBuf);

impl Copied {
    fn new(scene: &str) -> Copied {
        let to = std::env::temp_dir().join(format!("lumen-words-{scene}-{}", std::process::id()));
        copy(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/60_rpg")), &to);
        Copied(to)
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() { copy(&from, &to) } else { _ = fs::copy(from, to).unwrap() }
    }
}

fn open(scene: &str, game: &Path) -> Runtime<App> {
    // Nothing of whoever runs this is read or written, and no shell of theirs begins.
    let settings = Settings { shell: Some("/bin/sh".to_owned()), ..Settings::default() };
    let mut app = App::new(settings, None);
    app.open_project(game);
    SCENES.iter().find(|it| it.0 == scene).unwrap().1(&mut app);
    Runtime::new(app, seen, (1200.0, 760.0), Env::new(true, 1.0))
}

fn look_at(scene: &'static str, game: &Path) -> Vec<Said> {
    let mut window = open(scene, game);
    window.frame(1.0 / 60.0);
    let mut in_menus = Vec::new();
    for (_, lines) in menus::all(&window.state) {
        lines_of(&lines, &mut in_menus);
    }
    let look = |command: Command| {
        let name = command.name(&window.state);
        let in_menus = in_menus.iter().filter(|it| it.0 == command).map(|it| it.1);
        let can = command.can(&window.state);
        let mut said = Said {
            command,
            names: BTreeSet::from([command.title(), name]),
            in_menus: in_menus.map(|it| (it, name)).collect(),
            offered: can.then_some((scene, name)).into_iter().collect(),
            asks: BTreeSet::new(),
            steps: BTreeSet::new(),
        };
        if can && !LEAVES.contains(&command) && is_tried_in(scene, command) {
            let mut window = open(scene, game);
            let before = undone(&window.state);
            window.update(|app, tx| command.run(app, tx));
            said.names.insert(command.name(&window.state));
            said.asks.insert(asks(&window));
            let after = undone(&window.state);
            if after != before && !["Undo", "Redo"].contains(&command.title()) {
                said.steps.extend(after);
            }
        }
        said
    };
    Command::all().map(look).collect()
}

/// What can be done to one kind of file is tried where it is open, and everything else once.
fn is_tried_in(scene: &str, command: Command) -> bool {
    match command {
        Command::Sprite(_) => scene.starts_with("sprite"),
        Command::Map(_) => scene.starts_with("map"),
        Command::Text(_) => scene == "text",
        Command::Song(_) | Command::Particles(_) | Command::Font(_) => true,
        Command::DrawTiles | Command::SetUpTiles | Command::ReplaceTiles => {
            scene == "tiles" || scene == "sheet"
        }
        _ => scene == "text" || scene == "sound-laser",
    }
}

/// Whether something is asked for now: a dialog, a card on the canvas, a line for something to type, or a file.
fn asks(window: &Runtime<App>) -> bool {
    let app = &window.state;
    let is_dialog = app.over.is_some_and(|it| !matches!(it, Over::Palette | Over::Splash));
    is_dialog
        || window.file_dialog().is_some()
        || app.art.asking.is_some()
        || app.map_art.asking.is_some()
        || app.finding.line.is_some()
        || app.art.going.is_some()
}

/// What would be undone now.
fn undone(app: &App) -> Option<String> {
    let undo = [
        Command::Sprite(Act::Undo),
        Command::Map(MapAct::Undo),
        Command::Song(SongAct::Undo),
        Command::Particles(ParticleAct::Undo),
        Command::Font(crate::font_act::FontAct::Undo),
    ];
    let step = undo.into_iter().filter(|it| it.can(app)).find_map(|it| it.step(app))?;
    Some(step.trim_start_matches("Undo ").to_owned())
}

fn lines_of(lines: &[Line], all: &mut Vec<(Command, &'static str)>) {
    for line in lines {
        match line {
            Line::Do(command, name, ..) => all.push((*command, name)),
            Line::More(_, lines) => lines_of(lines, all),
            Line::Game(_) | Line::Gap => {}
        }
    }
}

/// Whether a command that has "…" needs something more, and one that has none doesn't. `asks` says what it did when it
/// was tried: what always asked, and what never did.
fn ellipsis(name: &str, asks: &BTreeSet<bool>) -> Option<&'static str> {
    // Every system calls its settings so, and what opens a page of them is called as they are.
    // So does every app on a Mac with the search for a new version.
    // The menu of fixes and the list of names open where the text is, and ask as a dialog does.
    if ["Settings…", "Manage Models…", "Quick Fix…", "Go to Symbol in File…", "Check for Updates…"]
        .contains(&name)
        || asks.len() != 1
    {
        return None;
    }
    match (name.ends_with('…'), asks.contains(&true)) {
        (true, false) => Some("it asks for nothing before it does its work, so it has no `…`"),
        (false, true) => {
            Some("it asks for something before it does its work, so its name ends with `…`")
        }
        _ => None,
    }
}

/// The verb of a command, or what it is about if it has none.
fn verb(name: &str) -> &str {
    name.split(' ').next().unwrap_or_default().trim_end_matches('…')
}

#[test]
fn commands_are_called_what_they_do() {
    let mut found = BTreeMap::new();
    let mut say = |rule, place: String, what: String| {
        found
            .insert(Finding { rule, place, what, ..Finding::default() }, "the menu bar".to_owned());
    };
    let mut offered: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for it in all() {
        let place = || format!("command {:?}", it.command);
        // The menu bar is where somebody reads the whole name.
        for (name, _) in &it.in_menus {
            ellipsis(name, &it.asks)
                .into_iter()
                .for_each(|what| say("ellipsis", place(), format!("`{name}`: {what}")));
        }
        for (name, then) in &it.in_menus {
            let is_same = name.trim_end_matches('…') == then.trim_end_matches('…');
            if !is_same
                && !IN_MENUS.iter().any(|(own, _)| own == name)
                && !matches!(it.command, Command::Panel(_))
            {
                say(
                    "in-menu",
                    place(),
                    format!("it is `{name}` in the menu bar and `{then}` everywhere else"),
                );
            }
        }
        // The brush is no part of the sprite: all that can be taken back is that nothing is chosen any more.
        for step in it.steps.iter().filter(|_| it.command != Command::Sprite(Act::ToBrush)) {
            if !it.names.iter().any(|name| verb(name) == verb(step)) {
                let what = format!(
                    "`Undo {step}` doesn't say what `{}` did. Name the step as the command",
                    it.command.title()
                );
                say("step", place(), what);
            }
        }
        for one in &it.offered {
            offered.entry(*one).or_default().push(format!("{:?}", it.command));
        }
    }
    let mut twice = BTreeSet::new();
    for ((_, name), those) in offered {
        if those.len() > 1 && twice.insert(those.clone()) {
            say(
                "one-name",
                format!("commands {}", those.join(" and ")),
                format!("the palette shows `{name}` for both"),
            );
        }
    }
    hold(&["ellipsis", "in-menu", "step", "one-name"], found);
}

/// What is called something else in the menu bar on purpose, as the guide says of each. A panel is there by its name alone,
/// with a checkmark while it is seen.
const IN_MENUS: [(&str, &str); 2] = [
    ("Clear Menu", "*Open Recent* ends with it, as in every app"),
    ("Lumen Studio Help", "what the first line of *Help* is called"),
];

#[test]
fn a_command_asks_if_its_name_says_so() {
    let (yes, no) = (BTreeSet::from([true]), BTreeSet::from([false]));
    assert!(ellipsis("Canvas Size…", &yes).is_none() && ellipsis("Trim Sprite", &no).is_none());
    assert!(ellipsis("Canvas Size", &yes).is_some() && ellipsis("Trim Sprite…", &no).is_some());
    assert!(ellipsis("Quick Fix…", &BTreeSet::new()).is_none(), "nobody has tried it");
    assert_eq!(verb("Delete Layer"), verb("Delete Frames"));
    assert_ne!(verb("Duplicate Layer"), verb("New Layer"));
}
