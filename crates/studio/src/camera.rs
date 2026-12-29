//! Where a preview is looked at from: how large it is drawn, and which part of it is seen.

use std::cell::{Cell, RefCell};

/// How large a preview can be drawn. Whole numbers keep every pixel of a picture the same size.
const STEPS: [f32; 21] = [
    0.031_25, 0.062_5, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0,
    24.0, 32.0, 40.0, 48.0, 64.0,
];
/// A preview that fits by itself isn't drawn larger than this.
const MOST_TO_FIT: f32 = 32.0;
/// How much is left free around a preview that fits, on each side.
const FREE: f32 = 8.0;
/// How much of a preview always stays in sight.
const IN_SIGHT: f32 = 48.0;

/// What can be moved and drawn larger. Everything that can has the same controls, which are in
/// `view/viewport.rs`. All places are in points from the opening's top left corner.
pub trait View {
    /// How large it is drawn: 1 for its own size.
    fn zoom(&self) -> f32;
    /// Whether all of it is seen, as large as it can be.
    fn is_fitting(&self) -> bool;
    /// Draws it so many times larger than it is. What is at a place stays there.
    fn zoom_by(&mut self, times: f32, at: [f32; 2]);
    /// Goes a step for each notch that a wheel turns. Some wheels turn by parts of one.
    fn turn(&mut self, notches: f32, at: [f32; 2]);
    fn closer(&mut self, at: Option<[f32; 2]>);
    fn further(&mut self, at: Option<[f32; 2]>);
    fn fit(&mut self);
    /// Draws it in its own size.
    fn usual(&mut self);
    fn move_by(&mut self, by: [f32; 2]);
    /// Takes hold of it.
    fn hold(&mut self);
    /// Moves it so far from where somebody took hold of it.
    fn pull(&mut self, by: [f32; 2]);
    fn let_go(&mut self);
    fn is_held(&self) -> bool;
}

/// The camera of a place that shows one thing after another, with what it looks at.
#[derive(Default)]
pub struct Looking(RefCell<Option<(String, Camera)>>);

impl Looking {
    /// Has the camera look at something, from where it did if it is the same as before. A new
    /// one is made with how large the last was seen.
    pub fn at<T>(
        &self,
        key: &str,
        size: [i32; 2],
        new: impl FnOnce([u32; 2], Option<f32>) -> Camera,
        see: impl FnOnce(&Camera) -> T,
    ) -> T {
        let mut looking = self.0.borrow_mut();
        let size = size.map(|it| it.max(1) as u32);
        match &mut *looking {
            Some((is, camera)) if is == key => camera.resize(size[0], size[1]),
            it => {
                let last = it.as_ref().map(|it| it.1.zoom());
                *it = Some((key.to_owned(), new(size, last)));
            }
        }
        see(&looking.as_ref().expect("it was just put there").1)
    }

    pub fn camera_mut(&mut self) -> Option<&mut Camera> {
        self.0.get_mut().as_mut().map(|it| &mut it.1)
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_none()
    }
}

/// Adds up how far a wheel turns, and says how many whole steps that is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turned(f32);

impl Turned {
    pub fn by(&mut self, notches: f32) -> i32 {
        if self.0 * notches < 0.0 {
            self.0 = 0.0;
        }
        self.0 += notches;
        let steps = (self.0 + 0.01 * self.0.signum()).trunc();
        self.0 = if (self.0 - steps) * steps < 0.0 { 0.0 } else { self.0 - steps };
        steps as i32
    }
}

/// Looks at something that is `size` large through an opening that is `room` large. All places
/// are in points from the opening's top left corner.
pub struct Camera {
    size: [f32; 2],
    /// How large the opening was when it was drawn last.
    room: Cell<[f32; 2]>,
    /// How many times its own size it is drawn, or `None` to let it fit.
    zoom: Option<f32>,
    /// How far its middle is from the middle of the opening.
    away: [f32; 2],
    /// What `away` was when somebody took hold of it.
    held: Option<[f32; 2]>,
    turned: Turned,
    /// Whether it begins at the top left with some room around it, and never shows more than
    /// that room beside it, as a list does.
    is_list: bool,
}

impl Camera {
    pub fn new(width: u32, height: u32) -> Camera {
        Camera {
            size: [width.max(1) as f32, height.max(1) as f32],
            room: Cell::new([0.0; 2]),
            zoom: None,
            away: [0.0; 2],
            held: None,
            turned: Turned::default(),
            is_list: false,
        }
    }

    /// One that begins at the top left, so many times its size.
    pub fn list(width: u32, height: u32, zoom: f32) -> Camera {
        Camera { zoom: Some(zoom), is_list: true, ..Camera::new(width, height) }
    }

    /// Takes another size, and looks from where it did.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = Camera::new(width, height).size;
    }

    /// Whether the other one looks at something as large.
    pub fn is_like(&self, other: &Camera) -> bool {
        self.size == other.size
    }

    /// Says how large the opening is.
    pub fn set_room(&self, room: [f32; 2]) {
        self.room.set(room);
    }

    pub fn is_fitting(&self) -> bool {
        self.zoom.is_none()
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// How many times its own size it is drawn.
    pub fn zoom(&self) -> f32 {
        self.zoom.unwrap_or_else(|| self.zoom_to_fit())
    }

    /// The largest whole number of times that fits, or less than once if that doesn't.
    fn zoom_to_fit(&self) -> f32 {
        let room = self.room.get();
        let zoom = (0..2)
            .map(|side| (room[side] - 2.0 * FREE) / self.size[side])
            .fold(f32::INFINITY, f32::min);
        if zoom >= 1.0 { zoom.floor().min(MOST_TO_FIT) } else { zoom.max(0.001) }
    }

    /// Where it is drawn: left, top, width and height.
    pub fn place(&self) -> [f32; 4] {
        let zoom = self.zoom();
        let away = self.kept_in_sight(self.away, zoom);
        let [width, height] = self.size.map(|side| side * zoom);
        let rest = self.rest(zoom);
        // On whole points, so that the pixels of a picture are sharp.
        [(rest[0] + away[0]).round(), (rest[1] + away[1]).round(), width, height]
    }

    /// Where its top left corner is before it is moved.
    fn rest(&self, zoom: f32) -> [f32; 2] {
        let room = self.room.get();
        [0, 1].map(
            |side| if self.is_list { FREE } else { (room[side] - self.size[side] * zoom) / 2.0 },
        )
    }

    fn kept_in_sight(&self, away: [f32; 2], zoom: f32) -> [f32; 2] {
        let room = self.room.get();
        std::array::from_fn(|side| {
            if self.is_list {
                let least = (room[side] - 2.0 * FREE - self.size[side] * zoom).min(0.0);
                return away[side].clamp(least, 0.0);
            }
            let most = ((self.size[side] * zoom + room[side]) / 2.0 - IN_SIGHT).max(0.0);
            away[side].clamp(-most, most)
        })
    }

    /// The part of it that is seen through the opening: left, top, width and height, in its own
    /// measure. It can be more than there is.
    pub fn sight(&self) -> [f32; 4] {
        let ([left, top, ..], zoom, room) = (self.place(), self.zoom(), self.room.get());
        [-left / zoom, -top / zoom, room[0] / zoom, room[1] / zoom]
    }

    /// Draws it in the middle again, as large as it fits.
    pub fn fit(&mut self) {
        (self.zoom, self.away, self.held) = (None, [0.0; 2], None);
    }

    /// Draws it so many times its size. What is at a place stays there, or in the middle.
    pub fn zoom_to(&mut self, zoom: f32, at: Option<[f32; 2]>) {
        let least = STEPS[0].min(self.zoom_to_fit());
        let (before, zoom) = (self.zoom(), zoom.clamp(least, STEPS[STEPS.len() - 1]));
        let (room, away) = (self.room.get(), self.kept_in_sight(self.away, before));
        let (was, rest) = (self.rest(before), self.rest(zoom));
        let moved = std::array::from_fn(|side| {
            let at = at.map_or(room[side] / 2.0, |at| at[side]);
            at - (at - was[side] - away[side]) * zoom / before - rest[side]
        });
        self.away = self.kept_in_sight(moved, zoom);
        self.zoom = Some(zoom);
    }

    /// Goes to the next larger step.
    pub fn closer(&mut self, at: Option<[f32; 2]>) {
        let zoom = self.zoom() * 1.001;
        if let Some(next) = STEPS.into_iter().find(|step| *step > zoom) {
            self.zoom_to(next, at);
        }
    }

    /// Goes to the next smaller step.
    pub fn further(&mut self, at: Option<[f32; 2]>) {
        let zoom = self.zoom() * 0.999;
        if let Some(next) = STEPS.into_iter().rev().find(|step| *step < zoom) {
            self.zoom_to(next, at);
        }
    }

    /// Goes a step for each notch that a wheel turns. Some wheels turn by parts of one.
    pub fn turn(&mut self, notches: f32, at: [f32; 2]) {
        let steps = self.turned.by(notches);
        for _ in 0..steps.abs() {
            if steps > 0 { self.closer(Some(at)) } else { self.further(Some(at)) }
        }
    }

    /// Brings a place on what it looks at into the middle.
    pub fn look_at(&mut self, at: [f32; 2]) {
        let (zoom, room) = (self.zoom(), self.room.get());
        let rest = self.rest(zoom);
        let away = [0, 1].map(|side| room[side] / 2.0 - at[side] * zoom - rest[side]);
        self.move_from(away, [0.0; 2]);
    }

    /// Moves it.
    pub fn move_by(&mut self, by: [f32; 2]) {
        self.move_from(self.away, by);
    }

    fn move_from(&mut self, from: [f32; 2], by: [f32; 2]) {
        // Once it is moved it doesn't fit by itself any more.
        let zoom = self.zoom();
        self.zoom = Some(zoom);
        self.away = self.kept_in_sight([from[0] + by[0], from[1] + by[1]], zoom);
    }

    /// Takes hold of it.
    pub fn hold(&mut self) {
        self.held = Some(self.away);
    }

    /// Moves it so far from where somebody took hold of it.
    pub fn pull(&mut self, by: [f32; 2]) {
        if let Some(from) = self.held.filter(|_| by != [0.0; 2]) {
            self.move_from(from, by);
        }
    }

    pub fn let_go(&mut self) {
        self.held = None;
    }
}

impl View for Camera {
    fn zoom(&self) -> f32 {
        self.zoom()
    }

    fn is_fitting(&self) -> bool {
        self.is_fitting()
    }

    fn zoom_by(&mut self, times: f32, at: [f32; 2]) {
        self.zoom_to(self.zoom() * times, Some(at));
    }

    fn turn(&mut self, notches: f32, at: [f32; 2]) {
        self.turn(notches, at);
    }

    fn closer(&mut self, at: Option<[f32; 2]>) {
        self.closer(at);
    }

    fn further(&mut self, at: Option<[f32; 2]>) {
        self.further(at);
    }

    fn fit(&mut self) {
        self.fit();
    }

    fn usual(&mut self) {
        self.zoom_to(1.0, None);
    }

    fn move_by(&mut self, by: [f32; 2]) {
        self.move_by(by);
    }

    fn hold(&mut self) {
        self.hold();
    }

    fn pull(&mut self, by: [f32; 2]) {
        self.pull(by);
    }

    fn let_go(&mut self) {
        self.let_go();
    }

    fn is_held(&self) -> bool {
        self.is_held()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(size: [u32; 2], room: [f32; 2]) -> Camera {
        let camera = Camera::new(size[0], size[1]);
        camera.set_room(room);
        camera
    }

    /// Which part of the preview is at a place.
    fn seen(camera: &Camera, at: [f32; 2]) -> [f32; 2] {
        let [left, top, ..] = camera.place();
        [(at[0] - left) / camera.zoom(), (at[1] - top) / camera.zoom()]
    }

    #[test]
    fn fits_by_whole_numbers_and_shrinks_what_is_too_large() {
        assert_eq!(camera([16, 16], [116.0, 200.0]).zoom(), 6.0);
        assert_eq!(camera([16, 16], [116.0, 200.0]).place(), [10.0, 52.0, 96.0, 96.0]);
        assert_eq!(camera([1, 1], [900.0, 900.0]).zoom(), 32.0);
        assert_eq!(camera([400, 100], [216.0, 216.0]).zoom(), 0.5);
        assert!(camera([16, 16], [0.0, 0.0]).zoom() > 0.0);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut camera = camera([64, 64], [400.0, 300.0]);
        let at = [250.0, 100.0];
        let before = seen(&camera, at);
        for _ in 0..3 {
            camera.closer(Some(at));
        }
        let after = seen(&camera, at);
        assert!(camera.zoom() > 4.0);
        assert!((before[0] - after[0]).abs() < 0.2 && (before[1] - after[1]).abs() < 0.2);
    }

    #[test]
    fn goes_by_steps_and_stops_at_the_last() {
        let mut camera = camera([100, 100], [271.0, 271.0]);
        assert_eq!(camera.zoom(), 2.0);
        camera.closer(None);
        assert_eq!(camera.zoom(), 3.0);
        camera.zoom_to(2.5, None);
        camera.further(None);
        assert_eq!(camera.zoom(), 2.0);
        for _ in 0..40 {
            camera.closer(None);
        }
        assert_eq!(camera.zoom(), 64.0);
        for _ in 0..40 {
            camera.further(None);
        }
        assert_eq!(camera.zoom(), STEPS[0]);
        camera.fit();
        assert_eq!((camera.zoom(), camera.is_fitting()), (2.0, true));
    }

    #[test]
    fn a_wheel_that_turns_by_parts_of_a_notch_adds_them_up() {
        let mut camera = camera([100, 100], [271.0, 271.0]);
        for _ in 0..3 {
            camera.turn(0.25, [0.0; 2]);
        }
        assert_eq!(camera.zoom(), 2.0);
        camera.turn(0.25, [0.0; 2]);
        assert_eq!(camera.zoom(), 3.0);
        camera.turn(-2.0, [0.0; 2]);
        assert_eq!(camera.zoom(), 1.0);
    }

    #[test]
    fn a_list_begins_at_the_top_left_and_ends_at_its_end() {
        let mut camera = Camera::list(100, 100, 2.0);
        camera.set_room([400.0, 116.0]);
        assert_eq!(camera.place(), [FREE, FREE, 200.0, 200.0]);
        camera.move_by([50.0, 50.0]);
        assert_eq!(camera.place()[..2], [FREE, FREE], "there is nothing before it");
        camera.move_by([-50.0, -900.0]);
        assert_eq!(camera.place()[..2], [FREE, 116.0 - FREE - 200.0]);
        let (at, before) = ([60.0, 40.0], seen(&camera, [60.0, 40.0]));
        camera.closer(Some(at));
        assert_eq!(seen(&camera, at)[1].round(), before[1].round());
        camera.fit();
        assert_eq!(camera.place(), [FREE, FREE, 100.0, 100.0]);
    }

    #[test]
    fn some_of_it_always_stays_in_sight() {
        let mut camera = camera([100, 100], [216.0, 216.0]);
        camera.move_by([9000.0, -9000.0]);
        let [left, top, _, height] = camera.place();
        assert_eq!(216.0 - left, IN_SIGHT);
        assert_eq!(top + height, IN_SIGHT);
    }

    #[test]
    fn is_pulled_from_where_it_was_held() {
        let mut camera = camera([100, 100], [271.0, 271.0]);
        camera.hold();
        camera.pull([0.0; 2]);
        assert!(camera.is_fitting(), "a click alone changes nothing");
        camera.pull([10.0, 0.0]);
        camera.pull([20.0, 5.0]);
        assert_eq!(camera.away, [20.0, 5.0]);
        camera.let_go();
        camera.pull([90.0, 90.0]);
        assert_eq!(camera.away, [20.0, 5.0]);
    }
}
