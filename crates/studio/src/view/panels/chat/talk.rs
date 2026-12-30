//! What was said in a chat, and what a model did.

use std::sync::Arc;

use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Loader, Markdown, Menu, MenuItem, Placement, ScrollBar};
use studio_chat::{Call, Kind, Mode};

use super::IN;
use crate::app::App;
use crate::chatting::blocks::{Block, Drawn, Step};
use crate::chatting::{HowLong, Menu as Shown, Running, TALK, Talk};
use crate::icons;
use crate::parts::line;
use crate::theme::*;
use crate::view::document::{example, small, style};

/// Where somebody sees how much of their plan is left.
const USAGE: &str = "https://chatgpt.com/#settings";

pub fn talk(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let area = col()
        .key(TALK)
        .role("log")
        .label("Messages")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::stick_bottom());
    let Some(talk) = app.chatting.talk() else {
        return area.child(beginning(app, look)).scroll_bar_styled(look.bar());
    };
    let last = talk.blocks.len().wrapping_sub(1);
    let mut parts: Vec<El> = Vec::new();
    for (at, it) in talk.blocks.iter().enumerate() {
        // The steps that are done now go on with the last ones.
        let goes_on = talk.running.as_ref().filter(|_| at == last);
        parts.push(block(app, talk, at, it, goes_on, look));
    }
    if let Some(running) = &talk.running {
        if !matches!(talk.blocks.last(), Some(Block::Steps(_))) && !running.steps.is_empty() {
            let rows = running.steps.iter().enumerate();
            let rows = rows.map(|(more, it)| step(app, talk.blocks.len(), more, it, look));
            parts.push(col().key("steps-now").w_full().children(rows));
        }
        parts.extend(answering(app, running, look, layer));
    }
    if let Some(why) = &talk.trouble {
        parts.push(trouble(app, why, look));
    } else if talk.is_cut {
        let go_on = Button::new("Continue")
            .variant(ButtonVariant::Neutral)
            .on_press(|app: &mut App| app.go_on_with_chat())
            .build(&look.kit);
        let said = text("The answer was cut off.").font(SMALL).color(look.muted);
        parts.push(row().key("cut").gap(10.0).items_center().child(said).child(go_on));
    }
    area.child(
        col().key(talk.id().to_owned()).w_full().px(IN).pt(10.0).pb(14.0).gap(12.0).children(parts),
    )
    .scroll_bar_styled(look.bar())
}

/// What is there before anything is said.
fn beginning(app: &App, look: &Look) -> El {
    let ideas = match app.chatting.choices.mode {
        Mode::Agent => {
            ["Add a title screen", "Find and fix the problems", "Play it and tell me what's off"]
        }
        Mode::Plan => ["Plan a save system", "Plan a second level", "Plan controller support"],
        Mode::Ask => {
            ["How does this game work?", "Explain the open file", "What could be simpler?"]
        }
    };
    let about = match app.chatting.choices.mode {
        Mode::Agent => "Edits files and plays your game. You review every change.",
        Mode::Plan => "Reads your game and writes a plan. Changes nothing.",
        Mode::Ask => "Answers questions about your game. Changes nothing.",
    };
    let chip = |idea: &'static str| {
        row()
            .key(idea)
            .role("button")
            .focusable(true)
            .label(idea)
            .h(28.0)
            .px(12.0)
            .items_center()
            .radius(14.0)
            .border(1.0, look.line)
            .hover(look.hover)
            .child(text(idea).font(SMALL).color(look.soft))
            .on_press(move |app: &mut App, tx: &mut Tx| {
                app.chatting.typed = rune::TextEdit::new(idea);
                app.chatting.typed.set_selection(idea.len(), idea.len());
                app.write_to_chat(tx);
            })
    };
    let title = match app.chatting.choices.mode {
        Mode::Agent => "Build with Agent",
        Mode::Plan => "Plan a Change",
        Mode::Ask => "Ask About Your Game",
    };
    let plan = app.chatting.has_plan.then(|| {
        let got_it = Button::new("Got It")
            .variant(ButtonVariant::Neutral)
            .on_press(|app: &mut App| app.chatting.has_plan = false)
            .build(&look.kit);
        note(look)
            .mt(20.0)
            .child(text("You're using your ChatGPT plan").font(TITLE).color(look.ink))
            .child(
                text("Messages here count toward the limits of your plan.")
                    .font(SMALL)
                    .color(look.muted)
                    .wrap()
                    .w_full(),
            )
            .child(row().pt(4.0).child(got_it))
    });
    col()
        .key("beginning")
        .w_full()
        .px(IN)
        .pt(56.0)
        .pb(16.0)
        .items_center()
        .child(look.empty(&icons::CHAT, title, about))
        .child(col().mt(20.0).gap(7.0).items_center().children(ideas.map(chip)))
        .children(plan.filter(|_| uses_plan(app)))
        .child(
            text("Answers can be wrong. Check what matters.")
                .font(SMALL)
                .color(look.muted)
                .align(rune::Align::Center)
                .wrap()
                .mt(24.0),
        )
}

/// Whether what is said now is paid for by a plan of ChatGPT.
pub fn uses_plan(app: &App) -> bool {
    let chat = &app.chatting;
    chat.choices.model(chat.chosen()).is_some_and(|(added, _)| {
        added.provider.maker == "openai" && matches!(added.opened, studio_chat::Opened::Account(_))
    })
}

/// A card with something to say.
fn note(look: &Look) -> El {
    col().w_full().padding(12.0).gap(4.0).radius(BLOCK).border(1.0, look.line).fill(look.raised)
}

fn block(
    app: &App,
    talk: &Talk,
    at: usize,
    it: &Block,
    goes_on: Option<&Running>,
    look: &Look,
) -> El {
    let key = format!("block {at}");
    match it {
        Block::Said { at, text: words, attached, pictures } => {
            said(app, talk, *at, words, attached, look)
                .children(row_of(pictures.iter().map(|it| thumb(it, 72.0, look)).collect()))
                .key(key)
        }
        Block::Text(words) => words_of(words, app, look).key(key),
        Block::Steps(all) => steps(app, at, all, goes_on, look).key(key),
        Block::Picture(it) => thumb(it, 220.0, look).key(key),
        Block::Shortened => row()
            .key(key)
            .w_full()
            .gap(10.0)
            .items_center()
            .child(el().grow(1.0).h(1.0).fill(look.line))
            .child(text("Chat compacted").font(SMALL).color(look.muted))
            .child(el().grow(1.0).h(1.0).fill(look.line)),
    }
}

fn row_of(all: Vec<El>) -> Option<El> {
    (!all.is_empty()).then(|| row().w_full().flex_wrap().gap(6.0).children(all))
}

/// A picture that is at most so wide.
fn thumb(it: &Drawn, most: f32, look: &Look) -> El {
    let [across, down] = it.size;
    let scale = (most / across.max(1.0)).min(most / down.max(1.0)).min(1.0);
    el().role("image")
        .label("Image")
        .size(across * scale, down * scale)
        .radius(ROUND)
        .clip_rounded(ROUND)
        .border(1.0, look.edge)
        .pixels(&it.pixels)
}

/// Something that was said by who sits here.
fn said(app: &App, talk: &Talk, at: usize, words: &str, attached: &[String], look: &Look) -> El {
    let is_edited = app.chatting.editing == Some(at);
    let chips = attached.iter().map(|it| {
        text(it.clone())
            .font(SMALL)
            .color(look.soft)
            .px(6.0)
            .py(1.0)
            .radius(5.0)
            .fill(look.select)
            .max_w(200.0)
    });
    let edit = look.icon_button("edit-message", &icons::PENCIL, "Edit Message", move |app, tx| {
        app.edit_message(at, tx);
    });
    let mut acts = row().child(edit);
    if talk.running.is_none() {
        let name = "Restore Checkpoint";
        let back = look.icon_button("restore", &icons::BACK, name, move |app, tx| {
            app.restore_chat(at, tx);
        });
        acts = row().child(back).child(acts);
    }
    let acts = look.raise(acts, CONTROL).pin(None, Some(5.0), Some(5.0), None);
    let words = text(words.to_owned()).font(BODY).color(look.ink).wrap().w_full().selectable(true);
    col()
        .w_full()
        .role("group")
        .label("You")
        .px(11.0)
        .py(8.0)
        .gap(6.0)
        .radius(BLOCK)
        .fill(look.hover)
        .border(1.0, if is_edited { look.blue.ink } else { look.line })
        .hover_group_pointer()
        .children(row_of(chips.collect()))
        .child(words)
        .child(acts.group_opacity(0.0, 1.0))
}

fn words_of(words: &Arc<str>, app: &App, look: &Look) -> El {
    let markdown = example(Markdown::from_shared(Arc::clone(words)), app, look)
        .key("words")
        .selectable(true)
        .html_as_text(false)
        .on_link_tx(|app: &mut App, link: &str, tx: &mut Tx| app.follow_from_chat(link, tx));
    let style = small(style(look))
        .paragraph_margin(8.0, 8.0)
        .list_margin(8.0, 8.0)
        .code_block_font(CODE)
        .code_block_padding(11.0, 9.0)
        .code_margin(10.0, 10.0);
    el().w_full().child(markdown.render(&style))
}

/// What was done in between. It takes one line once it is over.
fn steps(app: &App, at: usize, all: &[Step], goes_on: Option<&Running>, look: &Look) -> El {
    let rows = |all: &[Step], from: usize| -> Vec<El> {
        all.iter().enumerate().map(|(n, it)| step(app, at, from + n, it, look)).collect()
    };
    let list = col().w_full();
    if let Some(running) = goes_on {
        let now = rows(&running.steps, all.len());
        return list.children(rows(all, 0)).children(now);
    }
    if let [_] = all {
        return list.children(rows(all, 0));
    }
    let is_open = app.chatting.unfolded.contains(&(at, None));
    let count = all.iter().filter(|it| it.is_error).count();
    let name = match count {
        0 => format!("Completed {} steps", all.len()),
        _ => format!("Completed {} steps, {count} failed", all.len()),
    };
    let head = fold(&name, is_open, look).on_press(move |app: &mut App| toggle(app, (at, None)));
    list.child(head).children(is_open.then(|| col().w_full().pl(8.0).children(rows(all, 0))))
}

fn toggle(app: &mut App, which: (usize, Option<usize>)) {
    let unfolded = &mut app.chatting.unfolded;
    if !unfolded.remove(&which) {
        unfolded.insert(which);
    }
}

fn fold(name: &str, is_open: bool, look: &Look) -> El {
    let image = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    row()
        .role("button")
        .focusable(true)
        .label(name.to_owned())
        .expanded(is_open)
        .w_full()
        .h(24.0)
        .gap(6.0)
        .items_center()
        .radius(ROUND)
        .child(icon(image, 12.0).color(look.muted).a11y_hidden())
        .child(text(name.to_owned()).font(SMALL).color(look.muted))
}

/// One thing that was done.
fn step(app: &App, at: usize, number: usize, it: &Step, look: &Look) -> El {
    let which = (at, Some(number));
    let has_more = !it.more.is_empty();
    let is_open = has_more && app.chatting.unfolded.contains(&which);
    let color = if it.is_error { look.red.ink } else { look.muted };
    let mut head = row()
        .w_full()
        .min_h(24.0)
        .gap(7.0)
        .items_center()
        .radius(ROUND)
        .child(icon(it.image, 13.0).color(color).a11y_hidden())
        .child(text(it.done.clone()).font(SMALL).color(color));
    if !it.what.is_empty() {
        let mut what = row().shrink().min_w(0.0).child(line(&it.what, SMALL, look.soft));
        if let Some(path) = it.path.clone() {
            let has_changed = it.counts.is_some();
            what = what
                .key("what")
                .role("link")
                .focusable(true)
                .label(it.what.clone())
                .cursor(rune::Cursor::Pointer);
            what = what.on_press(move |app: &mut App, tx: &mut Tx| {
                let is_open = app.chatting.diff.file_index(&path).is_some();
                if has_changed && is_open {
                    app.show_changes(Some(&path), tx);
                } else {
                    app.open_and_keep(&path);
                }
            });
        }
        head = head.child(what);
    }
    if let Some((more, less)) = it.counts {
        head = head.child(counts(more, less, look));
    }
    if has_more {
        let image = if is_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        head = head
            .role("button")
            .focusable(true)
            .label(format!("{} {}", it.done, it.what).trim_end().to_owned())
            .expanded(is_open)
            .child(icon(image, 12.0).color(look.muted).a11y_hidden())
            .on_press(move |app: &mut App| toggle(app, which));
    }
    let more = is_open.then(|| {
        let words = text(it.more.to_string()).font(SMALL).color(look.soft).wrap().w_full();
        let words = words.wrap_anywhere().selectable(true);
        el().w_full().pl(20.0).pb(6.0).child(
            col()
                .w_full()
                .px(9.0)
                .py(7.0)
                .radius(ROUND)
                .fill(look.hover)
                .max_h(220.0)
                .key("more")
                .scroll(ScrollSpec::default())
                .child(words)
                .scroll_bar_styled(look.bar()),
        )
    });
    col().key(format!("step {number}")).w_full().child(head).children(more)
}

/// How many lines came and went.
pub fn counts(more: usize, less: usize, look: &Look) -> El {
    row()
        .gap(5.0)
        .child(text(format!("+{more}")).font(SMALL).color(look.green.ink))
        .child(text(format!("−{less}")).font(SMALL).color(look.red.ink))
}

/// Something that moves while a model works.
pub fn dots(look: &Look) -> El {
    Loader::new().size(13.0).color(look.muted).build(&look.kit)
}

/// What is written now, and what the model does or waits for.
fn answering(app: &App, running: &Running, look: &Look, layer: &mut Vec<El>) -> Vec<El> {
    let mut parts = Vec::new();
    if !running.text.trim().is_empty() {
        parts.push(words_of(&running.text, app, look).key("answer"));
    }
    if let Some((call, _)) = &running.leave {
        parts.push(leave(app, call, look, layer));
    } else {
        let doing = running.doing.as_deref();
        let doing = doing.or(running.text.trim().is_empty().then_some("Working"));
        // The last lines of what it thinks, as long as nothing else is there.
        let thoughts = running.thoughts.trim();
        let from = thoughts.char_indices().rev().nth(240).map_or(0, |it| it.0);
        let from = thoughts[from..].find(' ').filter(|_| from > 0).map_or(from, |it| from + it + 1);
        let thinks = (!thoughts.is_empty() && doing == Some("Thinking")).then(|| {
            let words = text(thoughts[from..].to_owned()).font(SMALL).color(look.muted).wrap();
            el().w_full().pl(20.0).child(words.w_full())
        });
        if let Some(doing) = doing {
            let now = row()
                .role("status")
                .label(doing.to_owned())
                .w_full()
                .min_h(24.0)
                .gap(7.0)
                .items_center()
                .child(dots(look))
                .child(line(doing, SMALL, look.muted));
            parts.push(col().key("doing").w_full().child(now).children(thinks));
        }
    }
    for (at, it) in running.waiting.iter().enumerate() {
        if let studio_chat::Message::User { text: words, .. } = it {
            let said = text(words.clone()).font(BODY).color(look.soft).wrap().w_full();
            let head = text("Queued").font(SMALL).color(look.muted);
            let it = col().w_full().px(11.0).py(8.0).gap(2.0).radius(BLOCK);
            let it = it.border(1.0, look.line).key(format!("waiting {at}"));
            parts.push(it.child(head).child(said));
        }
    }
    parts
}

/// Something that a model may only do once somebody says so.
/// How high something can be that has to be allowed, before it scrolls.
const MOST_ASKED: f32 = 140.0;

fn leave(app: &App, call: &Call, look: &Look, layer: &mut Vec<El>) -> El {
    let of = |name: &str| call.given.as_ref().ok()?.get(name)?.as_str();
    let path = of("path");
    // What is to be done, word for word.
    let mut exactly = None;
    let mut here = "Allow in This Chat";
    let (title, about, always) = match &*call.name {
        "play_game" => (
            "Play the game?".to_owned(),
            "The model runs your game in the background and looks at it.",
            Some("Always Allow Playing"),
        ),
        "delete_file" => (
            format!("Delete {}?", path.unwrap_or("a file")),
            "You can undo this until you close the app.",
            Some("Always Allow Deleting"),
        ),
        // The others are only asked for by Claude Code.
        "run_command" => {
            exactly = of("command");
            here = "Allow All Commands in This Chat";
            let about = "Changes to files of the game can be undone, but nothing else.";
            ("Run this command?".to_owned(), of("about").unwrap_or(about), None)
        }
        "edit_file" | "write_file" => {
            exactly = path;
            here = "Allow All Such Files in This Chat";
            let about = "It is hidden or outside of the game, so you can't undo this here.";
            ("Change this file?".to_owned(), about, None)
        }
        "read_file" | "list_files" | "search_files" => {
            exactly = path;
            here = "Allow All Such Files in This Chat";
            ("Read outside of the game?".to_owned(), "Claude Code wants to look there.", None)
        }
        "fetch_page" => {
            exactly = of("url");
            here = "Allow All Pages in This Chat";
            ("Open this page?".to_owned(), "Claude Code reads what is on it.", None)
        }
        "search_web" => {
            exactly = of("query");
            ("Search the web?".to_owned(), "Claude Code reads what it finds.", None)
        }
        name => (
            format!("Use {}?", name.replace('_', " ")),
            "This is a tool of your Claude Code.",
            None,
        ),
    };
    let exactly = exactly.map(|it| {
        let words = text(it.to_owned()).font(look.code).color(look.ink).wrap().w_full();
        col()
            .key("exactly")
            .w_full()
            .max_h(MOST_ASKED)
            .mt(4.0)
            .padding(8.0)
            .radius(ROUND)
            .fill(look.block)
            .scroll(ScrollSpec::default())
            .child(words.selectable(true))
            .scroll_bar_styled(look.bar())
    });
    let allow = Button::new("Allow")
        .variant(ButtonVariant::Contrast)
        .on_press(|app: &mut App| app.answer_leave(true, HowLong::Once))
        .build(&look.kit);
    let skip = Button::new("Skip")
        .variant(ButtonVariant::Neutral)
        .on_press(|app: &mut App| app.answer_leave(false, HowLong::Once))
        .build(&look.kit);
    let is_open = app.chatting.menu == Some(Shown::Leave);
    let more = look.icon_button("allow-more", &icons::CHEVRON_DOWN, "More Options", |app, _| {
        app.chatting.menu = Some(Shown::Leave);
    });
    let more = if is_open {
        let item = |name: &str, how: HowLong| {
            MenuItem::new(name).on_select(move |app: &mut App| {
                app.chatting.menu = None;
                app.answer_leave(true, how);
            })
        };
        let menu = Menu::new("allow-menu")
            .label("More Options")
            .trigger(more)
            .placement(Placement::BottomStart)
            .open(true)
            .on_close(|app: &mut App| app.chatting.menu = None)
            .item(item(here, HowLong::Here));
        let menu = match always {
            Some(always) => menu.item(item(always, HowLong::Always)),
            None => menu,
        };
        menu.build(&look.kit, layer)
    } else {
        more
    };
    note(look)
        .key("leave")
        .role("group")
        .label(title.clone())
        .child(text(title).font(TITLE).color(look.ink).wrap().w_full())
        .child(text(about.to_owned()).font(SMALL).color(look.muted).wrap().w_full())
        .children(exactly)
        .child(row().pt(6.0).gap(6.0).items_center().child(skip).child(allow).child(more))
}

/// Why there is no answer, and what helps.
fn trouble(app: &App, why: &studio_chat::Trouble, look: &Look) -> El {
    let again = Button::new("Try Again")
        .variant(ButtonVariant::Neutral)
        .on_press(|app: &mut App| app.go_on_with_chat())
        .build(&look.kit)
        .key("Try Again");
    let mut buttons = vec![again];
    match why.kind {
        Kind::Key => buttons.push(
            Button::new("Manage Models")
                .variant(ButtonVariant::Neutral)
                .on_press(|app: &mut App, tx: &mut Tx| app.manage_models(tx))
                .build(&look.kit)
                .key("Manage Models"),
        ),
        Kind::Limit if uses_plan(app) => buttons.push(
            Button::new("Manage Usage")
                .variant(ButtonVariant::Neutral)
                .on_press(|app: &mut App, tx: &mut Tx| {
                    app.follow_from_chat(USAGE, tx);
                })
                .build(&look.kit)
                .key("Manage Usage"),
        ),
        Kind::TooLong => buttons.push(
            Button::new("Compact")
                .variant(ButtonVariant::Contrast)
                .on_press(|app: &mut App| app.shorten_chat())
                .build(&look.kit)
                .key("Compact"),
        ),
        _ => {}
    }
    let said = capital(&why.text);
    row()
        .key("trouble")
        .role("alert")
        .label(said.clone())
        .w_full()
        .padding(12.0)
        .gap(9.0)
        .items_start()
        .radius(BLOCK)
        .fill(look.red.back)
        .child(row().h(20.0).items_center().child(icon(&icons::PROBLEM, 14.0).color(look.red.ink)))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(8.0)
                .child(text(said).font(BODY).color(look.ink).wrap().w_full().selectable(true))
                .child(row().gap(6.0).children(buttons)),
        )
}

/// A sentence as it is written on its own.
pub fn capital(words: &str) -> String {
    let mut rest = words.chars();
    rest.next().map_or_else(String::new, |it| it.to_uppercase().collect::<String>() + rest.as_str())
}
