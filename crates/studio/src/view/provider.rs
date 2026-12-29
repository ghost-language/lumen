//! What adds a provider to the chat: a key, an address, or signing in.

use rune::{El, Key, KeyEvent, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Loader, SegmentedControl, TextInput};
use studio_chat::{Opened, Speaks};

use crate::app::App;
use crate::chatting::{Adding, FIRST};
use crate::icons;
use crate::parts::told;
use crate::theme::*;

/// Where one gets Claude Code.
const CLAUDE_CODE: &str = "https://claude.com/claude-code";

pub fn provider(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(adding) = &app.chatting.adding else { return };
    let maker = adding.maker;
    let title = match &adding.of {
        Some(it) => format!("Edit {}", it.provider.name),
        None => format!("Add {}", maker.name),
    };
    let body = col()
        .w_full()
        .gap(18.0)
        .child(look.hero(&icons::CHAT, PURPLE, &title, maker.about))
        .children(signs_in(adding, look))
        .children(fields(adding, look));
    let body = look.asking(body, foot(adding, look));
    Dialog::new("provider", title)
        .open(true)
        .header(false)
        .fit()
        .width(if maker.id == "custom" { 572.0 } else { 460.0 })
        .on_close_tx(|app: &mut App, tx| app.end_adding(tx))
        .child(body)
        .build(&look.kit, layer);
}

/// The button that opens the browser, for the ones that have a page for that.
fn signs_in(adding: &Adding, look: &Look) -> Option<El> {
    let site = adding.maker.site?;
    let is_waiting = adding.busy.as_ref().is_some_and(|it| it.is_signing_in);
    let button = Button::new(site.title())
        .variant(ButtonVariant::Contrast)
        .on_press(|app: &mut App, tx: &mut Tx| app.sign_in(tx))
        .build(&look.kit)
        .key("sign-in")
        .w_full()
        .disabled(adding.busy.is_some());
    let rule = || el().grow(1.0).h(1.0).fill(look.line);
    let under = if is_waiting {
        row()
            .key("waiting")
            .role("status")
            .w_full()
            .gap(8.0)
            .justify_center()
            .items_center()
            .child(Loader::new().size(13.0).color(look.muted).build(&look.kit))
            .child(text("Finish signing in in your browser").font(SMALL).color(look.muted))
    } else {
        row()
            .key("or")
            .w_full()
            .gap(10.0)
            .items_center()
            .child(rule())
            .child(text("or use an API key").font(SMALL).color(look.muted))
            .child(rule())
    };
    Some(col().w_full().gap(14.0).child(button).child(under))
}

fn field(
    name: &'static str,
    key: &'static str,
    example: &str,
    it: &TextEdit,
    edit: fn(&mut Adding) -> &mut TextEdit,
    is_secret: bool,
    look: &Look,
) -> El {
    let mut input = TextInput::new(it)
        .label(name)
        .placeholder(example)
        .width(None)
        .on_edit(move |app: &mut App| match &mut app.chatting.adding {
            Some(adding) => edit(adding),
            None => &mut app.typed,
        })
        .on_change(|app: &mut App, _: &mut Tx| {
            if let Some(adding) = &mut app.chatting.adding {
                adding.why = None;
            }
        })
        .on_key_preview(|app: &mut App, key: &KeyEvent, _: &mut Tx| {
            let is_enter = key.key == Key::Enter;
            if is_enter {
                app.add_typed();
            }
            is_enter
        });
    if is_secret {
        input = input.secure();
    }
    entry(name, el().grow(1.0).w(0.0).child(input.build(&look.kit).key(key)), look)
}

fn entry(name: &str, it: El, look: &Look) -> El {
    row()
        .key(name.to_owned())
        .w_full()
        .min_h(48.0)
        .px(14.0)
        .gap(12.0)
        .items_center()
        .child(row().w(72.0).child(text(name.to_owned()).font(BODY).color(look.ink)))
        .child(it)
}

fn fields(adding: &Adding, look: &Look) -> Option<El> {
    let is_custom = adding.maker.id == "custom";
    let mut all = Vec::new();
    // The first one is where typing begins.
    let mut keys = [FIRST, "second", "third"].into_iter();
    let mut key = || keys.next().unwrap_or_default();
    if is_custom {
        all.push(field("Name", key(), "My Server", &adding.name, |it| &mut it.name, false, look));
    }
    if adding.has_url() {
        let example = if is_custom { "http://localhost:1234/v1" } else { adding.maker.url };
        all.push(field("Address", key(), example, &adding.url, |it| &mut it.url, false, look));
    }
    if is_custom {
        let at = Speaks::ALL.iter().position(|it| *it == adding.speaks);
        let names = Speaks::ALL.map(Speaks::title);
        let kinds = SegmentedControl::new(&names, at)
            .key("speaks")
            .label("API type")
            .fit()
            .on_pick(|app: &mut App, at, _| {
                if let Some(adding) = &mut app.chatting.adding {
                    adding.speaks = Speaks::ALL[at];
                }
            })
            .build(&look.kit);
        all.push(entry("API type", kinds, look));
    }
    if adding.is_claude_code() {
        let example = "Found automatically";
        all.push(field("Program", key(), example, &adding.url, |it| &mut it.url, false, look));
    }
    if adding.maker.keys.is_some() {
        let has_one = adding.of.as_ref().is_some_and(|it| it.opened == Opened::Key);
        let example = match (has_one, is_custom) {
            (true, _) => "Unchanged",
            (_, true) => "Optional",
            _ => "Paste your key",
        };
        all.push(field("API key", key(), example, &adding.key, |it| &mut it.key, true, look));
    }
    (!all.is_empty()).then(|| look.group(all))
}

fn foot(adding: &Adding, look: &Look) -> El {
    let page = adding.maker.keys.filter(|it| !it.is_empty()).map(|it| ("Get an API key", it));
    let page = page.or(adding.is_claude_code().then_some(("Get Claude Code", CLAUDE_CODE)));
    let is_looking = adding.busy.as_ref().is_some_and(|it| !it.is_signing_in);
    let said = if let Some(why) = &adding.why {
        text(told(why)).font(SMALL).color(look.red.ink).wrap().w_full().role("alert").key("why")
    } else if is_looking {
        row()
            .key("looking")
            .role("status")
            .gap(8.0)
            .items_center()
            .child(Loader::new().size(13.0).color(look.muted).build(&look.kit))
            .child(text("Connecting…").font(SMALL).color(look.muted))
    } else if let Some((name, page)) = page {
        text(name)
            .font(SMALL)
            .color(look.blue.ink)
            .key("get-key")
            .role("link")
            .focusable(true)
            .cursor(rune::Cursor::Pointer)
            .on_press(move |app: &mut App, tx: &mut Tx| app.follow_from_chat(page, tx))
    } else {
        el()
    };
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(said))
        .child(
            Button::new("Cancel")
                .variant(ButtonVariant::Neutral)
                .on_press(|app: &mut App, tx: &mut Tx| app.end_adding(tx))
                .build(&look.kit)
                .key("Cancel"),
        )
        .child(
            Button::new(if adding.of.is_some() { "Save" } else { "Add" })
                .variant(ButtonVariant::Contrast)
                .on_press(|app: &mut App| app.add_typed())
                .build(&look.kit)
                .key("Add")
                .disabled(!adding.can())
                .default_button(),
        )
}
