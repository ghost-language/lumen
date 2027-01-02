//! What the editor remembers between two starts. It is a small file in the system's folder for
//! settings, never in a game's: a name and a value on each line.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::code::Indent;
use crate::pages::Pages;
use crate::panels::{Dock, Panel, Panels};
use crate::terminal::Shape;

/// How many games are remembered.
const MOST_GAMES: usize = 12;

/// What is written for each side.
const DOCKS: [(Dock, &str); 3] =
    [(Dock::Left, "left-panels"), (Dock::Right, "right-panels"), (Dock::Bottom, "bottom-panels")];

/// What is written for each cursor of the terminal.
const CURSORS: [(Shape, &str); 3] =
    [(Shape::Block, "block"), (Shape::Beam, "bar"), (Shape::Under, "underline")];

/// A side of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// Whether it is open.
    pub is_open: bool,
    /// How wide it is, or how tall.
    pub size: f32,
}

/// A file that was open.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenTab {
    /// Its path in the game.
    pub path: String,
    /// The page it was on, by its number.
    pub page: u32,
    /// Whether it was the one that was seen there.
    pub is_shown: bool,
}

/// How letters are, where somebody has said so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letters {
    /// The name of the font.
    pub family: Option<String>,
    /// How large they are, in points.
    pub size: Option<f32>,
    /// How heavy they are: 400 is regular and 700 bold.
    pub weight: Option<f32>,
    /// How tall a line is, for each point of the size.
    pub line: Option<f32>,
}

/// How code is written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coding {
    /// Whether a line that is too long goes on in the next one.
    pub wraps: bool,
    /// Whether a program is formatted when it is saved.
    pub is_formatted: bool,
    /// Whether a bracket or a quote that is typed gets its other half.
    pub closes_pairs: bool,
    /// Whether lines go down from what begins a block to what ends it.
    pub has_guides: bool,
    /// Whether the lines that a part is in stay at the top.
    pub has_headings: bool,
    /// Whether the whole text is beside itself, as small as it can be.
    pub has_map: bool,
    /// Whether it is suggested what could be written, while somebody does.
    pub suggests: bool,
    /// Whether what a call takes is shown while it is written.
    pub shows_calls: bool,
    /// Whether it is said what a name is that the pointer rests on, without a key that asks.
    pub explains: bool,
    /// Whether what is wrong is said at the end of its line.
    pub says_problems: bool,
    /// Whether the colours that are written in a line are shown at its end.
    pub has_colors: bool,
    /// Whether what is written gets the import that it needs.
    pub adds_imports: bool,
    /// How many spaces a level of indentation is.
    pub indent_size: usize,
    /// Whether it is a tab instead.
    pub has_tabs: bool,
    /// Whether that is as it is in a file already, if its lines say so.
    pub finds_indent: bool,
    /// Whether the blanks at the ends of lines are taken out when a file is saved.
    pub trims: bool,
    /// Whether a file ends with a new line when it is saved.
    pub ends_lines: bool,
}

impl Default for Coding {
    fn default() -> Coding {
        Coding {
            wraps: false,
            is_formatted: false,
            closes_pairs: true,
            has_guides: true,
            has_headings: true,
            has_map: true,
            suggests: true,
            shows_calls: true,
            explains: false,
            says_problems: true,
            has_colors: true,
            adds_imports: true,
            indent_size: Indent::default().size(),
            has_tabs: false,
            finds_indent: true,
            trims: false,
            ends_lines: false,
        }
    }
}

impl Coding {
    /// How a file is indented that doesn't say so itself.
    pub fn indent(&self) -> Indent {
        if self.has_tabs { Indent::TABS } else { Indent::spaces(self.indent_size) }
    }

    /// Each of them, with its name in the file.
    fn all(&mut self) -> [(&'static str, &mut bool); 16] {
        [
            ("code-word-wrap", &mut self.wraps),
            ("code-format-on-save", &mut self.is_formatted),
            ("code-auto-close", &mut self.closes_pairs),
            ("code-indent-guides", &mut self.has_guides),
            ("code-sticky-scroll", &mut self.has_headings),
            ("code-minimap", &mut self.has_map),
            ("code-suggestions", &mut self.suggests),
            ("code-parameter-hints", &mut self.shows_calls),
            ("code-hover-documentation", &mut self.explains),
            ("code-inline-problems", &mut self.says_problems),
            ("code-color-swatches", &mut self.has_colors),
            ("code-auto-import", &mut self.adds_imports),
            ("code-tabs", &mut self.has_tabs),
            ("code-detect-indentation", &mut self.finds_indent),
            ("code-trim-whitespace", &mut self.trims),
            ("code-final-newline", &mut self.ends_lines),
        ]
    }
}

/// How large the interface can be, in percent.
pub const INTERFACE_SIZES: [u16; 7] = [100, 110, 125, 140, 160, 180, 200];

/// Everything that is remembered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Dark or light, if it isn't to be what the system is.
    pub is_dark: Option<bool>,
    /// What the color theme is called that is used while it is light, if it isn't the first one.
    pub light_theme: Option<String>,
    /// The same while it is dark.
    pub dark_theme: Option<String>,
    /// What the icon of the app is called, if it isn't the one that it comes with.
    pub app_icon: Option<String>,
    /// How large the interface is, in percent, if it isn't as large as the system says.
    pub interface_size: Option<u16>,
    /// Whether a game is listed as its files, and not as its resources.
    pub shows_files: bool,
    /// The letters of the interface, of which only the font can be another.
    pub interface_letters: Letters,
    /// The letters of code.
    pub code_letters: Letters,
    /// The letters of what a game prints.
    pub output_letters: Letters,
    /// The letters of the terminal, where they aren't those of what a game prints.
    pub terminal_letters: Letters,
    /// What is started in the terminal, with its arguments, if it isn't the shell somebody has.
    pub shell: Option<String>,
    /// What the cursor of the terminal looks like, unless a program says so.
    pub cursor: Shape,
    /// How code is written in.
    pub code: Coding,
    /// Whether files are saved a moment after they were changed.
    pub is_saving: bool,
    /// Whether it starts with the last game.
    pub reopens_game: bool,
    /// Whether it does so the next time only, as it was started again in the middle of something.
    pub is_coming_back: bool,
    /// Whether new versions are only looked for when somebody asks.
    pub holds_updates: bool,
    /// Whether betas are found too. Nobody has said so if it is none.
    pub takes_betas: Option<bool>,
    /// Whether it starts without the splash over the last game.
    pub hides_splash: bool,
    /// Whether a game is played in a tab instead of a window of its own.
    pub plays_in_tab: bool,
    /// The left side of the window.
    pub sidebar: Option<Side>,
    /// The right side.
    pub panel: Option<Side>,
    /// What is under the page. It is open if it opens by itself when a game prints something.
    pub output: Option<Side>,
    /// Which panels are where.
    pub panels: Panels,
    /// Where the windows beside the main one were, by their names.
    pub windows: BTreeMap<String, Frame>,
    /// Whether the main window filled the screen.
    pub fills_screen: bool,
    /// The page of the settings that was seen last, if it isn't the first.
    pub page: Option<String>,
    /// Another Lumen than the one that is a part of the editor, for whoever works on it.
    pub lumen: Option<PathBuf>,
    /// The app that images are edited in, if it isn't the one that the system has for them.
    pub image_editor: Option<PathBuf>,
    /// The folder that new games are made in.
    pub games_folder: Option<PathBuf>,
    /// What a game was built as the last time, as words.
    pub builds: Option<String>,
    /// The folder that builds go into.
    pub builds_folder: Option<PathBuf>,
    /// The games that were open, the last one first.
    pub games: Vec<PathBuf>,
    /// The files of the last game that were open, in order.
    pub tabs: Vec<OpenTab>,
    /// How the pages were beside each other.
    pub pages: Pages,
}

impl Settings {
    /// The file they are in, on this system.
    pub fn place() -> Option<PathBuf> {
        let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|it| it.is_absolute());
        let folder = if cfg!(windows) {
            var("APPDATA")?
        } else if cfg!(target_os = "macos") {
            var("HOME")?.join("Library/Application Support")
        } else {
            var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
        };
        Some(folder.join("Lumen Studio").join("settings"))
    }

    /// Reads them. What can't be read is as it is at the first start.
    pub fn read(file: &Path) -> Settings {
        fs::read_to_string(file).map(|text| Settings::parse(&text)).unwrap_or_default()
    }

    /// Writes them beside the file and puts that in its place, so that it is never half there.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = file.with_extension(format!("part{}", std::process::id()));
        fs::write(&part, self.text())?;
        fs::rename(&part, file)
    }

    /// Puts a game at the start of the list.
    pub fn remember(&mut self, game: &Path) {
        self.games.retain(|other| other != game);
        self.games.insert(0, game.to_owned());
        self.games.truncate(MOST_GAMES);
    }

    fn parse(text: &str) -> Settings {
        let mut settings = Settings::default();
        // Where the panels are is only known once every side has been read.
        let (mut docks, mut hidden, mut has_docks) = ([""; 3], "", false);
        let mut windows = "";
        let mut page = 0;
        for line in text.lines() {
            // A name that isn't known was written by a newer version.
            let Some((name, value)) = line.split_once(' ') else { continue };
            match name {
                "theme" => settings.is_dark = Some(value == "dark"),
                "light-theme" => settings.light_theme = Some(value.to_owned()),
                "dark-theme" => settings.dark_theme = Some(value.to_owned()),
                "interface-size" => {
                    let size = value.parse().ok().filter(|it| INTERFACE_SIZES.contains(it));
                    settings.interface_size = size;
                }
                "app-icon" => settings.app_icon = Some(value.to_owned()),
                "list-game" => settings.shows_files = value == "files",
                "code-tab-size" => {
                    let size = value.parse().ok().filter(|it| Indent::SIZES.contains(it));
                    settings.code.indent_size = size.unwrap_or(settings.code.indent_size);
                }
                "auto-save" => settings.is_saving = value == "on",
                "start" => settings.reopens_game = value == "last-game",
                "start-once" => settings.is_coming_back = value == "last-game",
                "updates" => settings.holds_updates = value == "off",
                "betas" => settings.takes_betas = Some(value == "on"),
                "welcome" => settings.hides_splash = value == "off",
                "run" => settings.plays_in_tab = value == "tab",
                "left-side" => settings.sidebar = side(value),
                "right-side" => settings.panel = side(value),
                "bottom-side" => settings.output = side(value),
                "terminal-shell" => settings.shell = Some(value.to_owned()),
                "terminal-cursor" => {
                    let known = CURSORS.iter().find(|it| it.1 == value);
                    settings.cursor = known.map_or(Shape::default(), |it| it.0);
                }
                "lumen" => settings.lumen = Some(value.into()),
                "image-editor" => settings.image_editor = Some(value.into()),
                "games-folder" => settings.games_folder = Some(value.into()),
                "builds" => settings.builds = Some(value.to_owned()),
                "builds-folder" => settings.builds_folder = Some(value.into()),
                "game" if settings.games.len() < MOST_GAMES => settings.games.push(value.into()),
                "tab" | "shown-tab" => {
                    let is_shown = name == "shown-tab";
                    settings.tabs.push(OpenTab { path: value.to_owned(), page, is_shown });
                }
                "page" => page = value.parse().unwrap_or(0),
                "pages" => settings.pages = Pages::parse(value).unwrap_or_default(),
                "hidden-panels" => (hidden, has_docks) = (value, true),
                "panel-windows" => windows = value,
                "window-size" => settings.fills_screen = value == "full",
                "settings-page" => settings.page = Some(value.to_owned()),
                "window" => {
                    if let Some((name, frame)) = value.split_once(' ')
                        && let Some(frame) = Frame::parse(frame)
                    {
                        settings.windows.insert(name.to_owned(), frame);
                    }
                }
                _ if let Some(at) = DOCKS.iter().position(|it| it.1 == name) => {
                    (docks[at], has_docks) = (value, true);
                }
                _ => {
                    settings.read_letters(name, value);
                    for (_, is_on) in settings.code.all().into_iter().filter(|it| it.0 == name) {
                        *is_on = value == "on";
                    }
                }
            }
        }
        if has_docks {
            settings.panels = Panels::parse(docks, hidden);
        }
        windows.split(' ').filter_map(Panel::of).for_each(|it| settings.panels.part(it));
        settings
    }

    /// Reads a line such as `code-font Menlo` or `console-size 13`.
    fn read_letters(&mut self, name: &str, value: &str) {
        let letters = match name.split_once('-') {
            Some(("interface", what)) => Some((&mut self.interface_letters, what)),
            Some(("code", what)) => Some((&mut self.code_letters, what)),
            Some(("console", what)) => Some((&mut self.output_letters, what)),
            Some(("terminal", what)) => Some((&mut self.terminal_letters, what)),
            _ => None,
        };
        let number = || value.parse().ok().filter(|it: &f32| it.is_finite());
        match letters {
            Some((letters, "font")) => letters.family = Some(value.to_owned()),
            Some((letters, "size")) => letters.size = number(),
            Some((letters, "weight")) => letters.weight = number(),
            Some((letters, "line")) => letters.line = number(),
            _ => {}
        }
    }

    fn text(&self) -> String {
        let mut text = String::new();
        let mut add = |name: &str, value: &str| {
            // A path can have a line end in it, and is better forgotten than read wrong.
            if !value.contains(['\n', '\r']) {
                text.push_str(&format!("{name} {value}\n"));
            }
        };
        if let Some(is_dark) = self.is_dark {
            add("theme", if is_dark { "dark" } else { "light" });
        }
        for (name, theme) in [("light-theme", &self.light_theme), ("dark-theme", &self.dark_theme)]
        {
            if let Some(theme) = theme {
                add(name, theme);
            }
        }
        if let Some(size) = self.interface_size {
            add("interface-size", &size.to_string());
        }
        if let Some(icon) = &self.app_icon {
            add("app-icon", icon);
        }
        if self.shows_files {
            add("list-game", "files");
        }
        for (name, letters) in [
            ("interface", &self.interface_letters),
            ("code", &self.code_letters),
            ("console", &self.output_letters),
            ("terminal", &self.terminal_letters),
        ] {
            if let Some(family) = &letters.family {
                add(&format!("{name}-font"), family);
            }
            let numbers =
                [("size", letters.size), ("weight", letters.weight), ("line", letters.line)];
            for (what, number) in numbers {
                if let Some(number) = number {
                    add(&format!("{name}-{what}"), &number.to_string());
                }
            }
        }
        let (mut code, mut first) = (self.code, Coding::default());
        for ((name, is_on), (_, was_on)) in code.all().into_iter().zip(first.all()) {
            if is_on != was_on {
                add(name, if *is_on { "on" } else { "off" });
            }
        }
        if code.indent_size != first.indent_size {
            add("code-tab-size", &code.indent_size.to_string());
        }
        if let Some(shell) = &self.shell {
            add("terminal-shell", shell);
        }
        if let Some((_, name)) =
            CURSORS.iter().find(|it| it.0 == self.cursor && it.0 != Shape::Block)
        {
            add("terminal-cursor", name);
        }
        if self.is_saving {
            add("auto-save", "on");
        }
        if self.reopens_game {
            add("start", "last-game");
        }
        if self.is_coming_back {
            add("start-once", "last-game");
        }
        if self.holds_updates {
            add("updates", "off");
        }
        if let Some(takes_betas) = self.takes_betas {
            add("betas", if takes_betas { "on" } else { "off" });
        }
        if self.hides_splash {
            add("welcome", "off");
        }
        if self.plays_in_tab {
            add("run", "tab");
        }
        for (name, side) in
            [("left-side", self.sidebar), ("right-side", self.panel), ("bottom-side", self.output)]
        {
            if let Some(Side { is_open, size }) = side {
                add(name, &format!("{} {size}", if is_open { "open" } else { "closed" }));
            }
        }
        if self.panels != Panels::default() {
            for (dock, name) in DOCKS {
                add(name, &self.panels.text(dock));
            }
            add("hidden-panels", &self.panels.hidden());
            if !self.panels.apart().is_empty() {
                add("panel-windows", &self.panels.windows());
            }
        }
        for (name, frame) in &self.windows {
            add("window", &format!("{name} {}", frame.text()));
        }
        if self.fills_screen {
            add("window-size", "full");
        }
        if let Some(page) = &self.page {
            add("settings-page", page);
        }
        if let Some(builds) = &self.builds {
            add("builds", builds);
        }
        let paths = [
            ("lumen", &self.lumen),
            ("image-editor", &self.image_editor),
            ("games-folder", &self.games_folder),
            ("builds-folder", &self.builds_folder),
        ];
        let paths = paths.into_iter().filter_map(|(name, path)| Some((name, path.as_ref()?)));
        for (name, path) in paths.chain(self.games.iter().map(|game| ("game", game))) {
            if let Some(path) = path.to_str() {
                add(name, path);
            }
        }
        if self.pages != Pages::default() {
            add("pages", &self.pages.text());
        }
        let mut page = 0;
        for tab in &self.tabs {
            if std::mem::replace(&mut page, tab.page) != tab.page {
                add("page", &tab.page.to_string());
            }
            add(if tab.is_shown { "shown-tab" } else { "tab" }, &tab.path);
        }
        text
    }
}

/// Where a window is on the desktop, in pixels, and how many of those a point has there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The corner at the top left.
    pub at: (i32, i32),
    /// How large what is in it is.
    pub size: (u32, u32),
    /// How many pixels a point has.
    pub scale: f64,
}

impl Frame {
    fn text(self) -> String {
        let ((x, y), (wide, tall), scale) = (self.at, self.size, self.scale);
        format!("{x} {y} {wide} {tall} {scale}")
    }

    fn parse(text: &str) -> Option<Frame> {
        let mut words = text.split(' ');
        let at = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let size = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let scale = words.next()?.parse().ok().filter(|it| (0.25..=16.0).contains(it))?;
        Some(Frame { at, size, scale })
    }
}

fn side(value: &str) -> Option<Side> {
    let (is_open, size) = value.split_once(' ')?;
    let size = size.parse().ok().filter(|size: &f32| size.is_finite())?;
    Some(Side { is_open: is_open == "open", size })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::Spot;

    #[test]
    fn are_read_as_they_were_written() {
        let mut panels = Panels::default();
        panels.put(Panel::Files, Spot::Own { dock: Dock::Right, at: 1 });
        panels.hide(Panel::Problems);
        panels.part(Panel::Output);
        let mut settings = Settings {
            builds: Some("mac windows".to_owned()),
            builds_folder: Some("/tmp/My Builds".into()),
            panels,
            windows: [(
                "output".to_owned(),
                Frame { at: (-1200, 40), size: (900, 500), scale: 1.5 },
            )]
            .into(),
            fills_screen: true,
            page: Some("Code Editor".to_owned()),
            is_dark: Some(false),
            dark_theme: Some("Rosé Pine".to_owned()),
            app_icon: Some("Pixel".to_owned()),
            interface_size: Some(125),
            shows_files: true,
            code_letters: Letters {
                family: Some("A Font".to_owned()),
                size: Some(13.5),
                weight: Some(300.0),
                line: Some(1.5),
            },
            output_letters: Letters { size: Some(11.0), ..Letters::default() },
            terminal_letters: Letters { line: Some(1.1), ..Letters::default() },
            shell: Some("/a folder/fish --private".to_owned()),
            cursor: Shape::Beam,
            code: Coding {
                wraps: true,
                has_guides: false,
                indent_size: 3,
                has_tabs: true,
                adds_imports: false,
                ..Coding::default()
            },
            is_saving: true,
            reopens_game: true,
            is_coming_back: true,
            holds_updates: true,
            takes_betas: Some(false),
            hides_splash: true,
            plays_in_tab: true,
            sidebar: Some(Side { is_open: false, size: 256.5 }),
            lumen: Some("/a folder/lumen".into()),
            image_editor: Some("/Applications/Aseprite.app".into()),
            tabs: [("main.gs", 0, false), ("a b/hero.png", 0, true), ("town.map", 3, true)]
                .map(|(path, page, is_shown)| OpenTab { path: path.to_owned(), page, is_shown })
                .into(),
            pages: Pages::parse("across 0.4 0 3").unwrap(),
            ..Settings::default()
        };
        for game in ["/one", "/a game", "/one"] {
            settings.remember(Path::new(game));
        }
        assert_eq!(settings.games, [Path::new("/one"), Path::new("/a game")]);
        let folder = std::env::temp_dir().join(format!("lumen-settings-{}", std::process::id()));
        let file = folder.join("deep/settings");
        assert_eq!(Settings::read(&file), Settings::default());
        settings.write(&file).unwrap();
        assert_eq!(Settings::read(&file), settings);
        assert_eq!(fs::read_dir(folder.join("deep")).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let text = "left-side open NaN\nright-side wide\nmoon full\n\nbottom-side open 200\ncode-tab-size 0\n\
             game /one\n";
        let expected = Settings {
            output: Some(Side { is_open: true, size: 200.0 }),
            games: vec!["/one".into()],
            ..Settings::default()
        };
        assert_eq!(Settings::parse(text), expected);
    }

    #[test]
    fn only_so_many_games_are_remembered() {
        let mut settings = Settings::default();
        for at in 0..30 {
            settings.remember(Path::new(&format!("/{at}")));
        }
        assert_eq!((settings.games.len(), &*settings.games[0]), (MOST_GAMES, Path::new("/29")));
    }
}
