//! What a message is written in, with the changes that nobody has looked at over it.

use std::path::PathBuf;

use rune::{
    ClipboardContent, El, FileDialogOptions, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row,
    text,
};
use rune_kit::diff::FileDiff;
use rune_kit::{Button, ButtonVariant, Menu, MenuItem, Placement, ScrollBar, TextArea};
use studio_chat::Mode;

use super::talk::{counts, uses_plan};
use super::{IN, models};
use crate::app::App;
use crate::chatting::{Attached, FIELD, Menu as Shown, Offer, path_of};
use crate::icons;
use crate::kinds;
use crate::parts::line;
use crate::theme::*;
use crate::view::panels::files::Carried;
use crate::view::tabs::Held;

pub fn writing(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let chat = &app.chatting;
    let offers = app.offers();
    let list = (!offers.is_empty()).then(|| offered(app, &offers, look));
    let changes = chat.talk().filter(|it| !it.changes.is_empty()).map(|it| {
        let is_idle = it.running.is_none();
        changed(app, &it.changes, it.counts(), is_idle, look)
    });
    let editing = chat.editing.is_some().then(|| {
        row()
            .key("editing")
            .w_full()
            .px(11.0)
            .pt(8.0)
            .items_center()
            .child(text("Editing an earlier message").font(SMALL).color(look.muted).grow(1.0))
            .child(look.icon_button("end-editing", &icons::CLOSE, "Cancel Editing", |app, _| {
                app.end_editing_message();
            }))
    });
    let is_busy = chat.is_busy();
    let input = TextArea::new(&chat.typed)
        .label("Message")
        .placeholder(if is_busy { "Add to the task" } else { "Ask anything, # to add context" })
        .plain()
        .auto_grow(2, 12)
        .scroll_bar_styled(look.bar())
        .width(None)
        .on_edit(|app: &mut App| &mut app.chatting.typed)
        .on_change(|app: &mut App, _: &mut Tx| app.chat_typed())
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            let is_v = matches!(&key.key, Key::Text(it) if it.eq_ignore_ascii_case("v"));
            if is_v && key.mods.primary() && !key.mods.shift {
                paste(tx);
                return true;
            }
            app.on_chat_key(key, tx)
        })
        .build(&look.kit)
        .key(FIELD);
    let foot = row()
        .w_full()
        .px(6.0)
        .pb(6.0)
        .gap(2.0)
        .items_center()
        .child(add(app, look, layer))
        .child(modes(app, look, layer))
        .child(models::picker(app, look, layer))
        .child(el().grow(1.0))
        .children(fullness(app, look))
        .child(send(app, look));
    let card = look
        .raise(col().w_full(), BLOCK)
        .border(1.0, look.edge)
        .key("composer")
        .accepts_payload(|_: &App, it| it.is::<Held>() || it.is::<Carried>())
        .on_payload_drop_as(|app: &mut App, held: &Held, _, tx: &mut Tx| {
            app.add_to_chat(std::slice::from_ref(&held.0), tx);
        })
        .on_drop_files(|app: &mut App, paths: &[PathBuf], tx: &mut Tx| {
            app.attach_files(paths);
            app.write_to_chat(tx);
        })
        .children(editing)
        .children(attached(app, look))
        .child(el().w_full().px(4.0).child(input))
        .child(foot);
    let card = if changes.is_some() { card.mt(-BLOCK) } else { card };
    let plan = uses_plan(app).then(|| {
        let said = text("Using ChatGPT plan").font(SMALL).color(look.muted);
        row().key("plan").w_full().justify_center().child(said)
    });
    col()
        .key("writing")
        .w_full()
        .px(IN - 2.0)
        .pb(10.0)
        .gap(6.0)
        .children(list)
        .child(col().w_full().children(changes).child(card))
        .children(plan)
}

/// Takes a picture that was copied, or what the clipboard has as text.
fn paste(tx: &mut Tx) {
    tx.read_clipboard(|app: &mut App, content: &ClipboardContent, _: &mut Tx| {
        let text = Some(content.text()).filter(|it| !it.is_empty());
        match (text, content.image()) {
            (None, Some(image)) if app.paste_to_chat(image.png()) => {}
            (Some(text), _) => {
                app.chatting.typed.insert(text);
                app.chat_typed();
            }
            _ => {}
        }
    });
}

/// A button with a word on it that opens a list.
pub fn choice(name: &str, is_open: bool, look: &Look) -> El {
    row()
        .role("button")
        .focusable(true)
        .h(26.0)
        .px(7.0)
        .gap(5.0)
        .items_center()
        .radius(ROUND)
        .expanded(is_open)
        .fill(if is_open { look.select } else { rune::Color::TRANSPARENT })
        .hover(look.hover)
        .child(line(name, SMALL, look.soft))
}

fn open(which: Shown) -> impl Fn(&mut App, &mut Tx) + 'static {
    move |app, _| app.chatting.menu = Some(which)
}

/// Sends what is typed, or stops what is answered if nothing is.
fn send(app: &App, look: &Look) -> El {
    let chat = &app.chatting;
    let can_send = chat.can_send();
    let stops = chat.is_busy() && !can_send;
    let (image, name, keys) = if stops {
        (&icons::STOP, "Stop", "Escape")
    } else if chat.is_busy() {
        (&icons::UP, "Add to the Task", "Enter")
    } else {
        (&icons::UP, "Send", "Enter")
    };
    let is_on = stops || can_send;
    let (fill, color) = if is_on { (look.ink, look.page) } else { (look.select, look.faint) };
    let inside = icon(image, if stops { 10.0 } else { 14.0 }).color(color);
    row()
        .key("send")
        .role("button")
        .focusable(true)
        .label(name)
        .help(name)
        .help_keys([keys])
        .size(26.0, 26.0)
        .radius(13.0)
        .center()
        .fill(fill)
        .disabled(!is_on)
        .child(if stops { inside.fill(color).radius(2.0) } else { inside })
        .on_press(
            move |app: &mut App, tx: &mut Tx| {
                if stops { app.stop_chat() } else { app.send_chat(tx) }
            },
        )
}

/// How full the conversation is, once that matters.
fn fullness(app: &App, look: &Look) -> Option<El> {
    let chat = &app.chatting;
    let full = chat.talk()?.full(chat.choices.model(chat.chosen())?.1)?;
    let color = match full {
        ..50 => return None,
        50..80 => look.muted,
        _ => look.amber.ink,
    };
    let help = "Context used. Type /compact to free up space.";
    Some(text(format!("{full}%")).font(SMALL).color(color).px(5.0).help(help))
}

fn modes(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let chat = &app.chatting;
    let is_open = chat.menu == Some(Shown::Mode);
    let mode = chat.choices.mode;
    let button = choice(mode.title(), is_open, look)
        .key("mode")
        .label(format!("Mode: {}", mode.title()))
        .help("Choose Mode")
        .child(icon(&icons::CHEVRON_DOWN, 11.0).color(look.muted).a11y_hidden())
        .on_press(open(Shown::Mode));
    if !is_open {
        return button;
    }
    let mut menu = Menu::new("modes")
        .label("Mode")
        .trigger(button)
        .placement(Placement::TopStart)
        .min_width(230.0)
        .open(true)
        .on_close(|app: &mut App| app.chatting.menu = None);
    for it in Mode::ALL {
        let about = match it {
            Mode::Agent => "Edit files and play the game",
            Mode::Plan => "Research and write a plan",
            Mode::Ask => "Answer questions",
        };
        let item = MenuItem::new(it.title()).description(about).radio(true).checked(it == mode);
        menu = menu.item(item.on_select(move |app: &mut App| {
            app.chatting.menu = None;
            app.choose_mode(it);
        }));
    }
    menu.build(&look.kit, layer)
}

/// What can go with a message.
fn add(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let button = look.icon_button("add-context", &icons::PLUS, "Add Context", open(Shown::Add));
    if app.chatting.menu != Some(Shown::Add) {
        return button;
    }
    let files = |tx: &mut Tx, title: &str, are_images: bool| {
        let options = FileDialogOptions { title: title.to_owned(), ..FileDialogOptions::default() };
        let options = if are_images {
            options.filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
        } else {
            options
        };
        tx.open_files(options, |app: &mut App, answer, tx: &mut Tx| {
            if let Ok(Some(paths)) = answer {
                app.attach_files(&paths);
            }
            app.write_to_chat(tx);
        });
    };
    let item = |name: &str, image| MenuItem::new(name).icon(image);
    Menu::new("context-menu")
        .label("Add Context")
        .trigger(button)
        .placement(Placement::TopStart)
        .open(true)
        .on_close(|app: &mut App| app.chatting.menu = None)
        .item(item("File…", &icons::FILE).on_select_tx(move |app: &mut App, tx| {
            app.chatting.menu = None;
            files(tx, "Add Files", false);
        }))
        .item(item("Image…", &icons::PICTURE).on_select_tx(move |app: &mut App, tx| {
            app.chatting.menu = None;
            files(tx, "Add Images", true);
        }))
        .separator()
        .item(
            item("Selection", &icons::WITHIN)
                .disabled(app.selected_lines().is_none())
                .on_select_tx(|app: &mut App, tx| {
                    app.chatting.menu = None;
                    app.add_selection_to_chat(tx);
                }),
        )
        .item(item("Problems", &icons::PROBLEM).disabled(app.problems.is_empty()).on_select(
            |app: &mut App| {
                app.chatting.menu = None;
                app.attach(Attached::Problems);
            },
        ))
        .build(&look.kit, layer)
}

/// What goes with the message. The file that is open does by itself, until somebody says no.
fn attached(app: &App, look: &Look) -> Option<El> {
    let chat = &app.chatting;
    let mut chips = Vec::new();
    let mark = |image| icon(image, 12.0).color(look.muted).a11y_hidden();
    if let Some(open) = app.open_for_chat() {
        let is_out = chat.leaves_open_out;
        let color = if is_out { look.muted } else { look.soft };
        let name = open.name();
        let (image, help) = if is_out {
            (mark(&icons::EYE_OFF), "Not included. Click to include the open file.")
        } else {
            (kinds::at(app, &open.path).drawn(12.0, look), "Open file. Click to leave it out.")
        };
        chips.push(
            chip(image, &name, color, look)
                .key("open-file")
                .role("switch")
                .focusable(true)
                .label(format!("Open file: {name}"))
                .checked(!is_out)
                .help(help)
                .hover(look.hover)
                .on_press(|app: &mut App| {
                    app.chatting.leaves_open_out = !app.chatting.leaves_open_out;
                }),
        );
    }
    for (at, it) in chat.attached.iter().enumerate() {
        let image = match it {
            Attached::File(path) | Attached::Lines { path, .. } => {
                kinds::at(app, path).drawn(12.0, look)
            }
            Attached::Problems | Attached::Report(_) => mark(&icons::PROBLEM),
            Attached::Picture(..) => mark(&icons::PICTURE),
        };
        let name = it.name();
        let remove = row()
            .key("remove")
            .role("button")
            .focusable(true)
            .label(format!("Remove {name}"))
            .help("Remove")
            .size(20.0, 20.0)
            .center()
            .radius(4.0)
            .hover(look.select)
            .child(icon(&icons::CLOSE, 10.0).color(look.muted))
            .on_press(move |app: &mut App| {
                if at < app.chatting.attached.len() {
                    app.chatting.attached.remove(at);
                }
            });
        chips.push(chip(image, &name, look.soft, look).key(format!("with {at}")).child(remove));
    }
    let is_any = !chips.is_empty();
    let row = row().key("attached").w_full().px(8.0).pt(8.0).flex_wrap().gap(5.0);
    is_any.then(|| row.children(chips))
}

fn chip(image: El, name: &str, color: rune::Color, look: &Look) -> El {
    row()
        .h(22.0)
        .px(6.0)
        .gap(5.0)
        .items_center()
        .max_w(220.0)
        .radius(ROUND)
        .border(1.0, look.line)
        .child(image)
        .child(line(name, SMALL, color))
}

/// What is offered for the word that is typed.
fn offered(app: &App, offers: &[Offer], look: &Look) -> El {
    let chosen = app.chatting.offered.min(offers.len() - 1);
    let rows = offers.iter().enumerate().map(|(at, it)| {
        let mark = |image| icon(image, 13.0).color(look.muted).a11y_hidden();
        let image = match it {
            Offer::File(path) => kinds::at(app, path).drawn(13.0, look),
            Offer::Selection => mark(&icons::WITHIN),
            Offer::Problems => mark(&icons::PROBLEM),
            Offer::Clear => mark(&icons::NEW_CHAT),
            Offer::Compact => mark(&icons::FOLD_ALL),
        };
        let is_it = at == chosen;
        let taken = it.clone();
        row()
            .key(format!("offer {at}"))
            .role("option")
            .label(it.name().to_owned())
            .checked(is_it)
            .w_full()
            .h(27.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(ROUND)
            .fill(if is_it { look.select } else { rune::Color::TRANSPARENT })
            .hover(look.hover)
            .child(image)
            .child(text(it.name().to_owned()).font(BODY).color(look.ink))
            .child(row().grow(1.0).w(0.0).child(line(it.about(), SMALL, look.muted)))
            .on_press(move |app: &mut App, tx: &mut Tx| app.take_offer(&taken, tx))
    });
    look.raise(col().w_full().padding(4.0).children(rows), BLOCK)
        .key("offers")
        .role("listbox")
        .label("Suggestions")
        .border(1.0, look.edge)
}

/// The files that were changed, each of which can be kept or put back.
fn changed(
    app: &App,
    changes: &[FileDiff],
    (more, less): (usize, usize),
    is_idle: bool,
    look: &Look,
) -> El {
    let is_open = app.chatting.unfolded.contains(&(usize::MAX, None));
    let name = match changes.len() {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    };
    let button = |name: &'static str, variant, act: fn(&mut App)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).h(24.0).key(name)
    };
    let image = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let title = row()
        .key("changed-title")
        .role("button")
        .focusable(true)
        .label(name.clone())
        .expanded(is_open)
        .grow(1.0)
        .w(0.0)
        .h(26.0)
        .gap(6.0)
        .items_center()
        .child(icon(image, 12.0).color(look.muted).a11y_hidden())
        .child(line(&name, SMALL, look.ink))
        .child(counts(more, less, look))
        .on_press(|app: &mut App| {
            let which = (usize::MAX, None);
            if !app.chatting.unfolded.remove(&which) {
                app.chatting.unfolded.insert(which);
            }
        });
    let review = look.icon_button("review", &icons::CHANGES, "Review Changes", |app, tx| {
        app.show_changes(None, tx);
    });
    let mut head =
        row().w_full().px(8.0).py(4.0).gap(4.0).items_center().child(title).child(review);
    // What is still written can't be put back under the hands of who writes it.
    if is_idle {
        head = head
            .child(button("Undo", ButtonVariant::Ghost, |app| app.undo_changes(None)))
            .child(button("Keep", ButtonVariant::Contrast, |app| app.keep_changes(None)));
    }
    let rows = changes.iter().map(|it| file(app, it, is_idle, look));
    let rows = is_open.then(|| {
        col()
            .key("changed-files")
            .w_full()
            .max_h(160.0)
            .px(4.0)
            .pb(4.0)
            .scroll(ScrollSpec::default())
            .children(rows)
            .scroll_bar_styled(look.bar())
    });
    // It is behind the card that is written in, and looks out over it.
    col().key("changed").role("region").label("Changed files").w_full().px(8.0).child(
        col()
            .w_full()
            .radius(BLOCK)
            .fill(look.hover)
            .border(1.0, look.line)
            .pb(BLOCK)
            .child(head)
            .children(rows),
    )
}

fn file(app: &App, it: &FileDiff, is_idle: bool, look: &Look) -> El {
    let path = path_of(it).to_owned();
    let (undo, keep, shown) = (path.clone(), path.clone(), path.clone());
    let acts = row()
        .child(
            look.icon_button("undo-file", &icons::UNDO, "Undo", move |app, _| {
                app.undo_changes(Some(&undo));
            })
            .label(format!("Undo {path}")),
        )
        .child(
            look.icon_button("keep-file", &icons::CHECK, "Keep", move |app, _| {
                app.keep_changes(Some(&keep));
            })
            .label(format!("Keep {path}")),
        );
    row()
        .key(path.clone())
        .role("button")
        .focusable(true)
        .label(path.clone())
        .w_full()
        .h(26.0)
        .pl(8.0)
        .pr(2.0)
        .gap(7.0)
        .items_center()
        .radius(ROUND)
        .hover(look.hover)
        .hover_group_pointer()
        .on_press(move |app: &mut App, tx: &mut Tx| app.show_changes(Some(&shown), tx))
        .child(kinds::at(app, &path).drawn(13.0, look))
        .child(row().shrink().min_w(0.0).child(line(&path, SMALL, look.ink)))
        .child(counts(it.additions(), it.deletions(), look))
        .child(el().grow(1.0))
        .children(is_idle.then(|| acts.group_opacity(0.0, 1.0)))
}
