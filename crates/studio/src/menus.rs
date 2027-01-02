//! The menu bar of a Mac, and the menu of a text. Both are made from the list of commands, so that
//! nothing is called one thing here and another there.

use std::path::PathBuf;
use std::sync::OnceLock;

use rune::{
    AboutPanel, AppHandle, Chord, El, FieldMenuContext, FieldMenuRequest, MenuItem, PopupEntry,
    PopupItem, PopupMenu, Tx, el,
};
use rune_kit::{MenuItem as Item, context_menu};
use studio_core::Panel;
use studio_core::code::LineAct;

use crate::act::{self, Act};
use crate::app::App;
use crate::commands::{
    Command::{self, *},
    written,
};
use crate::docks;
use crate::explorer::FileAct;
use crate::files::Content;
use crate::font_act::{self, FontAct};
use crate::map_act::{self, MapAct};
use crate::page_act::{self, PageAct};
use crate::particle_act::{self, ParticleAct};
use crate::song_act::{self, SongAct};
use crate::text_act::TextAct;
use crate::theme::Look;
use crate::view::panels::files::name_of;

/// The app whose menu bar it is. Without a window there is none.
static BAR: OnceLock<AppHandle<App>> = OnceLock::new();
/// How many games are in the menu.
const GAMES: usize = 10;

/// A line of a menu, with all that can change of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A command: what it is called now, whether it can be done, and whether it is ticked.
    Do(Command, &'static str, bool, Option<bool>),
    Game(PathBuf),
    More(&'static str, Vec<Line>),
    Gap,
}

/// Uses the menu bar of the system from now on.
pub fn use_bar(app: AppHandle<App>) {
    _ = BAR.set(app);
}

/// Every menu, with what is in it. The first one is that of the app, which has no name of its own.
/// They are the same whatever is open, and what can't be done is dimmed: only *Editor* has what can
/// be done to the file that is seen, as it has in Xcode. Rune adds what every app has to *Edit* and
/// *Window*.
pub fn all(app: &App) -> Vec<(&'static str, Vec<Line>)> {
    use Line::{Gap, More};
    let act = |it: Command| Line::Do(it, it.name(app), it.can(app), it.is_on(app));
    let acts = |all: &[Command]| all.iter().copied().map(act).collect::<Vec<Line>>();
    let text = |it: TextAct| act(Text(it));
    // What it is called in this menu alone, as every app has it.
    let called = |it: Command, name| Line::Do(it, name, it.can(app), None);
    let panel = |it: Panel| {
        let command = Command::Panel(it);
        Line::Do(command, docks::name(it), command.can(app), Some(app.is_in_sight(it)))
    };
    let new = [
        NewFolder,
        NewSprite,
        NewTiles,
        MarkTiles,
        NewMap,
        FromTiled,
        NewSound,
        NewSong,
        NewParticles,
        NewFont,
    ];
    let mut games: Vec<Line> = app.other_games().take(GAMES).cloned().map(Line::Game).collect();
    games.extend((!games.is_empty()).then_some(Gap));
    games.push(called(ClearGames, "Clear Menu"));
    let mut file = acts(&[NewFile, NewTab]);
    file.push(More("New", acts(&new)));
    file.extend(acts(&[AddPack, AddToGame, Organize]));
    file.extend([Gap, act(New), act(Open), act(OpenPackage), More("Open Recent", games)]);
    file.extend([Gap, act(Save), act(SaveAll), Gap]);
    file.extend(acts(&[FileAct::Rename, FileAct::Duplicate, FileAct::Trash].map(Command::File)));
    file.extend([Gap, act(Command::File(FileAct::Reveal)), act(OpenOutside), act(EditOutside)]);
    file.extend(acts(&[FileAct::CopyWholePath, FileAct::CopyPath].map(Command::File)));
    file.extend([Gap, act(CloseFile), act(OpenClosed)]);
    let mut edit = vec![Gap];
    edit.extend([TextAct::Find, TextAct::Replace, TextAct::Next, TextAct::Last].map(text));
    edit.extend([text(TextAct::FindThis), text(TextAct::ToCaret), Gap, act(Search)]);
    let mut view = acts(&[Left, Right, Bottom]);
    view.push(More(
        "Chat",
        acts(&[Command::Panel(Panel::Chat), NewChat, AddToChat, ChatChanges, ManageModels]),
    ));
    view.push(More("Panels", Panel::ALL.map(panel).to_vec()));
    view.push(More("Move into New Window", acts(&Panel::ALL.map(TakeOut))));
    view.extend([act(ResetPanels), act(CloseFolders)]);
    view.extend([Gap, act(SplitRight), act(SplitDown), act(JoinPages), Gap]);
    view.extend(acts(&[ZoomIn, ZoomOut, ZoomToFit, ActualSize]));
    view.extend([Gap, act(Larger), act(Smaller), act(UsualSize), Gap]);
    view.extend([act(Source), act(Themes)]);
    let mut go = acts(&[Find, Commands, GoToFiles]);
    go.push(Gap);
    go.extend(
        [TextAct::ToName, TextAct::ToMade, TextAct::Uses, TextAct::GoToLine, TextAct::ToBracket]
            .map(text),
    );
    go.extend([Gap, text(TextAct::NextProblem), text(TextAct::LastProblem)]);
    go.extend([Gap, text(TextAct::Back), text(TextAct::Forth)]);
    let mut game = acts(&[Play, Stop, Keep]);
    game.extend([Gap, act(Build), Gap, act(ReadAgain), act(ShowFolder)]);
    let mut window = vec![Gap];
    window.extend(acts(&[NextFile, LastFile, NextPage, LastPage]));
    vec![
        ("", vec![act(Update), Gap, act(Settings)]),
        ("File", file),
        ("Edit", edit),
        ("View", view),
        ("Go", go),
        ("Game", game),
        ("Editor", of_open(app, act)),
        ("Window", window),
        ("Help", vec![called(Docs, "Lumen Studio Help"), act(SearchDocs), act(Welcome)]),
    ]
}

/// What can be done to the file that is seen. If nothing can, it is what there is for a program.
fn of_open(app: &App, act: impl Fn(Command) -> Line) -> Vec<Line> {
    let some = |all: Vec<Command>, before: &[Command]| {
        let mut lines = Vec::new();
        for it in all.into_iter().filter(|it| !is_in_edit(it.title())) {
            if before.contains(&it) {
                lines.push(Line::Gap);
            }
            lines.push(act(it));
        }
        lines
    };
    if app.tiles().is_some() {
        return vec![act(DrawTiles), act(ReplaceTiles), Line::Gap, act(Map(MapAct::Grid))];
    }
    if app.is_drawing_tiles().is_some() {
        let mut lines = vec![act(SetUpTiles), act(ReplaceTiles), Line::Gap];
        lines.extend(of_sprite(act));
        return lines;
    }
    match app.opened().map(|it| &it.content) {
        Some(Content::Sprite(_)) => of_sprite(act),
        Some(Content::Map(_)) => {
            let gaps = [MapAct::Size, MapAct::Grid, MapAct::Objects, MapAct::Across].map(Map);
            some(map_act::ALL.iter().map(|it| Map(it.0)).collect(), &gaps)
        }
        Some(Content::Song(_)) => {
            let gaps = [SongAct::Export, SongAct::CopyPattern, SongAct::Again].map(Song);
            some(song_act::ALL.iter().map(|it| Song(it.0)).collect(), &gaps)
        }
        Some(Content::PixelFont(_)) => {
            let gaps = [FontAct::Export, FontAct::Fit, FontAct::FlipAcross, FontAct::Pencil];
            some(font_act::ALL.iter().map(|it| Font(it.0)).collect(), &gaps.map(Font))
        }
        Some(Content::Particles(_)) => {
            let gaps = [Particles(ParticleAct::Delete)];
            some(particle_act::ALL.iter().map(|it| Particles(it.0)).collect(), &gaps)
        }
        Some(Content::Text(_)) if app.page().is_some_and(|it| it.table().is_some()) => {
            let is_here = |it: &PageAct| it.is_of_table() || it.is_of_both();
            let of_table = page_act::ALL.iter().map(|it| it.0).filter(is_here);
            some(of_table.map(Page).collect(), &[Page(PageAct::RemoveRow)])
        }
        Some(Content::Text(_)) if app.writing().is_some() => {
            let of_words = page_act::ALL.iter().map(|it| it.0).filter(|it| !it.is_of_table());
            let gaps = [PageAct::Text, PageAct::Bullets, PageAct::Quote, PageAct::Indent];
            let gaps = gaps.into_iter().chain([PageAct::Duplicate]).map(Page);
            some(of_words.map(Page).collect(), &gaps.collect::<Vec<Command>>())
        }
        _ => of_text(act),
    }
}

fn of_text(act: impl Fn(Command) -> Line) -> Vec<Line> {
    let acts = |all: &[TextAct]| all.iter().map(|it| act(Text(*it))).collect::<Vec<Line>>();
    let mut all = acts(&[TextAct::Suggest, TextAct::ShowCall, TextAct::Explain, TextAct::Read]);
    all.push(Line::Gap);
    all.extend(acts(&[TextAct::Fix, TextAct::Rename, TextAct::Color, TextAct::Format]));
    all.push(Line::Gap);
    let lines = [
        LineAct::Comment,
        LineAct::Up,
        LineAct::Down,
        LineAct::CopyUp,
        LineAct::CopyDown,
        LineAct::Above,
        LineAct::Below,
        LineAct::Join,
        LineAct::Delete,
    ];
    all.push(Line::More("Lines", acts(&lines.map(TextAct::Line))));
    let selection = [
        TextAct::NextSame,
        TextAct::AllSame,
        TextAct::CaretAbove,
        TextAct::CaretBelow,
        TextAct::Grow,
        TextAct::Shrink,
    ];
    all.push(Line::More("Selection", acts(&selection)));
    let folding = [TextAct::Fold, TextAct::Unfold, TextAct::FoldAll, TextAct::UnfoldAll];
    all.push(Line::More("Folding", acts(&folding)));
    all.push(Line::More("Whitespace", acts(&[TextAct::ToSpaces, TextAct::ToTabs, TextAct::Trim])));
    all.extend([Line::Gap, act(Text(TextAct::Wrap))]);
    all
}

/// Whether the system has it in its own Edit menu, for everything that is open.
fn is_in_edit(title: &str) -> bool {
    ["Undo", "Redo", "Cut", "Copy", "Paste"].contains(&title)
}

/// There is so much to do to a sprite that it is in menus of its own.
fn of_sprite(act: impl Fn(Command) -> Line) -> Vec<Line> {
    let menus = [
        ("Selection", Act::ChooseAll),
        ("Transform", Act::FlipAcross),
        ("Colors", Act::SwapColors),
        ("Layer", Act::NewLayer),
        ("Frame", Act::NewFrame),
        ("Animation", Act::Play),
        ("View", Act::Onion),
        ("Canvas", Act::Size),
    ];
    let mut all: Vec<Line> = Vec::new();
    for (own, ..) in act::ALL {
        if let Some((name, _)) = menus.iter().find(|it| it.1 == *own) {
            all.push(Line::More(name, Vec::new()));
        }
        // Most of what is before the first of them is in the menu that every app has.
        if let Some(Line::More(_, lines)) = all.last_mut() {
            lines.push(act(Sprite(*own)));
        } else if !is_in_edit(own.title()) {
            all.push(act(Sprite(*own)));
        }
    }
    all
}

fn native(line: &Line, menu: &str, at: usize) -> MenuItem<App> {
    // Two menus can have a line of the same name.
    let id = |name: &str| format!("{menu} {at} {name}");
    match line {
        Line::Do(command, name, can, is_ticked) => {
            let command = *command;
            let mut item = MenuItem::with_action(*name, move |app: &mut App, tx: &mut Tx| {
                app.command(command, tx);
            })
            .id(id(name))
            .enabled(*can)
            // A field, a dialog and what is drawn in have the keys before the menu has them.
            .keys_first();
            if let Some(keys) = command.shortcut() {
                item = item.key_equivalent(keys);
            }
            match is_ticked {
                Some(is_ticked) => item.checked(*is_ticked),
                None => item,
            }
        }
        Line::Game(folder) => {
            let name = name_of(folder);
            let folder = folder.clone();
            let open = move |app: &mut App, _: &mut Tx| app.open_project(&folder);
            MenuItem::with_action(name.clone(), open).id(id(&name))
        }
        Line::More(name, lines) => {
            let inside = format!("{menu} {at}");
            let lines = lines.iter().enumerate().map(|(at, it)| native(it, &inside, at));
            MenuItem::submenu(*name, lines).id(id(name))
        }
        Line::Gap => MenuItem::separator(),
    }
}

/// The same as the system wants it.
pub fn items(all: &[(&'static str, Vec<Line>)]) -> Vec<MenuItem<App>> {
    let about = MenuItem::about("About Lumen Studio", |app: &mut App, _: &mut Tx| {
        let about = AboutPanel::new().name("Lumen Studio").version(env!("CARGO_PKG_VERSION"));
        if let Err(why) = about.credits("Create a game or open an existing one.").show() {
            app.problem = Some(format!("can't open the About window: {why}"));
        }
    });
    let mut items = vec![about];
    for (menu, lines) in all {
        for (at, line) in lines.iter().enumerate() {
            let item = native(line, menu, at);
            items.push(if menu.is_empty() { item } else { item.menu(*menu) });
        }
    }
    items
}

/// What can be done from the menu of a program, before and after what every field has.
const BEFORE: [TextAct; 6] =
    [TextAct::Fix, TextAct::Color, TextAct::ToMade, TextAct::Uses, TextAct::Rename, TextAct::Read];
const AFTER: [TextAct; 4] =
    [TextAct::Find, TextAct::Line(LineAct::Comment), TextAct::Format, TextAct::Suggest];

/// What is known as the line that adds it to the chat.
const TO_CHAT: &str = "Add to Chat";

fn popup(app: &App, act: TextAct) -> PopupItem {
    let item = PopupItem::new(act.title(), act.name(app)).enabled(act.can(app));
    match Text(act).shortcut() {
        Some(keys) => item.key_equivalent(keys),
        None => item,
    }
}

/// The menu of a text that is open. The caret is where it was asked for.
pub fn of_field(app: &mut App, _: &FieldMenuContext, own: PopupMenu) -> PopupMenu {
    with_own(app, &own)
}

/// What every field has, with what can be done to a text around it.
pub fn with_own(app: &App, own: &PopupMenu) -> PopupMenu {
    let mut menu = PopupMenu::new();
    if app.text().is_some_and(crate::text::TextEditor::is_ghost) {
        menu = menu.items(BEFORE.map(|it| popup(app, it))).separator();
    }
    for entry in own.entries() {
        menu = match entry.clone() {
            PopupEntry::Item(item) => menu.item(item),
            PopupEntry::Separator => menu.separator(),
            PopupEntry::Submenu { title, menu: inside, enabled } => {
                menu.submenu_enabled(title, inside, enabled)
            }
            _ => menu,
        };
    }
    let after = AFTER.into_iter().filter(|it| it.can(app)).map(|it| popup(app, it));
    menu = menu.separator().items(after);
    if app.chatting.is_there() {
        let name = Command::AddToChat.name(app);
        let add = PopupItem::new(TO_CHAT, name).enabled(Command::AddToChat.can(app));
        menu = menu.separator().item(add);
    }
    menu
}

/// Does what was chosen from it.
pub fn picked(app: &mut App, name: &str, _: &FieldMenuContext, tx: &mut Tx) {
    if let Some(act) = BEFORE.into_iter().chain(AFTER).find(|it| it.title() == name) {
        act.run(app, tx);
    } else if name == TO_CHAT {
        Command::AddToChat.run(app, tx);
    }
}

/// The menu of a field where the system draws none.
pub fn drawn(app: &App, look: &Look, layer: &mut Vec<El>) -> Option<El> {
    let (point, asked) = app.field_menu.as_ref()?;
    let mut menu = context_menu("field-menu", el().size(0.0, 0.0), Some(*point))
        .label("The text")
        .min_width(210.0)
        .on_close_tx(|app: &mut App, tx: &mut Tx| {
            if app.field_menu.take().is_some() {
                tx.resolve_field_menu(None);
            }
        });
    for entry in asked.entries() {
        menu = match entry {
            PopupEntry::Item(it) => {
                let id = it.id().to_owned();
                let mut item = Item::new(it.title()).disabled(!it.is_enabled()).on_select_tx(
                    move |app: &mut App, tx: &mut Tx| {
                        app.field_menu = None;
                        tx.resolve_field_menu(Some(&id));
                    },
                );
                if let Some(keys) = it.key_equivalent_shortcut() {
                    let keys = Chord::parse(&keys.to_string()).ok();
                    item = item.shortcut(keys.map_or_else(String::new, |it| written(&it)));
                }
                menu.item(item)
            }
            PopupEntry::Separator => menu.separator(),
            _ => menu,
        };
    }
    Some(menu.build(&look.kit, layer))
}

impl App {
    pub fn ask_field_menu(&mut self, asked: FieldMenuRequest, _: &mut Tx) {
        self.field_menu = Some((asked.point(), asked.into_menu()));
    }

    /// Has the menu bar say what can be done now, if that is something else than before.
    pub fn follow_menus(&mut self) {
        let Some(bar) = BAR.get() else { return };
        let all = all(self);
        if self.menus == all {
            return;
        }
        if let Err(why) = bar.set_menu(items(&all)) {
            eprintln!("the menus can't be shown: {why:?}");
        }
        self.menus = all;
    }
}
