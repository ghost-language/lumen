//! Slices, which are parts of a sprite with a name, and the picture it is drawn after.

use std::rc::Rc;

use super::document::{Document, Touch};
use super::float::{Grip, Place};
use super::image::{Area, Image, Rgba};
use super::model::Sprite;

/// How large the picture to draw after is kept at most, on a side.
const MOST: i32 = 2048;

/// A part of a sprite with a name, the same in every frame: what can be hit, or where a hand is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    /// What a game asks for.
    pub name: String,
    /// The part.
    pub area: Area,
}

/// A picture that is drawn after. It is seen under the sprite in the editor and nowhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// The picture, as large as it is.
    pub image: Rc<Image>,
    /// Where its corner is on the sprite.
    pub at: [i32; 2],
    /// How many pixels of the sprite it goes across. It always keeps its shape.
    pub width: i32,
    /// How much of it is seen, up to 255.
    pub opacity: u8,
    /// Whether it is seen at all.
    pub is_visible: bool,
}

impl Reference {
    /// A picture in the middle of a sprite, as large as fits.
    pub fn new(image: Image, whole: Area) -> Reference {
        let image = shrunk(image);
        let (w, h) = (image.width().max(1), image.height().max(1));
        let width = whole.w.min(whole.h * w / h).max(1);
        let it =
            Reference { image: Rc::new(image), at: [0, 0], width, opacity: 128, is_visible: true };
        let height = it.height();
        Reference { at: [(whole.w - width) / 2, (whole.h - height) / 2], ..it }
    }

    /// How many pixels of the sprite it goes down.
    pub fn height(&self) -> i32 {
        let (w, h) = (i64::from(self.image.width().max(1)), i64::from(self.image.height()));
        ((i64::from(self.width) * h + w / 2) / w).max(1) as i32
    }

    /// Where it is on the sprite.
    pub fn area(&self) -> Area {
        Area::new(self.at[0], self.at[1], self.width, self.height())
    }
}

/// A picture that is no larger than it has to be, with the pixels that become one mixed.
fn shrunk(image: Image) -> Image {
    let by = (image.width().max(image.height()) + MOST - 1) / MOST;
    if by < 2 {
        return image;
    }
    let mixed = |[x, y]: [i32; 2]| -> Rgba {
        let all = Area::new(x * by, y * by, by, by).pixels().map(|at| image.get(at));
        let mut sum = [0_u32; 4];
        for [r, g, b, a] in all {
            let part = [r, g, b].map(|it| u32::from(it) * u32::from(a));
            sum = [sum[0] + part[0], sum[1] + part[1], sum[2] + part[2], sum[3] + u32::from(a)];
        }
        let color = |at: usize| sum[at].checked_div(sum[3]).unwrap_or(0) as u8;
        [color(0), color(1), color(2), (sum[3] / (by * by) as u32) as u8]
    };
    Image::from_fn(image.width() / by, image.height() / by, mixed)
}

impl Sprite {
    /// A slice by its name.
    pub fn slice(&self, name: &str) -> Option<&Slice> {
        self.slices.iter().find(|it| it.name == name)
    }

    /// Changes where every slice is. Those that are nowhere on the sprite then are gone.
    pub(super) fn every_slice(&mut self, change: impl Fn(Area) -> Area) {
        let whole = self.area();
        for it in &mut self.slices {
            it.area = change(it.area).and(whole);
        }
        self.slices.retain(|it| !it.area.is_empty());
    }
}

/// How a slice is pulled: by what, from where, and where it was.
pub(super) type Pulled = (Option<Grip>, Touch, Area);

impl Document {
    /// The slice that is chosen.
    pub fn slice(&self) -> Option<usize> {
        self.slice
    }

    /// Chooses a slice.
    pub fn choose_slice(&mut self, slice: Option<usize>) {
        self.slice = slice.filter(|at| *at < self.sprite().slices.len());
        self.show();
    }

    /// The one that is chosen, with all that is known of it.
    pub fn at_slice(&self) -> Option<&Slice> {
        self.sprite().slices.get(self.slice?)
    }

    /// Changes the slice that is chosen. A number that is pulled is a single change.
    pub fn change_slice(&mut self, name: &'static str, edit: impl FnOnce(&mut Slice)) {
        let Some(at) = self.slice else { return };
        self.slide(name, |sprite| {
            let whole = sprite.area();
            if let Some(it) = sprite.slices.get_mut(at) {
                edit(it);
                it.area = within(it.area, whole);
            }
        });
    }

    /// Deletes the slice that is chosen.
    pub fn delete_slice(&mut self) -> bool {
        let Some(at) = self.slice.take() else { return false };
        self.edit("Delete Slice", |sprite| _ = sprite.slices.remove(at))
    }

    /// What the slice that is chosen would be pulled by.
    pub fn slice_grip(&self, touch: Touch) -> Option<Grip> {
        let grip = Place::of(self.at_slice()?.area).grip(touch.at, touch.reach)?;
        (grip != Grip::Turn).then_some(grip)
    }

    /// Takes hold of a slice, or begins a new one.
    pub(super) fn press_slice(&mut self, touch: Touch) -> Pulled {
        if let Some((grip, it)) = self.slice_grip(touch).zip(self.at_slice()) {
            return (Some(grip), touch, it.area);
        }
        let at = touch.pixel();
        self.choose_slice(self.sprite().slices.iter().rposition(|it| it.area.has(at)));
        match self.at_slice() {
            Some(it) => (Some(Grip::Inside), touch, it.area),
            None => (None, touch, Area::default()),
        }
    }

    /// The pointer goes on with that.
    pub(super) fn pull_slice(&mut self, (grip, from, was): Pulled, touch: Touch) {
        let whole = self.sprite().area();
        let by = [0, 1].map(|side| (touch.at[side] - from.at[side]).round() as i32);
        let area = match grip {
            None => {
                let (from, to) = (from.pixel(), touch.pixel());
                if from == to && self.slice.is_none() {
                    return;
                }
                Area::between(from, to).and(whole)
            }
            Some(Grip::Side(x, y)) => {
                let one = |side: i32, at: i32, far: i32, by: i32| match side {
                    -1 => (at + by, at + far),
                    1 => (at, at + far + by),
                    _ => (at, at + far),
                };
                let (x, y) = (one(x, was.x, was.w, by[0]), one(y, was.y, was.h, by[1]));
                let (left, top) = (x.0.min(x.1), y.0.min(y.1));
                let size = [(x.1 - x.0).abs().max(1), (y.1 - y.0).abs().max(1)];
                Area::new(left, top, size[0], size[1]).and(whole)
            }
            Some(_) => within(was.moved(by), whole),
        };
        if area.is_empty() {
            return;
        }
        match self.slice {
            Some(at) => self.sprite_mut().slices[at].area = area,
            None => {
                let is_free = |name: &String| self.sprite().slice(name).is_none();
                let name = (1..).map(|at| format!("slice{at}")).find(is_free).unwrap_or_default();
                let slices = &mut self.sprite_mut().slices;
                slices.push(Slice { name, area });
                self.slice = Some(slices.len() - 1);
            }
        }
        self.show();
    }
}

/// The same area where all of it is on the sprite.
fn within(area: Area, whole: Area) -> Area {
    let (w, h) = (area.w.clamp(1, whole.w), area.h.clamp(1, whole.h));
    Area::new(area.x.clamp(0, whole.w - w), area.y.clamp(0, whole.h - h), w, h)
}

#[cfg(test)]
mod tests {
    use super::super::tools::{Tool, Tools};
    use super::*;

    fn pull(document: &mut Document, from: [f32; 2], to: [f32; 2]) {
        let tools = Tools { tool: Tool::Slice, ..Tools::default() };
        let touch = |at| Touch { at, reach: 0.5, ..Touch::default() };
        document.press(&tools, touch(from)).unwrap();
        document.drag(&tools, touch(to));
        document.release(&tools);
    }

    fn areas(document: &Document) -> Vec<[i32; 4]> {
        let area = |it: &Slice| [it.area.x, it.area.y, it.area.w, it.area.h];
        document.sprite().slices.iter().map(area).collect()
    }

    #[test]
    fn slices_are_made_and_pulled() {
        let mut document = Document::new(Sprite::new(16, 16));
        pull(&mut document, [2.5, 2.5], [2.6, 2.5]);
        assert!(areas(&document).is_empty(), "a click makes none");
        pull(&mut document, [2.5, 2.5], [5.5, 6.5]);
        assert_eq!(areas(&document), [[2, 2, 4, 5]]);
        assert_eq!(document.at_slice().unwrap().name, "slice1");
        // By its right side, and then all of it, which can't leave the sprite.
        pull(&mut document, [6.0, 4.5], [8.0, 4.5]);
        assert_eq!(areas(&document), [[2, 2, 6, 5]]);
        pull(&mut document, [4.5, 4.5], [30.0, 5.5]);
        assert_eq!(areas(&document), [[10, 3, 6, 5]]);
        pull(&mut document, [0.5, 0.5], [1.5, 1.5]);
        assert_eq!(document.at_slice().unwrap().name, "slice2");
        assert!(document.delete_slice());
        document.undo();
        document.undo();
        assert_eq!((areas(&document).len(), document.slice()), (1, None));
    }

    #[test]
    fn slices_go_where_the_sprite_goes() {
        let mut sprite = Sprite::new(16, 8);
        sprite.slices.push(Slice { name: "head".to_owned(), area: Area::new(2, 1, 4, 3) });
        let at = |sprite: &Sprite| sprite.slice("head").map(|it| it.area);
        sprite.flip(true);
        assert_eq!(at(&sprite), Some(Area::new(10, 1, 4, 3)));
        sprite.turn();
        assert_eq!(at(&sprite), Some(Area::new(4, 10, 3, 4)));
        sprite.scale(16, 32);
        assert_eq!(at(&sprite), Some(Area::new(8, 20, 6, 8)));
        sprite.crop(Area::new(10, 18, 6, 6));
        assert_eq!(at(&sprite), Some(Area::new(0, 2, 4, 4)));
        assert!(!sprite.is_plain());
        sprite.crop(Area::new(4, 0, 2, 2));
        assert_eq!(at(&sprite), None);
    }

    #[test]
    fn a_picture_to_draw_after_fits_and_isnt_too_large() {
        let red = Image::from_fn(6000, 3000, |_| [200, 0, 0, 255]);
        let it = Reference::new(red, Area::new(0, 0, 32, 32));
        assert_eq!((it.image.width(), it.area()), (2000, Area::new(0, 8, 32, 16)));
        assert_eq!(it.image.get([5, 5]), [200, 0, 0, 255]);
    }

    #[test]
    fn what_is_pulled_is_undone_at_once() {
        let mut document = Document::new(Sprite::new(16, 16));
        pull(&mut document, [2.5, 2.5], [5.5, 6.5]);
        for x in 3..7 {
            document.change_slice("Move Slice", |it| it.area.x = x);
        }
        assert_eq!(areas(&document), [[6, 2, 4, 5]]);
        document.undo();
        assert_eq!(areas(&document), [[2, 2, 4, 5]]);
    }
}
