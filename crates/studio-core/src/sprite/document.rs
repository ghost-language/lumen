//! A sprite that is open: what is chosen in it, what was done to it, and what the pointer does.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::draw::{self, Brush, Tip};
use super::float::{Float, Grip, Held, Place};
use super::image::{Area, CLEAR, Image, Join, Mask, Rgba};
use super::lattice::Lattice;
use super::model::{Begin, Cel, Id, Sprite};
use super::slices::Pulled;
use super::stroke::{Chance, Ink, Paint, Stroke, blank};
use super::tools::{Tool, Tools};

/// How fast a line of a contour or polygon ends where it began, in pixels of the sprite.
const CLOSE: i32 = 1;

/// How long after a value was pulled the next change of it is still the same one.
const TOGETHER: Duration = Duration::from_millis(800);

/// Where the pointer is, and what is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// The place on the sprite, in its pixels and parts of them.
    pub at: [f32; 2],
    /// Whether it is the right button, which has the other colour.
    pub is_other: bool,
    /// The keys.
    pub held: Held,
    /// Whether what is drawn is moved as a whole, and not changed.
    pub is_moving: bool,
    /// How hard a pen is pressed, from 0 to 1.
    pub pressure: Option<f32>,
    /// How far from a grip it can be, in pixels of the sprite.
    pub reach: f32,
}

impl Touch {
    /// The pixel it is on.
    pub fn pixel(&self) -> [i32; 2] {
        self.at.map(|it| it.floor() as i32)
    }
}

/// What undo goes back to.
#[derive(Clone, Debug, PartialEq)]
struct State {
    sprite: Sprite,
    chosen: Option<Mask>,
    float: Option<Float>,
    layer: Id,
    frame: usize,
}

impl State {
    /// Whether nothing was done between the two. Going to another layer or frame is nothing.
    fn is_like(&self, other: &State) -> bool {
        self.sprite == other.sprite && self.chosen == other.chosen && self.float == other.float
    }
}

struct Step {
    name: &'static str,
    /// Tells it from every other, so that it is known which one was saved.
    number: u64,
    /// What was before it. While it is undone it is what was after it.
    state: State,
}

/// Something that was copied.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The pixels.
    pub image: Image,
    /// Which of them are in it.
    pub mask: Mask,
    /// Where it was.
    pub at: [i32; 2],
}

/// Cels that are chosen in the timeline, from one corner to the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    /// The layers.
    pub layers: Vec<Id>,
    /// The first frame.
    pub from: usize,
    /// The last one, which is in it too.
    pub to: usize,
}

/// What the pointer is in the middle of.
enum Busy {
    /// A stroke that goes on for as long as the button is held.
    Stroke(Stroke, Freehand),
    /// A shape between where it was pressed and where it is.
    Shape(Stroke, [i32; 2], [i32; 2]),
    /// Lines from corner to corner, which are drawn or chosen.
    Corners(Option<Stroke>, Vec<[i32; 2]>, bool),
    /// A curve, and how often it was bent.
    Curve(Stroke, [[i32; 2]; 4], u8),
    /// Pixels that are being chosen.
    Choose(Choose),
    /// Cels that are moved, and where each was.
    Cels([f32; 2], Vec<(usize, usize, [i32; 2])>),
    /// What is in a tile, which is moved in it, and the cel as it was.
    Tile([f32; 2], Area, Cel),
    /// A piece that is pulled.
    Pull(Grip, [f32; 2], Place),
    /// A slice that is made or pulled.
    Slice(Pulled),
    /// A colour that is looked for.
    Pick,
}

/// How a stroke is drawn that goes on.
struct Freehand {
    brush: Rc<Brush>,
    /// Where the brush is, which can be behind the pointer.
    at: [f32; 2],
    /// Whether what it went around is filled in the end.
    is_contour: bool,
    corners: Vec<[i32; 2]>,
    chance: Chance,
}

struct Choose {
    tool: Tool,
    from: [i32; 2],
    to: [i32; 2],
    path: Vec<[i32; 2]>,
    before: Option<Mask>,
    join: Join,
}

/// A sprite that is open.
pub struct Document {
    now: State,
    past: Vec<Step>,
    future: Vec<Step>,
    next: u64,
    /// The number of the last step when it was saved.
    saved: Option<u64>,
    /// What was chosen last, to choose it again.
    last_chosen: Option<Mask>,
    /// The cels that are chosen in the timeline.
    picked: Option<Picked>,
    busy: Option<(State, Busy)>,
    /// What was there before something was tried out.
    trying: Option<State>,
    /// Where the last stroke ended.
    last_at: Option<[i32; 2]>,
    /// What looks different since that was asked last.
    changed: Area,
    /// Counts up with each change that can be seen.
    revision: u64,
    /// Where its tiles are, if it is a sheet of them.
    lattice: Option<Lattice>,
    /// The slice that is chosen.
    pub(super) slice: Option<usize>,
    /// When a value was pulled last.
    sliding: Option<Instant>,
}

impl Document {
    /// One with a sprite that was just read or made.
    pub fn new(sprite: Sprite) -> Document {
        let layer = sprite.layers.iter().rev().find(|it| !it.is_group).map_or(0, |it| it.id);
        let changed = sprite.area();
        Document {
            now: State { sprite, chosen: None, float: None, layer, frame: 0 },
            past: Vec::new(),
            future: Vec::new(),
            next: 1,
            saved: Some(0),
            last_chosen: None,
            picked: None,
            busy: None,
            trying: None,
            last_at: None,
            changed,
            revision: 1,
            lattice: None,
            slice: None,
            sliding: None,
        }
    }

    /// Where its tiles are, if it is a sheet of them.
    pub fn lattice(&self) -> Option<Lattice> {
        self.lattice
    }

    /// Says where its tiles are, or that it has none.
    pub fn set_lattice(&mut self, lattice: Option<Lattice>) {
        self.lattice = lattice;
    }

    /// The part that drawing stays in which begins at a pixel: a tile, or everything.
    pub fn home(&self, tools: &Tools, at: [i32; 2]) -> Area {
        let whole = self.now.sprite.area();
        let lattice = self.lattice.filter(|_| tools.is_in_tile);
        lattice.and_then(|it| Some(it.area(it.at(at, whole)?))).unwrap_or(whole)
    }

    /// The sprite as it is seen.
    pub fn sprite(&self) -> &Sprite {
        &self.now.sprite
    }

    /// Where the layer is that is drawn on.
    pub fn layer(&self) -> usize {
        self.now.sprite.place(self.now.layer).unwrap_or(0)
    }

    /// The frame that is seen.
    pub fn frame(&self) -> usize {
        self.now.frame
    }

    /// The pixels that are chosen, if any are.
    pub fn chosen(&self) -> Option<&Mask> {
        self.now.chosen.as_ref()
    }

    /// The cels that are chosen in the timeline.
    pub fn picked(&self) -> Option<&Picked> {
        self.picked.as_ref()
    }

    /// Counts up with each change that can be seen.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What looks different since this was asked last.
    pub fn take_changed(&mut self) -> Area {
        std::mem::take(&mut self.changed)
    }

    fn touch(&mut self, area: Area) {
        self.changed = self.changed.with(area);
        self.revision += 1;
    }

    pub(super) fn sprite_mut(&mut self) -> &mut Sprite {
        &mut self.now.sprite
    }

    /// Says that something over the pixels looks different.
    pub(super) fn show(&mut self) {
        self.revision += 1;
    }

    fn touch_all(&mut self) {
        self.touch(self.now.sprite.area());
    }

    /// Goes to a layer.
    pub fn go_to_layer(&mut self, layer: usize) {
        if let Some(id) = self.now.sprite.layers.get(layer).map(|it| it.id)
            && id != self.now.layer
        {
            self.settle();
            self.now.layer = id;
            self.revision += 1;
        }
    }

    /// Goes to a frame. After the last comes the first.
    pub fn go_to_frame(&mut self, frame: usize) {
        if frame != self.now.frame && frame < self.now.sprite.frames.len() {
            self.settle();
            self.now.frame = frame;
            self.touch_all();
        }
    }

    /// Goes to the next frame, or the one before.
    pub fn step(&mut self, is_forward: bool) {
        let count = self.now.sprite.frames.len();
        self.go_to_frame((self.now.frame + if is_forward { 1 } else { count - 1 }) % count);
    }

    /// Chooses cels in the timeline.
    pub fn pick(&mut self, picked: Option<Picked>) {
        self.picked = picked;
        self.revision += 1;
    }

    /// The cels that something is done to: those that are picked, or the one that is seen. Those
    /// that can't be drawn on aren't among them, and one that several frames show is once.
    pub fn scope(&self) -> Vec<(usize, usize)> {
        let sprite = &self.now.sprite;
        let places: Vec<(usize, usize)> = match &self.picked {
            Some(picked) => {
                let layers = picked.layers.iter().filter_map(|id| sprite.place(*id));
                let frames = picked.from..=picked.to.min(sprite.frames.len() - 1);
                layers.flat_map(|layer| frames.clone().map(move |at| (layer, at))).collect()
            }
            None => vec![(self.layer(), self.now.frame)],
        };
        let mut seen = HashSet::new();
        let is_new = |id: Option<Id>| id.is_some_and(|id| seen.insert(id));
        let mut is_new = is_new;
        let free = places.into_iter().filter(|it| sprite.is_free(it.0));
        free.filter(|(layer, frame)| is_new(sprite.cel_id(*layer, *frame))).collect()
    }

    // Undo.

    /// Whether something was done since it was saved.
    pub fn is_changed(&self) -> bool {
        self.saved != Some(self.past.last().map_or(0, |it| it.number))
    }

    /// Says that it is saved as it is now.
    pub fn set_saved(&mut self) {
        self.saved = Some(self.past.last().map_or(0, |it| it.number));
    }

    /// Says that it isn't saved as it is, however far it is undone.
    pub fn set_unsaved(&mut self) {
        self.saved = None;
    }

    /// What undo would undo.
    pub fn can_undo(&self) -> Option<&'static str> {
        self.past.last().map(|it| it.name)
    }

    /// What redo would do again.
    pub fn can_redo(&self) -> Option<&'static str> {
        self.future.last().map(|it| it.name)
    }

    /// Takes back what was done last.
    pub fn undo(&mut self) {
        self.go(true);
    }

    /// Does again what was taken back last.
    pub fn redo(&mut self) {
        self.go(false);
    }

    fn go(&mut self, is_back: bool) {
        // Something that isn't done yet is what somebody wants to have back.
        if self.busy.is_some() || self.trying.is_some() {
            return self.cancel();
        }
        let (from, to) = if is_back {
            (&mut self.past, &mut self.future)
        } else {
            (&mut self.future, &mut self.past)
        };
        self.sliding = None;
        let Some(mut step) = from.pop() else { return };
        std::mem::swap(&mut step.state, &mut self.now);
        to.push(step);
        self.after_change();
    }

    fn after_change(&mut self) {
        let sprite = &self.now.sprite;
        self.now.frame = self.now.frame.min(sprite.frames.len() - 1);
        if sprite.place(self.now.layer).is_none() {
            self.now.layer = sprite.layers.last().map_or(0, |it| it.id);
        }
        self.slice = self.slice.filter(|at| *at < sprite.slices.len());
        if let Some(picked) = &mut self.picked {
            picked.layers.retain(|id| sprite.place(*id).is_some());
            picked.to = picked.to.min(sprite.frames.len() - 1);
            if picked.layers.is_empty() || picked.from > picked.to {
                self.picked = None;
            }
        }
        self.touch_all();
    }

    /// Remembers what was before, if it is another now. Says whether it is.
    fn remember(&mut self, name: &'static str, before: State) -> bool {
        if before.is_like(&self.now) {
            return false;
        }
        if let Some(chosen) = &self.now.chosen {
            self.last_chosen = Some(chosen.clone());
        }
        self.past.push(Step { name, number: self.next, state: before });
        self.next += 1;
        self.future.clear();
        self.sliding = None;
        self.after_change();
        true
    }

    /// Leaves only what is in an area, with nothing chosen any more. It is taken back at once.
    pub fn crop(&mut self, area: Area) {
        self.settle();
        let before = self.now.clone();
        self.now.sprite.crop(area);
        self.now.chosen = None;
        self.remember("Crop", before);
    }

    /// The same for a value that is pulled, which is a single change for as long as it goes on.
    pub fn slide(&mut self, name: &'static str, edit: impl FnOnce(&mut Sprite)) {
        self.settle();
        let before = self.now.clone();
        edit(&mut self.now.sprite);
        if before.is_like(&self.now) {
            return;
        }
        let goes_on = self.sliding.is_some_and(|it| it.elapsed() < TOGETHER);
        let number = self.next;
        match self.past.last_mut().filter(|it| goes_on && it.name == name) {
            Some(step) => {
                (step.number, self.next) = (number, number + 1);
                self.after_change();
            }
            None => _ = self.remember(name, before),
        }
        self.sliding = Some(Instant::now());
    }

    /// Does something to the sprite that can be undone. Says whether it made a difference.
    pub fn edit(&mut self, name: &'static str, edit: impl FnOnce(&mut Sprite)) -> bool {
        self.settle();
        let before = self.now.clone();
        edit(&mut self.now.sprite);
        self.remember(name, before)
    }

    /// Lays pictures on the layer that is drawn on, each over what is at its place, after making
    /// the sprite as high as it has to be for them.
    pub fn paint_in<T>(
        &mut self,
        height: i32,
        places: &[Area],
        images: &[(T, Image)],
    ) -> Result<(), String> {
        self.finish();
        let (layer, frame) = (self.free_layer()?, self.frame());
        self.edit("Auto Tiles", |sprite| {
            let area = sprite.area();
            let area = Area::new(0, 0, area.w, area.h.max(height));
            sprite.crop(area);
            let none = Cel { at: [0, 0], image: Image::new(0, 0), opacity: 255 };
            let mut cel = sprite.cel(layer, frame).map_or(none, |it| (**it).clone()).over(area);
            for (place, (_, image)) in places.iter().zip(images) {
                let to = place.moved([-cel.at[0], -cel.at[1]]);
                cel.image.change(to, |[x, y], _| image.get([x - to.x, y - to.y]));
            }
            sprite.put(layer, frame, cel);
        });
        Ok(())
    }

    /// Ends what isn't done yet, as it is.
    pub fn settle(&mut self) {
        self.finish();
        self.trying = None;
        self.now.float = None;
    }

    /// Ends what isn't done yet, as if it had never begun.
    pub fn cancel(&mut self) {
        if let Some(before) = self.busy.take().map(|it| it.0).or(self.trying.take()) {
            self.now = before;
            self.after_change();
        }
    }

    /// Whether the pointer is in the middle of something.
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    /// Whether it is something that goes on after the button is lifted, such as a polygon.
    pub fn is_waiting(&self) -> bool {
        matches!(self.busy, Some((_, Busy::Corners(..) | Busy::Curve(..))))
    }

    // What is chosen.

    /// Chooses pixels, or none.
    pub fn choose(&mut self, mask: Option<Mask>) {
        let step = if mask.is_some() { "Selection" } else { "Deselect" };
        self.choose_as(step, mask);
    }

    fn choose_as(&mut self, step: &'static str, mask: Option<Mask>) {
        self.settle();
        let before = self.now.clone();
        self.now.chosen = mask.filter(|it| !it.is_empty());
        self.remember(step, before);
    }

    /// Chooses all of them.
    pub fn choose_all(&mut self) {
        self.choose_as("Select All", Some(Mask::all(self.now.sprite.area())));
    }

    /// Chooses those again that were chosen last.
    pub fn choose_again(&mut self) {
        if self.now.chosen.is_none() {
            self.choose_as("Reselect", self.last_chosen.clone());
        }
    }

    /// Chooses those that aren't.
    pub fn invert(&mut self) {
        let whole = self.now.sprite.area();
        let mask = self.now.chosen.as_ref().map_or(Mask::all(whole), |it| it.inverted(whole));
        self.choose_as("Invert Selection", Some(mask));
    }

    /// Chooses what is drawn on a layer.
    pub fn choose_drawn(&mut self, layer: usize, join: Join) {
        let Some(cel) = self.now.sprite.cel(layer, self.now.frame).cloned() else { return };
        let mask = Mask::from_fn(cel.area().and(self.now.sprite.area()), |at| cel.get(at)[3] > 0);
        self.choose(Some(joined(self.now.chosen.as_ref(), &mask, join)));
    }

    /// Chooses so many more pixels all around, or fewer.
    pub fn grow(&mut self, by: i32) {
        if let Some(mask) = &self.now.chosen {
            self.choose(Some(
                mask.grown(by).joined(&Mask::all(self.now.sprite.area()), Join::Both),
            ));
        }
    }

    // A piece that is moved.

    /// Where the box is that what is chosen can be pulled by.
    pub fn frame_of_chosen(&self) -> Option<Place> {
        let chosen = || self.now.chosen.as_ref().map(|it| Place::of(it.area()));
        self.now.float.as_ref().map(|it| it.place).or_else(chosen)
    }

    /// Whether a piece is lifted.
    pub fn is_lifted(&self) -> bool {
        self.now.float.is_some()
    }

    /// Lifts what is chosen from its layer, or a copy of it. Says why it can't.
    fn lift(&mut self, is_copy: bool, is_smooth: bool) -> Result<(), String> {
        if self.now.float.is_some() && !is_copy {
            return Ok(());
        }
        self.now.float = None;
        let layer = self.free_layer()?;
        let Some(mask) = self.now.chosen.clone() else { return Ok(()) };
        let whole = self.now.sprite.area().with(mask.area());
        let cel = self.now.sprite.cel(layer, self.now.frame);
        let cel = cel.map_or_else(blank, |it| (**it).clone()).over(whole);
        let clip = clip_of(&mask, |at| cel.get(at));
        let mut under = cel;
        if !is_copy {
            let [x, y] = under.at;
            under.image.change(mask.area().moved([-x, -y]), |at, was| {
                if mask.has([at[0] + x, at[1] + y]) { CLEAR } else { was }
            });
        }
        self.now.float = Some(self.float(clip, under, is_smooth));
        self.lay();
        Ok(())
    }

    fn float(&self, clip: Clip, under: Cel, is_smooth: bool) -> Float {
        let place = Place::of(clip.image.area().moved(clip.at));
        let (layer, frame) = (self.now.layer, self.now.frame);
        Float { layer, frame, under, image: clip.image, mask: clip.mask, place, is_smooth }
    }

    /// Draws the piece where it is.
    fn lay(&mut self) {
        let Some(float) = &self.now.float else { return };
        let whole = self.now.sprite.area();
        let (cel, mask) = float.laid(whole);
        let (layer, frame) = (self.now.sprite.place(float.layer), float.frame);
        if let Some(layer) = layer {
            self.now.sprite.put(layer, frame, cel);
        }
        self.now.chosen = Some(mask).filter(|it| !it.is_empty());
        self.touch_all();
    }

    /// Moves, turns or flips what is chosen, or all of the cel.
    pub fn transform(
        &mut self,
        name: &'static str,
        is_smooth: bool,
        change: impl FnOnce(Place) -> Place,
    ) -> Result<(), String> {
        self.finish();
        let before = self.now.clone();
        let had_none = self.now.chosen.is_none();
        if had_none {
            let cel = self.now.sprite.cel(self.layer(), self.now.frame);
            let bounds = cel.map(|it| it.bounds()).filter(|it| !it.is_empty());
            let Some(bounds) = bounds else { return Ok(()) };
            self.now.chosen = Some(Mask::all(bounds));
        }
        if let Err(why) = self.lift(false, is_smooth) {
            self.now = before;
            return Err(why);
        }
        if let Some(float) = &mut self.now.float {
            float.place = change(float.place).on_pixels();
        }
        self.lay();
        if had_none {
            (self.now.float, self.now.chosen) = (None, None);
        }
        self.remember(name, before);
        Ok(())
    }

    /// Moves what is chosen, or the cels that are picked.
    pub fn nudge(&mut self, by: [i32; 2]) -> Result<(), String> {
        if self.now.chosen.is_some() {
            let by = by.map(|it| it as f32);
            return self.transform("Move", true, |place| Place {
                middle: [place.middle[0] + by[0], place.middle[1] + by[1]],
                ..place
            });
        }
        self.free_layer()?;
        let places = self.scope();
        self.edit("Move", |sprite| {
            for (layer, frame) in places {
                move_cel(sprite, layer, frame, None, by);
            }
        });
        Ok(())
    }

    // Copying.

    /// What is chosen on the layer, or on all of them.
    pub fn copy(&self, is_all: bool) -> Option<Clip> {
        let sprite = &self.now.sprite;
        let whole = Mask::all(sprite.area());
        let mask = self.now.chosen.as_ref().unwrap_or(&whole);
        if is_all {
            let image = sprite.flatten(self.now.frame, sprite.area());
            return Some(clip_of(mask, |at| image.get(at)));
        }
        let cel = sprite.cel(self.layer(), self.now.frame)?;
        // Without a choice it is all that is drawn there.
        let drawn = Mask::all(cel.bounds());
        let mask = if self.now.chosen.is_some() { mask } else { &drawn };
        (!mask.is_empty()).then(|| clip_of(mask, |at| cel.get(at)))
    }

    /// Takes away what is chosen, or all of the cels that are picked.
    pub fn delete(&mut self) -> Result<(), String> {
        self.take_away("Delete")
    }

    /// The same, for what was copied before.
    pub fn cut(&mut self) -> Result<(), String> {
        self.take_away("Cut")
    }

    fn take_away(&mut self, step: &'static str) -> Result<(), String> {
        self.free_layer()?;
        let mask = self.now.chosen.clone();
        let places = self.scope();
        self.edit(step, |sprite| {
            for (layer, frame) in places {
                match &mask {
                    Some(mask) => change_cel(sprite, layer, frame, Some(mask), &|_, _| CLEAR),
                    None => sprite.take(layer, frame),
                }
            }
        });
        Ok(())
    }

    /// Puts in what was copied, as a piece that can be moved. It goes where it was, if that is
    /// on the sprite, and into its middle otherwise.
    pub fn paste(&mut self, clip: &Clip) -> Result<(), String> {
        self.settle();
        let before = self.now.clone();
        let layer = self.free_layer()?;
        let whole = self.now.sprite.area();
        let mut clip = clip.clone();
        if clip.image.area().moved(clip.at).and(whole).is_empty() {
            clip.at = [(whole.w - clip.image.width()) / 2, (whole.h - clip.image.height()) / 2];
        }
        let cel = self.now.sprite.cel(layer, self.now.frame);
        let under = cel.map_or_else(blank, |it| (**it).clone());
        self.now.float = Some(self.float(clip, under, true));
        self.lay();
        self.remember("Paste", before);
        Ok(())
    }

    // Changing colours.

    /// Shows what a change would do to every pixel, without doing it yet. Whatever was tried
    /// before is taken back first.
    pub fn try_out(&mut self, change: &dyn Fn([i32; 2], Rgba) -> Rgba) {
        self.try_edit(|sprite, places, mask| {
            for (layer, frame) in places {
                change_cel(sprite, *layer, *frame, mask, change);
            }
        });
    }

    /// The same for anything that is done to cels.
    pub fn try_edit(&mut self, edit: impl FnOnce(&mut Sprite, &[(usize, usize)], Option<&Mask>)) {
        self.finish();
        match &self.trying {
            Some(before) => self.now = before.clone(),
            None => {
                self.now.float = None;
                self.trying = Some(self.now.clone());
            }
        }
        let places = self.scope();
        let mask = self.now.chosen.clone();
        edit(&mut self.now.sprite, &places, mask.as_ref());
        self.after_change();
    }

    /// Does what was tried out.
    pub fn keep(&mut self, name: &'static str) {
        if let Some(before) = self.trying.take() {
            self.remember(name, before);
        }
    }

    // The pointer.

    fn free_layer(&self) -> Result<usize, String> {
        let (layer, sprite) = (self.layer(), &self.now.sprite);
        let it = &sprite.layers[layer];
        if it.is_group {
            Err(format!("`{}` is a group, and can't be drawn on", it.name))
        } else if !sprite.is_free(layer) {
            Err(format!("`{}` is locked", it.name))
        } else if !sprite.is_seen(layer) {
            Err(format!("`{}` is hidden", it.name))
        } else {
            Ok(layer)
        }
    }

    /// The colour at a place, of the layer or of all of them.
    pub fn color_at(&self, at: [i32; 2], is_all: bool) -> Rgba {
        let sprite = &self.now.sprite;
        if is_all {
            let area = Area::new(at[0], at[1], 1, 1);
            return sprite.flatten(self.now.frame, area).get([0, 0]);
        }
        sprite.cel(self.layer(), self.now.frame).map_or(CLEAR, |it| it.get(at))
    }

    fn stroke(&self, tools: &Tools, touch: Touch) -> Result<Stroke, String> {
        let layer = self.free_layer()?;
        let (one, other) =
            if touch.is_other { (tools.back, tools.front) } else { (tools.front, tools.back) };
        let paint = match tools.tool {
            Tool::Eraser if touch.is_other => Paint::Swap(tools.front, tools.back),
            Tool::Eraser => Paint::Erase,
            Tool::Blur => Paint::Blur,
            Tool::Jumble => Paint::Jumble,
            _ if tools.ink == Ink::Shade => {
                if tools.shades.len() < 2 {
                    return Err("select the colors to shade with in the palette first".to_owned());
                }
                Paint::Shade(tools.shades.clone(), !touch.is_other)
            }
            _ => Paint::Color(tools.ink, one),
        };
        _ = other;
        let cel = self.now.sprite.cel(layer, self.now.frame);
        let cel = cel.map_or_else(blank, |it| (**it).clone());
        let area = self.now.sprite.area();
        let stroke = Stroke::new(&cel, area, self.now.chosen.clone(), paint, tools.opacity)
            .within(self.home(tools, touch.pixel()));
        // What is poured goes where it goes, and isn't mirrored.
        let is_repeated = tools.tool.has_brush();
        Ok(if is_repeated { stroke.again(tools.again) } else { stroke })
    }

    /// Draws what has changed of a stroke.
    fn draw(&mut self, stroke: &mut Stroke) {
        let (layer, frame) = (self.layer(), self.now.frame);
        let cel = self.now.sprite.cel(layer, frame);
        let mut cel = cel.map_or_else(blank, |it| (**it).clone());
        let area = stroke.draw(&mut cel);
        if !area.is_empty() {
            self.now.sprite.put(layer, frame, cel);
            self.touch(area);
        }
    }

    /// The pointer is pressed. Says why nothing can be done here.
    pub fn press(&mut self, tools: &Tools, touch: Touch) -> Result<(), String> {
        if self.is_waiting() {
            self.hover(tools, touch);
            self.press_again();
            return Ok(());
        }
        self.finish();
        self.trying = None;
        let at = touch.pixel();
        // What is chosen can be pulled, by the tools that choose and the one that moves.
        let grip = self.grip_at(tools, touch);
        if !touch.is_other
            && let Some(grip) = grip
            && let Some(place) = self.frame_of_chosen()
        {
            let before = self.now.clone();
            let is_copy = grip == Grip::Inside && touch.held.cmd;
            self.lift(is_copy, tools.is_smooth).inspect_err(|_| self.now = before.clone())?;
            self.busy = Some((before, Busy::Pull(grip, touch.at, place)));
            return Ok(());
        }
        if self.now.float.is_some() {
            // A click beside it only lets it down.
            self.now.float = None;
            if tools.tool.selects() || tools.tool == Tool::Move {
                let before = self.now.clone();
                self.now.chosen = None;
                self.remember("Selection", before);
                return Ok(());
            }
        }
        let before = self.now.clone();
        let busy = match tools.tool {
            Tool::Hand | Tool::Zoom | Tool::Text => return Ok(()),
            Tool::Slice => Busy::Slice(self.press_slice(touch)),
            Tool::Picker => Busy::Pick,
            Tool::Move => {
                if (tools.is_auto || touch.held.cmd)
                    && let Some(layer) = self.layer_at(at)
                {
                    self.go_to_layer(layer);
                }
                self.free_layer()?;
                // Nobody moves a whole sheet, so it is the tile that moves.
                let home = self.home(tools, at);
                if home != self.now.sprite.area() {
                    let cel = self.now.sprite.cel(self.layer(), self.now.frame);
                    let cel = cel.map_or_else(blank, |it| (**it).clone());
                    let cel = cel.over(self.now.sprite.area());
                    self.busy = Some((before, Busy::Tile(touch.at, home, cel)));
                    return Ok(());
                }
                let places = self.scope().into_iter();
                let cels = places.filter_map(|(layer, frame)| {
                    Some((layer, frame, self.now.sprite.cel(layer, frame)?.at))
                });
                Busy::Cels(touch.at, cels.collect())
            }
            Tool::Wand => {
                let mask = self.flood(tools, at);
                let join = joining(tools.join, touch);
                self.now.chosen =
                    Some(joined(self.now.chosen.as_ref(), &mask, join)).filter(|it| !it.is_empty());
                self.remember("Selection", before);
                return Ok(());
            }
            Tool::SelectPolygon => Busy::Corners(None, vec![at, at], false),
            tool if tool.selects() => {
                let (chosen, join) = (self.now.chosen.clone(), joining(tools.join, touch));
                let choose =
                    Choose { tool, from: at, to: at, path: vec![at], before: chosen, join };
                self.choose_shape(&choose, tools, touch);
                Busy::Choose(choose)
            }
            Tool::Fill => {
                let mut stroke = self.stroke(tools, touch)?;
                let mask = self.flood(tools, at);
                mask.area().pixels().filter(|it| mask.has(*it)).for_each(|it| stroke.cover(it));
                self.draw(&mut stroke);
                self.remember("Fill", before);
                return Ok(());
            }
            Tool::Polygon => Busy::Corners(Some(self.stroke(tools, touch)?), vec![at, at], false),
            Tool::Curve => Busy::Curve(self.stroke(tools, touch)?, [at; 4], 0),
            Tool::Line | Tool::Rectangle | Tool::Ellipse | Tool::Gradient => {
                Busy::Shape(self.stroke(tools, touch)?, at, at)
            }
            Tool::Pencil
            | Tool::Spray
            | Tool::Eraser
            | Tool::Contour
            | Tool::Blur
            | Tool::Jumble
            | Tool::Select
            | Tool::SelectEllipse
            | Tool::Lasso => {
                let brush = brush_for(tools, touch);
                let is_thin = brush.size == 1 && !matches!(brush.tip, Tip::Picture(_));
                let stroke = self.stroke(tools, touch)?.perfect(tools.is_perfect && is_thin);
                let hand = Freehand {
                    brush,
                    at: touch.at,
                    is_contour: tools.tool == Tool::Contour,
                    corners: Vec::new(),
                    chance: Chance::new(self.next),
                };
                Busy::Stroke(stroke, hand)
            }
        };
        self.busy = Some((before, busy));
        // A line goes on from where the last one ended.
        if touch.held.shift
            && let Some(from) = self.last_at
            && matches!(tools.tool, Tool::Pencil | Tool::Eraser)
            && let Some((_, Busy::Stroke(stroke, hand))) = &mut self.busy
        {
            stroke.go_to(from, &hand.brush);
            if touch.held.cmd {
                let to = draw::even(from, at);
                hand.at = to.map(|it| it as f32 + 0.5);
                stroke.go_to(to, &hand.brush);
            }
        }
        self.drag(tools, touch);
        Ok(())
    }

    /// The pointer goes somewhere while it is pressed.
    pub fn drag(&mut self, tools: &Tools, touch: Touch) {
        let at = touch.pixel();
        let Some((before, mut busy)) = self.busy.take() else { return };
        match &mut busy {
            Busy::Stroke(stroke, hand) => {
                if tools.is_pressed && touch.pressure.is_some() {
                    hand.brush = brush_for(tools, touch);
                }
                if tools.tool == Tool::Spray {
                    hand.at = touch.at;
                    spray(stroke, hand, tools, 1);
                } else {
                    let by = [touch.at[0] - hand.at[0], touch.at[1] - hand.at[1]];
                    let far = by[0].hypot(by[1]);
                    // As on a string that is so long: it only follows once that is tight.
                    let part = if far > tools.calm { 1.0 - tools.calm / far } else { 0.0 };
                    let is_even = touch.held.shift && touch.held.cmd && stroke.last().is_some();
                    if (part > 0.0 || stroke.last().is_none()) && !is_even {
                        hand.at = [hand.at[0] + by[0] * part, hand.at[1] + by[1] * part];
                    }
                    let to = hand.at.map(|it| it.floor() as i32);
                    stroke.go_to(to, &hand.brush);
                    if hand.corners.last() != Some(&to) {
                        hand.corners.push(to);
                    }
                }
                self.draw(stroke);
            }
            Busy::Shape(stroke, from, to) => {
                if touch.is_moving {
                    let by = [at[0] - to[0], at[1] - to[1]];
                    *from = [from[0] + by[0], from[1] + by[1]];
                }
                *to = at;
                self.draw_shape(stroke, *from, at, tools, touch);
            }
            Busy::Corners(..) | Busy::Curve(..) => {
                self.busy = Some((before, busy));
                return self.hover(tools, touch);
            }
            Busy::Choose(choose) => {
                if touch.is_moving {
                    let by = [at[0] - choose.to[0], at[1] - choose.to[1]];
                    choose.from = [choose.from[0] + by[0], choose.from[1] + by[1]];
                }
                choose.to = at;
                if choose.path.last() != Some(&at) {
                    choose.path.push(at);
                }
                self.choose_shape(choose, tools, touch);
            }
            Busy::Cels(from, cels) => {
                let mut by = [touch.at[0] - from[0], touch.at[1] - from[1]];
                if touch.held.shift {
                    by[usize::from(by[0].abs() >= by[1].abs())] = 0.0;
                }
                let by = by.map(|it| it.round() as i32);
                for (layer, frame, at) in cels {
                    move_cel(&mut self.now.sprite, *layer, *frame, Some(*at), by);
                }
                self.touch_all();
            }
            Busy::Tile(from, home, before) => {
                let by = [0, 1].map(|side| (touch.at[side] - from[side]).round() as i32);
                let again = tools.again;
                let mut cel = before.clone();
                for [x, y] in home.pixels() {
                    let mut at = [x - by[0], y - by[1]];
                    if again.tiles_across {
                        at[0] = home.x + (at[0] - home.x).rem_euclid(home.w);
                    }
                    if again.tiles_down {
                        at[1] = home.y + (at[1] - home.y).rem_euclid(home.h);
                    }
                    let color = if home.has(at) { before.get(at) } else { CLEAR };
                    cel.image.set([x - cel.at[0], y - cel.at[1]], color);
                }
                let (layer, frame, home) = (self.layer(), self.now.frame, *home);
                self.now.sprite.put(layer, frame, cel);
                self.touch(home);
            }
            Busy::Pull(grip, from, start) => {
                if let Some(float) = &mut self.now.float {
                    float.place = start.pulled(*grip, *from, touch.at, touch.held);
                    if let Some(lattice) = self.lattice.filter(|_| tools.is_by_tile)
                        && *grip == Grip::Inside
                        && float.place.angle == 0.0
                    {
                        let Place { middle, size, .. } = float.place;
                        let corner = [0, 1].map(|it| middle[it] - size[it].abs() / 2.0);
                        let by = lattice.to_tile(corner);
                        float.place.middle = [middle[0] + by[0], middle[1] + by[1]];
                    }
                }
                self.lay();
            }
            Busy::Slice(pulled) => self.pull_slice(*pulled, touch),
            Busy::Pick => {}
        }
        self.busy = Some((before, busy));
    }

    /// The pointer goes somewhere without being pressed, which a polygon and a curve follow.
    pub fn hover(&mut self, tools: &Tools, touch: Touch) {
        let mut at = touch.pixel();
        let Some((before, mut busy)) = self.busy.take() else { return };
        match &mut busy {
            Busy::Corners(stroke, corners, _) => {
                if let [.., from, _] = corners[..]
                    && touch.held.shift
                {
                    at = draw::even(from, at);
                }
                if let Some(last) = corners.last_mut() {
                    *last = at;
                }
                if let Some(stroke) = stroke {
                    stroke.clear();
                    let brush = Rc::new(tools.held().clone());
                    corners.iter().for_each(|it| stroke.go_to(*it, &brush));
                    self.draw(stroke);
                } else {
                    self.revision += 1;
                }
            }
            Busy::Curve(stroke, points, stage) => {
                match stage {
                    0 => {
                        points[3] = if touch.held.shift { draw::even(points[0], at) } else { at };
                        (points[1], points[2]) = (points[0], points[3]);
                    }
                    1 => (points[1], points[2]) = (at, at),
                    _ => points[2] = at,
                }
                stroke.clear();
                let brush = tools.held().clone();
                draw::curve(*points).into_iter().for_each(|it| stroke.stamp(it, &brush));
                self.draw(stroke);
            }
            _ => {}
        }
        self.busy = Some((before, busy));
    }

    /// The pointer is pressed for the next corner of a polygon or the next bend of a curve.
    fn press_again(&mut self) {
        match &mut self.busy {
            Some((_, Busy::Corners(_, corners, is_done))) => {
                let (first, at) = (corners[0], corners[corners.len() - 1]);
                let is_near =
                    (first[0] - at[0]).abs() <= CLOSE && (first[1] - at[1]).abs() <= CLOSE;
                let is_same = corners.len() > 2 && corners[corners.len() - 2] == at;
                if (is_near && corners.len() > 3) || is_same {
                    corners.pop();
                    *is_done = true;
                } else if let Some(last) = corners.last().copied() {
                    corners.push(last);
                }
            }
            Some((_, Busy::Curve(_, _, stage))) => *stage += 1,
            _ => {}
        }
    }

    /// The pointer is lifted.
    pub fn release(&mut self, tools: &Tools) {
        match &mut self.busy {
            Some((_, Busy::Corners(_, corners, false))) => {
                // The first line can be drawn in one go as well.
                if let [first, last] = corners[..]
                    && first != last
                {
                    corners.push(last);
                }
                return;
            }
            Some((_, Busy::Curve(_, _, stage))) => {
                if *stage == 0 {
                    *stage = 1;
                }
                if *stage < 3 {
                    return;
                }
            }
            _ => {}
        }
        self.finish_with(Some(tools));
    }

    /// Ends a polygon or a curve where it is.
    pub fn finish(&mut self) {
        self.finish_with(None);
    }

    /// The same, with the tools it was begun with.
    pub fn finish_with(&mut self, tools: Option<&Tools>) {
        let Some((before, busy)) = self.busy.take() else { return };
        let mut name = "Move";
        match busy {
            Busy::Stroke(mut stroke, hand) => {
                name = tools.map_or("Drawing", |it| it.tool.done());
                self.last_at = stroke.last();
                let is_solid = tools.is_none_or(|it| it.is_solid);
                if hand.is_contour && is_solid {
                    draw::polygon(&hand.corners).into_iter().for_each(|it| stroke.cover(it));
                    self.draw(&mut stroke);
                } else if hand.is_contour
                    && let Some(first) = hand.corners.first()
                {
                    stroke.go_to(*first, &hand.brush);
                    self.draw(&mut stroke);
                }
            }
            Busy::Shape(..) | Busy::Curve(..) => {
                name = tools.map_or("Drawing", |it| it.tool.done());
            }
            Busy::Corners(Some(mut stroke), corners, _) => {
                name = "Polygon";
                if tools.is_none_or(|it| it.is_solid) {
                    draw::polygon(&corners).into_iter().for_each(|it| stroke.cover(it));
                } else if let Some((first, brush)) =
                    corners.first().zip(tools.map(|it| Rc::new(it.held().clone())))
                {
                    stroke.go_to(*first, &brush);
                }
                self.draw(&mut stroke);
            }
            Busy::Corners(None, corners, _) => {
                name = "Selection";
                let all: HashSet<[i32; 2]> = draw::polygon(&corners).into_iter().collect();
                let mask = Mask::from_fn(self.now.sprite.area(), |at| all.contains(&at));
                let join = tools.map_or(Join::Replace, |it| it.join);
                self.now.chosen =
                    Some(joined(self.now.chosen.as_ref(), &mask, join)).filter(|it| !it.is_empty());
            }
            Busy::Choose(choose) => {
                name = "Selection";
                // A click without a drag chooses nothing.
                let is_tile = tools.is_some_and(|it| self.by_tile(it).is_some());
                let is_click = choose.path.len() < 2 && !is_tile;
                if is_click && choose.join == Join::Replace {
                    self.now.chosen = None;
                }
            }
            Busy::Pull(grip, ..) => {
                name = match grip {
                    Grip::Inside => "Move",
                    Grip::Side(..) => "Resize",
                    Grip::Turn => "Rotate",
                };
            }
            Busy::Slice(_) => name = "Slice",
            Busy::Cels(..) | Busy::Tile(..) | Busy::Pick => {}
        }
        self.remember(name, before);
    }

    /// Time goes by while the pointer is held, and a can of paint goes on spraying.
    pub fn tick(&mut self, tools: &Tools) -> bool {
        if tools.tool != Tool::Spray {
            return false;
        }
        let Some((before, mut busy)) = self.busy.take() else { return false };
        let is_spraying = if let Busy::Stroke(stroke, hand) = &mut busy {
            spray(stroke, hand, tools, tools.spray[1].max(1) as u32);
            self.draw(stroke);
            true
        } else {
            false
        };
        self.busy = Some((before, busy));
        is_spraying
    }

    /// The corners of the polygon that is being chosen, which is seen nowhere else.
    pub fn corners(&self) -> Option<&[[i32; 2]]> {
        match &self.busy {
            Some((_, Busy::Corners(None, corners, _))) => Some(corners),
            Some((_, Busy::Choose(it))) if it.tool == Tool::Lasso => Some(&it.path),
            _ => None,
        }
    }

    /// The area of a shape that is being drawn or chosen, to say how large it is.
    pub fn shape(&self) -> Option<Area> {
        match &self.busy {
            Some((_, Busy::Shape(_, from, to))) => Some(Area::between(*from, *to)),
            Some((_, Busy::Slice(_))) => self.at_slice().map(|it| it.area),
            Some((_, Busy::Choose(_))) => self.now.chosen.as_ref().map(Mask::area),
            Some((_, Busy::Pull(..))) => self.now.float.as_ref().map(|it| it.place.area()),
            _ => None,
        }
    }

    /// Where the last stroke ended, from where a line would go on.
    pub fn last_at(&self) -> Option<[i32; 2]> {
        self.last_at
    }

    /// What would be taken hold of here.
    pub fn grip_at(&self, tools: &Tools, touch: Touch) -> Option<Grip> {
        let is_free = tools.tool == Tool::Move
            || (tools.tool.selects()
                && tools.join == Join::Replace
                && !(touch.held.shift || touch.held.alt));
        let place = self.frame_of_chosen().filter(|_| is_free && !self.is_waiting())?;
        let grip = place.grip(touch.at, touch.reach)?;
        // A choice can have holes, and one is chosen there again.
        let is_on = grip != Grip::Inside
            || tools.tool == Tool::Move
            || self.now.chosen.as_ref().is_some_and(|it| it.has(touch.pixel()));
        is_on.then_some(grip)
    }

    /// The uppermost layer that something is drawn on at a place.
    pub fn layer_at(&self, at: [i32; 2]) -> Option<usize> {
        let sprite = &self.now.sprite;
        let is_there = |layer: &usize| {
            let cel = sprite.cel(*layer, self.now.frame);
            sprite.is_seen(*layer) && cel.is_some_and(|it| it.get(at)[3] > 0)
        };
        (0..sprite.layers.len()).rev().find(is_there)
    }

    fn flood(&self, tools: &Tools, at: [i32; 2]) -> Mask {
        let (sprite, frame) = (&self.now.sprite, self.now.frame);
        let area = self.home(tools, at);
        // It stops at the edge of what is chosen, unless that is what is being changed.
        let is_choosing = tools.tool == Tool::Wand;
        let chosen = self.now.chosen.as_ref().filter(|_| !is_choosing);
        if chosen.is_some_and(|it| !it.has(at)) {
            return Mask::all(Area::default());
        }
        let mask = if tools.is_all_layers {
            let image = sprite.flatten(frame, area);
            tools.flood.from(at, area, |[x, y]| image.get([x - area.x, y - area.y]))
        } else {
            let cel = sprite.cel(self.layer(), frame);
            tools.flood.from(at, area, |at| cel.map_or(CLEAR, |it| it.get(at)))
        };
        chosen.map_or(mask.clone(), |it| it.joined(&mask, Join::Both))
    }

    fn draw_shape(
        &mut self,
        stroke: &mut Stroke,
        from: [i32; 2],
        to: [i32; 2],
        tools: &Tools,
        touch: Touch,
    ) {
        stroke.clear();
        let brush = tools.held();
        let area = shaped(from, to, touch.held);
        match tools.tool {
            Tool::Line => {
                let to = if touch.held.shift { draw::even(from, to) } else { to };
                draw::line(from, to).into_iter().for_each(|it| stroke.stamp(it, brush));
            }
            Tool::Gradient => {
                let ends = if touch.is_other {
                    [tools.back, tools.front]
                } else {
                    [tools.front, tools.back]
                };
                let to = if touch.held.shift { draw::even(from, to) } else { to };
                let mask = self.flood_under(stroke, tools, from);
                for at in mask.area().pixels().filter(|it| mask.has(*it)) {
                    stroke.cover_with(at, gradient(tools, ends, [from, to], at));
                }
            }
            Tool::Ellipse => {
                let outline = draw::ellipse(area);
                if tools.is_filled {
                    draw::filled(&outline).into_iter().for_each(|it| stroke.cover(it));
                }
                outline.into_iter().for_each(|it| stroke.stamp(it, brush));
            }
            _ => {
                let all = draw::rectangle(area, tools.round);
                if tools.is_filled {
                    all.iter().for_each(|it| stroke.cover(*it));
                }
                draw::outline(&all).into_iter().for_each(|it| stroke.stamp(it, brush));
            }
        }
        self.draw(stroke);
    }

    /// Where a gradient goes, which is decided by what was there before it.
    fn flood_under(&self, stroke: &Stroke, tools: &Tools, at: [i32; 2]) -> Mask {
        let area = self.now.sprite.area();
        let all = self.now.chosen.clone().unwrap_or_else(|| Mask::all(area));
        if !tools.flood.is_joined || !area.has(at) {
            return all;
        }
        all.joined(&tools.flood.from(at, area, |at| stroke.before(at)), Join::Both)
    }

    /// Where the tiles are, if whole ones are chosen.
    fn by_tile(&self, tools: &Tools) -> Option<Lattice> {
        self.lattice.filter(|_| tools.is_by_tile && tools.tool == Tool::Select)
    }

    fn choose_shape(&mut self, choose: &Choose, tools: &Tools, touch: Touch) {
        let whole = self.now.sprite.area();
        let area = match self.by_tile(tools) {
            Some(it) => it.block(choose.from, choose.to, whole),
            None => shaped(choose.from, choose.to, keys_after(choose, touch.held)),
        };
        let pixels: HashSet<[i32; 2]> = match choose.tool {
            Tool::SelectEllipse => draw::filled(&draw::ellipse(area)).into_iter().collect(),
            Tool::Lasso => draw::polygon(&choose.path).into_iter().collect(),
            _ => draw::rectangle(area, tools.round).into_iter().collect(),
        };
        let mask = Mask::from_fn(whole, |at| pixels.contains(&at));
        self.now.chosen =
            Some(joined(choose.before.as_ref(), &mask, choose.join)).filter(|it| !it.is_empty());
        self.revision += 1;
    }

    // Layers and frames, where what is seen changes too.

    /// Adds a layer over the one that is seen, and goes there.
    pub fn add_layer(&mut self, is_group: bool) {
        self.settle();
        let (before, at) = (self.now.clone(), self.layer());
        let sprite = &mut self.now.sprite;
        let id = if is_group { sprite.add_group(Some(at)) } else { sprite.add_layer(Some(at)) };
        self.now.layer = id;
        self.remember(if is_group { "New Group" } else { "New Layer" }, before);
    }

    /// Adds another one like the layer that is seen, and goes there.
    pub fn copy_layer(&mut self) {
        self.settle();
        let (before, at) = (self.now.clone(), self.layer());
        self.now.layer = self.now.sprite.copy_layer(at);
        self.remember("Duplicate Layer", before);
    }

    /// Takes out a layer. The one under it is seen then.
    pub fn remove_layer(&mut self, layer: usize) -> Result<(), String> {
        self.settle();
        let before = self.now.clone();
        let block = self.now.sprite.block(layer);
        if !self.now.sprite.remove_layer(layer) {
            return Err("a sprite needs at least one layer".to_owned());
        }
        if self.now.sprite.place(self.now.layer).is_none() {
            let near = block.start.saturating_sub(1).min(self.now.sprite.layers.len() - 1);
            self.now.layer = self.now.sprite.layers[near].id;
        }
        self.remember("Delete Layer", before);
        Ok(())
    }

    /// Lays the layer that is seen over the one under it.
    pub fn merge_down(&mut self) -> Result<(), String> {
        self.settle();
        let (before, at) = (self.now.clone(), self.layer());
        if !self.now.sprite.merge_down(at) {
            return Err("there is no layer below to merge with".to_owned());
        }
        self.now.layer = self.now.sprite.layers[at - 1].id;
        self.remember("Merge Down", before);
        Ok(())
    }

    /// Puts what is chosen on a new layer: a copy, or the pixels themselves.
    pub fn choose_to_layer(&mut self, is_copy: bool) -> Result<(), String> {
        self.settle();
        let layer = self.free_layer()?;
        let Some(clip) = self.copy(false) else { return Ok(()) };
        let (before, frame) = (self.now.clone(), self.now.frame);
        let mask = self.now.chosen.clone();
        let sprite = &mut self.now.sprite;
        if !is_copy {
            change_cel(sprite, layer, frame, mask.as_ref(), &|_, _| CLEAR);
        }
        let id = sprite.add_layer(Some(layer));
        sprite.put(layer + 1, frame, Cel { at: clip.at, image: clip.image, opacity: 255 });
        self.now.layer = id;
        self.remember("New Layer from Selection", before);
        Ok(())
    }

    /// Adds a frame after the one that is seen, and goes there.
    pub fn add_frame(&mut self, begin: Begin) {
        self.settle();
        let (before, at) = (self.now.clone(), self.now.frame);
        self.now.sprite.add_frame(at, begin);
        self.now.frame = at + 1;
        self.picked = None;
        self.remember("New Frame", before);
    }

    /// The frames that something is done to: those that are picked, or the one that is seen.
    pub fn frames(&self) -> std::ops::Range<usize> {
        let one = self.now.frame..self.now.frame + 1;
        self.picked.as_ref().map_or(one, |it| it.from..it.to + 1)
    }

    /// Takes out the frames that are picked, or the one that is seen.
    pub fn remove_frames(&mut self) {
        let frames = self.frames();
        self.edit("Delete Frames", |sprite| sprite.remove_frames(frames.clone()));
        self.picked = None;
        self.go_to_frame(frames.start.min(self.now.sprite.frames.len() - 1));
    }

    /// A brush of what is chosen.
    pub fn brush(&self) -> Option<Brush> {
        self.now.chosen.as_ref()?;
        let clip = self.copy(true)?;
        Some(Brush { tip: Tip::Picture(Rc::new(clip.image)), size: 1, angle: 0 })
    }
}

/// What a click with the keys that are held does with the choice before.
fn joining(join: Join, touch: Touch) -> Join {
    match (touch.held.shift, touch.held.alt || touch.is_other) {
        (true, true) => Join::Both,
        (true, false) => Join::Add,
        (false, true) => Join::Take,
        (false, false) => join,
    }
}

/// Shift adds when it is held as a choice begins, and only later makes a square of it.
fn keys_after(choose: &Choose, held: Held) -> Held {
    if choose.join == Join::Replace { held } else { Held::default() }
}

fn joined(before: Option<&Mask>, mask: &Mask, join: Join) -> Mask {
    match (before, join) {
        (Some(before), _) => before.joined(mask, join),
        (None, Join::Replace | Join::Add) => mask.clone(),
        (None, _) => Mask::all(Area::default()),
    }
}

/// The area between two places: with Shift as wide as it is tall, and with the command key
/// around the first.
fn shaped(from: [i32; 2], to: [i32; 2], held: Held) -> Area {
    let mut by = [to[0] - from[0], to[1] - from[1]];
    if held.shift {
        let most = by[0].abs().max(by[1].abs());
        by = by.map(|it| if it < 0 { -most } else { most });
    }
    let from = if held.cmd { [from[0] - by[0], from[1] - by[1]] } else { from };
    let times = if held.cmd { 2 } else { 1 };
    Area::between(from, [from[0] + by[0] * times, from[1] + by[1] * times])
}

/// The brush, as large as a pen is pressed.
fn brush_for(tools: &Tools, touch: Touch) -> Rc<Brush> {
    let mut brush = tools.held().clone();
    if let Some(pressure) = touch.pressure.filter(|_| tools.is_pressed) {
        brush.size = ((brush.size as f32 * pressure).round() as i32).max(1);
    }
    Rc::new(brush)
}

fn spray(stroke: &mut Stroke, hand: &mut Freehand, tools: &Tools, drops: u32) {
    let far = tools.spray[0].max(1);
    for _ in 0..drops {
        let mut by = || hand.chance.below(2 * far as u32 + 1) as i32 - far;
        let [x, y] = [by(), by()];
        if x * x + y * y <= far * far {
            let at = hand.at.map(|it| it.floor() as i32);
            stroke.stamp([at[0] + x, at[1] + y], &hand.brush);
        }
    }
}

/// The colour of a gradient at a place.
fn gradient(tools: &Tools, ends: [Rgba; 2], [from, to]: [[i32; 2]; 2], at: [i32; 2]) -> Rgba {
    let [x, y] = [to[0] - from[0], to[1] - from[1]].map(f64::from);
    let [by_x, by_y] = [at[0] - from[0], at[1] - from[1]].map(f64::from);
    let long = x.hypot(y);
    let part = match () {
        () if long == 0.0 => 1.0,
        () if tools.is_radial => by_x.hypot(by_y) / long,
        () => (by_x * x + by_y * y) / (long * long),
    };
    let part = part.clamp(0.0, 1.0);
    if tools.pattern > 0 {
        return ends[usize::from(part > draw::pattern(tools.pattern, at))];
    }
    std::array::from_fn(|side| {
        let [one, other] = ends.map(|it| f64::from(it[side]));
        (one + (other - one) * part).round() as u8
    })
}

/// The pixels of a mask, cut out.
fn clip_of(mask: &Mask, pixel: impl Fn([i32; 2]) -> Rgba) -> Clip {
    let Area { x, y, w, h } = mask.area();
    let image = Image::from_fn(w, h, |at| {
        let at = [at[0] + x, at[1] + y];
        if mask.has(at) { pixel(at) } else { CLEAR }
    });
    Clip { image, mask: mask.moved([-x, -y]), at: [x, y] }
}

/// Moves a cel from where it was at first, or from where it is.
fn move_cel(sprite: &mut Sprite, layer: usize, frame: usize, from: Option<[i32; 2]>, by: [i32; 2]) {
    if let Some(cel) = sprite.cel(layer, frame) {
        let from = from.unwrap_or(cel.at);
        let cel = Cel { at: [from[0] + by[0], from[1] + by[1]], ..(**cel).clone() };
        sprite.put(layer, frame, cel);
    }
}

/// Changes the pixels of a cel, or only those that are chosen.
pub fn change_cel(
    sprite: &mut Sprite,
    layer: usize,
    frame: usize,
    mask: Option<&Mask>,
    change: &dyn Fn([i32; 2], Rgba) -> Rgba,
) {
    let Some(cel) = sprite.cel(layer, frame) else { return };
    let mut cel = (**cel).clone();
    let [x, y] = cel.at;
    cel.image.change(cel.image.area(), |at, was| {
        let at = [at[0] + x, at[1] + y];
        if mask.is_none_or(|it| it.has(at)) { change(at, was) } else { was }
    });
    sprite.put(layer, frame, cel);
}

#[cfg(test)]
mod tests {
    use super::super::stroke::Again;
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];

    /// A sprite as rows of text: `#` is red, `o` is blue and `.` is nothing.
    fn document(rows: &[&str]) -> Document {
        let pixel = |[x, y]: [i32; 2]| match rows[y as usize].as_bytes()[x as usize] {
            b'#' => RED,
            b'o' => BLUE,
            _ => CLEAR,
        };
        let image = Image::from_fn(rows[0].len() as i32, rows.len() as i32, pixel);
        Document::new(Sprite::from_image(image))
    }

    fn drawn(document: &Document) -> Vec<String> {
        let area = document.sprite().area();
        let image = document.sprite().flatten(document.frame(), area);
        let dot = |at| match image.get(at) {
            RED => '#',
            BLUE => 'o',
            CLEAR => '.',
            _ => '+',
        };
        (0..area.h).map(|y| (0..area.w).map(|x| dot([x, y])).collect()).collect()
    }

    fn chosen(document: &Document) -> Vec<String> {
        let area = document.sprite().area();
        let dot = |at| if document.chosen().is_some_and(|it| it.has(at)) { '#' } else { '.' };
        (0..area.h).map(|y| (0..area.w).map(|x| dot([x, y])).collect()).collect()
    }

    fn tools(tool: Tool) -> Tools {
        let eraser = Brush::default();
        Tools { tool, front: RED, back: BLUE, eraser, ..Tools::default() }
    }

    fn touch([x, y]: [i32; 2]) -> Touch {
        Touch { at: [x as f32 + 0.5, y as f32 + 0.5], reach: 0.3, ..Touch::default() }
    }

    fn with(held: Held, at: [i32; 2]) -> Touch {
        Touch { held, ..touch(at) }
    }

    const SHIFT: Held = Held { shift: true, alt: false, cmd: false };
    const ALT: Held = Held { shift: false, alt: true, cmd: false };
    const CMD: Held = Held { shift: false, alt: false, cmd: true };

    fn go(document: &mut Document, tools: &Tools, touches: &[Touch]) {
        document.press(tools, touches[0]).unwrap();
        touches[1..].iter().for_each(|it| document.drag(tools, *it));
        document.release(tools);
    }

    fn drag(document: &mut Document, tools: &Tools, path: &[[i32; 2]]) {
        go(document, tools, &path.iter().map(|it| touch(*it)).collect::<Vec<_>>());
    }

    #[test]
    fn a_stroke_is_one_step_that_can_be_undone() {
        let mut it = document(&["...", "..."]);
        assert!(!it.is_changed());
        drag(&mut it, &tools(Tool::Pencil), &[[0, 0], [2, 0]]);
        go(&mut it, &tools(Tool::Pencil), &[Touch { is_other: true, ..touch([1, 1]) }]);
        assert_eq!(drawn(&it), ["###", ".o."]);
        assert_eq!((it.can_undo(), it.can_redo(), it.is_changed()), (Some("Pencil"), None, true));
        it.undo();
        assert_eq!(drawn(&it), ["###", "..."]);
        it.set_saved();
        it.undo();
        assert_eq!((drawn(&it), it.is_changed()), (vec!["...".to_owned(); 2], true));
        it.redo();
        assert!(!it.is_changed(), "it is again as it was saved");
        it.redo();
        assert_eq!(drawn(&it), ["###", ".o."]);
        // What was undone is gone once something else is done.
        it.undo();
        drag(&mut it, &tools(Tool::Eraser), &[[1, 0]]);
        assert_eq!((drawn(&it), it.can_redo()), (vec!["#.#".to_owned(), "...".to_owned()], None));
    }

    #[test]
    fn a_stroke_in_the_middle_is_given_up() {
        let mut it = document(&["..."]);
        it.press(&tools(Tool::Pencil), touch([0, 0])).unwrap();
        assert_eq!((drawn(&it), it.is_busy()), (vec!["#..".to_owned()], true));
        it.cancel();
        assert_eq!((drawn(&it), it.can_undo()), (vec!["...".to_owned()], None));
        // Undo does the same, and doesn't touch what was done before it.
        drag(&mut it, &tools(Tool::Pencil), &[[2, 0]]);
        it.press(&tools(Tool::Pencil), touch([0, 0])).unwrap();
        it.undo();
        assert_eq!(drawn(&it), ["..#"]);
    }

    #[test]
    fn with_shift_a_line_goes_on_from_the_last() {
        let mut it = document(&["....", "....", "...."]);
        let pencil = tools(Tool::Pencil);
        drag(&mut it, &pencil, &[[0, 0]]);
        go(&mut it, &pencil, &[with(SHIFT, [2, 2])]);
        assert_eq!(drawn(&it), ["#...", ".#..", "..#."]);
        go(&mut it, &pencil, &[with(Held { cmd: true, ..SHIFT }, [3, 0])]);
        // From the last place it goes slanted, and not to where the pointer is.
        assert_eq!(it.last_at(), Some([3, -1]));
    }

    #[test]
    fn a_calm_line_stays_behind() {
        let mut it = document(&["........"]);
        drag(&mut it, &Tools { calm: 3.0, ..tools(Tool::Pencil) }, &[[0, 0], [2, 0], [7, 0]]);
        assert_eq!(drawn(&it), ["#####..."]);
    }

    #[test]
    fn shapes_follow_the_keys() {
        let draw = |tool, is_filled, keys, to| {
            let mut it = document(&["......"; 5]);
            let tools = Tools { is_filled, ..tools(tool) };
            go(&mut it, &tools, &[touch([2, 2]), with(keys, to)]);
            drawn(&it)
        };
        let none = Held::default();
        assert_eq!(
            draw(Tool::Rectangle, false, none, [5, 4]),
            ["......", "......", "..####", "..#..#", "..####"]
        );
        assert_eq!(
            draw(Tool::Rectangle, true, SHIFT, [3, 4]),
            ["......", "......", "..###.", "..###.", "..###."]
        );
        assert_eq!(
            draw(Tool::Ellipse, false, CMD, [4, 4]),
            [".###..", "#...#.", "#...#.", "#...#.", ".###.."]
        );
        assert_eq!(draw(Tool::Line, false, SHIFT, [5, 2])[2], "..####");
        assert_eq!(draw(Tool::Line, false, SHIFT, [4, 3])[3], "....##");
    }

    #[test]
    fn a_shape_can_be_moved_while_it_is_drawn() {
        let mut it = document(&["....", "...."]);
        let away = Touch { is_moving: true, ..touch([3, 1]) };
        go(&mut it, &tools(Tool::Rectangle), &[touch([0, 0]), touch([1, 0]), away]);
        assert_eq!(drawn(&it), ["....", "..##"]);
    }

    #[test]
    fn paint_is_poured() {
        let mut it = document(&["..#..", "..#..", "..#.."]);
        drag(&mut it, &Tools { front: BLUE, ..tools(Tool::Fill) }, &[[0, 0]]);
        assert_eq!(drawn(&it), ["oo#..", "oo#..", "oo#.."]);
        let mut all = Tools { front: BLUE, ..tools(Tool::Fill) };
        all.flood.is_joined = false;
        it.undo();
        drag(&mut it, &all, &[[0, 0]]);
        assert_eq!(drawn(&it), ["oo#oo", "oo#oo", "oo#oo"]);
        // Only what is chosen, and nothing if that isn't where it is poured.
        it.undo();
        it.choose(Some(Mask::all(Area::new(0, 0, 1, 9))));
        drag(&mut it, &all, &[[4, 0]]);
        assert_eq!(drawn(&it), ["..#..", "..#..", "..#.."]);
        drag(&mut it, &all, &[[0, 0]]);
        assert_eq!(drawn(&it), ["o.#..", "o.#..", "o.#.."]);
    }

    #[test]
    fn a_gradient_goes_from_one_color_to_the_other() {
        let mut it = document(&["....."]);
        drag(&mut it, &tools(Tool::Gradient), &[[0, 0], [4, 0]]);
        let color = |x| it.color_at([x, 0], false);
        assert_eq!((color(0), color(2), color(4)), (RED, [128, 0, 128, 255], BLUE));
        let mut it = document(&["........"; 2]);
        drag(&mut it, &Tools { pattern: 2, ..tools(Tool::Gradient) }, &[[0, 0], [7, 0]]);
        let rows = drawn(&it);
        assert!(rows.iter().all(|it| it.starts_with('#') && !it.contains('+')), "{rows:?}");
        assert!(rows[0] != rows[1]);
    }

    #[test]
    fn a_contour_is_filled_when_it_is_closed() {
        let around = [[0, 0], [4, 0], [4, 3], [0, 3]].map(touch);
        let mut it = document(&["....."; 4]);
        go(&mut it, &tools(Tool::Contour), &around);
        assert_eq!(drawn(&it), ["#####"; 4]);
        let mut it = document(&["....."; 4]);
        go(&mut it, &Tools { is_solid: false, ..tools(Tool::Contour) }, &around);
        assert_eq!(drawn(&it), ["#####", "#...#", "#...#", "#####"]);
    }

    #[test]
    fn a_polygon_is_drawn_from_corner_to_corner() {
        let mut it = document(&["....."; 5]);
        let polygon = tools(Tool::Polygon);
        for at in [[0, 0], [4, 0], [4, 4]] {
            it.press(&polygon, touch(at)).unwrap();
            it.release(&polygon);
            assert!(it.is_waiting());
        }
        it.hover(&polygon, touch([0, 0]));
        it.press(&polygon, touch([0, 0])).unwrap();
        it.release(&polygon);
        assert!(!it.is_waiting());
        assert_eq!(drawn(&it), ["#####", ".####", "..###", "...##", "....#"]);
        it.undo();
        assert_eq!((drawn(&it)[0].as_str(), it.can_undo()), (".....", None));
    }

    #[test]
    fn a_curve_is_bent_twice() {
        let mut it = document(&[".......", ".......", "......."]);
        let curve = tools(Tool::Curve);
        drag(&mut it, &curve, &[[0, 2], [6, 2]]);
        assert_eq!((drawn(&it)[2].as_str(), it.is_waiting()), ("#######", true));
        drag(&mut it, &curve, &[[3, -2]]);
        it.hover(&curve, touch([3, -2]));
        assert!(it.is_waiting());
        drag(&mut it, &curve, &[[3, -2]]);
        assert!(!it.is_waiting());
        assert!(drawn(&it)[0].contains('#') && drawn(&it)[2] == "#.....#", "{:?}", drawn(&it));
        assert_eq!(it.can_undo(), Some("Curve"));
    }

    #[test]
    fn pixels_are_chosen_and_joined() {
        let mut it = document(&["....", "....", "...."]);
        let select = tools(Tool::Select);
        drag(&mut it, &select, &[[0, 0], [1, 1]]);
        assert_eq!(chosen(&it), ["##..", "##..", "...."]);
        go(&mut it, &select, &[with(SHIFT, [2, 1]), with(SHIFT, [3, 2])]);
        assert_eq!(chosen(&it), ["##..", "####", "..##"]);
        go(&mut it, &select, &[with(ALT, [0, 1]), with(ALT, [3, 1])]);
        assert_eq!(chosen(&it), ["##..", "....", "..##"]);
        it.invert();
        assert_eq!(chosen(&it), ["..##", "####", "##.."]);
        // A click where nothing is chosen chooses nothing, and it can be had again.
        drag(&mut it, &select, &[[0, 0]]);
        assert_eq!(it.chosen(), None);
        it.choose_again();
        assert_eq!(chosen(&it), ["..##", "####", "##.."]);
        it.undo();
        it.undo();
        assert_eq!(chosen(&it), ["..##", "####", "##.."]);
    }

    #[test]
    fn a_wand_and_a_lasso_choose_shapes() {
        let mut it = document(&["##..", ".#..", "...."]);
        drag(&mut it, &tools(Tool::Wand), &[[0, 0]]);
        assert_eq!(chosen(&it), ["##..", ".#..", "...."]);
        it.choose(None);
        drag(&mut it, &tools(Tool::Lasso), &[[0, 0], [2, 0], [2, 2]]);
        assert_eq!(chosen(&it), ["###.", ".##.", "..#."]);
        it.choose_drawn(0, Join::Both);
        assert_eq!(chosen(&it), ["##..", ".#..", "...."]);
    }

    #[test]
    fn what_is_chosen_is_moved_and_what_was_under_it_stays() {
        let mut it = document(&["##..", "oooo"]);
        let select = tools(Tool::Select);
        drag(&mut it, &select, &[[0, 0], [1, 0]]);
        drag(&mut it, &select, &[[0, 0], [1, 1]]);
        assert_eq!(drawn(&it), ["....", "o##o"]);
        assert_eq!(chosen(&it), ["....", ".##."]);
        // It is still in the air, so what was under it is there again.
        drag(&mut it, &select, &[[1, 1], [2, 0]]);
        assert_eq!(drawn(&it), ["..##", "oooo"]);
        assert!(it.is_lifted());
        it.undo();
        assert_eq!(drawn(&it), ["....", "o##o"]);
        it.redo();
        // A copy stays behind with the command key.
        go(&mut it, &select, &[with(CMD, [2, 0]), with(CMD, [0, 0])]);
        assert_eq!(drawn(&it), ["####", "oooo"]);
        // Drawing lets it down.
        drag(&mut it, &tools(Tool::Eraser), &[[0, 0]]);
        assert_eq!((drawn(&it)[0].as_str(), it.is_lifted()), (".###", false));
    }

    #[test]
    fn a_piece_is_turned_and_goes_over_the_edge() {
        let mut it = document(&["##..", "....", "...."]);
        it.choose(Some(Mask::all(Area::new(0, 0, 2, 1))));
        it.transform("Rotate", true, |place| Place { angle: 90.0, ..place }).unwrap();
        assert_eq!(it.can_undo(), Some("Rotate"));
        let count = drawn(&it).concat().matches('#').count();
        assert!(count <= 2 && it.is_lifted(), "{:?}", drawn(&it));
        it.nudge([0, 1]).unwrap();
        assert_eq!(drawn(&it).concat().matches('#').count(), 2);
        it.nudge([-9, 0]).unwrap();
        it.nudge([9, 0]).unwrap();
        assert_eq!(drawn(&it).concat().matches('#').count(), 2, "nothing is cut off");
    }

    #[test]
    fn pixels_are_copied_and_put_in_again() {
        let mut it = document(&["#o..", "...."]);
        assert_eq!(it.copy(false).unwrap().image.area(), Area::new(0, 0, 2, 1));
        it.choose(Some(Mask::all(Area::new(1, 0, 1, 2))));
        let clip = it.copy(false).unwrap();
        it.delete().unwrap();
        assert_eq!(drawn(&it), ["#...", "...."]);
        it.choose(None);
        it.paste(&Clip { at: [3, 0], ..clip.clone() }).unwrap();
        assert_eq!((drawn(&it), it.is_lifted()), (vec!["#..o".into(), "....".into()], true));
        it.undo();
        it.paste(&Clip { at: [30, 0], ..clip }).unwrap();
        assert_eq!(drawn(&it), ["#o..", "...."], "it goes to the middle if it would be outside");
        it.choose_to_layer(false).unwrap();
        assert_eq!((it.sprite().layers.len(), it.layer()), (2, 1));
        assert_eq!(it.color_at([1, 0], false), BLUE);
    }

    #[test]
    fn a_layer_can_be_moved_and_found() {
        let mut it = document(&["#...", "...."]);
        it.add_layer(false);
        drag(&mut it, &Tools { front: BLUE, ..tools(Tool::Pencil) }, &[[3, 0]]);
        assert_eq!(
            (it.layer_at([0, 0]), it.layer_at([3, 0]), it.layer_at([2, 0])),
            (Some(0), Some(1), None)
        );
        go(&mut it, &tools(Tool::Move), &[with(CMD, [0, 0]), touch([1, 1])]);
        assert_eq!((drawn(&it), it.layer()), (vec!["...o".to_owned(), ".#..".to_owned()], 0));
        assert_eq!(it.can_undo(), Some("Move"));
        it.undo();
        assert_eq!(drawn(&it), ["#..o", "...."]);
    }

    #[test]
    fn it_says_why_nothing_can_be_drawn() {
        let mut it = document(&["#"]);
        let mut why = |set: fn(&mut Sprite)| {
            it.edit("Set", set);
            it.press(&tools(Tool::Pencil), touch([0, 0])).unwrap_err()
        };
        assert_eq!(why(|it| it.layers[0].is_locked = true), "`Layer 1` is locked");
        assert_eq!(
            why(|it| (it.layers[0].is_locked, it.layers[0].is_visible) = (false, false)),
            "`Layer 1` is hidden"
        );
        assert!(!it.is_busy());
        let shade = Tools { ink: Ink::Shade, ..tools(Tool::Pencil) };
        it.undo();
        it.undo();
        assert!(it.press(&shade, touch([0, 0])).is_err());
    }

    #[test]
    fn a_change_is_tried_out_before_it_is_made() {
        let mut it = document(&["#."]);
        it.try_out(&|_, was| if was == RED { BLUE } else { was });
        assert_eq!((drawn(&it), it.can_undo()), (vec!["o.".to_owned()], None));
        it.try_out(&|_, was| if was == BLUE { CLEAR } else { was });
        assert_eq!(drawn(&it), ["#."], "each begins with what was there");
        it.cancel();
        it.try_out(&|_, _| BLUE);
        it.keep("Color");
        assert_eq!((drawn(&it), it.can_undo()), (vec!["oo".to_owned()], Some("Color")));
        it.undo();
        assert_eq!(drawn(&it), ["#."]);
    }

    #[test]
    fn frames_come_and_go() {
        let mut it = document(&["#."]);
        it.add_frame(Begin::Copy);
        drag(&mut it, &tools(Tool::Pencil), &[[1, 0]]);
        assert_eq!((it.frame(), drawn(&it)), (1, vec!["##".to_owned()]));
        it.step(true);
        assert_eq!((it.frame(), drawn(&it)), (0, vec!["#.".to_owned()]));
        it.step(false);
        let layer = it.sprite().layers[0].id;
        it.pick(Some(Picked { layers: vec![layer], from: 0, to: 1 }));
        assert_eq!(it.scope(), [(0, 0), (0, 1)]);
        it.nudge([1, 0]).unwrap();
        assert_eq!(drawn(&it), [".#"]);
        it.pick(None);
        it.undo();
        it.remove_frames();
        assert_eq!((it.frame(), drawn(&it)), (0, vec!["#.".to_owned()]));
        it.undo();
        assert_eq!(it.sprite().frames.len(), 2);
        assert_eq!(it.can_undo(), Some("Pencil"));
    }

    #[test]
    fn spray_goes_on_while_it_is_held() {
        let mut it = document(&["........."; 9]);
        let spray = Tools { spray: [3, 5], ..tools(Tool::Spray) };
        it.press(&spray, touch([4, 4])).unwrap();
        let count = |it: &Document| drawn(it).concat().matches('#').count();
        let before = count(&it);
        assert!((0..10).all(|_| it.tick(&spray)) && count(&it) > before);
        it.release(&spray);
        assert!(!it.tick(&spray));
        assert_eq!(drawn(&it)[0], ".........", "it goes no further than it says");
    }

    #[test]
    fn a_choice_becomes_a_brush() {
        let mut it = document(&["#o..", "...."]);
        assert_eq!(it.brush(), None);
        it.choose(Some(Mask::all(Area::new(0, 0, 2, 1))));
        let brush = it.brush().unwrap();
        it.choose(None);
        drag(&mut it, &Tools { brush, ..tools(Tool::Pencil) }, &[[3, 1]]);
        assert_eq!(drawn(&it), ["#o..", "..#o"]);
    }

    /// Two tiles of three pixels beside each other.
    fn sheet(rows: &[&str]) -> Document {
        let mut it = document(rows);
        it.set_lattice(Some(Lattice::new([3, 3])));
        it
    }

    #[test]
    fn what_is_drawn_stays_in_its_tile() {
        let mut it = sheet(&["......", "......", "......"]);
        drag(&mut it, &tools(Tool::Pencil), &[[1, 1], [5, 1]]);
        assert_eq!(drawn(&it), ["......", ".##...", "......"]);
        drag(&mut it, &tools(Tool::Fill), &[[4, 0]]);
        assert_eq!(drawn(&it), ["...###", ".#####", "...###"]);
        let free = Tools { is_in_tile: false, ..tools(Tool::Eraser) };
        drag(&mut it, &free, &[[0, 1], [5, 1]]);
        assert_eq!(drawn(&it), ["...###", "......", "...###"]);
    }

    #[test]
    fn a_tile_is_mirrored_and_goes_around_in_itself() {
        let mut it = sheet(&["......", "......", "......"]);
        let mut tools = tools(Tool::Pencil);
        tools.again.tiles_across = true;
        drag(&mut it, &tools, &[[5, 0], [6, 0]]);
        assert_eq!(drawn(&it), ["...#.#", "......", "......"]);
        tools.again = Again { across: Some(5), ..Again::default() };
        drag(&mut it, &tools, &[[0, 2]]);
        assert_eq!(drawn(&it), ["...#.#", "......", "#.#..."]);
    }

    #[test]
    fn what_is_in_a_tile_is_moved_in_it() {
        let mut it = sheet(&["#..o..", ".#....", "......"]);
        let mut tools = tools(Tool::Move);
        drag(&mut it, &tools, &[[1, 1], [2, 2]]);
        assert_eq!(drawn(&it), ["...o..", ".#....", "..#..."]);
        it.undo();
        tools.again.tiles_across = true;
        drag(&mut it, &tools, &[[1, 1], [0, 1]]);
        assert_eq!(drawn(&it), ["..#o..", "#.....", "......"]);
    }

    #[test]
    fn whole_tiles_are_chosen_and_moved() {
        let mut it = sheet(&["#.....", ".#....", "......"]);
        let tools = tools(Tool::Select);
        drag(&mut it, &tools, &[[1, 1]]);
        assert_eq!(chosen(&it), ["###...", "###...", "###..."]);
        drag(&mut it, &tools, &[[1, 1], [3, 1]]);
        assert_eq!(drawn(&it), ["...#..", "....#.", "......"]);
        assert_eq!(chosen(&it), ["...###", "...###", "...###"]);
    }
}
