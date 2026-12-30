//! The tools, to the right of the canvas.

use rune::{El, PointerButton, ScrollFade, Tx, col, el, icon, row, text};
use rune_kit::{Placement, Popover};
use studio_core::sprite::Tool;

use crate::act::about;
use crate::app::App;
use crate::art::{GROUPS, Popup};
use crate::theme::*;
use crate::view::keys::roams;

/// How wide the strip is, and how large a tool in it.
pub const WIDE: f32 = 40.0;
const TOOL: f32 = 28.0;

pub fn strip(app: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let here = GROUPS.iter().position(|it| it.contains(&app.art.tools.tool)).unwrap_or(0);
    let mut strip = roams(col().key("tools"))
        .focus_group_active(format!("tool {here}"))
        .role("toolbar")
        .label("Tools")
        .w(WIDE)
        .h_full()
        .py(5.0)
        .gap(1.0)
        .items_center()
        .fill(look.shell)
        .border_sides([0.0, 0.0, 0.0, 1.0], look.line)
        .scroll(rune::ScrollSpec::default())
        .scroll_fade(ScrollFade::strength(20.0));
    for (at, group) in GROUPS.iter().enumerate() {
        // Choosing, drawing and looking are apart.
        if matches!(at, 2 | 5 | 11 | 12) {
            strip = strip.child(el().w(18.0).h(1.0).my(2.0).fill(look.line).a11y_hidden());
        }
        strip = strip.child(tool(app, look, at, group, layer));
    }
    strip
}

fn tool(app: &App, look: &Look, at: usize, group: &[Tool], layer: &mut Vec<El>) -> El {
    let shown = app.art.last[at];
    let is_taken = group.contains(&app.art.tools.tool);
    let (name, image, keys) = about(shown);
    let popup = Popup::Group(at);
    let has_more = group.len() > 1;
    let more = if has_more { "\nClick again or right-click for more tools." } else { "" };
    let mut it = row()
        .key(format!("tool {at}"))
        .role("button")
        .focusable(true)
        .label(name)
        .checked(is_taken)
        .help(format!("{name}{more}"))
        .help_keys(keys.map(|it| it.written()))
        .size(TOOL, TOOL)
        .center()
        .radius(CONTROL)
        .pointer_buttons([PointerButton::Secondary])
        .child(icon(image, 16.0).color(if is_taken { look.ink } else { look.soft }))
        .on_press(move |app: &mut App, tx: &mut Tx| {
            // One more press on the tool that is taken shows those it shares its place with.
            if has_more && (is_taken || tx.button() == PointerButton::Secondary) {
                let is_open = app.art.popup == Some(popup);
                app.art.popup = (!is_open).then_some(popup);
            } else {
                take(app, shown);
            }
        });
    if has_more {
        let corner = rune::Shape::new().fill([[0.0, 4.0], [4.0, 0.0], [4.0, 4.0]], look.faint);
        it = it.child(
            el().pin(None, None, Some(3.0), Some(3.0)).size(4.0, 4.0).shape(corner).a11y_hidden(),
        );
    }
    it = if is_taken { look.raise(it, CONTROL) } else { it.hover(look.hover) };
    if !has_more || app.art.popup != Some(popup) {
        return it;
    }
    let row_of = |tool: &Tool| {
        let (tool, (name, image, keys)) = (*tool, about(*tool));
        let is_it = app.art.tools.tool == tool;
        row()
            .key(name)
            .role("menuitem")
            .label(name)
            .w_full()
            .h(30.0)
            .px(8.0)
            .gap(9.0)
            .items_center()
            .radius(CONTROL)
            .fill(if is_it { look.select } else { rune::Color::TRANSPARENT })
            .hover(look.hover)
            .child(icon(image, 15.0).color(look.soft).a11y_hidden())
            .child(text(name).font(BODY).color(look.ink))
            .child(el().grow(1.0).min_w(18.0))
            .children(keys.map(|it| look.keycap(&it.written())))
            .on_press(move |app: &mut App| take(app, tool))
    };
    Popover::new(format!("tools {at}"))
        .label("More tools")
        .trigger(it)
        .placement(Placement::LeftStart)
        .gutter(8.0)
        .padding(5.0)
        .open(true)
        .on_close(|app: &mut App| app.art.popup = None)
        .child(col().min_w(190.0).children(group.iter().map(row_of)))
        .build(&look.kit, layer)
}

fn take(app: &mut App, tool: Tool) {
    app.change_sprite(|editor, art| {
        editor.document.finish_with(Some(&art.tools));
        art.take(tool);
    });
}
