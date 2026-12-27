//! What a new tab shows: a field that finds everything, what can be made, and what was changed
//! last. It is also there when no file is open.

use rune::{El, Icon, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::{FieldMetrics, Kit, Palette, ScrollBar, TextInput};

use super::palette::{Found, choose, entry, found};
use super::panels::files::icon_of;
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::new_tab::FIND;
use crate::parts::line;
use crate::theme::*;

/// How wide it is at most.
const WIDE: f32 = 600.0;
/// A page that is less wide than this has two things to make beside each other, and not four.
const NARROW: f32 = 520.0;
/// How tall the field is, and each of what can be made.
const FIELD: f32 = 42.0;
const TILE: f32 = 52.0;
/// How many are listed of what is found.
const MOST: usize = 12;

/// What can be made, with the colour of its tile.
const MADE: [(Command, &str, &Icon, Solid); 8] = [
    (Command::NewFile, "File", &icons::CODE, BLUE),
    (Command::NewSprite, "Sprite", &icons::PENCIL, ORANGE),
    (Command::NewTiles, "Tileset", &icons::TILES, GREEN),
    (Command::NewMap, "Map", &icons::MAP, TEAL),
    (Command::NewSound, "Sound", &icons::SOUND, PURPLE),
    (Command::NewSong, "Song", &icons::MUSIC, RED),
    (Command::NewParticles, "Particles", &icons::PARTICLES, BLUE),
    (Command::NewFont, "Font", &icons::FONT, ORANGE),
];

pub fn page(app: &App, look: &Look) -> El {
    // Another page can have one too, and only one of them is typed in.
    let nothing = TextEdit::new("");
    let typed = if app.tabs.is_here() { &app.new_tab.typed } else { &nothing };
    let input = field(typed, look);
    let below = if typed.text.trim().is_empty() { offered(app, look) } else { listed(app, look) };
    let inside =
        col().w_full().max_w(WIDE).px(24.0).pt(56.0).pb(40.0).gap(28.0).child(input).child(below);
    col()
        .key("new-tab-page")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(col().w_full().items_center().child(inside))
        .scroll_bar_styled(look.bar())
}

/// The field that finds everything. It stands out from the page, as the one over the files does.
fn field(typed: &TextEdit, look: &Look) -> El {
    let mut metrics = look.kit.metrics;
    let of_kit = metrics.field.unwrap_or_else(|| FieldMetrics::kit(&look.kit));
    metrics.field = Some(FieldMetrics { padding_x: 12.0, radius: BLOCK, ..of_kit });
    let kit = Kit {
        c: Palette { bg_base: look.raised, ..look.kit.c },
        metrics,
        elevation: look.kit.elevation.clone().with_input(look.lift()),
        ..look.kit.clone()
    };
    let words = "Search files, commands and documentation";
    let input = TextInput::new(typed)
        .label(words)
        .placeholder(words)
        .leading_icon(&icons::SEARCH)
        .leading_icon_size(16.0)
        .width(None)
        .height(FIELD)
        .on_edit(|app: &mut App| &mut app.new_tab.typed)
        .on_change(|app: &mut App, _| app.new_tab.chosen = 0)
        .on_key_preview(on_key);
    // The key finds the same from anywhere, until there is something to take away.
    let input = if typed.text.is_empty() {
        match Command::Find.keys() {
            Some(keys) => input.trailing(look.key_in(&keys, look.muted)),
            None => input,
        }
    } else {
        let clear = |app: &mut App, tx: &mut Tx| app.begin_new_tab(tx);
        input.trailing(look.icon_button("clear-found", &icons::CLOSE, "Clear", clear).mr(-6.0))
    };
    input.build(&kit).key(FIND)
}

/// The keys that go through what was found.
fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    if app.new_tab.typed.text.trim().is_empty() {
        return false;
    }
    let found = first_found(app);
    let last = found.len().saturating_sub(1);
    let at = app.new_tab.chosen.min(last);
    app.new_tab.chosen = match key.key {
        Key::Up => at.checked_sub(1).unwrap_or(last),
        Key::Down if at == last => 0,
        Key::Down => at + 1,
        Key::Enter => {
            choose(app, found.into_iter().nth(at), tx);
            return true;
        }
        Key::Escape => {
            app.new_tab.typed.clear();
            0
        }
        _ => return false,
    };
    true
}

fn first_found(app: &App) -> Vec<Found> {
    let mut found = found(app, &app.new_tab.typed.text);
    found.truncate(MOST);
    found
}

fn listed(app: &App, look: &Look) -> El {
    let found = first_found(app);
    if found.is_empty() {
        return text("No results").font(BODY).color(look.faint).px(10.0);
    }
    let chosen = app.new_tab.chosen.min(found.len() - 1);
    let row = |(at, it): (usize, &Found)| entry(app, it, at == chosen, look).key(it.key(app));
    let list = col().key("found-in-new-tab").role("listbox").label("Results").w_full();
    list.children(found.iter().enumerate().map(row))
}

fn offered(app: &App, look: &Look) -> El {
    let heading = |words: &str| text(words).font(HEADING).color(look.muted).px(4.0);
    // Its name is as large as those in the lists under it, and has room beside its picture.
    let tile = |&(command, name, image, colors): &(Command, &str, &'static Icon, Solid)| {
        row()
            .key(name.to_owned())
            .role("button")
            .label(command.title())
            .help(command.title())
            .help_keys(command.keys())
            .focusable(true)
            .grow(1.0)
            .w(0.0)
            .h(TILE)
            .px(12.0)
            .gap(11.0)
            .items_center()
            .radius(BLOCK)
            .fill(look.hover)
            .border(1.0, look.line)
            .hover(look.select)
            .child(look.solid(image, colors, 28.0))
            .child(line(name, BODY, look.ink))
            .on_press(move |app: &mut App, tx: &mut Tx| command.run(app, tx))
    };
    let beside = if app.page_width() < NARROW { 2 } else { 4 };
    let some = |some: &[_]| row().w_full().gap(8.0).children(some.iter().map(tile));
    let made = col().w_full().gap(8.0).children(MADE.chunks(beside).map(some));
    let mut page = col()
        .key("offered")
        .w_full()
        .gap(28.0)
        .child(col().w_full().gap(9.0).child(heading("New")).child(made));
    let files = app.lately();
    if !files.is_empty() {
        let file = |file: &&studio_core::File| {
            let it = (*file).clone();
            row()
                .key(file.path.clone())
                .role("button")
                .label(file.path.clone())
                .focusable(true)
                .w_full()
                .h(36.0)
                .px(14.0)
                .gap(11.0)
                .items_center()
                .hover(look.hover)
                .child(icon(icon_of(file), 15.0).color(look.soft).a11y_hidden())
                .child(line(file.name(), BODY, look.ink))
                .child(el().grow(1.0).min_w(8.0))
                .child(line(file.folder(), SMALL, look.faint))
                .on_press(move |app: &mut App| app.open_file(&it))
        };
        let list = look.group(files.iter().map(file)).key("lately");
        page = page.child(col().w_full().gap(9.0).child(heading("Recently Modified")).child(list));
    }
    let more = |command: Command| {
        let mut it = row()
            .key(command.title())
            .role("button")
            .label(command.title())
            .focusable(true)
            .w_full()
            .h(36.0)
            .px(14.0)
            .gap(11.0)
            .items_center()
            .hover(look.hover)
            .child(icon(command.icon(), 15.0).color(look.soft).a11y_hidden())
            .child(line(command.name(app), BODY, look.ink))
            .child(el().grow(1.0).min_w(8.0));
        if let Some(keys) = command.keys() {
            it = it.child(look.keycap(&keys));
        }
        it.on_press(move |app: &mut App, tx: &mut Tx| command.run(app, tx))
    };
    let mut others = vec![Command::Docs, Command::Commands];
    if app.tabs.has_closed() {
        others.push(Command::OpenClosed);
    }
    let others = look.group(others.into_iter().map(more)).key("others");
    page.child(col().w_full().gap(9.0).child(heading("More")).child(others))
}
