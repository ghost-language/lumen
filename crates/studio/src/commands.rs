//! Everything that can be done from anywhere. The keys, the menus, the buttons' tooltips and
//! the list of commands are all made from this one list.

use rune::{Chord, Icon, KeyEvent, Shortcut, Tx};
use rune_kit::MenuItem;
use studio_core::{Dock, Edge, Panel};

use crate::act::{self, Act};
use crate::app::{App, Over};
use crate::docks;
use crate::explorer::FileAct;
use crate::font_act::{self, FontAct};
use crate::icons;
use crate::live::Live;
use crate::map_act::{self, MapAct};
use crate::new_tab;
use crate::page_act::{self, PageAct};
use crate::particle_act::{self, ParticleAct};
use crate::song_act::{self, SongAct};
use crate::tabs::Shown;
use crate::text::TextEditor;
use crate::text_act::{self, TextAct};

/// Something that can be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Play,
    Stop,
    /// Writes what was changed in the running game into its program.
    Keep,
    /// Saves the sprite or the map that is seen.
    Save,
    /// Saves everything that is open.
    SaveAll,
    /// Makes a file, whatever is in it, or a folder.
    NewFile,
    NewFolder,
    /// Opens a page that says what could be opened.
    NewTab,
    /// Makes a game.
    New,
    NewSprite,
    /// Makes a picture for tiles, and what is known of them.
    NewTiles,
    Open,
    OpenPackage,
    /// Forgets the games that were open before.
    ClearGames,
    Find,
    /// The same, with only what can be done.
    Commands,
    /// Looks through all files of the game.
    Search,
    /// Gives the list of files the keys.
    GoToFiles,
    CloseFile,
    OpenClosed,
    NextFile,
    LastFile,
    /// Makes a page beside the one that is seen, or under it.
    SplitRight,
    SplitDown,
    /// Goes to the page beside it.
    NextPage,
    LastPage,
    /// Puts every tab on one page.
    JoinPages,
    Source,
    /// The sides of the window.
    Left,
    Right,
    Bottom,
    /// Puts every panel where it was at first.
    ResetPanels,
    ReadAgain,
    /// Makes a file of the game that others can play.
    Build,
    /// Closes every folder in the list of files.
    CloseFolders,
    /// How large what is looked at is drawn.
    ZoomIn,
    ZoomOut,
    ZoomToFit,
    ActualSize,
    /// How large the letters of code are.
    Larger,
    Smaller,
    UsualSize,
    ShowFolder,
    OpenOutside,
    Themes,
    Settings,
    /// Looks for a new version of the app, or starts the one that is there already.
    Update,
    /// Shows the documentation.
    Docs,
    /// Finds something in it.
    SearchDocs,
    /// Shows what was seen when the app started.
    Welcome,
    /// Makes a map.
    NewMap,
    /// Makes a sound, or a song.
    NewSound,
    NewSong,
    /// Makes particles.
    NewParticles,
    /// Makes a font of pixels.
    NewFont,
    /// Takes a pack of pictures and sounds into the library.
    AddPack,
    /// Makes resources of what is chosen in a pack.
    AddToGame,
    /// Puts the files of a game into the folders of Lumen.
    Organize,
    /// Makes one of ours of the map of Tiled that is seen.
    FromTiled,
    /// Says of the tiles in the picture that is seen which are in the way, and more.
    MarkTiles,
    /// Goes from what is known of the tiles that are seen to drawing them, and back.
    DrawTiles,
    SetUpTiles,
    /// Takes another picture for them.
    ReplaceTiles,
    /// Edits the image that is seen in another app.
    EditOutside,
    /// Begins to talk about something else.
    NewChat,
    /// Adds what is selected to the next message, or the file.
    AddToChat,
    /// Shows the changes that were made in the chat.
    ChatChanges,
    /// Shows who can be talked to.
    ManageModels,
    /// Shows a panel, or hides it.
    Panel(Panel),
    /// Gives a panel a window of its own.
    TakeOut(Panel),
    /// Something that is done with the file that is seen, as a file.
    File(FileAct),
    /// Something that is done to the sprite that is seen.
    Sprite(Act),
    /// Something that is done to the map that is seen, or to the tiles of a sheet.
    Map(MapAct),
    /// Something that is done to the text that is seen.
    Text(TextAct),
    /// Something that is done to the song that is seen, or to the sound.
    Song(SongAct),
    /// Something that is done to the particles that are seen.
    Particles(ParticleAct),
    /// Something that is done to the font of pixels that is seen.
    Font(FontAct),
    Page(PageAct),
}

use Command::*;

/// It is called what the system calls it, as in VS Code.
const REVEAL_GAME: &str = if cfg!(target_os = "macos") {
    "Reveal Game in Finder"
} else if cfg!(windows) {
    "Reveal Game in File Explorer"
} else {
    "Open Game Folder"
};

/// How keys are written: as signs on a Mac, and elsewhere as words with room between them.
pub fn written(keys: &Chord) -> String {
    // The arrow that means Tab isn't known to everybody.
    let keys = keys.label().replace('⇥', "Tab");
    if cfg!(target_os = "macos") { keys } else { keys.replace('+', " ") }
}

impl Command {
    /// Every one of the app itself, in the order they are listed.
    const OWN: [Command; 68] = [
        Play,
        Stop,
        Save,
        SaveAll,
        Keep,
        NewFile,
        NewFolder,
        NewTab,
        New,
        NewSprite,
        NewTiles,
        NewMap,
        NewSound,
        NewSong,
        NewParticles,
        NewFont,
        AddPack,
        AddToGame,
        Organize,
        FromTiled,
        MarkTiles,
        DrawTiles,
        SetUpTiles,
        ReplaceTiles,
        EditOutside,
        Open,
        OpenPackage,
        ClearGames,
        Find,
        Commands,
        Search,
        GoToFiles,
        CloseFile,
        OpenClosed,
        NextFile,
        LastFile,
        SplitRight,
        SplitDown,
        NextPage,
        LastPage,
        JoinPages,
        Source,
        Left,
        Right,
        Bottom,
        ResetPanels,
        ReadAgain,
        Build,
        CloseFolders,
        ZoomIn,
        ZoomOut,
        ZoomToFit,
        ActualSize,
        Larger,
        Smaller,
        UsualSize,
        ShowFolder,
        OpenOutside,
        Themes,
        Settings,
        Update,
        Docs,
        SearchDocs,
        Welcome,
        NewChat,
        AddToChat,
        ChatChanges,
        ManageModels,
    ];

    /// Every one, in the order they are listed.
    pub fn all() -> impl Iterator<Item = Command> {
        let of_maps = map_act::ALL.iter().map(|it| Map(it.0));
        let of_texts = text_act::ALL.iter().map(|it| Text(it.0));
        let of_songs = song_act::ALL.iter().map(|it| Song(it.0));
        let of_particles = particle_act::ALL.iter().map(|it| Particles(it.0));
        let of_fonts = font_act::ALL.iter().map(|it| Font(it.0));
        let of_pages = page_act::ALL.iter().map(|it| Page(it.0));
        let of_sprites = act::ALL.iter().map(|it| Sprite(it.0));
        let panels = Panel::ALL.into_iter().map(Command::Panel);
        let taken_out = Panel::ALL.into_iter().map(TakeOut);
        // These are among the app's own already.
        let is_own = |it: &FileAct| matches!(it, FileAct::Outside | FileAct::Beside);
        // These are about the list of files, where they have a menu and keys.
        let is_of_list = |it: &FileAct| {
            matches!(it, FileAct::Cut | FileAct::Copy | FileAct::Paste | FileAct::FindIn)
        };
        let of_files = FileAct::ALL.into_iter().filter(move |it| !is_own(it) && !is_of_list(it));
        Command::OWN
            .into_iter()
            .chain(of_files.map(Command::File))
            .chain(panels)
            .chain(taken_out)
            .chain(of_sprites)
            .chain(of_maps)
            .chain(of_texts)
            .chain(of_songs)
            .chain(of_particles)
            .chain(of_fonts)
            .chain(of_pages)
    }

    /// What *Undo* and *Redo* are called where there is room to say what they do: *Undo Move
    /// Layer*. A text doesn't know what its steps are.
    pub fn step(self, app: &App) -> Option<String> {
        let is_back = match self {
            Sprite(Act::Undo) | Map(MapAct::Undo) | Song(SongAct::Undo) => true,
            Particles(ParticleAct::Undo) | Font(FontAct::Undo) => true,
            Sprite(Act::Redo) | Map(MapAct::Redo) | Song(SongAct::Redo) => false,
            Particles(ParticleAct::Redo) | Font(FontAct::Redo) => false,
            _ => return None,
        };
        /// What is taken back or done again in what is open.
        macro_rules! of {
            ($it:expr) => {
                if is_back { $it.document.can_undo()? } else { $it.document.can_redo()? }
            };
        }
        let step = match self {
            Sprite(_) => of!(app.sprite()?),
            Map(_) => match app.tiles() {
                Some(it) => of!(it),
                None => of!(app.map()?),
            },
            Song(_) => of!(app.song()?),
            Particles(_) => of!(app.particles()?),
            _ => of!(app.pixel_font()?),
        };
        Some(format!("{} {step}", if is_back { "Undo" } else { "Redo" }))
    }

    /// What it is called. Some do the opposite when they are used again.
    pub fn name(self, app: &App) -> &'static str {
        let either = |is: bool, one, other| if is { one } else { other };
        match self {
            Play => either(app.is_running(), "Restart", "Play"),
            Stop => "Stop",
            Keep => "Apply Changes to Code",
            Save => "Save",
            NewSprite => "New Sprite…",
            NewTiles => "New Tileset…",
            NewMap => "New Map…",
            NewSound => "New Sound…",
            NewSong => "New Song…",
            NewParticles => "New Particles…",
            NewFont => "New Font…",
            AddPack => "Add Pack…",
            AddToGame => "Add to Game…",
            Organize => "Organize Game…",
            FromTiled | MarkTiles | DrawTiles | SetUpTiles | ReplaceTiles | EditOutside | Docs
            | SearchDocs | Welcome | GoToFiles => self.title(),
            SaveAll | NewTab | Commands | CloseFolders | Search => self.title(),
            SplitRight | SplitDown | NextPage | LastPage | JoinPages => self.title(),
            Larger | Smaller | UsualSize => self.title(),
            ZoomIn | ZoomOut | ZoomToFit | ActualSize => self.title(),
            NewFile => "New File",
            NewFolder => "New Folder",
            Command::File(act) => act.title(),
            Sprite(act) => act.name(app),
            Map(act) => act.name(app),
            Text(act) => act.name(app),
            Song(act) => act.name(app),
            Particles(act) => act.name(app),
            Font(act) => act.title(),
            Page(act) => act.name(app),
            ClearGames => self.title(),
            New => "New Game…",
            Open => "Open Game…",
            OpenPackage => "Open Package…",
            Find => "Go to File",
            Source => either(app.is_source(), app.called_page(), "Show Source"),
            Left => either(app.is_open(Dock::Left), "Hide Left Sidebar", "Show Left Sidebar"),
            Right => either(app.is_open(Dock::Right), "Hide Right Sidebar", "Show Right Sidebar"),
            Bottom => either(app.is_open(Dock::Bottom), "Hide Bottom Panel", "Show Bottom Panel"),
            Command::Panel(panel) => {
                let [show, hide] = docks::said(panel);
                either(app.is_in_sight(panel) && app.home(panel).is_none(), hide, show)
            }
            TakeOut(_) => self.title(),
            ResetPanels | NewChat | ChatChanges => self.title(),
            AddToChat => {
                either(app.selected_lines().is_some(), "Add Selection to Chat", "Add File to Chat")
            }
            ManageModels => "Manage Models…",
            ReadAgain => "Refresh Files",
            Build => "Build Game…",
            ShowFolder => REVEAL_GAME,
            OpenOutside => "Open in Default App",
            Themes => "Color Theme…",
            Settings => "Settings…",
            Update => {
                either(app.updating.ready().is_some(), "Restart to Update", "Check for Updates…")
            }
            CloseFile => "Close Tab",
            OpenClosed => "Reopen Closed Tab",
            NextFile => "Next Tab",
            LastFile => "Previous Tab",
        }
    }

    /// Whether it is on, if it is something that stays on. A menu has a checkmark for it.
    pub fn is_on(self, app: &App) -> Option<bool> {
        match self {
            Sprite(act) => act.is_on(app),
            Map(act) => act.is_on(app),
            Text(act) => act.is_on(app),
            Song(act) => act.is_on(app),
            _ => None,
        }
    }

    /// What else it is found by in the palette, such as what another editor calls it.
    pub fn known_as(self) -> &'static str {
        match self {
            Text(act) => act.known_as(),
            Docs => "Help",
            _ => "",
        }
    }

    /// What it does, whatever is shown now.
    pub fn title(self) -> &'static str {
        match self {
            Play => "Play or Restart",
            New => "New Game",
            Open => "Open Game",
            OpenPackage => "Open Package",
            ClearGames => "Clear Recent Games",
            Source => "Show Preview or Source",
            Left => "Show or Hide Left Sidebar",
            Right => "Show or Hide Right Sidebar",
            Bottom => "Show or Hide Bottom Panel",
            Command::Panel(panel) => docks::said(panel)[0],
            TakeOut(panel) => docks::taken_out(panel),
            ResetPanels => "Reset Panel Layout",
            Themes => "Color Theme",
            Settings => "Settings",
            Update => "Check for Updates",
            CloseFile => "Close Tab",
            OpenClosed => "Reopen Closed Tab",
            NextFile => "Next Tab",
            LastFile => "Previous Tab",
            Stop => "Stop",
            Keep => "Apply Changes to Code",
            Save => "Save",
            SaveAll => "Save All",
            NewFile => "New File",
            NewFolder => "New Folder",
            NewTab => "New Tab",
            SplitRight => "Split Right",
            SplitDown => "Split Down",
            NextPage => "Next Split",
            LastPage => "Previous Split",
            JoinPages => "Join All Splits",
            Commands => "Command Palette",
            Search => "Find in Files",
            CloseFolders => "Collapse All Folders",
            ZoomIn => "Zoom In",
            ZoomOut => "Zoom Out",
            ZoomToFit => "Zoom to Fit",
            ActualSize => "Actual Size",
            Larger => "Increase Font Size",
            Smaller => "Decrease Font Size",
            UsualSize => "Reset Font Size",
            Command::File(act) => act.title(),
            NewSprite => "New Sprite",
            NewTiles => "New Tileset",
            NewMap => "New Map",
            NewSound => "New Sound",
            NewSong => "New Song",
            NewParticles => "New Particles",
            NewFont => "New Font",
            AddPack => "Add Pack",
            AddToGame => "Add to Game",
            Organize => "Organize Game",
            FromTiled => "Convert to Lumen Map",
            MarkTiles => "New Tileset from Image",
            DrawTiles => "Draw Tiles",
            SetUpTiles => "Set Up Tiles",
            ReplaceTiles => "Replace Tileset Image…",
            EditOutside => "Edit Image in Another App",
            Sprite(act) => act.title(),
            Map(act) => act.title(),
            Text(act) => act.title(),
            Song(act) => act.title(),
            Particles(act) => act.title(),
            Page(act) => act.title(),
            Font(act) => act.title(),
            Find => "Go to File",
            ReadAgain => "Refresh Files",
            Build => "Build Game…",
            ShowFolder => REVEAL_GAME,
            OpenOutside => "Open in Default App",
            Docs => "Documentation",
            SearchDocs => "Search Documentation",
            Welcome => "Welcome",
            GoToFiles => "Focus on Resources",
            NewChat => "New Chat",
            AddToChat => "Add to Chat",
            ChatChanges => "Review Changes from Chat",
            ManageModels => "Manage Models",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Play => &icons::PLAY,
            Stop => &icons::STOP,
            Save | Keep => &icons::SAVE,
            SaveAll => &icons::SAVE_ALL,
            NewFile => &icons::NEW_FILE,
            NewFolder => &icons::ADD_FOLDER,
            NewTab => &icons::PLUS,
            SplitRight => &icons::COLUMNS,
            SplitDown => &icons::ROWS,
            NextPage => &icons::RIGHT,
            LastPage => &icons::LEFT,
            JoinPages => &icons::JOIN,
            Commands => &icons::COMMAND,
            Search => &icons::FILE_SEARCH,
            CloseFolders => &icons::COLLAPSE,
            ZoomIn => &icons::PLUS,
            ZoomOut => &icons::MINUS,
            ZoomToFit | ActualSize => &icons::FIT,
            Larger => &icons::LARGER,
            Smaller => &icons::SMALLER,
            UsualSize => &icons::FIT,
            Command::File(act) => act.icon(),
            NewSprite => &icons::SPRITE,
            NewTiles => &icons::TILES,
            NewMap | FromTiled => &icons::MAP,
            NewSound => &icons::SOUND,
            NewSong => &icons::MUSIC,
            NewParticles => &icons::PARTICLES,
            NewFont => &icons::FONT,
            AddPack | AddToGame => &icons::PACKAGE,
            Organize => &icons::LIST_TREE,
            MarkTiles | SetUpTiles => &icons::EDIT_TILES,
            DrawTiles => &icons::PENCIL,
            ReplaceTiles => &icons::PICTURE,
            EditOutside => &icons::OPEN_OUTSIDE,
            Sprite(act) => act.icon(),
            Map(act) => act.icon(),
            Text(act) => act.icon(),
            Song(act) => act.icon(),
            Particles(act) => act.icon(),
            Font(act) => act.icon(),
            Page(act) => act.icon(),
            New => &icons::NEW,
            Open => &icons::FOLDER_OPEN,
            OpenPackage => &icons::PACKAGE,
            ClearGames => &icons::CLEAR,
            Find => &icons::SEARCH,
            Source => &icons::SOURCE,
            Left => &icons::SIDE_LEFT,
            Right => &icons::SIDE_RIGHT,
            Bottom => &icons::SIDE_BOTTOM,
            Command::Panel(panel) => docks::icon_of(panel),
            TakeOut(_) => &icons::APP,
            ResetPanels => &icons::COME_BACK,
            ReadAgain => &icons::AGAIN,
            Build => &icons::PACKAGE,
            ShowFolder => &icons::FOLDER,
            OpenOutside => &icons::OPEN_OUTSIDE,
            Themes => &icons::COLORS,
            Settings => &icons::SETTINGS,
            Update => &icons::RELOADED,
            Docs => &icons::PAGE,
            SearchDocs => &icons::TEXT_SEARCH,
            Welcome => &icons::LOGO,
            GoToFiles => &icons::LIST,
            NewChat => &icons::NEW_CHAT,
            AddToChat => &icons::CHAT,
            ChatChanges => &icons::CHANGES,
            ManageModels => &icons::KEY,
            CloseFile => &icons::CLOSE,
            OpenClosed => &icons::BACK,
            NextFile => &icons::RIGHT,
            LastFile => &icons::LEFT,
        }
    }

    /// The keys that do it, the one that is written first. `mod` is ⌘ on a Mac and Ctrl elsewhere,
    /// and Tab is held with Control on every system.
    fn chords(self) -> &'static [&'static str] {
        match self {
            Play => &["mod+r", "f5"],
            Stop => &["shift+f5"],
            NewFile => &["mod+n"],
            NewTab => &["mod+t"],
            Search => &["mod+shift+f"],
            Open => &["mod+o"],
            Find => &["mod+k", "mod+p"],
            Commands => &["mod+shift+p"],
            Source => &["mod+alt+p"],
            Left => &["mod+b"],
            Right => &["mod+i"],
            // As the panel at the bottom of Xcode has it.
            Bottom => &["mod+shift+y"],
            ReadAgain => &["mod+shift+r"],
            Build => &["mod+shift+b"],
            GoToFiles => &["mod+shift+e"],
            Settings => &["mod+,"],
            Docs if cfg!(target_os = "macos") => &["mod+shift+/", "f1"],
            Docs => &["f1"],
            SearchDocs => &["shift+f1"],
            CloseFile => &["mod+w"],
            OpenClosed => &["mod+shift+t"],
            NextFile => &["ctrl+tab", "mod+shift+]"],
            LastFile => &["ctrl+shift+tab", "mod+shift+["],
            SplitRight => &["mod+\\"],
            SplitDown => &["mod+alt+\\"],
            NextPage => &["mod+alt+right"],
            LastPage => &["mod+alt+left"],
            // Only one of them has something to do, mostly.
            Save | Keep => &["mod+s"],
            SaveAll => &["mod+alt+s"],
            NewSprite => &["mod+shift+n"],
            NewMap => &["mod+shift+m"],
            ZoomIn | Larger => &["mod+=", "mod++"],
            ZoomOut | Smaller => &["mod+-"],
            ZoomToFit | UsualSize => &["mod+0"],
            ActualSize => &["mod+alt+0"],
            // Its keys are in the list of what can be done to one.
            Sprite(_) | Map(_) | Text(_) | Song(_) | Particles(_) | Font(_) | Page(_) => &[],
            New | NewFolder | NewSound | NewSong | NewParticles | NewFont | AddPack | AddToGame
            | Organize | FromTiled | MarkTiles | DrawTiles | SetUpTiles | ReplaceTiles
            | EditOutside | NewTiles | JoinPages => &[],
            Command::Panel(Panel::Chat) if cfg!(target_os = "macos") => &["ctrl+mod+i"],
            Command::Panel(Panel::Chat) => &["mod+alt+i"],
            Command::Panel(Panel::Terminal) => &["ctrl+`"],
            Update | Welcome | NewChat | AddToChat | ChatChanges | ManageModels => &[],
            ResetPanels | Command::Panel(_) | TakeOut(_) | ShowFolder | OpenOutside | Themes => &[],
            OpenPackage | ClearGames | CloseFolders | Command::File(_) => &[],
        }
    }

    /// The first of its keys, as the menu bar of a Mac takes it.
    pub fn shortcut(self) -> Option<Shortcut> {
        let keys = match self {
            Text(act) => act.first_chord()?,
            _ => self.chords().first()?,
        };
        keys.parse().ok()
    }

    /// How its key is written.
    pub fn keys(self) -> Option<String> {
        match self {
            Sprite(act) => return act.keys(),
            Map(act) => return act.keys(),
            Text(act) => return act.keys(),
            Song(act) => return act.keys(),
            Particles(act) => return act.keys(),
            Font(act) => return act.keys(),
            Page(act) => return act.keys(),
            _ => {}
        }
        Some(written(&Chord::parse(self.chords().first()?).ok()?))
    }

    /// Whether something comes to be seen in the main window that somebody would look at then.
    pub fn is_seen(self, app: &App) -> bool {
        let is_done_at_once = matches!(
            self,
            Play | Stop
                | Settings
                | Save
                | SaveAll
                | Keep
                | ReadAgain
                | ZoomIn
                | ZoomOut
                | ZoomToFit
                | ActualSize
                | Larger
                | Smaller
                | UsualSize
                | Build
                | ClearGames
                | ShowFolder
                | ResetPanels
                | Command::Panel(_)
                | TakeOut(_)
                | Sprite(_)
                | Map(_)
                | Song(_)
                | Particles(_)
                | Font(_)
                | Page(_)
        );
        !is_done_at_once || self.name(app).ends_with('…') && self != Build
    }

    /// The one that a key does. If there are two, it is the one that has something to do.
    pub fn of(event: &KeyEvent, app: &App, tx: &Tx) -> Option<Command> {
        let is_one = |keys: &str| Chord::parse(keys).is_ok_and(|it| it.matches_tx(event, tx));
        let is_it = |command: &Command| command.chords().iter().any(|it| is_one(it));
        let panels = [Panel::Chat, Panel::Terminal].map(Command::Panel);
        let mut those = Command::OWN.into_iter().chain(panels).filter(is_it);
        let first = those.next()?;
        // In a program that key asks about what the caret is at.
        let is_asking = TextAct::Read.is_key(event, tx);
        if first == Docs && is_asking && app.text().is_some_and(TextEditor::is_ghost) {
            return None;
        }
        let one = if first.can(app) { Some(first) } else { those.find(|it| it.can(app)) };
        if page_act::is_for_words(app, event, tx) {
            return None;
        }
        // Those keys do something else where there is nothing to draw larger.
        let is_shared = matches!(first, ZoomIn | ZoomOut | ZoomToFit | ActualSize);
        one.or((!is_shared).then_some(first))
    }

    /// Whether it does anything now.
    pub fn can(self, app: &App) -> bool {
        match self {
            Build => app.project.is_some(),
            ClearGames => app.other_games().next().is_some(),
            Play | ReadAgain | ShowFolder | NewSprite | NewTiles | NewMap | NewSound | NewSong
            | NewParticles | NewFont | AddPack => app.project.is_some(),
            Organize => app.project.as_ref().is_some_and(|it| it.has_to_organize()),
            AddToGame => app.pack().is_some_and(|it| !it.1.usable().is_empty()),
            NewFile | NewFolder | NewTab | Search | GoToFiles => app.project.is_some(),
            CloseFolders => !app.folders.is_empty(),
            SaveAll => app.tabs.every().any(Shown::is_changed),
            SplitRight | SplitDown => app.opened().is_some(),
            NextPage | LastPage | JoinPages => app.tabs.is_split(),
            ZoomIn | ZoomOut | ZoomToFit | ActualSize => app.viewed().is_some(),
            Larger | Smaller | UsualSize => app.text().is_some(),
            Command::File(act) => act.can(&app.meant_files()),
            FromTiled => app.is_tiled(),
            MarkTiles => app.opened().is_some_and(|it| it.file.is_png()),
            DrawTiles => app.tiles().is_some_and(|it| it.drawing.is_some()),
            SetUpTiles => app.is_drawing_tiles() == Some(true),
            ReplaceTiles => app.is_drawing_tiles().is_some(),
            EditOutside => app.can_edit_outside(),
            Stop => app.is_running(),
            Keep => app.live.as_ref().is_some_and(Live::has_unkept),
            Save => app.is_changed(),
            Sprite(act) => act.can(app),
            Map(act) => act.can(app),
            Text(act) => act.can(app),
            Song(act) => act.can(app),
            Particles(act) => act.can(app),
            Font(act) => act.can(app),
            Page(act) => act.can(app),
            CloseFile => app.opened().is_some(),
            OpenClosed => app.tabs.has_closed(),
            NextFile | LastFile => app.tabs.all().len() > 1,
            OpenOutside => app.opened().is_some_and(|it| !new_tab::is_own(&it.file.path)),
            Left => app.can_open(Dock::Left),
            Right => app.can_open(Dock::Right),
            Bottom => app.can_open(Dock::Bottom),
            Command::Panel(Panel::Chat) | NewChat => app.project.is_some(),
            AddToChat => app.open_for_chat().is_some(),
            ChatChanges => app.chatting.talk().is_some_and(|it| !it.changes.is_empty()),
            ManageModels => true,
            // Without a game it is what is seen.
            Welcome => app.project.is_some(),
            Command::Panel(panel) => app.has(panel),
            TakeOut(panel) => app.has(panel) && app.home(panel).is_none(),
            Source => app.tabs.shown().is_some_and(Shown::has_page),
            New | Open | OpenPackage | Find | Commands | Themes | Settings | Update | Docs
            | SearchDocs | ResetPanels => true,
        }
    }

    /// Does it, if it can be done now.
    pub fn run(self, app: &mut App, tx: &mut Tx) {
        if !self.can(app) {
            return;
        }
        match self {
            Play => app.play(),
            Stop => app.stop(),
            Save => app.save_shown(),
            SaveAll => app.save_all(),
            Keep => app.keep(None),
            NewFile => app.begin_new(None, false, tx),
            NewFolder => app.begin_new(None, true, tx),
            NewTab => app.open_new_tab(tx),
            SplitRight => app.split(Edge::Right, tx),
            SplitDown => app.split(Edge::Bottom, tx),
            NextPage => app.next_page(true),
            LastPage => app.next_page(false),
            JoinPages => app.join_pages(),
            Commands => app.find_command(tx),
            Search => app.begin_searching(false, tx),
            CloseFolders => app.folders.clear(),
            ZoomIn | ZoomOut | ZoomToFit | ActualSize => {
                let Some(place) = app.viewed() else { return };
                app.look(place, tx, |view| match self {
                    ZoomIn => view.closer(None),
                    ZoomOut => view.further(None),
                    ZoomToFit => view.fit(),
                    _ => view.usual(),
                });
            }
            Larger => app.change_size(1, tx),
            Smaller => app.change_size(-1, tx),
            UsualSize => app.change_size(0, tx),
            Command::File(act) => act.run(app, &app.meant_files(), tx),
            NewSprite => app.show_over(Some(Over::NewSprite), tx),
            NewTiles => app.show_over(Some(Over::NewTiles), tx),
            NewMap => app.show_over(Some(Over::NewMap), tx),
            NewSound => app.show_over(Some(Over::NewSound), tx),
            NewSong => app.show_over(Some(Over::NewSong), tx),
            NewParticles => app.show_over(Some(Over::NewParticles), tx),
            NewFont => app.show_over(Some(Over::NewFont), tx),
            AddPack => app.ask_for_pack(tx),
            AddToGame => app.begin_taking(tx),
            Organize => app.begin_organizing(tx),
            FromTiled => app.take_from_tiled(),
            MarkTiles => app.mark_picture(),
            DrawTiles => app.draw_tiles(),
            SetUpTiles => app.set_up_tiles(),
            EditOutside => app.edit_outside(tx),
            ReplaceTiles => app.ask_for_image("Choose an Image for the Tileset", tx, |app, it| {
                app.replace_tiles(it);
            }),
            Sprite(act) => act.run(app, tx),
            Map(act) => act.run(app, tx),
            Text(act) => act.run(app, tx),
            Song(act) => act.run(app, tx),
            Particles(act) => act.run(app, tx),
            Font(act) => act.run(app, tx),
            Page(act) => act.run(app, tx),
            New => app.show_over(Some(Over::NewGame), tx),
            Open => app.ask_for_project(tx),
            OpenPackage => app.ask_for_package(tx),
            ClearGames => app.forget_games(),
            Find => app.show_over(Some(Over::Palette), tx),
            Source => app.show_source(!app.is_source()),
            CloseFile => app.close_shown(),
            OpenClosed => app.open_closed(),
            NextFile => app.step(true),
            LastFile => app.step(false),
            Left => app.toggle(Dock::Left, tx),
            Right => app.toggle(Dock::Right, tx),
            Bottom => app.toggle(Dock::Bottom, tx),
            Command::Panel(Panel::Terminal) => app.show_or_leave_terminal(tx),
            Command::Panel(panel) if let Some(home) = app.home(panel) => app.open_window(home, tx),
            TakeOut(panel) => app.take_out(panel, None),
            Command::Panel(Panel::Chat) if !app.is_in_sight(Panel::Chat) => app.show_chat(tx),
            Command::Panel(panel) => app.show_or_hide(panel),
            NewChat => app.new_chat(tx),
            AddToChat => app.add_selection_to_chat(tx),
            ChatChanges => app.show_changes(None, tx),
            ManageModels => app.manage_models(tx),
            ResetPanels => app.reset_panels(),
            ReadAgain => app.read_again(),
            Build => app.ask_for_build(tx),
            ShowFolder => {
                let folder = app.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
                if let Err(why) = tx.reveal_path(&folder) {
                    app.problem = Some(format!("can't show `{}`: {why}", folder.display()));
                }
            }
            OpenOutside => {
                if let Some(path) = app.opened().map(|opened| opened.file.path.clone()) {
                    app.open_file_outside(&path, tx);
                }
            }
            Themes => app.show_over(Some(Over::Themes), tx),
            Settings => app.open_settings(None, tx),
            Update => app.check_for_updates(tx),
            Docs => app.show_docs(tx),
            SearchDocs => app.search_docs("", tx),
            Welcome => app.show_over(Some(Over::Splash), tx),
            GoToFiles => app.go_to_files(tx),
        }
    }

    /// It in a menu.
    pub fn item(self, app: &App) -> MenuItem {
        self.plain(app).icon(self.icon())
    }

    /// It in a menu that has no icons for what is done.
    pub fn plain(self, app: &App) -> MenuItem {
        let item = self.bare(app);
        match self.keys() {
            Some(keys) => item.shortcut(keys),
            None => item,
        }
    }

    /// It in a context menu, which never says a shortcut.
    pub fn bare(self, app: &App) -> MenuItem {
        MenuItem::new(self.name(app)).on_select_tx(move |app: &mut App, tx| {
            app.close_menus();
            self.run(app, tx);
        })
    }
}
