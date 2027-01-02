//! What a sprite is made of: layers and frames, and a picture for each place where a layer and a
//! frame meet. Such a picture is called a cel, as in films that are drawn.
//!
//! A copy of a sprite shares everything with it that is the same, which is what makes undo simple.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use super::blend::Blend;
use super::image::{Area, CLEAR, Image, Rgba};
use super::slices::{Reference, Slice};

/// How long a frame is seen that nobody has said anything about, in thousandths of a second.
pub const USUAL_TIME: u32 = 100;
/// How large a sprite can be on a side.
pub const MOST_SIDE: i32 = 8192;

/// What tells a layer or a cel from every other in its sprite.
pub type Id = u32;

/// One of the pictures of an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// For how long it is seen, in thousandths of a second.
    pub time: u32,
}

/// How an animation goes through its frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// From the first to the last.
    #[default]
    Forward,
    /// From the last to the first.
    Back,
    /// There and back again.
    PingPong,
}

impl Way {
    /// Every one, in the order they are listed.
    pub const ALL: [Way; 3] = [Way::Forward, Way::Back, Way::PingPong];

    /// What it is called, for somebody to read.
    pub fn title(self) -> &'static str {
        match self {
            Way::Forward => "Forward",
            Way::Back => "Backward",
            Way::PingPong => "Ping-Pong",
        }
    }

    /// What it is called in a file.
    pub fn name(self) -> &'static str {
        match self {
            Way::Forward => "forward",
            Way::Back => "backward",
            Way::PingPong => "ping-pong",
        }
    }

    /// The one with that name in a file.
    pub fn of(name: &str) -> Option<Way> {
        Way::ALL.into_iter().find(|it| it.name() == name)
    }
}

/// Some frames that belong together, such as those of a hero who walks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Animation {
    /// What a game calls it.
    pub name: String,
    /// Its first frame, and its last.
    pub from: usize,
    /// The last one, which is in it too.
    pub to: usize,
    /// How it is played.
    pub way: Way,
    /// Its colour over the frames.
    pub color: Rgba,
}

impl Animation {
    /// What animations are marked with, one after the other.
    pub const COLORS: [Rgba; 6] = [
        [240, 138, 28, 255],
        [47, 167, 90, 255],
        [35, 121, 234, 255],
        [138, 85, 221, 255],
        [229, 72, 61, 255],
        [30, 166, 180, 255],
    ];
}

/// What is drawn on a layer in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cel {
    /// Where its picture begins. It can be outside of the sprite.
    pub at: [i32; 2],
    /// The picture.
    pub image: Image,
    /// How much of it is seen, up to 255.
    pub opacity: u8,
}

impl Cel {
    /// The part of the sprite that it is on.
    pub fn area(&self) -> Area {
        self.image.area().moved(self.at)
    }

    /// The pixel at a place of the sprite.
    pub fn get(&self, [x, y]: [i32; 2]) -> Rgba {
        self.image.get([x - self.at[0], y - self.at[1]])
    }

    /// The same with room for a whole area, so that everything in it can be drawn on.
    pub fn over(&self, area: Area) -> Cel {
        let whole = self.area().with(area);
        let image = self.image.part(whole.moved([-self.at[0], -self.at[1]]));
        Cel { at: [whole.x, whole.y], image, opacity: self.opacity }
    }

    /// The part of the sprite where something of it can be seen.
    pub fn bounds(&self) -> Area {
        let bounds = self.image.bounds();
        if bounds.is_empty() { bounds } else { bounds.moved(self.at) }
    }
}

/// A sheet that is laid over others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// What tells it from the others, whatever it is called.
    pub id: Id,
    /// What somebody called it.
    pub name: String,
    /// Whether it is seen.
    pub is_visible: bool,
    /// Whether nothing can be drawn on it.
    pub is_locked: bool,
    /// Whether a new frame shows the same cel as the one before, so that what is drawn on one is
    /// on both.
    pub is_linked: bool,
    /// How much of it is seen, up to 255.
    pub opacity: u8,
    /// How it is laid over what is under it.
    pub blend: Blend,
    /// The group it is in.
    pub inside: Option<Id>,
    /// Whether it is a group, which has layers in it and no cels. They come right before it, as
    /// layers are listed from the bottom.
    pub is_group: bool,
    /// Whether what is in the group is listed.
    pub is_open: bool,
    /// Its cel in each frame, if it has one. Two frames can have the same.
    pub cels: Vec<Option<Id>>,
}

/// Where something is put, seen from a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Over it.
    Above,
    /// Under it.
    Below,
    /// Into it, as it is a group.
    Into,
}

/// What a new frame begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// What the frame before it has.
    Copy,
    /// The same cels as the frame before it has, whatever the layers say.
    Link,
    /// Nothing.
    Empty,
}

/// All of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    /// How many pixels a frame has across.
    pub width: i32,
    /// How many it has down.
    pub height: i32,
    /// The layers, the undermost first.
    pub layers: Vec<Layer>,
    /// The frames. There is always one.
    pub frames: Vec<Frame>,
    /// The parts of it that have names.
    pub animations: Vec<Animation>,
    /// The colours to draw with.
    pub palette: Vec<Rgba>,
    /// The parts of a frame that have names.
    pub slices: Vec<Slice>,
    /// The picture it is drawn after.
    pub reference: Option<Reference>,
    /// How many frames are beside each other in a sheet, or 0 for all of them.
    pub columns: usize,
    pub(super) cels: BTreeMap<Id, Rc<Cel>>,
    pub(super) next: Id,
}

impl Sprite {
    /// One with a single layer and frame, and nothing on it.
    pub fn new(width: i32, height: i32) -> Sprite {
        let mut sprite = Sprite {
            width: width.clamp(1, MOST_SIDE),
            height: height.clamp(1, MOST_SIDE),
            layers: Vec::new(),
            frames: vec![Frame { time: USUAL_TIME }],
            animations: Vec::new(),
            palette: Vec::new(),
            slices: Vec::new(),
            reference: None,
            columns: 0,
            cels: BTreeMap::new(),
            next: 1,
        };
        sprite.add_layer(None);
        sprite
    }

    /// One that shows a picture.
    pub fn from_image(image: Image) -> Sprite {
        let mut sprite = Sprite::new(image.width(), image.height());
        sprite.put(0, 0, Cel { at: [0, 0], image, opacity: 255 });
        sprite
    }

    /// Shows another picture, with nothing left of this one but its palette.
    pub fn replace(&mut self, image: Image) {
        let palette = std::mem::take(&mut self.palette);
        *self = Sprite { palette, ..Sprite::from_image(image) };
    }

    /// A frame.
    pub fn area(&self) -> Area {
        Area::new(0, 0, self.width, self.height)
    }

    fn new_id(&mut self) -> Id {
        self.next += 1;
        self.next - 1
    }

    /// Where a layer is among the others.
    pub fn place(&self, id: Id) -> Option<usize> {
        self.layers.iter().position(|it| it.id == id)
    }

    /// The cel of a layer in a frame.
    pub fn cel(&self, layer: usize, frame: usize) -> Option<&Rc<Cel>> {
        self.cels.get(&self.cel_id(layer, frame)?)
    }

    /// What tells it from others. Two frames that show the same cel have the same.
    pub fn cel_id(&self, layer: usize, frame: usize) -> Option<Id> {
        *self.layers.get(layer)?.cels.get(frame)?
    }

    /// Puts a cel at a place, or changes the one that is there, in every frame that shows it.
    pub fn put(&mut self, layer: usize, frame: usize, cel: Cel) {
        let id = self.cel_id(layer, frame).unwrap_or_else(|| {
            let id = self.new_id();
            self.layers[layer].cels[frame] = Some(id);
            id
        });
        self.cels.insert(id, Rc::new(cel));
    }

    /// Takes a cel out of a frame. It stays in others that show it too.
    pub fn take(&mut self, layer: usize, frame: usize) {
        self.layers[layer].cels[frame] = None;
        self.tidy();
    }

    /// Forgets cels that no frame shows.
    fn tidy(&mut self) {
        let used: Vec<Id> = self.layers.iter().flat_map(|it| &it.cels).flatten().copied().collect();
        self.cels.retain(|id, _| used.contains(id));
    }

    /// Whether a layer and every group that it is in say something of themselves.
    fn all_say(&self, layer: usize, says: impl Fn(&Layer) -> bool) -> bool {
        let mut at = self.layers.get(layer);
        while let Some(layer) = at {
            if !says(layer) {
                return false;
            }
            at = layer.inside.and_then(|id| self.place(id)).map(|at| &self.layers[at]);
        }
        true
    }

    /// Whether a layer is seen, as is every group that it is in.
    pub fn is_seen(&self, layer: usize) -> bool {
        self.all_say(layer, |it| it.is_visible)
    }

    /// Whether a layer can be drawn on.
    pub fn is_free(&self, layer: usize) -> bool {
        self.layers.get(layer).is_some_and(|it| !it.is_group)
            && self.all_say(layer, |it| !it.is_locked)
    }

    /// How many groups a layer is in.
    pub fn depth(&self, layer: usize) -> usize {
        let above = |id: Id| self.place(id).and_then(|at| self.layers[at].inside);
        std::iter::successors(self.layers[layer].inside, |id| above(*id)).count()
    }

    /// Whether a layer is listed, which one in a closed group isn't.
    pub fn is_listed(&self, layer: usize) -> bool {
        let group = |id: Id| self.place(id).map(|at| &self.layers[at]);
        let mut at = self.layers[layer].inside;
        while let Some(it) = at.and_then(group) {
            if !it.is_open {
                return false;
            }
            at = it.inside;
        }
        true
    }

    /// A layer with everything that is in it, if it is a group.
    pub fn block(&self, layer: usize) -> Range<usize> {
        let mut first = layer;
        let mut inside = vec![self.layers[layer].id];
        while let Some(it) = first.checked_sub(1).map(|at| &self.layers[at]) {
            if !it.inside.is_some_and(|id| inside.contains(&id)) {
                break;
            }
            inside.push(it.id);
            first -= 1;
        }
        first..layer + 1
    }

    fn free_name(&self, what: &str) -> String {
        let name = |at: usize| format!("{what} {at}");
        let is_free = |name: &String| self.layers.iter().all(|it| it.name != *name);
        (1..).map(name).find(is_free).unwrap_or_default()
    }

    fn blank(&mut self, name: String, inside: Option<Id>, is_group: bool) -> Layer {
        Layer {
            id: self.new_id(),
            name,
            is_visible: true,
            is_locked: false,
            is_linked: false,
            opacity: 255,
            blend: Blend::Normal,
            inside,
            is_group,
            is_open: true,
            cels: vec![None; self.frames.len()],
        }
    }

    /// Adds a layer over another, in the same group, or over all of them. Says which one it is.
    pub fn add_layer(&mut self, over: Option<usize>) -> Id {
        let name = self.free_name("Layer");
        self.insert(over, name, false)
    }

    /// Adds a group with a layer in it, or an empty one.
    pub fn add_group(&mut self, of: Option<usize>) -> Id {
        let name = self.free_name("Group");
        let id = self.insert(of, name, true);
        if let Some(of) = of {
            let inside = self.layers[of].id;
            self.move_layer(inside, id, Spot::Into);
        }
        id
    }

    fn insert(&mut self, over: Option<usize>, name: String, is_group: bool) -> Id {
        let inside = over.and_then(|at| self.layers[at].inside);
        let layer = self.blank(name, inside, is_group);
        let id = layer.id;
        self.layers.insert(over.map_or(self.layers.len(), |at| at + 1), layer);
        id
    }

    /// Takes a layer out, with everything in it. The last one stays. Says whether it went.
    pub fn remove_layer(&mut self, layer: usize) -> bool {
        let block = self.block(layer);
        let is_drawn = |at: usize| !self.layers[at].is_group;
        if !(0..self.layers.len()).any(|at| !block.contains(&at) && is_drawn(at)) {
            return false;
        }
        self.layers.drain(block);
        self.tidy();
        true
    }

    /// Puts another one like a layer over it, with everything in it. Says which one it is.
    pub fn copy_layer(&mut self, layer: usize) -> Id {
        let block = self.block(layer);
        let mut layers = self.layers[block].to_vec();
        let mut ids = BTreeMap::new();
        for layer in &mut layers {
            let id = self.new_id();
            ids.insert(std::mem::replace(&mut layer.id, id), id);
        }
        let mut cels = BTreeMap::new();
        for layer in &mut layers {
            layer.inside = layer.inside.map(|id| ids.get(&id).copied().unwrap_or(id));
            for cel in layer.cels.iter_mut().flatten() {
                // Those that were one are one again.
                *cel = *cels.entry(*cel).or_insert_with(|| {
                    let id = self.new_id();
                    let same = Rc::clone(&self.cels[cel]);
                    self.cels.insert(id, same);
                    id
                });
            }
        }
        let top = layers.last_mut();
        let id = top.map_or(0, |it| {
            it.name.push_str(" copy");
            it.id
        });
        self.layers.splice(layer + 1..layer + 1, layers);
        id
    }

    /// Puts a layer beside another or into a group. Says whether that made a difference.
    pub fn move_layer(&mut self, layer: Id, beside: Id, spot: Spot) -> bool {
        let Some((from, beside)) = self.place(layer).zip(self.place(beside)) else { return false };
        let block = self.block(from);
        let is_group = self.layers[beside].is_group;
        if block.contains(&beside) || (spot == Spot::Into && !is_group) {
            return false;
        }
        let before: Vec<_> = self.layers.iter().map(|it| (it.id, it.inside)).collect();
        let inside = match spot {
            Spot::Into => Some(self.layers[beside].id),
            _ => self.layers[beside].inside,
        };
        let to = match spot {
            Spot::Above => beside + 1,
            Spot::Into => beside,
            Spot::Below => self.block(beside).start,
        };
        let mut moved: Vec<Layer> = self.layers.drain(block.clone()).collect();
        if let Some(top) = moved.last_mut() {
            top.inside = inside;
        }
        let to = if to > block.start { to - moved.len() } else { to };
        self.layers.splice(to..to, moved);
        self.layers.iter().map(|it| (it.id, it.inside)).ne(before)
    }

    /// Lays a layer over the one under it, and makes one of the two. Says whether it could.
    pub fn merge_down(&mut self, layer: usize) -> bool {
        let Some(under) = layer.checked_sub(1) else { return false };
        let (upper, lower) = (&self.layers[layer], &self.layers[under]);
        if upper.is_group || lower.is_group || upper.inside != lower.inside {
            return false;
        }
        let (blend, opacity) = (upper.blend, upper.opacity);
        // Cels that are one stay one only if both layers have them so.
        let mut made: BTreeMap<_, Id> = BTreeMap::new();
        for frame in 0..self.frames.len() {
            let both = (self.cel_id(under, frame), self.cel_id(layer, frame));
            let Some(over) = self.cel(layer, frame).cloned() else { continue };
            if let Some(id) = made.get(&both) {
                self.layers[under].cels[frame] = Some(*id);
                continue;
            }
            let blank = || Cel { at: over.at, image: Image::new(0, 0), opacity: 255 };
            let mut cel = self.cel(under, frame).map_or_else(blank, |it| it.over(over.area()));
            let ([x, y], was) = (cel.at, cel.opacity);
            // How much of each is seen goes into the pixels, as there is only one of both now.
            let opacity = super::blend::times(over.opacity, opacity);
            let whole = cel.image.area();
            cel.image.change(whole, |at, under| {
                let pixel = over.get([at[0] + x, at[1] + y]);
                let faint = [under[0], under[1], under[2], super::blend::times(under[3], was)];
                blend.over(faint, pixel, opacity)
            });
            cel.opacity = 255;
            let id = self.new_id();
            self.cels.insert(id, Rc::new(cel));
            self.layers[under].cels[frame] = Some(id);
            made.insert(both, id);
        }
        self.layers.remove(layer);
        self.tidy();
        true
    }

    /// Adds a frame after another.
    pub fn add_frame(&mut self, after: usize, begin: Begin) {
        let at = after + 1;
        self.frames.insert(at, self.frames[after]);
        for layer in 0..self.layers.len() {
            let is_linked = begin == Begin::Link || self.layers[layer].is_linked;
            let cel = match (begin, self.cel_id(layer, after)) {
                (Begin::Empty, _) | (_, None) => None,
                (_, Some(id)) if is_linked => Some(id),
                (_, Some(id)) => Some(self.another(id)),
            };
            self.layers[layer].cels.insert(at, cel);
        }
        for it in &mut self.animations {
            it.from += usize::from(it.from >= at);
            // One that is added at the end of an animation belongs to it.
            it.to += usize::from(it.to >= after);
        }
    }

    /// A cel like another, that is drawn on by itself.
    fn another(&mut self, id: Id) -> Id {
        let new = self.new_id();
        let same = Rc::clone(&self.cels[&id]);
        self.cels.insert(new, same);
        new
    }

    /// Takes some frames out. One always stays.
    pub fn remove_frames(&mut self, frames: Range<usize>) {
        let frames = frames.start..frames.end.min(self.frames.len());
        let gone = if frames.len() == self.frames.len() { frames.start + 1 } else { frames.start }
            ..frames.end;
        self.frames.drain(gone.clone());
        for layer in &mut self.layers {
            layer.cels.drain(gone.clone());
        }
        let left = |at: usize| at - at.min(gone.end).saturating_sub(gone.start);
        self.animations.retain(|it| it.from < gone.start || it.to >= gone.end);
        for it in &mut self.animations {
            let last = left(it.to + 1);
            (it.from, it.to) = (left(it.from), last.max(1) - 1);
        }
        self.tidy();
    }

    /// Puts some frames in front of another one, or at the end. Animations keep their places.
    pub fn move_frames(&mut self, frames: Range<usize>, before: usize) {
        if frames.contains(&before) || before > self.frames.len() {
            return;
        }
        let mut order: Vec<usize> =
            (0..self.frames.len()).filter(|at| !frames.contains(at)).collect();
        let to = order.iter().position(|at| *at >= before).unwrap_or(order.len());
        order.splice(to..to, frames);
        self.order_frames(&order);
    }

    /// Has some frames the other way around.
    pub fn reverse_frames(&mut self, frames: Range<usize>) {
        let mut order: Vec<usize> = (0..self.frames.len()).collect();
        order[frames].reverse();
        self.order_frames(&order);
    }

    fn order_frames(&mut self, order: &[usize]) {
        self.frames = order.iter().map(|at| self.frames[*at]).collect();
        for layer in &mut self.layers {
            layer.cels = order.iter().map(|at| layer.cels[*at]).collect();
        }
    }

    /// Puts the cel of one place at another, and leaves a copy if it is told to.
    pub fn move_cel(&mut self, from: (usize, usize), to: (usize, usize), is_copy: bool) {
        if from == to || self.layers[to.0].is_group {
            return;
        }
        let cel = self.cel_id(from.0, from.1);
        let cel = if is_copy { cel.map(|id| self.another(id)) } else { cel };
        if !is_copy {
            self.layers[from.0].cels[from.1] = None;
        }
        self.layers[to.0].cels[to.1] = cel;
        self.tidy();
    }

    /// Has some frames of a layer show the cel of the first of them.
    pub fn link(&mut self, layer: usize, frames: Range<usize>) {
        let cel = self.cel_id(layer, frames.start);
        for frame in frames {
            self.layers[layer].cels[frame] = cel;
        }
        self.tidy();
    }

    /// Gives a frame a cel of its own, if it shows the one of another.
    pub fn unlink(&mut self, layer: usize, frame: usize) {
        if let Some(id) = self.cel_id(layer, frame).filter(|_| self.is_shared(layer, frame)) {
            self.layers[layer].cels[frame] = Some(self.another(id));
        }
    }

    /// Whether another frame shows the same cel.
    pub fn is_shared(&self, layer: usize, frame: usize) -> bool {
        let id = self.cel_id(layer, frame);
        id.is_some() && self.layers[layer].cels.iter().filter(|it| **it == id).count() > 1
    }

    /// The animation that a frame is in. If it is in several, it is the shortest.
    pub fn animation_at(&self, frame: usize) -> Option<usize> {
        let there = self.animations.iter().enumerate();
        let there = there.filter(|(_, it)| (it.from..=it.to).contains(&frame));
        there.min_by_key(|(_, it)| it.to - it.from).map(|(at, _)| at)
    }

    /// Whether it is only a picture, so that a PNG has all there is to it.
    pub fn is_plain(&self) -> bool {
        let [layer] = &*self.layers else { return false };
        let is_usual = !layer.is_group && layer.is_visible && layer.opacity == 255;
        self.frames.len() == 1
            && self.animations.is_empty()
            && self.slices.is_empty()
            && self.reference.is_none()
            && is_usual
            && layer.blend == Blend::Normal
    }

    /// What is seen of a part of a frame.
    pub fn flatten(&self, frame: usize, area: Area) -> Image {
        let mut image = Image::new(area.w, area.h);
        self.lay(None, frame, area, &mut image);
        image
    }

    /// Lays all that is in a group over what there is already, or all that is in none.
    fn lay(&self, inside: Option<Id>, frame: usize, area: Area, image: &mut Image) {
        for (at, layer) in self.layers.iter().enumerate() {
            if layer.inside != inside || !layer.is_visible || layer.opacity == 0 {
                continue;
            }
            if layer.is_group {
                if layer.blend == Blend::Normal && layer.opacity == 255 {
                    self.lay(Some(layer.id), frame, area, image);
                    continue;
                }
                let mut whole = Image::new(area.w, area.h);
                self.lay(Some(layer.id), frame, area, &mut whole);
                image.change(whole.area(), |at, under| {
                    layer.blend.over(under, whole.get(at), layer.opacity)
                });
            } else if let Some(cel) = self.cel(at, frame) {
                let opacity = super::blend::times(cel.opacity, layer.opacity);
                let here = cel.area().and(area).moved([-area.x, -area.y]);
                image.change(here, |[x, y], under| {
                    layer.blend.over(under, cel.get([x + area.x, y + area.y]), opacity)
                });
            }
        }
    }

    /// The frame that comes after one, and which way it goes on from there. Within an animation
    /// it goes round in that, and elsewhere through all of them.
    pub fn after(&self, frame: usize, is_forward: bool) -> (usize, bool) {
        let last = self.frames.len() - 1;
        let (from, to, way) = match self.animation_at(frame) {
            Some(at) => (self.animations[at].from, self.animations[at].to, self.animations[at].way),
            None => (0, last, Way::Forward),
        };
        let (on, back) = ((frame + 1, true), (frame.wrapping_sub(1), false));
        match way {
            _ if from == to => (frame, is_forward),
            Way::Forward => (if frame >= to { from } else { frame + 1 }, true),
            Way::Back => (if frame <= from { to } else { frame - 1 }, false),
            Way::PingPong if is_forward => {
                if frame >= to {
                    back
                } else {
                    on
                }
            }
            Way::PingPong => {
                if frame <= from {
                    on
                } else {
                    back
                }
            }
        }
    }

    /// How many frames are beside each other in the sheet, and how many rows it has.
    pub fn grid(&self) -> [usize; 2] {
        let count = self.frames.len();
        let columns = if self.columns == 0 { count } else { self.columns.min(count) };
        [columns, count.div_ceil(columns)]
    }

    /// Every frame in one picture, as a game reads them.
    pub fn sheet(&self) -> Image {
        let [columns, rows] = self.grid();
        let (w, h) = (self.width, self.height);
        let frames: Vec<Image> =
            (0..self.frames.len()).map(|it| self.flatten(it, self.area())).collect();
        Image::from_fn(w * columns as i32, h * rows as i32, |[x, y]| {
            let at = (y / h) as usize * columns + (x / w) as usize;
            frames.get(at).map_or(CLEAR, |it| it.get([x % w, y % h]))
        })
    }

    /// Has one layer with the frames that a sheet of them shows.
    pub fn take_sheet(&mut self, sheet: &Image) {
        let [columns, _] = self.grid();
        let empty = Sprite::new(self.width, self.height);
        (self.layers, self.next) = (empty.layers, empty.next);
        self.cels.clear();
        self.layers[0].cels = vec![None; self.frames.len()];
        for at in 0..self.frames.len() {
            let [x, y] = [(at % columns) as i32 * self.width, (at / columns) as i32 * self.height];
            let image = sheet.part(Area::new(x, y, self.width, self.height));
            self.put(0, at, Cel { at: [0, 0], image, opacity: 255 });
        }
    }

    /// Takes a sheet of one frame apart into frames of a size. Those at its end with nothing on
    /// them are left out. Says whether there was one to take apart.
    pub fn split(&mut self, width: i32, height: i32) -> bool {
        let is_one = self.frames.len() == 1 && width > 0 && height > 0;
        let [columns, rows] = [self.width / width.max(1), self.height / height.max(1)];
        if !is_one || columns * rows < 2 {
            return false;
        }
        let part = |at: i32| Area::new(at % columns * width, at / columns * height, width, height);
        let is_used = |at: &i32| !self.flatten(0, part(*at)).is_clear();
        let count = (0..columns * rows).rev().find(is_used).map_or(1, |at| at + 1);
        let old: Vec<_> = (0..self.layers.len()).map(|at| self.cel(at, 0).cloned()).collect();
        self.frames = vec![self.frames[0]; count as usize];
        (self.width, self.height, self.columns) = (width, height, columns as usize);
        self.every_slice(|it| it);
        for (layer, cel) in old.into_iter().enumerate() {
            self.layers[layer].cels = vec![None; count as usize];
            let Some(cel) = cel else { continue };
            for frame in 0..count {
                let image = cel.over(part(frame));
                let image = image.image.part(part(frame).moved([-image.at[0], -image.at[1]]));
                if !image.is_clear() {
                    let cel = Cel { at: [0, 0], image, opacity: cel.opacity };
                    self.put(layer, frame as usize, cel);
                }
            }
        }
        self.tidy();
        true
    }

    /// Changes every cel.
    fn every(&mut self, change: impl Fn(&Cel) -> Cel) {
        for cel in self.cels.values_mut() {
            *cel = Rc::new(change(cel));
        }
    }

    /// Makes the sprite as large as a part of it is, which can reach over its edges.
    pub fn crop(&mut self, area: Area) {
        let area = Area::new(area.x, area.y, area.w.min(MOST_SIDE), area.h.min(MOST_SIDE));
        if area.is_empty() || area == self.area() {
            return;
        }
        self.every(|cel| {
            let part = cel.area().and(area);
            let image = cel.image.part(part.moved([-cel.at[0], -cel.at[1]]));
            Cel { at: [part.x - area.x, part.y - area.y], image, opacity: cel.opacity }
        });
        (self.width, self.height) = (area.w, area.h);
        self.every_slice(|it| it.moved([-area.x, -area.y]));
        if let Some(it) = &mut self.reference {
            it.at = [it.at[0] - area.x, it.at[1] - area.y];
        }
    }

    /// The smallest part of it that shows everything in every frame.
    pub fn bounds(&self) -> Area {
        self.cels.values().fold(Area::default(), |all, it| all.with(it.bounds().and(self.area())))
    }

    /// Draws everything in another size.
    pub fn scale(&mut self, width: i32, height: i32) {
        let (width, height) = (width.clamp(1, MOST_SIDE), height.clamp(1, MOST_SIDE));
        let whole = self.area();
        self.every(|cel| {
            let image = cel.over(whole);
            let image = image.image.part(whole.moved([-image.at[0], -image.at[1]]));
            Cel { at: [0, 0], image: image.scaled(width, height), opacity: cel.opacity }
        });
        (self.width, self.height) = (width, height);
        let scaled = |[x, y]: [i32; 2]| [x * width / whole.w, y * height / whole.h];
        self.every_slice(|it| {
            let ([x, y], [right, bottom]) =
                (scaled([it.x, it.y]), scaled([it.right(), it.bottom()]));
            Area::new(x, y, (right - x).max(1), (bottom - y).max(1))
        });
        if let Some(it) = &mut self.reference {
            (it.at, it.width) = (scaled(it.at), scaled([it.width, 0])[0].max(1));
        }
    }

    /// Turns everything by a quarter, clockwise.
    pub fn turn(&mut self) {
        let height = self.height;
        self.every(|cel| Cel {
            at: [height - cel.at[1] - cel.image.height(), cel.at[0]],
            image: cel.image.turned(),
            opacity: cel.opacity,
        });
        (self.width, self.height) = (self.height, self.width);
        self.every_slice(|it| Area::new(height - it.bottom(), it.x, it.h, it.w));
    }

    /// Has everything the other way around, from left to right or upside down.
    pub fn flip(&mut self, is_across: bool) {
        let (width, height) = (self.width, self.height);
        self.every(|cel| {
            let [x, y] = cel.at;
            let (at, image) = if is_across {
                ([width - x - cel.image.width(), y], cel.image.flipped_across())
            } else {
                ([x, height - y - cel.image.height()], cel.image.flipped_down())
            };
            Cel { at, image, opacity: cel.opacity }
        });
        self.every_slice(|it| {
            if is_across {
                Area { x: width - it.right(), ..it }
            } else {
                Area { y: height - it.bottom(), ..it }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];

    fn dot(at: [i32; 2], color: Rgba) -> Cel {
        Cel { at, image: Image::from_fn(1, 1, |_| color), opacity: 255 }
    }

    fn names(sprite: &Sprite) -> String {
        let name =
            |at: usize| format!("{}{}", ">".repeat(sprite.depth(at)), sprite.layers[at].name);
        (0..sprite.layers.len()).map(name).collect::<Vec<_>>().join(" ")
    }

    /// Four layers that are called a, b, c and d.
    fn layers() -> (Sprite, [Id; 4]) {
        let mut sprite = Sprite::new(4, 4);
        for _ in 0..3 {
            sprite.add_layer(None);
        }
        for (layer, name) in sprite.layers.iter_mut().zip(["a", "b", "c", "d"]) {
            layer.name = name.to_owned();
        }
        let ids = std::array::from_fn(|at| sprite.layers[at].id);
        (sprite, ids)
    }

    #[test]
    fn a_group_keeps_what_is_in_it() {
        let (mut sprite, [a, b, c, d]) = layers();
        let group = sprite.add_group(Some(1));
        assert_eq!(names(&sprite), "a >b Group 1 c d");
        assert!(sprite.move_layer(d, group, Spot::Into));
        assert_eq!(names(&sprite), "a >b >d Group 1 c");
        assert!(sprite.move_layer(a, d, Spot::Below));
        assert_eq!(names(&sprite), ">b >a >d Group 1 c");
        assert!(sprite.move_layer(group, c, Spot::Above));
        assert_eq!(names(&sprite), "c >b >a >d Group 1");
        assert!(!sprite.move_layer(group, b, Spot::Above), "it can't go into itself");
        assert!(!sprite.move_layer(c, b, Spot::Into), "that is no group");
        let copy = sprite.copy_layer(4);
        assert_eq!(names(&sprite), "c >b >a >d Group 1 >b >a >d Group 1 copy");
        assert!(sprite.remove_layer(4));
        assert_eq!(names(&sprite), "c >b >a >d Group 1 copy");
        assert_eq!(sprite.place(copy), Some(4));
        assert!(sprite.remove_layer(0));
        assert!(!sprite.remove_layer(3), "there would be nothing left to draw on");
        assert!(sprite.move_layer(sprite.layers[0].id, copy, Spot::Below));
        assert_eq!(names(&sprite), "b >a >d Group 1 copy");
    }

    #[test]
    fn a_closed_or_hidden_group_is_so_for_all_that_is_in_it() {
        let (mut sprite, _) = layers();
        sprite.add_group(Some(1));
        sprite.put(1, 0, dot([0, 0], RED));
        sprite.put(0, 0, dot([0, 0], BLUE));
        assert_eq!(sprite.flatten(0, sprite.area()).get([0, 0]), RED);
        sprite.layers[2].is_visible = false;
        assert_eq!(sprite.flatten(0, sprite.area()).get([0, 0]), BLUE);
        assert!(!sprite.is_seen(1) && sprite.layers[1].is_visible);
        sprite.layers[2].is_visible = true;
        sprite.layers[2].opacity = 128;
        assert_eq!(sprite.flatten(0, sprite.area()).get([0, 0]), [128, 0, 127, 255]);
        (sprite.layers[2].is_open, sprite.layers[2].is_locked) = (false, true);
        assert!(!sprite.is_listed(1) && sprite.is_listed(2));
        assert!(!sprite.is_free(1) && !sprite.is_free(2) && sprite.is_free(0));
    }

    #[test]
    fn a_layer_is_merged_as_it_was_seen() {
        let (mut sprite, _) = layers();
        sprite.put(0, 0, dot([0, 0], BLUE));
        sprite.put(1, 0, dot([0, 0], RED));
        sprite.put(1, 0, Cel { opacity: 200, ..dot([0, 0], RED) });
        sprite.layers[1].opacity = 100;
        sprite.add_frame(0, Begin::Link);
        let before = sprite.sheet();
        assert!(sprite.merge_down(1));
        assert_eq!(names(&sprite), "a c d");
        assert_eq!(sprite.sheet(), before);
        assert!(sprite.is_shared(0, 0), "what was one is one");
        assert_eq!(sprite.cels.len(), 1);
    }

    #[test]
    fn frames_are_added_and_animations_follow() {
        let mut sprite = Sprite::new(2, 2);
        sprite.put(0, 0, dot([0, 0], RED));
        sprite.add_frame(0, Begin::Copy);
        sprite.add_frame(1, Begin::Empty);
        sprite.add_frame(1, Begin::Link);
        let ids: Vec<_> = (0..4).map(|at| sprite.cel_id(0, at)).collect();
        assert!(ids[0] != ids[1] && ids[1] == ids[2] && ids[3].is_none());
        let walk =
            |from, to| Animation { name: "walk".into(), from, to, way: Way::Forward, color: RED };
        sprite.animations = vec![walk(1, 2)];
        let at = |sprite: &Sprite| sprite.animations.first().map(|it| (it.from, it.to));
        sprite.add_frame(2, Begin::Copy);
        assert_eq!(at(&sprite), Some((1, 3)), "one at its end is in it");
        sprite.add_frame(0, Begin::Copy);
        assert_eq!(at(&sprite), Some((2, 4)), "one before it isn't");
        sprite.remove_frames(1..3);
        assert_eq!((at(&sprite), sprite.frames.len()), (Some((1, 2)), 4));
        sprite.remove_frames(1..3);
        assert_eq!(at(&sprite), None);
        sprite.remove_frames(0..9);
        assert_eq!((sprite.frames.len(), sprite.layers[0].cels.len()), (1, 1));
    }

    #[test]
    fn frames_change_places() {
        let mut sprite = Sprite::new(1, 1);
        for at in 1..5 {
            sprite.add_frame(at - 1, Begin::Empty);
            sprite.frames[at].time = at as u32;
        }
        let times = |sprite: &Sprite| sprite.frames.iter().map(|it| it.time).collect::<Vec<_>>();
        sprite.move_frames(1..3, 5);
        assert_eq!(times(&sprite), [100, 3, 4, 1, 2]);
        sprite.move_frames(3..5, 1);
        assert_eq!(times(&sprite), [100, 1, 2, 3, 4]);
        sprite.move_frames(1..3, 2);
        sprite.reverse_frames(1..4);
        assert_eq!(times(&sprite), [100, 3, 2, 1, 4]);
    }

    #[test]
    fn a_sheet_is_taken_apart_and_put_together() {
        let sheet = Image::from_fn(6, 4, |[x, y]| match (x / 2, y / 2) {
            (2, 1) => CLEAR,
            (x, y) => [x as u8, y as u8, 0, 255],
        });
        let mut sprite = Sprite::from_image(sheet.clone());
        assert!(sprite.split(2, 2));
        assert_eq!((sprite.width, sprite.frames.len(), sprite.grid()), (2, 5, [3, 2]));
        assert_eq!(sprite.flatten(4, sprite.area()).get([0, 0]), [1, 1, 0, 255]);
        assert_eq!(sprite.sheet(), sheet);
        assert!(!sprite.split(1, 1), "it is one already");
        assert!(!Sprite::new(4, 4).split(4, 4));
    }

    #[test]
    fn all_of_it_is_cropped_turned_and_flipped() {
        let mut sprite = Sprite::new(4, 2);
        sprite.put(0, 0, dot([3, 0], RED));
        let seen = |sprite: &Sprite| sprite.bounds();
        sprite.turn();
        assert_eq!((sprite.width, sprite.height), (2, 4));
        assert_eq!(seen(&sprite), Area::new(1, 3, 1, 1));
        sprite.flip(true);
        assert_eq!(seen(&sprite), Area::new(0, 3, 1, 1));
        sprite.flip(false);
        assert_eq!(seen(&sprite), Area::new(0, 0, 1, 1));
        sprite.crop(Area::new(-1, -2, 5, 5));
        assert_eq!((sprite.width, seen(&sprite)), (5, Area::new(1, 2, 1, 1)));
        sprite.scale(10, 5);
        assert_eq!(seen(&sprite), Area::new(2, 2, 2, 1));
        sprite.crop(sprite.bounds());
        assert_eq!((sprite.width, sprite.height), (2, 1));
    }

    #[test]
    fn frames_follow_each_other_as_an_animation_says() {
        let mut sprite = Sprite::new(1, 1);
        (0..4).for_each(|at| sprite.add_frame(at, Begin::Empty));
        let run = |sprite: &Sprite, start: usize| {
            let (mut at, mut frames) = ((start, true), vec![start]);
            (0..5).for_each(|_| {
                at = sprite.after(at.0, at.1);
                frames.push(at.0);
            });
            frames
        };
        assert_eq!(run(&sprite, 2), [2, 3, 4, 0, 1, 2]);
        let walk =
            Animation { name: String::new(), from: 1, to: 3, way: Way::Forward, color: CLEAR };
        sprite.animations = vec![walk];
        assert_eq!(run(&sprite, 2), [2, 3, 1, 2, 3, 1]);
        sprite.animations[0].way = Way::Back;
        assert_eq!(run(&sprite, 2), [2, 1, 3, 2, 1, 3]);
        sprite.animations[0].way = Way::PingPong;
        assert_eq!(run(&sprite, 2), [2, 3, 2, 1, 2, 3]);
        assert_eq!(run(&sprite, 0), [0, 1, 2, 3, 2, 1]);
        sprite.animations[0].to = 1;
        assert_eq!(run(&sprite, 1), [1; 6]);
    }
}
