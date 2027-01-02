//! The files of the game, what finds one, and the game's own menu.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rune::{
    Color, Cx, DragItem, El, FocusGroupMove, GrowthSpec, Icon, Key, KeyEvent, Mods, PayloadHover,
    PayloadHoverPhase, PointerPress, ScrollFade, ScrollSpec, Tx, col, el, icon, row, text,
};
use rune_kit::{
    FieldMetrics, Menu, MenuEntry, MenuItem, Placement, ScrollBar, TextInput, context_menu,
};
use studio_core::library::{self, LIBRARY};
use studio_core::resources::{self, Group, OTHER, Part};
use studio_core::{Changed, File, Panel, Project, Row};

use super::Inside;
use crate::app::{App, Over};
use crate::choosing::{How, ROWS};
use crate::commands::Command;
use crate::explorer::{FileAct, NAMING, Naming, Place, Spot, as_file};
use crate::icons;
use crate::kinds::{self, FileIcon};
use crate::parts::{Off, grouped, line, told};
use crate::theme::*;
use crate::view::toolbar::{TALL, after_button, behind};

/// What is dragged from the list.
pub struct Carried(pub Vec<Spot>);

/// How tall a row is, and how far one is in for each folder.
const ROW: f32 = 24.0;
const STEP: f32 = 16.0;
/// How tall the title of a group is.
const GROUP: f32 = 28.0;
/// How far a name is from its icon, and from the edge of the field that it is typed in. It is at the
/// same place there.
const BESIDE: f32 = 7.0;
const INDENT: f32 = 6.0;
/// How far the middle of what ends a row is from its edge: the button of a group, and the letter of
/// what has changed, which are in one column.
const END: f32 = 15.0;
/// How wide the letter and the dot are. A row ends 4 from its edge.
const LETTER: f32 = (END - 4.0) * 2.0;

/// How wide a button is in the head.
const BUTTON: f32 = 28.0;

pub fn files(app: &App, look: &Look, layer: &mut Vec<El>) -> Inside {
    let find = el().w_full().px(7.0).py(7.0).child(find(app, look));
    let body = col().key("files-panel").w_full().h_full().child(find).child(list(app, look, layer));
    let buttons = quick(app, look, layer);
    Inside { wide: buttons.len() as f32 * BUTTON, buttons, body }
}

/// What opens the palette. It looks like a field, as that is where typing goes next.
fn find(app: &App, look: &Look) -> El {
    let command = Command::Find;
    let mut button = row()
        .key("find")
        .role("button")
        .label(command.name(app))
        .w_full()
        .h(26.0)
        .pl(7.0)
        .pr(4.0)
        .gap(7.0)
        .items_center()
        .focusable(true)
        .child(icon(command.icon(), 14.0).color(look.muted))
        .child(line("Search", BODY, look.muted))
        .child(el().grow(1.0));
    if let Some(keys) = command.keys() {
        button = button.child(look.keycap(&keys));
    }
    look.raise(button, CONTROL).on_press(move |app: &mut App, tx: &mut Tx| command.run(app, tx))
}

/// The logo and the short name, after the button that hides all this.
pub fn top(app: &App, look: &Look, cx: &Cx<App>) -> El {
    let top = row()
        .key("top")
        .w_full()
        .h(TALL)
        .pl(after_button(cx) + 6.0)
        .items_center()
        .window_drag()
        .child(icon(&icons::LOGO, 18.0).color(look.ink).a11y_hidden())
        .child(line("Lumen", BRAND, look.ink).ml(7.0));
    behind(app, top)
}

/// What can be made of each kind of resource, in its group.
fn made_resources(app: &App, look: &Look) -> Vec<MenuItem> {
    let item = |group: &'static Group| {
        let item = MenuItem::new(asked(group)).lead(kinds::of_group(group).drawn(14.0, look));
        item.on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.explorer.menu = None;
            app.close_menus();
            let folder = app.home_for(group.folder);
            app.begin_resource(group, folder.as_deref().unwrap_or(group.folder), tx);
        })
    };
    let all = resources::GROUPS.iter().filter(|_| app.sees_resources());
    all.filter(|it| it.folder != LIBRARY).map(item).collect()
}

/// What a new one is called in a menu. Dots say that a dialog comes, and not only a name.
fn asked(group: &Group) -> String {
    let has_dialog =
        !matches!(group.folder, "objects" | "scripts" | "shaders" | "data" | "documents");
    format!("{}{}", group.one, if has_dialog { "…" } else { "" })
}

/// What asks for more than a name, and is made in a folder or where the others of its kind are.
fn made(folder: Option<&str>, look: &Look) -> Vec<MenuItem> {
    const ALL: [(&str, &str, Over); 7] = [
        ("Sprite…", "it.sprite", Over::NewSprite),
        ("Tileset…", "it.tiles", Over::NewTiles),
        ("Map…", "it.map", Over::NewMap),
        ("Sound…", "it.sound", Over::NewSound),
        ("Song…", "it.song", Over::NewSong),
        ("Particles…", "it.particles", Over::NewParticles),
        ("Font…", "it.font", Over::NewFont),
    ];
    let item = |(name, file, over): (&'static str, &str, Over)| {
        let folder = folder.map(str::to_owned);
        let item = MenuItem::new(name).lead(kinds::named(file).drawn(14.0, look));
        item.on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.explorer.menu = None;
            app.close_menus();
            match &folder {
                Some(folder) => app.begin_made(over, folder, "", tx),
                None => app.show_over(Some(over), tx),
            }
        })
    };
    ALL.map(item).into()
}

/// What is done most stands over the list, as in VS Code. Something new goes into the folder that
/// is chosen, or beside the file that is.
fn quick(app: &App, look: &Look, layer: &mut Vec<El>) -> Vec<El> {
    let new = |key, command: Command, is_folder| {
        head_button(key, command.icon(), command.name(app), look)
            .help_keys(command.keys())
            .off(!command.can(app))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                app.begin_new(Some(app.chosen_folder()), is_folder, tx);
            })
    };
    if app.sees_resources() {
        // Each group has a button of its own for what is new in it.
        let can = resources::group_of(&app.chosen_folder()).is_some();
        let folder = new("new-folder", Command::NewFolder, true).off(!can);
        return vec![folder, more(app, look, layer)];
    }
    vec![
        new("new-file", Command::NewFile, false),
        new("new-folder", Command::NewFolder, true),
        more(app, look, layer),
    ]
}

fn head_button(key: &'static str, image: &'static Icon, help: &str, look: &Look) -> El {
    row()
        .key(key)
        .role("button")
        .label(help)
        .help(help)
        .size(BUTTON, 28.0)
        .center()
        .radius(6.0)
        .focusable(true)
        .hover(look.hover)
        .child(icon(image, 16.0).color(look.muted))
}

/// The menu of what was pressed with the other button, over the list. If that is one of those that
/// are chosen, it is about all of them. Its groups are those of VS Code, in the same order.
fn with_menu(app: &App, list: El, look: &Look, layer: &mut Vec<El>) -> El {
    let Some((spot, point)) = app.explorer.menu.clone() else { return list };
    let all = app.meant_with(&spot);
    let own = std::slice::from_ref(&spot);
    let is_root = spot.path.is_empty();
    let menu = context_menu("file-menu", list, Some(point))
        .label(match &*all {
            _ if is_root => "Game folder",
            [_] => "Selected file",
            _ => "Selected files",
        })
        .min_width(250.0)
        .on_close(|app: &mut App| app.explorer.menu = None);
    let item = |it: FileAct| it.item(&all);
    if spot.place == Place::Group {
        let group = resources::group_of(&spot.path);
        let make = group.filter(|it| it.folder != LIBRARY).map(|group| {
            MenuItem::new(format!("New {}", asked(group))).on_select_tx(
                move |app: &mut App, tx: &mut Tx| {
                    app.explorer.menu = None;
                    app.begin_resource(group, group.folder, tx);
                },
            )
        });
        let folder = make.is_some().then(|| {
            let folder = spot.path.clone();
            MenuItem::new("New Folder").on_select_tx(move |app: &mut App, tx: &mut Tx| {
                app.explorer.menu = None;
                app.begin_new(Some(folder.clone()), true, tx);
            })
        });
        let pack = group.filter(|it| it.folder == LIBRARY).map(|_| {
            MenuItem::new(Command::AddPack.name(app)).on_select_tx(|app: &mut App, tx: &mut Tx| {
                app.explorer.menu = None;
                app.ask_for_pack(tx);
            })
        });
        let groups = [
            vec![make, folder, pack],
            vec![FileAct::Paste.item(own)],
            vec![group.and_then(|_| FileAct::FindIn.item(own)), FileAct::Reveal.item(own)],
        ];
        return grouped(menu, groups).build(&look.kit, layer);
    }
    // What is made or pasted goes into the folder that was pressed, whatever else is chosen.
    if spot.is_folder {
        let new = |command: Command, is_folder| {
            let folder = spot.path.clone();
            MenuItem::new(command.name(app)).on_select_tx(move |app: &mut App, tx: &mut Tx| {
                app.explorer.menu = None;
                app.begin_new(Some(folder.clone()), is_folder, tx);
            })
        };
        let made = made(Some(&spot.path), look).into_iter().map(MenuEntry::item).collect();
        let made = MenuItem::new("New Resource")
            .submenu(made, app.explorer.is_new_open)
            .on_submenu(|app: &mut App, is_open| app.explorer.is_new_open = is_open);
        let menu = grouped(
            menu,
            [
                vec![
                    Some(new(Command::NewFile, false)),
                    Some(new(Command::NewFolder, true)),
                    Some(made),
                    FileAct::Reveal.item(own),
                ],
                vec![FileAct::FindIn.item(own)],
            ],
        );
        let menu = menu.separator();
        let paste = FileAct::Paste.item(own);
        let menu = if is_root {
            grouped(menu, [[paste], [FileAct::CopyWholePath.item(own)]])
        } else {
            let first = vec![item(FileAct::Cut), item(FileAct::Copy), paste];
            grouped(menu, [first].into_iter().chain(changing(&all)))
        };
        return menu.build(&look.kit, layer);
    }
    let files: Vec<String> =
        all.iter().filter(|it| !it.is_folder).map(|it| it.path.clone()).collect();
    let has_files = !files.is_empty();
    let add = MenuItem::new("Add to Chat").on_select_tx(move |app: &mut App, tx: &mut Tx| {
        app.explorer.menu = None;
        app.add_to_chat(&files, tx);
    });
    let first = [
        vec![item(FileAct::Beside), item(FileAct::Outside), FileAct::Reveal.item(own)],
        vec![has_files.then_some(add)],
        vec![item(FileAct::Cut), item(FileAct::Copy)],
    ];
    grouped(menu, first.into_iter().chain(changing(&all))).build(&look.kit, layer)
}

/// The groups that every file and folder ends with.
fn changing(all: &[Spot]) -> [Vec<Option<MenuItem>>; 2] {
    [
        vec![FileAct::CopyWholePath.item(all), FileAct::CopyPath.item(all)],
        vec![FileAct::Rename.item(all), FileAct::Duplicate.item(all), FileAct::Trash.item(all)],
    ]
}

/// What is done less often: what has a dialog of its own, and how the files are listed.
fn more(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let trigger = head_button("files-more", &icons::MORE, "More Actions", look);
    let item = |label: &str, shows_files: bool| {
        MenuItem::new(label)
            .radio(app.sees_resources() != shows_files)
            .disabled(!shows_files && !app.is_laid_out())
            .on_select(move |app: &mut App| {
                app.close_menus();
                app.settings.shows_files = shows_files;
                app.keep_settings();
            })
    };
    let (name, made) = match made_resources(app, look) {
        all if all.is_empty() => ("New Resource", made(None, look)),
        all => ("New", all),
    };
    let made = made.into_iter().map(MenuEntry::item).collect();
    let made = MenuItem::new(name)
        .submenu(made, app.explorer.is_new_open)
        .on_submenu(|app: &mut App, is_open| app.explorer.is_new_open = is_open);
    // It says what it is that is undone.
    let step = |is_back: bool| {
        let title = app.explorer.steps.title(is_back);
        let name = if is_back { "Undo" } else { "Redo" };
        let keys = match (cfg!(target_os = "macos"), is_back) {
            (true, true) => "⌘Z",
            (true, false) => "⇧⌘Z",
            (false, true) => "Ctrl Z",
            (false, false) => "Ctrl Shift Z",
        };
        MenuItem::new(title.clone().unwrap_or_else(|| name.to_owned()))
            .shortcut(keys)
            .disabled(title.is_none())
            .on_select_tx(move |app: &mut App, tx: &mut Tx| {
                app.close_menus();
                app.step_files(is_back, tx);
            })
    };
    Menu::new("files-more-menu")
        .label("More Actions")
        .trigger(trigger)
        .placement(Placement::BottomStart)
        .min_width(200.0)
        .open(app.is_more_open)
        .on_toggle(|app: &mut App| {
            app.is_more_open = !app.is_more_open;
            app.explorer.is_new_open = false;
        })
        .on_close(|app: &mut App| app.is_more_open = false)
        .item(made)
        .separator()
        .item(step(true))
        .item(step(false))
        .separator()
        .item(item("View as Resources", false))
        .item(item("View as Files", true))
        .separator()
        .item(Command::Organize.plain(app))
        .item(Command::CloseFolders.plain(app))
        .item(Command::ReadAgain.plain(app))
        .build(&look.kit, layer)
}

/// What is in the list.
enum Entry {
    /// A row of the tree of files.
    Row(Row),
    /// A row of the resources.
    Part(Part),
    /// A field for the name of something new, so many folders in.
    New(bool, usize),
    /// Why what is typed can't be a name, under its field.
    Why(usize),
}

impl Entry {
    fn spot(&self) -> Option<Spot> {
        match self {
            Entry::Row(Row::Folder { path, .. }) => Some(Spot::folder(path)),
            Entry::Row(Row::File { file, .. }) => Some(Spot::file(&file.path)),
            Entry::Part(part) => Some(Spot::of(part)),
            _ => None,
        }
    }

    fn key(&self) -> Cow<'static, str> {
        match self {
            Entry::New(..) => Cow::Borrowed("what is new"),
            Entry::Why(_) => Cow::Borrowed("why not"),
            Entry::Row(Row::Folder { path, .. }) => Cow::Owned(Spot::folder(path).key()),
            Entry::Row(Row::File { file, .. }) => Cow::Owned(file.path.clone()),
            Entry::Part(part) => Cow::Owned(Spot::of(part).key()),
        }
    }
}

/// What to list: the resources of the game, or its files.
fn entries(app: &App, project: &Project) -> Vec<Entry> {
    let mut all = named_entries(app, project);
    if app.explorer.why.is_some() {
        let is_it = |it: &Entry| match it {
            Entry::New(..) => true,
            Entry::Row(Row::Folder { path, .. }) => is_renamed(app, path, true),
            Entry::Row(Row::File { file, .. }) => is_renamed(app, &file.path, false),
            Entry::Part(part) => {
                matches!(&app.explorer.naming, Some(Naming::Of(it)) if *it == Spot::of(part))
            }
            _ => false,
        };
        if let Some(at) = all.iter().position(is_it) {
            let depth = match &all[at] {
                Entry::New(_, depth)
                | Entry::Row(Row::Folder { depth, .. } | Row::File { depth, .. })
                | Entry::Part(
                    Part::Folder { depth, .. }
                    | Part::Resource { depth, .. }
                    | Part::Used { depth, .. },
                ) => *depth,
                _ => 0,
            };
            all.insert(at + 1, Entry::Why(depth));
        }
    }
    all
}

/// Whether something is getting another name.
fn is_renamed(app: &App, path: &str, is_folder: bool) -> bool {
    matches!(&app.explorer.naming, Some(Naming::Of(it)) if it.path == path && it.is_folder == is_folder)
}

fn named_entries(app: &App, project: &Project) -> Vec<Entry> {
    let new = match &app.explorer.naming {
        Some(Naming::New { folder, is_folder }) => Some((folder, *is_folder)),
        _ => None,
    };
    let parts = app.parts();
    let mut rows: Vec<Entry> = match parts {
        Some(parts) => parts.into_iter().map(Entry::Part).collect(),
        None => project.tree(&app.folders).into_iter().map(Entry::Row).collect(),
    };
    if let Some((folder, is_folder)) = new {
        // It is the first in its folder, wherever its name will put it.
        let is_it = |it: &Entry| it.spot().is_some_and(|it| it.is_folder && it.path == *folder);
        let found = rows.iter().position(is_it);
        let depth = found.map_or(0, |at| match &rows[at] {
            Entry::Row(Row::Folder { depth, .. }) | Entry::Part(Part::Folder { depth, .. }) => {
                depth + 1
            }
            _ => 1,
        });
        rows.insert(found.map_or(0, |at| at + 1), Entry::New(is_folder, depth));
    }
    rows
}

/// Rows that are chosen one after another are one shape.
fn joined(app: &App, it: El, entries: &[Entry], at: usize) -> El {
    let is_chosen = |at: usize| {
        let spot = entries.get(at).and_then(Entry::spot);
        spot.is_some_and(|it| app.explorer.choice.has(&it))
    };
    let round = |is_joined: bool| if is_joined { 0.0 } else { CONTROL };
    let is_here = is_chosen(at);
    let above = round(is_here && at.checked_sub(1).is_some_and(is_chosen));
    let below = round(is_here && is_chosen(at + 1));
    it.corners([above, above, below, below])
}

fn list(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let Some(project) = &app.project else { return el().grow(1.0) };
    let entries = Rc::new(entries(app, project));
    let (keys, count) = (Rc::clone(&entries), entries.len());
    let names = Rc::clone(&entries);
    let (title, is_grouped) = (crate::docks::name(Panel::Files), app.sees_resources());
    let rows_look = Look::of(look.is_dark);
    let rows = col()
        .key(ROWS)
        .role("tree")
        .label(title)
        .multiselectable(true)
        .focus_group()
        // Tab goes to where the arrows were.
        .focus_group_active(app.explorer.choice.at.as_ref().map(Spot::key).unwrap_or_default())
        // Typing the start of a name goes to it.
        .on_focus_group_move(|app: &mut App, to: FocusGroupMove, tx: &mut Tx| {
            let key = to.key.unwrap_or_default();
            let spot = app.listed().into_iter().find(|it| it.key() == key);
            if let Some(spot) = spot {
                app.choose_file(&spot, How::Alone);
                app.explorer.choice.is_by_keys = true;
                app.come_to(&spot, tx);
            }
        })
        .on_focus_within_change(|app: &mut App, is_in, _: &mut Tx| {
            app.explorer.choice.has_keys = is_in;
            app.explorer.choice.keeps_keys &= is_in;
        })
        .w_full()
        .px(6.0)
        .pb(6.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            ROW,
            move |_: &App, at| keys[at].key(),
            move |app: &App, at| match &entries[at] {
                Entry::Row(Row::Folder { path, depth, is_open }) => {
                    let it = folder_row(app, path, *depth, *is_open, &rows_look);
                    joined(app, it, &entries, at)
                }
                Entry::Row(Row::File { file, depth }) => {
                    joined(app, file_row(app, file, *depth, &rows_look), &entries, at)
                }
                Entry::Part(part) => match part {
                    Part::Group { group, is_empty, is_open } => {
                        group_row(app, Some(group), *is_empty, *is_open, &rows_look)
                    }
                    Part::Other { is_open } => group_row(app, None, false, *is_open, &rows_look),
                    Part::Folder { path, depth, is_open } => {
                        let it = folder_row(app, path, *depth, *is_open, &rows_look);
                        joined(app, it, &entries, at)
                    }
                    Part::Pack { path } => {
                        joined(app, pack_row(app, path, &rows_look), &entries, at)
                    }
                    Part::Resource { .. } | Part::Used { .. } => {
                        joined(app, resource_row(app, part, &rows_look), &entries, at)
                    }
                },
                Entry::Why(depth) => {
                    let why = app.explorer.why.as_deref().unwrap_or_default();
                    let it =
                        row().w_full().h(ROW).items_center().role("alert").help(why.to_owned());
                    it.pl(4.0)
                        .child(branch(*depth, &rows_look))
                        .child(line(&told(why), SMALL, rows_look.red.ink).ml(41.0))
                }
                Entry::New(is_folder, depth) => {
                    let typed = app.explorer.typed.text.trim();
                    let group = match &app.explorer.naming {
                        Some(Naming::New { folder, .. }) if is_grouped => {
                            resources::group_of(folder)
                        }
                        _ => None,
                    };
                    let of = || group.map_or_else(|| kinds::of(&as_file(typed)), kinds::of_group);
                    naming_row(app, (!is_folder).then(of), *depth, "Name", &rows_look)
                }
            },
        );
    let rows = rows.virtual_row_labels(move |_: &App, at| {
        Cow::Owned(match &names[at] {
            Entry::Part(Part::Group { group, .. }) => group.title.to_owned(),
            Entry::Part(Part::Resource { name, .. } | Part::Used { name, .. }) => name.clone(),
            it => it.spot().map_or_else(String::new, |it| it.name().to_owned()),
        })
    });
    // What is under the last row is the game's own folder.
    let rest = el()
        .key("rest")
        .w_full()
        .grow(1.0)
        .min_h(24.0)
        .on_background_press(|app: &mut App| app.explorer.choice.all.clear())
        .on_secondary_press(|app: &mut App, point: PointerPress, _: &mut Tx| {
            app.explorer.ask(Spot::folder(""), point);
        });
    let scroller = col()
        .key("list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .scroll_fade(ScrollFade::strength(24.0))
        // Rows arrive like the lines of a chat if nothing says otherwise: a folder that was closed
        // stayed as it was for a moment, and then took half a second.
        .instant_changes()
        .child(col().w_full().min_h_frac(1.0).child(rows).child(takes(rest, "")))
        .scroll_bar_styled(look.bar());
    let place = el().w_full().grow(1.0).min_h(0.0);
    let is_over = app.explorer.over.as_deref() == Some("");
    let ring = is_over.then(|| {
        let ring = el().pin(Some(4.0), Some(0.0), Some(4.0), Some(4.0)).radius(CONTROL);
        ring.key("into-game").border(1.5, look.blue.ink).inert().a11y_hidden()
    });
    place.child(with_menu(app, scroller, look, layer).w_full().h_full()).children(ring)
}

/// Has a row take what is let go over it, for a folder.
fn takes(it: El, folder: &str) -> El {
    let [over, let_go, from_outside, outside] = std::array::from_fn(|_| folder.to_owned());
    let mark = |app: &mut App, folder: &str, is_over: bool| {
        if is_over {
            app.explorer.over = Some(folder.to_owned());
        } else if app.explorer.over.as_deref() == Some(folder) {
            // The next row may have said so already.
            app.explorer.over = None;
        }
    };
    it.accepts_payload(|_: &App, it| it.is::<Carried>())
        .on_payload_hover(move |app: &mut App, hover: &PayloadHover, _: &mut Tx| {
            let is_here = hover.phase() != PayloadHoverPhase::Leave;
            let held = hover.payload().downcast_ref::<Carried>();
            let can = held.is_some_and(|it| it.0.iter().any(|it| app.can_go_into(it, &over)));
            mark(app, &over, is_here && can);
        })
        .on_payload_drop_as(move |app: &mut App, held: &Carried, _, tx: &mut Tx| {
            app.explorer.over = None;
            if tx.mods().alt {
                app.copy_all_into(&held.0, &let_go);
            } else {
                app.put_all_into(&held.0, &let_go);
            }
        })
        .on_drop_hover(move |app: &mut App, is_over, _| mark(app, &outside, is_over))
        .on_drop_files(move |app: &mut App, paths, tx: &mut Tx| {
            app.explorer.over = None;
            match app.own_spots(paths).filter(|_| !tx.mods().alt) {
                Some(own) => app.put_all_into(&own, &from_outside),
                None => app.take_in(paths, &from_outside),
            }
        })
}

/// What a name could be that is asked for now.
fn placeholder(app: &App, is_folder: bool) -> &'static str {
    let group = match &app.explorer.naming {
        Some(Naming::New { folder, .. }) if app.sees_resources() => resources::group_of(folder),
        _ => None,
    };
    match group.map(|it| it.folder) {
        _ if is_folder => "folder",
        Some("objects") => "Player",
        Some("scripts") => "Patrol",
        Some("shaders") => "water",
        Some("data") => "enemies.json",
        Some("documents") => "Ideas",
        _ => "player.gs",
    }
}

/// The field for a name, where the row is that gets it. A folder has no icon of a file.
fn naming_row(app: &App, image: Option<FileIcon>, depth: usize, label: &str, look: &Look) -> El {
    // Its ring is inside it, as the next row is right under this one.
    let mut kit = look.kit.clone();
    kit.metrics.field = kit.metrics.field.map(|it| FieldMetrics {
        padding_x: INDENT,
        focus_offset: -it.focus_width,
        ..it
    });
    let input = TextInput::new(&app.explorer.typed)
        .label(label)
        .placeholder(placeholder(app, image.is_none()))
        .invalid(app.explorer.why.is_some())
        .width(None)
        .height(ROW)
        .on_edit(|app: &mut App| &mut app.explorer.typed)
        .on_change(|app: &mut App, _| app.check_naming())
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            match key.key {
                Key::Enter => app.finish_naming(false, tx),
                Key::Escape => app.leave_naming(tx),
                _ => return false,
            }
            true
        })
        .build(&kit)
        .key(NAMING);
    let it = row().w_full().h(ROW).pl(4.0).items_center();
    it.child(branch(depth, look))
        .child(drawn(image, look).ml(STEP + 4.0).mr(BESIDE - INDENT))
        .child(el().grow(1.0).w(0.0).child(input))
        .on_focus_within_change(|app: &mut App, is_in, tx: &mut Tx| {
            if !is_in {
                app.finish_naming(true, tx);
            }
        })
}

/// The icon of a file, or of a folder.
fn drawn(image: Option<FileIcon>, look: &Look) -> El {
    let folder = || icon(&icons::FOLDER, 14.0).color(look.soft).a11y_hidden();
    image.map_or_else(folder, |it| it.drawn(14.0, look))
}

/// How a row looks that is chosen or meant, the keys that do something with it, and what can be done
/// with it by the pointer. `opens` is what a press does besides choosing it.
fn handled(
    app: &App,
    it: El,
    spot: &Spot,
    look: &Look,
    opens: impl Fn(&mut App, &Spot) + 'static,
) -> El {
    let [menu, keys, pressed, too, through] = std::array::from_fn(|_| spot.clone());
    let ghost = Look::of(look.is_dark);
    let choice = &app.explorer.choice;
    let is_asked = app.explorer.menu.as_ref().is_some_and(|it| it.0 == *spot);
    let into = app.explorer.over.as_deref().filter(|it| !it.is_empty());
    let is_into = into.is_some_and(|it| {
        spot.path == it || spot.path.strip_prefix(it).is_some_and(|it| it.starts_with('/'))
    });
    let is_chosen = choice.has(spot);
    // Whoever types a name has the keys in its field, and only that is seen to have them.
    let is_typed = app.explorer.naming.is_some();
    let it = match (is_chosen, choice.has_keys && !is_typed && app.is_in_front.get()) {
        _ if is_into => it.fill(look.blue.back),
        // A title is only drawn as chosen while the keys go on from it.
        (true, false) if spot.place == Place::Group => it.hover(look.hover),
        // As in the Finder, it is only blue while the keys go there.
        (true, true) => it.fill(look.blue.back),
        (true, false) => it.fill(look.select),
        (false, _) => it.hover(look.hover),
    };
    let it = if choice.is_marked(spot) && !is_typed {
        it.border(1.0, look.blue.ink)
    } else if is_asked && !is_chosen {
        it.border(1.0, look.edge)
    } else {
        it
    };
    let choose = |spot: Spot, how: How| {
        move |app: &mut App, tx: &mut Tx| {
            app.choose_file(&spot, how);
            app.explorer.choice.is_by_keys = false;
            tx.focus_in(ROWS, spot.key(), false);
        }
    };
    let it = it
        .focusable(true)
        .focus_on_press()
        .no_focus_ring()
        .focus_selected(is_chosen)
        .opacity(if choice.cut.contains(spot) { 0.5 } else { 1.0 })
        .on_press(move |app: &mut App| {
            app.choose_file(&pressed, How::Alone);
            app.explorer.choice.is_by_keys = false;
            opens(app, &pressed);
        })
        .on_press_with(Mods::CMD, choose(too, How::Too))
        .on_press_with(Mods::SHIFT, choose(through, How::Through))
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.explorer.ask(menu.clone(), point);
        })
        .on_key(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| app.on_files_key(&keys, key, tx));
    if spot.path.is_empty() || spot.place == Place::Group {
        return it;
    }
    let held = app.meant_with(spot);
    let name = match held.len() {
        0 | 1 => app.called(spot),
        many => format!("{many} items"),
    };
    let image = (!spot.is_folder).then(|| kinds::named(spot.name()));
    let root = app.project.as_ref().map(|it| it.folder.clone()).unwrap_or_default();
    let out: Vec<PathBuf> = held.iter().map(|it| root.join(&it.path)).collect();
    // Once it leaves the window it goes to the Finder or another app, which gets the files.
    it.drag_payload(Carried(held))
        .drag_out(move |_: &App| {
            Some(out.iter().fold(DragItem::new(), |item, path| item.file(path)))
        })
        .drag_preview(move |_: &App| {
            let it = row().h(ROW).px(9.0).gap(7.0).items_center();
            let it = it.child(drawn(image, &ghost));
            ghost.raise(it.child(line(&name, BODY, ghost.ink)), CONTROL)
        })
        .on_payload_drag_end(|app: &mut App, _, _| app.explorer.over = None)
}

/// The title of a group, or that of what is in none. It opens as a folder does, and has the button
/// that makes one more.
fn group_row(
    app: &App,
    group: Option<&'static Group>,
    is_empty: bool,
    is_open: bool,
    look: &Look,
) -> El {
    let path = group.map_or(OTHER, |it| it.folder);
    let spot = Spot { place: Place::Group, ..Spot::folder(path) };
    let name = group.map_or("Other Files", |it| it.title);
    let arrow = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    // There is nothing to open in an empty one.
    let arrow = (!is_empty).then(|| icon(arrow, 12.0).color(look.muted));
    let add = group.map(|group| {
        let is_library = group.folder == LIBRARY;
        let help = if is_library { "Add Pack".to_owned() } else { format!("New {}", asked(group)) };
        row()
            .key(format!("new-{path}"))
            .role("button")
            .label(help.clone())
            .help(help)
            .size(BUTTON, 24.0)
            .center()
            .radius(6.0)
            .focusable(true)
            .hover(look.hover)
            .child(icon(&icons::PLUS, 14.0).color(look.muted))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                if is_library {
                    app.ask_for_pack(tx);
                } else {
                    app.begin_resource(group, group.folder, tx);
                }
            })
    });
    let changed = match group {
        Some(group) => app.comparing.within(group.folder),
        None => app.comparing.elsewhere(),
    };
    let mut it = row()
        .role("treeitem")
        .label(name)
        .level(1)
        .expanded(is_open)
        .w_full()
        .h(GROUP)
        .pl(4.0)
        .pr(END - BUTTON / 2.0)
        .radius(CONTROL)
        .items_center()
        .child(row().w(STEP).center().children(arrow))
        .child(line(name, SMALL, look.soft).ml(4.0))
        .child(el().grow(1.0));
    // Both are in one place: the button is there under the pointer, and once the keys have come to
    // the group.
    let choice = &app.explorer.choice;
    let is_told = choice.has_keys && choice.is_by_keys && choice.at.as_ref() == Some(&spot);
    if let Some(changed) = changed {
        it = it.help(inside(changed));
    }
    let dot = changed.map(|changed| {
        let dot = dot(path, changed, look).w(BUTTON).h(24.0);
        if add.is_some() {
            dot.absolute(0.0, 0.0).group_opacity(f32::from(!is_told), 0.0)
        } else {
            dot
        }
    });
    let add = add.map(|it| it.group_opacity(f32::from(is_told), 1.0));
    let end = row().size(BUTTON, 24.0).children(dot).children(add);
    let it = it.hover_group().child(end);
    takes(handled(app, it, &spot, look, |app, it| app.toggle_folder(&it.path)), path)
}

/// A resource, or one that the resource above it uses.
fn resource_row(app: &App, part: &Part, look: &Look) -> El {
    let (file, name, depth, is_open) = match part {
        Part::Resource { file, name, depth, is_open } => (file, name, *depth, *is_open),
        Part::Used { file, name, depth, .. } => (file, name, *depth, None),
        _ => return row(),
    };
    let (spot, is_used) = (Spot::of(part), matches!(part, Part::Used { .. }));
    let image = kinds::of(file);
    if app.explorer.naming.as_ref() == Some(&Naming::Of(spot.clone())) {
        return naming_row(app, Some(image), depth, "New name", look);
    }
    let seen = app.opened().map_or("", |it| &it.file.path);
    let parts = app.parts_of(&file.path);
    // The other files of one that is open have rows of their own, or none at all.
    let is_seen = *seen == file.path
        || !is_used && is_open != Some(true) && parts.iter().any(|it| it == seen);
    let (style, color) = if is_seen { (TITLE, look.ink) } else { (BODY, look.soft) };
    let changed = app.comparing.of(&file.path).map(|it| mark(it, look));
    // What is below it has rows of its own once it is open.
    let is_closed = !is_used && is_open != Some(true) && changed.is_none();
    let below = if is_closed { app.changed_below(&file.path) } else { None };
    let color = match (changed, below) {
        (Some(it), _) => it.0,
        (None, Some(below)) => mark(below, look).0,
        (None, None) => color,
    };
    let arrow = is_open.map(|is_open| {
        let path = file.path.clone();
        let arrow = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        // The row opens the file, so this is pressed for itself. The keys have Right and Left.
        row()
            .key(format!("uses {path}"))
            .size(STEP, ROW)
            .center()
            .a11y_hidden()
            .child(icon(arrow, 12.0).color(look.muted))
            .on_press(move |app: &mut App| app.toggle_folder(&path))
    });
    let arrow = arrow.unwrap_or_else(|| el().w(STEP));
    // An object looks as it does on a map.
    let face = app.objects.all.iter().find(|it| it.path == file.path);
    let face = face.and_then(|it| app.objects.face(&it.name));
    let image = match face {
        Some(face) => crate::view::map::objects::picture(face, 16.0).ml(3.0).mr(BESIDE - 1.0),
        None => image.drawn(14.0, look).ml(4.0).mr(BESIDE),
    };
    let stem = file.name().rsplit_once('.').map_or(file.name(), |it| it.0);
    let is_first = !is_used
        && file.path.starts_with("scenes/")
        && app
            .resources
            .links
            .first
            .as_deref()
            .is_some_and(|it| it.rsplit('/').next() == Some(stem));
    let first = is_first.then(|| {
        let chosen = app.explorer.choice.has(&spot);
        // It ends where the button and the letter do, and before the letter if there is one.
        let after =
            if changed.or(below.map(|it| mark(it, look))).is_some() { 0.0 } else { END - 8.0 };
        let first = line("First", SMALL, look.quiet(chosen)).ml(4.0).mr(after);
        first.help("The game starts with this scene.")
    });
    let mut it = row()
        .role("treeitem")
        .label(if is_first { format!("{name}, first scene") } else { name.clone() })
        .level(depth as u32 + 1)
        .w_full()
        .h(ROW)
        .px(4.0)
        .radius(CONTROL)
        .items_center()
        .checked(is_seen)
        .child(branch(depth, look))
        .child(arrow)
        .child(image)
        .child(line(name, style, color).grow(1.0))
        .children(first);
    if let Some(is_open) = is_open {
        it = it.expanded(is_open);
    }
    if let Some(changed) = changed {
        it = it.help(changed.2).child(letter(&file.path, changed));
    }
    if let Some(below) = below {
        it = it.help(inside(below)).child(dot(&file.path, below, look));
    }
    let twice = spot.clone();
    let it = handled(app, it, &spot, look, |app, it| app.look_at(&it.path));
    let it = it.on_double_press(move |app: &mut App, tx: &mut Tx| {
        app.open_chosen(std::slice::from_ref(&twice), tx);
    });
    takes(it, spot.inside())
}

/// The start of a row of the tree: a line down from each group and folder that it is in.
fn branch(depth: usize, look: &Look) -> El {
    let line = || {
        let line = el().w(1.0).h(ROW).fill(look.line);
        row().w(STEP).h(ROW).justify_center().child(line)
    };
    row().h(ROW).a11y_hidden().children((0..depth).map(|_| line()))
}

fn folder_row(app: &App, path: &str, depth: usize, is_open: bool, look: &Look) -> El {
    let spot = Spot::folder(path);
    if app.explorer.naming.as_ref() == Some(&Naming::Of(spot.clone())) {
        return naming_row(app, None, depth, "New name", look);
    }
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    let arrow = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let image = if is_open { &icons::FOLDER_OPEN } else { &icons::FOLDER };
    let changed = app.comparing.within(path);
    let color = changed.map_or(look.soft, |it| mark(it, look).0);
    let mut it = row()
        .role("treeitem")
        .label(name.to_owned())
        .level(depth as u32 + 1)
        .expanded(is_open)
        .w_full()
        .h(ROW)
        .px(4.0)
        .radius(CONTROL)
        .items_center()
        .child(branch(depth, look))
        .child(row().w(STEP).center().child(icon(arrow, 12.0).color(look.muted)))
        .child(icon(image, 14.0).color(look.soft).ml(4.0).mr(BESIDE).a11y_hidden())
        .child(line(name, BODY, color).grow(1.0));
    if let Some(changed) = changed {
        it = it.help(inside(changed)).child(dot(path, changed, look));
    }
    takes(handled(app, it, &spot, look, |app, it| app.toggle_folder(&it.path)), path)
}

/// A pack of the library. It opens as a page, where its files are.
fn pack_row(app: &App, path: &str, look: &Look) -> El {
    let spot = Spot::folder(path);
    if app.explorer.naming.as_ref() == Some(&Naming::Of(spot.clone())) {
        return naming_row(app, None, 1, "New name", look);
    }
    let name = library::name_of(path);
    let is_seen = app.opened().is_some_and(|it| it.file.path == path);
    let (style, color) = if is_seen { (TITLE, look.ink) } else { (BODY, look.soft) };
    let it = row()
        .role("treeitem")
        .label(name.clone())
        .level(2)
        .w_full()
        .h(ROW)
        .px(4.0)
        .radius(CONTROL)
        .items_center()
        .checked(is_seen)
        .child(branch(1, look))
        .child(el().w(STEP))
        .child(kinds::named(path).drawn(14.0, look).ml(4.0).mr(BESIDE))
        .child(line(&name, style, color).grow(1.0));
    takes(handled(app, it, &spot, look, |app, it| app.open_pack(&it.path)), LIBRARY)
}

/// How something is written that was changed since the last commit, and what it is called.
fn mark(changed: Changed, look: &Look) -> (Color, &'static str, &'static str) {
    match changed {
        Changed::New => (look.green.ink, "U", "Untracked"),
        Changed::Modified => (look.amber.ink, "M", "Modified"),
        Changed::Conflict => (look.red.ink, "!", "Conflict"),
    }
}

/// The letter at the end of a row, under the buttons of the groups.
fn letter(path: &str, (color, letter, _): (Color, &str, &str)) -> El {
    let letter = text(letter).font(SMALL).color(color).a11y_hidden();
    row().key(format!("changed {path}")).w(LETTER).center().child(letter)
}

/// The dot of what has something changed in it, in the same column.
fn dot(path: &str, changed: Changed, look: &Look) -> El {
    let dot = el().size(6.0, 6.0).radius(3.0).fill(mark(changed, look).0);
    row().key(format!("changed {path}")).w(LETTER).center().child(dot)
}

/// What is said of something that has changes in it.
fn inside(changed: Changed) -> &'static str {
    match changed {
        Changed::Conflict => "Has a conflict",
        _ => "Has changes",
    }
}

/// A file, at its place in the tree.
fn file_row(app: &App, file: &File, depth: usize, look: &Look) -> El {
    let spot = Spot::file(&file.path);
    if app.explorer.naming.as_ref() == Some(&Naming::Of(spot.clone())) {
        return naming_row(app, Some(kinds::of(file)), depth, "New name", look);
    }
    let is_seen = app.opened().is_some_and(|opened| opened.file.path == file.path);
    let (style, color) = if is_seen { (TITLE, look.ink) } else { (BODY, look.soft) };
    let image = kinds::of(file).drawn(14.0, look);
    let changed = app.comparing.of(&file.path).map(|it| mark(it, look));
    let color = changed.map_or(color, |it| it.0);
    let mut it = row()
        .role("treeitem")
        .label(file.path.clone())
        .level(depth as u32 + 1)
        .w_full()
        .h(ROW)
        .px(4.0)
        .radius(CONTROL)
        .items_center()
        .checked(is_seen)
        // Its icon is under those of the folders beside it.
        .child(branch(depth, look))
        .child(image.ml(STEP + 4.0).mr(BESIDE))
        .child(line(file.name(), style, color).grow(1.0));
    if let Some(changed) = changed {
        it = it.help(changed.2).child(letter(&file.path, changed));
    }
    let twice = spot.clone();
    let it = handled(app, it, &spot, look, |app, it| app.look_at(&it.path));
    let it = it.on_double_press(move |app: &mut App, tx: &mut Tx| {
        app.open_chosen(std::slice::from_ref(&twice), tx);
    });
    takes(it, spot.inside())
}

/// What a folder is called.
pub fn name_of(folder: &Path) -> String {
    folder.file_name().unwrap_or(folder.as_os_str()).display().to_string()
}
