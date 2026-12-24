//! How the space a game draws in fits into its window.
//!
//! A game that asks for a size of its own keeps it: what it draws is stretched to
//! fill the window, in the same shape, with black bars where that leaves a gap.

use crate::paint::Area;
use crate::transform::Transform;

/// The window, and the space inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// How large the window is.
    pub window: [i32; 2],
    /// How large a space the game asked for.
    logical: Option<[i32; 2]>,
    pixel_perfect: bool,
    scale: f64,
    /// The part of the window that the game fills.
    area: Area,
}

impl View {
    /// The view of a window that the game has all of.
    pub fn new(width: i32, height: i32) -> View {
        let mut view = View {
            window: [width, height],
            logical: None,
            pixel_perfect: false,
            scale: 1.0,
            area: Area::default(),
        };
        view.fit();
        view
    }

    /// Follows the window to another size.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.window = [width, height];
        self.fit();
    }

    /// Gives the game a space of its own, or the window's again.
    pub fn set_logical(&mut self, size: Option<[i32; 2]>) {
        self.logical = size;
        self.fit();
    }

    /// Whether each of the game's pixels has to be a whole number of the window's.
    pub fn set_pixel_perfect(&mut self, enabled: bool) {
        self.pixel_perfect = enabled;
        self.fit();
    }

    /// The size of the space that the game draws in.
    pub fn size(&self) -> [i32; 2] {
        self.logical.unwrap_or(self.window)
    }

    /// How many of the window's pixels one of the game's is.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    fn fit(&mut self) {
        let [width, height] = self.window;
        self.scale = 1.0;
        self.area = Area { x: 0, y: 0, width, height };
        let Some(logical) = self.logical else { return };
        let window = self.window.map(f64::from);
        let logical = logical.map(f64::from);
        let mut scale = (window[0] / logical[0]).min(window[1] / logical[1]);
        if self.pixel_perfect && scale > 1.0 {
            scale = scale.floor();
        }
        let size = logical.map(|side| (side * scale).floor());
        self.scale = if scale > 0.0 { scale } else { 1.0 };
        self.area = Area {
            x: ((window[0] - size[0]) / 2.0).floor() as i32,
            y: ((window[1] - size[1]) / 2.0).floor() as i32,
            width: size[0] as i32,
            height: size[1] as i32,
        };
    }

    /// What everything the game draws goes through first.
    pub fn transform(&self) -> Transform {
        if self.logical.is_none() {
            return Transform::IDENTITY;
        }
        Transform::IDENTITY
            .translate(f64::from(self.area.x), f64::from(self.area.y))
            .scale(self.scale, self.scale)
    }

    /// Where a point of the window is in the game's space.
    pub fn to_game(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - f64::from(self.area.x)) / self.scale, (y - f64::from(self.area.y)) / self.scale)
    }

    /// Where a point of the game's space is in the window.
    pub fn to_window(&self, x: f64, y: f64) -> (f64, f64) {
        (x * self.scale + f64::from(self.area.x), y * self.scale + f64::from(self.area.y))
    }

    /// The bars around what the game fills.
    pub fn bars(&self) -> impl Iterator<Item = Area> {
        let [width, height] = self.window;
        let area = self.area;
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        let bars = [
            Area { x: 0, y: 0, width, height: area.y },
            Area { x: 0, y: bottom, width, height: height - bottom },
            Area { x: 0, y: area.y, width: area.x, height: area.height },
            Area { x: right, y: area.y, width: width - right, height: area.height },
        ];
        bars.into_iter().filter(|bar| bar.width > 0 && bar.height > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_space_keeps_its_shape() {
        let mut view = View::new(800, 600);
        assert_eq!(view.bars().count(), 0);
        view.set_logical(Some([320, 180]));
        assert_eq!((view.size(), view.scale()), ([320, 180], 2.5));
        assert_eq!(view.area, Area { x: 0, y: 75, width: 800, height: 450 });
        assert_eq!(view.bars().count(), 2);
        assert_eq!(view.to_game(400.0, 300.0), (160.0, 90.0));
        assert_eq!(view.to_window(160.0, 90.0), (400.0, 300.0));
        assert_eq!(view.transform().apply(0.0, 0.0), (0.0, 75.0));

        view.set_pixel_perfect(true);
        assert_eq!(view.scale(), 2.0);
        assert_eq!(view.area, Area { x: 80, y: 120, width: 640, height: 360 });
        assert_eq!(view.bars().count(), 4);

        view.set_logical(None);
        assert_eq!((view.size(), view.scale()), ([800, 600], 1.0));
    }
}
