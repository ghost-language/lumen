//! The model that is talked to, and the list to choose another from.

use rune::{Align, El, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Placement, Popover, ScrollBar, TextInput};
use studio_chat::{Chosen, Model};

use crate::app::App;
use crate::chatting::Menu;
use crate::icons;
use crate::parts::line;
use crate::theme::*;
use crate::view::keys::roams;

/// The key of the field that a model is looked for in.
const FIELD: &str = "find-model";

/// All that fit what is typed, under the names of their providers.
fn found(app: &App) -> Vec<(&str, Vec<(Chosen, &Model)>)> {
    let chat = &app.chatting;
    let typed = chat.sought.text.to_lowercase();
    let fits = |provider: &str, model: &Model| {
        let words = format!("{provider} {} {}", model.name, model.id).to_lowercase();
        typed.split_whitespace().all(|it| words.contains(it))
    };
    let all = chat.choices.added.iter().map(|added| {
        let models = added.models.iter().filter(|it| fits(&added.provider.name, it));
        let models = models.map(|it| {
            let (provider, model) = (added.provider.id.clone(), it.id.clone());
            // One keeps the effort that it was given, if the other can have it too.
            let effort = chat.chosen().and_then(|it| it.effort.clone());
            let effort = effort.filter(|effort| it.efforts.contains(effort));
            (Chosen { provider, model, effort }, it)
        });
        (&*added.provider.name, models.collect::<Vec<_>>())
    });
    all.filter(|it| !it.1.is_empty()).collect()
}

/// The button with the name of the model, and the list once that is open.
pub fn picker(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let chat = &app.chatting;
    let is_open = chat.menu == Some(Menu::Models);
    let now = chat.choices.model(chat.chosen());
    let name = now.map_or("Choose a Model", |it| &it.1.name);
    let effort = chat.chosen().and_then(|it| it.effort.as_deref()).filter(|_| now.is_some());
    let button = super::writing::choice(name, is_open, look)
        .key("model")
        .label(format!("Model: {name}"))
        .help("Choose Model")
        .shrink()
        .children(effort.map(|it| text(title(it)).font(SMALL).color(look.quiet(is_open))))
        .child(icon(&icons::CHEVRON_DOWN, 11.0).color(look.muted).a11y_hidden())
        .on_press(|app: &mut App, tx: &mut Tx| {
            app.chatting.menu = Some(Menu::Models);
            app.chatting.sought = rune::TextEdit::new("");
            app.renew_models();
            tx.focus_when_shown(FIELD, false);
        });
    if !is_open {
        return button;
    }
    Popover::new("models")
        .label("Models")
        .trigger(button)
        .placement(Placement::TopStart)
        .padding(0.0)
        .width(286.0)
        .open(true)
        .on_close(|app: &mut App| app.chatting.menu = None)
        .child(list(app, look))
        .build(&look.kit, layer)
}

/// An effort as it is written.
pub fn title(effort: &str) -> String {
    match effort {
        "xhigh" => "Extra High".to_owned(),
        it => super::talk::capital(it),
    }
}

fn list(app: &App, look: &Look) -> El {
    let chat = &app.chatting;
    let input = TextInput::new(&chat.sought)
        .label("Find a model")
        .placeholder("Search models")
        .plain()
        .leading_icon(&icons::SEARCH)
        .leading_icon_size(13.0)
        .text_style(BODY)
        .height(34.0)
        .width(None)
        .on_edit(|app: &mut App| &mut app.chatting.sought)
        .on_key_preview(|app: &mut App, key: &KeyEvent, tx: &mut Tx| {
            if key.key != Key::Enter {
                return false;
            }
            let first = found(app).first().and_then(|it| it.1.first()).map(|it| it.0.clone());
            if let Some(chosen) = first {
                choose(app, chosen, tx);
            }
            true
        })
        .build(&look.kit)
        .key(FIELD);
    let found = found(app);
    let mut rows = Vec::new();
    for (provider, models) in &found {
        rows.push(
            text((*provider).to_owned()).font(HEADING).color(look.soft).px(8.0).pt(8.0).pb(3.0),
        );
        rows.extend(models.iter().map(|(chosen, model)| one(app, chosen, model, look)));
    }
    if rows.is_empty() {
        let none = text("No results").font(BODY).color(look.muted).align(Align::Center);
        rows.push(none.w_full().py(14.0));
    }
    let models = col()
        .key("list-of-models")
        .role("listbox")
        .label("Models")
        .w_full()
        .max_h(290.0)
        .scroll(ScrollSpec::default())
        .child(col().w_full().px(5.0).pb(6.0).children(rows))
        .scroll_bar_styled(look.bar());
    let manage = row()
        .key("manage-models")
        .role("button")
        .focusable(true)
        .label("Manage Models…")
        .w_full()
        .h(32.0)
        .px(13.0)
        .items_center()
        .hover(look.hover)
        .on_press(|app: &mut App, tx: &mut Tx| {
            app.chatting.menu = None;
            app.manage_models(tx);
        })
        .child(text("Manage Models…").font(BODY).color(look.soft));
    let rule = || el().w_full().h(1.0).fill(look.line);
    col()
        .w_full()
        .child(el().w_full().px(6.0).child(input))
        .child(rule())
        .child(models)
        .children(efforts(app, look).map(|it| col().w_full().child(rule()).child(it)))
        .child(rule())
        .child(manage)
}

fn choose(app: &mut App, chosen: Chosen, tx: &mut Tx) {
    app.chatting.menu = None;
    app.choose_model(chosen);
    app.write_to_chat(tx);
}

fn one(app: &App, chosen: &Chosen, model: &Model, look: &Look) -> El {
    let now = app.chatting.chosen();
    let is_it =
        now.is_some_and(|it| (&it.provider, &it.model) == (&chosen.provider, &chosen.model));
    let room = model.room.map(|it| match it {
        it if it >= 1_000_000 => format!("{}M", it / 1_000_000),
        it => format!("{}K", it / 1_000),
    });
    let mark =
        icon(&icons::CHECK, 13.0).color(if is_it { look.ink } else { rune::Color::TRANSPARENT });
    let chosen = chosen.clone();
    row()
        .key(format!("{} {}", chosen.provider, chosen.model))
        .role("option")
        .label(model.name.clone())
        .checked(is_it)
        .help(model.id.clone())
        .w_full()
        .h(27.0)
        .px(7.0)
        .gap(7.0)
        .items_center()
        .radius(ROUND)
        .hover(look.hover)
        .child(mark.a11y_hidden())
        .child(row().grow(1.0).w(0.0).child(line(&model.name, BODY, look.ink)))
        .children(room.map(|it| text(it).font(SMALL).color(look.muted)))
        .on_press(move |app: &mut App, tx: &mut Tx| choose(app, chosen.clone(), tx))
}

/// How much the model that is chosen thinks, if that can be said.
fn efforts(app: &App, look: &Look) -> Option<El> {
    let chat = &app.chatting;
    let now = chat.chosen()?;
    let (_, model) = chat.choices.model(Some(now))?;
    if model.efforts.is_empty() {
        return None;
    }
    let chip = |name: String, effort: Option<String>| {
        let is_it = now.effort == effort;
        let chosen = Chosen { effort, ..now.clone() };
        let it = row()
            .key(name.clone())
            .role("radio")
            .focusable(true)
            .label(name.clone())
            .checked(is_it)
            .h(23.0)
            .px(8.0)
            .items_center()
            .radius(ROUND)
            .child(text(name).font(SMALL).color(if is_it { look.ink } else { look.muted }))
            .on_press(move |app: &mut App| app.choose_model(chosen.clone()));
        if is_it { look.raise(it, ROUND) } else { it.hover(look.hover) }
    };
    let all = model.efforts.iter().map(|it| chip(title(it), Some(it.clone())));
    let chips = roams(row().key("efforts")).role("radiogroup").label("Thinking Effort");
    let chips = chips.w_full().flex_wrap().gap(2.0).child(chip("Default".to_owned(), None));
    let name = text("Thinking Effort").font(HEADING).color(look.soft).px(3.0);
    Some(col().w_full().px(10.0).py(8.0).gap(4.0).child(name).child(chips.children(all)))
}
