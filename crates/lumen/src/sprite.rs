//! Sprites that were drawn in Lumen Studio: a file with every frame in it, how long each is
//! shown, and animations with names.
//!
//! A `.sprite` is a ZIP. Of what is in there, a game needs `sprite.json` and `sheet.png`. The
//! rest is for the editor.

use crate::bind::{self, Bound, PLACE};
use crate::canvas::Picture;
use crate::engine::Engine;
use crate::folders;
use crate::image::{Image, Spritesheet};
use crate::json::{self, Value as Json};
use crate::paint::Area;
use crate::particles::Frames;
use crate::picture::{self, Pixels};
use crate::resource::Resource;
use crate::{archive, assets};
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Value, nearest};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

/// The version of the format that is known here.
const VERSION: i64 = 1;
/// How long a frame is shown that doesn't say it, in milliseconds.
const USUAL_TIME: i64 = 100;

/// What a file says of its frames.
#[derive(Debug, PartialEq)]
pub struct About {
    /// How large a frame is.
    pub size: [i32; 2],
    /// How long each frame is shown, in seconds.
    times: Vec<f64>,
    animations: Vec<Named>,
    slices: Vec<Slice>,
}

/// A part of every frame that has a name, as a game gets it.
#[derive(Debug, PartialEq)]
struct Slice {
    name: String,
    /// Where it is, how wide and how tall.
    area: [i64; 4],
}

/// Frames that belong together, in the order they are shown.
#[derive(Debug, PartialEq)]
struct Named {
    name: String,
    frames: Vec<usize>,
    /// Whether it goes back the way it came.
    returns: bool,
}

/// A file that was loaded, which every sprite made from it shares.
pub struct Loaded {
    sheet: Rc<Spritesheet>,
    about: RefCell<Rc<About>>,
}

/// One sprite of a game, with an animation of its own that plays.
pub struct Sprite {
    path: String,
    loaded: Rc<Loaded>,
    /// The animation that plays, or `None` for all of the frames.
    playing: RefCell<Option<String>>,
    is_once: Cell<bool>,
    elapsed: Cell<f64>,
    speed: Cell<f64>,
    is_playing: Cell<bool>,
}

const MODES: [(&str, bool); 2] = [("loop", false), ("once", true)];

// Files

/// The picture with every frame of a sprite's file.
pub fn sheet(bytes: &[u8]) -> Result<Pixels, String> {
    read(bytes).map(|(sheet, _)| sheet)
}

/// Reads a file. A picture is a sprite with one frame.
pub fn read(bytes: &[u8]) -> Result<(Pixels, About), String> {
    if !archive::is_zip(bytes) {
        let picture = picture::decode(bytes)?;
        let size = [picture.0 as i32, picture.1 as i32];
        let times = vec![USUAL_TIME as f64 / 1000.0];
        let about = About { size, times, animations: Vec::new(), slices: Vec::new() };
        return Ok((picture, about));
    }
    // The drawings on each layer are left in there.
    let mut files = archive::read_zip(bytes, |name| !name.contains('/'))?;
    let mut take = |name: &str| {
        let at = files.iter().position(|file| file.0 == name);
        at.map(|at| files.swap_remove(at).1).ok_or_else(|| format!("there is no `{name}` in it"))
    };
    let about = take("sprite.json")?;
    let wrong = |why: String| format!("`sprite.json` in it can't be read: {why}");
    let about = json::read(&about).map_err(wrong)?;
    match json::whole(&about, "version") {
        Some(1..=VERSION) => {}
        Some(_) => return Err("it was made with a newer version of Lumen".to_owned()),
        None => return Err(wrong("it doesn't say its version".to_owned())),
    }
    let bytes = take(json::text(&about, "sheet").unwrap_or("sheet.png"))?;
    if archive::is_zip(&bytes) {
        return Err("its image is another archive".to_owned());
    }
    let sheet = picture::decode(&bytes)?;
    let about = About::read(&about).map_err(wrong)?;
    let [across, down] = [sheet.0 as usize, sheet.1 as usize];
    let [width, height] = about.size.map(|side| side as usize);
    if (across / width) * (down / height) < about.times.len() {
        return Err("its image has fewer frames than it says".to_owned());
    }
    Ok((sheet, about))
}

impl About {
    fn read(from: &Json) -> Result<About, String> {
        let side = |name: &str| {
            let side = json::whole(from, name).and_then(|side| i32::try_from(side).ok());
            side.filter(|side| *side > 0).ok_or_else(|| format!("its `{name}` can't be right"))
        };
        let time =
            |frame: &Json| json::whole(frame, "duration").unwrap_or(USUAL_TIME).max(1) as f64;
        let times: Vec<f64> =
            json::list(from, "frames").iter().map(|frame| time(frame) / 1000.0).collect();
        if times.is_empty() {
            return Err("it has no frames".to_owned());
        }
        let animations = json::list(from, "animations").iter();
        let animations = animations.filter_map(|it| Named::read(it, times.len())).collect();
        let slices = json::list(from, "slices").iter().filter_map(Slice::read).collect();
        Ok(About { size: [side("width")?, side("height")?], times, animations, slices })
    }

    /// How large a frame is.
    pub fn size(&self) -> [i32; 2] {
        self.size
    }

    /// How many frames there are.
    pub fn count(&self) -> usize {
        self.times.len()
    }

    /// The names of the animations.
    pub fn animations(&self) -> impl Iterator<Item = &str> {
        self.animations.iter().map(|it| it.name.as_str())
    }

    /// The frames of an animation in a sheet that is `wide`, as particles show them: again and
    /// again, or once. Without a name it is the one that a sprite begins with.
    pub fn frames(&self, wide: u32, name: Option<&str>, is_once: bool) -> Frames {
        let named = name.and_then(|name| self.named(name)).or(self.animations.first());
        let [width, height] = self.size;
        let columns = (wide as i32 / width).max(1);
        let frame = |at: usize| {
            let (column, row) = (at as i32 % columns, at as i32 / columns);
            (Area { x: column * width, y: row * height, width, height }, self.times[at])
        };
        match named {
            Some(named) => {
                // Over and over again, the first is what comes after the last.
                let count = named.frames.len() - usize::from(named.returns && !is_once);
                Frames::new(named.frames[..count].iter().map(|at| frame(*at)))
            }
            None => Frames::new((0..self.times.len()).map(frame)),
        }
    }

    fn named(&self, name: &str) -> Option<&Named> {
        self.animations.iter().find(|it| it.name == name)
    }
}

impl Slice {
    fn read(from: &Json) -> Option<Slice> {
        let side = |name| json::whole(from, name);
        let area = [side("x")?, side("y")?, side("width")?, side("height")?];
        Some(Slice { name: json::text(from, "name")?.to_owned(), area })
    }

    fn value(&self) -> Value {
        let sides = ["x", "y", "width", "height"].into_iter().zip(self.area);
        let sides = sides.map(|(name, it)| (name.to_owned().into(), Value::Integer(it)));
        let name = ("name".to_owned().into(), self.name.clone().into());
        Value::Map([name].into_iter().chain(sides).collect())
    }
}

impl Named {
    fn read(from: &Json, count: usize) -> Option<Named> {
        let frame = |name: &str| {
            let frame = json::whole(from, name).and_then(|frame| usize::try_from(frame).ok());
            frame.filter(|frame| *frame < count)
        };
        let (first, last) = (frame("from")?, frame("to")?);
        let mut frames: Vec<usize> = (first.min(last)..=first.max(last)).collect();
        let way = json::text(from, "direction");
        if way == Some("backward") {
            frames.reverse();
        }
        let returns = way == Some("ping-pong") && frames.len() > 1;
        if returns {
            // The last one isn't shown twice in a row.
            frames.extend(frames.clone().into_iter().rev().skip(1));
        }
        Some(Named { name: json::text(from, "name")?.to_owned(), frames, returns })
    }
}

impl Loaded {
    /// The sprite of a file, which is read once.
    pub fn open(engine: &Engine, name: &str, path: &Path) -> Result<Rc<Loaded>, String> {
        let known = engine.sprites.borrow().get(path).cloned();
        if let Some(loaded) = known {
            return Ok(loaded);
        }
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        let loaded = Rc::new(open(engine, name, path, &bytes)?);
        engine.sprites.borrow_mut().insert(path.to_owned(), loaded.clone());
        Ok(loaded)
    }

    /// The sprite that a file names, which can be inside of it.
    pub fn of(engine: &Engine, name: &str, within: &Resource) -> Result<Rc<Loaded>, String> {
        let place = within.place(name);
        if !within.has(name) {
            return Loaded::open(engine, name, &place);
        }
        let known = engine.sprites.borrow().get(&place).cloned();
        if let Some(loaded) = known {
            return Ok(loaded);
        }
        let loaded = Rc::new(open(engine, name, &place, &within.read(name)?)?);
        engine.sprites.borrow_mut().insert(place, loaded.clone());
        Ok(loaded)
    }

    /// The picture with all of its frames.
    pub fn picture(&self) -> Rc<Picture> {
        self.sheet.picture()
    }

    /// What is known of its frames now.
    pub fn about(&self) -> Rc<About> {
        self.about.borrow().clone()
    }

    /// Takes what the file has now, for everything that shows it.
    pub fn renew(&self, about: Rc<About>) {
        self.sheet.resize(about.size);
        *self.about.borrow_mut() = about;
    }
}

// Playing

impl Sprite {
    /// The file it is from.
    pub fn loaded(&self) -> &Rc<Loaded> {
        &self.loaded
    }

    /// The animation that plays.
    pub fn playing(&self) -> Option<String> {
        self.playing.borrow().clone()
    }

    fn load(engine: &Engine, call: &Call) -> Answer<Sprite> {
        let path = assets::found(engine, call, 0, &folders::SPRITES)?;
        let loaded = Loaded::open(engine, call.string(0)?, &path)
            .map_err(|why| assets::failure(call, 0, &path, &why))?;
        let first = loaded.about.borrow().animations.first().map(|it| it.name.clone());
        Ok(Sprite {
            path: call.string(0)?.to_owned(),
            loaded,
            playing: RefCell::new(first),
            is_once: Cell::new(false),
            elapsed: Cell::new(0.0),
            speed: Cell::new(1.0),
            is_playing: Cell::new(true),
        })
    }

    /// Calls something with each frame that is shown, and for how long.
    fn steps<T>(&self, mut each: impl FnMut(usize, f64) -> Option<T>) -> Option<T> {
        let about = self.loaded.about.borrow();
        let playing = self.playing.borrow();
        // One that is gone from the file, while the game ran, is as if nothing were chosen.
        let Some(named) = playing.as_ref().and_then(|name| about.named(name)) else {
            return about.times.iter().enumerate().find_map(|(at, time)| each(at, *time));
        };
        // Over and over again, the first is what comes after the last.
        let count = named.frames.len() - usize::from(named.returns && !self.is_once.get());
        named.frames[..count].iter().find_map(|at| each(*at, about.times[*at]))
    }

    fn length(&self) -> f64 {
        let mut length = 0.0;
        self.steps(|_, time| {
            length += time;
            None::<()>
        });
        length
    }

    fn is_finished(&self) -> bool {
        self.is_once.get() && self.elapsed.get() >= self.length()
    }

    /// Goes to a time, which is from the start again after the end, if it plays over and over.
    fn seek(&self, seconds: f64) {
        let length = self.length();
        let seconds = if self.is_once.get() {
            seconds.clamp(0.0, length)
        } else {
            // What is right below zero can become the length itself.
            Some(seconds.rem_euclid(length)).filter(|it| *it < length).unwrap_or(0.0)
        };
        self.elapsed.set(seconds);
    }

    fn update(&self, seconds: f64) {
        if self.is_playing.get() && !self.is_finished() {
            self.seek(self.elapsed.get() + seconds * self.speed.get());
        }
    }

    /// The frame that it shows now.
    fn frame(&self) -> usize {
        let (mut left, mut last) = (self.elapsed.get(), 0);
        let found = self.steps(|frame, time| {
            last = frame;
            left -= time;
            // A little less than nothing is left of what was added up to the very end of one.
            (left < -1e-9).then_some(frame)
        });
        found.unwrap_or(last)
    }

    /// Plays an animation. The one that plays already just goes on, so that a game can ask for
    /// it in every frame.
    fn play(&self, call: &Call) -> Answer<()> {
        let name = call.string(0)?;
        let about = self.loaded.about.borrow();
        if about.named(name).is_none() {
            let message = format!("can't play `{name}`, because `{}` has no such one", self.path);
            let names: Vec<&str> = about.animations.iter().map(|it| it.name.as_str()).collect();
            let help = match nearest(name, names.iter().copied()) {
                Some(meant) => format!("did you mean \"{meant}\"?"),
                None if names.is_empty() => "pick frames in the editor's timeline and press F2 \
                                             to make an animation"
                    .to_owned(),
                None => format!("it has {}", names.join(", ")),
            };
            return Err(Box::new(call.fault_about(0, Kind::Argument, message).with_help(help)));
        }
        drop(about);
        let is_once = call.count() == 2 && bind::choice(call, 1, &MODES, &[])?;
        let is_same = self.playing.borrow().as_deref() == Some(name) && !self.is_finished();
        self.is_once.set(is_once);
        if !is_same {
            *self.playing.borrow_mut() = Some(name.to_owned());
            self.elapsed.set(0.0);
        }
        self.is_playing.set(true);
        Ok(())
    }

    fn copy(&self) -> Sprite {
        Sprite {
            path: self.path.clone(),
            loaded: self.loaded.clone(),
            playing: self.playing.clone(),
            is_once: self.is_once.clone(),
            elapsed: Cell::new(0.0),
            speed: self.speed.clone(),
            is_playing: Cell::new(true),
        }
    }
}

/// Reads a sprite again, or a picture, for everything that shows it. Answers whether anything does.
pub fn reread(engine: &Engine, path: &Path, bytes: &[u8]) -> Result<bool, String> {
    let pictures = engine.canvas.borrow().pictures_of(path);
    if pictures.is_empty() {
        return Ok(false);
    }
    let sprites = engine.sprites.borrow();
    let sprites: Vec<_> =
        sprites.iter().filter(|(known, _)| assets::is_same(known, path)).collect();
    let decoded = if sprites.is_empty() {
        picture::decode(bytes)?
    } else {
        let (sheet, about) = read(bytes)?;
        let about = Rc::new(about);
        sprites.iter().for_each(|(_, sprite)| sprite.renew(about.clone()));
        sheet
    };
    let mut canvas = engine.canvas.borrow_mut();
    for picture in pictures {
        canvas.repaint(&picture, decoded.clone())?;
    }
    Ok(true)
}

fn open(engine: &Engine, name: &str, path: &Path, bytes: &[u8]) -> Result<Loaded, String> {
    let (sheet, about) = read(bytes)?;
    // An image of the same file shares its picture.
    let picture = engine.canvas.borrow_mut().picture(path.to_owned(), |_| Ok(sheet))?;
    let image = Rc::new(Image::of(name.to_owned(), picture));
    Ok(Loaded {
        sheet: Rc::new(Spritesheet::new(image, about.size)),
        about: RefCell::new(Rc::new(about)),
    })
}

/// The class of sprites.
pub fn sprite_class(engine: &Rc<Engine>) -> Class<Sprite> {
    let class = Class::<Sprite>::new("Sprite", "a sprite").text(|sprite| {
        let playing = sprite.playing.borrow();
        let playing = playing.as_ref().map(|name| format!(", {name}")).unwrap_or_default();
        format!("Sprite: {}{playing}", sprite.path)
    });
    Bound::new(engine, class)
        .made_by(1, |engine, call| Sprite::load(engine, call))
        .method("play", 0..=2, |_, sprite, call| {
            if call.count() == 0 {
                sprite.is_playing.set(true);
                return Ok(());
            }
            sprite.play(call)
        })
        .method("update", 0..=1, |engine, sprite, call| {
            sprite.update(call.number_or(0, engine.clock.delta.get())?);
            Ok(())
        })
        .method("draw", PLACE, |engine, sprite, call| {
            let place = bind::place(call, 0)?;
            sprite.loaded.sheet.draw(engine, sprite.frame() as i32, place);
            Ok(())
        })
        .getter("pause", |sprite| sprite.is_playing.set(false))
        .getter("resume", |sprite| sprite.is_playing.set(true))
        .getter("stop", |sprite| {
            sprite.is_playing.set(false);
            sprite.elapsed.set(0.0);
        })
        .getter("reset", |sprite| {
            sprite.is_playing.set(true);
            sprite.elapsed.set(0.0);
        })
        .method("seek", 1, |_, sprite, call| {
            sprite.seek(call.number(0)?);
            Ok(())
        })
        .getter("clone", |sprite| Value::object(Rc::new(sprite.copy())))
        .getter("isPlaying", |sprite| sprite.is_playing.get() && !sprite.is_finished())
        .getter("isPaused", |sprite| !sprite.is_playing.get())
        .getter("isFinished", |sprite| sprite.is_finished())
        .getter("getAnimation", |sprite| match &*sprite.playing.borrow() {
            Some(name) => Value::from(name.clone()),
            None => Value::Null,
        })
        .getter("getAnimations", |sprite| {
            let about = sprite.loaded.about.borrow();
            bind::list(about.animations.iter().map(|it| it.name.clone()))
        })
        .method("getSlice", 1, |_, sprite, call| {
            let name = call.text(0)?;
            let about = sprite.loaded.about.borrow();
            let slice = about.slices.iter().find(|it| it.name == name);
            Ok(slice.map_or(Value::Null, Slice::value))
        })
        .getter("getSlices", |sprite| {
            bind::list(sprite.loaded.about.borrow().slices.iter().map(Slice::value))
        })
        .getter("getFrame", |sprite| sprite.frame() as i64)
        .getter("getFrameCount", |sprite| sprite.loaded.about.borrow().times.len() as i64)
        .getter("getElapsed", |sprite| sprite.elapsed.get())
        .getter("getLength", |sprite| sprite.length())
        .getter("getSpeed", |sprite| sprite.speed.get())
        .method("setSpeed", 1, |_, sprite, call| {
            sprite.speed.set(call.number(0)?);
            Ok(())
        })
        .getter("getWidth", |sprite| sprite.loaded.about.borrow().size[0])
        .getter("getHeight", |sprite| sprite.loaded.about.borrow().size[1])
        .getter("getDimensions", |sprite| bind::list(sprite.loaded.about.borrow().size))
        .getter("getSheet", |sprite| Value::object(sprite.loaded.sheet.clone()))
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(about: &str, size: [u32; 2]) -> Vec<u8> {
        let pixels = vec![255; (size[0] * size[1] * 4) as usize];
        let sheet = picture::encode(size[0], size[1], &pixels).unwrap();
        let files = [
            ("sprite.json".to_owned(), about.as_bytes().to_vec()),
            ("sheet.png".to_owned(), sheet),
            // What only the editor reads may be anything.
            ("cels/1.png".to_owned(), b"nothing".to_vec()),
        ];
        archive::write_zip(&files).unwrap()
    }

    const HERO: &str = r##"{
        "version": 1, "width": 4, "height": 3, "columns": 2, "sheet": "sheet.png",
        "frames": [{ "duration": 240 }, { "duration": 90 }, {}],
        "animations": [
            { "name": "hop", "from": 0, "to": 2, "direction": "ping-pong", "color": "#3e63dd" },
            { "name": "back", "from": 1, "to": 2, "direction": "backward" },
            { "name": "gone", "from": 1, "to": 9 }
        ],
        "slices": [{ "name": "head", "x": 1, "y": 0, "width": 2, "height": 1 }, { "name": "no" }],
        "more": "that a later version has"
    }"##;

    #[test]
    fn a_file_says_which_frames_there_are() {
        let (sheet, about) = read(&file(HERO, [8, 6])).unwrap();
        assert_eq!((sheet.0, sheet.1, about.size), (8, 6, [4, 3]));
        assert_eq!(about.slices, [Slice { name: "head".to_owned(), area: [1, 0, 2, 1] }]);
        assert_eq!(about.times, [0.24, 0.09, 0.1]);
        let frames: Vec<_> =
            about.animations.iter().map(|it| (it.name.as_str(), it.frames.as_slice())).collect();
        assert_eq!(frames, [("hop", &[0, 1, 2, 1, 0][..]), ("back", &[2, 1])]);
        let picture = picture::encode(5, 6, &[0; 120]).unwrap();
        assert_eq!(read(&picture).unwrap().1.size, [5, 6]);
    }

    #[test]
    fn it_says_what_is_wrong_with_a_file() {
        let why = |from: &str, to: &str| {
            assert!(HERO.contains(from), "{from}");
            read(&file(&HERO.replace(from, to), [8, 6])).unwrap_err()
        };
        assert_eq!(
            why("\"version\": 1", "\"version\": 2"),
            "it was made with a newer version of Lumen"
        );
        let start = "`sprite.json` in it can't be read: ";
        assert_eq!(why("\"version\": 1,", ""), format!("{start}it doesn't say its version"));
        assert_eq!(
            why("\"width\": 4", "\"width\": 0"),
            format!("{start}its `width` can't be right")
        );
        assert_eq!(why("\"frames\"", "\"other\""), format!("{start}it has no frames"));
        assert!(why("{", "[").starts_with(start));
        assert_eq!(why("\"width\": 4", "\"width\": 8"), "its image has fewer frames than it says");
        assert_eq!(why("sheet.png", "other.png"), "there is no `other.png` in it");
        assert!(read(b"nothing").is_err());
    }
}
