//! What is reached, pressed and turned with the keys. A press with the pointer never takes them, so
//! none of this is in the way of whoever draws.

use rune::{El, FocusGroupAxis, Key, KeyEvent, ScrollFade, Tx};

use crate::app::App;

/// How something is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// So many steps, up or down.
    By(f32),
    /// The same with Shift.
    Other(f32),
    Start,
    End,
    /// To what it was before anybody turned it.
    Reset,
}

/// Many that belong together: Tab stops there once, and the arrows go from one to the next.
pub fn roams(it: El) -> El {
    it.focus_group().focus_group_axis(FocusGroupAxis::Horizontal).directional_focus()
}

/// A row that can have more in it than there is room for. It fades out where there is more, and goes along with a wheel.
/// It has no bar, which `tests/scrolling.rs` knows by the *row of* that its key begins with.
pub fn across(key: &str, it: El) -> El {
    let to = key.to_owned();
    it.key(key.to_owned())
        .scroll_x()
        .scroll_fade(ScrollFade::strength(20.0))
        .scroll_margin(24.0)
        .on_wheel_any(move |mut wheel, tx| {
            // A wheel that only goes up and down goes along the row.
            if wheel.dx == 0.0 {
                wheel.dx = std::mem::take(&mut wheel.dy);
            }
            tx.forward_wheel_event_to(to.clone(), wheel);
            true
        })
}

/// Space presses what has the keys, as in every app of a Mac. Return is for the button that a dialog
/// is about.
fn is_press(key: &KeyEvent) -> bool {
    let is_plain = !key.mods.cmd && !key.mods.alt && !key.mods.ctrl;
    is_plain && matches!(&key.key, Key::Text(it) if it == " ")
}

/// Something that hears more of the pointer than presses, and does this with Space.
pub fn presses(it: El, act: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    it.focusable(true).on_key(move |app: &mut App, key: &KeyEvent, tx: &mut Tx| {
        let is_press = is_press(key);
        if is_press {
            act(app, tx);
        }
        is_press
    })
}

/// Something that is turned or pulled, which the arrows do as well.
pub fn turns(it: El, act: impl Fn(&mut App, Turn) + 'static) -> El {
    it.focusable(true).on_key(move |app: &mut App, key: &KeyEvent, _: &mut Tx| {
        if key.mods.cmd || key.mods.alt || key.mods.ctrl {
            return false;
        }
        let by = if key.mods.shift { Turn::Other } else { Turn::By };
        let turn = match key.key {
            Key::Left | Key::Down => by(-1.0),
            Key::Right | Key::Up => by(1.0),
            Key::PageDown => Turn::By(-5.0),
            Key::PageUp => Turn::By(5.0),
            Key::Home => Turn::Start,
            Key::End => Turn::End,
            Key::Backspace | Key::Delete => Turn::Reset,
            _ => return false,
        };
        act(app, turn);
        true
    })
}
