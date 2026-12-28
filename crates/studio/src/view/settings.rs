//! The settings: a page for each thing, and beside them the list of the pages, as the system's
//! own settings have them.

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use rune::{
    Color, El, GrowthSpec, Icon, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, icon, row,
    text,
};
use rune_kit::syntax::Syntax;
use rune_kit::{
    Button, ButtonVariant, Dialog, ScrollBar, SegmentedControl, Select, SelectOption, TextInput,
};
use studio_chat::{Added, Choices, MAKERS, Opened};
use studio_core::code::Indent;
use studio_core::terminal::{Shape as Cursor, own_shell};
use studio_core::{Coding, Letters, shown};

use crate::app::App;
use crate::commands::Command;
use crate::files;
use crate::fonts::{self, SIZES, Use};
use crate::icons;
use crate::particle_act;
use crate::parts::{at_once, line};
use crate::song_act;
use crate::terminal::letter_of;
use crate::text_act;
use crate::theme::*;
use crate::themes::Theme;
use crate::view::panels::chat::maker;

/// What it is made of, and where somebody can say what is wrong with it.
const SOURCE: &str = "https://github.com/ghost-language/lumen";
const ISSUES: &str = "https://github.com/ghost-language/lumen/issues";
const GHOST: &str = "https://github.com/ghost-language/ghost";

const SIZE: [f32; 2] = [780.0, 580.0];
const SIDE: f32 = 210.0;
/// How tall the row with the name of the page is.
const HEADER: f32 = 52.0;
/// How far everything on a page is from its edges.
const MARGIN: f32 = 24.0;
/// How far the words in a row are from the edges of its group.
const INSET: f32 = 14.0;

/// A page of the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Fonts,
    /// The fonts to choose from. It isn't in the list, as it belongs to the page before.
    Font(Use),
    /// How code is written in.
    Code,
    Playing,
    Terminal,
    /// Who can be talked to in the chat.
    Chat,
    Keyboard,
    About,
}

impl Page {
    /// Those in the list, by what belongs together.
    pub const GROUPS: [&[Page]; 3] = [
        &[Page::General, Page::Appearance, Page::Fonts, Page::Code],
        &[Page::Playing, Page::Terminal, Page::Chat, Page::Keyboard],
        &[Page::About],
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Appearance => "Appearance",
            Page::Fonts => "Fonts",
            Page::Code => "Code",
            Page::Font(Use::Interface) => "Interface font",
            Page::Font(Use::Code) => "Code font",
            Page::Font(Use::Output) => "Output font",
            Page::Font(Use::Terminal) => "Terminal font",
            Page::Playing => "Run",
            Page::Terminal => "Terminal",
            Page::Chat => "Chat",
            Page::Keyboard => "Keyboard",
            Page::About => "About",
        }
    }

    /// The key of it in the list.
    pub fn key(self) -> String {
        format!("page {}", self.name())
    }

    /// The one in the list that it belongs to.
    fn entry(self) -> Page {
        match self {
            Page::Font(Use::Terminal) => Page::Terminal,
            Page::Font(_) => Page::Fonts,
            _ => self,
        }
    }

    /// What can be found on it, besides its name.
    fn words(self) -> &'static str {
        match self {
            Page::General => "start last game open folder new games confirm delete files trash",
            Page::Appearance => "theme system light dark files tree type",
            Page::Fonts | Page::Font(_) => {
                "letters size weight line height typography interface code editor output"
            }
            Page::Code => {
                "editor write text wrap long lines format save brackets quotes pairs guides indent headings sticky minimap problems errors"
            }
            Page::Playing => "lumen play playing output prints choose engine",
            Page::Terminal => {
                "shell command line cursor block bar underline font letters size weight zsh bash fish powershell"
            }
            Page::Chat => {
                "ai models providers api key sign in chatgpt openai claude code program anthropic google gemini openrouter ollama permissions agent"
            }
            Page::Keyboard => "keys shortcuts commands",
            Page::About => "version source ghost problem report issue",
        }
    }

    fn tile(self) -> (&'static Icon, Solid) {
        match self {
            Page::General => (&icons::GENERAL, GREY),
            Page::Appearance => (&icons::CONTRAST, BLUE),
            Page::Fonts | Page::Font(_) => (&icons::FONT, RED),
            Page::Code => (&icons::SOURCE, TEAL),
            Page::Playing => (&icons::PLAY, GREEN),
            Page::Terminal => (&icons::TERMINAL, GREY),
            Page::Chat => (&icons::CHAT, PURPLE),
            Page::Keyboard => (&icons::KEYBOARD, GREY),
            Page::About => (&icons::LOGO, ORANGE),
        }
    }

    /// Whether what is typed is in its name or on it.
    fn fits(self, typed: &str) -> bool {
        let words = format!("{} {}", self.name(), self.words()).to_lowercase();
        typed.to_lowercase().split_whitespace().all(|it| words.contains(it))
    }
}

/// The pages that fit what is typed, by what belongs together.
fn found(app: &App) -> Vec<Vec<Page>> {
    let fit = |pages: &&[Page]| -> Vec<Page> {
        pages.iter().copied().filter(|it| it.fits(&app.typed.text)).collect()
    };
    Page::GROUPS.iter().map(fit).filter(|pages| !pages.is_empty()).collect()
}

pub fn settings(app: &App, look: &Look, layer: &mut Vec<El>) {
    let page = app.page;
    // What a page has over it lies over the window of the settings too.
    let mut over = Vec::new();
    let inside = match page {
        Page::Font(it) => fonts_of(it, app, look),
        _ => {
            let parts = match page {
                Page::General => general(app, look),
                Page::Appearance => appearance(app, look),
                Page::Fonts | Page::Font(_) => letters(app, look, &mut over),
                Page::Code => writing(app, look),
                Page::Playing => playing(app, look),
                Page::Terminal => terminal(app, look, &mut over),
                Page::Chat => chat(app, look),
                Page::Keyboard => keyboard(look),
                Page::About => about(look),
            };
            let parts = col().w_full().px(MARGIN).pt(4.0).pb(MARGIN).gap(22.0).children(parts);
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
    Dialog::new("settings-page", "Settings")
        .open(true)
        .header(false)
        .width(SIZE[0])
        .height(SIZE[1])
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(row().w_full().h_full().child(sidebar(app, look)).child(sheet))
        .build(&look.kit, layer);
    layer.append(&mut over);
}

/// The name of the page, with what goes back to the one before.
fn header(app: &App, look: &Look) -> El {
    let turn = |key, image, label: &str, is_back: bool, can: bool| {
        look.icon_button(key, image, label, move |app, _| app.turn(is_back)).disabled(!can)
    };
    let back = turn("back", &icons::CHEVRON_LEFT, "Back", true, !app.pages_before.is_empty());
    let on = turn("forward", &icons::CHEVRON_RIGHT, "Forward", false, !app.pages_after.is_empty());
    let between = el().w(1.0).h(14.0).fill(look.line).a11y_hidden();
    let pill = row().h(28.0).items_center().child(back).child(between).child(on);
    let close = look.icon_button("close-settings", &icons::CLOSE, "Close", |app, tx| {
        app.show_over(None, tx);
    });
    row()
        .key("settings-header")
        .instant_changes()
        .w_full()
        .h(HEADER)
        .pl(MARGIN - 6.0)
        .pr(12.0)
        .gap(12.0)
        .items_center()
        .child(look.raise(pill, CONTROL))
        .child(text(app.page.name()).font(PAGE).color(look.ink))
        .child(el().grow(1.0))
        .child(close)
}

fn sidebar(app: &App, look: &Look) -> El {
    let search = TextInput::new(&app.typed)
        .label("Search settings")
        .placeholder("Search")
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|app: &mut App| &mut app.typed)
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
        .key("typed");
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
            .gap(9.0)
            .radius(CONTROL)
            .items_center()
            .child(look.solid(image, colors, 20.0))
            .child(text(it.name()).font(BODY).color(look.ink));
        let entry = if is_open { entry.fill(look.select) } else { entry.hover(look.hover) };
        entry.on_press(move |app: &mut App| app.turn_to(it))
    };
    let found = found(app);
    let group = |pages: &Vec<Page>| col().w_full().gap(2.0).children(pages.iter().map(entry));
    let mut list = col().key("pages").role("tablist").w_full().gap(14.0).pt(12.0);
    list = list.children(found.iter().map(group));
    if found.is_empty() {
        list = list.child(text("No results").font(SMALL).color(look.faint).px(7.0));
    }
    let card = col()
        .w_full()
        .h_full()
        .padding(10.0)
        .radius(BLOCK)
        .fill(look.shell)
        .border(1.0, look.line)
        .child(search)
        .child(list);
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
        .py(9.0)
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
        .px(14.0)
        .py(9.0)
        .gap(8.0)
        .items_center()
        .child(words)
        .children(buttons)
}

fn general(app: &App, look: &Look) -> Vec<El> {
    let starts = "Reopen the last game on startup";
    let last = switch(starts, !app.settings.is_starting_empty, look, |app| {
        app.settings.is_starting_empty = !app.settings.is_starting_empty;
    });
    let choose = button("Choose…", ButtonVariant::Neutral, look, App::ask_for_games_folder);
    let folder = place("Location for new games", Some(&app.games_folder()), look, vec![choose]);
    let asks = "Confirm before deleting files";
    let asking = switch(asks, !app.settings.is_trashing_unasked, look, |app| {
        app.settings.is_trashing_unasked = !app.settings.is_trashing_unasked;
    });
    let saves = switch("Auto save", app.settings.is_saving, look, |app| {
        app.settings.is_saving = !app.settings.is_saving;
    });
    let more = "Saves files a second after you stop making changes.";
    vec![
        look.group([setting(starts, "", look, last), setting("Auto save", more, look, saves)]),
        look.group([folder]),
        look.group([setting(asks, "", look, asking)]),
    ]
}

fn appearance(app: &App, look: &Look) -> Vec<El> {
    let sides = [("System", None), ("Light", Some(false)), ("Dark", Some(true))];
    let sides = sides.map(|(name, is_dark)| side(app, name, is_dark, look));
    let sides = row()
        .key("sides")
        .role("radiogroup")
        .label("Appearance")
        .w_full()
        .px(14.0)
        .py(16.0)
        .gap(18.0)
        .justify_center()
        .children(sides);
    let list =
        SegmentedControl::new(&["Folders", "Type"], Some(usize::from(app.settings.is_by_type)))
            .key("list-by")
            .label("Group files by")
            .fit()
            .on_pick(|app: &mut App, at, _| {
                app.settings.is_by_type = at == 1;
                app.keep_settings();
            })
            .build(&look.kit);
    vec![
        look.group([sides]),
        part("Light theme", look, look.group([themes(app, false, look)])),
        part("Dark theme", look, look.group([themes(app, true, look)])),
        part("Files", look, look.group([setting("Group files by", "", look, list)])),
    ]
}

/// What the settings say of the card about a name.
const HOVER: &str = if cfg!(target_os = "macos") {
    "When this is off, hold ⌘ while hovering over a name."
} else {
    "When this is off, hold Ctrl while hovering over a name."
};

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
        .disabled(!Indent::SIZES.contains(&to))
    };
    row()
        .gap(4.0)
        .items_center()
        .child(step(size - 1, &icons::MINUS, "Less: tab size"))
        .child(row().w(24.0).center().child(text(size.to_string()).font(BODY).color(look.ink)))
        .child(step(size + 1, &icons::PLUS, "More: tab size"))
}

/// How code is written in.
fn writing(app: &App, look: &Look) -> Vec<El> {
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
        indentation.push(setting("Tab size", "Spaces per level.", look, tab_size(app, look)));
    }
    indentation.push(one(
        "Detect indentation",
        "Files that are already indented keep their own style.",
        it.finds_indent,
        |it| &mut it.finds_indent,
    ));
    vec![
        part("Indentation", look, look.group(indentation)),
        part(
            "Editing",
            look,
            look.group([
                one(
                    "Auto close brackets and quotes",
                    "Adds the closing character as you type.",
                    it.closes_pairs,
                    |it| &mut it.closes_pairs,
                ),
                one(
                    "Format on save",
                    "Files with syntax errors are saved unchanged.",
                    it.is_formatted,
                    |it| &mut it.is_formatted,
                ),
                one("Trim trailing whitespace on save", "", it.trims, |it| &mut it.trims),
                one("Insert final newline on save", "", it.ends_lines, |it| &mut it.ends_lines),
            ]),
        ),
        part(
            "Suggestions",
            look,
            look.group([
                one(
                    "Suggest as you type",
                    "Press Tab or Enter to accept a suggestion.",
                    it.suggests,
                    |it| &mut it.suggests,
                ),
                one(
                    "Parameter hints",
                    "Shows the parameters of a function as you type its arguments.",
                    it.shows_calls,
                    |it| &mut it.shows_calls,
                ),
                one(
                    "Auto import",
                    "Adds missing imports as you type or accept a suggestion.",
                    it.adds_imports,
                    |it| &mut it.adds_imports,
                ),
                one("Show documentation on hover", HOVER, it.explains, |it| &mut it.explains),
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
                    "Keeps the current class and method at the top of the editor.",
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
                    "Problems are always underlined.",
                    it.says_problems,
                    |it| &mut it.says_problems,
                ),
                one(
                    "Color swatches",
                    "Shows the colors in a line at its end. Click one to edit it.",
                    it.has_colors,
                    |it| &mut it.has_colors,
                ),
            ]),
        ),
    ]
}

/// Who can be talked to, and what they may do.
fn chat(app: &App, look: &Look) -> Vec<El> {
    let choices = &app.chatting.choices;
    let mut parts = Vec::new();
    if !choices.added.is_empty() {
        let rows = choices.added.iter().map(|it| added(it, look));
        parts.push(part("Providers", look, look.group(rows)));
    }
    let name = if choices.added.is_empty() { "Add a provider" } else { "Add another provider" };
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
        .child(look.icon_button("edit-provider", &icons::PENCIL, "Edit", move |app, tx| {
            app.change_provider(&change, tx);
        }))
        .child(look.icon_button("remove-provider", &icons::DELETE, "Remove", move |app, _| {
            app.remove_provider(&remove);
        }));
    setting(&it.provider.name, &format!("{opened}, {models}"), look, buttons)
        .key(it.provider.id.clone())
}

/// How letters are: those of the interface, of code and of what a game prints.
fn letters(app: &App, look: &Look, over: &mut Vec<El>) -> Vec<El> {
    let mut parts: Vec<El> = Use::TOGETHER
        .iter()
        .map(|it| part(it.name(), look, of_font(*it, app, look, over)))
        .collect();
    parts.extend(restore(&Use::TOGETHER, app, look));
    parts
}

/// Everything about one font, with how it looks.
fn of_font(it: Use, app: &App, look: &Look, over: &mut Vec<El>) -> El {
    let mut rows = vec![font(it, app, look)];
    if it != Use::Interface {
        rows.push(measures(it, app, look, over));
    }
    rows.push(row().w_full().padding(INSET).child(sample(it, app, look)));
    look.group(rows)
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
    let more = "Leave empty for your default shell. Applies when the terminal restarts.";
    let mut parts = vec![
        look.group([setting("Shell", more, look, shell), setting("Cursor", "", look, cursor)]),
        part("Font", look, of_font(Use::Terminal, app, look, over)),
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
    setting("Font", "", look, row().gap(12.0).items_center().child(name).child(choose))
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
        let name = text(name).font(SMALL).color(look.muted);
        let inside = row().h(28.0).items_center().child(inside);
        col().grow(1.0).w(0.0).px(INSET).py(9.0).gap(3.0).child(name).child(inside)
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
        .disabled(to < least - 0.01 || to > most + 0.01)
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
                "// It opens with the key that is in the cellar.",
                "let door = new Door(12, \"north\");",
                "if (key != null) { door.open(key); }",
            ];
            block.children(lines.map(|words| code(words, look)))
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
        let none = text("No results").font(BODY).color(look.faint);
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
        .gap(9.0)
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
    const ACROSS: usize = 4;
    const PICTURE: [f32; 2] = [102.0, 64.0];
    let chosen = app.theme_of(is_dark);
    let of = |theme: &'static Theme| {
        let inside = el().size(PICTURE[0], PICTURE[1]).child(window(PICTURE, &Look::sample(theme)));
        look.choice(theme.name, inside, theme.name == chosen.name)
            .grow(1.0)
            .w(0.0)
            .on_press(move |app: &mut App, _: &mut Tx| app.choose_theme(theme))
    };
    let all: Vec<_> = Theme::half(is_dark).collect();
    let rows = all.chunks(ACROSS).map(|some| row().w_full().children(some.iter().map(|it| of(it))));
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
    const PICTURE: [f32; 2] = [132.0, 84.0];
    let is_chosen = app.settings.is_dark == is_dark;
    let [wide, tall] = PICTURE;
    let of = |is_dark| Look::sample(app.theme_of(is_dark));
    let inside = match is_dark {
        Some(is_dark) => el().size(wide, tall).child(window(PICTURE, &of(is_dark))),
        // One half of each.
        None => {
            let half = |is_dark: bool, left: f32| {
                let whole = window(PICTURE, &of(is_dark)).absolute(-left, 0.0);
                el().size(wide / 2.0, tall).clip_x().child(whole).absolute(left, 0.0)
            };
            el().size(wide, tall).child(half(false, 0.0)).child(half(true, wide / 2.0))
        }
    };
    look.choice(name, inside, is_chosen)
        .on_press(move |app: &mut App, tx: &mut Tx| app.change_theme(is_dark, tx))
}

/// The window, drawn small.
fn window([wide, tall]: [f32; 2], look: &Look) -> El {
    let bar = |width: f32, color: Color| el().size(width, 3.0).radius(1.5).fill(color);
    let files = [18.0, 24.0, 15.0, 21.0, 17.0];
    let files = col()
        .w(36.0)
        .px(6.0)
        .pt(9.0)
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
        .pt(9.0)
        .gap(6.0)
        .children(code);
    row()
        .size(wide, tall)
        .fill(look.shell)
        .child(files)
        .child(el().grow(1.0).h_full().py(6.0).pr(6.0).child(page))
        .a11y_hidden()
}

fn playing(app: &App, look: &Look) -> Vec<El> {
    let choose =
        || button("Choose…", ButtonVariant::Neutral, look, App::ask_for_lumen).key("choose-lumen");
    let version = text(lumen::engine::VERSION).font(BODY).color(look.muted);
    let is_part = "Included with Lumen Studio.";
    let other = match &app.settings.lumen {
        Some(lumen) => {
            let back = button("Use Built-in", ButtonVariant::Neutral, look, |app, _| {
                app.choose_lumen(None);
            });
            place("Custom Lumen executable", Some(lumen), look, vec![back, choose()])
        }
        None => {
            let more = "For developing Lumen itself.";
            setting("Custom Lumen executable", more, look, choose())
        }
    };
    let opens = "Show output when the game prints";
    let output = switch(opens, app.wants_output, look, |app| {
        app.wants_output = !app.wants_output;
    });
    let more = "Errors always show the output.";
    let tab = "Play in a tab";
    let in_tab = switch(tab, app.settings.plays_in_tab, look, |app| {
        app.settings.plays_in_tab = !app.settings.plays_in_tab;
    });
    let about = "Runs the game inside the editor instead of in its own window.";
    vec![
        look.group([setting(tab, about, look, in_tab)]),
        part("Output", look, look.group([setting(opens, more, look, output)])),
        part("Lumen", look, look.group([setting("Version", is_part, look, version), other])),
    ]
}

fn keyboard(look: &Look) -> Vec<El> {
    use Command::*;
    let groups: [(&str, &[Command]); 4] = [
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
    ];
    let group = |(name, commands): (&str, &[Command])| -> El {
        let entry = |command: &Command| {
            row()
                .w_full()
                .h(36.0)
                .px(14.0)
                .gap(10.0)
                .items_center()
                .child(icon(command.icon(), 15.0).color(look.soft).a11y_hidden())
                .child(text(command.title().trim_end_matches('…')).font(BODY).color(look.ink))
                .child(el().grow(1.0))
                .children(command.keys().map(|keys| look.key_in(&keys, look.soft)))
        };
        part(name, look, look.group(commands.iter().map(entry)))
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
    let other = [
        ("Play or Pause Sound", "Space"),
        ("Seek", "← →"),
        ("Zoom Image", "+ −"),
        ("Zoom to Fit", "0"),
    ];
    parts.push(part(
        "Images and Sounds",
        look,
        look.group(other.map(|(name, keys)| {
            row()
                .w_full()
                .h(36.0)
                .px(14.0)
                .items_center()
                .child(text(name).font(BODY).color(look.ink))
                .child(el().grow(1.0))
                .child(look.key_in(keys, look.soft))
        })),
    ));
    parts
}

fn about(look: &Look) -> Vec<El> {
    let version = |name, version: &str| {
        setting(name, "", look, text(version).font(BODY).color(look.muted).selectable(true))
    };
    let link = |name: &'static str, url: &'static str| {
        let arrow = icon(&icons::OPEN_OUTSIDE, 14.0).color(look.faint).a11y_hidden();
        setting(name, "", look, arrow)
            .role("link")
            .label(name)
            .focusable(true)
            .hover(look.hover)
            .on_press(move |app: &mut App, tx: &mut Tx| app.follow(url, tx))
    };
    let words = "The editor for games made with Lumen.";
    vec![
        look.hero(&icons::LOGO, ORANGE, "Lumen Studio", words),
        look.group([
            version("Editor", env!("CARGO_PKG_VERSION")),
            version("Engine", lumen::engine::VERSION),
        ]),
        look.group([
            link("Source code", SOURCE),
            link("Ghost language", GHOST),
            link("Report an issue", ISSUES),
        ]),
    ]
}
