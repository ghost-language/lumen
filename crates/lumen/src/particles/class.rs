//! What a game says of its particles, by itself or with a file of the editor.

use super::file;
use super::settings::{ALL, MOST, Playback, SHAPES, Settings, Stop, evenly, in_order};
use super::system::{Frames, Look, System};
use crate::assets;
use crate::bind::{self, Bound};
use crate::color::Color;
use crate::engine::Engine;
use crate::image::Image;
use crate::paint::{Area, Blend};
use crate::resource::{self, Resource};
use crate::sprite::{self, Sprite};
use ghost_lang::fault::Kind;
use ghost_lang::host::{Answer, Call, Class, Value, nearest};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What a `.particles` says, with the sprite and the other particles that it names.
struct Filed {
    settings: Settings,
    source: Option<Source>,
    below: Option<Rc<Loaded>>,
}

/// A file that was loaded, which all particles that are made from it share.
pub struct Loaded {
    path: PathBuf,
    now: RefCell<Rc<Filed>>,
}

/// Where the picture of particles is from. Both can change while a game is being made.
#[derive(Clone)]
enum Source {
    Image(Rc<Image>),
    Sprite(Rc<sprite::Loaded>),
}

/// What the frames were made of.
#[derive(Clone, PartialEq)]
struct Made {
    /// The part of an image, or where the frames of a sprite are.
    area: Area,
    animation: Option<String>,
    is_once: bool,
    about: usize,
}

/// Where particles have from what they are like. What moves them knows nothing of this.
#[derive(Clone, Default)]
struct Origin {
    source: Option<Source>,
    made: Option<Made>,
    /// The file they are from, and what it said when they were last seen.
    file: Option<Rc<Loaded>>,
    filed: Option<Rc<Filed>>,
    /// Which of the settings the game changed itself, as bits. The file has no say in those.
    own: u32,
    /// The same for those that begin where one of these ends.
    below: Option<Box<Origin>>,
}

/// The particles of a game.
pub struct Particles {
    system: RefCell<System>,
    origin: RefCell<Origin>,
    /// What the game called their file.
    name: Option<String>,
}

impl Loaded {
    /// The particles of a file, which is only read once unless it is to be read `again`. `above`
    /// are the files that lead to it.
    fn open(
        engine: &Engine,
        path: &Path,
        above: &[&Path],
        again: bool,
        read: impl FnOnce() -> Result<Resource, String>,
    ) -> Result<Rc<Loaded>, String> {
        let known = engine.particles.borrow().get(path).cloned();
        if let Some(loaded) = known {
            if again {
                let filed = Rc::new(Filed::read(engine, &read()?, above, true)?);
                *loaded.now.borrow_mut() = filed;
                return Ok(loaded);
            }
            return match above.iter().any(|it| loaded.leads_to(it)) {
                true => Err(ROUND.to_owned()),
                false => Ok(loaded),
            };
        }
        let now = RefCell::new(Rc::new(Filed::read(engine, &read()?, above, again)?));
        let loaded = Rc::new(Loaded { path: path.to_owned(), now });
        engine.particles.borrow_mut().insert(path.to_owned(), loaded.clone());
        Ok(loaded)
    }

    /// Whether it is this file, or has it below.
    fn leads_to(&self, path: &Path) -> bool {
        self.path == path || self.now.borrow().below.as_ref().is_some_and(|it| it.leads_to(path))
    }
}

/// What is wrong with particles that would never end.
const ROUND: &str = "it leads back to the same file";

impl Filed {
    /// Reads them. If that is done `again`, what is inside of the file has changed with it.
    fn read(
        engine: &Engine,
        resource: &Resource,
        above: &[&Path],
        again: bool,
    ) -> Result<Filed, String> {
        let settings = file::read(resource.about())?;
        if let Some(name) = settings.image.as_ref().filter(|it| again && resource.has(it)) {
            sprite::reread(engine, &resource.place(name), &resource.read(name)?)?;
        }
        let source = match &settings.image {
            Some(name) => {
                let loaded = sprite::Loaded::of(engine, name, resource);
                let wrong = |why| format!("its image `{name}` can't be read: {why}");
                Some(Source::Sprite(loaded.map_err(wrong)?))
            }
            None => None,
        };
        let below = match &settings.sub_emitter {
            Some(name) => {
                let place = resource.place(name);
                let above: Vec<&Path> = above.iter().copied().chain([resource.path()]).collect();
                let loaded = if above.contains(&&*place) {
                    Err(ROUND.to_owned())
                } else {
                    let read = || resource.read_resource(name, resource::PARTICLES);
                    Loaded::open(engine, &place, &above, again && resource.has(name), read)
                };
                let wrong = |why| format!("its sub-emitter `{name}` can't be read: {why}");
                Some(loaded.map_err(wrong)?)
            }
            None => None,
        };
        Ok(Filed { settings, source, below })
    }
}

/// Reads particles again whose file has changed, and answers whether a game uses it.
pub fn reread(engine: &Engine, path: &Path) -> Result<bool, String> {
    let known: Vec<Rc<Loaded>> = engine.particles.borrow().values().cloned().collect();
    let mut is_known = false;
    for loaded in known.iter().filter(|it| assets::is_same(&it.path, path)) {
        is_known = true;
        let resource = Resource::open(&loaded.path, resource::PARTICLES)?;
        let filed = Rc::new(Filed::read(engine, &resource, &[], true)?);
        *loaded.now.borrow_mut() = filed;
    }
    Ok(is_known)
}

impl Source {
    /// The frames that are in there, if they aren't what was made before.
    fn look(&self, settings: &Settings, before: Option<&Made>) -> Option<(Made, Look)> {
        let is_once = settings.playback != Playback::Loop;
        let mut made = Made {
            area: Area::default(),
            animation: settings.animation.clone(),
            is_once,
            about: 0,
        };
        match self {
            Source::Image(image) => {
                made.area = image.area();
                let is_new = before != Some(&made);
                is_new.then(|| {
                    let frames = Rc::new(Frames::still(made.area));
                    (made, Look { picture: image.picture.clone(), frames })
                })
            }
            Source::Sprite(loaded) => {
                let (picture, about) = (loaded.picture(), loaded.about());
                let [width, height] = picture.size().map(|side| side as i32);
                made.area = Area { x: 0, y: 0, width, height };
                made.about = Rc::as_ptr(&about) as usize;
                let is_new = before != Some(&made);
                is_new.then(|| {
                    let name = settings.animation.as_deref();
                    let frames = Rc::new(about.frames(width as u32, name, is_once));
                    (made, Look { picture, frames })
                })
            }
        }
    }
}

impl Origin {
    /// Particles as a file has them.
    fn of_file(loaded: Rc<Loaded>) -> (Origin, System) {
        let filed = loaded.now.borrow().clone();
        let system = System::new(filed.settings.clone(), None);
        let source = filed.source.clone();
        let mut origin = Origin { source, file: Some(loaded), ..Origin::default() };
        let mut system = system;
        origin.put_below(&mut system, filed.below.clone().map(Origin::of_file));
        origin.filed = Some(filed);
        (origin, system)
    }

    /// Others that are like these, of which there are none yet.
    fn copy(&self, system: &System) -> (Origin, System) {
        let mut origin = Origin { made: None, below: None, ..self.clone() };
        let mut new = System::new(system.settings.clone(), None);
        let below = self.below.as_ref().zip(system.below.as_ref());
        origin.put_below(&mut new, below.map(|(origin, system)| origin.copy(system)));
        (origin, new)
    }

    fn put_below(&mut self, system: &mut System, below: Option<(Origin, System)>) {
        let (origin, new) = below.map(|(origin, new)| (Box::new(origin), Box::new(new))).unzip();
        (self.below, system.below) = (origin, new);
    }

    /// Takes what the file says now, except for what the game has set itself.
    fn follow_file(&mut self, system: &mut System) {
        let Some(loaded) = &self.file else { return };
        let now = loaded.now.borrow().clone();
        if self.filed.as_ref().is_some_and(|it| Rc::ptr_eq(it, &now)) {
            return;
        }
        let mut settings = now.settings.clone();
        for (at, (name, take)) in ALL.iter().enumerate() {
            if self.own & (1 << at) != 0 {
                take(&mut settings, &system.settings);
            } else if *name == "image" {
                self.source.clone_from(&now.source);
            } else if *name == "subEmitter" {
                // If it is still the same file, those that are there go on.
                let is_same = match (&self.below, &now.below) {
                    (Some(it), Some(now)) => it.file.as_ref().is_some_and(|it| Rc::ptr_eq(it, now)),
                    (None, None) => true,
                    _ => false,
                };
                if !is_same {
                    self.put_below(system, now.below.clone().map(Origin::of_file));
                }
            }
        }
        system.settings = settings;
        self.filed = Some(now);
    }

    /// Finds what is shown and how it moves, if that isn't the same as before.
    fn look_again(&mut self, system: &mut System) {
        self.follow_file(system);
        match &self.source {
            Some(source) => {
                if let Some((now, look)) = source.look(&system.settings, self.made.as_ref()) {
                    (self.made, system.look) = (Some(now), Some(look));
                }
            }
            None => (self.made, system.look) = (None, None),
        }
        if let (Some(origin), Some(system)) = (&mut self.below, &mut system.below) {
            origin.look_again(system);
        }
    }
}

impl Particles {
    fn new(engine: &Engine, call: &Call) -> Answer<Particles> {
        let is_file = call.count() > 0 && matches!(call.value(0)?, Value::String(_));
        let (name, (origin, system)) = if is_file {
            let path = assets::path(engine, call, 0)?;
            let loaded = Loaded::open(engine, &path, &[], false, || {
                Resource::open(&path, resource::PARTICLES)
            });
            let loaded = loaded.map_err(|why| assets::failure(call, 0, &path, &why))?;
            (Some(call.string(0)?.to_owned()), Origin::of_file(loaded))
        } else if call.count() > 1 {
            return Err(call.refuse(0, "the path of a `.particles` file"));
        } else {
            (None, (Origin::default(), System::new(Settings::default(), None)))
        };
        let particles =
            Particles { system: RefCell::new(system), origin: RefCell::new(origin), name };
        let given = usize::from(is_file);
        if call.count() > given {
            particles.change(call, given)?;
        }
        particles.look_again();
        Ok(particles)
    }

    /// Changes what a map says, or nothing if there is a mistake in it.
    fn change(&self, call: &Call, index: usize) -> Answer<()> {
        let mut change = Change {
            call,
            index,
            settings: self.system.borrow().settings.clone(),
            source: self.origin.borrow().source.clone(),
            below: None,
            own: self.origin.borrow().own,
        };
        change.take_all()?;
        let Change { settings, source, own, below, .. } = change;
        {
            let (mut system, mut origin) = (self.system.borrow_mut(), self.origin.borrow_mut());
            system.settings = settings;
            (origin.source, origin.own) = (source, own);
            if let Some(below) = below {
                origin.put_below(&mut system, below);
            }
        }
        self.look_again();
        Ok(())
    }

    fn look_again(&self) {
        self.origin.borrow_mut().look_again(&mut self.system.borrow_mut());
    }
}

// What a game says

/// Settings that a game changes.
struct Change<'a, 'b> {
    call: &'a Call<'b>,
    /// Which argument has them.
    index: usize,
    settings: Settings,
    source: Option<Source>,
    /// Those that begin where one of these ends, if they are to be others.
    below: Option<Option<(Origin, System)>>,
    own: u32,
}

fn number(value: &Value) -> Option<f32> {
    let number = match value {
        Value::Integer(number) => *number as f32,
        Value::Decimal(number) => *number as f32,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

fn numbers(value: &Value) -> Option<Vec<f32>> {
    match value {
        Value::List(list) => list.iter().map(number).collect(),
        one => Some(vec![number(one)?]),
    }
}

/// Values that follow each other evenly, or each with its moment before it.
fn stops<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Vec<Stop<T>>> {
    let Value::List(list) = value else { return Some(evenly([read(value)?])) };
    if !list.iter().any(|it| matches!(it, Value::List(_))) {
        return Some(evenly(list.iter().map(read).collect::<Option<Vec<_>>>()?));
    }
    let stop = |it: &Value| match it {
        Value::List(pair) => match &pair[..] {
            [at, value] => Some(Stop { at: number(at)?, value: read(value)? }),
            _ => None,
        },
        _ => None,
    };
    Some(in_order(list.iter().map(stop).collect::<Option<Vec<_>>>()?))
}

/// What several words are in a sentence.
fn either(words: &[&str]) -> String {
    let words: Vec<_> = words.iter().map(|word| format!("\"{word}\"")).collect();
    match words.split_last() {
        Some((last, others)) if !others.is_empty() => format!("{} or {last}", others.join(", ")),
        _ => words.concat(),
    }
}

impl Change<'_, '_> {
    /// Something that a setting can't be, and what it takes.
    fn wrong<T>(&self, name: &str, takes: &str) -> Answer<T> {
        let message = format!("can't use this for `{name}`");
        bind::wrong(self.call, self.index, message, format!("it takes {takes}"))
    }

    fn choice<T: Copy>(&self, name: &str, value: &Value, names: &[(&str, T)]) -> Answer<T> {
        let word = if let Value::String(word) = value { word.as_str() } else { "" };
        match names.iter().find(|(known, _)| *known == word) {
            Some((_, it)) => Ok(*it),
            None => self.wrong(name, &either(&names.iter().map(|it| it.0).collect::<Vec<_>>())),
        }
    }

    /// Takes over what the map says, and leaves the rest as it is.
    fn take_all(&mut self) -> Answer<()> {
        let given = match self.call.value(self.index)? {
            Value::Map(pairs) => pairs,
            _ => return Err(self.call.refuse(self.index, "a map of settings")),
        };
        // Which animations there are depends on the image.
        let is_image = |name: &Value| matches!(name, Value::String(name) if name == "image");
        let (first, rest): (Vec<_>, Vec<_>) = given.iter().partition(|(name, _)| is_image(name));
        for (name, value) in first.into_iter().chain(rest) {
            let Value::String(name) = name else {
                let message = "can't use a setting without a name";
                return bind::wrong(self.call, self.index, message, SETTINGS);
            };
            self.take(name, value)?;
            self.note(name);
        }
        Ok(())
    }

    /// Remembers that the game says this, whatever is in the file.
    fn note(&mut self, name: &str) {
        self.own |= ALL.iter().position(|(known, _)| *known == name).map_or(0, |at| 1 << at);
    }

    fn take_image(&mut self, value: &Value) -> Answer<()> {
        const TAKES: &str = "an `Image` or a `Sprite`";
        let (source, animation) = match value {
            Value::Null => (None, None),
            Value::Object(object) => {
                if let Some(image) = object.get::<Image>() {
                    (Some(Source::Image(image)), None)
                } else if let Some(sprite) = object.get::<Sprite>() {
                    (Some(Source::Sprite(sprite.loaded().clone())), sprite.playing())
                } else {
                    return self.wrong("image", TAKES);
                }
            }
            _ => return self.wrong("image", TAKES),
        };
        self.source = source;
        // The animation is one of the sprite that they had.
        self.settings.animation = animation;
        self.settings.image = None;
        self.note("animation");
        Ok(())
    }

    fn take_below(&mut self, value: &Value) -> Answer<()> {
        let other = match value {
            Value::Object(object) => object.get::<Particles>(),
            _ => None,
        };
        // They are copied, so nothing can begin where it ends itself without an end.
        let below = match (value, other) {
            (Value::Null, _) => None,
            (_, Some(other)) => Some(other.origin.borrow().copy(&other.system.borrow())),
            _ => return self.wrong("subEmitter", "`Particles`, or `null`"),
        };
        self.settings.sub_emitter = None;
        self.below = Some(below);
        Ok(())
    }

    fn take_animation(&mut self, value: &Value) -> Answer<()> {
        let name = match value {
            Value::Null => None,
            Value::String(name) => Some(name.clone()),
            _ => return self.wrong("animation", "the name of an animation, or `null`"),
        };
        if let Some(name) = &name {
            let about = match &self.source {
                Some(Source::Sprite(loaded)) => loaded.about(),
                _ => {
                    let message =
                        format!("can't show `{name}`, because the particles have no sprite");
                    let help = "set `image` to a `Sprite` as well";
                    return bind::wrong(self.call, self.index, message, help);
                }
            };
            if !about.animations().any(|known| known == name) {
                let message =
                    format!("can't show `{name}`, because the sprite has no such animation");
                let names: Vec<_> = about.animations().collect();
                let help = match nearest(name, names.iter().copied()) {
                    Some(meant) => format!("did you mean \"{meant}\"?"),
                    None if names.is_empty() => "it has no animations".to_owned(),
                    None => format!("it has {}", names.join(", ")),
                };
                return bind::wrong(self.call, self.index, message, help);
            }
        }
        self.settings.animation = name;
        Ok(())
    }

    fn take(&mut self, name: &str, value: &Value) -> Answer<()> {
        let one = |least: f32, takes: &str| match number(value) {
            Some(number) if number >= least => Ok(number),
            _ => self.wrong(name, takes),
        };
        let range = |least: f32| match numbers(value).as_deref() {
            Some([one]) if *one >= least => Ok([*one; 2]),
            Some([from, to]) if from.min(*to) >= least => Ok([from.min(*to), from.max(*to)]),
            _ => {
                let above = if least == 0.0 { " from 0 up" } else { "" };
                let takes = format!(
                    "a number{above}, or a list of the lowest and the highest, such as `[10, 20]`"
                );
                self.wrong(name, &takes)
            }
        };
        let pair = || match numbers(value).as_deref() {
            Some([x, y]) => Ok([*x, *y]),
            _ => self.wrong(name, "a list of two numbers, such as `[0, 100]`"),
        };
        const FROM_ZERO: &str = "a number from 0 up";
        // Whatever is refused leaves everything as it was.
        let mut settings = self.settings.clone();
        match name {
            "image" => return self.take_image(value),
            "animation" => return self.take_animation(value),
            "subEmitter" => return self.take_below(value),
            "rate" => settings.rate = one(0.0, FROM_ZERO)?,
            "burst" => settings.burst = (one(0.0, FROM_ZERO)? as usize).min(MOST),
            "max" => settings.max = (one(0.0, FROM_ZERO)? as usize).min(MOST),
            "lifetime" => settings.lifetime = range(0.0)?,
            "area" => settings.area = pair()?,
            "direction" => settings.direction = one(f32::MIN, "an angle in radians")?,
            "spread" => settings.spread = one(f32::MIN, "an angle in radians")?,
            "speed" => settings.speed = range(f32::MIN)?,
            "gravity" => settings.gravity = pair()?,
            "drag" => settings.drag = one(0.0, FROM_ZERO)?,
            "turbulence" => settings.turbulence = one(0.0, FROM_ZERO)?,
            "turbulenceSize" => settings.turbulence_size = one(1.0, "a number from 1 up")?,
            "trail" => settings.trail = one(0.0, FROM_ZERO)?,
            "trailWidth" => settings.trail_width = one(0.0, FROM_ZERO)?,
            "rotation" => settings.rotation = range(f32::MIN)?,
            "spin" => settings.spin = range(f32::MIN)?,
            "sizes" => {
                let size = |value: &Value| number(value).filter(|size| *size >= 0.0);
                settings.sizes = match stops(value, size) {
                    Some(sizes) => sizes,
                    None => {
                        let takes = "a list of numbers from 0 up, such as `[8, 0]`, or of when each \
                                     is reached as well, such as `[[0, 8], [0.2, 20], [1, 0]]`";
                        return self.wrong(name, takes);
                    }
                }
            }
            "sizeVariation" => match number(value) {
                Some(share @ 0.0..=1.0) => settings.size_variation = share,
                _ => return self.wrong(name, "a number from 0 to 1"),
            },
            "colors" => {
                let color = |value: &Value| match value {
                    Value::Object(object) => object.get::<Color>().map(|color| *color),
                    _ => None,
                };
                match stops(value, color) {
                    Some(colors) if !colors.is_empty() => settings.colors = colors,
                    _ => {
                        let takes = "a list of colors, such as `[color.yellow, color.red]`";
                        return self.wrong(name, takes);
                    }
                }
            }
            "blendMode" => settings.blend = self.choice(name, value, &Blend::NAMES)?,
            "playback" => settings.playback = self.choice(name, value, &Playback::NAMES)?,
            "shape" => settings.shape = self.choice(name, value, &SHAPES)?,
            _ => {
                let help = match nearest(name, ALL.iter().map(|it| it.0)) {
                    Some(meant) => format!("did you mean `{meant}`?"),
                    None => SETTINGS.to_owned(),
                };
                let message = format!("particles have no setting `{name}`");
                let fault = self.call.fault_about(self.index, Kind::Name, message);
                return Err(Box::new(fault.with_help(help)));
            }
        }
        self.settings = settings;
        Ok(())
    }
}

const SETTINGS: &str = "write settings as in `{ rate: 100, speed: [50, 100] }`";

/// The class of particles.
pub fn class(engine: &Rc<Engine>) -> Class<Particles> {
    let class = Class::<Particles>::new("Particles", "a particle system")
        .text(|particles| {
            let count = particles.system.borrow().count();
            match &particles.name {
                Some(path) => format!("Particles: {path}, {count}"),
                None => format!("Particles: {count}"),
            }
        })
        .weight(|particles| particles.system.borrow().weight());
    Bound::new(engine, class)
        .made_by(0..=2, |engine, call| Particles::new(engine, call))
        .method("set", 1, |_, particles, call| particles.change(call, 0))
        .method("setPosition", 2, |_, particles, call| {
            let [x, y] = call.numbers()?;
            particles.system.borrow_mut().set_place([x as f32, y as f32]);
            Ok(())
        })
        .method("emit", 0..=1, |_, particles, call| {
            particles.look_again();
            let mut system = particles.system.borrow_mut();
            let count = match call.count() {
                0 => system.settings.burst,
                _ => call.number(0)?.max(0.0) as usize,
            };
            system.emit(count);
            Ok(())
        })
        .method("update", 0..=1, |engine, particles, call| {
            let seconds = call.number_or(0, engine.clock.delta.get())?;
            particles.look_again();
            particles.system.borrow_mut().update(seconds.max(0.0) as f32);
            Ok(())
        })
        .method("draw", 0, |engine, particles, _| {
            particles.look_again();
            particles.system.borrow().draw(&mut engine.canvas.borrow_mut());
            Ok(())
        })
        .method("start", 0, |_, particles, _| {
            particles.system.borrow_mut().start();
            Ok(())
        })
        .method("stop", 0, |_, particles, _| {
            particles.system.borrow_mut().is_emitting = false;
            Ok(())
        })
        .method("clear", 0, |_, particles, _| {
            particles.system.borrow_mut().clear();
            Ok(())
        })
        .getter("isEmitting", |particles| particles.system.borrow().is_emitting)
        .getter("getCount", |particles| particles.system.borrow().count() as i64)
        .done()
}
