//! The settings: a page for each thing, and beside them the list of the pages, as the system's
//! own settings have them.

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use rune::{
    Color, Cx, El, GrowthSpec, Icon, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, icon, row,
    text,
};
use rune_kit::syntax::Syntax;
use rune_kit::{
    Button, ButtonVariant, Progress, ScrollBar, SegmentedControl, Select, SelectOption, TextInput,
};
use studio_chat::{Added, Choices, MAKERS, Opened};
use studio_core::code::Indent;
use studio_core::terminal::{Shape as Cursor, own_shell};
use studio_core::{Coding, INTERFACE_SIZES, Letters, shown};

use crate::app::App;
use crate::app_icon::{self, AppIcon};
use crate::commands::Command;
use crate::files;
use crate::fonts::{self, SIZES, Use};
use crate::icons;
use crate::particle_act;
use crate::parts::{Off, at_once, line, told};
use crate::song_act;
use crate::terminal::letter_of;
use crate::text_act;
use crate::theme::*;
use crate::themes::Theme;
use crate::updating::{State, VERSION, takes_betas};
use crate::view::panels::chat::maker;

/// What it is made of, and where somebody can say what is wrong with it.
const SOURCE: &str = "https://github.com/ghost-language/lumen";
const ISSUES: &str = "https://github.com/ghost-language/lumen/issues";
const GHOST: &str = "https://github.com/ghost-language/ghost";
/// What every version has brought, and the last one.
const RELEASES: &str = "https://github.com/ghost-language/lumen/releases";
/// The picture of the welcome screen. Its license asks for this.
const PICTURE: &str = "https://opengameart.org/content/sunset-clouds-over-the-sea-pixel-background";

/// How large the window is at first, in points.
pub const SIZE: [f32; 2] = [780.0, 580.0];
const SIDE: f32 = 210.0;
/// How much room the buttons of a Mac's window have over what is in the list.
const BUTTONS: f32 = 22.0;
/// How tall the row with the name of the page is.
const HEADER: f32 = 52.0;
/// How far everything on a page is from its edges.
const MARGIN: f32 = 24.0;

/// A page of the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Shortcuts,
    /// How code is written in.
    Editor,
    Terminal,
    /// How games are made and played.
    Games,
    /// Who can be talked to in the chat.
    Chat,
    About,
    /// The fonts to choose from. It isn't in the list, as it belongs to the page before.
    Font(Use),
}

impl Page {
    /// Those in the list, by what belongs together.
    pub const GROUPS: [&[Page]; 3] = [
        &[Page::General, Page::Appearance, Page::Shortcuts],
        &[Page::Editor, Page::Terminal, Page::Games, Page::Chat],
        &[Page::About],
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Appearance => "Appearance",
            Page::Shortcuts => "Shortcuts",
            Page::Editor => "Code Editor",
            Page::Terminal => "Terminal",
            Page::Games => "Games",
            Page::Chat => "Chat",
            Page::About => "About",
            Page::Font(Use::Interface) => "Interface Font",
            Page::Font(Use::Code) => "Code Font",
            Page::Font(Use::Output) => "Output Font",
            Page::Font(Use::Terminal) => "Terminal Font",
        }
    }

    /// The key of it in the list.
    pub fn key(self) -> String {
        format!("page {}", self.name())
    }

    /// The one with that name in the list.
    pub fn of(name: &str) -> Option<Page> {
        Page::GROUPS.concat().into_iter().find(|it| it.name() == name)
    }

    /// The one in the list that it belongs to.
    pub fn entry(self) -> Page {
        match self {
            Page::Font(Use::Interface) => Page::Appearance,
            Page::Font(Use::Code) => Page::Editor,
            Page::Font(Use::Output) => Page::Games,
            Page::Font(Use::Terminal) => Page::Terminal,
            _ => self,
        }
    }

    /// What can be found on it, besides its name.
    fn words(self) -> &'static str {
        match self {
            Page::General => {
                "startup reopen last game show welcome screen splash auto save files group folder type image editor external app aseprite photoshop"
            }
            Page::Appearance => {
                "theme color system light dark app icon wisp ghost dock interface size scale zoom larger text font family letters"
            }
            Page::Shortcuts => "keyboard keys commands mouse trackpad zoom pan scroll",
            Page::Editor => {
                "text font family letters size weight line height word wrap format on save auto close brackets quotes detect indentation indent using tabs spaces guides sticky scroll minimap inline problems messages errors suggestions suggest as you type parameter hints auto import hover documentation color swatches trim trailing whitespace insert final newline"
            }
            Page::Terminal => {
                "shell command line cursor block bar underline font family letters size weight height zsh bash fish powershell"
            }
            Page::Games => {
                "new game location folder play run open games window tab show output prints font family letters size weight line height engine lumen"
            }
            Page::Chat => {
                "ai models providers api key sign in chatgpt openai claude code program anthropic google gemini openrouter ollama permissions agent play game delete files without asking"
            }
            Page::About | Page::Font(_) => {
                "version source ghost problem report issue check for updates update automatically new download install get beta versions early prerelease"
            }
        }
    }

    fn tile(self) -> (&'static Icon, Solid) {
        match self {
            Page::General => (&icons::GENERAL, GREY),
            Page::Appearance | Page::Font(_) => (&icons::CONTRAST, BLUE),
            Page::Shortcuts => (&icons::KEYBOARD, SLATE),
            Page::Editor => (&icons::SOURCE, TEAL),
            Page::Terminal => (&icons::TERMINAL, BLACK),
            Page::Games => (&icons::GAME, GREEN),
            Page::Chat => (&icons::CHAT, PURPLE),
            Page::About => (&icons::LOGO, ORANGE),
        }
    }

    /// Whether what is typed is in its name or on it.
    pub fn fits(self, typed: &str) -> bool {
        let words = format!("{} {}", self.name(), self.words()).to_lowercase();
        typed.to_lowercase().split_whitespace().all(|it| words.contains(it))
    }
}

/// The pages that fit what is typed, by what belongs together.
fn found(app: &App) -> Vec<Vec<Page>> {
    let fit = |pages: &&[Page]| -> Vec<Page> {
        pages.iter().copied().filter(|it| it.fits(&app.asked.text)).collect()
    };
    Page::GROUPS.iter().map(fit).filter(|pages| !pages.is_empty()).collect()
}

pub fn window(app: &App, cx: &mut Cx<App>) -> El {
    cx.keyboard_focus_only();
    let look = &*super::look_of(app, cx);
    // It is drawn no larger than leaves room for a page, as in the main window.
    let mut zoom = app.settings_zoom.get();
    let size = [cx.window_width(), cx.window_height()];
    cx.zoom(zoom.fits(app.interface.get(), size, cx.env().scale));
    app.settings_zoom.set(zoom);
    app.settings_width.set(size[0]);
    // On a Mac the buttons of the window lie over the list of pages.
    let has_buttons = cx.titlebar_inset() > 0.0;
    let page = app.page;
    // What a page has over it lies over the window of the settings too.
    let mut over = Vec::new();
    let inside = match page {
        Page::Font(it) => fonts_of(it, app, look),
        _ => {
            let parts = match page {
                Page::General | Page::Font(_) => general(app, look),
                Page::Appearance => appearance(app, look, &mut over),
                Page::Shortcuts => shortcuts(look),
                Page::Editor => editor(app, look, &mut over),
                Page::Terminal => terminal(app, look, &mut over),
                Page::Games => games(app, look, &mut over),
                Page::Chat => chat(app, look),
                Page::About => about(app, look),
            };
            let parts = col().w_full().px(MARGIN).pt(4.0).pb(MARGIN).gap(26.0).children(parts);
            col()
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .child(parts)
                .scroll_bar_styled(look.bar())
        }
    };
    let sheet = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .child(header(app, look))
        .child(at_once(el().key(page.name()).w_full().grow(1.0).min_h(0.0).child(inside)));
    if app.chatting.is_adding(true) {
        super::provider::provider(app, look, &mut over);
    }
    let whole = row().w_full().h_full().fill(look.page);
    let whole = whole.child(sidebar(app, has_buttons, look)).child(sheet);
    rune_kit::root(whole, over).font(BODY).color(look.ink)
}

/// How wide a group is on a page: less where the window is small, or the interface large.
fn room(app: &App) -> f32 {
    app.settings_width.get() - SIDE - 2.0 * MARGIN
}

/// The name of the page, with what goes back to the one before.
fn header(app: &App, look: &Look) -> El {
    let turn = |key, image, label: &str, is_back: bool, can: bool| {
        look.icon_button(key, image, label, move |app, _| app.turn(is_back)).off(!can)
    };
    let back = turn("back", &icons::CHEVRON_LEFT, "Back", true, !app.pages_before.is_empty());
    let on = turn("forward", &icons::CHEVRON_RIGHT, "Forward", false, !app.pages_after.is_empty());
    let between = el().w(1.0).h(14.0).fill(look.line).a11y_hidden();
    let pill = row().h(28.0).items_center().child(back).child(between).child(on);
    row()
        .key("settings-header")
        .instant_changes()
        .w_full()
        .h(HEADER)
        .pl(MARGIN - 6.0)
        .pr(12.0)
        .gap(12.0)
        .items_center()
        .window_drag()
        .child(look.raise(pill, CONTROL))
        .child(text(app.page.name()).font(PAGE).color(look.ink))
}

fn sidebar(app: &App, has_buttons: bool, look: &Look) -> El {
    let search = TextInput::new(&app.asked)
        .label("Search settings")
        .placeholder("Search")
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|app: &mut App| &mut app.asked)
        // The page stays, unless what is looked for is on another.
        .on_change(|app: &mut App, _| {
            let found = self::found(app).concat();
            if !found.contains(&app.page.entry())
                && let Some(first) = found.first()
            {
                app.page = *first;
            }
        })
        .build(&look.kit)
        .key("asked");
    let entry = |it: &Page| {
        let it = *it;
        let (image, colors) = it.tile();
        let is_open = it == app.page.entry();
        let entry = row()
            .key(it.key())
            .role("tab")
            .label(it.name())
            .checked(is_open)
            .focusable(true)
            .w_full()
            .h(32.0)
            .px(7.0)
            .gap(8.0)
            .radius(CONTROL)
            .items_center()
            .child(look.solid(image, colors, 20.0))
            .child(text(it.name()).font(if is_open { PART } else { BODY }).color(look.ink));
        let entry = if is_open { entry.fill(look.select) } else { entry.hover(look.hover) };
        entry.on_press(move |app: &mut App| app.turn_to(it))
    };
    let found = found(app);
    let group = |pages: &Vec<Page>| col().w_full().gap(2.0).children(pages.iter().map(entry));
    let mut list = col().key("pages").role("tablist").w_full().gap(14.0).pt(12.0);
    list = list.children(found.iter().map(group));
    if found.is_empty() {
        list = list.child(text("No results").font(SMALL).color(look.muted).px(7.0));
    }
    let card = col()
        .w_full()
        .h_full()
        .padding(10.0)
        .radius(BLOCK)
        .fill(look.shell)
        .border(1.0, look.line)
        .children(has_buttons.then(|| el().w_full().h(BUTTONS).window_drag()))
        .child(search)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar_styled(look.bar()),
        );
    el().w(SIDE).h_full().padding(8.0).pr(0.0).child(card)
}

/// A row: what it is about, and what it is set to at its other end.
fn setting(name: &str, more: &str, look: &Look, it: El) -> El {
    let mut words = col().grow(1.0).w(0.0).child(text(name).font(BODY).color(look.ink));
    if !more.is_empty() {
        words = words.child(text(more).font(SMALL).color(look.muted).wrap().w_full());
    }
    row()
        .key(name.to_owned())
        .w_full()
        .min_h(44.0)
        .px(INSET)
        .py(8.0)
        .gap(16.0)
        .items_center()
        .child(words)
        .child(it)
}

/// Some rows under a name.
fn part(name: &str, look: &Look, it: El) -> El {
    let name = text(name).font(PART).color(look.ink).px(2.0);
    col().w_full().gap(8.0).child(name).child(it)
}

/// The same with something at the other end of the name.
fn part_with(name: &str, look: &Look, other: El, it: El) -> El {
    let name = text(name).font(PART).color(look.ink).px(2.0);
    let head = row().w_full().items_center().child(name).child(el().grow(1.0)).child(other);
    col().w_full().gap(8.0).child(head).child(it)
}

fn switch(name: &str, is_on: bool, look: &Look, act: impl Fn(&mut App) + 'static) -> El {
    let act = move |app: &mut App| {
        act(app);
        app.keep_settings();
    };
    look.switch(is_on, name, act).key(format!("switch {name}"))
}

fn button(
    name: &'static str,
    variant: ButtonVariant,
    look: &Look,
    act: impl Fn(&mut App, &mut Tx) + 'static,
) -> El {
    Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
}

/// A path on the row under its name, as it can be long, with what changes it.
fn place(name: &str, path: Option<&Path>, look: &Look, buttons: Vec<El>) -> El {
    let path = path.map_or_else(|| "No results".to_owned(), shown);
    let words = col()
        .grow(1.0)
        .w(0.0)
        .child(text(name).font(BODY).color(look.ink))
        .child(line(&path, SMALL, look.muted).key("place"));
    row()
        .key(name.to_owned())
        .w_full()
        .min_h(52.0)
        .px(INSET)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .child(words)
        .children(buttons)
}

fn general(app: &App, look: &Look) -> Vec<El> {
    let starts = "Reopen last game";
    let last = switch(starts, app.settings.reopens_game, look, |app| {
        app.settings.reopens_game = !app.settings.reopens_game;
    });
    let saves = switch("Auto save", app.settings.is_saving, look, |app| {
        app.settings.is_saving = !app.settings.is_saving;
    });
    let list =
        SegmentedControl::new(&["Resources", "Files"], Some(usize::from(app.settings.shows_files)))
            .key("list-by")
            .label("Show game as")
            .fit()
            .on_pick(|app: &mut App, at, _| {
                app.settings.shows_files = at == 1;
                app.keep_settings();
            })
            .build(&look.kit);
    let last = setting(starts, "Opens the game you worked on last, with its tabs.", look, last);
    let greets = "Show welcome screen";
    let greeting = switch(greets, !app.settings.hides_splash, look, |app| {
        app.settings.hides_splash = !app.settings.hides_splash;
    });
    // Without a game it is what the window shows, so there is nothing to choose.
    let greeting = app.settings.reopens_game.then(|| {
        setting(greets, "Opens over the last game. Press Escape to go on.", look, greeting)
    });
    let choose = || {
        button("Choose…", ButtonVariant::Neutral, look, App::ask_for_image_editor)
            .key("choose-image-editor")
    };
    let name = "Image editor";
    let images = match &app.settings.image_editor {
        Some(it) => {
            let back = button("Use Default App", ButtonVariant::Neutral, look, |app, _| {
                app.choose_image_editor(None);
            });
            place(name, Some(it), look, vec![back, choose()])
        }
        None => setting(name, "Your system's default app for PNG files.", look, choose()),
    };
    vec![
        part("Startup", look, look.group(std::iter::once(last).chain(greeting))),
        part(
            "Files",
            look,
            look.group([
                setting("Auto save", "Saves one second after your last change.", look, saves),
                setting("Group files by", "", look, list),
                images,
            ]),
        ),
    ]
}

fn appearance(app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    let sides = [("System", None), ("Light", Some(false)), ("Dark", Some(true))];
    let sides = sides.map(|(name, is_dark)| side(app, name, is_dark, look));
    let sides = row()
        .key("sides")
        .role("radiogroup")
        .label("Appearance")
        .w_full()
        .px(INSET)
        .py(16.0)
        .gap(if room(app) < 480.0 { 8.0 } else { 18.0 })
        .justify_center()
        .children(sides);
    let is_dark = app.sees_dark.unwrap_or(look.is_dark);
    let half = SegmentedControl::new(&["Light", "Dark"], Some(usize::from(is_dark)))
        .key("themes of")
        .label("Themes for")
        .fit()
        .on_pick(|app: &mut App, at, _| app.sees_dark = Some(at == 1))
        .build(&look.kit);
    let size = setting(
        "Interface size",
        "Makes everything in the window larger, if there is room.",
        look,
        interface_size(app, look),
    );
    let mut parts = vec![
        look.group([sides]),
        look.group([size]),
        part_with("Color theme", look, half, look.group([themes(app, is_dark, look)])),
        part("Interface font", look, look.group(of_font(Use::Interface, app, look, over))),
    ];
    parts.extend(restore(&[Use::Interface], app, look));
    parts.push(part("App icon", look, look.group([app_icons(app, look)])));
    parts
}

/// The icons that the app can have, as they are in the Dock.
fn app_icons(app: &App, look: &Look) -> El {
    /// How many are beside each other.
    const ACROSS: usize = 5;
    const TILE: f32 = 58.0;
    let chosen = app_icon::chosen(&app.settings);
    let of = |it: &'static AppIcon| {
        let is_chosen = it.name == chosen.name;
        let ring = if is_chosen { look.blue.ink } else { Color::TRANSPARENT };
        let (font, ink) = if is_chosen { (TITLE, look.ink) } else { (BODY, look.soft) };
        let tile = el().size(TILE, TILE).pixels(it.picture());
        col()
            .key(format!("icon {}", it.name))
            .role("radio")
            .label(it.name)
            .checked(is_chosen)
            .focusable(true)
            .grow(1.0)
            .w(0.0)
            .items_center()
            .gap(6.0)
            .child(el().padding(3.0).radius(17.0).border(2.0, ring).child(tile))
            .child(text(it.name).font(font).color(ink))
            .on_press(move |app: &mut App, _: &mut Tx| app.change_icon(it))
    };
    let group = |(name, icons): (&str, &'static [AppIcon])| {
        let rows = icons.chunks(ACROSS);
        // A row that isn't full keeps its columns under those above.
        let gaps = |some: &[AppIcon]| (some.len()..ACROSS).map(|_| el().grow(1.0).w(0.0));
        let rows =
            rows.map(|some| row().w_full().children(some.iter().map(&of)).children(gaps(some)));
        let name = text(name).font(SMALL).color(look.soft).px(INSET - 6.0);
        col().w_full().gap(12.0).child(name).children(rows)
    };
    let (suns, wisps) = app_icon::ALL.split_at(app_icon::SUNS);
    let groups = [("Sun", suns), ("Wisp", wisps)];
    let all = col()
        .key("app icons")
        .role("radiogroup")
        .label("App icon")
        .w_full()
        .px(6.0)
        .py(14.0)
        .gap(20.0)
        .children(groups.map(group));
    if cfg!(target_os = "macos") {
        return all;
    }
    let more = "Applies the next time you open Lumen Studio.";
    all.child(text(more).font(SMALL).color(look.muted).px(INSET - 6.0))
}

/// What the settings say of the card about a name.
const HOVER: &str = if cfg!(target_os = "macos") {
    "When off, hold ⌘ while you point at a name."
} else {
    "When off, hold Ctrl while you point at a name."
};

/// How large the interface is, with what makes it smaller and larger.
fn interface_size(app: &App, look: &Look) -> El {
    let size = (app.interface.get() * 100.0).round() as u16;
    let at = INTERFACE_SIZES.iter().position(|it| *it == size).unwrap_or(0);
    let step = |to: Option<usize>, image, label: &str| {
        let to = to.and_then(|at| INTERFACE_SIZES.get(at)).copied();
        look.icon_button("step", image, label, move |app: &mut App, _: &mut Tx| {
            app.settings.interface_size = to;
            app.keep_settings();
        })
        .key(label.to_owned())
        .off(to.is_none())
    };
    let words = text(format!("{size}%")).font(BODY).color(look.ink);
    let own = app.settings.interface_size.map(|_| {
        button("Use System Size", ButtonVariant::Ghost, look, |app, _| {
            app.settings.interface_size = None;
            app.keep_settings();
        })
    });
    row()
        .gap(4.0)
        .items_center()
        .children(own)
        .child(step(at.checked_sub(1), &icons::MINUS, "Smaller interface"))
        .child(row().w(44.0).center().child(words))
        .child(step(Some(at + 1), &icons::PLUS, "Larger interface"))
}

/// How many spaces a level of indentation is, with what makes it less and more.
fn tab_size(app: &App, look: &Look) -> El {
    let size = app.settings.code.indent_size;
    let step = |to: usize, image, label: &str| {
        look.icon_button("step", image, label, move |app: &mut App, _: &mut Tx| {
            app.settings.code.indent_size = to;
            app.keep_settings();
            app.indent_all();
        })
        .key(label.to_owned())
        .off(!Indent::SIZES.contains(&to))
    };
    row()
        .gap(4.0)
        .items_center()
        .child(step(size - 1, &icons::MINUS, "Less: tab size"))
        .child(row().w(24.0).center().child(text(size.to_string()).font(BODY).color(look.ink)))
        .child(step(size + 1, &icons::PLUS, "More: tab size"))
}

/// How code is written in.
fn editor(app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    let it = &app.settings.code;
    let one = |name: &str, more: &str, is_on: bool, of: fn(&mut Coding) -> &mut bool| {
        let act = move |app: &mut App| {
            let it = of(&mut app.settings.code);
            *it = !*it;
            app.indent_all();
        };
        setting(name, more, look, switch(name, is_on, look, act))
    };
    let style = SegmentedControl::new(&["Spaces", "Tabs"], Some(usize::from(it.has_tabs)))
        .key("indent-with")
        .label("Indent using")
        .fit()
        .on_pick(|app: &mut App, at, _| {
            app.settings.code.has_tabs = at == 1;
            app.keep_settings();
            app.indent_all();
        })
        .build(&look.kit);
    let mut indentation = vec![setting("Indent using", "", look, style)];
    if !it.has_tabs {
        indentation.push(setting("Tab size", "Spaces for each level.", look, tab_size(app, look)));
    }
    indentation.push(one(
        "Detect indentation",
        "Uses the indentation that a file already has.",
        it.finds_indent,
        |it| &mut it.finds_indent,
    ));
    let mut parts = vec![part("Font", look, look.group(of_font(Use::Code, app, look, over)))];
    parts.extend(restore(&[Use::Code], app, look));
    parts.extend([
        part("Indentation", look, look.group(indentation)),
        part(
            "Typing",
            look,
            look.group([
                one(
                    "Auto close brackets and quotes",
                    "Adds the closing character as you type.",
                    it.closes_pairs,
                    |it| &mut it.closes_pairs,
                ),
                one(
                    "Suggest as you type",
                    "Press Tab or Enter to accept a suggestion.",
                    it.suggests,
                    |it| &mut it.suggests,
                ),
                one(
                    "Auto import",
                    "Adds missing imports as you type or accept a suggestion.",
                    it.adds_imports,
                    |it| &mut it.adds_imports,
                ),
                one(
                    "Parameter hints",
                    "Shows the parameters of a function while you write a call.",
                    it.shows_calls,
                    |it| &mut it.shows_calls,
                ),
            ]),
        ),
        part(
            "Saving",
            look,
            look.group([
                one("Format on save", "Skips files with syntax errors.", it.is_formatted, |it| {
                    &mut it.is_formatted
                }),
                one("Trim trailing whitespace", "", it.trims, |it| &mut it.trims),
                one("Insert final newline", "", it.ends_lines, |it| &mut it.ends_lines),
            ]),
        ),
        part(
            "Display",
            look,
            look.group([
                one("Word wrap", "", it.wraps, |it| &mut it.wraps),
                one("Indent guides", "", it.has_guides, |it| &mut it.has_guides),
                one(
                    "Sticky scroll",
                    "Keeps the current class and method in sight at the top.",
                    it.has_headings,
                    |it| &mut it.has_headings,
                ),
                one(
                    "Minimap",
                    "Shows an overview of the file. Click or drag to scroll.",
                    it.has_map,
                    |it| &mut it.has_map,
                ),
                one(
                    "Inline problem messages",
                    "Problems are underlined either way.",
                    it.says_problems,
                    |it| &mut it.says_problems,
                ),
                one(
                    "Color swatches",
                    "Shows the colors used in a line. Click one to edit it.",
                    it.has_colors,
                    |it| &mut it.has_colors,
                ),
                one("Documentation on hover", HOVER, it.explains, |it| &mut it.explains),
            ]),
        ),
    ]);
    parts
}

/// Who can be talked to, and what they may do.
fn chat(app: &App, look: &Look) -> Vec<El> {
    let choices = &app.chatting.choices;
    let mut parts = Vec::new();
    if !choices.added.is_empty() {
        let rows = choices.added.iter().map(|it| added(it, look));
        parts.push(part("Providers", look, look.group(rows)));
    }
    let name = "Add a provider";
    let makers = look.group(MAKERS.iter().map(|it| maker(it, app, look)));
    parts.push(part(name, look, makers));
    let one = |name: &'static str, more: &str, is_on: bool, of: fn(&mut Choices) -> &mut bool| {
        let act = move |app: &mut App| {
            let it = of(&mut app.chatting.choices);
            *it = !*it;
            app.keep_choices();
        };
        setting(name, more, look, switch(name, is_on, look, act))
    };
    parts.push(part(
        "Permissions",
        look,
        look.group([
            one("Play the game without asking", "", choices.plays, |it| &mut it.plays),
            one(
                "Delete files without asking",
                "You can still undo it in the chat.",
                choices.deletes,
                |it| &mut it.deletes,
            ),
        ]),
    ));
    parts
}

/// Somebody that was added.
fn added(it: &Added, look: &Look) -> El {
    let models = match it.models.len() {
        1 => "1 model".to_owned(),
        count => format!("{count} models"),
    };
    let opened = match &it.opened {
        Opened::Free => it.provider.url.clone(),
        Opened::Key => "API key".to_owned(),
        Opened::Account(name) if name.is_empty() => "Signed in".to_owned(),
        Opened::Account(name) => name.clone(),
    };
    let (change, remove) = (it.provider.id.clone(), it.provider.id.clone());
    let buttons = row()
        .child(
            look.icon_button("edit-provider", &icons::PENCIL, "Edit", move |app, tx| {
                app.change_provider(&change, tx);
            })
            .label(format!("Edit {}", it.provider.name)),
        )
        .child(
            look.icon_button("remove-provider", &icons::DELETE, "Remove", move |app, _| {
                app.remove_provider(&remove);
            })
            .label(format!("Remove {}", it.provider.name)),
        );
    setting(&it.provider.name, &format!("{opened}, {models}"), look, buttons)
        .key(it.provider.id.clone())
}

/// Everything about one font, with how it looks.
fn of_font(it: Use, app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    let mut rows = vec![font(it, app, look)];
    if it != Use::Interface {
        rows.push(measures(it, app, look, over));
    }
    rows.push(row().w_full().padding(INSET).child(sample(it, app, look)));
    rows
}

/// What takes back everything that was chosen for some fonts, if anything was.
fn restore(fonts: &'static [Use], app: &App, look: &Look) -> Option<El> {
    if fonts.iter().all(|it| *it.letters(&app.settings) == Letters::default()) {
        return None;
    }
    let back = button("Restore Defaults", ButtonVariant::Neutral, look, move |app, tx| {
        for it in fonts {
            app.change_letters(*it, |letters| *letters = Letters::default(), tx);
        }
    });
    Some(row().w_full().justify_end().child(back))
}

/// The shell, its cursor and its letters.
fn terminal(app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    const CURSORS: [Cursor; 3] = [Cursor::Block, Cursor::Beam, Cursor::Under];
    let own = own_shell();
    let shell = TextInput::new(&app.shell)
        .label("Shell")
        .placeholder(own.as_deref().unwrap_or("Default shell"))
        .width(Some(240.0))
        .on_edit(|app: &mut App| &mut app.shell)
        .on_change(|app: &mut App, _: &mut Tx| {
            let typed = app.shell.text.trim();
            app.settings.shell = (!typed.is_empty()).then(|| typed.to_owned());
            app.keep_settings();
        })
        .build(&look.kit)
        .key("terminal-shell");
    let at = CURSORS.iter().position(|it| *it == app.settings.cursor);
    let cursor = SegmentedControl::new(&["Block", "Bar", "Underline"], at)
        .key("terminal-cursor")
        .label("Cursor")
        .fit()
        .on_pick(|app: &mut App, at, _| {
            app.settings.cursor = CURSORS[at];
            app.keep_settings();
        })
        .build(&look.kit);
    let more = "Leave empty for your default shell. Restart the terminal to apply.";
    let mut parts = vec![
        look.group([setting("Shell", more, look, shell), setting("Cursor", "", look, cursor)]),
        part("Font", look, look.group(of_font(Use::Terminal, app, look, over))),
    ];
    parts.extend(restore(&[Use::Terminal], app, look));
    parts
}

/// The name of a font, written in it.
fn in_itself(family: &str) -> TextStyle {
    TextStyle { family: fonts::named(family, FAMILIES.0), ..BODY }
}

fn font(it: Use, app: &App, look: &Look) -> El {
    let family = it.family(&app.settings);
    let is_as_another = matches!(it, Use::Output | Use::Terminal);
    let is_as_another = is_as_another && it.letters(&app.settings).family.is_none();
    let name = if is_as_another { it.standard() } else { family };
    let name = text(name).font(in_itself(family)).color(look.muted).truncate();
    let choose = button("Choose…", ButtonVariant::Neutral, look, move |app, _| {
        app.sought = TextEdit::new("");
        app.turn_to(Page::Font(it));
    })
    .key(format!("choose {}", it.name()));
    setting("Font family", "", look, row().gap(12.0).items_center().child(name).child(choose))
}

/// The weight, the size and the height of a line, beside each other.
fn measures(it: Use, app: &App, look: &Look, over: &mut Vec<El>) -> El {
    let settings = &app.settings;
    let weights = fonts::weights(it.family(settings));
    let options = weights
        .iter()
        .map(|weight| SelectOption::new(weight.to_string(), fonts::weight_name(*weight)));
    let weight = it.weight(settings) as u16;
    let at = match it {
        Use::Terminal => 2,
        Use::Output => 1,
        _ => 0,
    };
    let weight = Select::options(format!("weight {}", it.name()), options)
        .label("Weight")
        .current(Some(&weight.to_string()))
        .current_label(Some(fonts::weight_name(weight)))
        .disabled(weights.len() < 2)
        .open_state(&app.weights[at], move |app: &mut App| &mut app.weights[at])
        .on_choose(move |app: &mut App, weight, tx| {
            let weight = weight.parse().ok();
            app.change_letters(it, |letters| letters.weight = weight, tx);
        })
        .build(&look.kit, over);
    let size = it.style(settings).size;
    let size = steps(it, "Size", size, format!("{size} pt"), 1.0, SIZES, look, |letters, size| {
        letters.size = Some(size);
    });
    let tall = (it.line(settings) * 10.0).round() / 10.0;
    let line =
        steps(it, "Line height", tall, tall.to_string(), 0.1, it.lines(), look, |letters, line| {
            letters.line = Some((line * 10.0).round() / 10.0);
        });
    let field = |name: &'static str, inside: El| {
        let name = text(name).font(SMALL).color(look.soft);
        let inside = row().h(28.0).items_center().child(inside);
        col().grow(1.0).w(0.0).px(INSET).py(8.0).gap(3.0).child(name).child(inside)
    };
    let between = || el().w(1.0).h_full().fill(look.line).a11y_hidden();
    row()
        .key(format!("measures {}", it.name()))
        .w_full()
        .h(68.0)
        .child(field("Weight", weight.ml(-8.0)))
        .child(between())
        .child(field("Size", size))
        .child(between())
        .child(field("Line height", line))
}

/// A number with what makes it less and more.
#[expect(clippy::too_many_arguments, reason = "each says one thing about the number")]
fn steps(
    it: Use,
    name: &str,
    value: f32,
    words: String,
    by: f32,
    [least, most]: [f32; 2],
    look: &Look,
    change: impl Fn(&mut Letters, f32) + Copy + 'static,
) -> El {
    let step = |is_more: bool| {
        let to = if is_more { value + by } else { value - by };
        let (image, word) = if is_more { (&icons::PLUS, "More") } else { (&icons::MINUS, "Less") };
        let label = format!("{word}: {}", name.to_lowercase());
        look.icon_button("step", image, &label, move |app, tx| {
            app.change_letters(it, |letters| change(letters, to), tx);
        })
        .key(format!("{} {} {name}", word.to_lowercase(), it.name()))
        // A tenth isn't quite one, once it is added a few times.
        .off(to < least - 0.01 || to > most + 0.01)
    };
    row()
        .ml(-6.0)
        .gap(4.0)
        .items_center()
        .child(step(false))
        .child(row().w(38.0).center().child(text(words).font(BODY).color(look.ink)))
        .child(step(true))
}

/// Some lines as they look with the letters that were chosen.
fn sample(it: Use, app: &App, look: &Look) -> El {
    let block = col().key(format!("sample {}", it.name())).w_full().px(INSET).py(12.0);
    let block = block.radius(CONTROL).fill(look.page).border(1.0, look.line);
    match it {
        Use::Interface => {
            let words = "Six wizards quickly jumped over the old stone wall. 0123456789";
            block.child(text(words).font(BODY).color(look.ink))
        }
        Use::Code => {
            let lines = [
                "// It opens with the key from the cellar.",
                "let door = new Door(12, \"north\");",
                "if (key != null) { door.open(key); }",
            ];
            block.clip_x().children(lines.map(|words| code(words, look)))
        }
        Use::Output => {
            let lines = [("Loaded 6 sounds", look.prose), ("Loaded the world", look.prose)];
            block.children(lines.map(|(words, color)| text(words).font(look.output).color(color)))
        }
        Use::Terminal => {
            let [_, red, green, _, blue, ..] = look.tints().map(Color::srgb);
            let line = |parts: &[(&'static str, Color)]| {
                let part = |(words, color): &(&'static str, Color)| {
                    text(*words).font(look.terminal).color(*color)
                };
                row().children(parts.iter().map(part))
            };
            let [wide, tall] = letter_of(look);
            let ink = Color::srgb(look.theme.ink);
            let cursor = match app.settings.cursor {
                Cursor::Block => el().size(wide, tall),
                Cursor::Beam => el().size(2.0, tall),
                Cursor::Under => el().size(wide, 2.0).mt(tall - 2.0),
            };
            let lines = [
                line(&[("$ ", green), ("git status --short", ink)]),
                line(&[(" M ", red), ("main.gs", ink)]),
                line(&[("?? ", red), ("maps/", blue)]),
                line(&[("$ ", green)]).child(cursor.fill(ink)),
            ];
            block.children(lines)
        }
    }
}

/// A line of code as it is shown on a page.
fn code(words: &str, look: &Look) -> El {
    let color = |(range, kind): (Range<usize>, Syntax)| {
        Span::new(range.start, range.end).color(look.syntax.color(kind))
    };
    let parts = files::parts(words, "it.gs").into_iter().map(color).collect::<Vec<Span>>();
    text(words).font(look.code).color(look.ink).spans(parts)
}

/// The fonts to choose from, each written in itself. The one that comes first is what is used
/// until another is chosen.
fn fonts_of(it: Use, app: &App, look: &Look) -> El {
    const ROW: f32 = 38.0;
    let search = TextInput::new(&app.sought)
        .label("Search fonts")
        .placeholder("Search")
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|app: &mut App| &mut app.sought)
        .build(&look.kit)
        .key("sought")
        // Only now is it there, and what was pressed to come here is not.
        .on_mount_any(|tx| tx.focus("sought", false));
    let found = fonts::found(it, &app.sought.text);
    let has_standard = app.sought.text.trim().is_empty();
    let mut names: Vec<Option<&'static str>> = Vec::new();
    names.extend(has_standard.then_some(None));
    names.extend(found.into_iter().map(Some));
    let more = match it {
        Use::Interface => "Fonts installed on this computer.",
        _ => "Monospaced fonts installed on this computer.",
    };
    let page = col().w_full().h_full().px(MARGIN).pt(4.0).gap(10.0);
    let page = page.child(search).child(text(more).font(SMALL).color(look.muted).px(2.0));
    if names.is_empty() {
        let none = text("No results").font(BODY).color(look.muted);
        return page.child(row().w_full().h(80.0).center().child(none));
    }
    let bar = look.bar();
    let look = Look::of(look.is_dark);
    let names: Rc<[Option<&'static str>]> = names.into();
    let keys = Rc::clone(&names);
    let rows = col()
        .key("fonts")
        .w_full()
        .pb(MARGIN)
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            names.len(),
            ROW,
            move |_: &App, at| Cow::Owned(format!("font {}", keys[at].unwrap_or("standard"))),
            move |app: &App, at| family(it, names[at], at, app, &look).h(ROW),
        );
    page.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(rows)
            .scroll_bar_styled(bar),
    )
}

/// A font to choose, or what is used without one.
fn family(it: Use, name: Option<&'static str>, at: usize, app: &App, look: &Look) -> El {
    /// How many are written in themselves. Only so many names can be known at once.
    const MOST: usize = 400;
    let is_chosen = it.letters(&app.settings).family.as_deref() == name;
    let font = match name {
        Some(name) if at < MOST => in_itself(name),
        _ => BODY,
    };
    let check = icon(&icons::CHECK, 14.0).color(look.blue.ink).a11y_hidden();
    let mut row = row()
        .role("radio")
        .label(name.unwrap_or(it.standard()))
        .checked(is_chosen)
        .focusable(true)
        .w_full()
        .px(10.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_center()
        .hover(look.hover)
        .child(row().w(14.0).children(is_chosen.then_some(check)))
        .child(text(name.unwrap_or(it.standard())).font(font).color(look.ink).truncate())
        .child(el().grow(1.0));
    if name.is_some() && it != Use::Interface {
        // The letters that are easily taken for each other.
        row = row.child(text("0O 1lI {} != =>").font(font).color(look.muted));
    }
    row.on_press(move |app: &mut App, tx: &mut Tx| {
        let has = |weight: &f32| {
            name.is_some_and(|name| fonts::weights(name).contains(&(*weight as u16)))
        };
        app.change_letters(
            it,
            |letters| {
                letters.family = name.map(str::to_owned);
                letters.weight = letters.weight.filter(has);
            },
            tx,
        );
    })
}

/// The themes to choose from for the light or for the dark.
fn themes(app: &App, is_dark: bool, look: &Look) -> El {
    /// How many are beside each other.
    const PICTURE: [f32; 2] = [102.0, 64.0];
    let across = ((room(app) - 12.0) / (PICTURE[0] + 14.0)).floor().clamp(1.0, 4.0) as usize;
    let chosen = app.theme_of(is_dark);
    let of = |theme: &'static Theme| {
        let inside = el().size(PICTURE[0], PICTURE[1]).child(small(PICTURE, &Look::sample(theme)));
        look.choice(theme.name, inside, theme.name == chosen.name)
            .grow(1.0)
            .w(0.0)
            .on_press(move |app: &mut App, _: &mut Tx| app.choose_theme(theme))
    };
    let all: Vec<_> = Theme::half(is_dark).collect();
    // A row that isn't full keeps its columns under those above.
    let gaps = |some: &[_]| (some.len()..across).map(|_| el().grow(1.0).w(0.0));
    let rows = all
        .chunks(across)
        .map(|some| row().w_full().children(some.iter().map(|it| of(it))).children(gaps(some)));
    col()
        .key(if is_dark { "dark themes" } else { "light themes" })
        .role("radiogroup")
        .label(if is_dark { "Dark theme" } else { "Light theme" })
        .w_full()
        .px(6.0)
        .py(16.0)
        .gap(14.0)
        .children(rows)
}

/// Light, dark or what the system is, as a small picture of the window.
fn side(app: &App, name: &'static str, is_dark: Option<bool>, look: &Look) -> El {
    let picture = if room(app) < 480.0 { [96.0, 62.0] } else { [132.0, 84.0] };
    let is_chosen = app.settings.is_dark == is_dark;
    let [wide, tall] = picture;
    let of = |is_dark| Look::sample(app.theme_of(is_dark));
    let inside = match is_dark {
        Some(is_dark) => el().size(wide, tall).child(small(picture, &of(is_dark))),
        // One half of each.
        None => {
            let half = |is_dark: bool, left: f32| {
                let whole = small(picture, &of(is_dark)).absolute(-left, 0.0);
                el().size(wide / 2.0, tall).clip_x().child(whole).absolute(left, 0.0)
            };
            el().size(wide, tall).child(half(false, 0.0)).child(half(true, wide / 2.0))
        }
    };
    look.choice(name, inside, is_chosen)
        .on_press(move |app: &mut App, tx: &mut Tx| app.change_theme(is_dark, tx))
}

/// The window, drawn small.
fn small([wide, tall]: [f32; 2], look: &Look) -> El {
    let bar = |width: f32, color: Color| el().size(width, 3.0).radius(1.5).fill(color);
    let files = [18.0, 24.0, 15.0, 21.0, 17.0];
    let files = col()
        .w(36.0)
        .px(6.0)
        .pt(8.0)
        .gap(6.0)
        .children(files.map(|width| bar(width, look.muted.alpha(0.35))));
    let code = &look.theme.code;
    let of = |color: u32| Color::srgb(color);
    let code = [
        [(14.0, of(code.keyword)), (20.0, look.muted)],
        [(9.0, of(code.function)), (26.0, look.muted)],
        [(22.0, look.muted), (12.0, of(code.string))],
        [(12.0, of(code.keyword)), (16.0, of(code.number))],
    ];
    let code = code.map(|parts| {
        row().gap(4.0).children(parts.map(|(width, color)| bar(width, color.alpha(0.75))))
    });
    let page = col()
        .grow(1.0)
        .h_full()
        .radius(5.0)
        .fill(look.page)
        .border(1.0, look.line)
        .px(8.0)
        .pt(8.0)
        .gap(6.0)
        .children(code);
    row()
        .size(wide, tall)
        .fill(look.shell)
        .child(files)
        .child(el().grow(1.0).h_full().py(6.0).pr(6.0).child(page))
        .a11y_hidden()
}

fn games(app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    let choose = button("Choose…", ButtonVariant::Neutral, look, App::ask_for_games_folder);
    let folder = place("Location", Some(&app.games_folder()), look, vec![choose]);
    let plays = "Open games in";
    let in_tab = SegmentedControl::new(
        &["New Window", "Editor Tab"],
        Some(usize::from(app.settings.plays_in_tab)),
    )
    .key("plays-in")
    .label(plays)
    .fit()
    .on_pick(|app: &mut App, at, _| {
        app.settings.plays_in_tab = at == 1;
        app.keep_settings();
    })
    .build(&look.kit);
    let opens = "Show output when a game prints";
    let output = switch(opens, app.wants_output, look, |app| {
        app.wants_output = !app.wants_output;
    });
    let mut printed = vec![setting(opens, "Errors always show it.", look, output)];
    printed.extend(of_font(Use::Output, app, look, over));
    let choose =
        || button("Choose…", ButtonVariant::Neutral, look, App::ask_for_lumen).key("choose-lumen");
    let engine = "Lumen engine";
    let engine = match &app.settings.lumen {
        Some(lumen) => {
            let back = button("Use Built-in", ButtonVariant::Neutral, look, |app, _| {
                app.choose_lumen(None);
            });
            place(engine, Some(lumen), look, vec![back, choose()])
        }
        None => {
            let more = format!("Built in, version {}", lumen::engine::VERSION);
            setting(engine, &more, look, choose())
        }
    };
    let mut parts = vec![
        part("New games", look, look.group([folder])),
        part("Playing", look, look.group([setting(plays, "", look, in_tab)])),
        part("Output", look, look.group(printed)),
    ];
    parts.extend(restore(&[Use::Output], app, look));
    parts.push(part("Engine", look, look.group([engine])));
    parts
}

fn shortcuts(look: &Look) -> Vec<El> {
    use Command::*;
    let groups: [(&str, &[Command]); 5] = [
        ("Game", &[Play, Stop, New, Open, Build, ReadAgain]),
        (
            "Files",
            &[NewFile, NewTab, Save, SaveAll, CloseFile, OpenClosed, NextFile, LastFile, Source],
        ),
        ("Splits", &[SplitRight, SplitDown, NextPage, LastPage]),
        (
            "Window",
            &[
                Find, Commands, Search, GoToFiles, Docs, SearchDocs, Left, Right, Bottom, Larger,
                Smaller, UsualSize, Settings,
            ],
        ),
        ("Zoom", &[ZoomIn, ZoomOut, ZoomToFit, ActualSize]),
    ];
    // What has no keys is in the menus, and in the palette.
    let group = |(name, commands): (&str, &[Command])| -> El {
        let commands = commands.iter().filter(|it| it.keys().is_some());
        let entry = |command: &Command| {
            row()
                .w_full()
                .h(36.0)
                .px(INSET)
                .gap(10.0)
                .items_center()
                .child(icon(command.icon(), 15.0).color(look.soft).a11y_hidden())
                .child(text(command.title().trim_end_matches('…')).font(BODY).color(look.ink))
                .child(el().grow(1.0))
                .children(command.keys().map(|keys| look.key_in(&keys, look.soft)))
        };
        part(name, look, look.group(commands.map(entry)))
    };
    let mut parts: Vec<El> = groups.into_iter().map(group).collect();
    let of_code = text_act::ALL.iter().map(|it| Command::Text(it.0));
    let of_code: Vec<Command> = of_code.filter(|it| it.keys().is_some()).collect();
    parts.push(group(("Code", &of_code)));
    let of_songs = song_act::ALL.iter().map(|it| Command::Song(it.0));
    let of_songs: Vec<Command> = of_songs.filter(|it| it.keys().is_some()).collect();
    parts.push(group(("Songs", &of_songs)));
    let of_particles: Vec<Command> =
        particle_act::ALL.iter().map(|it| Command::Particles(it.0)).collect();
    parts.push(group(("Particles", &of_particles)));
    let zoomed = format!("{} Scroll", if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" });
    let pointed = [
        ("Zoom with Mouse", "Scroll"),
        ("Zoom with Mouse or Trackpad", &*zoomed),
        ("Pan Sideways with Mouse", "Shift Scroll"),
        ("Pan", "Space Drag"),
        ("Pan with Middle Button", "Drag"),
        ("Pan in Steps", "← → ↑ ↓"),
    ];
    let sounds = [("Play or Pause Sound", "Space"), ("Seek", "← →")];
    let written = |name: &str, all: &[(&'static str, &str)]| {
        let row_of = |&(name, keys): &(&'static str, &str)| {
            row()
                .w_full()
                .h(36.0)
                .px(INSET)
                .items_center()
                .child(text(name).font(BODY).color(look.ink))
                .child(el().grow(1.0))
                .child(look.key_in(keys, look.soft))
        };
        part(name, look, look.group(all.iter().map(row_of)))
    };
    parts.push(written("Mouse and Trackpad", &pointed));
    parts.push(written("Sounds", &sounds));
    parts
}

/// How far a new version is, with what can be done about it.
fn update(app: &App, look: &Look) -> El {
    let press = |name, variant, act: fn(&mut App, &mut Tx)| button(name, variant, look, act);
    let look_again = |name| press(name, ButtonVariant::Neutral, |app, _| app.look_for_update());
    let (said, more, it) = match &app.updating.state {
        State::Quiet => ("Updates".to_owned(), String::new(), look_again("Check Now")),
        State::Looking => ("Checking for updates…".to_owned(), String::new(), el()),
        State::Newest => {
            ("Lumen Studio is up to date".to_owned(), String::new(), look_again("Check Now"))
        }
        State::Coming(version, part) => {
            let bar = Progress::new(Some(*part))
                .height(6.0)
                .color(look.blue.ink)
                .track_color(look.edge)
                .build(&look.kit)
                .label("Download");
            (format!("Downloading version {version}…"), String::new(), el().w(160.0).child(bar))
        }
        State::Ready(version, _) => (
            format!("Version {version} is ready"),
            if app.settings.holds_updates {
                "Restarts Lumen Studio and opens your game again.".to_owned()
            } else {
                "Installs when you quit, or right away if you restart.".to_owned()
            },
            press("Restart to Update", ButtonVariant::Neutral, App::restart_to_update),
        ),
        State::Offered(version) => (
            format!("Version {version} is available"),
            "This copy can't update itself.".to_owned(),
            {
                let page = format!("{RELEASES}/tag/v{version}");
                button(
                    "Download…",
                    ButtonVariant::Neutral,
                    look,
                    move |app: &mut App, tx: &mut Tx| {
                        app.follow(&page, tx);
                    },
                )
            },
        ),
        State::Failed(why) => ("Can't update".to_owned(), told(why), look_again("Try Again")),
    };
    let row = setting(&said, &more, look, it).key("update");
    row.role("status").label(said)
}

fn about(app: &App, look: &Look) -> Vec<El> {
    let version = format!("Version {VERSION}");
    let hero = col()
        .key("hero")
        .w_full()
        .pt(10.0)
        .items_center()
        .child(el().size(76.0, 76.0).pixels(app_icon::chosen(&app.settings).picture()))
        .child(text("Lumen Studio").font(HERO).color(look.ink).mt(14.0))
        .child(text(version).font(BODY).color(look.muted).selectable(true).mt(3.0));
    let alone = "Update automatically";
    let updates = switch(alone, !app.settings.holds_updates, look, |app| {
        app.update_alone(app.settings.holds_updates);
    });
    let updates =
        setting(alone, "Downloads new versions and installs them when you quit.", look, updates);
    let betas = "Get beta versions";
    let takes_betas = takes_betas(&app.settings);
    let early = switch(betas, takes_betas, look, move |app| app.take_betas(!takes_betas));
    let early =
        setting(betas, "New features earlier, before all of them are finished.", look, early);
    let link = |name: &'static str, url: &'static str| {
        let arrow = icon(&icons::OPEN_OUTSIDE, 14.0).color(look.muted).a11y_hidden();
        setting(name, "", look, arrow)
            .role("link")
            .label(name)
            .focusable(true)
            .hover(look.hover)
            .on_press(move |app: &mut App, tx: &mut Tx| app.follow(url, tx))
    };
    vec![
        hero,
        look.group([update(app, look), updates, early]),
        look.group([
            link("What's New", RELEASES),
            link("Report an issue", ISSUES),
            link("Source code", SOURCE),
            link("Ghost language", GHOST),
            link("Welcome screen art by CraftPix.net", PICTURE),
        ]),
    ]
}
