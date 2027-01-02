//! The page of a pack: pictures of all that it has, its license, and what asks how something from it
//! goes into the game.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{
    Cx, El, GrowthSpec, ImageFilter, Key, KeyEvent, Mods, Pixels, ScrollSpec, TextEdit, Tx, col,
    el, icon, row, text,
};
use rune_kit::{Button, ButtonVariant, Dialog, Loader, ScrollBar, SegmentedControl, TextInput};
use studio_core::library::{As, How, Item};
use studio_core::sprite::MOST_SIDE;

use super::sprite::{FIELD, Number, number};
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::kinds;
use crate::library::{FIND, ITEMS, Looked, Row, SCROLL, Taking};
use crate::parts::{Off, line, told};
use crate::theme::*;

/// How large one of what a pack has is, with the room around it.
const CELL: [f32; 2] = [112.0, 116.0];
/// The most that its picture takes of that.
const PICTURE: f32 = 64.0;
/// How tall the name of a folder is.
const TITLED: f32 = 36.0;
/// What is beside everything.
const PAD: f32 = 16.0;
/// How large the picture is that is seen moving before it is added.
const PREVIEW: f32 = 96.0;
/// How many rows of a picture can be looked at one by one.
const MOST_ROWS: usize = 12;

pub fn page(app: &App, folder: &str, look: &Look, cx: &Cx<App>) -> El {
    let page = col().key("pack").w_full().h_full();
    let empty = |title: &str, more: &str| {
        let it = look.empty(&icons::PACKAGE, title, more);
        col().w_full().grow(1.0).min_h(0.0).center().pb(46.0).child(it)
    };
    let Some(looked) = app.library.packs.get(folder) else { return page };
    let pack = match &looked.pack {
        None => return page.child(loading("Reading the pack…", look)),
        Some(Err(why)) => return page.child(empty("Can't read this pack", &told(why))),
        Some(Ok(pack)) => pack,
    };
    let page = page.child(head(app, looked, look));
    if looked.is_license_open {
        return page.child(match &pack.license {
            Some((_, words)) => license(words, look),
            None => empty(
                "No License",
                "There is no license in this pack. Look for it where you got the pack before you use it.",
            ),
        });
    }
    if pack.items.is_empty() {
        return page.child(empty("No Files", "There is nothing in this pack that can be shown."));
    }
    let wide = cx.layout_size_in(&app.tabs.scope(), "pack").map_or(900.0, |it| it[0]);
    page.child(items(looked, wide, look)).child(status(app, looked, look))
}

fn loading(words: &str, look: &Look) -> El {
    col().w_full().grow(1.0).center().pb(46.0).child(
        row()
            .key("loading")
            .role("status")
            .gap(8.0)
            .items_center()
            .child(Loader::new().size(12.0).build(&look.kit))
            .child(text(words).font(SMALL).color(look.muted)),
    )
}

fn head(app: &App, looked: &Looked, look: &Look) -> El {
    // Another page can have a pack too, and only one of them is typed in.
    let nothing = TextEdit::new("");
    let typed = if app.tabs.is_here() { &looked.typed } else { &nothing };
    let find = TextInput::new(typed)
        .label("Find in Pack")
        .placeholder("Find in Pack")
        .leading_icon(&icons::SEARCH)
        .width(None)
        .height(28.0)
        .on_edit_opt(|app: &mut App| app.pack_mut().map(|it| &mut it.typed))
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| match key.key {
            Key::Down | Key::Enter => {
                app.go_to_first_item(tx);
                true
            }
            Key::Escape => {
                let Some(looked) = app.pack_mut() else { return false };
                let has_words = !looked.typed.text.is_empty();
                looked.typed.clear();
                has_words
            }
            _ => false,
        })
        .build(&look.kit)
        .key(FIND);
    let shown = SegmentedControl::new(&["Files", "License"], Some(looked.is_license_open.into()))
        .key("files-or-license")
        .label("View mode")
        .fit()
        .on_pick(|app: &mut App, at, _| {
            if let Some(looked) = app.pack_mut() {
                looked.is_license_open = at == 1;
            }
        })
        .build(&look.kit);
    let add = Button::new("Add to Game…")
        .variant(ButtonVariant::Contrast)
        .on_press(|app: &mut App, tx: &mut Tx| Command::AddToGame.run(app, tx))
        .build(&look.kit)
        .key("add-to-game")
        .off(looked.is_license_open || looked.usable().is_empty());
    row()
        .w_full()
        .h(46.0)
        .px(PAD)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], look.line)
        .child(shown)
        .child(el().grow(1.0))
        .child(row().w(190.0).shrink().min_w(60.0).child(find.off(looked.is_license_open)))
        .child(add)
}

fn license(words: &str, look: &Look) -> El {
    let words = text(words.to_owned()).font(BODY).color(look.soft).wrap().w_full().max_w(680.0);
    col()
        .key("license")
        .role("group")
        .label("License")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .focusable(true)
        .focus_ring(RING, -RING, look.blue.ink)
        .scroll(ScrollSpec::default())
        .child(col().w_full().items_center().px(24.0).py(24.0).child(words.selectable(true)))
        .scroll_bar_styled(look.bar())
}

fn items(looked: &Looked, wide: f32, look: &Look) -> El {
    let columns = (((wide - 2.0 * PAD) / CELL[0]) as usize).max(1);
    looked.columns.set(columns);
    let rows = Rc::new(looked.rows(columns));
    if rows.is_empty() {
        let none = line("No results", BODY, look.muted).key("none").role("status");
        return col().w_full().grow(1.0).min_h(0.0).px(PAD).pt(12.0).child(none);
    }
    let (keys, own) = (Rc::clone(&rows), Look::of(look.is_dark));
    let list = col()
        .key(ITEMS)
        .focus_ring(RING, -RING, look.blue.ink)
        .role("listbox")
        .label("Files of the pack")
        .multiselectable(true)
        .focusable(true)
        .w_full()
        .pb(PAD)
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            rows.len(),
            CELL[1],
            move |_: &App, at| Cow::Owned(keys[at].key()),
            move |app: &App, at| {
                let Some((_, looked)) = app.pack() else { return el() };
                match &rows[at] {
                    Row::Folder(name, count) => titled(name, *count, &own),
                    Row::Items(those) => {
                        row().children(those.iter().map(|it| cell(app, looked, *it, &own)))
                    }
                }
            },
        );
    col()
        .key(SCROLL)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(PAD)
        .scroll(ScrollSpec::default())
        .child(list)
        .scroll_bar_styled(look.bar())
}

fn titled(name: &str, count: usize, look: &Look) -> El {
    let name = if name.is_empty() { "Pack folder" } else { name };
    row()
        .w_full()
        .h(TITLED)
        .gap(8.0)
        .pt(12.0)
        .items_center()
        .child(text(name.to_owned()).font(HEADING).color(look.soft))
        .child(text(count.to_string()).font(SMALL).color(look.muted))
}

/// A picture as large as fits, in whole steps where it is drawn larger.
fn fitted(pixels: &Pixels, [wide, tall]: [i32; 2], room: f32, most: f32) -> El {
    let [wide, tall] = [wide, tall].map(|it| it.max(1) as f32);
    let fit = (room / wide.max(tall)).min(most);
    let zoom = if fit >= 1.0 { fit.floor() } else { fit };
    let filter = if zoom >= 1.0 { ImageFilter::Nearest } else { ImageFilter::Linear };
    el().size((wide * zoom).round(), (tall * zoom).round()).pixels(pixels).image_filter(filter)
}

fn cell(app: &App, looked: &Looked, at: usize, look: &Look) -> El {
    let Some(item) = looked.read().and_then(|it| it.items.get(at)) else { return el() };
    let is_chosen = looked.chosen.contains(&at);
    let is_usable = !item.ways().is_empty();
    let is_sound = item.ways().contains(&As::Sound);
    let inside = match looked.thumbs.get(&at) {
        Some(it) => fitted(&it.pixels, it.size, PICTURE, 4.0),
        None if is_sound => {
            let image = if app.is_heard(at) { &icons::PAUSE } else { &icons::PLAY };
            icon(image, 18.0).color(look.soft)
        }
        None => kinds::named(&item.path).drawn(18.0, look),
    };
    let name = item.path.rsplit_once('/').map_or(&*item.path, |it| it.1);
    let color = if is_chosen { look.ink } else { look.soft };
    let color = if is_usable { color } else { look.muted };
    let choose = move |is_too: bool, is_through: bool| {
        move |app: &mut App, tx: &mut Tx| {
            if let Some(looked) = app.pack_mut() {
                looked.choose(at, is_too, is_through);
            }
            tx.focus_in(app.tabs.scope(), ITEMS, false);
        }
    };
    let it = col()
        .key(format!("item {at}"))
        .role("option")
        .label(name.to_owned())
        .a11y_selected(is_chosen)
        .size(CELL[0], CELL[1])
        .px(6.0)
        .pt(8.0)
        .gap(4.0)
        .items_center()
        .child(col().w_full().h(PICTURE + 8.0).center().child(inside).a11y_hidden())
        .child(row().w_full().center().child(line(name, SMALL, color)))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            if let Some(looked) = app.pack_mut() {
                looked.choose(at, false, false);
            }
            // A sound can't be seen, so it is heard.
            if is_sound {
                app.hear_from_pack();
            }
            tx.focus_in(app.tabs.scope(), ITEMS, false);
        })
        .on_press_with(Mods::CMD, choose(true, false))
        .on_press_with(Mods::SHIFT, choose(false, true))
        .on_double_press(|app: &mut App, tx: &mut Tx| app.begin_taking(tx));
    if is_chosen { look.raise(it, CONTROL) } else { it.radius(CONTROL).hover(look.hover) }
}

/// What is known of what is chosen, and how much there is.
fn status(app: &App, looked: &Looked, look: &Look) -> El {
    let items = looked.read().map_or(&[][..], |it| &it.items);
    let chosen = || looked.chosen.iter().filter_map(|at| Some((*at, items.get(*at)?)));
    let said = match looked.chosen.len() {
        0 => "Choose what you want to use. Hold Shift or ⌘ for more than one.".to_owned(),
        1 => chosen().next().map_or_else(String::new, |(at, it)| about(looked, at, it)),
        count => format!("{count} files chosen"),
    };
    let said = if cfg!(target_os = "macos") { said } else { said.replace('⌘', "Ctrl") };
    let trouble = app.library.trouble();
    let said = match trouble {
        Some(why) => line(&told(why), SMALL, look.red.ink).role("alert"),
        None => line(&said, SMALL, look.muted).role("status"),
    };
    let count = match items.len() {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    };
    let busy = looked.is_reading().then(|| Loader::new().size(12.0).build(&look.kit));
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(PAD)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .child(row().grow(1.0).w(0.0).child(said.key("about")))
        .children(busy)
        .child(text(count).font(SMALL).color(look.muted))
}

fn about(looked: &Looked, at: usize, item: &Item) -> String {
    if item.ways().is_empty() {
        return format!("{}: Lumen can't use this kind of file.", item.path);
    }
    let Some(it) = looked.thumbs.get(&at) else { return item.path.clone() };
    let [wide, tall] = it.whole;
    let frames = match it.count {
        0 | 1 => String::new(),
        count => format!(", {count} frames of {} × {} px", it.frame[0], it.frame[1]),
    };
    format!("{}, {wide} × {tall} px{frames}", item.path)
}

/// Asks how what is chosen goes into the game.
pub fn adding(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(taking) = &app.library.taking else { return };
    let all = app.takes();
    let is_one = taking.items.len() == 1;
    let title = match &*all {
        [_] => "Add to Game".to_owned(),
        all => format!("Add {} Files to Game", all.len()),
    };
    let pack = studio_core::library::name_of(&taking.folder);
    let hero = look.hero(&icons::PACKAGE, ORANGE, &title, &format!("From {pack}"));
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let (words, color) = match &app.no_game {
        Some(why) => (told(why), look.red.ink),
        None => (made(&all), look.muted),
    };
    let mut said = line(&words, SMALL, color).key("no-game");
    if app.no_game.is_some() {
        said = said.role("alert");
    }
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(said))
        .child(button("Cancel", ButtonVariant::Neutral, |app, tx| app.show_over(None, tx)))
        .child(button("Add", ButtonVariant::Contrast, App::take_from_pack).default_button());
    let asked = col().w_full().gap(20.0).child(hero).child(look.group(fields(app, taking, look)));
    let asked = asked
        .children((is_one && taking.way != As::Tileset).then(|| seen(app, taking, look)).flatten());
    Dialog::new("add-to-game", title)
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(look.asking(asked, foot))
        .build(&look.kit, layer);
}

/// What will be in the game, in a sentence.
fn made(all: &[studio_core::library::Take]) -> String {
    let [it] = all else { return format!("Creates {} resources.", all.len()) };
    let name = if it.name.is_empty() { "…" } else { &it.name };
    match it.way {
        As::Object => {
            format!("Creates the object {} and its sprite.", lumen::folders::class_name(name))
        }
        As::Music => format!("Creates the piece of music {name}."),
        way => format!("Creates the {} {name}.", way.title().to_lowercase()),
    }
}

fn entry(name: &str, look: &Look) -> El {
    row()
        .w_full()
        .min_h(48.0)
        .px(INSET)
        .gap(12.0)
        .items_center()
        .child(row().w(72.0).child(text(name.to_owned()).font(BODY).color(look.ink)))
}

fn fields(app: &App, taking: &Taking, look: &Look) -> Vec<El> {
    let is_one = taking.items.len() == 1;
    let mut fields = Vec::new();
    let ways = app.ways_to_take();
    if ways.len() > 1 {
        let names: Vec<&str> = ways.iter().map(|it| it.title()).collect();
        let at = ways.iter().position(|it| *it == taking.way);
        let choice = SegmentedControl::new(&names, at)
            .key("take-as")
            .label("Add as")
            .fit()
            .on_pick(move |app: &mut App, at, _| {
                if let Some(way) = ways.get(at) {
                    app.take_as(*way);
                }
            })
            .build(&look.kit);
        fields.push(entry("Add as", look).child(choice));
    }
    if is_one {
        let input = TextInput::new(&app.typed)
            .label("Name")
            .placeholder("hero")
            .invalid(app.no_game.is_some())
            .width(None)
            .on_edit(|app: &mut App| &mut app.typed)
            .on_change(|app: &mut App, _| app.check_taking())
            .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
                let is_enter = key.key == Key::Enter;
                if is_enter {
                    app.take_from_pack(tx);
                }
                is_enter
            })
            .build(&look.kit)
            .key("typed");
        fields.push(entry("Name", look).child(el().grow(1.0).w(0.0).child(input)));
    }
    let is_tiles = taking.way == As::Tileset;
    if is_tiles || taking.image.is_some() && taking.way.is_cut() {
        let side = |part: usize| {
            let it = Number {
                key: ["cut-width", "cut-height"][part],
                name: match (is_tiles, part) {
                    (true, 0) => "Tile width",
                    (true, _) => "Tile height",
                    (_, 0) => "Frame width",
                    _ => "Frame height",
                },
                value: taking.size[part],
                range: [1, if is_tiles { 256 } else { MOST_SIDE }],
                wide: 78.0,
                unit: "px",
            };
            number(app, look, it, move |app, value| app.cut_by(part, value))
        };
        let from = match taking.how {
            _ if is_tiles => "",
            How::Name => "From the file name",
            How::Guess => "Found in the image",
            How::Whole => "The whole image",
            How::Typed => "",
        };
        fields.push(
            entry(if is_tiles { "Tile size" } else { "Frame size" }, look)
                .child(side(0))
                .child(text("×").font(BODY).color(look.muted))
                .child(side(1))
                .child(el().grow(1.0))
                .child(text(from).font(SMALL).color(look.muted)),
        );
    }
    fields
}

/// The animation as it will be, and the others to look at.
fn seen(app: &App, taking: &Taking, look: &Look) -> Option<El> {
    let frame = taking.frame(app.time)?;
    let count: usize = taking.rows.iter().map(Vec::len).sum();
    let picture = el()
        .size(PREVIEW, PREVIEW)
        .center()
        .radius(CONTROL)
        .border(1.0, look.edge)
        .child(fitted(frame, taking.size, PREVIEW - 8.0, 8.0))
        .a11y_hidden();
    let words = match (count, taking.rows.len()) {
        (1, _) => "1 frame".to_owned(),
        (count, 1) => format!("{count} frames, 1 animation"),
        (count, rows) => format!("{count} frames, {rows} animations"),
    };
    let rows = (taking.rows.len() > 1).then(|| {
        let of_row = |(at, those): (usize, &Vec<Pixels>)| {
            let is_it = at == taking.row;
            let it = row()
                .key(format!("animation {at}"))
                .role("radio")
                .label(format!("Animation {}", at + 1))
                .help(format!("Animation {}", at + 1))
                .checked(is_it)
                .focusable(true)
                .size(36.0, 36.0)
                .center()
                .radius(CONTROL)
                .children(those.first().map(|it| fitted(it, taking.size, 30.0, 4.0)))
                .on_press(move |app: &mut App| {
                    if let Some(taking) = &mut app.library.taking {
                        taking.row = at;
                    }
                });
            if is_it { look.raise(it, CONTROL) } else { it.hover(look.hover) }
        };
        let rows = taking.rows.iter().enumerate().take(MOST_ROWS).map(of_row);
        super::keys::roams(row().key("animations"))
            .role("radiogroup")
            .label("Animation")
            .w_full()
            .wrap()
            .gap(4.0)
            .children(rows)
    });
    let beside = col()
        .grow(1.0)
        .w(0.0)
        .gap(8.0)
        .child(text(words).font(SMALL).color(look.muted).role("status").key("frames"))
        .children(rows);
    Some(row().key("seen").w_full().gap(16.0).items_center().child(picture).child(beside))
}
