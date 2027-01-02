//! What the app remembers while it is open, and what can be done to it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen::live::link::{self, ADDRESS, ToEditor};
use lumen::live::screen::SCREEN;
use rune::{
    ColorScheme, FileDialogOptions, Key, KeyEvent, PointerPress, PopupItem, PopupMenu, TextEdit,
    Tx, Waker,
};
use rune_kit::shell::PaneState;
use rune_kit::{CellCoord, CopyButton, CopyButtonState, GridEditState, Hsv, SelectState};
use studio_core::code::{Ask, Change, Problem};
use studio_core::docs::Docs;
use studio_core::library::is_pack;
use studio_core::map::{self, MapTool, Source, Stamp};
use studio_core::print::{NoteKind, Output, Place, Said, place_in};
use studio_core::sprite::{Adjust, Area, Begin, Image, Mask, Reference, Slice, Tool};
use studio_core::{
    Changed, Dock, Edge, End, File, Kind, Letters, OpenTab, Panel, Player, Project, Run, Settings,
    Side, Spot, Start, folders_of, home, new_game, why_not,
};

use crate::act;
use crate::app_icon::AppIcon;
use crate::art::{self, Art, Asking, Editor, Going, Popup};
use crate::building::{Building, Made};
use crate::camera::Camera;
use crate::chatting::{self, Chatting};
use crate::checking::Checking;
use crate::commands::Command;
use crate::comparing::Comparing;
use crate::docks::{Moving, Sides};
use crate::docs;
use crate::explorer::{self, Explorer, Naming};
use crate::files::{self, Content, Opened};
use crate::finding::Finding;
use crate::fixing::Fixing;
use crate::font_act;
use crate::fonts::{self, SIZES, Use};
use crate::lettering::{self, Lettering};
use crate::library::{self, Library, Looked};
use crate::live::{self, Live};
use crate::map_act;
use crate::maps::{Listed, MapArt, MapPopup};
use crate::menus;
use crate::new_tab::{self, NewTab};
use crate::objects::Objects;
use crate::outside::Outside;
use crate::page_act;
use crate::particle_act;
use crate::particles::templates::Template;
use crate::particles::{self, ParticleArt, ParticleEditor};
use crate::picking::Picking;
use crate::pictures::Pictures;
use crate::pixel_fonts::{First, FontArt, FontEditor};
use crate::playing::{self, Screen};
use crate::previewing::Previewing;
use crate::renaming::Renaming;
use crate::resources::Resources;
use crate::saving::Bar;
use crate::searching::Searching;
use crate::song::{self, SongArt};
use crate::song_act;
use crate::sound::Sound;
use crate::specimen::{self, FontView, Specimen};
use crate::suggesting::Suggesting;
use crate::tabs::{Shown, Tabs, To};
use crate::terminal::Shell;
use crate::text::TextEditor;
use crate::text_act;
use crate::themes::Theme;
use crate::updating::{State, Updating};
use crate::view;
use crate::view::palette;
use crate::view::panels::output;
use crate::view::settings::Page;
use crate::view::viewport::Sight;
use crate::windows::{Beside, Windows};

/// How wide the sides are to begin with, and how tall what is under the page is.
const SIDEBAR: Side = Side { is_open: true, size: 232.0 };
const PANEL: Side = Side { is_open: true, size: 264.0 };
const OUTPUT: Side = Side { is_open: true, size: 280.0 };
/// How often something that changes by itself is looked at.
const SOON: Duration = Duration::from_millis(33);
/// For how long after a report there can be more of what was printed before it.
const LATE: Duration = Duration::from_secs(1);

/// What lies over the window until it is done with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// The list of files and commands.
    Palette,
    /// The color themes, each of which is seen while it is the one that is chosen.
    Themes,
    NewGame,
    /// A `.lumen` file is opened.
    Package,
    NewSprite,
    NewTiles,
    NewMap,
    NewSound,
    NewSong,
    NewParticles,
    NewFont,
    /// Somebody who can be talked to is added to the chat.
    Provider,
    /// Something from a pack goes into the game.
    Taking,
    /// The files of the game go into the folders of Lumen.
    Organizing,
    /// What is seen first: the last games, and where to begin.
    Splash,
}

/// The state of the window.
pub struct App {
    pub project: Option<Project>,
    /// Why the last thing that was tried didn't work.
    pub problem: Option<String>,
    /// The files that are open.
    pub tabs: Tabs,
    /// What is being done in the list of files.
    pub explorer: Explorer,
    /// The packs that somebody takes things from.
    pub library: Library,
    /// What the menu bar says now.
    pub menus: Vec<(&'static str, Vec<menus::Line>)>,
    /// The menu of a field, where the system draws none.
    pub field_menu: Option<(PointerPress, PopupMenu)>,
    /// What is typed in the new tab.
    pub new_tab: NewTab,
    /// What the fonts are tried with.
    pub specimen: Specimen,
    /// The tab whose menu is open, and where that is.
    pub tab_menu: Option<(String, PointerPress)>,
    /// The pictures of the page of Markdown that is open.
    pub pictures: Pictures,
    pub is_more_open: bool,
    /// The file that is to be seen in the list of files.
    reveal: Option<String>,
    /// The folders that are open in the tree.
    pub folders: HashSet<String>,
    pub is_menu_open: bool,
    /// The left side, the right one and what is under the page, as somebody has set them. `left`,
    /// `right` and `is_open` say what is seen of them.
    pub sidebar: PaneState,
    pub panel: PaneState,
    pub is_output_open: bool,
    /// How tall what is under the page is.
    pub output: f32,
    /// The panel that is being moved.
    pub moving: Moving,
    pub previewing: Previewing,
    /// The files that name the one that is seen, and which that is.
    pub used: Option<(String, Vec<(File, usize)>)>,
    /// The panel that was seen where the game is now.
    pub before_game: Option<Panel>,
    /// How large the window was when it was drawn last, and whether it was dark.
    pub width: Cell<f32>,
    /// How many times as large as usual the window is drawn, and how large it should be.
    pub zoom: Cell<view::Zoom>,
    pub interface: Cell<f32>,
    pub height: Cell<f32>,
    pub theme: Cell<&'static Theme>,
    /// How its sides were then.
    pub sides: RefCell<Sides>,
    /// When it was looked last whether something has changed, in seconds.
    pub time: f64,
    /// Whether that was dark before the list of themes was opened.
    pub was_dark: bool,
    /// The example of a page that was copied last, and for how long that is said.
    pub example: (String, CopyButtonState),
    /// The colour that was copied last.
    pub copied: Option<[u8; 4]>,
    pub over: Option<Over>,
    /// What is typed into what lies over the window.
    pub typed: TextEdit,
    /// Which row of the palette is chosen.
    pub chosen: usize,
    /// What a new game is to start with, and why it can't be made.
    pub start: Start,
    pub no_game: Option<String>,
    /// The files that are to be closed once it is said what becomes of their changes.
    pub closing: Option<Vec<String>>,
    /// What the pointer is over that can be moved and drawn larger, beside what the page itself
    /// shows, and the path of the file that was seen then.
    pub pointed: Option<(Sight, String)>,
    /// How the tools for sprites are set, and those for maps.
    pub art: Art,
    pub map_art: MapArt,
    pub song_art: SongArt,
    pub particle_art: ParticleArt,
    pub font_art: FontArt,
    /// What is looked for in the text that is seen, and what is wrong in the programs.
    pub finding: Finding,
    pub searching: Searching,
    /// What there is to read: about Lumen, and about the game that is open.
    pub docs: Arc<Docs>,
    /// Giving a name in the code another, and finding its uses.
    pub renaming: Renaming,
    /// The colour in the code that is being changed.
    pub picking: Option<Picking>,
    pub checking: Checking,
    /// The classes of the game that an object of a map can be made of.
    pub objects: Objects,
    /// What its resources use of each other.
    pub resources: Resources,
    /// Which files were changed since the last commit.
    pub comparing: Comparing,
    /// The chat with a language model.
    pub chatting: Chatting,
    /// What is wrong in every program of the game, by their paths.
    pub problems: BTreeMap<String, Vec<Problem>>,
    pub suggesting: Suggesting,
    pub fixing: Fixing,
    /// Whether the menu is open that says how a text is indented.
    pub has_indents: bool,
    /// The drawings that were lent to maps last, by how far each of them was.
    pub lent: Vec<(String, u64)>,
    /// The tiles that were copied last.
    pub clip: Option<Stamp>,
    /// The game that runs, what it printed, and how the last one ended.
    run: Option<Run>,
    pub printed: Output,
    /// The shell in the folder of the game.
    pub terminal: Shell,
    pub end: Option<End>,
    /// What is known of the game that runs, and what was changed in it.
    pub live: Option<Live>,
    /// The images that somebody edits in another app.
    pub outside: Outside,
    /// What the game shows, if it is played in a tab.
    pub screen: Option<Screen>,
    /// The lists of words in the game's panels.
    pub selects: HashMap<String, SelectState>,
    /// The text of the game that is being changed.
    pub value: TextEdit,
    /// The line of Ghost that is typed for the game, the ones before it, and which of those is
    /// shown again.
    pub line: TextEdit,
    lines: Vec<String>,
    line_at: usize,
    /// The report that is to be shown next.
    led_to: Option<(usize, u8)>,
    /// The last report, and when it was heard.
    last_report: Option<(usize, Instant)>,
    /// Whether the output opens by itself. It doesn't once somebody has closed it.
    pub wants_output: bool,
    pub settings: Settings,
    /// The page of the settings that was open last.
    pub page: Page,
    /// The grid of no table, for what asks after one was closed.
    pub no_grid: GridEditState,
    /// The pages of the settings that were open before it, and those that were gone back from.
    pub pages_before: Vec<Page>,
    pub pages_after: Vec<Page>,
    /// What is typed to find one.
    pub asked: TextEdit,
    /// How wide their window is, and how large it is drawn.
    pub settings_width: Cell<f32>,
    /// Whether the window that is drawn is the one in front.
    pub is_in_front: Cell<bool>,
    pub settings_zoom: Cell<view::Zoom>,
    /// What is typed to find a font.
    pub sought: TextEdit,
    /// Whether the settings show the dark themes, once somebody has said so.
    pub sees_dark: Option<bool>,
    /// The shell that is typed in the settings.
    pub shell: TextEdit,
    /// Whether the weights of the letters of code are shown, of what is printed, and of the
    /// terminal.
    pub weights: [SelectState; 3],
    /// Where they are kept, and what is there.
    pub settings_file: Option<PathBuf>,
    kept: Settings,
    /// The build of the game that is asked for or runs, or how it went.
    pub building: Option<Building>,
    /// The windows beside the main one.
    pub windows: Windows,
    /// How wide each panel is that has one.
    pub apart_width: Cell<[f32; Panel::ALL.len()]>,
    /// The `.lumen` file that is being opened.
    pub package: Option<PathBuf>,
    /// Whether the window has been told if it is dark.
    is_dressed: bool,
    /// Whether something changed by itself when it was looked at last.
    was_moving: bool,
    waker: Option<Waker>,
    /// What is known of newer versions of the app.
    pub updating: Updating,
}

impl App {
    /// Closes the menus that commands are in, as nothing but the app knows that one was chosen.
    pub fn close_menus(&mut self) {
        self.is_menu_open = false;
        self.is_more_open = false;
        self.tab_menu = None;
        self.explorer.menu = None;
        self.moving.menu = None;
    }

    /// The app as it starts, with the folder it was given or the last game.
    pub fn start() -> App {
        let file = Settings::place();
        let mut settings = file.as_deref().map(Settings::read).unwrap_or_default();
        // Whoever started it again for a new version was in the middle of a game.
        let is_coming_back = std::mem::take(&mut settings.is_coming_back);
        let reopens = settings.reopens_game || is_coming_back;
        let last = settings.games.first().filter(|_| reopens);
        let last = last.filter(|game| game.join("main.gs").is_file()).cloned();
        let mut app = App::new(settings, file);
        app.updating = Updating::at_start();
        if is_coming_back {
            app.forget_coming_back();
        }
        let named = rune::extra_args().first().map(PathBuf::from);
        // A package has to be put into a folder first, which is asked for.
        let package = named.clone().filter(|it| lumen::archive::is_archive(it) && it.is_file());
        let is_named = named.is_some();
        if let Some(folder) = named.filter(|_| package.is_none()).or(last) {
            app.open_project(&folder);
        }
        // Whoever says what to open wants to see that, and so does who comes back to it.
        if !is_named && !is_coming_back {
            app.over = view::splash::at_start(&app);
        }
        if let Some(package) = package {
            app.over = Some(Over::Package);
            app.offer_package(&package);
        }
        app
    }

    /// The app without a game.
    pub fn new(settings: Settings, settings_file: Option<PathBuf>) -> App {
        let pane = |side: Option<Side>, first: Side, from, to| {
            let side = side.unwrap_or(first);
            let mut pane = PaneState::new(side.size.clamp(from, to)).range(from, to);
            pane.set_open(side.is_open);
            pane
        };
        let output = settings.output.unwrap_or(OUTPUT);
        let shell = TextEdit::new(settings.shell.as_deref().unwrap_or_default());
        let page = settings.page.as_deref().and_then(Page::of);
        App {
            project: None,
            problem: None,
            tabs: Tabs::default(),
            explorer: Explorer::default(),
            new_tab: NewTab::default(),
            specimen: Specimen::default(),
            menus: Vec::new(),
            field_menu: None,
            tab_menu: None,
            pictures: Pictures::new(),
            is_more_open: false,
            reveal: None,
            folders: HashSet::new(),
            is_menu_open: false,
            sidebar: pane(settings.sidebar, SIDEBAR, 180.0, 560.0),
            panel: pane(settings.panel, PANEL, 200.0, 640.0),
            is_output_open: false,
            output: output.size,
            width: Cell::new(f32::INFINITY),
            zoom: Cell::default(),
            interface: Cell::new(1.0),
            height: Cell::new(f32::INFINITY),
            theme: Cell::new(Theme::named(None, false)),
            sides: RefCell::default(),
            time: 0.0,
            was_dark: false,
            moving: Moving::default(),
            previewing: Previewing::default(),
            used: None,
            before_game: None,
            example: Default::default(),
            copied: None,
            over: None,
            typed: TextEdit::new(""),
            chosen: 0,
            start: Start::Player,
            no_game: None,
            closing: None,
            pointed: None,
            art: Art::default(),
            map_art: MapArt::default(),
            song_art: SongArt::default(),
            particle_art: ParticleArt::default(),
            font_art: FontArt::default(),
            finding: Finding::default(),
            searching: Searching::default(),
            docs: Arc::clone(docs::docs()),
            renaming: Renaming::default(),
            picking: None,
            suggesting: Suggesting::default(),
            fixing: Fixing::default(),
            has_indents: false,
            checking: Checking::default(),
            objects: Objects::default(),
            resources: Resources::default(),
            comparing: Comparing::default(),
            library: Library::default(),
            chatting: Chatting::new(settings_file.as_deref()),
            problems: BTreeMap::new(),
            lent: Vec::new(),
            clip: None,
            run: None,
            printed: Output::default(),
            terminal: Shell::default(),
            end: None,
            live: None,
            outside: Outside::default(),
            screen: None,
            selects: HashMap::new(),
            value: TextEdit::new(""),
            line: TextEdit::new(""),
            lines: Vec::new(),
            line_at: 0,
            led_to: None,
            last_report: None,
            wants_output: output.is_open,
            kept: settings.clone(),
            settings,
            page: page.unwrap_or_default(),
            no_grid: GridEditState::new(),
            asked: TextEdit::new(""),
            settings_width: Cell::default(),
            is_in_front: Cell::new(true),
            settings_zoom: Cell::default(),
            pages_before: Vec::new(),
            pages_after: Vec::new(),
            sought: TextEdit::new(""),
            sees_dark: None,
            shell,
            weights: [SelectState::new(); 3],
            settings_file,
            building: None,
            windows: Windows::default(),
            apart_width: Cell::default(),
            package: None,
            is_dressed: false,
            was_moving: false,
            waker: None,
            updating: Updating::default(),
        }
    }

    /// Takes what a thread uses to say that there is something new.
    pub fn set_up(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// What a thread is to call when it has something new.
    pub fn waker(&self) -> Option<Waker> {
        self.waker.clone()
    }

    /// Looks at what changes by itself: a game that runs, and a sound that plays.
    pub fn poll(&mut self, time: f64, tx: &mut Tx) -> bool {
        self.time = time;
        if !self.is_dressed {
            self.is_dressed = true;
            if self.settings.is_dark.is_some() {
                self.dress(tx);
            }
            if [Use::Interface, Use::Code]
                .iter()
                .any(|it| it.letters(&self.settings).family.is_some())
            {
                self.use_fonts(tx);
            }
        }
        self.follow_menus();
        let was_told = self.follow_windows(tx);
        if let Some(path) = self.reveal.take() {
            let home = self.home(Panel::Files);
            self.in_window(home, tx, |tx| tx.scroll_into_view_in("list", path));
        }
        // The output has been drawn with the report in it by now. It is read from its start,
        // however long it is.
        let led = self.led_to.take();
        if let Some((at, times)) = led {
            let home = self.home(Panel::Output);
            self.in_window(home, tx, move |tx| tx.scroll_key_to(output::name(at), 4.0));
            // How tall it is isn't known before it has been drawn, and there may not have been
            // room for its start at the top until then.
            if times > 0 {
                self.led_to = Some((at, times - 1));
                tx.wake_after(Duration::ZERO);
            }
        }
        // First what the game says of itself, so that its last words aren't lost when it ends.
        let has_told = self.follow_game(tx);
        let has_heard = self.listen(tx)
            | has_told
            | self.follow_checking(tx)
            | self.follow_comparing()
            | self.follow_library(tx)
            | self.follow_build()
            | self.follow_update(tx)
            | self.follow_searching(tx)
            | self.follow_renaming(tx)
            | self.follow_chat(tx)
            | self.follow_arrows(tx)
            | self.follow_terminal(tx)
            | self.follow_suggesting(tx)
            | self.follow_writing(tx);
        let has_taken = self.follow_outside(false);
        if self.has_outside() {
            tx.wake_after(Duration::from_secs(1));
        }
        self.save_alone(tx);
        self.follow_page(tx);
        let has_lent = self.lend_again();
        let is_moving = self.on_any(|app| {
            let is_song = app.song().is_some_and(song::SongEditor::is_moving);
            if is_song {
                app.change_song(song::SongEditor::look);
                tx.wake_after(Duration::from_millis(16));
            }
            is_song | app.sound().is_some_and(|it| it.heard().is_none() || it.is_playing())
        });
        let has_particles = self.follow_particles(time);
        if has_particles {
            tx.wake_after(Duration::from_millis(16));
        }
        if is_moving {
            tx.wake_after(SOON);
        }
        // What has just come to rest is drawn once more, and so is a report that was led to: only
        // then is it known how tall it is.
        let is_drawn = self.go_on(tx) | self.example.1.poll(tx.clock());
        led.is_some()
            | has_taken
            | is_drawn
            | was_told
            | has_lent
            | has_heard
            | has_particles
            | is_moving
            | std::mem::replace(&mut self.was_moving, is_moving)
    }

    /// Ends what runs, and keeps the settings. The window is closing.
    pub fn close(&mut self) {
        self.windows.is_ending = true;
        self.leave_build();
        self.run = None;
        self.live = None;
        self.terminal = Shell::default();
        self.end_chats();
        self.put_all_aside();
        self.keep_settings();
        self.leave_for_update();
    }

    /// The games that were open before, without the one that is open now.
    pub fn other_games(&self) -> impl Iterator<Item = &PathBuf> {
        self.settings.games.iter().skip(usize::from(self.project.is_some()))
    }

    pub fn forget_games(&mut self) {
        self.settings.games.truncate(usize::from(self.project.is_some()));
        self.keep_settings();
    }

    /// Writes the settings, if they aren't what is written already.
    pub fn keep_settings(&mut self) {
        let side = |pane: PaneState| Some(Side { is_open: pane.is_open(), size: pane.width() });
        self.settings.sidebar = side(self.sidebar);
        self.settings.panel = side(self.panel);
        // The first one is there without being remembered.
        let page = Some(self.page.entry()).filter(|it| *it != Page::default());
        self.settings.page = page.map(|it| it.name().to_owned());
        self.settings.output = Some(Side { is_open: self.wants_output, size: self.output });
        if self.project.is_some() {
            let tab = |(page, is_shown, shown): (u32, bool, &Shown)| OpenTab {
                path: shown.path().to_owned(),
                page,
                is_shown,
            };
            let all = self.tabs.kept().filter(|it| !it.2.is_passing());
            self.settings.tabs = all.map(tab).collect();
            self.settings.pages = self.tabs.pages().clone();
        }
        let Some(file) = self.settings_file.as_ref().filter(|_| self.settings != self.kept) else {
            return;
        };
        match self.settings.write(file) {
            Ok(()) => self.kept = self.settings.clone(),
            Err(why) => self.problem = Some(format!("can't save the settings: {why}")),
        }
    }

    /// The next start is an ordinary one again, whatever happens until then.
    fn forget_coming_back(&mut self) {
        self.kept.is_coming_back = true;
        self.keep_settings();
    }

    /// Opens a game, and the file it starts with.
    pub fn open_project(&mut self, folder: &Path) {
        match Project::open(folder) {
            Ok(project) => {
                self.end_chats();
                self.put_all_aside();
                self.run = None;
                self.live = None;
                self.end = None;
                self.printed.clear();
                // The next one has a shell in its own folder.
                self.terminal.end();
                self.is_output_open = false;
                // The last game has its files open again, if they are still there.
                let was = std::mem::take(&mut self.settings.tabs);
                let is_last = self.settings.games.first() == Some(&project.folder);
                self.settings.remember(&project.folder);
                let pages = std::mem::take(&mut self.settings.pages);
                self.tabs = if is_last { Tabs::beside(pages) } else { Tabs::default() };
                self.folders.clear();
                self.forget_steps();
                self.forget_library();
                self.outside = Outside::default();
                let files = project.files.clone();
                self.project = Some(project);
                self.objects = Objects::default();
                self.resources = Resources::default();
                self.open_first_groups();
                self.map_art.tools.kind.clear();
                self.read_game_docs();
                self.compare_anew();
                self.read_chats();
                for tab in was.iter().filter(|_| is_last) {
                    let file = || files.iter().find(|file| file.path == tab.path);
                    let read = || {
                        let is_gone = is_pack(&tab.path) && !self.has_pack(&tab.path);
                        let own = new_tab::open_own(&self.docs, &tab.path).filter(|_| !is_gone);
                        own.or_else(|| self.read_file(file()?))
                    };
                    let Some(shown) = read() else { continue };
                    self.tabs.open_as_kept(tab.page, tab.is_shown, shown);
                }
                self.tabs.tidy();
                if let Some(file) = files.first().filter(|_| self.tabs.all().is_empty())
                    && let Some(shown) = self.read_file(file)
                {
                    self.tabs.open(shown);
                }
                self.turn_to_shown();
                self.problem = None;
                self.before_game = None;
                self.problems.clear();
                self.keep_settings();
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// Whether the game runs.
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    /// Runs the game, in a window of its own or in a tab. One that runs already starts again.
    pub fn play(&mut self) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        self.problem = None;
        let player = match self.player() {
            Ok(player) => player,
            Err(why) => return self.problem = Some(why),
        };
        // The one before ends first, so that there is never a second window.
        self.run = None;
        self.end = None;
        self.printed.clear();
        self.last_report = None;
        let waker = self.waker.clone();
        let wake = move || {
            if let Some(waker) = &waker {
                waker();
            }
        };
        // Without it the game runs all the same, and can't be looked into.
        let last = self.live.take();
        let is_in_tab = self.settings.plays_in_tab;
        self.live = Live::new(is_in_tab, wake.clone()).ok().map(|live| live.after(last));
        match &mut self.screen {
            Some(screen) if is_in_tab => {
                // It shows what it did until there is something new.
                screen.begin();
                self.go_to_tab(playing::PLACE);
            }
            _ => self.screen = None,
        }
        let address = self.live.as_ref().map(|live| (ADDRESS, live.address()));
        let screen = address.filter(|_| is_in_tab).map(|_| (SCREEN, "1"));
        let told: Vec<_> = address.into_iter().chain(screen).collect();
        match Run::start(&player, &folder, &told, wake) {
            Ok(run) => self.run = Some(run),
            Err(why) => {
                self.live = None;
                self.problem = Some(why);
            }
        }
    }

    /// Reads what the game says of itself, and asks for what is seen of it.
    fn follow_game(&mut self, tx: &mut Tx) -> bool {
        let is_seen = self.is_in_sight(Panel::Game);
        let picture = self.live.as_ref().and_then(Live::picture);
        let is_drawn = picture.is_some();
        if picture.is_some_and(|it| self.show_picture(it)) {
            self.show_stage(tx);
        }
        let Some(live) = &mut self.live else { return is_drawn };
        let heard = live.listen();
        live.look(is_seen);
        if live.is_holding() {
            tx.wake_after(live::HELD);
        }
        let Some(heard) = heard else { return is_drawn };
        let printed = self.printed.len();
        for message in heard {
            match message {
                ToEditor::Began(_) => self.turn_to_game(),
                ToEditor::Reloaded(files, later) => {
                    self.printed.note(NoteKind::Good, format!("Reloaded {}", files.join(", ")));
                    for (file, line) in later {
                        let words = format!(
                            "{file}:{line} only runs at startup. Restart the game \
                            to apply it."
                        );
                        self.printed.note(NoteKind::Careful, words);
                    }
                    self.catch_up();
                }
                ToEditor::Refused(files) => {
                    let files = files.join(", ");
                    let words = format!(
                        "Can't reload {files}. The game still runs the previous \
                        version."
                    );
                    self.printed.note(NoteKind::Careful, words);
                    self.catch_up();
                }
                ToEditor::Pointer(pointer) => self.follow_pointer(pointer, tx),
                ToEditor::Answered(Some(answer)) if !answer.is_empty() => {
                    self.printed.note(NoteKind::Answer, answer);
                }
                ToEditor::NotSet(place, why) => {
                    let name = place.path.join(".");
                    self.problem = Some(format!("can't change `{name}`: {why}"));
                }
                _ => {}
            }
        }
        // What somebody asked for is seen, also when they were at an older report.
        if self.printed.len() > printed && !self.printed.ends_with_report() {
            let home = self.home(Panel::Output);
            self.in_window(home, tx, |tx| tx.scroll_to_bottom_instant(output::LINES));
        }
        true
    }

    /// Has the game run the line that is typed.
    pub fn run_line(&mut self, tx: &mut Tx) {
        let line = self.line.text.trim().to_owned();
        let is_said = self.live.as_ref().is_some_and(|live| live.run(&line));
        if line.is_empty() || !is_said {
            return;
        }
        self.printed.note(NoteKind::Typed, line.clone());
        if self.lines.last() != Some(&line) {
            self.lines.push(line);
        }
        self.line_at = self.lines.len();
        // It is the same field, so what is typed next goes into it as well.
        self.line.clear();
        // Whoever goes on has read the report before, and what is printed now is no part of it.
        self.last_report = None;
        self.led_to = None;
        tx.scroll_to_bottom_instant(output::LINES);
    }

    /// Goes back to a line that was typed before, or forward again.
    pub fn turn_line(&mut self, is_back: bool) {
        let at = if is_back { self.line_at.checked_sub(1) } else { Some(self.line_at + 1) };
        if let Some(at) = at.filter(|at| *at <= self.lines.len()) {
            self.line_at = at;
            self.line.replace_text(self.lines.get(at).map_or("", |line| line));
        }
    }

    /// Writes what was changed in the running game into its program: some of it, or all.
    pub fn keep(&mut self, places: Option<&[link::Place]>) {
        let (Some(live), Some(project)) = (&mut self.live, &self.project) else { return };
        match live.keep(&project.folder, places) {
            Ok(()) => self.problem = None,
            Err(why) => self.problem = Some(why),
        }
        self.forget_game();
        self.catch_up();
    }

    /// Has the game be as its program says again.
    pub fn put_back(&mut self) {
        if let Some(live) = &mut self.live {
            live.put_back();
        }
        self.forget_game();
    }

    /// A game that has ended is forgotten, unless something can still be kept of it.
    fn forget_game(&mut self) {
        if self.live.as_ref().is_some_and(|live| live.has_ended() && !live.has_unkept()) {
            self.live = None;
        }
        if self.live.is_none() {
            self.turn_from_game();
        }
    }

    /// What runs games: this program, which Lumen is a part of, or another Lumen.
    fn player(&self) -> Result<Player, String> {
        if let Some(lumen) = &self.settings.lumen {
            return Ok(Player { program: lumen.clone(), flag: None });
        }
        let program = std::env::current_exe().map_err(|why| format!("can't find Lumen: {why}"))?;
        Ok(Player { program, flag: Some(PLAY) })
    }

    /// The same for a model that plays the game.
    pub fn chat_player(&self) -> Result<lumen_tools::Player, String> {
        let it = self.player()?;
        Ok(lumen_tools::Player { program: it.program, flag: it.flag.map(Into::into) })
    }

    pub fn stop(&mut self) {
        if let Some(run) = &mut self.run {
            run.stop();
        }
    }

    /// Reads what the game has printed, and whether it has ended.
    fn listen(&mut self, tx: &mut Tx) -> bool {
        let Some(run) = &mut self.run else { return false };
        // Asked first, or what is printed in between is lost.
        let is_silent = run.is_silent();
        let lines = run.take_lines();
        let end = is_silent.then(|| run.end());
        let is_report = |said: &Said| said.is_error && place_in(&said.line.words).is_some();
        let mut is_new = !lines.is_empty();
        let has_place = lines.iter().any(is_report);
        let is_hidden = self.panels().find(Panel::Output).is_none();
        let opens = self.wants_output && self.printed.is_empty() && !is_hidden;
        let report = self.printed.add(lines);
        // Whoever has gone to another panel since is only called back for a report.
        if is_new && (opens || has_place || report.is_some()) {
            self.reveal(Panel::Output);
        }
        if let Some(at) = report {
            self.last_report = Some((at, Instant::now()));
        }
        // What a game printed before it failed can be heard after the report, as the two are
        // written to different pipes. It doesn't take anybody away from the report.
        let lately = self.last_report.filter(|(_, since)| since.elapsed() < LATE);
        if let Some((at, _)) = lately.filter(|_| is_new) {
            self.led_to = Some((at, 2));
            tx.wake_after(Duration::ZERO);
        }
        if let Some(end) = end {
            match end {
                Some(end) => {
                    self.end = Some(end);
                    self.run = None;
                    self.leave_game(tx);
                    if let Some(live) = &mut self.live {
                        live.end();
                    }
                    self.forget_game();
                    is_new = true;
                }
                None => tx.wake_after(SOON),
            }
        }
        is_new
    }

    /// The report with that number, as it was printed.
    pub fn report_text(&self, at: usize) -> Option<String> {
        (0..self.printed.len())
            .filter_map(|it| self.printed.get(it))
            .find(|(number, _)| *number == at)
            .map(|(_, it)| it.text())
    }

    /// Goes to a place that the game's report speaks of.
    pub fn go_to(&mut self, place: &Place, tx: &mut Tx) {
        let files = self.project.iter().flat_map(|project| &project.files);
        let Some(file) = files.into_iter().find(|file| file.path == place.path).cloned() else {
            self.problem = Some(format!("can't find `{}` in this game", place.path));
            return;
        };
        let was_seen = self.tabs.shown().is_some_and(|shown| shown.path() == file.path);
        self.open_file(&file);
        let Some(shown) = self.tabs.shown_mut() else { return };
        shown.line = Some(place.line - 1);
        shown.is_source = true;
        if !was_seen {
            shown.forget_scroll();
        }
        if let Some(editor) = self.text_mut() {
            let at = editor.line_start(place.line - 1);
            editor.go_to(at..at);
        }
        self.follow_spot(tx);
        self.write_when_shown(tx);
    }

    /// Copies an example of a page.
    pub fn copy_example(&mut self, code: &str, tx: &mut Tx) {
        tx.copy(code.to_owned());
        code.clone_into(&mut self.example.0);
        self.example.1.trigger_tx(CopyButton::DEFAULT_DURATION, tx);
    }

    /// The sound that is open.
    pub fn sound(&self) -> Option<&Sound> {
        match &self.opened()?.content {
            Content::Sound(sound) => Some(sound),
            _ => None,
        }
    }

    /// The same, to play it.
    pub fn sound_mut(&mut self) -> Option<&mut Sound> {
        match &mut self.tabs.shown_mut()?.opened.content {
            Content::Sound(sound) => Some(sound),
            _ => None,
        }
    }

    /// Shows something over the window, or nothing any more.
    pub fn show_over(&mut self, over: Option<Over>, tx: &mut Tx) {
        if self.leaves_to_main(tx, move |app, tx| app.show_over(over, tx)) {
            return;
        }
        let had_themes = self.over == Some(Over::Themes);
        self.over = over;
        self.typed = TextEdit::new("");
        self.chosen = 0;
        self.no_game = None;
        self.explorer.new_in = None;
        match over {
            Some(
                Over::Palette
                | Over::Themes
                | Over::NewGame
                | Over::Package
                | Over::NewSprite
                | Over::NewTiles
                | Over::NewMap
                | Over::NewSound
                | Over::NewSong
                | Over::NewParticles
                | Over::NewFont
                | Over::Provider
                | Over::Taking,
            ) => tx.focus_when_shown("typed", false),
            Some(Over::Organizing | Over::Splash) | None => {}
        }
        if over == Some(Over::NewGame) {
            self.typed = TextEdit::new(self.free_name());
            // Whoever types a name of their own writes over it.
            self.typed.set_selection(0, self.typed.text.len());
        }
        if over == Some(Over::NewMap) {
            self.begin_map();
        }
        if over == Some(Over::NewTiles) {
            self.art.taken = None;
        }
        if over == Some(Over::Themes) {
            self.was_dark = self.theme.get().is_dark;
            self.chosen = palette::place_of(self.theme.get());
            tx.scroll_into_view_in("found", palette::key_of(self.theme.get()));
        }
        // One that was only looked at is gone again.
        if had_themes {
            self.dress(tx);
        }
    }

    /// Asks for the name of a game that starts like that.
    pub fn begin_game(&mut self, start: Start, tx: &mut Tx) {
        self.start = start;
        self.show_over(Some(Over::NewGame), tx);
    }

    /// A name that no other game has yet.
    fn free_name(&self) -> String {
        let folder = self.games_folder();
        let names = (1..).map(|at| match at {
            1 => "My Game".to_owned(),
            _ => format!("My Game {at}"),
        });
        names.take(1000).find(|it| why_not(&folder, it).is_none()).unwrap_or_default()
    }

    /// Has a page of the settings open in a picture.
    fn show_settings(&mut self, page: Page) {
        self.page = page;
        self.windows.has_settings = true;
        rune::scene_window(Beside::Settings.spec(self));
    }

    /// Turns to a page of the settings.
    pub fn turn_to(&mut self, page: Page) {
        if page != self.page {
            self.pages_before.push(std::mem::replace(&mut self.page, page));
            self.pages_after.clear();
        }
    }

    /// Goes back to the page of the settings before, or forward again.
    pub fn turn(&mut self, is_back: bool) {
        let (from, to) = if is_back {
            (&mut self.pages_before, &mut self.pages_after)
        } else {
            (&mut self.pages_after, &mut self.pages_before)
        };
        if let Some(page) = from.pop() {
            to.push(std::mem::replace(&mut self.page, page));
        }
    }

    /// Changes how some letters are.
    pub fn change_letters(&mut self, it: Use, change: impl Fn(&mut Letters), tx: &mut Tx) {
        change(it.letters_mut(&mut self.settings));
        self.use_fonts(tx);
        self.keep_settings();
    }

    /// Gives the window the fonts that were chosen.
    fn use_fonts(&self, tx: &mut Tx) {
        let (interface, code) = fonts::families(&self.settings);
        tx.set_font_families(interface, code);
    }

    /// The folder that a new game is made in.
    pub fn games_folder(&self) -> PathBuf {
        let beside = || Some(self.settings.games.first()?.parent()?.to_owned());
        self.settings.games_folder.clone().or_else(beside).or_else(home).unwrap_or_default()
    }

    /// Looks whether a game can have the name that is typed.
    pub fn check_name(&mut self) {
        let is_typed = !self.typed.text.trim().is_empty();
        self.no_game = why_not(&self.games_folder(), &self.typed.text).filter(|_| is_typed);
    }

    /// Makes the new game, and opens it.
    pub fn make_game(&mut self, tx: &mut Tx) {
        match new_game(&self.games_folder(), &self.typed.text, self.start) {
            Ok(folder) => {
                self.show_over(None, tx);
                self.open_project(&folder);
                self.show(self.start.first());
            }
            Err(why) => self.no_game = Some(why),
        }
    }

    /// The file that is seen, with what was read of it.
    pub fn opened(&self) -> Option<&Opened> {
        self.tabs.shown().map(|shown| &shown.opened)
    }

    /// Where the picture that is seen is looked at from.
    pub fn camera(&self) -> Option<&Camera> {
        self.tabs.shown()?.camera.as_ref()
    }

    pub fn camera_mut(&mut self) -> Option<&mut Camera> {
        self.tabs.shown_mut()?.camera.as_mut()
    }

    /// What the command is called that shows a text as a page.
    pub fn called_page(&self) -> &'static str {
        if self.has_table() { "Show Table" } else { "Show Preview" }
    }

    /// Whether the Markdown that is seen is shown as it was written.
    pub fn is_source(&self) -> bool {
        self.tabs.shown().is_some_and(|shown| shown.is_source)
    }

    pub fn show_source(&mut self, is_source: bool) {
        if let Some(shown) = self.tabs.shown_mut() {
            shown.is_source = is_source;
        }
    }

    /// Shows a file, in its tab if it has one.
    pub fn open_file(&mut self, file: &File) {
        if self.opened().is_some_and(|opened| opened.file == *file) {
            if let Some(shown) = self.tabs.shown_mut() {
                shown.line = None;
            }
            return;
        }
        if self.tabs.every().any(|it| it.path() == file.path) {
            self.go_to_tab(&file.path);
            self.problem = None;
        } else if let Some(shown) = self.read_file(file) {
            self.show_tab(shown);
        }
    }

    /// Shows something in its tab, or in a new one.
    pub fn show_tab(&mut self, shown: Shown) {
        let path = shown.path().to_owned();
        self.put_all_aside();
        // Another page can have a new tab as well, and this one is asked for here.
        let is_there = self.tabs.all().iter().any(|it| it.path() == path) || !shown.is_new();
        if !is_there || !self.tabs.go_to(&path) {
            let has_bar = shown.is_changed();
            self.tabs.open(shown);
            if has_bar {
                self.tabs.keep(&path);
            }
        }
        self.hold_hidden();
        self.problem = None;
        self.turn_to_shown();
    }

    /// Shows a file that is open.
    pub fn go_to_tab(&mut self, path: &str) {
        if self.tabs.shown().is_some_and(|shown| shown.path() != path) {
            self.change_tabs(|tabs| _ = tabs.go_to(path));
        }
    }

    /// Shows a file of the game by its path. Nothing makes way for it any more.
    pub fn open_and_keep(&mut self, path: &str) {
        let files = self.project.iter().flat_map(|it| &it.files);
        if let Some(file) = files.into_iter().find(|it| it.path == path).cloned() {
            self.open_file(&file);
            self.tabs.keep(path);
        }
    }

    /// Lists what can be done.
    pub fn find_command(&mut self, tx: &mut Tx) {
        self.show_over(Some(Over::Palette), tx);
        self.typed = TextEdit::new(">");
    }

    /// Makes the letters of code larger or smaller by so much, or as large as at first.
    pub fn change_size(&mut self, by: i32, tx: &mut Tx) {
        let now = Use::Code.style(&self.settings).size;
        let change = |it: &mut Letters| {
            it.size = (by != 0).then(|| (now + by as f32).clamp(SIZES[0], SIZES[1]));
        };
        self.change_letters(Use::Code, change, tx);
    }

    /// Goes to the next file that is open, or the one before.
    pub fn step(&mut self, is_forward: bool) {
        self.change_tabs(|tabs| tabs.step(is_forward));
    }

    pub fn close_file(&mut self, path: &str) {
        self.close_files(vec![path.to_owned()]);
    }

    /// Closes files, whatever is in them.
    pub fn close_now(&mut self, paths: &[String]) {
        self.change_tabs(|tabs| paths.iter().for_each(|it| tabs.close(it)));
    }

    /// Closes the file that is seen.
    pub fn close_shown(&mut self) {
        if let Some(path) = self.tabs.shown().map(|shown| shown.path().to_owned()) {
            self.close_file(&path);
        }
    }

    pub fn close_others(&mut self, path: &str) {
        self.close_all_but(Some(path));
    }

    /// Closes those that are to the right of a file.
    pub fn close_after(&mut self, path: &str) {
        let after = self.tabs.all().iter().skip_while(|shown| shown.path() != path).skip(1);
        let after: Vec<String> = after.map(|shown| shown.path().to_owned()).collect();
        self.close_files(after);
    }

    pub fn close_all(&mut self) {
        self.close_all_but(None);
    }

    fn close_all_but(&mut self, path: Option<&str>) {
        let all = self.tabs.all().iter().map(|shown| shown.path().to_owned());
        let others: Vec<String> = all.filter(|it| Some(&**it) != path).collect();
        self.close_files(others);
    }

    /// Opens the file again that was closed last, if it is still there.
    pub fn open_closed(&mut self) {
        while let Some((path, at)) = self.tabs.take_closed() {
            let is_open = self.tabs.every().any(|shown| shown.path() == path);
            if let Some(shown) = new_tab::open_own(&self.docs, &path)
                .filter(|_| !is_open && (!is_pack(&path) || self.has_pack(&path)))
            {
                return self.change_tabs(|tabs| tabs.open_again(shown, at));
            }
            let Some(project) = self.project.as_ref().filter(|_| !is_open) else { continue };
            if let Some(file) = project.files.iter().find(|file| file.path == path) {
                let Some(shown) = self.read_file(file) else { return };
                return self.change_tabs(|tabs| tabs.open_again(shown, at));
            }
        }
    }

    /// Changes which files are open or which one is seen.
    pub fn change_tabs(&mut self, change: impl FnOnce(&mut Tabs)) {
        let path = |tabs: &Tabs| tabs.shown().map(|shown| shown.path().to_owned());
        let before = path(&self.tabs);
        // What isn't saved is safe, and nothing plays behind another page.
        self.put_all_aside();
        change(&mut self.tabs);
        self.hold_hidden();
        if path(&self.tabs) != before {
            self.problem = None;
            self.turn_to_shown();
        }
    }

    /// Gets the rest of the window ready for the file that is seen now.
    pub fn turn_to_shown(&mut self) {
        let file = self.opened().map(|opened| opened.file.clone());
        self.copied = None;
        if let Some(file) =
            file.as_ref().filter(|it| !new_tab::is_own(&it.path) || self.has_pack(&it.path))
        {
            self.folders.extend(folders_of(&file.path).map(str::to_owned));
            self.reveal = Some(self.row_of(&file.path).key());
            self.choose_seen(&file.path);
        }
        self.pictures.turn_to(self.project.clone());
        // What was found is of another text.
        self.finding.within = None;
        self.finding.line = None;
        self.art.going = None;
        self.check_soon();
        self.lend_tiles();
    }

    /// Opens a folder of the tree, or closes it.
    pub fn toggle_folder(&mut self, path: &str) {
        if self.has_pack(path) {
            return self.open_pack(path);
        }
        if !self.folders.remove(path) {
            self.folders.insert(path.to_owned());
        }
    }

    /// Goes where a link of the open page leads.
    pub fn follow(&mut self, link: &str, tx: &mut Tx) {
        if link.contains("://") || link.starts_with("mailto:") {
            if let Err(why) = tx.open_url(link) {
                self.problem = Some(format!("can't open `{link}`: {why}"));
            }
            return;
        }
        if self.follow_doc(link, tx) {
            return;
        }
        let from = self.project.as_ref().zip(self.opened());
        match from.and_then(|(project, opened)| project.linked(&opened.file, link)).cloned() {
            Some(file) => self.open_file(&file),
            None => self.problem = Some(format!("can't find `{link}`")),
        }
    }

    /// Reads the folder again, and the file that is open.
    pub fn read_again(&mut self) {
        self.read_folder(true);
    }

    /// Reads what somebody has changed in another app, when they come back from it.
    pub fn catch_up(&mut self) {
        self.follow_outside(true);
        self.read_folder(false);
        self.look_at_sources();
    }

    fn read_folder(&mut self, is_all: bool) {
        // A commit changes none of the files.
        self.compare();
        let Some(old) = &self.project else { return };
        let project = match Project::open(&old.folder) {
            Ok(mut project) => {
                project.folders.extend(self.library.sample.clone());
                project
            }
            Err(why) => return self.problem = Some(why),
        };
        let is_same = !is_all && project.files == old.files;
        if is_same && project.folders == old.folders {
            return;
        }
        // What is inside of a map isn't in the list of files. As long as the map has it, it is
        // there, though that may not be saved.
        let is_inside =
            |it: &File| it.is_tiles() && !project.files.iter().any(|f| f.path == it.path);
        let open = self.tabs.every().map(|it| &it.opened.file).filter(|it| is_inside(it));
        let inside: Vec<File> = open
            .filter_map(|it| {
                let file = crate::saving::file_at(&project.folder, &it.path);
                let is_open = || self.inside_open(&it.path).is_some().then(|| it.clone());
                if file.changed.is_some() { Some(file) } else { is_open() }
            })
            .collect();
        let now = |path: &str| {
            let files = || project.files.iter().chain(&inside);
            let file = || files().find(|file| file.path == path).cloned();
            let is_gone = is_pack(path)
                && !(project.is_pack(path) && project.folders.iter().any(|it| it == path));
            new_tab::own_file(&self.docs, path).filter(|_| !is_gone).or_else(file)
        };
        self.tabs.read_again(is_all, now, |file| files::open(&project, file));
        let has = |spot: &explorer::Spot| project.has(&spot.path);
        self.explorer.choice.keep(has);
        self.project = Some(project);
        self.used = None;
        self.turn_to_shown();
        self.problem = None;
    }

    /// Asks for a folder to open.
    pub fn ask_for_project(&mut self, tx: &mut Tx) {
        self.ask_for_folder("Open Game", tx, |app, folder| app.open_project(&folder));
    }

    /// Asks for the folder that new games are made in.
    pub fn ask_for_games_folder(&mut self, tx: &mut Tx) {
        self.ask_for_folder("Choose Games Folder", tx, |app, folder| {
            app.settings.games_folder = Some(folder);
            app.check_name();
            app.keep_settings();
        });
    }

    pub fn ask_for_folder(&mut self, title: &str, tx: &mut Tx, act: fn(&mut App, PathBuf)) {
        let options = FileDialogOptions {
            title: title.to_owned(),
            directory: Some(self.games_folder()),
            ..FileDialogOptions::default()
        };
        tx.open_folder(options, move |app: &mut App, answer, _| match answer {
            Ok(Some(folder)) => act(app, folder),
            Ok(None) => {}
            Err(why) => app.problem = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Asks where Lumen is.
    pub fn ask_for_lumen(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose Lumen".to_owned(),
            directory: self.settings.lumen.as_ref().and_then(|it| it.parent()).map(PathBuf::from),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |app: &mut App, answer, _| match answer {
            Ok(Some(lumen)) => app.choose_lumen(Some(lumen)),
            Ok(None) => {}
            Err(why) => app.problem = Some(format!("can't open the file dialog: {why}")),
        });
    }

    /// Takes another Lumen to run games with, or the one that is a part of this program again.
    pub fn choose_lumen(&mut self, lumen: Option<PathBuf>) {
        self.settings.lumen = lumen;
        self.keep_settings();
    }

    /// Opens a file of the game in the app that the system has for it.
    pub fn open_file_outside(&mut self, path: &str, tx: &mut Tx) {
        if let Some(path) = self.project.as_ref().map(|project| project.folder.join(path)) {
            self.open_outside(&path, tx);
        }
    }

    /// Opens a file or folder as the system does.
    pub fn open_outside(&mut self, path: &Path, tx: &mut Tx) {
        if let Err(why) = tx.open_path(path) {
            self.problem = Some(format!("can't open `{}`: {why}", path.display()));
        }
    }

    /// Dark, or light, or what the system is.
    pub fn change_theme(&mut self, is_dark: Option<bool>, tx: &mut Tx) {
        self.settings.is_dark = is_dark;
        self.dress(tx);
        self.keep_settings();
    }

    /// Gives the app another icon.
    pub fn change_icon(&mut self, icon: &'static AppIcon) {
        self.settings.app_icon = (!icon.is_standard()).then(|| icon.name.to_owned());
        icon.show();
        icon.keep();
        self.keep_settings();
    }

    /// The theme that was chosen for the dark or for the light.
    pub fn theme_of(&self, is_dark: bool) -> &'static Theme {
        let settings = &self.settings;
        let name = if is_dark { &settings.dark_theme } else { &settings.light_theme };
        Theme::named(name.as_deref(), is_dark)
    }

    /// The theme that is only looked at, while the list of them is open.
    pub fn tried_theme(&self) -> Option<&'static Theme> {
        let is_open = self.over == Some(Over::Themes);
        is_open.then(|| palette::tried(self)).flatten()
    }

    /// Uses a theme for the half that it is of.
    pub fn choose_theme(&mut self, theme: &'static Theme) {
        let name = (!theme.is_own()).then(|| theme.name.to_owned());
        let settings = &mut self.settings;
        *(if theme.is_dark { &mut settings.dark_theme } else { &mut settings.light_theme }) = name;
        self.keep_settings();
    }

    /// Uses a theme now, so that a dark one makes the app dark that was light.
    pub fn use_theme(&mut self, theme: &'static Theme, tx: &mut Tx) {
        self.choose_theme(theme);
        if theme.is_dark != self.was_dark {
            self.change_theme(Some(theme.is_dark), tx);
        }
    }

    /// Gives what the system draws of the window the same theme.
    pub fn dress(&self, tx: &mut Tx) {
        let is_dark = self.tried_theme().map(|it| it.is_dark).or(self.settings.is_dark);
        tx.set_color_scheme(match is_dark {
            Some(true) => ColorScheme::Dark,
            Some(false) => ColorScheme::Light,
            None => ColorScheme::System,
        });
    }

    /// The keys that work everywhere.
    pub fn on_key(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        if self.hears(key, tx) {
            return true;
        }
        // Whoever went to a button with Tab is back at the file with Escape, once that has nothing
        // else to end.
        let is_done = key.key == Key::Escape
            && self.over.is_none()
            && self.closing.is_none()
            && self.chatting.deleting.is_none()
            && tx.focused().is_some();
        if is_done {
            tx.blur();
        }
        is_done
    }

    fn hears(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let command = Command::of(key, self, tx);
        if self.closing.is_some() || self.chatting.deleting.is_some() {
            return false;
        }
        // Nobody has to close the splash first, but it hears the keys that a file would take.
        let is_of_file = |it: &Command| {
            matches!(it, Command::CloseFile | Command::Map(_) | Command::Text(_) | Command::Song(_))
        };
        if self.over == Some(Over::Splash) && command.as_ref().is_some_and(|it| !is_of_file(it)) {
            self.show_over(None, tx);
        }
        if self.over.is_some() {
            // The key that opened the palette closes it too, and the one that closes a file.
            let finds = matches!(command, Some(Command::Find | Command::Commands));
            let is_done =
                finds && self.over == Some(Over::Palette) || command == Some(Command::CloseFile);
            if is_done {
                self.show_over(None, tx);
            }
            return is_done;
        }
        if let Some(command) = command {
            self.explorer.choice.keeps_keys = false;
            // With no file left to close, a Mac closes the window.
            if command == Command::CloseFile && !command.can(self) {
                return false;
            }
            self.command(command, tx);
            return true;
        }
        // The tabs by their numbers, and the last one with a 9, as in a browser.
        if let Key::Command(it @ '1'..='9') = key.key
            && !key.mods.shift
            && !key.mods.alt
        {
            let all = self.tabs.all();
            let at =
                if it == '9' { all.len().checked_sub(1) } else { Some(it as usize - '1' as usize) };
            if let Some(path) = at.and_then(|at| all.get(at)).map(|it| it.path().to_owned()) {
                self.explorer.choice.keeps_keys = false;
                self.go_to_tab(&path);
            }
            return true;
        }
        if let Some(sound) = self.sound_mut() {
            let step = match &key.key {
                Key::Text(it) if it == " " => {
                    sound.play_or_pause();
                    return true;
                }
                Key::Left => -0.05,
                Key::Right => 0.05,
                _ => return false,
            };
            sound.go_to(sound.place() / sound.length().max(f64::MIN_POSITIVE) + step);
            return true;
        }
        if self.font().is_some() && specimen::on_key(self, key, tx) {
            return true;
        }
        if self.pack().is_some() && library::on_key(self, key, tx) {
            return true;
        }
        if self.reading().is_some() && view::docs::on_key(self, key, tx) {
            return true;
        }
        if self.page().is_some() && page_act::on_key(self, key, tx) {
            return true;
        }
        if self.text().is_some() && text_act::on_key(self, key, tx) {
            return true;
        }
        if self.sprite().is_some() && act::on_key(self, key, tx) {
            return true;
        }
        if self.song().is_some() && song_act::on_key(self, key, tx) {
            return true;
        }
        if self.particles().is_some() && particle_act::on_key(self, key, tx) {
            return true;
        }
        if self.pixel_font().is_some() && font_act::on_key(self, key, tx) {
            return true;
        }
        if self.map().is_some() && map_act::on_key(self, key, tx) {
            return true;
        }
        if self.tiles().is_some() && map_act::on_tiles_key(self, key, tx) {
            return true;
        }
        self.view_key(key, tx)
    }

    /// Shows the first file whose path ends so, for a picture of the window.
    /// The page of a sheet, with its first tile that has a shape of its own or that moves.
    fn show_marks(&mut self, mark: crate::tiles::Mark) {
        self.show(".tiles");
        self.change_tiles(|editor, tools, _| {
            let set = editor.document.set();
            editor.chosen = match mark {
                crate::tiles::Mark::Moving => set.moving.keys().next().copied(),
                crate::tiles::Mark::Depth => set.depth.keys().next().copied(),
                _ => set.shapes.keys().next().copied(),
            };
            tools.shape = editor.chosen.and_then(|it| set.shape(it)).unwrap_or_default();
            tools.mark = mark;
        });
    }

    /// The picture of a sheet, at a tile that moves.
    fn show_sheet(&mut self) {
        self.show_marks(crate::tiles::Mark::Moving);
        self.draw_tiles();
        self.art.tools.again.tiles_across = true;
        self.art.tools.again.tiles_down = true;
        if let Some((_, _, camera)) = self.at_work() {
            camera.zoom_to(12.0, None);
        }
    }

    pub fn show(&mut self, end: &str) {
        let files = self.project.iter().flat_map(|project| &project.files);
        if let Some(file) = files.into_iter().find(|file| file.path.ends_with(end)).cloned() {
            self.open_file(&file);
        }
    }
}

impl App {
    /// Opens a file beside the page that has the keys, for a picture of the window.
    fn show_beside(&mut self, end: &str, edge: Edge) {
        let files = self.project.iter().flat_map(|project| &project.files);
        let path = files.into_iter().find(|it| it.path.ends_with(end)).map(|it| it.path.clone());
        if let Some(path) = path {
            self.put_at(&path, To::Own { pane: self.tabs.here(), edge });
        }
    }

    /// Looks for something in all files, for a picture of the window.
    fn search_for(&mut self, words: &str, with: Option<&str>) {
        self.show("player.gs");
        self.searching.is_open = true;
        self.searching.is_replacing = with.is_some();
        self.searching.words = TextEdit::new(words);
        self.searching.with = TextEdit::new(with.unwrap_or_default());
        self.search_typed();
        self.search_here();
        self.reveal(Panel::Search);
    }

    /// Has a game say what it has, for a picture of the window.
    fn sample_game(&mut self) {
        self.live = live::sample();
        self.turn_to_game();
        self.printed.add([Said::read("Loaded the world", false)]);
    }

    #[cfg(test)]
    pub fn sample(&mut self) {
        self.sample_sprite(0);
    }

    /// Shows a sprite that is in no game, for a picture of the window.
    fn sample_sprite(&mut self, frame: usize) {
        let file = File {
            path: "resources/slime.sprite".to_owned(),
            kind: Kind::Picture,
            size: 4_213,
            changed: None,
        };
        let mut editor = Editor::of_file(art::sample());
        editor.document.go_to_frame(frame);
        editor.refresh(&self.art);
        editor.hover = Some([22.5, 9.5]);
        let content = Content::Sprite(Box::new(editor));
        self.tabs.open(Shown::new(Opened { file, content }));
        self.tabs.keep("resources/slime.sprite");
        self.turn_to_shown();
    }

    /// Shows a song that is in no game while it plays, for a picture of the window.
    fn sample_song(&mut self, song: lumen::synth::Song, seconds: f32) {
        let is_sound = song.tracks.len() == 1;
        let name = if is_sound { "power-up.sound" } else { "meadow.song" };
        let path = format!("resources/{name}");
        let file = File { path: path.clone(), kind: Kind::Sound, size: 9_310, changed: None };
        let mut editor = song::SongEditor::new(song, is_sound);
        editor.stand_at(seconds);
        let content = Content::Song(Box::new(editor));
        self.tabs.open(Shown::new(Opened { file, content }));
        self.tabs.keep(&path);
        self.turn_to_shown();
    }

    /// Shows a font that is in no game, for a picture of the window.
    fn sample_font(&mut self, path: &str, data: &[u8]) {
        let Ok(font) = FontView::read(data.to_vec()) else { return };
        let size = data.len() as u64;
        let file = File { path: path.to_owned(), kind: Kind::Other, size, changed: None };
        self.tabs.open(Shown::new(Opened { file, content: Content::Font(Box::new(font)) }));
        self.tabs.keep(path);
        self.turn_to_shown();
    }

    /// Shows a font of pixels that is in no game, for a picture of the window.
    fn sample_pixel_font(&mut self, first: First, change: impl FnOnce(&mut FontEditor)) {
        let path = "resources/fonts/hero.font";
        let file = File { path: path.to_owned(), kind: Kind::Data, size: 21_840, changed: None };
        let mut editor = FontEditor::new(first.font("Hero"));
        change(&mut editor);
        let content = Content::PixelFont(Box::new(editor));
        self.tabs.open(Shown::new(Opened { file, content }));
        self.tabs.keep(path);
        self.turn_to_shown();
    }

    /// Shows particles that are in no game, for a picture of the window.
    fn sample_particles(&mut self, template: Template, seconds: f32) {
        let name = template.name().to_lowercase();
        let path = format!("resources/{name}.particles");
        let file = File { path: path.clone(), kind: Kind::Data, size: 412, changed: None };
        let place = self.project.as_ref().map(|it| it.folder.join(&path));
        let settings = template.settings();
        let mut editor = ParticleEditor::new(settings, Vec::new(), place.unwrap_or_default());
        editor.stand_at(seconds);
        let content = Content::Particles(Box::new(editor));
        self.tabs.open(Shown::new(Opened { file, content }));
        self.tabs.keep(&path);
        self.turn_to_shown();
    }

    /// Shows a program that is in no game, for a picture of the window. It has a mistake in it.
    fn sample_text(&mut self, change: impl FnOnce(&mut TextEditor)) {
        const PATH: &str = "player.gs";
        let text = include_str!("sample.gs");
        let file = File {
            path: PATH.to_owned(),
            kind: Kind::Code,
            size: text.len() as u64,
            changed: None,
        };
        let mut editor = TextEditor::new(text, PATH);
        let texts = [(PATH.to_owned(), text.to_owned())].into();
        let folder = std::path::Path::new("");
        let mut found = studio_core::code::check(folder, &[], &texts, lumen::modules::describe);
        editor.set_problems(text, found.remove(PATH).unwrap_or_default());
        let at = editor.text().find("let step").unwrap_or_default();
        editor.go_to(at + 4..at + 4);
        change(&mut editor);
        self.tabs.open(Shown::new(Opened { file, content: Content::Text(Box::new(editor)) }));
        self.tabs.keep(PATH);
        self.turn_to_shown();
    }

    /// Several files that are chosen, with the menu that is about them.
    fn sample_chosen(&mut self) {
        let all = self.listed();
        let all: Vec<_> = all.into_iter().filter(|it| it.can_move() && !it.is_folder).collect();
        self.explorer.choice.all = all.iter().take(3).cloned().collect();
        self.explorer.choice.at = all.get(2).cloned();
        self.explorer.choice.has_keys = true;
        if let Some(spot) = all.into_iter().nth(1) {
            self.explorer.menu = Some((spot, PointerPress { x: 120.0, y: 210.0 }));
        }
    }

    /// Has somebody type the name of a new file, for a picture of the window.
    fn sample_naming(&mut self, name: &str) {
        self.explorer.naming = Some(Naming::New { folder: String::new(), is_folder: false });
        self.explorer.typed = TextEdit::new(name);
        self.check_naming();
    }

    /// Shows the menu of a text, for a picture of the window.
    /// Puts the caret into the last word of some that are in the program.
    fn sample_caret(&mut self, words: &str) {
        if let Some(editor) = self.text_mut() {
            let at = editor.text().find(words).map_or(0, |at| at + words.len());
            editor.set_carets(&[[at, at]]);
        }
    }

    fn sample_colors(&mut self) {
        self.sample_text(|editor| {
            editor.set_text(include_str!("sample_colors.gs"));
            editor.set_problems(include_str!("sample_colors.gs"), Vec::new());
        });
    }

    /// Shows the page about the class of the program.
    fn sample_own_doc(&mut self) {
        let texts = self.programs();
        self.take_game_docs(studio_core::game_docs::pages(&texts));
        let key = studio_core::game_docs::key("player.gs", Some("Player"));
        self.sample_doc(&format!("{}{key}", studio_core::docs::PLACE));
    }

    fn sample_renaming(&mut self, is_wrong: bool) {
        self.sample_text(|_| {});
        self.sample_caret("let step");
        self.begin_renaming_here();
        self.rename_here();
        if let Some(card) = self.renaming.card.as_mut().filter(|_| is_wrong) {
            self.renaming.typed = TextEdit::new("dt");
            card.why = Some("`dt` already exists at line 24 of `player.gs`".to_owned());
        }
    }

    fn sample_text_menu(&mut self) {
        let point = PointerPress { x: 470.0, y: 330.0 };
        let item = |id: &str, name: &str, keys: &str| {
            let item = PopupItem::new(id, name);
            keys.parse().map_or(item.clone(), |keys| item.key_equivalent(keys))
        };
        let own = PopupMenu::new()
            .item(item("cut", "Cut", "mod+x"))
            .item(item("copy", "Copy", "mod+c"))
            .item(item("paste", "Paste", "mod+v"));
        self.field_menu = Some((point, menus::with_own(self, &own)));
    }

    /// Shows a sprite with one of the tools, and a menu that is open.
    fn sample_tool(&mut self, tool: Tool, popup: Option<Popup>) {
        self.sample_sprite(0);
        self.art.take(tool);
        self.art.popup = popup;
    }

    /// Shows a map with a menu that is open.
    fn sample_map(&mut self, popup: MapPopup) {
        self.show(".map");
        self.map_art.popup = Some(popup);
    }

    /// Shows a map whose objects can have a class of the game, and one of them chosen.
    fn sample_objects(&mut self, object: Option<usize>, popup: Option<MapPopup>) {
        self.find_objects_now();
        self.show(".map");
        self.change_map(|it| {
            let map = it.editor.map();
            let at = map.layers.iter().position(|it| !it.has_tiles()).unwrap_or_default();
            it.editor.document.go_to_layer(at);
            it.editor.document.choose_object(object);
            it.camera.zoom_to(2.0, None);
            it.camera.look_at([200.0, 196.0]);
        });
        self.take_class(if object.is_none() { "Snail" } else { "" });
        self.map_art.popup = popup;
    }

    /// Shows a song with a menu that is open. The first track has notes and no drums.
    fn sample_song_menu(&mut self, popup: &str) {
        self.sample_song(song::demo::meadow(), 11.2);
        self.change_song(|it| it.choose_track(1));
        self.song_art.popup = Some(popup.to_owned());
    }

    /// Shows a page of the documentation beside a program, for a picture of the window.
    fn sample_doc(&mut self, path: &str) {
        self.show("main.gs");
        if let Some(shown) = docs::open(&self.docs, path) {
            self.show_tab(shown);
        }
    }

    /// Writes something over a line of the example, and suggests what could follow.
    fn sample_suggesting(&mut self, line: &str, words: &str, ask: Ask) {
        self.sample_text(|it| {
            let at = it.text().find(line).unwrap_or_default();
            let from = it.text()[..at].rfind('\n').map_or(0, |it| it + 1);
            let to = from + it.text()[from..].lines().next().map_or(0, str::len);
            let change = Change { range: from..to, text: words.to_owned() };
            it.write(&[change], from + words.len());
            it.edit.focused = true;
        });
        self.suggest_now(ask);
    }

    /// Writes something wrong over a line of the example, and says what can be done about it: in
    /// the menu, or in the report.
    fn sample_fixing(&mut self, words: &str, name: &str, is_menu: bool) {
        self.sample_suggesting("let step = ", words, Ask::Call);
        self.end_suggesting();
        let Some(editor) = self.text_mut() else { return };
        let texts = [(editor.path.clone(), editor.text().to_owned())].into();
        let folder = std::path::Path::new("");
        let mut found = studio_core::code::check(folder, &[], &texts, lumen::modules::describe);
        let (path, text) = (editor.path.clone(), editor.text().to_owned());
        editor.set_problems(&text, found.remove(&path).unwrap_or_default());
        let at = editor.text().find(name).unwrap_or_default();
        editor.set_carets(&[[at, at]]);
        let problem = editor.known().problems.iter().position(|it| it.range.contains(&at));
        editor.open = problem.filter(|_| !is_menu);
        if is_menu {
            self.begin_fixing();
        } else {
            self.look_for_fixes();
        }
        self.wait_for_answer();
    }

    /// Has a game print something, for a picture of the window. A `^` begins a colour.
    fn print(&mut self, lines: &[&str], report: &str) {
        self.printed.add(lines.iter().map(|line| Said::read(line, false)));
        let report = report.replace('^', "\u{1b}[");
        self.printed.add(report.lines().map(|line| Said::read(line, true)));
        self.reveal(Panel::Output);
        self.output = 430.0;
    }
}

/// What this program is told when it is to be Lumen, and run a game.
pub const PLAY: &str = "--play";

/// A name, and what is done to show it.
type Scene = (&'static str, fn(&mut App));

/// Shows the document of the example with the caret after some words of a block, which is known by how it begins.
fn write_in(app: &mut App, block: &str, after: &str) {
    app.show("design.md");
    let found = app.writing().and_then(|writing| {
        let at = writing.blocks.iter().position(|it| it.words.starts_with(block))?;
        Some((at, writing.blocks[at].words.find(after).map_or(0, |it| it + after.len())))
    });
    if let Some((block, at)) = found {
        app.go_to_block(block, at);
    }
}

/// What `--scene` can show, for pictures of the window.
pub const SCENES: &[Scene] = &[
    ("code", |app| app.show(".gs")),
    ("in-tab", App::sample_playing),
    ("text", |app| app.sample_text(|_| {})),
    ("sound", |app| app.sample_song(song::make::make(song::make::Sort::PowerUp, 4), 0.42)),
    ("sound-laser", |app| {
        app.sample_song(song::make::make(song::make::Sort::Laser, 5), 0.1);
    }),
    ("song", |app| {
        app.sample_song(song::demo::meadow(), 11.2);
        app.change_song(|it| it.choose_track(3));
    }),
    ("song-drums", |app| app.sample_song(song::demo::meadow(), 3.3)),
    ("panels-apart", |app| {
        app.sample_talk();
        app.sample_game();
        app.print(&["Loaded 6 sounds", "Loaded the world"], include_str!("report.txt"));
        for panel in [Panel::Output, Panel::Outline, Panel::Preview, Panel::Chat] {
            app.settings.panels.part(panel);
            rune::scene_window(Beside::Panel(panel).spec(app));
        }
    }),
    ("game-apart", |app| {
        app.windows.plays = true;
        app.sample_playing();
        rune::scene_window(Beside::Play.spec(app));
    }),
    ("build", |app| {
        app.sample_build(|it| it.offers[3].is_chosen = false);
    }),
    ("build-here", |app| {
        app.offer_builds();
        rune::scene_window(Beside::Build.spec(app));
    }),
    ("open-package", |app| {
        app.over = Some(Over::Package);
        app.offer_package(Path::new("/home/ada/Downloads/Moss Garden.lumen"));
    }),
    ("build-packing", |app| {
        app.sample_build(|it| it.sample_run(Some((0.42, "music/meadow.song".to_owned()))));
    }),
    ("building", |app| {
        app.sample_build(|it| {
            it.sample_run(None);
            let file = "/home/ada/Games/Moss Garden.app".into();
            it.offers[0].made = Made::Is { file, size: 61_200_000 };
            it.offers[1].made = Made::Writes(0.64);
        });
    }),
    ("built", |app| {
        app.sample_build(|it| {
            let sizes = [61_200_000, 47_900_000, 0, 33_100_000];
            for (offer, size) in it.offers.iter_mut().zip(sizes) {
                let file = format!("/home/ada/Games/Moss Garden{}", offer.shape.ending()).into();
                offer.made = Made::Is { file, size };
            }
            it.offers[2].made = Made::Failed(
                "can't write `/home/ada/Games/Moss Garden.x86_64`: Permission denied".to_owned(),
            );
            it.last = Some((3, Duration::from_millis(2400)));
        });
    }),
    ("new-sound", |app| app.over = Some(Over::NewSound)),
    ("new-song", |app| app.over = Some(Over::NewSong)),
    ("new-particles", |app| app.over = Some(Over::NewParticles)),
    ("new-font", |app| app.over = Some(Over::NewFont)),
    ("pixel-font", |app| {
        app.sample_pixel_font(First::Silver, |it| {
            it.edit("Kerning", |font| {
                font.kerning.extend([(('T', 'o'), -2), (('T', 'a'), -1)]);
            });
            it.choose('T');
            it.hover = Some([3, 4]);
        });
    }),
    ("pixel-font-kerning", |app| {
        app.sample_pixel_font(First::Silver, |it| {
            it.edit("Kerning", |font| font.kerning.extend([(('T', 'o'), -2), (('A', 'V'), -1)]));
            it.choose('T');
        });
        app.delete_kerning();
    }),
    ("pixel-font-empty", |app| {
        app.sample_pixel_font(First::Small, |it| {
            let rows = [".##.", "#..#", "####", "#..#", "#..#", "#..#", "....", "...."];
            it.draw("Draw", |glyph| *glyph = lumen::pixel_font::Glyph::of(&rows));
            it.choose('g');
        });
    }),
    ("particles", |app| app.sample_particles(Template::Fire, 1.5)),
    ("particles-magic", |app| app.sample_particles(Template::Magic, 2.0)),
    ("particles-color", |app| {
        app.sample_particles(Template::Explosion, 0.52);
        app.change_particles(|it| it.choose(particles::Point::Color(1)));
        app.particle_art.popup = Some("point-color");
    }),
    ("particles-file", |app| {
        let path = "resources/leaves.particles";
        if let Some(folder) = app.project.as_ref().map(|it| it.folder.clone()) {
            app.open_file(&crate::saving::file_at(&folder, path));
            app.tabs.keep(path);
            app.change_particles(|it| it.stand_at(7.0));
        }
    }),
    ("particles-fireworks", |app| {
        let path = "resources/rocket.particles";
        if let Some(folder) = app.project.as_ref().map(|it| it.folder.clone()) {
            app.open_file(&crate::saving::file_at(&folder, path));
            app.tabs.keep(path);
            app.change_particles(|it| {
                it.move_to([120.0, 170.0]);
                it.stand_at(3.6);
            });
        }
    }),
    ("particles-sparks", |app| app.sample_particles(Template::Sparks, 1.5)),
    ("particles-smoke", |app| app.sample_particles(Template::Smoke, 4.0)),
    ("particles-image", |app| {
        app.sample_particles(Template::Confetti, 0.6);
        app.change_particles(|it| {
            it.edit("Burst", |it| it.burst = 24);
            it.show_image(Some(particles::Shows::Named("cat.sprite".to_owned())));
            it.restart();
            it.stand_at(1.2);
        });
    }),
    ("sound-envelope", |app| {
        app.sample_song(song::make::make(song::make::Sort::Coin, 3), 0.12);
        app.song_art.part = song::Part::Section(2);
    }),
    ("sound-echo", |app| {
        app.sample_song(song::make::make(song::make::Sort::PowerUp, 4), 0.42);
        app.song_art.part = song::Part::Effect(lumen::synth::Kind::Echo);
    }),
    ("sound-reverb", |app| {
        app.sample_song(song::make::make(song::make::Sort::Explosion, 4), 0.3);
        app.song_art.part = song::Part::Effect(lumen::synth::Kind::Reverb);
        app.change_song(|it| {
            if !it.is_on(song::Part::Effect(lumen::synth::Kind::Reverb)) {
                it.switch(song::Part::Effect(lumen::synth::Kind::Reverb));
            }
        });
    }),
    ("song-instrument", |app| {
        app.sample_song(song::demo::meadow(), 11.2);
        app.song_art.lower = song::Lower::Instrument;
        app.song_art.part = song::Part::Section(3);
        app.change_song(|it| {
            it.choose_track(1);
        });
    }),
    ("new-tab", |app| {
        app.sample_text(|_| {});
        if let Some(shown) = new_tab::open_own(&app.docs, new_tab::PLACE) {
            app.show_tab(shown);
        }
    }),
    ("new-tab-found", |app| {
        app.sample_text(|_| {});
        if let Some(shown) = new_tab::open_own(&app.docs, new_tab::PLACE) {
            app.show_tab(shown);
        }
        app.new_tab.typed = TextEdit::new("tile");
    }),
    ("files-menu", |app| {
        app.sample_text(|_| {});
        let first = app.project.as_ref().and_then(|it| it.files.last()).map(|it| it.path.clone());
        let spot = explorer::Spot::file(&first.unwrap_or_default());
        app.explorer.menu = Some((spot, PointerPress { x: 90.0, y: 150.0 }));
    }),
    ("files-menu-folder", |app| {
        app.sample_text(|_| {});
        app.explorer.menu =
            Some((explorer::Spot::folder("resources"), PointerPress { x: 90.0, y: 128.0 }));
    }),
    ("files-menu-new", |app| {
        app.sample_text(|_| {});
        app.explorer.menu =
            Some((explorer::Spot::folder("resources"), PointerPress { x: 90.0, y: 128.0 }));
        app.explorer.is_new_open = true;
    }),
    ("files-menu-empty", |app| {
        app.sample_text(|_| {});
        app.explorer.menu = Some((explorer::Spot::folder(""), PointerPress { x: 90.0, y: 580.0 }));
    }),
    ("files-kinds", |app| {
        app.folders = app.project.iter().flat_map(|it| it.folders.clone()).collect();
    }),
    ("files-chosen", |app| {
        app.sample_text(|_| {});
        app.sample_chosen();
    }),
    ("files-new", |app| {
        app.sample_text(|_| {});
        app.sample_naming("enemies/slime");
    }),
    ("files-new-empty", |app| {
        app.sample_text(|_| {});
        app.explorer.choice.at = app.listed().first().cloned();
        app.explorer.choice.has_keys = true;
        app.sample_naming("");
    }),
    ("files-taken", |app| {
        app.sample_text(|_| {});
        app.sample_naming("main");
    }),
    ("text-menu", |app| {
        app.sample_text(|_| {});
        app.sample_text_menu();
    }),
    ("swatches", |app| {
        app.sample_colors();
    }),
    ("swatch-picker", |app| {
        app.sample_colors();
        app.begin_picking(4);
    }),
    ("rename", |app| app.sample_renaming(false)),
    ("rename-maybe", |app| {
        app.sample_renaming(true);
        if let Some(Ok(uses)) = app.renaming.card.as_mut().and_then(|it| it.found.as_mut()) {
            uses.maybe = uses.sure.split_off(2);
        }
    }),
    ("uses", |app| {
        app.sample_text(|_| {});
        app.sample_caret("let step");
        app.find_uses();
        app.rename_here();
    }),
    ("docs-own", |app| {
        app.sample_text(|_| {});
        app.sample_own_doc();
    }),
    ("panels", |app| {
        app.sample_text(|_| {});
        let files = Spot::Own { dock: Dock::Right, at: 1 };
        app.settings.panels.put(Panel::Files, files);
        app.reveal(Panel::Problems);
    }),
    ("preview-program", |app| {
        app.sample_text(|_| {});
        if let Some(editor) = app.text_mut() {
            let at = editor.text().find("characters.png").unwrap_or(0);
            editor.set_carets(&[[at, at]]);
        }
    }),
    ("panels-menu", |app| {
        app.sample_text(|_| {});
        app.moving.menu = Some((Panel::Outline, PointerPress { x: 960.0, y: 60.0 }));
    }),
    ("panels-tight", |app| {
        app.show("player.gs");
        app.sample_game();
        app.panel.set_width(200.0);
        let outline = Spot::Own { dock: Dock::Bottom, at: 1 };
        app.settings.panels.put(Panel::Files, outline);
        app.set_open(Dock::Bottom, true);
    }),
    ("panels-moving", |app| {
        app.sample_text(|_| {});
        app.moving.held = Some(Panel::Files);
        app.moving.spot = Some(Spot::Own { dock: Dock::Right, at: 1 });
    }),
    ("text-problem", |app| app.sample_text(|it| it.open_problem(0))),
    ("text-find", |app| {
        app.sample_text(|_| {});
        let finding = &mut app.finding;
        (finding.is_open, finding.is_replacing) = (true, true);
        finding.words = TextEdit::new("speed");
        finding.with = TextEdit::new("pace");
        finding.search.words = "speed".to_owned();
    }),
    ("text-line", |app| {
        app.sample_text(|it| {
            it.set_carets(&[[260, 260], [283, 283]]);
        });
        app.finding.line = Some(TextEdit::new("13"));
        app.settings.code.wraps = true;
    }),
    ("text-folded", |app| {
        app.sample_text(|it| {
            let at = it.text().find("walk(village, dx").unwrap_or_default();
            let line = it.known().line_of(at);
            it.turn_fold(line);
        });
    }),
    ("text-names", |app| app.sample_suggesting("let step = ", "    this.wa", Ask::Names)),
    ("text-names-last", |app| {
        app.sample_text(|it| {
            it.set_text("let stories = [];\n\nfor (let story in st)\n");
            let at = it.text().len() - 2;
            it.set_carets(&[[at, at]]);
            it.edit.focused = true;
        });
        app.suggest_now(Ask::Names);
    }),
    // At the right edge of the page, over what is beside it.
    ("text-names-over", |app| {
        app.sample_text(|it| {
            it.set_text(
                "import \"lumen:canvas\";\n\nlet title = \"The one with the long name\" + canvas.g\n",
            );
            let at = it.text().len() - 1;
            it.set_carets(&[[at, at]]);
            it.edit.focused = true;
        });
        app.suggest_now(Ask::Names);
    }),
    ("text-module", |app| app.sample_suggesting("let step = ", "    canvas.", Ask::Names)),
    ("text-import", |app| {
        app.sample_suggesting("let step = ", "    let town = new Ma", Ask::Names);
    }),
    ("text-fix", |app| {
        app.sample_fixing("    let label = new Font(\"small.ttf\");", "Font(", true);
    }),
    ("text-fix-report", |app| {
        app.sample_fixing("    let step = this.sped * delta;", "sped", false);
    }),
    ("text-indentation", |app| {
        app.sample_text(|_| {});
        app.has_indents = true;
    }),
    ("text-call", |app| {
        app.sample_suggesting("let step = ", "    this.walk(village, 1, ", Ask::Call);
    }),
    ("text-card", |app| {
        app.sample_text(|it| {
            let at = it.text().find("walk(village, step").unwrap_or_default() + 2;
            it.set_carets(&[[at, at]]);
        });
        app.suggest_now(Ask::Name);
        app.sample_held();
    }),
    ("text-outline", |app| {
        app.sample_text(|_| {});
        app.over = Some(Over::Palette);
        app.typed = TextEdit::new("@");
        app.chosen = 2;
    }),
    ("docs", |app| app.sample_doc("docs:")),
    ("docs-module", |app| app.sample_doc("docs:lumen/reference/modules/canvas.md")),
    ("docs-part", |app| app.sample_doc("docs:lumen/reference/modules/canvas.md#5")),
    ("docs-class", |app| app.sample_doc("docs:lumen/reference/classes/sprite.md")),
    ("docs-guide", |app| app.sample_doc("docs:lumen/guides/first-game.md")),
    ("docs-tour", |app| app.sample_doc("docs:ghost/tour.md")),
    ("docs-search", |app| {
        app.sample_text(|_| {});
        app.over = Some(Over::Palette);
        app.typed = TextEdit::new("?rot");
    }),
    ("docs-card", |app| {
        app.sample_text(|it| {
            let at = it.text().find("isDown").unwrap_or_default() + 2;
            it.set_carets(&[[at, at]]);
        });
        app.suggest_now(Ask::Name);
    }),
    ("picture", |app| app.show(".png")),
    ("colors", |app| {
        app.show(".png");
        app.reveal(Panel::Colors);
    }),
    ("sprite", |app| app.sample_sprite(0)),
    ("sprite-move", |app| {
        app.sample_sprite(2);
        app.art.take(Tool::Move);
        app.change_sprite(|editor, art| {
            art.onion = Some([1, 1]);
            editor.document.go_to_layer(1);
            let area = Area::new(7, 5, 18, 20);
            editor
                .document
                .choose(Some(Mask::from_fn(area, |at| editor.document.color_at(at, false)[3] > 0)));
        });
    }),
    ("sprite-adjust", |app| {
        app.sample_sprite(0);
        app.change_sprite(|editor, art| {
            let adjust = Adjust { hue: 120.0, saturation: 0.1, ..Adjust::default() };
            art.asking = Some(Asking::Adjust(adjust));
            act::try_out(editor, art);
        });
    }),
    ("sprite-slices", |app| {
        app.sample_sprite(0);
        app.art.take(Tool::Slice);
        app.change_sprite(|editor, _| {
            let slice = |name: &str, area| Slice { name: name.to_owned(), area };
            let slices =
                [slice("body", Area::new(6, 11, 20, 17)), slice("face", Area::new(11, 18, 10, 6))];
            editor.document.edit("Sample", |sprite| sprite.slices.extend(slices));
            editor.document.choose_slice(Some(1));
        });
    }),
    ("sprite-text", |app| {
        app.sample_sprite(0);
        app.art.take(Tool::Text);
        app.art.fonts = lettering::fonts(app.project.as_ref());
        app.change_sprite(|editor, art| {
            art.letters = TextEdit::new("Hop!");
            art.asking = Some(Asking::Text(Lettering::new([1, -3])));
            act::try_out(editor, art);
        });
    }),
    ("sprite-reference", |app| {
        app.sample_sprite(0);
        let sky = |[x, y]: [i32; 2]| {
            let far = f64::from((x - 260).pow(2) + (y - 120).pow(2)).sqrt();
            let hill = 250.0 + 40.0 * (f64::from(x) / 60.0).sin();
            let light = (y / 4) as u8;
            match () {
                _ if f64::from(y) > hill => [38, 110 - light / 2, 84, 255],
                _ if far < 60.0 => [255, 214, 120, 255],
                _ => [255 - light, 150 - light / 2, 120 + light, 255],
            }
        };
        let area = Area::new(0, 0, 32, 32);
        let picture = Reference::new(Image::from_fn(400, 340, sky), area);
        app.change_sprite(|editor, art| {
            editor.document.edit("Sample", |sprite| {
                sprite.reference = Some(Reference { opacity: 170, ..picture });
            });
            art.asking = Some(Asking::Reference);
        });
    }),
    ("sprite-size", |app| {
        app.sample_sprite(0);
        app.art.asking = Some(Asking::Size([48, 48], [1, 2]));
    }),
    ("sprite-frame", |app| {
        app.sample_sprite(0);
        app.change_sprite(|editor, art| {
            editor.document.edit("Sample", |sprite| {
                // It hops on, until it is so long that the timeline has to be scrolled.
                let hop = sprite.frames.len();
                for at in hop..60 {
                    sprite.add_frame(at - 1, Begin::Empty);
                    sprite.frames[at].time = sprite.frames[at - hop].time;
                    for layer in 0..sprite.layers.len() {
                        if let Some(cel) = sprite.cel(layer, at - hop).cloned() {
                            sprite.put(layer, at, (*cel).clone());
                        }
                    }
                }
            });
            editor.document.go_to_frame(36);
            art.going = Some(Going { typed: TextEdit::new("37"), from: 0 });
        });
    }),
    ("sprite-brush", |app| {
        app.sample_sprite(0);
        app.art.tools.brush.size = 7;
        app.art.popup = Some(Popup::Brush);
    }),
    ("sprite-found", |app| {
        app.sample_sprite(0);
        app.change_sprite(|editor, _| {
            editor.document.set_unsaved();
            editor.upkeep.bar = Some(Bar::Found);
        });
    }),
    ("sprite-close", |app| {
        app.sample_sprite(0);
        app.change_sprite(|editor, _| editor.document.set_unsaved());
        app.close_shown();
    }),
    // What the tools have over the sprite, one of each kind, and the menus there.
    ("sprite-fill", |app| app.sample_tool(Tool::Fill, None)),
    ("sprite-gradient", |app| app.sample_tool(Tool::Gradient, None)),
    ("sprite-select", |app| app.sample_tool(Tool::Select, None)),
    ("sprite-shape", |app| app.sample_tool(Tool::Rectangle, None)),
    ("sprite-spray", |app| app.sample_tool(Tool::Spray, None)),
    ("sprite-mirror", |app| {
        app.sample_sprite(0);
        app.art.tools.again.across = Some(31);
        app.art.tools.again.down = Some(31);
    }),
    ("sprite-ink", |app| app.sample_tool(Tool::Pencil, Some(Popup::Ink))),
    ("sprite-palette", |app| app.sample_tool(Tool::Pencil, Some(Popup::Palette))),
    ("sprite-blend", |app| app.sample_tool(Tool::Pencil, Some(Popup::Blend))),
    ("sprite-tools", |app| app.sample_tool(Tool::Line, Some(Popup::Group(4)))),
    ("map-layers", |app| app.sample_map(MapPopup::NewLayer)),
    ("map-collision", |app| app.sample_map(MapPopup::Collision)),
    ("map-sheet", |app| app.sample_map(MapPopup::Sheet)),
    ("map-more", |app| app.sample_map(MapPopup::More)),
    ("map-first", |app| {
        app.begin_map();
        (app.over, app.map_art.popup) = (Some(Over::NewMap), Some(MapPopup::First));
    }),
    ("map-size", |app| {
        app.show(".map");
        app.map_art.asking = Some(([64, 48], [0, 0]));
    }),
    ("song-snap", |app| app.sample_song_menu("snap")),
    ("song-length", |app| app.sample_song_menu("length")),
    ("song-instruments", |app| {
        app.sample_song_menu("presets");
        app.song_art.lower = song::Lower::Instrument;
    }),
    ("song-kit", |app| {
        app.sample_song(song::demo::meadow(), 3.3);
        app.change_song(|it| it.choose_track(0));
        app.song_art.lower = song::Lower::Instrument;
    }),
    ("song-tracks", |app| app.sample_song_menu("add-track")),
    ("song-key", |app| app.sample_song_menu("song-root")),
    ("song-scale", |app| app.sample_song_menu("song-scale")),
    ("particles-blend", |app| {
        app.sample_particles(Template::Fire, 1.5);
        app.particle_art.popup = Some("particle-blend");
    }),
    ("map", |app| app.show(".map")),
    ("changed-files", |app| {
        let all = [("main.gs", Changed::Modified), ("npc.gs", Changed::New)];
        let more = [("resources/hero.png", Changed::Modified), ("ui.gs", Changed::Conflict)];
        let all = all.into_iter().chain(more).map(|(path, it)| (path.to_owned(), it));
        app.comparing.sample(all.collect());
    }),
    ("map-draw", |app| {
        app.show(".map");
        app.map_art.shows_solid = true;
        app.change_map(|it| {
            let cells = [0, 1, 50, 51].map(|it| map::Cell::new(it + 1)).to_vec();
            it.tools.tools.stamp = Stamp { w: 2, h: 2, cells };
            it.camera.zoom_to(2.0, None);
            it.editor.hover = Some([400.0, 400.0]);
        });
    }),
    ("map-object-menu", |app| {
        app.show(".map");
        app.map_art.tools.tool = MapTool::Object;
        app.change_map(|it| {
            let map = it.editor.map();
            let at = map.layers.iter().position(|it| !it.has_tiles()).unwrap_or_default();
            it.editor.document.go_to_layer(at);
            it.editor.document.choose_object(Some(0));
        });
        app.map_art.menu = Some((Listed::Object, PointerPress { x: 290.0, y: 400.0 }));
    }),
    ("map-object-typing", |app| {
        app.show(".map");
        app.change_map(|it| {
            let map = it.editor.map();
            let at = map.layers.iter().position(|it| !it.has_tiles()).unwrap_or_default();
            it.editor.document.go_to_layer(at);
            it.editor.document.choose_object(Some(1));
        });
        app.art.begin_typing(&map_act::object_field(1), "sign");
    }),
    ("map-layer-typing", |app| {
        app.show(".map");
        let at = app.map().map_or(0, |it| it.document.layer());
        app.art.begin_typing(&format!("map-layer {at}"), "Ground");
    }),
    ("map-layer-menu", |app| {
        app.show(".map");
        app.map_art.menu = Some((Listed::Layer, PointerPress { x: 290.0, y: 130.0 }));
    }),
    ("map-objects", |app| {
        app.show(".map");
        app.map_art.tools.tool = MapTool::Object;
        app.change_map(|it| {
            let map = it.editor.map();
            let at = map.layers.iter().position(|it| !it.has_tiles()).unwrap_or_default();
            it.editor.document.go_to_layer(at);
            it.editor.document.choose_object(Some(0));
            it.camera.zoom_to(2.0, None);
        });
    }),
    ("map-classes", |app| {
        app.sample_objects(None, None);
        app.change_map(|it| it.editor.hover = Some([264.0, 250.0]));
    }),
    ("map-classes-menu", |app| app.sample_objects(None, Some(MapPopup::Class))),
    ("map-class", |app| {
        app.sample_objects(Some(4), None);
        app.change_map(|it| {
            it.editor.document.edit("Sample", |map| {
                let objects = map.layers.iter_mut().filter_map(|it| it.objects_mut()).flatten();
                if let Some(it) = objects.into_iter().nth(4) {
                    it.values.push(("golld".to_owned(), map::MapValue::Number(5.0)));
                }
            });
        });
    }),
    ("map-class-typing", |app| {
        app.sample_objects(Some(4), None);
        app.art.begin_typing("value-of gold", "50");
    }),
    ("map-class-kind", |app| app.sample_objects(Some(1), Some(MapPopup::Kind))),
    ("map-class-link", |app| app.sample_objects(Some(4), Some(MapPopup::Link(1)))),
    ("map-shapes", |app| {
        app.show(".map");
        app.map_art.tools.tool = MapTool::Object;
        app.change_map(|it| {
            let map = it.editor.map();
            let at = map.layers.iter().position(|it| !it.has_tiles()).unwrap_or_default();
            let document = &mut it.editor.document;
            document.go_to_layer(at);
            document.edit("Sample", |map| {
                let objects = map.layers[at].objects_mut().into_iter().flatten();
                let mut names = objects.map(|it| it.name.clone()).filter(|it| !it.is_empty());
                let first = names.next().unwrap_or_default();
                let mut field = map::MapObject::default();
                (field.name, field.kind) = ("meadow".to_owned(), "area".to_owned());
                field.set_outline(&[[336, 192], [448, 176], [496, 240], [432, 304], [352, 272]]);
                field.values.push(("guard".to_owned(), map::MapValue::Object(first)));
                map.layers[at].objects_mut().into_iter().for_each(|it| it.push(field.clone()));
            });
            let last = document.at_layer().map_or(0, |it| it.objects().len()).checked_sub(1);
            document.choose_object(last);
            it.camera.zoom_to(2.0, None);
            it.camera.look_at([416.0, 240.0]);
        });
    }),
    ("map-tint", |app| {
        app.show(".map");
        app.change_map(|it| {
            for (w, first) in [(2, 0), (1, 5), (3, 26)] {
                let cells = (0..2).flat_map(|y| (0..w).map(move |x| first + y * 25 + x));
                let cells = cells.map(|it| map::Cell::new(it as u32)).collect();
                it.tools.tools.stamp = Stamp { w, h: 2, cells };
                it.editor.document.keep_brush(&it.tools.tools.stamp);
            }
            it.editor.document.slide_layer("Tint", |it| it.tint = [150, 170, 255, 255]);
            it.tools.tint = rune_kit::Hsv::from_srgb8([150, 170, 255]);
            it.tools.popup = Some(MapPopup::Tint);
        });
    }),
    ("map-new", |app| {
        app.begin_map();
        app.over = Some(Over::NewMap);
    }),
    ("tiles", |app| app.show(".tiles")),
    ("tiles-source", |app| {
        app.show(".tiles");
        // It says that it was copied from an image that was another one then.
        app.change_tiles(|it, _, _| {
            let (file, checksum) = ("characters.png".to_owned(), String::new());
            it.document.edit("Replace Image", |set| set.source = Some(Source { file, checksum }));
            it.document.set_saved(true);
        });
        app.look_at_sources();
    }),
    ("sheet", |app| app.show_sheet()),
    ("new-tiles", |app| {
        app.over = Some(Over::NewTiles);
        app.typed = TextEdit::new("town");
    }),
    ("tiles-shape", |app| app.show_marks(crate::tiles::Mark::Solid)),
    ("tiles-flags", |app| app.show_marks(crate::tiles::Mark::Flags)),
    ("tiles-terrains", |app| app.show_marks(crate::tiles::Mark::Terrain)),
    ("tiles-made", |app| {
        app.show_marks(crate::tiles::Mark::Terrain);
        app.make_auto_tiles();
    }),
    ("tiles-terrain-menu", |app| {
        app.show_marks(crate::tiles::Mark::Terrain);
        app.change_tiles(|it, _, _| it.document.add_terrain());
        let point = PointerPress { x: 340.0, y: 186.0 };
        app.map_art.menu = Some((Listed::Mark("terrain", 0), point));
    }),
    ("tiles-depth", |app| app.show_marks(crate::tiles::Mark::Depth)),
    ("tiles-moving", |app| app.show_marks(crate::tiles::Mark::Moving)),
    ("sprite-group", |app| {
        app.sample_sprite(0);
        app.art.timeline = 260.0;
        app.change_sprite(|editor, _| editor.document.add_layer(true));
        let id = app.sprite().map(|it| it.sprite().layers[it.document.layer()].id);
        app.art.begin_typing(&act::layer_field(id.unwrap_or_default()), "Eyes");
    }),
    ("sprite-layer-menu", |app| {
        app.sample_sprite(0);
        app.art.timeline = 260.0;
        app.art.menu = Some((art::Listed::Layer, PointerPress { x: 300.0, y: 540.0 }));
    }),
    ("sprite-animation", |app| {
        app.sample_sprite(3);
        app.art.timeline = 260.0;
        app.change_sprite(|editor, art| art.ask_animation(editor.sprite(), 1));
    }),
    ("new-sprite", |app| {
        app.over = Some(Over::NewSprite);
        app.typed = TextEdit::new("slime");
    }),
    ("tabs", |app| {
        for end in ["main.gs", "player.gs", "README.md", "chime.wav"] {
            app.show(end);
            app.tabs.keep(end);
        }
        app.show("player.gs");
    }),
    ("tab-menu", |app| {
        app.sample_text(|_| {});
        let path = app.opened().map(|it| it.file.path.clone()).unwrap_or_default();
        app.tab_menu = Some((path, PointerPress { x: 290.0, y: 60.0 }));
    }),
    ("split-docs", |app| {
        app.show("player.gs");
        app.show_beside("README.md", Edge::Right);
    }),
    ("split-map", |app| {
        app.show("player.gs");
        app.show_beside(".map", Edge::Right);
        app.show_beside("hero.sprite", Edge::Bottom);
    }),
    ("split-code", |app| {
        app.show("main.gs");
        app.show_beside("player.gs", Edge::Bottom);
    }),
    ("split-moving", |app| {
        app.show("player.gs");
        app.show_beside("README.md", Edge::Right);
        app.moving.page = Some(To::Own { pane: app.tabs.here(), edge: Edge::Bottom });
    }),
    ("split-tab-moving", |app| {
        app.show("main.gs");
        app.show_beside("README.md", Edge::Right);
        app.moving.page = Some(To::Tab { pane: app.tabs.here(), at: 0 });
    }),
    ("split-new", |app| {
        app.show("player.gs");
        let shown = new_tab::open_own(&app.docs, new_tab::PLACE);
        let to = To::Own { pane: app.tabs.here(), edge: Edge::Right };
        app.change_tabs(|tabs| shown.into_iter().for_each(|it| tabs.open_at(it, to)));
    }),
    ("search", |app| app.search_for("player", None)),
    ("search-replace", |app| app.search_for("sheet", Some("picture"))),
    ("search-folder", |app| {
        app.searching.folder = Some("resources".to_owned());
        app.search_for("tile", None);
    }),
    ("search-done", |app| {
        app.search_for("picture", Some("sheet"));
        app.searching.done =
            Some(crate::searching::Done { count: 12, files: crate::searching::sample() });
    }),
    ("many-tabs", |app| {
        let files = app.project.iter().flat_map(|project| &project.files);
        for file in files.cloned().collect::<Vec<_>>() {
            app.open_file(&file);
            app.tabs.keep(&file.path);
        }
        app.show("characters.png");
    }),
    ("closer", |app| {
        app.show(".png");
        if let Some(camera) = app.camera_mut() {
            camera.zoom_to(12.0, None);
            camera.move_by([300.0, 800.0]);
        }
    }),
    ("page", |app| app.show(".md")),
    ("source", |app| {
        app.show(".md");
        app.show_source(true);
    }),
    ("shader", |app| app.show(".wgsl")),
    ("data", |app| app.show(".json")),
    ("table", |app| {
        app.show(".csv");
        if let Some(editor) = app.page_mut() {
            editor.grid.select_cell(CellCoord::new(1, 1));
        }
    }),
    ("table-range", |app| {
        app.show(".csv");
        if let Some(editor) = app.page_mut() {
            editor.grid.select_cell(CellCoord::new(1, 0));
            editor.grid.table_mut().cells_mut().extend_to(CellCoord::new(3, 1));
        }
    }),
    ("table-typing", |app| {
        app.show(".csv");
        if let Some(editor) = app.page_mut() {
            _ = editor.grid.begin_edit(CellCoord::new(2, 1), "Baroness", None, None, None);
        }
    }),
    ("table-delete", |app| {
        app.show(".csv");
        if let Some(editor) = app.page_mut() {
            editor.grid.select_cell(CellCoord::new(1, 1));
        }
        app.art.popup = Some(Popup::Rows);
    }),
    ("table-new", |app| {
        app.show(".csv");
        if let Some(editor) = app.page_mut() {
            editor.set_text("");
        }
    }),
    ("document", |app| write_in(app, "A cat walks", "not* dec")),
    ("document-link", |app| write_in(app, "What the cat", "of ranks")),
    ("document-code", |app| write_in(app, "// Whoever", "")),
    ("document-source", |app| write_in(app, "| Gold", "")),
    ("document-kinds", |app| {
        write_in(app, "A cat walks", "");
        app.art.popup = Some(Popup::Kind);
    }),
    ("document-block", |app| {
        write_in(app, "How something", "");
        let id = app.writing().and_then(crate::writing::Writing::block).map(|it| it.1.id);
        app.art.popup = id.map(Popup::Block);
    }),
    ("document-offers", |app| {
        app.show("design.md");
        if let Some(editor) = app.page_mut() {
            editor.set_text("# Ideas\n\nWhat could be in it:\n\n/");
            editor.follow_text();
        }
        app.go_to_block(2, 1);
    }),
    ("document-new", |app| {
        app.show("design.md");
        if let Some(editor) = app.page_mut() {
            editor.set_text("# Ideas\n\n");
            editor.follow_text();
        }
        app.write_at_end();
    }),
    ("resources", |app| {
        app.find_objects_now();
        app.show("cat.gs");
        let open = ["scripts", "sprites", "scenes/garden.map", "objects/garden", "objects/cat.gs"];
        app.folders.extend(open.map(str::to_owned));
    }),
    ("resources-changed", |app| {
        app.find_objects_now();
        app.show("title.gs");
        let all = [("main.gs", Changed::Modified), ("scenes/title.gs", Changed::Modified)];
        let more = [("objects/cat.gs", Changed::New), ("data/ranks.csv", Changed::Conflict)];
        // These are below something that is closed.
        let below =
            [("scenes/garden.gs", Changed::Modified), ("objects/garden/sign.gs", Changed::New)];
        let all = all.into_iter().chain(more).chain(below).map(|(path, it)| (path.to_owned(), it));
        app.comparing.sample(all.collect());
    }),
    ("resources-closed", |app| {
        app.find_objects_now();
        app.show("main.gs");
        app.folders.clear();
    }),
    ("resources-new", |app| {
        app.find_objects_now();
        app.show("garden.map");
        let naming = Naming::New { folder: "objects".to_owned(), is_folder: false };
        app.explorer.naming = Some(naming);
        app.explorer.typed = TextEdit::new("1st");
        app.check_naming();
    }),
    ("resources-menu", |app| {
        app.find_objects_now();
        app.show("garden.map");
        let folder = explorer::Spot::folder("objects");
        let spot = explorer::Spot { place: explorer::Place::Group, ..folder };
        app.explorer.menu = Some((spot, PointerPress { x: 90.0, y: 230.0 }));
    }),
    ("resources-files", |app| {
        app.find_objects_now();
        app.settings.shows_files = true;
        app.show("garden.map");
    }),
    ("library", |app| app.sample_pack(&[1])),
    ("library-none", |app| {
        app.sample_pack(&[]);
        app.pack_mut().into_iter().for_each(|it| it.typed = TextEdit::new("dragon"));
    }),
    ("library-reading", |app| {
        app.sample_pack(&[]);
        app.pack_mut().into_iter().for_each(Looked::sample_reading);
    }),
    ("library-unreadable", |app| {
        app.sample_pack(&[]);
        let why = "can't read `library/meadow-pack`: Permission denied".to_owned();
        app.pack_mut().into_iter().for_each(|it| it.pack = Some(Err(why.clone())));
    }),
    ("library-license", |app| {
        app.sample_pack(&[]);
        app.pack_mut().into_iter().for_each(|it| it.is_license_open = true);
    }),
    ("organize", |app| app.sample_organizing(&[])),
    ("organize-left", |app| {
        app.sample_organizing(&[
            ("scripts/battle.gs", 41, "let look = new Sprite(`resources/${foe.look}`);"),
            ("tools/export.py", 12, "FOLDER = 'resources/characters'"),
        ]);
    }),
    ("organize-wrong", |app| {
        app.sample_organizing(&[]);
        app.no_game = Some("save `resources/village.map` first".to_owned());
    }),
    ("library-add", |app| app.sample_taking(&[1])),
    ("library-add-tiles", |app| {
        app.sample_taking(&[8]);
        app.take_as(studio_core::library::As::Tileset);
    }),
    ("library-add-wrong", |app| {
        app.sample_taking(&[1]);
        app.typed = TextEdit::new("cat");
        app.take_as(studio_core::library::As::Object);
    }),
    ("library-add-many", |app| app.sample_taking(&[1, 2, 3, 9])),
    ("library-unusable", |app| app.sample_pack(&[19])),
    ("files-more", |app| app.is_more_open = true),
    ("wave", |app| app.show(".wav")),
    ("menu", |app| app.is_menu_open = true),
    ("welcome", |app| {
        app.project = None;
        app.tabs = Tabs::default();
    }),
    ("splash", |app| {
        let named = ["Moonlit Keep", "Tiny Harvest", "Star Courier", "60_rpg"];
        app.settings.games = named.map(|name| PathBuf::from("/Users/you/Games").join(name)).into();
        app.over = Some(Over::Splash);
    }),
    ("palette", |app| app.over = Some(Over::Palette)),
    ("themes", |app| {
        app.over = Some(Over::Themes);
        app.chosen = palette::place_of(app.theme_of(app.settings.is_dark == Some(true)));
    }),
    ("finding", |app| {
        app.over = Some(Over::Palette);
        app.typed = TextEdit::new("pl");
        app.chosen = 1;
    }),
    ("new", |app| {
        app.over = Some(Over::NewGame);
        app.typed = TextEdit::new("Lamp and Moth");
    }),
    ("chat-start", |app| {
        app.show("player.gs");
        app.make_room_for_chat();
        app.reveal(Panel::Chat);
    }),
    ("chat-new", App::sample_chat),
    ("chat", App::sample_talk),
    ("chat-files", |app| {
        app.sample_talk();
        app.chatting.unfolded = [(usize::MAX, None), (1, None), (3, None)].into();
    }),
    ("chat-running", |app| app.sample_answering(false)),
    ("chat-asks", |app| app.sample_answering(true)),
    ("chat-asks-command", App::sample_command),
    ("chat-trouble", App::sample_trouble),
    ("chat-list", |app| {
        app.sample_talk();
        app.chatting.has_list = true;
    }),
    ("chat-list-menu", |app| {
        app.sample_talk();
        app.chatting.has_list = true;
        let first = app.chatting.listed.first().map(|it| it.id.clone());
        app.chatting.asked = first.map(|it| (it, PointerPress { x: 940.0, y: 130.0 }));
    }),
    ("chat-delete", |app| {
        app.sample_talk();
        app.chatting.has_list = true;
        app.chatting.deleting = app.chatting.listed.first().map(|it| it.id.clone());
    }),
    ("chat-models", |app| {
        app.sample_chat();
        app.sample_writing("", Some(chatting::Menu::Models));
    }),
    ("chat-modes", |app| {
        app.sample_talk();
        app.sample_writing("", Some(chatting::Menu::Mode));
    }),
    ("chat-words", |app| {
        app.sample_chat();
        app.sample_writing("Use the timers in #s", None);
    }),
    ("chat-changes", |app| {
        app.sample_talk();
        if let Some(shown) = new_tab::open_own(&app.docs, chatting::CHANGES) {
            app.show_tab(shown);
        }
    }),
    ("chat-add", |app| app.sample_adding("openai")),
    ("chat-add-program", |app| app.sample_adding("claude-code")),
    ("chat-add-key", |app| app.sample_adding("anthropic")),
    ("chat-add-own", |app| app.sample_adding("custom")),
    ("settings-chat", |app| {
        app.sample_chat();
        app.show_settings(Page::Chat);
    }),
    ("settings", |app| app.show_settings(Page::General)),
    ("settings-appearance", |app| app.show_settings(Page::Appearance)),
    ("settings-shortcuts", |app| app.show_settings(Page::Shortcuts)),
    ("settings-editor", |app| app.show_settings(Page::Editor)),
    ("settings-terminal", |app| app.show_settings(Page::Terminal)),
    ("settings-games", |app| app.show_settings(Page::Games)),
    ("settings-about", |app| app.show_settings(Page::About)),
    ("settings-update", |app| {
        app.sample_update(State::Ready);
        app.show_settings(Page::About);
    }),
    ("settings-update-download", |app| {
        app.sample_update(|version, _| State::Coming(version, 0.42));
        app.show_settings(Page::About);
    }),
    ("settings-update-failed", |app| {
        app.sample_update(|_, _| State::Failed("the server can't be found".to_owned()));
        app.show_settings(Page::About);
    }),
    ("update", |app| app.sample_update(State::Ready)),
    ("settings-font", |app| {
        app.turn_to(Page::Font(Use::Code));
        app.show_settings(app.page);
    }),
    ("font-file", |app| app.sample_font("resources/fonts/silver.ttf", lumen::text::SILVER)),
    ("font-smooth", |app| app.sample_font("resources/fonts/inter.ttf", crate::theme::FONTS[0])),
    ("letters", |app| {
        app.settings.interface_letters.family = Some("DejaVu Sans".to_owned());
        app.settings.code_letters = Letters {
            family: Some("DejaVu Sans Mono".to_owned()),
            size: Some(14.0),
            ..Letters::default()
        };
        app.settings.output_letters =
            Letters { family: Some("FreeMono".to_owned()), size: Some(15.0), ..Letters::default() };
        app.show("main.gs");
        app.print(&["Loaded 6 sounds", "Loaded the world"], include_str!("report.txt"));
    }),
    ("terminal", |app| app.sample_terminal(include_str!("terminal.txt"))),
    ("output", |app| {
        app.show("main.gs");
        app.end = Some(End::Failed);
        if let Some(shown) = app.tabs.shown_mut() {
            shown.line = Some(3);
        }
        app.print(&["Loaded 6 sounds", "Loaded the world"], include_str!("report.txt"));
    }),
    ("problems", |app| {
        app.show("main.gs");
        app.end = Some(End::Failed);
        app.print(&[], include_str!("problems.txt"));
    }),
    ("tuned", |app| {
        app.show("player.gs");
        app.sample_game();
        app.printed.note(NoteKind::Good, "Reloaded player.gs");
        app.printed.note(NoteKind::Typed, "player.speed * 2");
        app.printed.note(NoteKind::Answer, "300");
        app.reveal(Panel::Output);
    }),
    ("color", |app| {
        app.show("player.gs");
        app.sample_game();
        if let Some(live) = &mut app.live {
            live.picking = Some(("control Player/5".to_owned(), Hsv::from_srgb8([249, 176, 76])));
        }
    }),
    ("ended", |app| {
        app.show("player.gs");
        app.sample_game();
        app.end = Some(End::Well);
        if let Some(live) = &mut app.live {
            live.end();
        }
    }),
    ("alone", |app| {
        app.show(".png");
        app.sidebar.set_open(false);
        app.panel.set_open(false);
    }),
];
