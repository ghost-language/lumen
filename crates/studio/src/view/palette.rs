//! The palette: every file, command and game, found by typing some of its name.

use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;

use rune::{Color, El, GrowthSpec, Icon, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Dialog, Kit, Palette, ScrollBar, TextInput};
use studio_core::code::{Entry, fit};
use studio_core::docs::Spot;
use studio_core::{File, rank};

use super::panels::files::name_of;
use super::{docs as pages, suggesting};
use crate::app::{App, Over};
use crate::commands::Command;
use crate::docs::SOUGHT;
use crate::icons;
use crate::kinds;
use crate::new_tab;
use crate::parts::line;
use crate::tabs::Shown;
use crate::text::TextEditor;
use crate::theme::*;
use crate::themes::Theme;

const ROW: f32 = 36.0;
/// Nobody looks further than this.
const MOST: usize = 200;

/// How many places in the documentation are among everything else that fits.
const FEW_PAGES: usize = 12;

/// Something that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Command(Command),
    File(File),
    Game(PathBuf),
    /// Something that the program declares that is open, by its place among all of that.
    Name(usize, Rc<Vec<Entry>>),
    /// A page of the documentation, or something on one.
    Doc(Spot),
    Theme(&'static Theme),
}

impl Found {
    /// What it is one of.
    fn kind(&self, app: &App) -> &'static str {
        match self {
            Found::Command(_) => "Commands",
            Found::File(_) => "Files",
            Found::Game(_) => "Games",
            Found::Name(..) => "Symbols",
            Found::Doc(spot) => app.docs.all[spot.doc].shelf.title(),
            Found::Theme(theme) if theme.is_dark => "Dark Themes",
            Found::Theme(_) => "Light Themes",
        }
    }

    pub fn key(&self, app: &App) -> String {
        match self {
            Found::Command(command) => format!("do {command:?}"),
            Found::File(file) => format!("open {}", file.path),
            Found::Game(folder) => format!("play {}", folder.display()),
            Found::Name(at, _) => format!("go to {at}"),
            Found::Doc(spot) => format!("read {}", app.docs.link(*spot)),
            Found::Theme(theme) => key_of(theme),
        }
    }
}

/// What fits what is typed, the best first.
pub fn found(app: &App, typed: &str) -> Vec<Found> {
    if app.over == Some(Over::Themes) {
        return themes(typed).map(Found::Theme).collect();
    }
    if let Some(typed) = typed.strip_prefix('@') {
        return names(app, typed);
    }
    if let Some(typed) = typed.strip_prefix(SOUGHT) {
        return app.docs.search(typed).into_iter().take(MOST).map(Found::Doc).collect();
    }
    if let Some(typed) = typed.strip_prefix('>') {
        return commands(app, typed);
    }
    let mut all = Vec::new();
    let mut add = |rank: Option<u8>, make: &dyn Fn() -> Found| {
        if let Some(rank) = rank {
            all.push((rank, make()));
        }
    };
    // The one that opened this does nothing in it.
    let can = |it: &Command| !matches!(it, Command::Find | Command::Commands) && it.can(app);
    let (acts, commands): (Vec<_>, Vec<_>) = Command::all().filter(can).partition(|it| {
        matches!(
            it,
            Command::Sprite(_)
                | Command::Map(_)
                | Command::Text(_)
                | Command::Song(_)
                | Command::Particles(_)
                | Command::Font(_)
                | Command::Page(_)
        )
    });
    let command = |it: Command| (rank(typed, it.name(app), it.known_as()), Found::Command(it));
    for (rank, found) in commands.into_iter().map(command) {
        add(rank, &|| found.clone());
    }
    for file in app.project.iter().flat_map(|project| &project.files) {
        add(rank(typed, file.name(), file.folder()), &|| Found::File(file.clone()));
    }
    for game in app.other_games() {
        add(rank(typed, &name_of(game), "open game"), &|| Found::Game(game.clone()));
    }
    // There are many of these, so that they come after all that is there in every game.
    for (rank, found) in acts.into_iter().map(command) {
        add(rank, &|| found.clone());
    }
    // Those that fit as well stay in this order.
    all.sort_by_key(|(rank, _)| *rank);
    let all = all.into_iter().take(MOST).map(|(_, found)| found);
    // One letter is in all of them, and says nothing of what is looked for.
    let pages = if typed.trim().len() > 1 { app.docs.search(typed) } else { Vec::new() };
    all.chain(pages.into_iter().take(FEW_PAGES).map(Found::Doc)).collect()
}

/// The themes that fit what is typed, the light ones first. They stay in this order, so that
/// none moves while they are looked at.
fn themes(typed: &str) -> impl Iterator<Item = &'static Theme> {
    let all = Theme::half(false).chain(Theme::half(true));
    all.filter(move |it| {
        let half = if it.is_dark { "dark" } else { "light" };
        rank(typed.trim(), it.name, half).is_some()
    })
}

/// Where a theme is among all of them.
pub fn place_of(theme: &Theme) -> usize {
    themes("").position(|it| it.name == theme.name).unwrap_or(0)
}

/// What a theme is called among what was found.
pub fn key_of(theme: &Theme) -> String {
    format!("theme {}", theme.name)
}

/// The theme that is chosen in the list of them.
pub fn tried(app: &App) -> Option<&'static Theme> {
    let mut found: Vec<_> = themes(&app.typed.text).collect();
    found.truncate(app.chosen + 1);
    found.pop()
}

/// What can be done now.
fn commands(app: &App, typed: &str) -> Vec<Found> {
    let can = |it: &Command| !matches!(it, Command::Commands) && it.can(app);
    let all = Command::all().filter(can);
    let mut found: Vec<(u8, Command)> =
        all.filter_map(|it| Some((rank(typed.trim(), it.name(app), it.known_as())?, it))).collect();
    found.sort_by_key(|it| it.0);
    found.into_iter().map(|it| Found::Command(it.1)).collect()
}

/// What the program declares that is open.
fn names(app: &App, typed: &str) -> Vec<Found> {
    let Some(all) = app.text().map(TextEditor::outline) else { return Vec::new() };
    let fits = |(at, entry): (usize, &Entry)| Some((fit(typed.trim(), &entry.meaning.name)?.0, at));
    let mut found: Vec<(u32, usize)> = all.iter().enumerate().filter_map(fits).collect();
    if !typed.trim().is_empty() {
        found.sort_by_key(|it| it.0);
    }
    found.into_iter().map(|it| Found::Name(it.1, Rc::clone(&all))).collect()
}

pub fn choose(app: &mut App, found: Option<Found>, tx: &mut Tx) {
    let Some(found) = found else { return };
    let was_new = app.tabs.shown().is_some_and(Shown::is_new);
    app.show_over(None, tx);
    match found {
        Found::Theme(theme) => app.use_theme(theme, tx),
        Found::Command(command) => command.run(app, tx),
        Found::File(file) => app.open_file(&file),
        Found::Game(folder) => app.open_project(&folder),
        Found::Doc(spot) => app.read_about(spot, tx),
        Found::Name(at, all) => {
            let (path, range) = all[at].meaning.at.clone().unwrap_or_default();
            app.go_and_remember(&path, range, tx);
        }
    }
    // The new tab was only there to choose something.
    if was_new && !app.tabs.shown().is_some_and(Shown::is_new) {
        app.tabs.close(new_tab::PLACE);
    }
}

/// The keys that go through the list while something is typed.
fn on_key(app: &mut App, key: &KeyEvent, tx: &mut Tx) -> bool {
    let found = found(app, &app.typed.text);
    let last = found.len().saturating_sub(1);
    let at = app.chosen.min(last);
    app.chosen = match key.key {
        Key::Up => at.checked_sub(1).unwrap_or(last),
        Key::Down if at == last => 0,
        Key::Down => at + 1,
        Key::PageUp => at.saturating_sub(8),
        Key::PageDown => (at + 8).min(last),
        Key::Enter => {
            choose(app, found.into_iter().nth(at), tx);
            return true;
        }
        _ => return false,
    };
    if let Some(found) = found.get(app.chosen) {
        tx.scroll_into_view_in("found", found.key(app));
    }
    if app.over == Some(Over::Themes) {
        app.dress(tx);
    }
    true
}

pub fn palette(app: &App, look: &Look, layer: &mut Vec<El>) {
    let is_sought = app.typed.text.starts_with(SOUGHT);
    let has_themes = app.over == Some(Over::Themes);
    let label = match (has_themes, is_sought) {
        (true, _) => "Search color themes",
        (_, true) => "Search Documentation",
        _ => "Search files, commands and documentation",
    };
    let input = TextInput::new(&app.typed)
        .label(label)
        .placeholder(label)
        .leading_icon(if is_sought { &icons::PAGE } else { &icons::SEARCH })
        .leading_icon_size(16.0)
        .plain()
        .width(None)
        .height(48.0)
        .on_edit(|app: &mut App| &mut app.typed)
        .on_change(|app: &mut App, tx: &mut Tx| {
            app.chosen = 0;
            tx.scroll_to_instant("found", 0.0, 0.0);
            if app.over == Some(Over::Themes) {
                app.dress(tx);
            }
        })
        .on_key_preview(on_key)
        .build(&look.kit)
        .key("typed");
    let found = Rc::new(found(app, &app.typed.text));
    let list = if found.is_empty() {
        let nothing = text("No results").font(BODY).color(look.muted);
        row().w_full().grow(1.0).px(16.0).pt(14.0).child(nothing)
    } else {
        let bar = look.bar();
        let (keys, rows, look) = (Rc::clone(&found), Rc::clone(&found), Look::of(look.is_dark));
        let rows = col()
            .key("found-rows")
            .role("listbox")
            .label("Results")
            .w_full()
            .padding(6.0)
            .growth(GrowthSpec::default())
            .instant_changes()
            .virtual_rows(
                found.len(),
                ROW,
                move |app: &App, at| Cow::Owned(keys[at].key(app)),
                move |app: &App, at| {
                    let it = &rows[at];
                    let entry = entry(app, it, at == app.chosen.min(rows.len() - 1), &look);
                    // What fits best is first once something is typed, whatever it is.
                    let is_first = at == 0 || rows[at - 1].kind(app) != it.kind(app);
                    let is_told = is_first && ["", "@", "?", ">"].contains(&&*app.typed.text);
                    let kind = is_told.then(|| {
                        let kind = text(it.kind(app)).font(HEADING).color(look.soft).a11y_hidden();
                        kind.key("kind").px(10.0).pt(if at == 0 { 6.0 } else { 14.0 }).pb(6.0)
                    });
                    col().w_full().children(kind).child(entry.key("it"))
                },
            );
        col()
            .key("found")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_margin(6.0)
            .child(rows)
            .scroll_bar_styled(bar)
    };
    // What a theme does to the window is to be seen, so nothing makes that darker. With nothing at
    // all there, what is under the list would be drawn over it.
    let clear =
        Kit { c: Palette { scrim: Color::BLACK.alpha(0.004), ..look.kit.c }, ..look.kit.clone() };
    let (title, wide, hints) = if has_themes {
        ("Color Theme", 400.0, hints_of_themes(look))
    } else {
        ("Go to File", 560.0, hints(look))
    };
    Dialog::new("palette", title)
        .open(true)
        .header(false)
        .width(wide)
        .height(460.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(
            col()
                .w_full()
                .h_full()
                .child(row().w_full().px(8.0).child(el().grow(1.0).child(input)))
                .child(look.rule())
                .child(list)
                .child(look.rule())
                .child(hints),
        )
        .build(if has_themes { &clear } else { &look.kit }, layer);
}

/// Some keys, and what they do.
fn hint(keys: &[&'static Icon], words: &str, look: &Look) -> El {
    let key = |image: &&'static Icon| {
        row()
            .size(18.0, 18.0)
            .center()
            .radius(4.0)
            .border(1.0, look.line)
            .child(icon(image, 11.0).color(look.soft))
    };
    row()
        .gap(4.0)
        .items_center()
        .children(keys.iter().map(key))
        .child(text(words).font(SMALL).color(look.muted).ml(2.0))
}

/// The keys that work in the list of themes.
fn hints_of_themes(look: &Look) -> El {
    row()
        .w_full()
        .h(38.0)
        .px(14.0)
        .gap(16.0)
        .items_center()
        .child(hint(&[&icons::UP, &icons::DOWN], "Preview", look))
        .child(hint(&[&icons::ENTER], "Apply", look))
        .a11y_hidden()
}

/// The keys that work here.
fn hints(look: &Look) -> El {
    let first = |key: &str, words: &str| {
        let key = look.key_in(key, look.soft);
        row().gap(6.0).items_center().child(key).child(text(words).font(SMALL).color(look.muted))
    };
    row()
        .w_full()
        .h(38.0)
        .px(14.0)
        .gap(16.0)
        .items_center()
        .child(hint(&[&icons::UP, &icons::DOWN], "Choose", look))
        .child(hint(&[&icons::ENTER], "Open", look))
        .child(el().grow(1.0))
        .child(first(">", "Commands"))
        .child(first("?", "Documentation"))
        .child(first("@", "Symbols"))
        .a11y_hidden()
}

/// Something that the program declares, as far in as it is there.
fn declared(app: &App, found: &Found, entry: &Entry, is_chosen: bool, look: &Look) -> El {
    let (meaning, found) = (&entry.meaning, found.clone());
    let (image, color) = suggesting::kind(meaning.sort, look);
    // What fits what is typed isn't in order any more, so that nothing would say what it is in.
    let is_listed = app.typed.text.trim() == "@";
    let indent = if is_listed { entry.depth as f32 * 20.0 } else { 0.0 };
    let at = meaning.at.as_ref().map_or(0, |it| it.1.start);
    let number = app.text().map_or(0, |it| it.known().line_of(at)) + 1;
    let more = if is_listed { String::new() } else { meaning.of.clone() };
    let words = if meaning.written.is_empty() { &meaning.name } else { &meaning.written };
    let it = row()
        .role("option")
        .label(meaning.name.clone())
        .checked(is_chosen)
        .w_full()
        .h(ROW)
        .pl(12.0 + indent)
        .pr(10.0)
        .gap(10.0)
        .radius(CONTROL)
        .items_center()
        .child(icon(image, 15.0).color(color).a11y_hidden())
        .child(line(words, CODE, look.ink))
        .child(el().grow(1.0).min_w(8.0))
        .child(line(&more, SMALL, look.quiet(is_chosen)))
        .child(text(number.to_string()).font(SMALL).color(look.quiet(is_chosen)));
    let it = if is_chosen { it.fill(look.select) } else { it.hover(look.hover) };
    it.on_press(move |app: &mut App, tx: &mut Tx| choose(app, Some(found.clone()), tx))
}

/// A page of the documentation, or something on one, with the start of what it says.
fn said(spot: Spot, is_chosen: bool, app: &App, look: &Look) -> El {
    let doc = &app.docs.all[spot.doc];
    let part = spot.part.map(|it| &doc.page.parts[it]);
    let (image, color) = match part {
        Some(part) if part.name.is_some() => suggesting::kind(pages::sort(part), look),
        Some(_) => (&icons::LIST, look.muted),
        None => (&icons::PAGE, look.soft),
    };
    let name = part.map_or_else(|| doc.page.title.clone(), |part| doc.whole(part));
    let is_code = doc.shelf.is_reference() || part.is_some_and(|it| it.name.is_some());
    let brief = part.map_or(&doc.page.brief, |it| &it.about);
    // Of something under a heading of a guide it isn't clear which one that is.
    let from = part.filter(|_| !doc.shelf.is_reference()).map(|_| &*doc.page.title);
    let it = row()
        .role("option")
        .label(name.clone())
        .checked(is_chosen)
        .w_full()
        .h(ROW)
        .pl(12.0)
        .pr(10.0)
        .gap(10.0)
        .radius(CONTROL)
        .items_center()
        .child(icon(image, 15.0).color(color).a11y_hidden())
        .child(line(&pages::plain(&name), if is_code { CODE } else { BODY }, look.ink))
        .child(row().grow(1.0).w(0.0).child(line(
            &pages::plain(pages::first(brief)),
            SMALL,
            look.quiet(is_chosen),
        )))
        .children(from.map(|it| line(it, SMALL, look.quiet(is_chosen))));
    let it = if is_chosen { it.fill(look.select) } else { it.hover(look.hover) };
    let found = Found::Doc(spot);
    it.on_press(move |app: &mut App, tx: &mut Tx| choose(app, Some(found.clone()), tx))
}

/// A theme, with some of its colors.
fn themed(theme: &'static Theme, is_chosen: bool, app: &App, look: &Look) -> El {
    let own = Look::sample(theme);
    let code = &theme.code;
    let dot = |color: u32| el().size(6.0, 6.0).radius(3.0).fill(Color::srgb(color));
    let colors = row()
        .size(40.0, 22.0)
        .center()
        .gap(4.0)
        .radius(5.0)
        .fill(own.page)
        .border(1.0, look.edge)
        .children([code.keyword, code.function, code.string].map(dot))
        .a11y_hidden();
    let is_used = app.theme_of(theme.is_dark).name == theme.name;
    let check = icon(&icons::CHECK, 14.0).color(look.blue.ink).a11y_hidden();
    let it = row()
        .role("option")
        .label(theme.name)
        .checked(is_chosen)
        .w_full()
        .h(ROW)
        .px(10.0)
        .gap(10.0)
        .radius(CONTROL)
        .items_center()
        .child(colors)
        .child(line(theme.name, BODY, look.ink))
        .child(el().grow(1.0))
        .children(is_used.then_some(check));
    let it = if is_chosen { it.fill(look.select) } else { it.hover(look.hover) };
    it.on_press(move |app: &mut App, tx: &mut Tx| choose(app, Some(Found::Theme(theme)), tx))
}

pub fn entry(app: &App, found: &Found, is_chosen: bool, look: &Look) -> El {
    let tile = |image| look.tile(icon(image, 13.0).color(look.soft));
    let (tile, name, more, keys) = match found {
        Found::Command(it) => {
            let name = it.step(app).unwrap_or_else(|| it.name(app).to_owned());
            (tile(it.icon()), name, String::new(), it.keys())
        }
        Found::File(it) => {
            let tile = look.tile(kinds::of(it).drawn(13.0, look));
            (tile, it.name().to_owned(), it.folder().to_owned(), None)
        }
        Found::Game(it) => (tile(&icons::GAME), name_of(it), "Game".to_owned(), None),
        Found::Doc(spot) => return said(*spot, is_chosen, app, look),
        Found::Theme(theme) => return themed(theme, is_chosen, app, look),
        Found::Name(at, all) => return declared(app, found, &all[*at], is_chosen, look),
    };
    let found = found.clone();
    let mut it = row()
        .role("option")
        .label(name.clone())
        .checked(is_chosen)
        .w_full()
        .h(ROW)
        .px(10.0)
        .gap(10.0)
        .radius(CONTROL)
        .items_center()
        .child(tile)
        .child(line(&name, BODY, look.ink))
        .child(el().grow(1.0).min_w(8.0))
        .child(line(&more, SMALL, look.quiet(is_chosen)));
    if let Some(keys) = keys {
        it = it.child(look.key_in(&keys, look.quiet(is_chosen)));
    }
    it = if is_chosen { it.fill(look.select) } else { it.hover(look.hover) };
    it.on_press(move |app: &mut App, tx: &mut Tx| choose(app, Some(found.clone()), tx))
}
