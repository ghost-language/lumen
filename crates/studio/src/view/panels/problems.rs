//! What is wrong in every program of the game, also in those that aren't open.

use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};
use studio_core::code::Problem;
use studio_core::print::{Part, Place};

use super::Inside;
use super::files::icon_of;
use crate::app::App;
use crate::icons;
use crate::parts::line;
use crate::theme::*;

pub fn problems(app: &App, look: &Look) -> Inside {
    let count: usize = app.problems.values().map(Vec::len).sum();
    if count == 0 {
        let well = row()
            .key("no-problems")
            .w_full()
            .gap(8.0)
            .px(14.0)
            .pt(12.0)
            .items_center()
            .child(icon(&icons::CHECK, 14.0).color(look.green.ink).a11y_hidden())
            .child(text("No problems found").font(BODY).color(look.muted).wrap());
        return Inside::new(well);
    }
    let all = app.problems.iter().map(|(path, all)| {
        let rows = all.iter().enumerate().map(|(at, it)| problem(path, at, it, look));
        col()
            .key(format!("problems {path}"))
            .w_full()
            .child(file(app, path, all.len(), look))
            .children(rows)
    });
    let body = col()
        .key("problems")
        .role("tree")
        .label("Problems")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(col().w_full().px(6.0).py(6.0).gap(4.0).children(all));
    Inside::new(body)
}

/// The file that those under it are in.
fn file(app: &App, path: &str, count: usize, look: &Look) -> El {
    let file = app.project.iter().flat_map(|it| &it.files).find(|it| it.path == path);
    let image = file.map_or(&icons::CODE, icon_of);
    row()
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .child(icon(image, 14.0).color(look.soft).a11y_hidden())
        .child(line(path, TITLE, look.ink))
        .child(text(count.to_string()).font(SMALL).color(look.faint))
}

/// Where a problem is.
pub fn place_of(problem: &Problem) -> Option<&Place> {
    problem.report.parts.iter().find_map(|it| match it {
        Part::Code { place, .. } => place.as_ref(),
        _ => None,
    })
}

fn problem(path: &str, at: usize, it: &Problem, look: &Look) -> El {
    let number = place_of(it).map(|it| it.line.to_string()).unwrap_or_default();
    let (to, range) = (path.to_owned(), it.range.clone());
    row()
        .key(format!("problem {path} {at}"))
        .role("treeitem")
        .label(format!("{}, line {number}", it.said))
        .w_full()
        .min_h(26.0)
        .py(3.0)
        .pl(30.0)
        .pr(8.0)
        .gap(8.0)
        .radius(CONTROL)
        .items_start()
        .focusable(true)
        .hover(look.hover)
        .child(
            row()
                .h(20.0)
                .items_center()
                .child(icon(&icons::PROBLEM, 13.0).color(look.of_problem(it).ink)),
        )
        .child(
            el().grow(1.0).w(0.0).child(text(it.said.clone()).font(BODY).color(look.prose).wrap()),
        )
        .child(text(number).font(CODE).color(look.faint))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            app.go_and_remember(&to, range.clone(), tx);
        })
}
