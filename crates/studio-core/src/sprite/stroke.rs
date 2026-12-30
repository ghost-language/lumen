//! One stroke of a brush: from where it is put down to where it is lifted.
//!
//! It remembers how often each pixel was covered, and not what that did. So a pixel that is
//! covered twice has the paint of one time, and one that turns out to be too much can be
//! uncovered again.

use std::rc::Rc;

use super::blend::Blend;
use super::draw::{Brush, is_corner, line};
use super::image::{Area, CLEAR, Image, Mask, Rgba};
use super::model::Cel;

/// What is done to a pixel that is covered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ink {
    /// Paint is laid over what is there. A colour that can't be seen erases.
    #[default]
    Paint,
    /// It gets the colour, whatever was there.
    Replace,
    /// It gets the colour, and stays as clear as it is. What is drawn keeps its shape.
    Keep,
    /// Paint goes under what is there.
    Behind,
    /// It goes to the next colour of a list, or the one before.
    Shade,
}

impl Ink {
    /// Every one, in the order they are listed.
    pub const ALL: [Ink; 5] = [Ink::Paint, Ink::Replace, Ink::Keep, Ink::Behind, Ink::Shade];

    /// What it is called, for somebody to read.
    pub fn title(self) -> &'static str {
        match self {
            Ink::Paint => "Paint",
            Ink::Replace => "Replace",
            Ink::Keep => "Lock Alpha",
            Ink::Behind => "Behind",
            Ink::Shade => "Shade",
        }
    }
}

/// What a stroke does to the pixels that it covers.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// Draws with a colour.
    Color(Ink, Rgba),
    /// Goes on in this list of colours, or back.
    Shade(Vec<Rgba>, bool),
    /// Takes away what is there.
    Erase,
    /// Puts one colour in the place of another, and leaves the rest.
    Swap(Rgba, Rgba),
    /// Mixes each with those around it.
    Blur,
    /// Puts each somewhere near.
    Jumble,
}

/// Where a stroke is repeated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Again {
    /// Mirrored from left to right. It is where a pixel and its mirror are, added up, so that the
    /// mirror can stand in the middle of a pixel or between two.
    pub across: Option<i32>,
    /// Mirrored from top to bottom.
    pub down: Option<i32>,
    /// Whether what goes over the right edge comes in at the left.
    pub tiles_across: bool,
    /// The same for the bottom and the top.
    pub tiles_down: bool,
}

/// One that is being drawn.
#[derive(Clone, Debug)]
pub struct Stroke {
    /// The cel as it was before, with room for the whole sprite.
    base: Cel,
    /// The sprite.
    area: Area,
    /// The part that it stays in, such as a tile.
    home: Area,
    mask: Option<Mask>,
    paint: Paint,
    opacity: u8,
    again: Again,
    /// How often each pixel of the sprite is covered.
    count: Vec<u16>,
    /// The colours of a brush that has its own.
    colors: Option<Vec<Rgba>>,
    /// Where it was held, and with what.
    path: Vec<([i32; 2], Rc<Brush>)>,
    is_perfect: bool,
    /// What it has changed since it was drawn last.
    dirty: Area,
}

impl Stroke {
    /// One that begins on a cel. Only what is chosen is drawn on, if anything is.
    pub fn new(cel: &Cel, area: Area, mask: Option<Mask>, paint: Paint, opacity: u8) -> Stroke {
        Stroke {
            base: cel.over(area),
            area,
            home: area,
            mask,
            paint,
            opacity,
            again: Again::default(),
            count: vec![0; (area.w * area.h) as usize],
            colors: None,
            path: Vec::new(),
            is_perfect: false,
            dirty: Area::default(),
        }
    }

    /// Has it repeated.
    pub fn again(self, again: Again) -> Stroke {
        Stroke { again, ..self }
    }

    /// Has it stay in a part of the sprite. It is mirrored and goes around in there.
    pub fn within(self, home: Area) -> Stroke {
        Stroke { home: home.and(self.area), ..self }
    }

    /// Has a line of single pixels without corners.
    pub fn perfect(self, is_perfect: bool) -> Stroke {
        Stroke { is_perfect, ..self }
    }

    /// The pixels that one of them stands for, as it is mirrored and tiled.
    fn all_of(&self, [x, y]: [i32; 2]) -> impl Iterator<Item = [i32; 2]> + use<> {
        let (home, again) = (self.home, self.again);
        // A part is mirrored in its middle, wherever the line is for all of it.
        let is_part = home != self.area;
        let across = again.across.map(|it| if is_part { 2 * home.x + home.w - 1 } else { it });
        let down = again.down.map(|it| if is_part { 2 * home.y + home.h - 1 } else { it });
        let across = [Some(x), across.map(|it| it - x)];
        let down = [Some(y), down.map(|it| it - y)];
        let all = across
            .into_iter()
            .flatten()
            .flat_map(move |x| down.into_iter().flatten().map(move |y| [x, y]));
        all.map(move |[x, y]| {
            [
                if again.tiles_across { home.x + (x - home.x).rem_euclid(home.w) } else { x },
                if again.tiles_down { home.y + (y - home.y).rem_euclid(home.h) } else { y },
            ]
        })
        .filter(move |at| home.has(*at))
    }

    /// Covers a pixel once more.
    pub fn cover(&mut self, at: [i32; 2]) {
        self.count_at(at, true, None);
    }

    /// Covers a pixel once more, with a colour of its own.
    pub fn cover_with(&mut self, at: [i32; 2], color: Rgba) {
        self.count_at(at, true, Some(color));
    }

    /// What was at a place before it.
    pub fn before(&self, at: [i32; 2]) -> Rgba {
        self.base.get(at)
    }

    fn count_at(&mut self, at: [i32; 2], is_more: bool, color: Option<Rgba>) {
        let all: Vec<_> = self.all_of(at).collect();
        for [x, y] in all {
            let place = (y * self.area.w + x) as usize;
            let count = &mut self.count[place];
            *count = if is_more { count.saturating_add(1) } else { count.saturating_sub(1) };
            if let Some(color) = color {
                let none = || vec![CLEAR; (self.area.w * self.area.h) as usize];
                self.colors.get_or_insert_with(none)[place] = color;
            }
            self.dirty = self.dirty.with(Area::new(x, y, 1, 1));
        }
    }

    /// Covers what a brush does that is held at a place.
    pub fn stamp(&mut self, at: [i32; 2], brush: &Brush) {
        self.stamp_so(at, brush, true);
    }

    fn stamp_so(&mut self, at: [i32; 2], brush: &Brush, is_more: bool) {
        for by in brush.pixels() {
            self.count_at([at[0] + by[0], at[1] + by[1]], is_more, brush.color(by));
        }
    }

    /// Goes to a place, in a line from where it was.
    pub fn go_to(&mut self, to: [i32; 2], brush: &Rc<Brush>) {
        let from = self.path.last().map(|it| it.0);
        for at in line(from.unwrap_or(to), to).into_iter().skip(usize::from(from.is_some())) {
            if let [.., (before, _), (it, _)] = self.path[..]
                && self.is_perfect
                && self.colors.is_none()
                && is_corner(before, it, at)
                && let Some((it, brush)) = self.path.pop()
            {
                self.stamp_so(it, &brush, false);
            }
            self.stamp(at, brush);
            self.path.push((at, Rc::clone(brush)));
        }
    }

    /// Where it is now.
    pub fn last(&self) -> Option<[i32; 2]> {
        self.path.last().map(|it| it.0)
    }

    /// Uncovers everything, for a shape that is another one now.
    pub fn clear(&mut self) {
        for (at, count) in self.count.iter_mut().enumerate().filter(|(_, it)| **it > 0) {
            *count = 0;
            let at = [at as i32 % self.area.w, at as i32 / self.area.w];
            self.dirty = self.dirty.with(Area::new(at[0], at[1], 1, 1));
        }
        self.path.clear();
    }

    /// Changes what it does, such as when another colour is chosen.
    pub fn set_paint(&mut self, paint: Paint) {
        self.paint = paint;
        self.dirty = self.area;
    }

    /// Draws what has changed onto the cel that is seen, and says where that is.
    pub fn draw(&mut self, seen: &mut Cel) -> Area {
        let dirty = std::mem::take(&mut self.dirty);
        if dirty.is_empty() {
            return dirty;
        }
        if seen.at != self.base.at || seen.image.area() != self.base.image.area() {
            *seen = self.base.clone();
        }
        let [x, y] = self.base.at;
        seen.image.change(dirty.moved([-x, -y]), |at, _| {
            let was = self.base.image.get(at);
            let at = [at[0] + x, at[1] + y];
            let place = (at[1] * self.area.w + at[0]) as usize;
            let is_free = self.mask.as_ref().is_none_or(|it| it.has(at));
            if self.count[place] == 0 || !is_free {
                return was;
            }
            self.paint(was, at, self.colors.as_ref().map(|it| it[place]))
        });
        dirty
    }

    /// What becomes of a pixel that is covered.
    fn paint(&self, was: Rgba, at: [i32; 2], own: Option<Rgba>) -> Rgba {
        let opacity = self.opacity;
        match &self.paint {
            Paint::Color(ink, color) => laid(*ink, was, own.unwrap_or(*color), opacity),
            Paint::Shade(list, is_on) => {
                let Some(place) = list.iter().position(|it| *it == was) else { return was };
                let next = if *is_on { place + 1 } else { place.wrapping_sub(1) };
                list.get(next).copied().unwrap_or(was)
            }
            Paint::Erase => {
                let left = super::blend::times(was[3], 255 - opacity);
                if left == 0 { CLEAR } else { [was[0], was[1], was[2], left] }
            }
            Paint::Swap(old, new) => {
                if was == *old {
                    *new
                } else {
                    was
                }
            }
            Paint::Blur => {
                let near = Area::new(at[0], at[1], 1, 1).grown(1).and(self.home);
                let mean = mean(near.pixels().map(|it| self.base.get(it)));
                // As paint over it, so that how strong it is can be chosen.
                let part = |at: usize| {
                    let (was, mean) = (i32::from(was[at]), i32::from(mean[at]));
                    (was + (mean - was) * i32::from(opacity) / 255) as u8
                };
                if was[3] == 0 {
                    [mean[0], mean[1], mean[2], part(3)]
                } else {
                    [0, 1, 2, 3].map(part)
                }
            }
            Paint::Jumble => {
                let mut chance = Chance::new((at[1] as u64) << 32 | at[0] as u64);
                let by = [chance.below(5) as i32 - 2, chance.below(5) as i32 - 2];
                let near = [at[0] + by[0], at[1] + by[1]];
                if self.home.has(near) { self.base.get(near) } else { was }
            }
        }
    }
}

/// What a colour makes of a pixel.
pub fn laid(ink: Ink, was: Rgba, color: Rgba, opacity: u8) -> Rgba {
    let faint = |it: Rgba| [it[0], it[1], it[2], super::blend::times(it[3], opacity)];
    match ink {
        Ink::Paint if color[3] == 0 => CLEAR,
        Ink::Paint | Ink::Shade => Blend::Normal.over(was, color, opacity),
        Ink::Replace => faint(color),
        Ink::Keep if was[3] == 0 => was,
        Ink::Keep => {
            let [r, g, b, _] = Blend::Normal.over([was[0], was[1], was[2], 255], color, opacity);
            [r, g, b, was[3]]
        }
        Ink::Behind => Blend::Normal.over(faint(color), was, 255),
    }
}

/// The colour that several are together. What can't be seen has no part in the colour, only in
/// how much is seen.
pub fn mean(pixels: impl Iterator<Item = Rgba>) -> Rgba {
    let (mut sum, mut seen, mut count) = ([0_u32; 3], 0_u32, 0_u32);
    for [r, g, b, a] in pixels {
        let a = u32::from(a);
        for (sum, part) in sum.iter_mut().zip([r, g, b]) {
            *sum += u32::from(part) * a;
        }
        (seen, count) = (seen + a, count + 1);
    }
    if seen == 0 {
        return CLEAR;
    }
    let [r, g, b] = sum.map(|it| ((it + seen / 2) / seen) as u8);
    [r, g, b, ((seen + count / 2) / count) as u8]
}

/// Numbers that look like chance, and are the same ones every time.
#[derive(Clone, Copy, Debug)]
pub struct Chance(u64);

impl Chance {
    /// Some that belong to a number.
    pub fn new(seed: u64) -> Chance {
        Chance(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    /// The next one, which is smaller than `most`.
    pub fn below(&mut self, most: u32) -> u32 {
        // SplitMix64, which Sebastiano Vigna gave away.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut it = self.0;
        it = (it ^ (it >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        it = (it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((it ^ (it >> 31)) % u64::from(most.max(1))) as u32
    }
}

/// An empty cel to draw on.
pub fn blank() -> Cel {
    Cel { at: [0, 0], image: Image::new(0, 0), opacity: 255 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];
    const AREA: Area = Area { x: 0, y: 0, w: 5, h: 4 };

    fn drawn(cel: &Cel) -> String {
        let dot = |at| if cel.get(at)[3] > 0 { '#' } else { '.' };
        let row = |y| (0..AREA.w).map(|x| dot([x, y])).collect::<String>();
        (0..AREA.h).map(row).collect::<Vec<_>>().join("\n")
    }

    fn one() -> Rc<Brush> {
        Rc::new(Brush::default())
    }

    fn stroke(paint: Paint, opacity: u8) -> Stroke {
        Stroke::new(&blank(), AREA, None, paint, opacity)
    }

    fn red() -> Paint {
        Paint::Color(Ink::Paint, RED)
    }

    #[test]
    fn covering_a_pixel_twice_paints_it_once() {
        let (mut stroke, mut seen) = (stroke(red(), 128), blank());
        stroke.go_to([0, 0], &one());
        stroke.go_to([3, 0], &one());
        stroke.go_to([0, 0], &one());
        assert_eq!(stroke.draw(&mut seen), Area::new(0, 0, 4, 1));
        assert_eq!(seen.get([1, 0]), [255, 0, 0, 128]);
        assert!(stroke.draw(&mut seen).is_empty(), "nothing has changed since");
    }

    #[test]
    fn a_perfect_line_has_no_corners() {
        let path = [[0, 0], [1, 0], [1, 1], [2, 1], [2, 2], [3, 2]];
        let draw = |is_perfect| {
            let (mut stroke, mut seen) = (stroke(red(), 255).perfect(is_perfect), blank());
            path.iter().for_each(|at| stroke.go_to(*at, &one()));
            stroke.draw(&mut seen);
            drawn(&seen)
        };
        assert_eq!(draw(false), "##...\n.##..\n..##.\n.....");
        assert_eq!(draw(true), "#....\n.#...\n..##.\n.....");
    }

    #[test]
    fn a_stroke_is_mirrored_and_tiled() {
        let draw = |again, at| {
            let (mut stroke, mut seen) = (stroke(red(), 255).again(again), blank());
            stroke.go_to(at, &one());
            stroke.draw(&mut seen);
            drawn(&seen)
        };
        let both = Again { across: Some(4), down: Some(3), ..Again::default() };
        assert_eq!(draw(both, [0, 1]), ".....\n#...#\n#...#\n.....");
        let tiles = Again { tiles_across: true, ..Again::default() };
        assert_eq!(draw(tiles, [-1, 1]), ".....\n....#\n.....\n.....");
        assert_eq!(draw(tiles, [1, -1]), ".....\n.....\n.....\n.....");
    }

    #[test]
    fn only_what_is_chosen_is_drawn_on_and_what_is_outside_stays() {
        let outside = Cel { at: [-2, 0], image: Image::from_fn(1, 1, |_| BLUE), opacity: 255 };
        let mask = Mask::all(Area::new(1, 0, 2, 9));
        let mut stroke = Stroke::new(&outside, AREA, Some(mask), red(), 255);
        let mut seen = outside.clone();
        stroke.go_to([0, 0], &one());
        stroke.go_to([4, 0], &one());
        stroke.draw(&mut seen);
        assert_eq!(drawn(&seen), ".##..\n.....\n.....\n.....");
        assert_eq!(seen.get([-2, 0]), BLUE);
        stroke.clear();
        stroke.draw(&mut seen);
        assert_eq!(seen.bounds(), Area::new(-2, 0, 1, 1));
    }

    #[test]
    fn every_ink_does_what_it_says() {
        let half = [0, 0, 255, 128];
        assert_eq!(laid(Ink::Paint, half, RED, 255), RED);
        assert_eq!(laid(Ink::Paint, half, CLEAR, 255), CLEAR);
        assert_eq!(laid(Ink::Replace, BLUE, RED, 128), [255, 0, 0, 128]);
        assert_eq!(laid(Ink::Keep, half, RED, 255), [255, 0, 0, 128]);
        assert_eq!(laid(Ink::Keep, CLEAR, RED, 255), CLEAR);
        assert_eq!(laid(Ink::Behind, BLUE, RED, 255), BLUE);
        assert_eq!(laid(Ink::Behind, half, RED, 255), [127, 0, 128, 255]);
        let on = |paint, was| stroke(paint, 255).paint(was, [0, 0], None);
        assert_eq!(on(Paint::Shade(vec![RED, BLUE], true), RED), BLUE);
        assert_eq!(on(Paint::Shade(vec![RED, BLUE], true), BLUE), BLUE, "it is the last");
        assert_eq!(on(Paint::Shade(vec![RED, BLUE], false), RED), RED);
        assert_eq!(on(Paint::Swap(RED, BLUE), RED), BLUE);
        assert_eq!(on(Paint::Swap(RED, BLUE), half), half);
        assert_eq!(on(Paint::Erase, RED), CLEAR);
        assert_eq!(stroke(Paint::Erase, 128).paint(RED, [0, 0], None), [255, 0, 0, 127]);
    }

    #[test]
    fn colors_are_mixed_by_how_much_they_are_seen() {
        assert_eq!(mean([RED, CLEAR].into_iter()), [255, 0, 0, 128]);
        assert_eq!(mean([RED, BLUE].into_iter()), [128, 0, 128, 255]);
        assert_eq!(mean([CLEAR; 3].into_iter()), CLEAR);
        let mut chance = Chance::new(1);
        let some: Vec<u32> = (0..100).map(|_| chance.below(5)).collect();
        assert!((0..5).all(|it| some.contains(&it)) && some.iter().all(|it| *it < 5));
    }
}
