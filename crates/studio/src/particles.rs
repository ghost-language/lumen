//! Particles that are open: how they are set, and those that are seen while somebody does that.
//! Lumen itself moves and draws them, so they look as they do in a game.

pub mod stage;
pub mod templates;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use lumen::color::Color;
use lumen::particles::{Playback, Settings, Stop, System, along, evenly, mix_colors, mix_numbers};
use lumen::sprite::{self, About};
use rune::{Pixels, Tx};
use rune_kit::Hsv;
use studio_core::File;
use studio_core::pack::{self, Pack};
use studio_core::zip::Entry;

use crate::app::App;
use crate::camera::Camera;
use crate::document::Document;
use crate::files::Content;
use crate::previewing::Ground;
use crate::saving::{Upkeep, Work, file_at, why_no_name};
use stage::Stage;
use templates::Template;

/// How large the place is that is looked at to begin with.
const WORLD: [u32; 2] = [240, 180];
/// How long nothing is seen between two bursts, in seconds.
const BETWEEN: f32 = 0.35;
/// How much time can pass between two pictures. Whoever comes back doesn't see it all at once.
const LONGEST: f64 = 0.1;

/// A point of what changes over the life of a particle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Size(usize),
    Color(usize),
}

/// The image that particles show, as its file has it.
pub struct Image {
    pub place: PathBuf,
    changed: Option<SystemTime>,
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
    pub about: About,
}

impl Image {
    fn read(place: &Path) -> Result<Image, String> {
        Image::of(&bytes_at(place)?, place)
    }

    fn of(bytes: &[u8], place: &Path) -> Result<Image, String> {
        let ((wide, tall, pixels), about) = sprite::read(bytes)?;
        let changed = changed(place);
        Ok(Image { place: place.to_owned(), changed, size: [wide, tall], pixels, about })
    }

    /// The one that a file of particles names, which can be inside of it. That is at `place`.
    fn named(name: &str, inside: &[Entry], place: &Path) -> Result<Rc<Image>, String> {
        let read = match pack::get(inside, name) {
            Some(bytes) => Image::of(bytes, &place.join(name)),
            None => Image::read(&beside(place, name)),
        };
        read.map(Rc::new)
    }
}

/// An image that particles are to show.
#[derive(Clone)]
pub enum Shows {
    /// A file as they name it, which is linked, or one that is inside already.
    Named(String),
    /// A picture from anywhere, by the name and with the bytes of its file. It is copied.
    Copy(String, Rc<Vec<u8>>),
}

fn beside(place: &Path, name: &str) -> PathBuf {
    place.parent().unwrap_or(Path::new("")).join(name)
}

fn bytes_at(place: &Path) -> Result<Vec<u8>, String> {
    pack::read(place).map_err(|why| match why.kind() {
        std::io::ErrorKind::NotFound => "it doesn't exist".to_owned(),
        _ => why.to_string(),
    })
}

fn changed(place: &Path) -> Option<SystemTime> {
    std::fs::metadata(place).ok()?.modified().ok()
}

/// The particles of another file, which begin where one of these ends.
pub struct Below {
    place: PathBuf,
    changed: Option<SystemTime>,
    settings: Settings,
    image: Option<Result<Rc<Image>, String>>,
    below: Option<Result<Box<Below>, String>>,
}

impl Below {
    /// Reads a file and what it names. `above` are those that lead to it.
    fn read(place: &Path, above: &[&Path]) -> Result<Below, String> {
        let real = |it: &Path| it.canonicalize().unwrap_or_else(|_| it.to_owned());
        if above.iter().any(|it| real(it) == real(place)) {
            return Err("it leads back to the same file".to_owned());
        }
        let Pack { text, inside } = Pack::read(&bytes_at(place)?)?;
        let settings = lumen::particles::file::read(text.as_bytes())?;
        let above: Vec<&Path> = above.iter().copied().chain([place]).collect();
        let below = settings.sub_emitter.as_ref();
        Ok(Below {
            place: place.to_owned(),
            changed: changed(place),
            image: settings.image.as_ref().map(|it| Image::named(it, &inside, place)),
            below: below.map(|it| {
                let is_inside = pack::get(&inside, it).is_some();
                let to = if is_inside { place.join(it) } else { beside(place, it) };
                Below::read(&to, &above).map(Box::new)
            }),
            settings,
        })
    }

    /// Whether nothing of it has changed since it was read, nor anything that it names.
    fn is_right(&self) -> bool {
        changed(&self.place) == self.changed
            && is_right(self.image.as_ref(), |it| changed(&it.place) == it.changed)
            && is_right(self.below.as_ref(), |it| it.is_right())
    }

    fn system(&self) -> System {
        let mut system = System::new(self.settings.clone(), None);
        system.below = system_of(self.below.as_ref());
        system
    }

    fn shown(&self) -> Option<&Rc<Image>> {
        self.image.as_ref()?.as_ref().ok()
    }

    fn next(&self) -> Option<&Below> {
        self.below.as_ref()?.as_deref().ok()
    }

    fn trouble(&self) -> Option<String> {
        let named = |it: &Option<String>| it.clone().unwrap_or_default();
        let why = match (&self.image, &self.below) {
            (Some(Err(why)), _) => cannot_open(&named(&self.settings.image), why),
            (_, Some(Err(why))) => cannot_open(&named(&self.settings.sub_emitter), why),
            (_, Some(Ok(below))) => return below.trouble(),
            _ => return None,
        };
        Some(why)
    }
}

/// Whether what a file names is still as it was read. What can't be read may be there by now.
fn is_right<T>(it: Option<&Result<T, String>>, of: impl Fn(&T) -> bool) -> bool {
    it.is_none_or(|it| it.as_ref().is_ok_and(of))
}

fn system_of(below: Option<&Result<Box<Below>, String>>) -> Option<Box<System>> {
    below.and_then(|it| it.as_ref().ok()).map(|it| Box::new(it.system()))
}

fn cannot_open(name: &str, why: &str) -> String {
    format!("can't open `{name}`: {why}")
}

/// How the tools are set. It belongs to the app, and is the same for all particles.
pub struct ParticleArt {
    /// What is behind them. It is dark to begin with, as most effects glow.
    pub ground: Ground,
    /// The list or the card that is open, by its key.
    pub popup: Option<&'static str>,
    /// What new particles begin with.
    pub first: Template,
    pub stage: Option<Stage>,
}

impl Default for ParticleArt {
    fn default() -> ParticleArt {
        ParticleArt { ground: Ground::Dark, popup: None, first: Template::default(), stage: None }
    }
}

pub struct ParticleEditor {
    pub document: Document<Settings>,
    /// Its file, from the folder of which it names others.
    pub place: PathBuf,
    /// The files that are inside of it, which is the image that it shows.
    pub inside: Vec<Entry>,
    pub system: System,
    /// The image that it names, or why there is none.
    pub image: Option<Result<Rc<Image>, String>>,
    named: Option<String>,
    /// Those that begin where one of these ends, or why there are none.
    below: Option<Result<Box<Below>, String>>,
    below_named: Option<String>,
    pub is_playing: bool,
    /// Where the particles come from, on what is looked at, and where that was when somebody took
    /// hold of it.
    pub at: [f32; 2],
    pub held: Option<[f32; 2]>,
    /// The point that is chosen, and whether the pointer holds it.
    pub point: Point,
    pub is_pulling: bool,
    /// How large a size is at the top of the curve, while one is pulled.
    pub top: Option<f32>,
    /// What is picked, as the hue of gray would be lost otherwise.
    pub picked: Hsv,
    /// What is seen of them and how large it is, and what that was drawn from.
    pub drawn: Option<(Pixels, [f32; 2])>,
    pub seen: Option<stage::Seen>,
    /// Counts what moves by itself.
    pub steps: u64,
    last: Option<f64>,
    quiet: f32,
    upkeep: Upkeep,
}

impl ParticleEditor {
    /// Those of a file, wherever that is.
    pub fn new(settings: Settings, inside: Vec<Entry>, place: PathBuf) -> ParticleEditor {
        let middle = WORLD.map(|side| side as f32 / 2.0);
        let mut editor = ParticleEditor {
            system: System::new(settings.clone(), None),
            document: Document::new(settings),
            place,
            inside,
            image: None,
            named: None,
            below: None,
            below_named: None,
            is_playing: true,
            at: middle,
            held: None,
            point: Point::Size(0),
            is_pulling: false,
            top: None,
            picked: Hsv::from_srgb8([255; 3]),
            drawn: None,
            seen: None,
            steps: 0,
            last: None,
            quiet: BETWEEN,
            upkeep: Upkeep::default(),
        };
        editor.system.set_place(middle);
        editor.follow();
        editor
    }

    pub fn settings(&self) -> &Settings {
        self.document.now()
    }

    pub fn camera() -> Camera {
        Camera::new(WORLD[0], WORLD[1])
    }

    /// Whether they are only seen in bursts.
    pub fn is_burst(&self) -> bool {
        self.settings().rate <= 0.0
    }

    /// The image, if it could be read.
    pub fn shown(&self) -> Option<&Rc<Image>> {
        self.image.as_ref()?.as_ref().ok()
    }

    /// How wide one is that isn't told how large to be.
    pub fn plain_size(&self) -> f32 {
        self.shown().map_or(4.0, |it| it.about.size()[0] as f32)
    }

    /// The sizes over the life, with the one that they have if nothing says so.
    pub fn sizes(&self) -> Vec<Stop<f32>> {
        let sizes = &self.settings().sizes;
        if sizes.is_empty() { evenly([self.plain_size()]) } else { sizes.clone() }
    }

    // Changing it.

    /// Does something to it, as one step.
    pub fn edit(&mut self, name: &str, change: impl FnOnce(&mut Settings)) {
        if self.document.edit(name, change) {
            self.follow();
        }
    }

    /// The same for something that is pulled.
    pub fn pull(&mut self, name: &str, change: impl FnOnce(&mut Settings)) {
        if self.document.pull(name, change) {
            self.follow();
        }
    }

    /// Has what wasn't saved the last time.
    pub fn go_on_with(&mut self, settings: Settings) {
        self.document.take(settings);
        self.follow();
    }

    pub fn settle(&mut self) {
        self.document.settle();
        self.top = None;
        self.is_pulling = false;
    }

    pub fn undo(&mut self, is_back: bool) {
        self.document.go(is_back);
        self.follow();
        self.take_color();
    }

    /// Has the particles be like others, and shows those from their start.
    pub fn take(&mut self, name: &str, settings: Settings) {
        self.edit(name, |it| *it = settings);
        self.choose(Point::Size(0));
        self.restart();
    }

    /// Has them show an image, or none. If there was none, it is seen as somebody drew it: as
    /// large as it is, and without other colors over it.
    pub fn show_image(&mut self, to: Option<Shows>) {
        let is_first = self.settings().image.is_none();
        let named = to.map(|it| match it {
            Shows::Named(it) => it,
            Shows::Copy(name, bytes) => {
                let is_same = pack::get(&self.inside, &name) == Some(&bytes[..]);
                let name = if is_same { name } else { pack::free_name(&self.inside, &name) };
                pack::put(&mut self.inside, &name, bytes.to_vec());
                name
            }
        });
        let image = named.as_ref().and_then(|it| Image::named(it, &self.inside, &self.place).ok());
        self.edit("Image", |it| {
            it.image = named;
            it.animation = None;
            if let (true, Some(image)) = (is_first, image) {
                let most = it.sizes.iter().map(|it| it.value).fold(0.0, f32::max);
                let by = image.about.size()[0] as f32 / most;
                if by.is_finite() {
                    it.sizes
                        .iter_mut()
                        .for_each(|it| it.value = (it.value * by * 10.0).round() / 10.0);
                }
                for Stop { value: Color([r, g, b, _]), .. } in &mut it.colors {
                    (*r, *g, *b) = (255, 255, 255);
                }
            }
        });
        self.take_color();
    }

    /// Those that are seen go on with how they are set now.
    fn follow(&mut self) {
        let settings = self.settings().clone();
        let looks = |it: &Settings| (it.image.clone(), it.animation.clone(), it.playback);
        if looks(&settings) != looks(&self.system.settings) {
            self.system.look = None;
        }
        if settings.image != self.named {
            self.named.clone_from(&settings.image);
            self.read_image();
        }
        if settings.sub_emitter != self.below_named {
            self.below_named.clone_from(&settings.sub_emitter);
            self.read_below();
        }
        self.system.settings = settings;
        let (sizes, colors) = (self.sizes().len(), self.settings().colors.len());
        self.point = match self.point {
            Point::Size(at) => Point::Size(at.min(sizes - 1)),
            Point::Color(at) => Point::Color(at.min(colors.max(1) - 1)),
        };
    }

    fn read_image(&mut self) {
        self.system.look = None;
        self.seen = None;
        let named = self.named.as_ref();
        self.image = named.map(|it| Image::named(it, &self.inside, &self.place));
    }

    fn read_below(&mut self) {
        let named = self.below_named.as_ref();
        self.below = named.map(|it| {
            let is_inside = pack::get(&self.inside, it).is_some();
            let to = if is_inside { self.place.join(it) } else { beside(&self.place, it) };
            Below::read(&to, &[&self.place]).map(Box::new)
        });
        self.system.below = system_of(self.below.as_ref());
        self.seen = None;
    }

    /// Reads the files again that it names, if they have changed.
    pub fn look_again(&mut self) {
        if !is_right(self.image.as_ref(), |it| changed(&it.place) == it.changed) {
            self.read_image();
        }
        if !is_right(self.below.as_ref(), |it| it.is_right()) {
            self.read_below();
        }
    }

    /// Has a picture inside that was beside it, as older files have it. Answers which one it was.
    /// A sprite stays what it is, as it is worked on by itself.
    pub fn take_in(&mut self) -> Option<String> {
        let name = self.settings().image.clone()?;
        let is_picture = name.to_lowercase().ends_with(".png");
        if !is_picture || pack::get(&self.inside, &name).is_some() {
            return None;
        }
        let bytes = bytes_at(&beside(&self.place, &name)).ok()?;
        let own = name.rsplit_once('/').map_or(&*name, |it| it.1);
        let own = pack::free_name(&self.inside, own);
        pack::put(&mut self.inside, &own, bytes);
        self.edit("Image", |it| it.image = Some(own));
        self.look_again();
        Some(name)
    }

    // What changes over the life of a particle.

    pub fn choose(&mut self, point: Point) {
        self.point = point;
        self.take_color();
    }

    /// The picker shows the color that is chosen.
    fn take_color(&mut self) {
        if let Some(Color([r, g, b, _])) = self.color() {
            let new = Hsv::from_srgb8([r, g, b]);
            if self.picked.to_srgb8() != [r, g, b] {
                self.picked = new;
            }
        }
    }

    /// The color that is chosen.
    pub fn color(&self) -> Option<Color> {
        match self.point {
            Point::Color(at) => self.settings().colors.get(at).map(|it| it.value),
            Point::Size(_) => None,
        }
    }

    /// When the chosen point is, from 0 to 1.
    pub fn moment(&self) -> f32 {
        match self.point {
            Point::Size(at) => self.sizes().get(at).map_or(0.0, |it| it.at),
            Point::Color(at) => self.settings().colors.get(at).map_or(0.0, |it| it.at),
        }
    }

    /// Moves the chosen point in time. It stays between those beside it.
    pub fn move_point(&mut self, to: f32) {
        fn put<T>(stops: &mut [Stop<T>], at: usize, to: f32) {
            let least = at.checked_sub(1).map_or(0.0, |it| stops[it].at);
            let most = stops.get(at + 1).map_or(1.0, |it| it.at);
            if let Some(stop) = stops.get_mut(at) {
                stop.at = to.clamp(least, most);
            }
        }
        let sizes = self.sizes();
        match self.point {
            Point::Size(at) => self.pull("Size Curve", |it| {
                it.sizes = sizes;
                put(&mut it.sizes, at, to);
            }),
            Point::Color(at) => self.pull("Color", |it| put(&mut it.colors, at, to)),
        }
    }

    /// Changes the chosen size.
    pub fn set_size(&mut self, to: f32) {
        let (Point::Size(at), sizes) = (self.point, self.sizes()) else { return };
        self.pull("Size Curve", |it| {
            it.sizes = sizes;
            if let Some(stop) = it.sizes.get_mut(at) {
                stop.value = to.max(0.0);
            }
        });
    }

    /// Changes the chosen color, without its opacity.
    pub fn set_color(&mut self, [r, g, b]: [u8; 3]) {
        self.change_color(|it| it.0 = [r, g, b, it.0[3]]);
    }

    pub fn change_color(&mut self, change: impl FnOnce(&mut Color)) {
        let Point::Color(at) = self.point else { return };
        self.pull("Color", |it| {
            if let Some(stop) = it.colors.get_mut(at) {
                change(&mut stop.value);
            }
        });
        self.take_color();
    }

    /// Adds a size at a moment, as large as what is there. It is chosen then.
    pub fn add_size(&mut self, at: f32) {
        let mut sizes = self.sizes();
        let value = along(&sizes, at, mix_numbers).unwrap_or_default();
        let place = sizes.iter().take_while(|it| it.at <= at).count();
        sizes.insert(place, Stop { at, value });
        self.edit("Add Size", |it| it.sizes = sizes);
        self.choose(Point::Size(place));
    }

    pub fn add_color(&mut self, at: f32) {
        let mut colors = self.settings().colors.clone();
        let value = along(&colors, at, mix_colors).unwrap_or(Color::WHITE);
        let place = colors.iter().take_while(|it| it.at <= at).count();
        colors.insert(place, Stop { at, value });
        self.edit("Add Color", |it| it.colors = colors);
        self.choose(Point::Color(place));
    }

    /// Whether the chosen point can go: one of them has to stay.
    pub fn can_delete(&self) -> bool {
        match self.point {
            Point::Size(_) => self.settings().sizes.len() > 1,
            Point::Color(_) => self.settings().colors.len() > 1,
        }
    }

    pub fn delete_point(&mut self) {
        if !self.can_delete() {
            return;
        }
        match self.point {
            Point::Size(at) => self.edit("Delete Size", |it| _ = it.sizes.remove(at)),
            Point::Color(at) => self.edit("Delete Color", |it| _ = it.colors.remove(at)),
        }
        self.take_color();
    }

    // Seeing them.

    /// Begins again in the middle, without those that are there.
    pub fn restart(&mut self) {
        self.system.clear();
        self.system.start();
        self.move_to(WORLD.map(|side| side as f32 / 2.0));
        self.quiet = BETWEEN;
        self.is_playing = true;
        self.steps += 1;
    }

    pub fn move_to(&mut self, place: [f32; 2]) {
        self.at = place;
        self.system.set_place(place);
    }

    pub fn burst(&mut self) {
        self.system.emit(self.settings().burst);
        self.is_playing = true;
        self.quiet = 0.0;
        self.steps += 1;
    }

    /// Goes on for as long as it was since the last time.
    pub fn go_on(&mut self, time: f64) {
        let passed = self.last.replace(time).map_or(0.0, |last| (time - last).clamp(0.0, LONGEST));
        if self.is_playing && passed > 0.0 {
            self.move_on(passed as f32);
        }
    }

    pub fn move_on(&mut self, seconds: f32) {
        self.system.update(seconds);
        self.steps += 1;
        if self.is_burst() && self.system.count() == 0 {
            self.quiet += seconds;
            if self.quiet >= BETWEEN {
                self.burst();
            }
        }
    }

    /// Stands still after so many seconds, for a picture of the window.
    pub fn stand_at(&mut self, seconds: f32) {
        self.system.begin_with(7);
        (0..(seconds * 60.0) as usize).for_each(|_| self.move_on(1.0 / 60.0));
        self.is_playing = false;
    }

    /// Whether nobody could have more of them at once.
    pub fn is_full(&self) -> bool {
        self.system.is_full()
    }

    /// The animations of the sprite, and whether it has more than one frame.
    pub fn animations(&self) -> (Vec<String>, bool) {
        let Some(image) = self.shown() else { return (Vec::new(), false) };
        let is_moving = image.about.count() > 1;
        (image.about.animations().map(str::to_owned).collect(), is_moving)
    }

    /// What is wrong with the files that it names.
    pub fn trouble(&self) -> Option<String> {
        if let Some(Err(why)) = &self.image {
            return Some(cannot_open(self.named.as_deref().unwrap_or_default(), why));
        }
        match self.below.as_ref()? {
            Err(why) => Some(cannot_open(self.below_named.as_deref().unwrap_or_default(), why)),
            Ok(below) => below.trouble(),
        }
    }
}

impl Work for ParticleEditor {
    fn is_changed(&self) -> bool {
        self.document.is_changed()
    }

    fn revision(&self) -> u64 {
        self.document.revision()
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy()
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        let settings = self.settings();
        let text = lumen::particles::file::write(settings);
        // What nothing names any more could only be undone while it is open.
        let is_named =
            |it: &&Entry| [&settings.image, &settings.sub_emitter].contains(&&Some(it.0.clone()));
        let inside = self.inside.iter().filter(is_named).cloned().collect();
        Pack { text, inside }.write()
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

impl App {
    /// The particles that are seen.
    pub fn particles(&self) -> Option<&ParticleEditor> {
        match &self.opened()?.content {
            Content::Particles(it) => Some(it),
            _ => None,
        }
    }

    pub fn particles_mut(&mut self) -> Option<&mut ParticleEditor> {
        match &mut self.tabs.shown_mut()?.opened.content {
            Content::Particles(it) => Some(it),
            _ => None,
        }
    }

    pub fn change_particles(&mut self, act: impl FnOnce(&mut ParticleEditor)) {
        if let Some(editor) = self.particles_mut() {
            act(editor);
        }
    }

    /// Moves all that are seen, and draws them. Says whether any goes on by itself.
    pub fn follow_particles(&mut self, time: f64) -> bool {
        let mut stage = self.particle_art.stage.take();
        let ground = (self.particle_art.ground, self.theme.get());
        let is_moving = self.on_any(|app| {
            let Some(shown) = app.tabs.shown_mut() else { return false };
            let Content::Particles(editor) = &mut shown.opened.content else { return false };
            editor.go_on(time);
            if let Some(camera) = &shown.camera {
                stage.get_or_insert_with(Stage::new).draw(editor, camera, ground);
            }
            editor.is_playing
        });
        self.particle_art.stage = stage;
        is_moving
    }

    /// The images and sprites of the game that particles can show, each as a file names it that
    /// is in the folder of the one that is seen.
    pub fn images_for_particles(&self) -> Vec<(String, String)> {
        self.named_by_particles(|it| it.is_sprite() || it.is_png())
    }

    /// The same for the other particles of the game.
    pub fn others_for_particles(&self) -> Vec<(String, String)> {
        let seen = self.opened().map(|it| it.file.path.clone()).unwrap_or_default();
        self.named_by_particles(move |it| it.is_particles() && it.path != seen)
    }

    fn named_by_particles(&self, is_one: impl Fn(&File) -> bool) -> Vec<(String, String)> {
        let Some((project, seen)) = self.project.as_ref().zip(self.opened()) else {
            return Vec::new();
        };
        let files = project.files.iter().filter(|it| is_one(it));
        let named = |path: &str| studio_core::written_from(seen.file.folder(), path);
        files.map(|it| (it.path.clone(), named(&it.path))).collect()
    }

    /// Opens the particles that begin where one of those ends that are seen.
    pub fn open_sub_emitter(&mut self) {
        let named = self.particles().and_then(|it| it.settings().sub_emitter.clone());
        let Some(named) = named else { return };
        let found = self.others_for_particles().into_iter().find(|it| it.1 == named);
        let folder = self.project.as_ref().map(|it| it.folder.clone());
        if let (Some((path, _)), Some(folder)) = (found, folder) {
            self.open_file(&file_at(&folder, &path));
            self.tabs.keep(&path);
        }
    }

    /// The folder that new particles go to: where the others are, or the images.
    pub fn particles_folder(&self) -> String {
        if let Some(folder) = &self.explorer.new_in {
            return folder.clone();
        }
        if let Some(home) = self.home_for("particles") {
            return home;
        }
        let files = self.project.iter().flat_map(|it| &it.files);
        match files.into_iter().find(|it| it.is_particles()) {
            Some(it) => it.folder().to_owned(),
            None => self.sprites_folder(),
        }
    }

    fn particles_path(&self) -> String {
        let (folder, name) = (self.particles_folder(), self.typed.text.trim());
        let name = format!("{name}.{}", lumen::particles::file::ENDING);
        if folder.is_empty() { name } else { format!("{folder}/{name}") }
    }

    /// Why new ones can't have the name that is typed.
    pub fn why_no_particles(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let place = self.project.as_ref()?.folder.join(self.particles_path());
        let is_there = || place.exists().then(|| format!("`{name}` already exists."));
        why_no_name(name).or_else(is_there)
    }

    /// Makes those that were asked for, and shows them.
    pub fn make_particles(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_particles();
        let Some(folder) = self.project.as_ref().map(|it| it.folder.clone()) else { return };
        if self.no_game.is_some() {
            return;
        }
        let path = self.particles_path();
        let text = lumen::particles::file::write(&self.particle_art.first.settings());
        if let Err(why) = studio_core::write_file(&folder.join(&path), text.as_bytes()) {
            return self.no_game = Some(format!("can't write `{path}`: {why}"));
        }
        self.show_over(None, tx);
        self.catch_up();
        self.open_file(&file_at(&folder, &path));
        self.tabs.keep(&path);
        self.note_made(&[path], "New Particles");
    }
}

/// What the app calls each way to go through the frames of a sprite.
pub const PLAYBACKS: [(&str, Playback); 3] = [
    ("Loop", Playback::Loop),
    ("Once Over Lifetime", Playback::Lifetime),
    ("Random Frame", Playback::Random),
];
