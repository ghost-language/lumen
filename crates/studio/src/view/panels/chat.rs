//! The chat with a language model. What is said is in `chat/talk.rs`, and what a message is
//! written in is in `chat/writing.rs`.

mod models;
mod talk;
mod writing;

use rune::{El, Key, KeyEvent, PointerPress, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, Dialog, Menu, MenuItem, Placement, ScrollBar, TextInput, context_menu,
};
use studio_chat::{Listed, MAKERS, Maker};

use super::Inside;
use crate::app::App;
use crate::chatting::{Menu as Shown, STORE};
use crate::commands::Command;
use crate::icons;
use crate::parts::line;
use crate::theme::*;
pub use talk::counts;

/// How far what is in the panel is from its edge.
const IN: f32 = 12.0;

pub fn chat(app: &App, look: &Look, layer: &mut Vec<El>) -> Inside {
    let chat = &app.chatting;
    let list = |app: &mut App, _: &mut Tx| {
        app.chatting.has_list = !app.chatting.has_list;
        app.chatting.renaming = None;
    };
    let name = if chat.has_list { "Back to Chat" } else { "Chats" };
    let mut chats = look.icon_button("chats", &icons::CHATS, name, list);
    if chat.has_news() {
        let dot = el().size(6.0, 6.0).radius(3.0).fill(look.blue.ink);
        chats = chats.child(dot.pin(None, Some(4.0), Some(4.0), None));
    }
    let buttons =
        vec![look.command_button("new-chat", Command::NewChat, app), chats, more(app, look, layer)];
    let body = if chat.has_list {
        all(app, look, layer)
    } else if chat.choices.added.is_empty() && chat.talk().is_none() {
        makers(app, look)
    } else {
        col()
            .key("chat")
            .w_full()
            .h_full()
            .child(talk::talk(app, look, layer))
            .child(writing::writing(app, look, layer))
    };
    Inside { buttons, wide: 28.0 * 3.0 + 6.0, body }
}

fn more(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let chat = &app.chatting;
    let toggle = |app: &mut App, _: &mut Tx| {
        let menu = &mut app.chatting.menu;
        *menu = if *menu == Some(Shown::More) { None } else { Some(Shown::More) };
    };
    let button = look.icon_button("more-chat", &icons::MORE, "More Actions", toggle);
    if chat.menu != Some(Shown::More) {
        return button;
    }
    let id = chat.talk().map(|it| it.id().to_owned());
    let is_idle = chat.talk().is_some_and(|it| it.running.is_none());
    let delete = id.clone();
    Menu::new("more-chat-menu")
        .label("More Actions")
        .trigger(button)
        .placement(Placement::BottomEnd)
        .open(true)
        .on_close(|app: &mut App| app.chatting.menu = None)
        .item(Command::ChatChanges.item(app))
        .item(
            MenuItem::new("Compact Chat")
                .disabled(!is_idle)
                .on_select(|app: &mut App| app.shorten_chat()),
        )
        .separator()
        .item(Command::ManageModels.item(app))
        .separator()
        .item(MenuItem::new("Delete Chat…").danger(true).disabled(id.is_none()).on_select(
            move |app: &mut App| {
                if let Some(id) = &delete {
                    app.ask_to_delete_chat(id);
                }
            },
        ))
        .build(&look.kit, layer)
}

/// Asks whether a chat may go.
pub fn deleting(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(id) = &app.chatting.deleting else { return };
    let name = app.chatting.listed.iter().find(|it| it.id == *id).map(|it| &*it.title);
    let title = match name {
        Some(name) => format!("Do you want to delete \"{name}\"?"),
        None => "Do you want to delete this chat?".to_owned(),
    };
    let button = |name: &'static str, variant, is_sure| {
        Button::new(name)
            .variant(variant)
            .on_press(move |app: &mut App| app.answer_deleting(is_sure))
            .build(&look.kit)
            .key(name)
    };
    let foot = row()
        .w_full()
        .gap(8.0)
        .child(el().grow(1.0))
        .child(button("Cancel", ButtonVariant::Neutral, false))
        .child(button("Delete", ButtonVariant::Danger, true));
    let about = "You can't undo this. Your game's files stay as they are.";
    let inside = col().w_full().px(20.0).pt(26.0).pb(18.0).gap(22.0);
    Dialog::new("deleting-chat", title.clone())
        .open(true)
        .header(false)
        .fit()
        .width(400.0)
        .on_close(|app: &mut App| app.answer_deleting(false))
        .child(inside.child(look.hero(&icons::CHAT, PURPLE, &title, about)).child(foot))
        .build(&look.kit, layer);
}

/// Who can be talked to, before somebody was added.
fn makers(app: &App, look: &Look) -> El {
    let head = col()
        .w_full()
        .items_center()
        .gap(4.0)
        .pb(6.0)
        .child(look.solid(&icons::CHAT, PURPLE, 44.0))
        .child(text("Chat").font(HERO).color(look.ink).mt(10.0))
        .child(
            text("Ask about your game, or have a model write code, find bugs and play it.")
                .font(BODY)
                .color(look.muted)
                .align(rune::Align::Center)
                .wrap()
                .max_w(270.0),
        );
    let rows = MAKERS.iter().map(|it| maker(it, app, look));
    let foot = text(format!("Keys are stored in {STORE}. Messages go straight to the provider."))
        .font(SMALL)
        .color(look.muted)
        .align(rune::Align::Center)
        .wrap()
        .w_full();
    let inside = col()
        .w_full()
        .px(IN)
        .pt(26.0)
        .pb(16.0)
        .gap(14.0)
        .child(head)
        .child(look.group(rows))
        .child(foot);
    col()
        .key("makers")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(inside)
        .scroll_bar_styled(look.bar())
}

/// A row that adds one of them.
pub fn maker(it: &'static Maker, app: &App, look: &Look) -> El {
    let is_found = it.id == studio_chat::claude::ID && app.chatting.has_claude == Some(true);
    let found = || text("Installed").font(SMALL).color(look.green.ink);
    row()
        .key(it.id)
        .role("button")
        .focusable(true)
        .label(format!("Add {}", it.name))
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .items_center()
        .hover(look.hover)
        .on_press(move |app: &mut App, tx: &mut Tx| app.begin_adding(it, tx))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    row()
                        .gap(7.0)
                        .items_center()
                        .child(text(it.name).font(TITLE).color(look.ink))
                        .children(is_found.then(found)),
                )
                .child(text(it.about).font(SMALL).color(look.muted).wrap().w_full()),
        )
        .child(icon(&icons::CHEVRON_RIGHT, 14.0).color(look.muted).a11y_hidden())
}

/// How long ago something was, in the words of a list.
fn since(changed: u64, now: u64) -> &'static str {
    match now.saturating_sub(changed) / 86_400 {
        0 => "Last 24 Hours",
        1..7 => "Last 7 Days",
        7..30 => "Last 30 Days",
        _ => "Older",
    }
}

/// All conversations about this game.
fn all(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let list = col().key("all-chats").w_full().h_full().scroll(ScrollSpec::default());
    if app.chatting.listed.is_empty() {
        let empty = look.empty(&icons::CHATS, "No Chats", "Chats about this game appear here.");
        return list
            .child(col().w_full().pt(48.0).items_center().child(empty))
            .scroll_bar_styled(look.bar());
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |it| it.as_secs());
    let mut rows = Vec::new();
    let mut last = "";
    for it in &app.chatting.listed {
        let group = since(it.changed, now);
        if group != last {
            last = group;
            rows.push(text(group).font(HEADING).color(look.soft).px(8.0).pt(10.0).pb(4.0));
        }
        rows.push(listed(app, it, look, layer));
    }
    list.child(col().w_full().px(6.0).pb(8.0).children(rows)).scroll_bar_styled(look.bar())
}

fn listed(app: &App, it: &Listed, look: &Look, layer: &mut Vec<El>) -> El {
    let chat = &app.chatting;
    let row = row().key(it.id.clone()).w_full().h(28.0).px(8.0).gap(8.0).items_center();
    if let Some((_, edit)) = chat.renaming.as_ref().filter(|now| now.0 == it.id) {
        let input = TextInput::new(edit)
            .label("Chat name")
            .text_style(BODY)
            .height(24.0)
            .width(None)
            .on_edit(|app: &mut App| match &mut app.chatting.renaming {
                Some((_, edit)) => edit,
                None => &mut app.chatting.sought,
            })
            .on_key_preview(|app: &mut App, key: &KeyEvent, _| {
                match key.key {
                    Key::Enter => app.rename_chat(),
                    Key::Escape => app.chatting.renaming = None,
                    _ => return false,
                }
                true
            })
            .build(&look.kit)
            .key("chat-title");
        return row.child(input);
    }
    let talk = chat.talk_of(&it.id);
    let state = match talk {
        Some(talk) if talk.running.as_ref().is_some_and(|it| it.leave.is_some()) => {
            Some(icon(&icons::PROBLEM, 13.0).color(look.amber.ink).label("Needs your permission"))
        }
        Some(talk) if talk.running.is_some() => Some(talk::dots(look).label("Working")),
        Some(talk) if talk.is_new => {
            Some(el().size(6.0, 6.0).radius(3.0).fill(look.blue.ink).label("New"))
        }
        _ => None,
    };
    let (open, rename, delete) = (it.id.clone(), it.id.clone(), it.id.clone());
    let asked = it.id.clone();
    let is_shown = chat.talk().is_some_and(|now| now.id() == it.id);
    let rename = look.icon_button("rename-chat", &icons::PENCIL, "Rename", move |app, tx| {
        app.begin_renaming_chat(&rename, tx);
    });
    let rename = rename.label(format!("Rename {}", it.title));
    let delete = look.icon_button("delete-chat", &icons::DELETE, "Delete", move |app, _| {
        app.ask_to_delete_chat(&delete);
    });
    let delete = delete.label(format!("Delete {}", it.title));
    let row = row
        .role("button")
        .focusable(true)
        .label(it.title.clone())
        .a11y_selected(is_shown)
        .radius(ROUND)
        .fill(if is_shown { look.select } else { rune::Color::TRANSPARENT })
        .hover(look.hover)
        .hover_group_pointer()
        .on_press(move |app: &mut App, tx: &mut Tx| app.open_chat(&open, tx))
        .child(rune::row().grow(1.0).w(0.0).child(line(&it.title, BODY, look.ink)))
        .children(state)
        .child(rune::row().group_opacity(0.0, 1.0).child(rename).child(delete))
        .on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            app.chatting.asked = Some((asked.clone(), point));
        });
    let Some((_, point)) = chat.asked.as_ref().filter(|asked| asked.0 == it.id) else { return row };
    let (rename, delete) = (it.id.clone(), it.id.clone());
    context_menu("chat-menu", row, Some(*point))
        .min_width(170.0)
        .on_close(|app: &mut App| app.chatting.asked = None)
        .item(
            MenuItem::new("Rename").icon(&icons::PENCIL).on_select_tx(
                move |app: &mut App, tx: &mut Tx| app.begin_renaming_chat(&rename, tx),
            ),
        )
        .separator()
        .item(
            MenuItem::new("Delete…")
                .icon(&icons::DELETE)
                .danger(true)
                .on_select(move |app: &mut App| app.ask_to_delete_chat(&delete)),
        )
        .build(&look.kit, layer)
}
