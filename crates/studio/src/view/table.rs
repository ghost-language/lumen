//! A file of data as a table. The grid is Rune's, and what is in it is `studio_core::table`'s.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Align, El, PointerPress, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Cell, CellCoord, EditableGrid, EditableGridStyle, GridColumn,
    context_menu,
};
use studio_core::table::{Form, Table};

use super::field::field;
use super::sprite::{FIELD, bar, divider, popup_menu};
use crate::app::App;
use crate::art::Popup;
use crate::commands::Command;
use crate::icons;
use crate::page_act::PageAct;
use crate::parts::{Off, grouped, line};
use crate::tabs::Shown;
use crate::text::TextEditor;
use crate::theme::*;

/// How tall a row is.
const TALL: f32 = 30.0;
/// The least and the most that a column takes by itself. Somebody can make it wider.
const WIDTHS: [f32; 2] = [88.0, 320.0];
/// How many rows are looked at to find out how wide a column is.
const LOOKED_AT: usize = 200;
/// How thick the line around a page is.
const LINE: f32 = 1.0;
/// What is free around the grid.
const AROUND: f32 = 12.0;

pub fn page(
    app: &App,
    shown: &Shown,
    editor: &TextEditor,
    table: &Rc<Table>,
    look: &Look,
    layer: &mut Vec<El>,
) -> El {
    let inside = if table.columns.is_empty() {
        let add = Button::new("Add Column")
            .variant(ButtonVariant::Neutral)
            .on_press(|app: &mut App, tx: &mut Tx| PageAct::AddColumn.run(app, tx))
            .build(&look.kit);
        let empty = look.empty(&icons::TABLE, "No columns", "A table begins with one.");
        let empty = empty.child(add.mt(16.0));
        col().key("no-columns").w_full().grow(1.0).center().pb(HEAD).child(empty)
    } else {
        grid(app, shown.path(), editor, table, look)
    };
    col()
        .key("table-page")
        .w_full()
        .h_full()
        .children(editor.upkeep.bar.as_ref().map(|it| bar(it, look)))
        .child(tools(app, editor, table, look, layer))
        .child(with_menu(app, inside, look, layer))
        .child(status(app, editor, table, look))
}

/// What can be done to all of it, and the name of the column that is chosen.
fn tools(app: &App, editor: &TextEditor, table: &Table, look: &Look, layer: &mut Vec<El>) -> El {
    let button = |key: &'static str, act: PageAct| {
        look.icon_button(key, act.icon(), act.name(app), move |app, tx| act.run(app, tx))
            .help_keys(act.keys())
            .off(!act.can(app))
    };
    let trigger =
        look.icon_button("delete", &icons::DELETE, "Delete", |_: &mut App, _: &mut Tx| {});
    let those = [PageAct::RemoveRow, PageAct::RemoveColumn];
    let trigger = trigger.off(!those.iter().any(|it| it.can(app)));
    let menu = popup_menu(app, "delete-menu", Popup::Rows, trigger).label("Delete");
    let items = those.map(|it| Some(Command::Page(it).item(app)));
    let delete = grouped(menu, [items]).build(&look.kit, layer);
    let column = editor.chosen_cells().map(|it| it.0.col);
    let name = column.map(|at| {
        let value = &table.columns[at];
        let field = if table.is_fixed(at) {
            row().h(24.0).px(7.0).items_center().child(line(value, SMALL, look.muted))
        } else {
            let set = move |app: &mut App, name: &str| app.name_column(at, name);
            field(app, look, &format!("column {at}"), "Column name", value, set)
        };
        row()
            .key("column-name")
            .gap(8.0)
            .items_center()
            .child(divider(look))
            .child(text("Column").font(SMALL).color(look.soft))
            .child(row().w(180.0).child(field))
    });
    row()
        .key("table-tools")
        .role("toolbar")
        .label("Table")
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(2.0)
        .items_center()
        .child(button("add-row", PageAct::AddRow))
        .child(button("add-column", PageAct::AddColumn))
        .child(divider(look))
        .child(delete)
        .children(name)
}

/// The table with what a press of the other button offers.
fn with_menu(app: &App, inside: El, look: &Look, layer: &mut Vec<El>) -> El {
    let Some(Popup::Cell(point)) = app.art.popup else { return inside };
    let menu = context_menu("cell-menu", inside, Some(point))
        .label("Table")
        .on_close(|app: &mut App| app.art.popup = None);
    let groups = [
        &[PageAct::AddRow, PageAct::AddColumn][..],
        &[PageAct::RemoveRow, PageAct::RemoveColumn][..],
    ];
    let items = |it: &PageAct| it.can(app).then(|| Command::Page(*it).item(app));
    grouped(menu, groups.map(|it| it.iter().map(items))).build(&look.kit, layer)
}

fn grid(app: &App, path: &str, editor: &TextEditor, table: &Rc<Table>, look: &Look) -> El {
    let widths: Vec<f32> = (0..table.columns.len()).map(|it| wide(table, it)).collect();
    let room = (app.page_width() - 2.0 * (AROUND + LINE)).max(0.0);
    let all: f32 = (0..widths.len())
        .map(|it| editor.grid.table().column_width(&it.to_string()).unwrap_or(widths[it]))
        .sum();
    let column = |at: usize| {
        let name = &table.columns[at];
        let it = GridColumn::new(at.to_string(), name.clone()).label(name.clone()).min(56.0);
        let it = it.align(if table.is_of_numbers(at) { Align::End } else { Align::Start });
        // The last one has what is left.
        let is_last = at + 1 == widths.len() && all < room;
        if is_last { it.flex(1.0).min(widths[at]) } else { it.width(widths[at]) }
    };
    let ink = look.ink;
    let numbers: Vec<bool> = (0..widths.len()).map(|it| table.is_of_numbers(it)).collect();
    let here = || path.to_owned();
    let of = |path: String| move |app: &App| app.table_at(&path).and_then(TextEditor::table);
    let words = {
        let of = of(here());
        move |app: &App, row: usize, column: &str| {
            let column = column.parse().unwrap_or(usize::MAX);
            of(app).map_or(String::new(), |it| it.words(row, column).to_owned())
        }
    };
    let (shown, count, refused) = (words.clone(), of(here()), of(here()));
    let (get, get_mut, put, menu) = (here(), here(), here(), here());
    let style = EditableGridStyle {
        row_height: TALL,
        header_height: TALL,
        font: BODY,
        mono: look.code,
        header_font: SMALL,
        text: look.ink,
        muted: look.muted,
        header_text: look.soft,
        bg: look.page,
        header_bg: look.shell,
        rule: look.line,
        cell_selected: look.blue.back,
        active_ring: look.blue.ink,
        invalid_ring: look.red.ink,
        editing_bg: look.page,
        ..EditableGridStyle::from_kit(&look.kit)
    };
    let grid = EditableGrid::new(
        move |app: &App| app.table_at(&get).map_or(&app.no_grid, |it| &it.grid),
        move |app: &mut App| app.grid_at_mut(&get_mut),
        move |app: &App| count(app).map_or(0, |it| it.len()),
        |_: &App, at| Cow::Owned(at.to_string()),
    )
    .name("Table")
    .columns((0..widths.len()).map(column))
    .cell_text(words)
    .cell(move |app: &App, number, column| {
        let words = shown(app, number, column);
        let at = CellCoord::new(number, column.parse().unwrap_or(0));
        let path = menu.clone();
        let it = row()
            .key(format!("cell {number} {column}"))
            .w_full()
            .h_full()
            .items_center()
            .child(line(&words, BODY, ink));
        let is_number = numbers.get(at.col) == Some(&true);
        let it = if is_number { it.justify_end() } else { it };
        let it = it.on_secondary_press(move |app: &mut App, point: PointerPress, _: &mut Tx| {
            let Some(editor) = app.table_at_mut(&path) else { return };
            // Cells that are chosen stay so, as the menu is about all of them.
            let is_in = |(from, to): (CellCoord, CellCoord)| {
                (from.row..=to.row).contains(&at.row) && (from.col..=to.col).contains(&at.col)
            };
            if !editor.chosen_cells().is_some_and(is_in) {
                editor.grid.select_cell(at);
            }
            app.art.popup = Some(Popup::Cell(point));
        });
        Cell::el(it).label(words)
    })
    .validate(move |app: &App, at: CellCoord, _, words| {
        refused(app)
            .and_then(|it| it.refuses(at.row, at.col, words))
            .map(|it| crate::parts::told(&it))
    })
    .on_commit_batch(move |app: &mut App, edits, _, _: &mut Tx| app.put_cells(&put, &edits))
    .on_select(|app: &mut App, _, _: &mut Tx| (app.art.note, app.art.said) = (None, None))
    .version(editor.edit.content_revision())
    .style(style)
    .build(app, &look.kit);
    let sheet = el().w(all.max(room)).h_full().child(grid.h_full());
    let key = format!("table across {path}");
    let bar = editor.across.clone();
    let across = el()
        .key(key.clone())
        .w_full()
        .h_full()
        .scroll_x()
        .on_scroll_offset(move |place| bar.hear(place))
        .child(sheet);
    el().key("table-room")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(AROUND)
        .pb(AROUND)
        .child(across)
        .child(editor.across.show(key, [AROUND, AROUND], look))
}

/// How wide a column is, by the longest of what is in it.
fn wide(table: &Table, column: usize) -> f32 {
    let of = |words: &str| words.chars().count().min(60) as f32 * 7.2 + 24.0;
    let rows = (0..table.len().min(LOOKED_AT)).map(|row| of(table.words(row, column)));
    rows.fold(of(&table.columns[column]), f32::max).clamp(WIDTHS[0], WIDTHS[1]).round()
}

fn status(app: &App, editor: &TextEditor, table: &Table, look: &Look) -> El {
    let rows = match table.len() {
        1 => "1 row".to_owned(),
        many => format!("{many} rows"),
    };
    let columns = match table.columns.len() {
        1 => "1 column".to_owned(),
        many => format!("{many} columns"),
    };
    let here = editor.chosen_cells().map(|(from, to)| {
        if from == to {
            return format!("Row {}, {}", from.row + 1, table.columns[from.col]);
        }
        let cells = (to.row - from.row + 1) * (to.col - from.col + 1);
        format!("{cells} cells selected")
    });
    let invalid = editor.grid.validation_error().map(str::to_owned);
    let note = invalid.or_else(|| app.art.note.clone());
    let note = note.map(|it| line(&it, SMALL, look.red.ink).role("alert"));
    let form = match table.form {
        Form::Lines('\t') => "TSV",
        Form::Lines(_) => "CSV",
        Form::List | Form::Named => "JSON",
    };
    let all = format!("{rows}, {columns}");
    let said = |words: &str| line(words, SMALL, look.muted);
    row()
        .key("status")
        .w_full()
        .h(FIELD)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .fill(look.shell)
        .border_sides([1.0, 0.0, 0.0, 0.0], look.line)
        .children(here.map(|it| said(&it).key("cell")))
        .child(row().grow(1.0).w(0.0).children(note))
        .child(said(&all))
        .child(said(form))
}
