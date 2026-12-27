//! The tab in which a game is played.

use lumen::live::link::Pointer;
use rune::{
    Cursor, Cx, Drag, El, ImageFilter, PhysicalInput, PointerButton, PointerEvent, Tx, col, el,
};

use super::toolbar::TALL;
use crate::app::App;
use crate::commands::Command;
use crate::icons;
use crate::playing::STAGE;
use crate::theme::*;

/// The window that a game has instead of a tab.
pub fn window(app: &App, cx: &mut Cx<App>) -> El {
    let look = super::look_of(app, cx);
    let stage = el().w_full().grow(1.0).min_h(0.0).child(page(app, &look, cx));
    let whole = col().w_full().h_full().fill(look.shell);
    rune_kit::root(whole.child(stage), Vec::new()).font(BODY).color(look.ink)
}

pub fn page(app: &App, look: &Look, cx: &Cx<App>) -> El {
    let Some(screen) = &app.screen else {
        let (title, more) = if app.is_running() {
            ("Starting…", String::new())
        } else {
            let keys = Command::Play.keys().unwrap_or_default();
            ("The game isn't running", format!("Press {} to play.", keys))
        };
        let empty = look.empty(&icons::PLAY, title, &more);
        return col().w_full().h_full().center().pb(TALL).child(empty);
    };
    let room = match app.windows.plays {
        true => cx.layout_size(STAGE),
        false => cx.layout_size_in(&app.tabs.scope(), STAGE),
    };
    let room = room.unwrap_or(screen.size);
    let ([x, y], scale) = screen.fit(room);
    // Pixels that are so many points stay sharp.
    let is_whole = scale >= 1.0 && scale.fract() < 0.001;
    let picture = el()
        .key("game")
        .absolute(x.round(), y.round())
        .size(screen.size[0] * scale, screen.size[1] * scale)
        .pixels(&screen.pixels)
        .image_filter(if is_whole { ImageFilter::Nearest } else { ImageFilter::Linear });
    let mut stage = el()
        .key(STAGE)
        .role("application")
        .label("Game")
        .w_full()
        .h_full()
        .fill(look.block)
        .clip_rounded(0.0)
        .focusable(true)
        .no_focus_ring()
        .cursor(if screen.pointer == Pointer::Hand { Cursor::Pointer } else { Cursor::Default })
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_physical_input(|app: &mut App, input: &PhysicalInput, _| app.play_key(input))
        .on_focus_change(|app: &mut App, has_focus, _| app.focus_game(has_focus))
        .on_drag(|app: &mut App, drag: &mut Drag, tx: &mut Tx| app.press_in_game(drag, tx))
        .on_pointer_move_local(|app: &mut App, it: PointerEvent, _| {
            app.point_in_game([it.x, it.y], [it.w, it.h]);
        })
        .on_hover_change(|app: &mut App, is_over, tx| app.is_over_game(is_over, tx))
        .on_wheel(|app: &mut App, wheel, _| app.turn_wheel_in_game(wheel))
        .child(picture);
    if screen.pointer == Pointer::Held {
        stage = stage.pointer_lock(|app: &mut App, by, _| app.turn_in_game(by));
    }
    stage
}
