//! The bar under a text whose lines are longer than there is room. The text is as tall as all its
//! lines, so a bar on it would be far below: this one stays at the lower edge of what is seen.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use rune::{Drag, El, Live, Phase, ScrollPos, Spring, Tx, el};

use crate::app::App;
use crate::theme::*;

/// How tall what takes a press is, and the bar in it.
const TALL: f32 = 12.0;
const BAR: f32 = 6.0;
/// The shortest that the bar gets, however long a line is.
const LEAST: f32 = 24.0;
/// How long the bar stays after scrolling, where the system hides it.
const HOLD: Duration = Duration::from_millis(750);

/// What the bar of a text knows about it.
#[derive(Clone, Default)]
pub struct Across(Rc<Inner>);

struct Inner {
    place: Cell<[f32; 3]>,
    is_over: Cell<bool>,
    /// Whether bars are hidden until something scrolls, in the window that this was last made for.
    is_hidden_at_rest: Cell<bool>,
    bar: Live<[f32; 4]>,
    seen: Live<f32>,
}

impl Default for Inner {
    fn default() -> Inner {
        Inner {
            place: Cell::default(),
            is_over: Cell::default(),
            is_hidden_at_rest: Cell::new(true),
            bar: Live::new([0.0; 4]),
            seen: Live::new(0.0),
        }
    }
}

/// Where the bar begins and how long it is, for a text at `x` of `most` in so much room.
fn bar([x, most, room]: [f32; 3]) -> [f32; 2] {
    if most < 0.5 || room <= 0.0 {
        return [0.0; 2];
    }
    let long = (room * room / (room + most)).max(LEAST).min(room);
    [(x / most).clamp(0.0, 1.0) * (room - long), long]
}

impl Across {
    /// Takes where the text is now.
    pub fn hear(&self, place: ScrollPos) {
        let it = &self.0;
        let old = it.place.get();
        let new = [place.offset[0], place.max[0], place.viewport[0]];
        it.place.set(new);
        let [left, long] = bar(new);
        it.bar.set([left, TALL - BAR - 2.0, long, BAR]);
        if long == 0.0 {
            it.seen.snap(0.0);
        } else if !it.is_hidden_at_rest.get() || it.is_over.get() {
            // It is there with the first long line, and doesn't come in slowly.
            it.seen.snap(1.0);
        } else if old[0] != new[0] {
            it.seen.pulse(1.0, 0.0, HOLD);
        }
    }

    /// How far the text is scrolled.
    pub fn offset(&self) -> f32 {
        self.0.place.get()[0]
    }

    /// The bar for the text with that key, so far from both sides.
    pub fn show(&self, key: String, [left, right]: [f32; 2], look: &Look) -> El {
        let (it, over) = (Rc::clone(&self.0), Rc::clone(&self.0));
        let is_hidden = rune::system_scroll_bars().is_overlay(rune::system_scroller_overlay());
        if it.is_hidden_at_rest.replace(is_hidden) != is_hidden && it.place.get()[1] >= 0.5 {
            it.seen.set(if is_hidden { 0.0 } else { 1.0 });
        }
        let thumb = el()
            .key("thumb")
            .absolute(0.0, 0.0)
            .live_rect(&it.bar)
            .radius(BAR / 2.0)
            .fill(look.ink.alpha(BAR_AT_REST))
            .live_opacity(it.seen.smooth(Spring::new(0.2, 0.0)));
        el().key("across-bar")
            .pin(Some(left), None, Some(right), Some(0.0))
            .h(TALL)
            .a11y_hidden()
            .on_hover_change(move |_: &mut App, is_over, tx| {
                tx.live_only();
                over.is_over.set(is_over);
                if over.place.get()[1] < 0.5 {
                    return;
                }
                if is_over {
                    over.seen.set(1.0);
                } else if over.is_hidden_at_rest.get() {
                    over.seen.pulse(1.0, 0.0, HOLD);
                }
            })
            .on_drag(move |_: &mut App, drag: &mut Drag, tx: &mut Tx| {
                tx.live_only();
                let [_, most, room] = it.place.get();
                let [left, long] = bar(it.place.get());
                if long == 0.0 {
                    return;
                }
                match drag.phase {
                    // Beside the bar it comes to where it was pressed, and is held in its middle.
                    Phase::Down => {
                        let is_on = (left..left + long).contains(&drag.x);
                        drag.data = if is_on { drag.x - left } else { long / 2.0 };
                        if is_on {
                            return;
                        }
                    }
                    Phase::Up => return,
                    _ => {}
                }
                let part = (drag.x - drag.data) / (room - long).max(1.0);
                tx.scroll_to_instant(key.clone(), (part.clamp(0.0, 1.0) * most).round(), 0.0);
            })
            .child(thumb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_as_long_as_the_part_that_is_seen() {
        assert_eq!(bar([0.0, 0.0, 300.0]), [0.0, 0.0]);
        assert_eq!(bar([0.0, 300.0, 300.0]), [0.0, 150.0]);
        assert_eq!(bar([300.0, 300.0, 300.0]), [150.0, 150.0]);
        assert_eq!(bar([50_000.0, 50_000.0, 300.0]), [276.0, 24.0]);
    }
}
