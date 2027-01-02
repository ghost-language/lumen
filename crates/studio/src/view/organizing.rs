//! The dialog that says what goes where before a game is put into the folders of Lumen.

use rune::{El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Dialog};
use studio_core::organize::Plan;

use crate::app::App;
use crate::icons;
use crate::kinds;
use crate::parts::{line, told};
use crate::theme::*;

/// How many of the places to look at are listed. The others are counted.
const MOST_LISTED: usize = 4;

pub fn dialog(app: &App, look: &Look, layer: &mut Vec<El>) {
    let Some(plan) = &app.explorer.plan else { return };
    let name = app.project.as_ref().map_or("", |it| &it.name);
    let about = format!("Moves the files of {name} into the folders of Lumen.");
    let hero = look.hero(&icons::LIST_TREE, BLUE, "Organize Game", &about);
    let button = |name: &'static str, variant, act: fn(&mut App, &mut Tx)| {
        Button::new(name).variant(variant).on_press(act).build(&look.kit).key(name)
    };
    let said = match &app.no_game {
        Some(why) => line(&told(why), SMALL, look.red.ink).role("alert"),
        None => line("You can undo it.", SMALL, look.muted),
    };
    let foot = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(row().grow(1.0).w(0.0).child(said.key("no-game")))
        .child(button("Cancel", ButtonVariant::Neutral, |app, tx| app.show_over(None, tx)))
        .child(button("Organize", ButtonVariant::Contrast, App::organize).default_button());
    let asked = col().w_full().gap(20.0).child(hero).child(counts(plan, look));
    let asked = asked.child(text(changed(plan)).font(SMALL).color(look.muted).wrap().w_full());
    let asked = asked.children((!plan.left.is_empty()).then(|| left(plan, look)));
    Dialog::new("organize-game", "Organize Game")
        .open(true)
        .header(false)
        .fit()
        .width(480.0)
        .on_close_tx(|app: &mut App, tx| app.show_over(None, tx))
        .child(look.asking(asked, foot))
        .build(&look.kit, layer);
}

/// How many files go into each folder, in two columns.
fn counts(plan: &Plan, look: &Look) -> El {
    let one = |(group, many): &(&'static studio_core::resources::Group, usize)| {
        row()
            .grow(1.0)
            .w(0.0)
            .h(32.0)
            .gap(8.0)
            .items_center()
            .child(kinds::of_group(group).drawn(14.0, look))
            .child(text(group.title).font(BODY).color(look.ink))
            .child(el().grow(1.0))
            .child(text(many.to_string()).font(BODY).color(look.muted))
    };
    let rows = plan.counts.chunks(2).map(|pair| {
        let room = (pair.len() < 2).then(|| el().grow(1.0).w(0.0));
        row().w_full().px(INSET).gap(32.0).children(pair.iter().map(one)).children(room)
    });
    look.group(rows).role("list").label("Folders")
}

fn changed(plan: &Plan) -> String {
    let places = match plan.edits {
        0 => return "Nothing in the code names them by a path.".to_owned(),
        1 => "1 place in the game changes".to_owned(),
        many => format!("{many} places in the game change"),
    };
    format!("{places} with them, in code, maps and documents.")
}

/// The places where a path is put together in a way that nobody can change for somebody.
fn left(plan: &Plan, look: &Look) -> El {
    let title = match plan.left.len() {
        1 => "Check 1 path yourself".to_owned(),
        many => format!("Check {many} paths yourself"),
    };
    let about = "Lumen can't tell where these lead. They open when it is done.";
    let one = |it: &studio_core::Left| {
        let place = format!("{}:{}", it.file, it.line);
        col()
            .w_full()
            .gap(2.0)
            .child(line(&it.words, look.code, look.ink))
            .child(line(&place, SMALL, look.muted))
    };
    let more = plan.left.len().saturating_sub(MOST_LISTED);
    let more = (more > 0).then(|| text(format!("{more} more")).font(SMALL).color(look.muted));
    col()
        .key("left")
        .w_full()
        .gap(8.0)
        .child(text(title).font(TITLE).color(look.ink))
        .child(text(about).font(SMALL).color(look.muted).wrap().w_full())
        .children(plan.left.iter().take(MOST_LISTED).map(one))
        .children(more)
}
