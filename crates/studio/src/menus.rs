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
pub fn all(app: &App) -> Vec<(&'static str, Vec<Line>)> {
    use Line::{Gap, More};
    let act = |it: Command| Line::Do(it, it.name(app), it.can(app), None);
    let acts = |all: &[Command]| all.iter().copied().map(act).collect::<Vec<Line>>();
    let text = |it: TextAct| act(Text(it));
    let line = |it: LineAct| text(TextAct::Line(it));
    let panel = |it: Panel| {
        let command = Command::Panel(it);
        Line::Do(command, docks::name(it), command.can(app), Some(app.is_in_sight(it)))
    };
    let new = [NewFolder, NewSprite, NewTiles, NewMap, NewSound, NewSong, NewParticles, NewFont];
    let games: Vec<Line> = app.settings.games.iter().take(GAMES).cloned().map(Line::Game).collect();
    let mut file = acts(&[NewFile, NewTab]);
    file.push(More("New", acts(&new)));
    file.extend([Gap, act(New), act(Open), act(OpenPackage)]);
    if !games.is_empty() {
        file.push(More("Open Recent", games));
    }
    file.extend([Gap, act(Save), act(SaveAll), Gap]);
    file.extend(acts(&[FileAct::Rename, FileAct::Duplicate, FileAct::Reveal].map(Command::File)));
    file.extend([Gap, act(CloseFile), act(OpenClosed)]);
    let mut edit = vec![Gap, text(TextAct::Find), text(TextAct::Replace), act(Search), Gap];
    edit.extend([LineAct::Comment, LineAct::Up, LineAct::Down, LineAct::CopyDown].map(line));
    edit.extend([
        line(LineAct::Delete),
        text(TextAct::NextSame),
        text(TextAct::Rename),
        Gap,
        text(TextAct::Format),
    ]);
    let mut view = acts(&[Left, Right, Bottom]);
    view.push(More(
        "Chat",
        acts(&[Command::Panel(Panel::Chat), NewChat, AddToChat, ChatChanges, ManageModels]),
    ));
    view.push(More("Panels", Panel::ALL.map(panel).to_vec()));
    view.push(More("Move into New Window", acts(&Panel::ALL.map(TakeOut))));
    view.extend([Gap, act(SplitRight), act(SplitDown), act(JoinPages), Gap]);
    view.extend([act(ResetPanels), Gap]);
    view.extend(acts(&[ZoomIn, ZoomOut, ZoomToFit, ActualSize]));
    view.extend([Gap, act(Larger), act(Smaller), act(UsualSize), Gap]);
    view.extend([act(Source), text(TextAct::Wrap), act(Theme), act(Themes)]);
    let mut go = acts(&[Find, Commands, GoToFiles]);
    go.push(Gap);
    go.extend(
        [TextAct::ToName, TextAct::ToMade, TextAct::Uses, TextAct::GoToLine, TextAct::NextProblem]
            .map(text),
    );
    go.extend([Gap, text(TextAct::Back), text(TextAct::Forth), Gap]);
    go.extend([act(NextFile), act(LastFile)]);
    go.extend([act(NextPage), act(LastPage)]);
    let game = vec![act(Play), act(Stop), Gap, act(Build), Gap, act(ReadAgain), act(ShowFolder)];
    let mut all = vec![
        ("", vec![act(Settings)]),
        ("File", file),
        ("Edit", edit),
        ("View", view),
        ("Go", go),
        ("Game", game),
    ];
    // What is open has a menu of its own, if it can be drawn or played.
    match app.opened().map(|it| &it.content) {
        Some(Content::Sprite(_)) => all.push(("Sprite", of_sprite(act))),
        Some(Content::Map(_)) => {
            let own = map_act::ALL.iter().map(|it| it.0).filter(|it| !is_in_edit(it.title()));
            let mut lines: Vec<Line> = own.map(|it| act(Map(it))).collect();
            let place = |act: MapAct| lines.iter().position(|it| is(it, Map(act)));
            let gaps = [MapAct::Size, MapAct::Grid, MapAct::Objects, MapAct::Across].map(place);
            gaps.into_iter().flatten().for_each(|at| lines.insert(at, Gap));
            all.push(("Map", lines));
        }
        Some(Content::Song(_)) => {
            let own = song_act::ALL.iter().map(|it| it.0).filter(|it| !is_in_edit(it.title()));
            let mut lines: Vec<Line> = own.map(|it| act(Song(it))).collect();
            let place = |act: SongAct| lines.iter().position(|it| is(it, Song(act)));
            let gaps = [SongAct::Export, SongAct::CopyPattern, SongAct::Again].map(place);
            gaps.into_iter().flatten().for_each(|at| lines.insert(at, Gap));
            all.push(("Song", lines));
        }
        Some(Content::PixelFont(_)) => {
            let own = font_act::ALL.iter().map(|it| it.0).filter(|it| !is_in_edit(it.title()));
            let mut lines: Vec<Line> = own.map(|it| act(Font(it))).collect();
            let place = |act: FontAct| lines.iter().position(|it| is(it, Font(act)));
            let gaps = [FontAct::Export, FontAct::Fit, FontAct::FlipAcross, FontAct::Pencil];
            gaps.map(place).into_iter().flatten().for_each(|at| lines.insert(at, Gap));
            all.push(("Font", lines));
        }
        Some(Content::Particles(_)) => {
            let own = particle_act::ALL.iter().map(|it| it.0);
            let own = own.filter(|it| !is_in_edit(it.title()));
            let mut lines: Vec<Line> = own.map(|it| act(Particles(it))).collect();
            let delete = Particles(ParticleAct::Delete);
            if let Some(at) = lines.iter().position(|it| is(it, delete)) {
                lines.insert(at, Gap);
            }
            all.push(("Particles", lines));
        }
        _ => {}
    }
    all.push(("Help", acts(&[Welcome, Docs, SearchDocs])));
    all
}

fn is(line: &Line, command: Command) -> bool {
    matches!(line, Line::Do(it, ..) if *it == command)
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
        // What is before the first of them is in the menu that every app has.
        if let Some(Line::More(_, lines)) = all.last_mut() {
            lines.push(act(Sprite(*own)));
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
    let item = PopupItem::new(act.title(), act.title()).enabled(act.can(app));
    match Text(act).shortcut() {
        Some(keys) => item.key_equivalent(keys),
        None => item,
    }
}

/// The menu of a text that is open. The caret is where it was asked for.
pub fn of_text(app: &mut App, _: &FieldMenuContext, own: PopupMenu) -> PopupMenu {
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
