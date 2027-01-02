//! What a game draws besides shapes: images, the parts of them, the frames of a
//! spritesheet and what plays them, and targets.

use crate::bind::{self, Bound, PLACE};
use crate::canvas::{Picture, Place, Surface};
use crate::color::Color;
use crate::engine::Engine;
use crate::folders;
use crate::paint::{Area, Filter};
use crate::{assets, picture};
use ghost_lang::fault::{Fault, Kind};
use ghost_lang::host::{Answer, Call, Class, Value};
use std::cell::Cell;
use std::rc::Rc;

/// An image from a file, or a part of one.
pub struct Image {
    path: String,
    /// The whole of what is in the file.
    pub picture: Rc<Picture>,
    /// Which part of it this is.
    part: Option<Area>,
}

/// A part of an image, which a game keeps to draw it again.
pub struct Quad(Cell<Area>);

/// An image that is cut into frames of the same size.
pub struct Spritesheet {
    image: Rc<Image>,
    /// How large a frame is, which can change while a game is being made.
    frame: Cell<[i32; 2]>,
}

/// Frames of a spritesheet, one after another.
#[derive(Clone)]
pub struct Animation {
    sheet: Rc<Spritesheet>,
    frames: Rc<[i32]>,
    duration: Cell<f64>,
    mode: Cell<Mode>,
    elapsed: Cell<f64>,
    speed: Cell<f64>,
    is_playing: Cell<bool>,
}

/// What an animation does after its last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Starts over.
    Loop,
    /// Stays there.
    Once,
    /// Goes back the way it came.
    Pingpong,
}

const MODES: [(&str, Mode); 3] =
    [("loop", Mode::Loop), ("once", Mode::Once), ("ping-pong", Mode::Pingpong)];

const OTHER_MODES: [(&str, Mode); 2] = [("pingPong", Mode::Pingpong), ("bounce", Mode::Pingpong)];

// Images

impl Image {
    /// All of a picture.
    pub fn of(path: String, picture: Rc<Picture>) -> Image {
        Image { path, picture, part: None }
    }

    /// Loads the image that an argument names.
    fn load(engine: &Engine, call: &Call, index: usize) -> Answer<Image> {
        let path = assets::found(engine, call, index, &folders::SPRITES)?;
        let picture = engine.canvas.borrow_mut().picture(path.clone(), |path| {
            picture::decode(&std::fs::read(path).map_err(|why| assets::reason(&why))?)
        });
        match picture {
            Ok(picture) => Ok(Image::of(call.string(index)?.to_owned(), picture)),
            Err(why) => Err(assets::failure(call, index, &path, &why)),
        }
    }

    /// Which part of the file it is.
    pub fn area(&self) -> Area {
        let [width, height] = self.picture.size().map(|side| side as i32);
        let all = Area { x: 0, y: 0, width, height };
        self.part.unwrap_or(all)
    }

    fn draw(&self, engine: &Engine, part: Option<Area>, place: Place) {
        engine.canvas.borrow_mut().draw_picture(&self.picture, part, place);
    }
}

fn size(area: Area) -> Value {
    bind::list([area.width, area.height])
}

/// The class of images.
pub fn image_class(engine: &Rc<Engine>) -> Class<Image> {
    let class =
        Class::<Image>::new("Image", "an image").text(|image| format!("Image: {}", image.path));
    Bound::new(engine, class)
        .made_by(1, |engine, call| Image::load(engine, call, 0))
        .method("draw", PLACE, |engine, image, call| {
            image.draw(engine, image.part, bind::place(call, 0)?);
            Ok(())
        })
        .method("drawQuad", 3..=8, |engine, image, call| {
            let part = call.object::<Quad>(0)?.0.get();
            image.draw(engine, Some(part), bind::place(call, 1)?);
            Ok(())
        })
        .method("clip", 3..=4, |_, image, call| {
            let width = bind::pixels(call, 2)?;
            let height = if call.count() == 4 { bind::pixels(call, 3)? } else { width };
            if width <= 0 || height <= 0 {
                let message = format!("can't cut out a part of {width}x{height}");
                return bind::wrong(
                    call,
                    2,
                    message,
                    "a part needs a width and a height above zero",
                );
            }
            let part = Area { x: bind::pixels(call, 0)?, y: bind::pixels(call, 1)?, width, height };
            let part = Image {
                path: image.path.clone(),
                picture: image.picture.clone(),
                part: Some(part),
            };
            Ok(Value::object(Rc::new(part)))
        })
        .getter("getWidth", |image| image.area().width)
        .getter("getHeight", |image| image.area().height)
        .getter("getDimensions", |image| size(image.area()))
        .method("getPixel", 2, |_, image, call| {
            let area = image.area();
            let (x, y) = (bind::pixels(call, 0)?, bind::pixels(call, 1)?);
            let at = [x.saturating_add(area.x), y.saturating_add(area.y)]
                .map(|at| u32::try_from(at).ok());
            let [Some(left), Some(top)] = at else {
                return Err(outside(call, x, y, area));
            };
            let [width, height] = image.picture.size();
            if left >= width || top >= height {
                return Err(outside(call, x, y, area));
            }
            let start = (top as usize * width as usize + left as usize) * 4;
            let pixels = image.picture.pixels.borrow();
            let pixel = &pixels[start..start + 4];
            Ok(Color([pixel[0], pixel[1], pixel[2], pixel[3]]).value())
        })
        .method("setFilter", 1, |engine, image, call| {
            let filter = bind::choice(
                call,
                0,
                &[("nearest", Filter::Nearest), ("linear", Filter::Linear)],
                &[],
            )?;
            engine.canvas.borrow_mut().set_filter(&image.picture, filter);
            Ok(())
        })
        .done()
}

fn outside(call: &Call, x: i32, y: i32, area: Area) -> Box<Fault> {
    let fault =
        call.fault(Kind::Index, format!("can't read ({x}, {y}), which is outside the image"));
    Box::new(fault.with_help(format!("this image is {}x{}", area.width, area.height)))
}

// Parts

fn quad(call: &Call) -> Answer<Area> {
    let [x, y, width, height] = call.numbers()?.map(|number| number as i32);
    Ok(Area { x, y, width, height })
}

/// The class of parts of an image.
pub fn quad_class(engine: &Rc<Engine>) -> Class<Quad> {
    let class = Class::<Quad>::new("Quad", "a quad").text(|quad| {
        let Area { x, y, width, height } = quad.0.get();
        format!("Quad: {x}, {y}, {width}, {height}")
    });
    Bound::new(engine, class)
        .made_by(4, |_, call| Ok(Quad(Cell::new(quad(call)?))))
        .getter("getX", |quad| quad.0.get().x)
        .getter("getY", |quad| quad.0.get().y)
        .getter("getWidth", |quad| quad.0.get().width)
        .getter("getHeight", |quad| quad.0.get().height)
        .method("setViewport", 4, |_, this, call| {
            this.0.set(quad(call)?);
            Ok(())
        })
        .done()
}

// Spritesheets

impl Spritesheet {
    /// An image that is cut into frames.
    pub fn new(image: Rc<Image>, frame: [i32; 2]) -> Spritesheet {
        Spritesheet { image, frame: Cell::new(frame) }
    }

    /// Cuts it into frames of another size.
    pub fn resize(&self, frame: [i32; 2]) {
        self.frame.set(frame);
    }

    /// The picture that the frames are in.
    pub fn picture(&self) -> Rc<Picture> {
        self.image.picture.clone()
    }

    /// How many frames there are next to each other, and below each other.
    fn grid(&self) -> [i32; 2] {
        let (all, [width, height]) = (self.image.area(), self.frame.get());
        // The image can get smaller while a game is being made.
        [(all.width / width).max(1), (all.height / height).max(1)]
    }

    fn count(&self) -> i32 {
        let [columns, rows] = self.grid();
        columns * rows
    }

    /// Which part of the image a frame is.
    fn part(&self, frame: i32) -> Area {
        let [width, height] = self.frame.get();
        let image = self.image.area();
        let [columns, _] = self.grid();
        let (column, row) = (frame % columns, frame / columns);
        Area { x: image.x + column * width, y: image.y + row * height, width, height }
    }

    /// Draws a frame.
    pub fn draw(&self, engine: &Engine, frame: i32, place: Place) {
        self.image.draw(engine, Some(self.part(frame)), place);
    }

    /// Reads the number of a frame.
    fn frame(&self, call: &Call, index: usize) -> Answer<i32> {
        let frame = bind::pixels(call, index)?;
        if (0..self.count()).contains(&frame) {
            Ok(frame)
        } else {
            Err(self.missing(call, index, frame))
        }
    }

    fn missing(&self, call: &Call, index: usize, frame: i32) -> Box<Fault> {
        let message = format!("can't use frame {frame}, because the sheet has {}", self.count());
        Box::new(call.fault_about(index, Kind::Index, message).with_help(format!(
            "frames are numbered from 0 to {}, from left to right and top to bottom",
            self.count() - 1
        )))
    }
}

/// The class of images cut into frames.
pub fn spritesheet_class(engine: &Rc<Engine>) -> Class<Spritesheet> {
    let class = Class::<Spritesheet>::new("Spritesheet", "a spritesheet").text(|sheet| {
        let ([width, height], [columns, rows]) = (sheet.frame.get(), sheet.grid());
        format!("Spritesheet: {}, {columns}x{rows} frames of {width}x{height}", sheet.image.path)
    });
    Bound::new(engine, class)
        .made_by(2..=3, |engine, call| {
            let image = match call.try_object::<Image>(0) {
                Some(image) => image,
                None if call.string(0).is_ok() => Rc::new(Image::load(engine, call, 0)?),
                None => return Err(call.refuse(0, "a path or an image")),
            };
            let width = bind::pixels(call, 1)?;
            let height = if call.count() == 3 { bind::pixels(call, 2)? } else { width };
            let help = "frames are cut from the top left of the image, so one has to fit inside it";
            if width <= 0 || height <= 0 {
                return bind::wrong(call, 1, format!("can't cut frames of {width}x{height}"), help);
            }
            let all = image.area();
            let (columns, rows) = (all.width / width, all.height / height);
            if columns <= 0 || rows <= 0 {
                let message = format!(
                    "can't cut frames of {width}x{height} from an image of {}x{}",
                    all.width, all.height
                );
                return bind::wrong(call, 1, message, help);
            }
            Ok(Spritesheet::new(image, [width, height]))
        })
        .method("draw", 3..=8, |engine, sheet, call| {
            sheet.draw(engine, sheet.frame(call, 0)?, bind::place(call, 1)?);
            Ok(())
        })
        .method("getQuad", 1, |_, sheet, call| {
            let part = sheet.part(sheet.frame(call, 0)?);
            Ok(Value::object(Rc::new(Quad(Cell::new(part)))))
        })
        .getter("getImage", |sheet| Value::object(sheet.image.clone()))
        .getter("getCount", |sheet| sheet.count())
        .getter("getColumns", |sheet| sheet.grid()[0])
        .getter("getRows", |sheet| sheet.grid()[1])
        .getter("getFrameWidth", |sheet| sheet.frame.get()[0])
        .getter("getFrameHeight", |sheet| sheet.frame.get()[1])
        .getter("getFrameDimensions", |sheet| bind::list(sheet.frame.get()))
        .done()
}

// Animations

impl Animation {
    /// How many frames it shows before it starts over. One that goes back and forth
    /// shows its first and last once each time round.
    fn steps(&self) -> usize {
        let count = self.frames.len();
        if self.mode.get() == Mode::Pingpong && count > 1 { 2 * count - 2 } else { count }
    }

    fn length(&self) -> f64 {
        self.steps() as f64 * self.duration.get()
    }

    fn is_finished(&self) -> bool {
        self.mode.get() == Mode::Once
            && self.duration.get() > 0.0
            && self.elapsed.get() >= self.length()
    }

    fn update(&self, seconds: f64) {
        if self.is_playing.get() && !self.is_finished() {
            self.elapsed.set((self.elapsed.get() + seconds * self.speed.get()).max(0.0));
        }
    }

    /// The frame that it shows now.
    fn frame(&self) -> i32 {
        if self.duration.get() <= 0.0 {
            return self.frames[0];
        }
        let step = (self.elapsed.get() / self.duration.get()).floor() as usize;
        let step = match self.mode.get() {
            Mode::Once => step.min(self.frames.len() - 1),
            Mode::Loop | Mode::Pingpong => step % self.steps(),
        };
        // Past the end, it is on its way back.
        self.frames[if step < self.frames.len() { step } else { self.steps() - step }]
    }

    fn mode_name(&self) -> &'static str {
        MODES[self.mode.get() as usize].0
    }
}

fn duration(call: &Call, index: usize) -> Answer<f64> {
    let duration = call.number(index)?;
    if duration >= 0.0 {
        return Ok(duration);
    }
    let help = "a frame is shown for a number of seconds, or for ever if that is 0";
    bind::wrong(call, index, format!("can't show a frame for {duration} seconds"), help)
}

/// The class of what plays the frames of a spritesheet.
pub fn animation_class(engine: &Rc<Engine>) -> Class<Animation> {
    let class = Class::<Animation>::new("Animation", "an animation").text(|animation| {
        let (count, seconds) = (animation.frames.len(), animation.duration.get());
        format!("Animation: {count} frames, {seconds}s each, {}", animation.mode_name())
    });
    Bound::new(engine, class)
        .made_by(3..=4, |_, call| {
            let sheet = call.object::<Spritesheet>(0)?;
            let frames: Vec<i32> =
                call.list_of_numbers(1)?.into_iter().map(|frame| frame as i32).collect();
            if let Some(frame) = frames.iter().find(|frame| !(0..sheet.count()).contains(*frame)) {
                return Err(sheet.missing(call, 1, *frame));
            }
            if frames.is_empty() {
                let help =
                    "an animation needs at least one, as in `new Animation(sheet, [0, 1, 2], 0.1)`";
                return bind::wrong(call, 1, "was given no frames", help);
            }
            let mode = if call.count() == 4 {
                bind::choice(call, 3, &MODES, &OTHER_MODES)?
            } else {
                Mode::Loop
            };
            Ok(Animation {
                sheet,
                frames: frames.into(),
                duration: Cell::new(duration(call, 2)?),
                mode: Cell::new(mode),
                elapsed: Cell::new(0.0),
                speed: Cell::new(1.0),
                is_playing: Cell::new(true),
            })
        })
        .method("update", 0..=1, |engine, animation, call| {
            animation.update(call.number_or(0, engine.clock.delta.get())?);
            Ok(())
        })
        .method("draw", PLACE, |engine, animation, call| {
            animation.sheet.draw(engine, animation.frame(), bind::place(call, 0)?);
            Ok(())
        })
        .getter("play", |animation| animation.is_playing.set(true))
        .getter("pause", |animation| animation.is_playing.set(false))
        .getter("resume", |animation| animation.is_playing.set(true))
        .getter("stop", |animation| {
            animation.is_playing.set(false);
            animation.elapsed.set(0.0);
        })
        .getter("reset", |animation| {
            animation.is_playing.set(true);
            animation.elapsed.set(0.0);
        })
        .method("seek", 1, |_, animation, call| {
            animation.elapsed.set(call.number(0)?.max(0.0));
            Ok(())
        })
        .getter("clone", |animation| {
            let copy = Animation::clone(animation);
            copy.elapsed.set(0.0);
            copy.is_playing.set(true);
            Value::object(Rc::new(copy))
        })
        .getter("isPlaying", |animation| animation.is_playing.get() && !animation.is_finished())
        .getter("isPaused", |animation| !animation.is_playing.get())
        .getter("isFinished", |animation| animation.is_finished())
        .getter("getFrame", |animation| animation.frame())
        .getter("getFrameCount", |animation| animation.frames.len() as i64)
        .getter("getElapsed", |animation| animation.elapsed.get())
        .getter("getLength", |animation| animation.length())
        .getter("getSheet", |animation| Value::object(animation.sheet.clone()))
        .getter("getDuration", |animation| animation.duration.get())
        .method("setDuration", 1, |_, animation, call| {
            animation.duration.set(duration(call, 0)?);
            Ok(())
        })
        .getter("getSpeed", |animation| animation.speed.get())
        .method("setSpeed", 1, |_, animation, call| {
            animation.speed.set(call.number(0)?);
            Ok(())
        })
        .getter("getMode", |animation| animation.mode_name())
        .method("setMode", 1, |_, animation, call| {
            animation.mode.set(bind::choice(call, 0, &MODES, &OTHER_MODES)?);
            Ok(())
        })
        .done()
}

// Targets

/// The class of what can be drawn into instead of the window.
pub fn target_class(engine: &Rc<Engine>) -> Class<Surface> {
    let class = Class::<Surface>::new("Target", "a target")
        .text(|target| format!("Target: {}x{}", target.width, target.height))
        // Its pixels are not where the collector can see them.
        .weight(|target| target.width as usize * target.height as usize * 4);
    Bound::new(engine, class)
        .made_by(2, |engine, call| {
            let (width, height) = (bind::pixels(call, 0)?, bind::pixels(call, 1)?);
            if width <= 0 || height <= 0 {
                let message = format!("can't make a target of {width}x{height}");
                return bind::wrong(
                    call,
                    0,
                    message,
                    "a target needs a width and a height above zero",
                );
            }
            let surface = engine.canvas.borrow_mut().make_surface(width, height);
            surface.or_else(|why| bind::failed(call, why))
        })
        .method("draw", PLACE, |engine, target, call| {
            let all = Area { x: 0, y: 0, width: target.width, height: target.height };
            let place = bind::place(call, 0)?;
            let size = [target.width as u32, target.height as u32];
            engine.canvas.borrow_mut().draw_part(target.texture, size, all, place);
            Ok(())
        })
        .getter("getWidth", |target| target.width)
        .getter("getHeight", |target| target.height)
        .getter("getDimensions", |target| bind::list([target.width, target.height]))
        .done()
}
