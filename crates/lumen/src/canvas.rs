//! What a game draws with: its shapes, pictures and text become triangles, which
//! a [`Painter`] turns into pixels at the end of the frame.

use crate::assets;
use crate::atlas::Shelves;
use crate::color::Color;
use crate::paint::{Area, Blend, Draw, Filter, Frame, Painter, Shade, Step, TextureId, Vertex};
use crate::shader::Shader;
use crate::transform::Transform;
use crate::view::View;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The side of the texture that small images share.
const PAGE: u32 = 2048;

/// The largest side that an image can have to share it.
const SMALL: u32 = 512;

/// How many corners are gathered before they are drawn, whatever comes next.
const MOST_CORNERS: usize = 1 << 20;

/// The side of the picture of a shape.
const SHAPE: u32 = 64;

/// How many bits are put together at a time.
const MOST_BITS: usize = 1 << 14;

/// How far from the edges of a part the texture is read, in its pixels.
const INSET: f32 = 1.0 / 128.0;

/// Textures that nothing uses any more. They go once the frame that may still draw
/// them is done.
pub type Bin = Rc<RefCell<Vec<TextureId>>>;

/// The pixels of an image that was loaded, and where the painter has them.
pub struct Picture {
    /// How wide and how tall it is.
    size: Cell<[u32; 2]>,
    /// Red, green, blue and alpha, row by row.
    pub pixels: RefCell<Vec<u8>>,
    /// Where it is in the texture that small images share.
    shared: Cell<Option<(TextureId, [u32; 2])>>,
    /// The texture that has nothing else, if one was needed.
    own: Cell<Option<TextureId>>,
    filter: Cell<Filter>,
}

impl Picture {
    /// How wide and how tall it is, which can change while a game is being made.
    pub fn size(&self) -> [u32; 2] {
        self.size.get()
    }
}

/// A texture to draw into, which is let go of with the last thing that uses it.
pub struct Surface {
    /// The texture.
    pub texture: TextureId,
    /// How wide it is.
    pub width: i32,
    /// How tall it is.
    pub height: i32,
    bin: Bin,
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.bin.borrow_mut().push(self.texture);
    }
}

/// Where something goes: a position, a turn and a size, around a point of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// How far right.
    pub x: f64,
    /// How far down.
    pub y: f64,
    /// How far it is turned, in radians.
    pub turn: f64,
    /// How much larger it is, across and down.
    pub scale: [f64; 2],
    /// The point of it that is at the position.
    pub origin: [f64; 2],
}

impl Place {
    /// A place with nothing turned or stretched.
    pub fn at(x: f64, y: f64) -> Place {
        Place { x, y, turn: 0.0, scale: [1.0, 1.0], origin: [0.0, 0.0] }
    }

    fn transform(&self) -> Transform {
        Transform::placed([self.x, self.y], self.turn, self.scale, self.origin)
    }
}

/// What a small thing looks like that has no picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A square.
    #[default]
    Square,
    /// A circle.
    Circle,
    /// A circle that fades out from its middle on.
    Glow,
}

/// One of many small things that are drawn together, such as a spark.
#[derive(Clone, Copy, Debug)]
pub struct Bit {
    /// Where its middle is.
    pub at: [f32; 2],
    /// How far it is turned, in radians.
    pub turn: f32,
    /// How wide and how tall it is.
    pub size: [f32; 2],
    /// What it is drawn in.
    pub color: Color,
    /// Which of the parts of the picture it shows.
    pub part: u32,
}

/// A place on the way of a ribbon.
#[derive(Clone, Copy, Debug)]
pub struct Knot {
    /// Where it is.
    pub at: [f32; 2],
    /// How wide the ribbon is there.
    pub width: f32,
    /// What it is drawn in there.
    pub color: Color,
}

/// What `push("all")` puts aside.
struct Saved {
    color: Color,
    line_width: f64,
    point_size: f64,
    blend: Blend,
    scissor: Option<Area>,
    shader: Option<Rc<Shader>>,
}

/// Everything that decides what drawing looks like, and what has been drawn.
pub struct Canvas {
    painter: Box<dyn Painter>,
    frame: Frame,
    bin: Bin,
    page: Option<(TextureId, Shelves)>,
    pictures: HashMap<PathBuf, Rc<Picture>>,
    /// Those that Lumen made itself.
    shapes: HashMap<Shape, Rc<Picture>>,
    /// How the game fits into its window.
    pub view: View,
    /// What everything is drawn in.
    pub color: Color,
    /// What a frame starts out as.
    pub background: Color,
    /// How thick lines are.
    pub line_width: f64,
    /// How large points are.
    pub point_size: f64,
    /// How drawing mixes with what is there.
    pub blend: Blend,
    /// The only part that is drawn to.
    pub scissor: Option<Area>,
    /// The seconds that shaders are told.
    pub time: f64,
    transforms: Vec<Transform>,
    saved: Vec<Option<Saved>>,
    target: Option<Rc<Surface>>,
    shader: Option<Rc<Shader>>,
    /// What the last shade was made from.
    shaded: Option<(Rc<Shader>, u64)>,
    /// How many pixels the painter's screen has now.
    screen: [i32; 2],
    /// The corners of circles, by how many each has.
    circles: Vec<Option<Rc<[[f64; 2]]>>>,
    /// Memory for points that are being drawn.
    spare: Vec<[f32; 2]>,
}

impl Canvas {
    /// A canvas for a window, which has the size of the painter's screen.
    pub fn new(painter: Box<dyn Painter>, width: i32, height: i32) -> Canvas {
        Canvas {
            painter,
            frame: Frame::default(),
            bin: Bin::default(),
            page: None,
            pictures: HashMap::new(),
            shapes: HashMap::new(),
            view: View::new(width, height),
            color: Color::WHITE,
            background: Color::BLACK,
            line_width: 1.0,
            point_size: 1.0,
            blend: Blend::Alpha,
            scissor: None,
            time: 0.0,
            transforms: vec![Transform::IDENTITY],
            saved: Vec::new(),
            target: None,
            shader: None,
            shaded: None,
            screen: [width, height],
            circles: Vec::new(),
            spare: Vec::new(),
        }
    }

    /// Goes back to how a game finds it, in a window of a size. Images are read again, as
    /// they may have changed.
    pub fn reset(&mut self, [width, height]: [i32; 2]) {
        self.begin();
        self.flush();
        let loaded = self.pictures.drain().map(|(_, picture)| picture);
        for picture in loaded.chain(self.shapes.drain().map(|(_, picture)| picture)) {
            if let Some(texture) = picture.own.take() {
                self.painter.drop_texture(texture);
            }
        }
        if let Some((texture, _)) = self.page.take() {
            self.painter.drop_texture(texture);
        }
        self.view = View::new(width, height);
        self.background = Color::BLACK;
        self.time = 0.0;
    }

    /// What it paints with.
    pub fn painter(&mut self) -> &mut dyn Painter {
        &mut *self.painter
    }

    /// Follows the window to another size.
    pub fn resize(&mut self, width: i32, height: i32) {
        if self.view.window == [width, height] || width <= 0 || height <= 0 {
            return;
        }
        self.view.resize(width, height);
        self.resize_screen(self.view.window);
    }

    fn resize_screen(&mut self, size: [i32; 2]) {
        if self.screen != size {
            self.flush();
            self.painter.resize(size[0] as u32, size[1] as u32);
            self.screen = size;
        }
    }

    // Frames

    /// Starts a frame, from the same state each time: a game that forgets to undo
    /// something would otherwise draw its next frame somewhere else.
    pub fn begin(&mut self) {
        self.resize_screen(self.view.window);
        self.target = None;
        self.shader = None;
        self.saved.clear();
        self.transforms.clear();
        self.transforms.push(self.view.transform());
        self.color = Color::WHITE;
        self.line_width = 1.0;
        self.point_size = 1.0;
        self.blend = Blend::Alpha;
        self.scissor = None;
        self.clear(self.background);
    }

    /// Starts a frame of Lumen's own, with a pixel for each of the display's. A game's
    /// next frame has its own size again.
    pub fn begin_plain(&mut self, size: [i32; 2], background: Color) {
        self.begin();
        self.resize_screen(size);
        self.change_transform(|_| Transform::IDENTITY);
        self.clear(background);
    }

    /// Covers what is beside the game's space.
    pub fn draw_bars(&mut self) {
        self.set_target(None);
        self.shader = None;
        self.scissor = None;
        self.blend = Blend::None;
        let bars: Vec<Area> = self.view.bars().collect();
        for bar in bars {
            let [x, y, width, height] =
                [bar.x, bar.y, bar.width, bar.height].map(|side| side as f32);
            self.fill_box([x, y], [width, height], Color::BLACK);
        }
        // A game may draw into a target before its next frame begins.
        self.blend = Blend::Alpha;
    }

    /// Finishes a frame, and shows it in a window with a number of pixels.
    pub fn end(&mut self, window: [u32; 2]) {
        self.flush();
        self.painter.show(window);
    }

    /// Paints what has been gathered.
    pub fn flush(&mut self) {
        self.painter.paint(&self.frame);
        self.frame.clear();
        self.shaded = None;
        for texture in self.bin.take() {
            self.painter.drop_texture(texture);
        }
    }

    /// The window as it is now.
    pub fn pixels(&mut self) -> Result<Vec<u8>, String> {
        self.resize_screen(self.view.window);
        self.flush();
        self.painter.pixels()
    }

    // State

    /// What is drawn into, or `None` for the window.
    pub fn target(&self) -> Option<&Rc<Surface>> {
        self.target.as_ref()
    }

    /// Changes what is drawn into, which starts from its own top left corner.
    pub fn set_target(&mut self, target: Option<Rc<Surface>>) {
        self.target = target;
        self.reset_transform();
    }

    /// Changes the shader, or goes back to Lumen's own.
    pub fn set_shader(&mut self, shader: Option<Rc<Shader>>) {
        self.shader = shader;
    }

    /// The size of what is drawn into.
    pub fn size(&self) -> [i32; 2] {
        self.target.as_ref().map_or(self.view.window, |target| [target.width, target.height])
    }

    /// Where drawing goes now.
    pub fn transform(&self) -> Transform {
        self.transforms[self.transforms.len() - 1]
    }

    /// Changes where drawing goes.
    pub fn change_transform(&mut self, change: impl FnOnce(Transform) -> Transform) {
        let last = self.transforms.len() - 1;
        self.transforms[last] = change(self.transforms[last]);
    }

    /// Goes back to the game's own space.
    pub fn reset_transform(&mut self) {
        let base = if self.target.is_some() { Transform::IDENTITY } else { self.view.transform() };
        self.change_transform(|_| base);
    }

    /// Puts the transform aside until [`pop`](Self::pop), and the rest of the state
    /// too if asked.
    pub fn push(&mut self, all: bool) {
        self.transforms.push(self.transform());
        self.saved.push(all.then(|| Saved {
            color: self.color,
            line_width: self.line_width,
            point_size: self.point_size,
            blend: self.blend,
            scissor: self.scissor,
            shader: self.shader.clone(),
        }));
    }

    /// Takes back what was put aside last, if anything was.
    pub fn pop(&mut self) {
        let Some(saved) = self.saved.pop() else {
            return;
        };
        self.transforms.pop();
        if let Some(saved) = saved {
            self.color = saved.color;
            self.line_width = saved.line_width;
            self.point_size = saved.point_size;
            self.blend = saved.blend;
            self.scissor = saved.scissor;
            self.shader = saved.shader;
        }
    }

    /// Draws only inside a rectangle, or the box around it if it is turned.
    pub fn set_scissor(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let [left, top, right, bottom] = self.transform().bounds(x, y, width, height);
        self.scissor = Some(Area {
            x: left.floor() as i32,
            y: top.floor() as i32,
            width: (right - left).ceil() as i32,
            height: (bottom - top).ceil() as i32,
        });
    }

    /// The part of the game's space that can be seen: a corner and a size.
    pub fn visible(&self) -> Option<[f64; 4]> {
        let [width, height] = self.size().map(f64::from);
        let [left, top, right, bottom] =
            self.transform().inverse()?.bounds(0.0, 0.0, width, height);
        Some([left, top, right - left, bottom - top])
    }

    // Textures

    /// The picture in a file, which is loaded once.
    pub fn picture(
        &mut self,
        path: PathBuf,
        load: impl FnOnce(&PathBuf) -> Result<(u32, u32, Vec<u8>), String>,
    ) -> Result<Rc<Picture>, String> {
        if let Some(picture) = self.pictures.get(&path) {
            return Ok(picture.clone());
        }
        let (width, height, pixels) = load(&path)?;
        let picture = Rc::new(self.keep(width, height, pixels)?);
        self.pictures.insert(path, picture.clone());
        Ok(picture)
    }

    fn keep(&mut self, width: u32, height: u32, pixels: Vec<u8>) -> Result<Picture, String> {
        let shared =
            if width.max(height) <= SMALL { self.share(width, height, &pixels) } else { None };
        let mut own = None;
        if shared.is_none() {
            own = Some(self.painter.make_texture(width, height, Some(&pixels))?);
        }
        Ok(Picture {
            size: Cell::new([width, height]),
            pixels: RefCell::new(pixels),
            shared: Cell::new(shared),
            own: Cell::new(own),
            filter: Cell::default(),
        })
    }

    /// The pictures that were loaded from a file.
    pub fn pictures_of(&self, path: &Path) -> Vec<Rc<Picture>> {
        let is_it = |(known, _): &(&PathBuf, &Rc<Picture>)| assets::is_same(known, path);
        self.pictures.iter().filter(is_it).map(|(_, picture)| picture.clone()).collect()
    }

    /// Gives a picture other pixels, for everything that draws it.
    pub fn repaint(
        &mut self,
        picture: &Picture,
        (width, height, pixels): (u32, u32, Vec<u8>),
    ) -> Result<(), String> {
        self.flush();
        match picture.shared.get() {
            Some((texture, at)) if picture.size() == [width, height] => {
                self.painter.change_texture(texture, at, [width, height], &pixels);
                *picture.pixels.borrow_mut() = pixels;
            }
            // Its old place on a page that it shares stays empty until the game starts again.
            _ => {
                let new = self.keep(width, height, pixels)?;
                picture.size.set(new.size.get());
                picture.shared.set(new.shared.get());
                picture.pixels.swap(&new.pixels);
                picture.own.swap(&new.own);
                self.bin.borrow_mut().extend(new.own.take());
            }
        }
        // It is made anew when it is needed, from the new pixels.
        if picture.shared.get().is_some() {
            self.bin.borrow_mut().extend(picture.own.take());
        } else if let Some(own) = picture.own.get() {
            self.painter.set_filter(own, picture.filter.get());
        }
        Ok(())
    }

    fn share(&mut self, width: u32, height: u32, pixels: &[u8]) -> Option<(TextureId, [u32; 2])> {
        // A full page stays for as long as its images do, which is as long as the
        // game runs.
        for is_new in [false, true] {
            if is_new {
                self.page =
                    Some((self.painter.make_texture(PAGE, PAGE, None).ok()?, Shelves::new(PAGE)));
            }
            let Some((texture, shelves)) = &mut self.page else {
                continue;
            };
            if let Some(at) = shelves.place(width, height) {
                self.painter.change_texture(*texture, at, [width, height], pixels);
                return Some((*texture, at));
            }
        }
        None
    }

    /// The texture that has nothing but a picture.
    fn own_texture(&mut self, picture: &Picture) -> Option<TextureId> {
        if picture.own.get().is_none() {
            let [width, height] = picture.size();
            let made =
                self.painter.make_texture(width, height, Some(&picture.pixels.borrow())).ok()?;
            self.painter.set_filter(made, picture.filter.get());
            picture.own.set(Some(made));
        }
        picture.own.get()
    }

    /// Changes how a picture looks between its pixels.
    pub fn set_filter(&mut self, picture: &Picture, filter: Filter) {
        picture.filter.set(filter);
        if let Some(own) = picture.own.get() {
            // What was drawn before keeps the look it had.
            self.flush();
            self.painter.set_filter(own, filter);
        }
    }

    /// Makes something to draw into.
    pub fn make_surface(&mut self, width: i32, height: i32) -> Result<Surface, String> {
        let texture = self.painter.make_texture(width as u32, height as u32, None)?;
        Ok(Surface { texture, width, height, bin: self.bin.clone() })
    }

    // Drawing

    /// Fills everything with a colour.
    pub fn clear(&mut self, color: Color) {
        let target = self.target.as_ref().map(|target| target.texture);
        self.frame.steps.push(Step::Clear { target, color: color.0 });
    }

    fn shade(&mut self) -> Option<usize> {
        let shader = self.shader.as_ref()?;
        let version = shader.version();
        let is_same = self
            .shaded
            .as_ref()
            .is_some_and(|(last, at)| Rc::ptr_eq(last, shader) && *at == version);
        if !is_same {
            self.frame.shades.push(Shade {
                shader: shader.id(),
                time: self.time as f32,
                numbers: shader.numbers(),
            });
            self.shaded = Some((shader.clone(), version));
        }
        Some(self.frame.shades.len() - 1)
    }

    /// Adds triangles, given as corners and which of them make up each.
    fn add(
        &mut self,
        texture: Option<TextureId>,
        corners: &[Vertex],
        triangles: impl IntoIterator<Item = u32>,
    ) {
        self.add_with(texture, |frame, first| {
            frame.vertices.extend_from_slice(corners);
            frame.indices.extend(triangles.into_iter().map(|corner| first + corner));
        });
    }

    /// Adds a shape with four corners, all of which see the first.
    fn add_square(&mut self, texture: Option<TextureId>, corners: [Vertex; 4]) {
        self.add_with(texture, |frame, first| {
            frame.vertices.extend_from_slice(&corners);
            frame.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        });
    }

    /// Adds what a function writes, which is told the number that its first corner has.
    fn add_with(&mut self, texture: Option<TextureId>, write: impl FnOnce(&mut Frame, u32)) {
        if self.frame.vertices.len() > MOST_CORNERS {
            self.flush();
        }
        let shade = self.shade();
        let first = self.frame.vertices.len() as u32;
        let start = self.frame.indices.len() as u32;
        write(&mut self.frame, first);
        let end = self.frame.indices.len() as u32;
        let target = self.target.as_ref().map(|target| target.texture);
        let draw =
            Draw { target, texture, blend: self.blend, scissor: self.scissor, shade, start, end };
        if let Some(Step::Draw(last)) = self.frame.steps.last_mut()
            && *last == (Draw { start: last.start, end: last.end, ..draw })
        {
            last.end = end;
            return;
        }
        self.frame.steps.push(Step::Draw(draw));
    }

    /// Fills a shape whose corners all see its first one.
    fn fill(&mut self, points: impl ExactSizeIterator<Item = [f32; 2]>, color: Color) {
        let last = (points.len() as u32).saturating_sub(1);
        self.add_with(None, |frame, first| {
            frame.vertices.extend(points.map(|position| flat(position, color)));
            frame.indices.reserve(last as usize * 3);
            for corner in first + 1..first + last.max(1) {
                frame.indices.extend_from_slice(&[first, corner, corner + 1]);
            }
        });
    }

    /// Fills a rectangle of the surface, whatever the transform.
    pub fn fill_box(&mut self, at: [f32; 2], size: [f32; 2], color: Color) {
        let [x, y] = at;
        let [width, height] = size;
        let corners = [[x, y], [x + width, y], [x + width, y + height], [x, y + height]];
        self.add_square(None, corners.map(|position| flat(position, color)));
    }

    /// Fills a rectangle of the surface that has round corners. Its edge fades out over a
    /// number of pixels: one for a smooth edge, and many for a shadow.
    pub fn fill_round(&mut self, area: [f32; 4], radius: f32, fade: f32, color: Color) {
        let [x, y, width, height] = area;
        if radius <= 0.0 {
            return self.fill_box([x, y], [width, height], color);
        }
        // Any less, and the inside of one corner would lie beyond the next.
        let radius = radius.max(fade / 2.0).min(width / 2.0).min(height / 2.0);
        let steps = (radius.sqrt() * 2.0).ceil() as u32 + 1;
        let middles = [
            [x + width - radius, y + height - radius],
            [x + radius, y + height - radius],
            [x + radius, y + radius],
            [x + width - radius, y + radius],
        ];
        // From the inside out: the last corners can't be seen any more.
        let mut corners = Vec::new();
        for (quarter, [x, y]) in middles.into_iter().enumerate() {
            for step in 0..=steps {
                let turned = quarter as f32 + step as f32 / steps as f32;
                let (sin, cos) = (turned * std::f32::consts::FRAC_PI_2).sin_cos();
                let mut corner = |away: f32, color: Color| {
                    let position = [x + cos * away, y + sin * away];
                    corners.push(Vertex { position, uv: [0.5, 0.5], color: color.0 });
                };
                corner(radius - fade / 2.0, color);
                corner(radius + fade / 2.0, color.clear());
            }
        }
        let count = corners.len() as u32;
        let inside = (1..count / 2 - 1).flat_map(|corner| [0, corner * 2, corner * 2 + 2]);
        let edge = (0..count / 2).flat_map(|corner| {
            let [a, b] = [corner * 2, corner * 2 + 1];
            let [c, d] = [(a + 2) % count, (b + 2) % count];
            [a, b, d, a, d, c]
        });
        self.add(None, &corners, inside.chain(edge));
    }

    /// Draws a line on the surface through points that are not the same, with smooth
    /// edges.
    pub fn draw_curve(&mut self, points: &[[f32; 2]], thickness: f32, color: Color) {
        let toward = |a: [f32; 2], b: [f32; 2]| {
            let [x, y] = [b[0] - a[0], b[1] - a[1]];
            let length = x.hypot(y).max(f32::EPSILON);
            [x / length, y / length]
        };
        let last = points.len().saturating_sub(1);
        let mut corners = Vec::new();
        for (index, point) in points.iter().enumerate() {
            let before = points[index.saturating_sub(1)];
            let after = points[(index + 1).min(last)];
            let [x, y] = toward(before, after);
            for (away, color) in [
                (-thickness / 2.0 - 0.5, color.clear()),
                (-thickness / 2.0 + 0.5, color),
                (thickness / 2.0 - 0.5, color),
                (thickness / 2.0 + 0.5, color.clear()),
            ] {
                let position = [point[0] - y * away, point[1] + x * away];
                corners.push(Vertex { position, uv: [0.5, 0.5], color: color.0 });
            }
        }
        let strips = (0..last as u32).flat_map(|point| (0..3).map(move |row| point * 4 + row));
        self.add(None, &corners, strips.flat_map(|a| [a, a + 1, a + 5, a, a + 5, a + 4]));
    }

    /// Fills a shape, given as the coordinates of its corners.
    pub fn fill_polygon(&mut self, points: &[f64]) {
        if points.len() >= 6 {
            self.fill(moved(self.transform(), points), self.color);
        }
    }

    /// Draws points, given as their coordinates.
    pub fn draw_points(&mut self, points: &[f64]) {
        let size = (self.point_size * self.transform().size()) as f32;
        for [x, y] in moved(self.transform(), points) {
            if size <= 1.5 {
                self.fill_box([(x + 0.5).floor(), (y + 0.5).floor()], [1.0, 1.0], self.color);
            } else {
                self.fill_box([x - size / 2.0, y - size / 2.0], [size, size], self.color);
            }
        }
    }

    /// Draws a line through points, given as their coordinates, and back to the
    /// first if it is closed.
    pub fn draw_line(&mut self, points: &[f64], closed: bool) {
        if points.len() < 4 {
            return;
        }
        let mut all = std::mem::take(&mut self.spare);
        all.clear();
        all.extend(moved(self.transform(), points));
        if closed && all.len() > 2 {
            all.push(all[0]);
        }
        let width = self.line_width * self.transform().size();
        if width <= 1.5 {
            self.draw_hairline(&all);
        } else {
            self.draw_thick(&all, width);
        }
        self.spare = all;
    }

    fn draw_thick(&mut self, points: &[[f32; 2]], width: f64) {
        let half = (width / 2.0) as f32;
        for ends in points.windows(2) {
            let [[x1, y1], [x2, y2]] = [ends[0], ends[1]];
            let (dx, dy) = (x2 - x1, y2 - y1);
            let length = dx.hypot(dy);
            if length == 0.0 {
                continue;
            }
            let (nx, ny) = (-dy / length * half, dx / length * half);
            let sides =
                [[x1 + nx, y1 + ny], [x2 + nx, y2 + ny], [x2 - nx, y2 - ny], [x1 - nx, y1 - ny]];
            self.add_square(None, sides.map(|position| flat(position, self.color)));
        }
        for [x, y] in &points[1..points.len() - 1] {
            self.fill_box([x - half, y - half], [2.0 * half, 2.0 * half], self.color);
        }
    }

    /// Draws a line one pixel wide. A GPU's own lines differ from one to the next,
    /// so this makes them out of pixels: where a line is level, one rectangle.
    fn draw_hairline(&mut self, points: &[[f32; 2]]) {
        let color = self.color;
        let mut has_drawn = false;
        for (index, ends) in points.windows(2).enumerate() {
            let [[x1, y1], [x2, y2]] = [ends[0], ends[1]];
            let is_last = index == points.len() - 2;
            // The next segment draws the point that both have.
            let with_end = is_last && (!has_drawn || ends[1] != points[0]);
            if !is_last && x1 == x2 && y1 == y2 {
                continue;
            }
            let more = f32::from(u8::from(with_end));
            has_drawn = true;
            if x1 == x2 {
                let top = y1.min(y2) + f32::from(u8::from(!with_end && y2 < y1));
                self.fill_box([x1, top], [1.0, (y1 - y2).abs() + more], color);
            } else if y1 == y2 {
                let left = x1.min(x2) + f32::from(u8::from(!with_end && x2 < x1));
                self.fill_box([left, y1], [(x1 - x2).abs() + more, 1.0], color);
            } else {
                self.draw_slanted([x1, y1], [x2, y2], with_end, color);
            }
        }
    }

    fn draw_slanted(&mut self, from: [f32; 2], to: [f32; 2], with_end: bool, color: Color) {
        // Nothing far outside can be seen, and stepping there would take for ever.
        let whole = |at: f32| at.clamp(-32768.0, 32767.0).round() as i32;
        let ([mut x, mut y], [end_x, end_y]) = (from.map(whole), to.map(whole));
        let (across, down) = ((end_x - x).abs(), (end_y - y).abs());
        let (right, below) = ((end_x - x).signum(), (end_y - y).signum());
        let is_flat = across >= down;
        let (long, short) = if is_flat { (across, down) } else { (down, across) };
        let mut error = 2 * short - long;
        // Pixels in a row or a column are drawn as one.
        let mut run = [x, y, x, y];
        for _ in 0..if with_end { long } else { (long - 1).max(0) } {
            let turns = error >= 0;
            error += if turns { 2 * (short - long) } else { 2 * short };
            if is_flat || turns {
                x += right;
            }
            if !is_flat || turns {
                y += below;
            }
            if turns {
                self.fill_run(run, color);
                run = [x, y, x, y];
            }
            (run[2], run[3]) = (x, y);
        }
        self.fill_run(run, color);
    }

    fn fill_run(&mut self, [x1, y1, x2, y2]: [i32; 4], color: Color) {
        let at = [x1.min(x2) as f32, y1.min(y2) as f32];
        self.fill_box(at, [((x1 - x2).abs() + 1) as f32, ((y1 - y2).abs() + 1) as f32], color);
    }

    /// The corners of an ellipse, as many as it needs to look round.
    pub fn ellipse(
        &mut self,
        x: f64,
        y: f64,
        across: f64,
        down: f64,
        corners: Option<i64>,
    ) -> Vec<f64> {
        let radius = across.abs().max(down.abs()) * self.transform().size();
        let count = corners
            .filter(|count| *count > 0)
            .unwrap_or((4.0 * radius.max(1.0).sqrt()).ceil() as i64);
        let mut points = Vec::with_capacity(count.clamp(8, 512) as usize * 2);
        for [cos, sin] in self.circle(count.clamp(8, 512) as usize).iter() {
            points.extend([x + cos * across, y + sin * down]);
        }
        points
    }

    /// The corners of a circle around 0 that is 1 from its middle to its edge.
    fn circle(&mut self, count: usize) -> Rc<[[f64; 2]]> {
        if self.circles.len() <= count {
            self.circles.resize(count + 1, None);
        }
        let corner = |corner| {
            let (sin, cos) = (TAU * corner as f64 / count as f64).sin_cos();
            [cos, sin]
        };
        self.circles[count].get_or_insert_with(|| (0..count).map(corner).collect()).clone()
    }

    /// The corners of a slice of a circle, between two angles.
    pub fn slice(
        &self,
        x: f64,
        y: f64,
        radius: f64,
        start: f64,
        end: f64,
        corners: Option<i64>,
    ) -> Vec<f64> {
        let share = ((end - start).abs() / TAU).max(0.05);
        let enough =
            (4.0 * (radius * self.transform().size()).max(1.0).sqrt() * share).ceil() as i64;
        let count = corners.filter(|count| *count > 0).unwrap_or(enough).clamp(3, 512);
        let mut points = vec![x, y];
        for corner in 0..=count {
            let (sin, cos) = (start + (end - start) * corner as f64 / count as f64).sin_cos();
            points.extend([x + cos * radius, y + sin * radius]);
        }
        points
    }

    /// Draws a part of a picture, or all of it.
    pub fn draw_picture(&mut self, picture: &Picture, part: Option<Area>, place: Place) {
        let [width, height] = picture.size().map(|side| side as i32);
        let part = part.unwrap_or(Area { x: 0, y: 0, width, height });
        if let Some((texture, size, part)) = self.find_part(picture, part) {
            self.draw_part(texture, size, part, place);
        }
    }

    /// The texture that a part of a picture is drawn from, how large that is, and where the
    /// part is in it.
    fn find_part(&mut self, picture: &Picture, part: Area) -> Option<(TextureId, [u32; 2], Area)> {
        let size = picture.size();
        let all = Area { x: 0, y: 0, width: size[0] as i32, height: size[1] as i32 };
        // Next to others, a picture has to look the same as on its own. It would not
        // to a shader, to a filter that mixes pixels, or outside its edges.
        let is_inside = part.x >= 0
            && part.y >= 0
            && part.width <= all.width - part.x
            && part.height <= all.height - part.y;
        let is_plain = self.shader.is_none() && picture.filter.get() == Filter::Nearest;
        if let Some((texture, at)) = picture.shared.get().filter(|_| is_inside && is_plain) {
            let moved = Area { x: part.x + at[0] as i32, y: part.y + at[1] as i32, ..part };
            Some((texture, [PAGE, PAGE], moved))
        } else {
            self.own_texture(picture).map(|texture| (texture, size, part))
        }
    }

    /// A picture of a shape, or `None` for a square, which needs none.
    pub fn shape(&mut self, shape: Shape) -> Option<Rc<Picture>> {
        if shape == Shape::Square {
            return None;
        }
        if let Some(picture) = self.shapes.get(&shape) {
            return Some(picture.clone());
        }
        let middle = SHAPE as f32 / 2.0;
        let pixels = (0..SHAPE * SHAPE).flat_map(|at| {
            let [x, y] = [at % SHAPE, at / SHAPE].map(|side| side as f32 + 0.5 - middle);
            let away = x.hypot(y);
            let seen = match shape {
                Shape::Glow => (1.0 - away / middle).max(0.0).powi(2),
                _ => (middle - away).clamp(0.0, 1.0),
            };
            [255, 255, 255, (seen * 255.0).round() as u8]
        });
        let picture = Rc::new(self.keep(SHAPE, SHAPE, pixels.collect()).ok()?);
        self.set_filter(&picture, Filter::Linear);
        self.shapes.insert(shape, picture.clone());
        Some(picture)
    }

    /// Draws many small things in one go: parts of a picture, or squares without one. They
    /// are multiplied by the colour that everything is drawn in.
    pub fn draw_bits(
        &mut self,
        picture: Option<(&Picture, &[Area])>,
        blend: Blend,
        bits: impl IntoIterator<Item = Bit>,
    ) {
        let mut texture = None;
        let mut parts = Vec::new();
        if let Some((picture, areas)) = picture {
            let [width, height] = picture.size();
            for area in areas {
                // What is outside is in another texture than the rest, and there can only be one.
                let Some([left, top, right, bottom]) = area.inside(width, height) else { return };
                let [x, y, right, bottom] = [left, top, right, bottom].map(|side| side as i32);
                let area = Area { x, y, width: right - x, height: bottom - y };
                // The GPU may have no room for it.
                let Some((from, size, part)) = self.find_part(picture, area) else { return };
                texture = Some(from);
                parts.push(corners_of(part, size));
            }
        }
        let transform = self.transform();
        let tint = self.color.0.map(u32::from);
        let mut corners = Vec::with_capacity(MOST_BITS * 4);
        let mut bits = bits.into_iter().peekable();
        let before = std::mem::replace(&mut self.blend, blend);
        while bits.peek().is_some() {
            corners.clear();
            for bit in bits.by_ref().take(MOST_BITS) {
                let part = parts.get(bit.part as usize).or(parts.first());
                let [from, to] = part.copied().unwrap_or([[0.5; 2]; 2]);
                let (sin, cos) = if bit.turn == 0.0 { (0.0, 1.0) } else { bit.turn.sin_cos() };
                let [across, down] = bit.size.map(|side| side / 2.0);
                let color = [0, 1, 2, 3]
                    .map(|channel| (u32::from(bit.color.0[channel]) * tint[channel] / 255) as u8);
                let corner = |x: f32, y: f32, uv: [f32; 2]| {
                    let [x, y] = [bit.at[0] + x * cos - y * sin, bit.at[1] + x * sin + y * cos];
                    let (x, y) = transform.apply(f64::from(x), f64::from(y));
                    Vertex { position: [x as f32, y as f32], uv, color }
                };
                corners.extend([
                    corner(-across, -down, from),
                    corner(across, -down, [to[0], from[1]]),
                    corner(across, down, to),
                    corner(-across, down, [from[0], to[1]]),
                ]);
            }
            let squares = (0..corners.len() as u32).step_by(4);
            let triangles = squares.flat_map(|first| [0, 1, 2, 0, 2, 3].map(|at| first + at));
            self.add(texture, &corners, triangles);
        }
        self.blend = before;
    }

    /// Draws many ribbons in one go, each through the knots that a function gives for its number.
    /// Across, each is like the middle of a shape, which makes its sides smooth.
    pub fn draw_ribbons(
        &mut self,
        shape: Shape,
        blend: Blend,
        count: usize,
        knots_of: impl Fn(usize, &mut Vec<Knot>),
    ) {
        let (mut texture, mut middle, mut sides) = (None, 0.5, [0.5; 2]);
        if let Some(picture) = self.shape(shape) {
            let [width, height] = picture.size().map(|side| side as i32);
            let area = Area { x: 0, y: 0, width, height };
            let Some((from, size, part)) = self.find_part(&picture, area) else { return };
            let [[left, top], [right, bottom]] = corners_of(part, size);
            (texture, middle, sides) = (Some(from), (left + right) / 2.0, [top, bottom]);
        }
        let transform = self.transform();
        // What is thinner than a pixel would be there only here and there. It is as wide as one
        // instead, and fainter.
        let thinnest = (1.0 / transform.growth().max(1e-6)) as f32;
        let tint = self.color.0.map(u32::from);
        let before = std::mem::replace(&mut self.blend, blend);
        let (mut knots, mut corners, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
        for number in 0..count {
            knots.clear();
            knots_of(number, &mut knots);
            // Two in the same place have no direction between them.
            knots.dedup_by(|next, it| {
                let [x, y] = [0, 1].map(|side| next.at[side] - it.at[side]);
                x * x + y * y < 0.0025
            });
            if knots.len() < 2 {
                continue;
            }
            for (at, knot) in knots.iter().enumerate() {
                let (from, to) =
                    (knots[at.saturating_sub(1)], knots[(at + 1).min(knots.len() - 1)]);
                let [x, y] = [0, 1].map(|side| to.at[side] - from.at[side]);
                // One that comes straight back has none either.
                let far = (x * x + y * y).sqrt().max(0.01);
                let width = knot.width.max(thinnest);
                let away = [-y / far * width / 2.0, x / far * width / 2.0];
                let mut color = [0, 1, 2, 3]
                    .map(|channel| (u32::from(knot.color.0[channel]) * tint[channel] / 255) as u8);
                color[3] = (f32::from(color[3]) * knot.width / width) as u8;
                let first = corners.len() as u32;
                for (side, v) in [-1.0, 1.0].into_iter().zip(sides) {
                    let [x, y] = [0, 1].map(|it| f64::from(knot.at[it] + away[it] * side));
                    let (x, y) = transform.apply(x, y);
                    corners.push(Vertex { position: [x as f32, y as f32], uv: [middle, v], color });
                }
                if at > 0 {
                    triangles.extend([
                        first - 2,
                        first - 1,
                        first + 1,
                        first - 2,
                        first + 1,
                        first,
                    ]);
                }
            }
            if corners.len() > MOST_BITS * 4 {
                self.add(texture, &corners, triangles.drain(..));
                corners.clear();
            }
        }
        if !corners.is_empty() {
            self.add(texture, &corners, triangles.drain(..));
        }
        self.blend = before;
    }

    /// Draws a part of a texture of a size.
    pub fn draw_part(&mut self, texture: TextureId, size: [u32; 2], part: Area, place: Place) {
        let transform = self.transform().after(place.transform());
        let (width, height) = (f64::from(part.width), f64::from(part.height));
        self.draw_piece(texture, size, part, [0.0, 0.0, width, height], transform);
    }

    /// Draws a part of a texture into a rectangle of a space of its own.
    fn draw_piece(
        &mut self,
        texture: TextureId,
        size: [u32; 2],
        part: Area,
        onto: [f64; 4],
        transform: Transform,
    ) {
        let [x, y, width, height] = onto;
        let places = [(x, y), (x + width, y), (x + width, y + height), (x, y + height)];
        let places = places.map(|(x, y)| transform.apply(x, y));
        let [left, top, right, bottom] = crate::transform::around(places);
        let seen = self.target.as_ref().map_or(self.screen, |target| [target.width, target.height]);
        let [seen_across, seen_down] = seen.map(f64::from);
        if right < 0.0 || bottom < 0.0 || left > seen_across || top > seen_down {
            return;
        }
        let [[u0, v0], [u1, v1]] = corners_of(part, size);
        let color = self.color.0;
        let corner = |at: usize, uv: [f32; 2]| {
            let (x, y) = places[at];
            Vertex { position: [x as f32, y as f32], uv, color }
        };
        let corners =
            [corner(0, [u0, v0]), corner(1, [u1, v0]), corner(2, [u1, v1]), corner(3, [u0, v1])];
        self.add_square(Some(texture), corners);
    }

    /// Draws a line of text, given as where each glyph is.
    pub fn draw_glyphs(&mut self, glyphs: &[Stamp], side: u32, place: Place) {
        let transform = self.transform().after(place.transform());
        for Stamp { texture, part, at } in glyphs {
            let onto = [at[0], at[1], part.width, part.height].map(f64::from);
            self.draw_piece(*texture, [side, side], *part, onto, transform);
        }
    }

    /// Where textures go that nothing uses any more.
    pub fn bin(&self) -> &Bin {
        &self.bin
    }
}

/// Where a transform puts points that are given as their coordinates.
fn moved(transform: Transform, points: &[f64]) -> impl ExactSizeIterator<Item = [f32; 2]> {
    points.as_chunks().0.iter().map(move |&[x, y]| {
        let (x, y) = transform.apply(x, y);
        [x as f32, y as f32]
    })
}

/// A corner that has nothing of a texture.
fn flat(position: [f32; 2], color: Color) -> Vertex {
    Vertex { position, uv: [0.5, 0.5], color: color.0 }
}

/// Where a part of a texture of a size begins and ends in it, from 0 to 1.
fn corners_of(part: Area, size: [u32; 2]) -> [[f32; 2]; 2] {
    let [across, down] = size.map(|side| side as f32);
    // Between two tiles, rounding must not reach what is beside them in the texture.
    let from = [(part.x as f32 + INSET) / across, (part.y as f32 + INSET) / down];
    let right = (part.x + part.width) as f32 - INSET;
    let bottom = (part.y + part.height) as f32 - INSET;
    [from, [right / across, bottom / down]]
}

/// A glyph in a line of text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp {
    /// The texture that has it.
    pub texture: TextureId,
    /// Where it is in there.
    pub part: Area,
    /// Where it goes, from the top left of the line.
    pub at: [i32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::software::Software;

    /// A game may draw into a target in `update()`, which is after one frame and before the
    /// next has begun.
    #[test]
    fn what_is_drawn_between_two_frames_is_blended() {
        let mut canvas = Canvas::new(Box::new(Software::new(8, 8)), 8, 8);
        canvas.background = Color::WHITE;
        canvas.begin();
        canvas.draw_bars();
        canvas.end([8, 8]);
        canvas.fill_box([0.0, 0.0], [8.0, 8.0], Color([0, 0, 0, 51]));
        assert_eq!(canvas.pixels().unwrap()[..4], [204, 204, 204, 255]);
    }

    /// A tile of white between others that are black, drawn beside itself at sizes that no
    /// pixel fits.
    #[test]
    fn no_line_is_seen_between_tiles() {
        let mut canvas = Canvas::new(Box::new(Software::new(200, 40)), 200, 40);
        // Every second tile is white, so that each of them can be told from what is beside it.
        let side = PAGE as usize;
        let pixels: Vec<u8> = (0..side * 16)
            .flat_map(|at| if at % side / 16 % 2 == 1 { [255; 4] } else { [0, 0, 0, 255] })
            .collect();
        let sheet = canvas.painter.make_texture(PAGE, 16, Some(&pixels)).unwrap();
        for step in 0..400 {
            let scale = 1.0 + f64::from(step) / 240.0;
            let tile = Area { x: 16 + step % 60 * 32, y: 0, width: 16, height: 16 };
            canvas.begin();
            for at in 0..4 {
                let place = Place::at(f64::from(at) * 16.0 * scale + 3.5, 2.0);
                canvas.draw_part(sheet, [PAGE, 16], tile, Place { scale: [scale; 2], ..place });
            }
            let seen = canvas.pixels().unwrap();
            let last = (3.5 + 64.0 * scale) as usize;
            for (x, y) in (3..last).flat_map(|x| (2..18).map(move |y| (x, y))) {
                let it = seen[(y * 200 + x) * 4];
                assert_eq!(it, 255, "a line at {x}, {y}, with tiles {scale} times as large");
            }
        }
    }
}
