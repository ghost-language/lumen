//! Notes or clips as they go by, of which the window shows a part.

use std::cell::Cell;

use crate::camera::{Turned, View};

/// How much larger each step draws it.
const STEP: f32 = 1.25;

/// What there is to see, and through what. It is known whenever it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// How large the opening is, and how much of its left side is something else, such as keys.
    pub room: [f32; 2],
    pub side: f32,
    /// How many ticks there are, how far down it goes, in rows, and how tall a row is.
    pub long: f32,
    pub down: f32,
    pub tall: f32,
}

#[derive(Clone, Debug)]
pub struct Timeline {
    /// What is at the left, in ticks, and at the top, in rows.
    pub at: [f32; 2],
    /// How wide a tick is drawn, in points.
    pub size: f32,
    /// How wide it is in its own size, and the least and the most that it can be.
    usual: f32,
    range: [f32; 2],
    frame: Cell<Frame>,
    is_fitting: bool,
    held: Option<[f32; 2]>,
    turned: Turned,
}

impl Timeline {
    pub fn new(usual: f32, range: [f32; 2]) -> Timeline {
        let frame = Frame { room: [600.0, 300.0], side: 0.0, long: 1.0, down: 0.0, tall: 1.0 };
        Timeline {
            at: [0.0; 2],
            size: usual,
            usual,
            range,
            frame: Cell::new(frame),
            is_fitting: false,
            held: None,
            turned: Turned::default(),
        }
    }

    pub fn set_frame(&self, frame: Frame) {
        self.frame.set(frame);
    }

    /// Begins at the first tick again, with so many points for each. That is its own size then.
    pub fn begin(&mut self, size: f32) {
        (self.at[0], self.size, self.usual, self.is_fitting) = (0.0, size, size, false);
    }

    fn zoom_to(&mut self, size: f32, at: Option<[f32; 2]>) {
        let frame = self.frame.get();
        let wide = (frame.room[0] - frame.side).max(0.0);
        let from = at.map_or(wide / 2.0, |at| (at[0] - frame.side).max(0.0));
        let under = self.at[0] + from / self.size;
        self.size = size.clamp(self.range[0], self.range[1]);
        self.at[0] = (under - from / self.size).clamp(0.0, frame.long);
        self.is_fitting = false;
    }

    fn move_from(&mut self, from: [f32; 2], by: [f32; 2]) {
        let frame = self.frame.get();
        self.at = [
            (from[0] - by[0] / self.size).clamp(0.0, frame.long),
            (from[1] - by[1] / frame.tall).clamp(0.0, frame.down.max(0.0)),
        ];
        self.is_fitting &= self.at[0] == from[0];
    }
}

impl View for Timeline {
    fn zoom(&self) -> f32 {
        self.size / self.usual
    }

    fn is_fitting(&self) -> bool {
        self.is_fitting
    }

    fn zoom_by(&mut self, times: f32, at: [f32; 2]) {
        self.zoom_to(self.size * times, Some(at));
    }

    fn turn(&mut self, notches: f32, at: [f32; 2]) {
        let steps = self.turned.by(notches);
        if steps != 0 {
            self.zoom_to(self.size * STEP.powi(steps), Some(at));
        }
    }

    fn closer(&mut self, at: Option<[f32; 2]>) {
        self.zoom_to(self.size * STEP, at);
    }

    fn further(&mut self, at: Option<[f32; 2]>) {
        self.zoom_to(self.size / STEP, at);
    }

    /// Only from left to right: rows are always as tall.
    fn fit(&mut self) {
        let frame = self.frame.get();
        let size = (frame.room[0] - frame.side).max(1.0) / frame.long.max(1.0);
        (self.at[0], self.size) = (0.0, size.clamp(self.range[0], self.range[1]));
        self.is_fitting = true;
    }

    fn usual(&mut self) {
        self.zoom_to(self.usual, None);
    }

    fn move_by(&mut self, by: [f32; 2]) {
        self.move_from(self.at, by);
    }

    fn hold(&mut self) {
        self.held = Some(self.at);
    }

    fn pull(&mut self, by: [f32; 2]) {
        if let Some(from) = self.held {
            self.move_from(from, by);
        }
    }

    fn let_go(&mut self) {
        self.held = None;
    }

    fn is_held(&self) -> bool {
        self.held.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timeline() -> Timeline {
        let it = Timeline::new(0.5, [0.05, 4.0]);
        let (room, side) = ([460.0, 200.0], 60.0);
        it.set_frame(Frame { room, side, long: 1600.0, down: 36.0, tall: 10.0 });
        it
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut it = timeline();
        it.at = [300.0, 5.0];
        let under = |it: &Timeline| it.at[0] + (260.0 - 60.0) / it.size;
        let before = under(&it);
        it.turn(1.0, [260.0, 50.0]);
        it.zoom_by(1.7, [260.0, 50.0]);
        assert!((under(&it) - before).abs() < 0.01 && it.zoom() > 2.0);
        assert_eq!(it.at[1], 5.0, "rows stay as they are");
        it.usual();
        assert_eq!(it.zoom(), 1.0);
    }

    #[test]
    fn fits_and_does_so_until_it_is_moved() {
        let mut it = timeline();
        it.fit();
        assert_eq!((it.size, it.at[0], it.is_fitting()), (0.25, 0.0, true));
        it.move_by([0.0, -20.0]);
        assert_eq!((it.at, it.is_fitting()), ([0.0, 2.0], true));
        it.move_by([-25.0, 0.0]);
        assert_eq!((it.at[0], it.is_fitting()), (100.0, false));
    }

    #[test]
    fn stops_at_both_ends() {
        let mut it = timeline();
        it.hold();
        it.pull([-9000.0, -9000.0]);
        assert_eq!(it.at, [1600.0, 36.0]);
        it.pull([9000.0, 9000.0]);
        assert_eq!(it.at, [0.0, 0.0]);
        it.let_go();
        it.pull([-90.0, 0.0]);
        assert_eq!(it.at[0], 0.0);
        for _ in 0..40 {
            it.closer(None);
        }
        assert_eq!(it.size, 4.0);
    }
}
