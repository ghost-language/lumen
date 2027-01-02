//! Sounds. A file is decoded once, and a mixer of Lumen's own adds up everything that
//! plays. Rune decodes the files and takes the sound to the speakers. What the editor made is
//! played by [`crate::synth`]: a `.sound` once, on a thread of its own as soon as it is read, and a
//! `.song` while it is heard.

use crate::assets;
use crate::bind::{self, Bound};
use crate::engine::Engine;
use crate::folders;
use crate::synth::{self, BEAT, Player, Song, file};
use ghost_lang::host::{Answer, Call, Class, Value};
use rune_media_av::audio::{AudioOutput, AudioOutputSpec, SampleFormat};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// How many sounds can play at once. Any more are left out, because a game that
/// starts one each frame would otherwise only make noise.
const MOST_VOICES: usize = 32;

/// How often a second the speakers are given a sample.
const RATE: u32 = 48_000;

/// The samples of a file, for the left and the right.
pub struct Clip {
    rate: u32,
    made: Mutex<Made>,
    /// What they are still to be made of, until somebody begins with that.
    song: Mutex<Option<Arc<Song>>>,
}

/// The samples that there are by now.
struct Made {
    frames: Vec<[i16; 2]>,
    /// Whether there are no more to come.
    is_all: bool,
}

/// How many samples are made before they can be heard.
const PIECE: usize = 1024;

impl Clip {
    fn new(rate: u32, frames: Vec<[i16; 2]>) -> Clip {
        Clip { rate, made: Mutex::new(Made { frames, is_all: true }), song: Mutex::default() }
    }

    /// The samples of a `.sound`, which [`Clip::make`] makes.
    fn of(song: Arc<Song>) -> Clip {
        let made = Made { frames: Vec::new(), is_all: false };
        Clip { rate: RATE, made: Mutex::new(made), song: Mutex::new(Some(song)) }
    }

    /// Locked by the thread that makes them only while it adds some.
    fn made(&self) -> MutexGuard<'_, Made> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes on making the samples, if nobody has.
    fn take_on(&self) -> Option<Arc<Song>> {
        self.song.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// Makes the samples, which can be heard while more are made.
    fn make(&self, song: &Arc<Song>) {
        /// Whatever happens, nothing may wait for more for ever.
        struct Ends<'c>(&'c Clip);
        impl Drop for Ends<'_> {
            fn drop(&mut self) {
                self.0.made().is_all = true;
            }
        }

        let ends = Ends(self);
        let mut piece = Vec::with_capacity(PIECE * 2);
        synth::render_into(song, RATE, LONGEST, |some| {
            piece.extend(some.iter().map(|frame| frame.map(whole)));
            if piece.len() >= PIECE {
                self.made().frames.append(&mut piece);
            }
        });
        self.made().frames.append(&mut piece);
        drop(ends);
    }

    /// Sees that samples are being made that somebody wants to hear. Others may be before
    /// them, and one of those can take long.
    fn hurry(self: &Arc<Clip>) {
        if let Some(song) = self.take_on() {
            let (clip, own) = (self.clone(), song.clone());
            if thread::Builder::new().name("sound".into()).spawn(move || clip.make(&own)).is_err() {
                self.make(&song);
            }
        }
    }

    /// Reads a WAV, OGG, MP3, FLAC or whatever else Rune can decode.
    pub fn decode(bytes: &[u8]) -> Result<Clip, String> {
        let sound = rune_audio::decode(bytes).map_err(|why| why.to_string())?;
        let channels = usize::from(sound.channels()).max(1);
        let frames = sound.samples().chunks_exact(channels).map(|frame| match frame {
            [only] => [whole(*only); 2],
            [left, right, ..] => [whole(*left), whole(*right)],
            [] => [0; 2],
        });
        Ok(Clip::new(sound.sample_rate(), frames.collect()))
    }
}

fn whole(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

impl Made {
    /// Whether what is heard at a place is still to be made.
    fn is_behind(&self, place: f64) -> bool {
        !self.is_all && place as usize + 1 >= self.frames.len()
    }

    /// What is heard between two samples.
    fn at(&self, place: f64, is_looping: bool) -> [f32; 2] {
        let first = place as usize;
        let next = match first + 1 {
            next if next < self.frames.len() => next,
            _ if is_looping => 0,
            _ => first,
        };
        let share = (place - first as f64) as f32;
        let (from, to) = (self.frames[first], self.frames[next]);
        [0, 1].map(|side| {
            let (from, to) = (f32::from(from[side]), f32::from(to[side]));
            (from + (to - from) * share) / 32768.0
        })
    }
}

/// How many seconds a `.sound` can have at most.
const LONGEST: f32 = 60.0;

/// What is in a file.
#[derive(Clone)]
pub enum Heard {
    /// The samples of it.
    Clip(Arc<Clip>),
    /// The notes of it.
    Song(Arc<Song>),
}

impl Heard {
    /// Reads a file. What it is called says what is in it.
    fn read(path: &Path, bytes: &[u8]) -> Result<Heard, String> {
        if !file::is_one(&path.to_string_lossy()) {
            return Clip::decode(bytes).map(|clip| Heard::Clip(Arc::new(clip)));
        }
        let song = Arc::new(file::read(bytes)?);
        if path.extension().is_some_and(|it| it.eq_ignore_ascii_case("song")) {
            return Ok(Heard::Song(song));
        }
        Ok(Heard::Clip(Arc::new(Clip::of(song))))
    }
}

/// What a voice plays.
enum Playing {
    Clip(Arc<Clip>),
    Song(Box<Player>),
}

/// A sound that is playing.
struct Voice {
    id: u64,
    playing: Playing,
    /// The file it is from.
    path: Arc<Path>,
    /// The sample that is next.
    place: f64,
    is_looping: bool,
    is_paused: bool,
    is_stream: bool,
    volume: f32,
    /// How much of it is heard on each side.
    sides: [f32; 2],
    /// Goes from 0 to 1 and back.
    fade: f32,
    /// How much that changes with each sample.
    fading: f32,
    /// Whether it faded to nothing.
    is_over: bool,
}

impl Voice {
    /// Whether there is more of it to come.
    fn goes_on(&self) -> bool {
        self.is_looping
            || match &self.playing {
                Playing::Clip(clip) => {
                    let made = clip.made();
                    !made.is_all || self.place < made.frames.len() as f64
                }
                // It is over with its last echo.
                Playing::Song(player) => {
                    player.tick() < player.song().length().into() || player.is_loud()
                }
            }
    }

    /// Whether it is silent because its samples are still to be made.
    fn is_waiting(&self) -> bool {
        matches!(&self.playing, Playing::Clip(clip) if clip.made().is_behind(self.place))
    }

    fn song(&mut self) -> Option<&mut Player> {
        match &mut self.playing {
            Playing::Song(player) => Some(player),
            Playing::Clip(_) => None,
        }
    }
}

/// Everything that is playing.
struct Mixer {
    voices: Vec<Voice>,
    volume: f32,
    next: u64,
}

impl Mixer {
    fn start(&mut self, voice: Voice) -> Option<u64> {
        if self.voices.len() >= MOST_VOICES {
            return None;
        }
        self.next += 1;
        self.voices.push(Voice { id: self.next, ..voice });
        Some(self.next)
    }

    /// Ends sounds. A wave that is cut off is heard as a click, so they fade for a moment.
    fn end(&mut self, is: impl Fn(&Voice) -> bool) {
        self.voices.retain(|voice| !(is(voice) && (voice.is_paused || voice.is_waiting())));
        for voice in self.voices.iter_mut().filter(|voice| is(voice)) {
            voice.fading = -step(0.008);
            // It is in nobody's way any more.
            voice.is_stream = false;
        }
    }

    fn change(&mut self, id: Option<u64>, change: impl FnOnce(&mut Voice)) {
        if let Some(voice) = id.and_then(|id| self.voices.iter_mut().find(|voice| voice.id == id)) {
            change(voice);
        }
    }

    /// Fills a buffer with what comes next.
    fn mix(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        out.fill(0.0);
        let master = self.volume;
        for voice in self.voices.iter_mut().filter(|voice| !voice.is_paused) {
            if let Playing::Song(player) = &mut voice.playing {
                player.is_repeating = voice.is_looping;
            }
            let clip = match &voice.playing {
                Playing::Clip(clip) => Some(clip.clone()),
                Playing::Song(_) => None,
            };
            let made = clip.as_ref().map(|clip| (clip.made(), clip.rate));
            for frame in out.chunks_exact_mut(channels) {
                let volume = master * voice.volume * voice.fade;
                let [left, right] = match (&mut voice.playing, &made) {
                    (Playing::Song(player), _) => {
                        let mut one = [[0.0; 2]];
                        player.fill(&mut one);
                        one[0]
                    }
                    (Playing::Clip(_), Some((made, clip_rate))) => {
                        // It goes on from here once there is more.
                        if made.is_behind(voice.place) {
                            break;
                        }
                        let length = made.frames.len() as f64;
                        if voice.place >= length {
                            if !voice.is_looping || length == 0.0 {
                                break;
                            }
                            voice.place %= length;
                        }
                        let both = made.at(voice.place, voice.is_looping);
                        voice.place += f64::from(*clip_rate) / f64::from(rate);
                        both
                    }
                    (Playing::Clip(_), None) => break,
                };
                let (left, right) =
                    (left * volume * voice.sides[0], right * volume * voice.sides[1]);
                if let [first, second, ..] = frame {
                    *first += left;
                    *second += right;
                } else {
                    frame[0] += (left + right) / 2.0;
                }
                voice.fade = (voice.fade + voice.fading).clamp(0.0, 1.0);
                if voice.fading < 0.0 && voice.fade == 0.0 {
                    voice.is_over = true;
                    break;
                }
            }
        }
        out.iter_mut().for_each(|sample| *sample = sample.clamp(-1.0, 1.0));
        self.voices.retain(|voice| !voice.is_over && voice.goes_on());
    }
}

/// The mixer and the speakers.
pub struct Sound {
    mixer: Arc<Mutex<Mixer>>,
    output: RefCell<Option<AudioOutput>>,
    /// Why nothing is heard, if nothing is.
    trouble: RefCell<Option<String>>,
    is_silent: bool,
    clips: RefCell<HashMap<PathBuf, Rc<RefCell<Heard>>>>,
    /// The thread that makes the samples of each `.sound`, one after the other.
    maker: OnceCell<Sender<Arc<Clip>>>,
}

impl Sound {
    /// A mixer. The speakers are first asked for by the first sound, because many
    /// games have none.
    pub fn new(is_silent: bool) -> Sound {
        Sound {
            mixer: Arc::new(Mutex::new(Mixer { voices: Vec::new(), volume: 1.0, next: 0 })),
            output: RefCell::default(),
            trouble: RefCell::default(),
            is_silent,
            clips: RefCell::default(),
            maker: OnceCell::new(),
        }
    }

    /// Reads a file. The samples of a `.sound` are made meanwhile, so that no frame waits.
    fn read(&self, path: &Path, bytes: &[u8]) -> Result<Heard, String> {
        let heard = Heard::read(path, bytes)?;
        if let Heard::Clip(clip) = &heard
            && !clip.made().is_all
        {
            let maker = self.maker.get_or_init(|| {
                let (asks, asked) = channel::<Arc<Clip>>();
                // Without a thread, each is made when it is first played.
                _ = thread::Builder::new().name("sounds".into()).spawn(move || {
                    for clip in asked {
                        if let Some(song) = clip.take_on() {
                            clip.make(&song);
                        }
                    }
                });
                asks
            });
            _ = maker.send(clip.clone());
        }
        Ok(heard)
    }

    fn mixer(&self) -> MutexGuard<'_, Mixer> {
        // It has nothing that a panic could leave half done.
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(&self) {
        let mut output = self.output.borrow_mut();
        if output.is_some() {
            return;
        }
        let spec = || {
            let mixer = self.mixer.clone();
            AudioOutputSpec::new(SampleFormat::F32, RATE, 2)
                .app_name("Lumen")
                .stream_name("game")
                .target_latency(synth::AHEAD)
                .on_render(move |out, info| {
                    let channels = usize::from(info.channels()).max(1);
                    mixer.lock().unwrap_or_else(PoisonError::into_inner).mix(
                        out,
                        channels,
                        info.sample_rate(),
                    );
                    out.len() / channels
                })
        };
        let opened = if self.is_silent {
            AudioOutput::open_silent(spec())
        } else {
            AudioOutput::open(spec())
        };
        *output = match opened {
            Ok(output) => Some(output),
            Err(why) => {
                *self.trouble.borrow_mut() = Some(why.to_string());
                // A sound still takes as long as it does, so a game that waits for
                // the end of one goes on.
                AudioOutput::open_silent(spec()).ok()
            }
        };
        if let Some(output) = &*output {
            output.play();
        }
    }

    /// Why nothing is heard, which is only said once.
    pub fn trouble(&self) -> Option<String> {
        self.trouble.take()
    }

    /// How loud everything is, from 0 to 1.
    pub fn volume(&self) -> f64 {
        self.mixer().volume.into()
    }

    /// Changes how loud everything is.
    pub fn set_volume(&self, volume: f64) {
        self.mixer().volume = volume.clamp(0.0, 1.0) as f32;
    }

    /// Ends every sound.
    pub fn stop(&self) {
        self.mixer().end(|_| true);
    }

    /// Goes back to how a game finds it. Sounds are read again, as they may have changed.
    pub fn reset(&self) {
        self.stop();
        self.set_volume(1.0);
        self.clips.borrow_mut().clear();
    }

    /// Reads a file again if it is one of a sound, and answers whether it is. What is
    /// playing plays on as it was, and a song with what was changed.
    pub fn reread(&self, path: &Path) -> Result<bool, String> {
        let clips = self.clips.borrow();
        let mut known = clips.iter().filter(|(known, _)| assets::is_same(known, path)).peekable();
        if known.peek().is_none() {
            return Ok(false);
        }
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        let heard = self.read(path, &bytes)?;
        for (path, it) in known {
            if let Heard::Song(song) = &heard {
                // Music goes on where it is, with what was changed.
                for voice in self.mixer().voices.iter_mut().filter(|voice| *voice.path == **path) {
                    if let Some(player) = voice.song() {
                        player.change(song.clone());
                    }
                }
            }
            *it.borrow_mut() = heard.clone();
        }
        Ok(true)
    }

    /// Holds every sound, or lets it go on.
    pub fn pause(&self, is_paused: bool) {
        self.mixer().voices.iter_mut().for_each(|voice| voice.is_paused = is_paused);
    }
}

/// A sound that a game can play.
pub struct Source {
    path: String,
    /// Where the file is.
    file: Arc<Path>,
    /// What is in the file, for everything that plays it.
    heard: Rc<RefCell<Heard>>,
    is_stream: bool,
    is_looping: Cell<bool>,
    volume: Cell<f64>,
    sides: Cell<[f32; 2]>,
    voice: Cell<Option<u64>>,
    /// What the game changed about a song, which stays when it is played again.
    volumes: RefCell<Vec<f32>>,
    tempo: Cell<Option<f32>>,
    /// Where it begins when it is played.
    start: Cell<u32>,
}

impl Source {
    /// Plays it from its start, getting louder for some seconds.
    pub fn play(&self, sound: &Sound, seconds: f64) {
        sound.open();
        let mut mixer = sound.mixer();
        if self.is_stream {
            // Music replaces music.
            mixer.end(|voice| voice.is_stream);
        }
        let playing = match &*self.heard.borrow() {
            Heard::Clip(clip) => {
                clip.hurry();
                Playing::Clip(clip.clone())
            }
            Heard::Song(song) => {
                let mut player = Player::new(RATE, song.clone());
                player.tempo = self.tempo.get();
                for (volume, by) in player.volumes.iter_mut().zip(&*self.volumes.borrow()) {
                    *volume = *by;
                }
                player.go_to(self.start.take().into());
                player.play();
                Playing::Song(Box::new(player))
            }
        };
        let voice = Voice {
            id: 0,
            playing,
            path: self.file.clone(),
            place: 0.0,
            is_looping: self.is_looping.get(),
            is_paused: false,
            is_stream: self.is_stream,
            volume: self.volume.get() as f32,
            sides: self.sides.get(),
            fade: if seconds > 0.0 { 0.0 } else { 1.0 },
            fading: if seconds > 0.0 { step(seconds) } else { 0.0 },
            is_over: false,
        };
        if let Some(id) = mixer.start(voice) {
            self.voice.set(Some(id));
        }
    }

    /// Ends it.
    pub fn stop(&self, sound: &Sound) {
        let voice = self.voice.take();
        sound.mixer().end(|other| Some(other.id) == voice);
    }

    fn change(&self, sound: &Sound, change: impl FnOnce(&mut Voice)) {
        sound.mixer().change(self.voice.get(), change);
    }

    fn is(&self, sound: &Sound, is: impl Fn(&Voice) -> bool) -> bool {
        sound.mixer().voices.iter().any(|voice| Some(voice.id) == self.voice.get() && is(voice))
    }

    fn set_sides(&self, engine: &Engine, sides: [f32; 2]) {
        self.sides.set(sides);
        self.change(&engine.sound, |voice| voice.sides = sides);
    }

    /// The song in its file. Only that has tracks and a tempo.
    fn song(&self, call: &Call) -> Answer<Arc<Song>> {
        if let Heard::Song(song) = &*self.heard.borrow() {
            return Ok(song.clone());
        }
        let fault = call.fault(ghost_lang::fault::Kind::Type, "can only be used on a `.song`");
        Err(Box::new(fault.with_help("a song is made in the editor, and has tracks and notes")))
    }

    /// Which track an argument names.
    fn track(&self, call: &Call, index: usize) -> Answer<usize> {
        let song = self.song(call)?;
        let names: Vec<&str> = song.tracks.iter().map(|track| &*track.name).collect();
        call.one_of(index, &names)
    }

    fn change_song(&self, sound: &Sound, change: impl FnOnce(&mut Player)) {
        self.change(sound, |voice| {
            if let Some(player) = voice.song() {
                change(player);
            }
        });
    }

    /// Music has no place of its own, and there is only one of it.
    fn only_static<T>(&self, call: &Call) -> Answer<T> {
        let fault = call.fault(ghost_lang::fault::Kind::Type, "can't be used on a stream");
        Err(Box::new(fault.with_help(
            "load the sound with `new Source(path)` instead of `new Source(path, \"stream\")`",
        )))
    }
}

/// How much a fade changes with each sample.
fn step(seconds: f64) -> f32 {
    (1.0 / (seconds * f64::from(RATE)).max(1.0)) as f32
}

/// How much is heard on each side of something at an angle, in degrees from straight
/// ahead to the right, and a distance from 0 to 1.
fn from_place(angle: f64, distance: f64) -> [f32; 2] {
    let right = angle.to_radians().sin();
    let near = 1.0 - distance.clamp(0.0, 1.0);
    // What is at one side is still a little heard at the other.
    [near * (1.0 - right.max(0.0) * 0.9), near * (1.0 + right.min(0.0) * 0.9)]
        .map(|side| side as f32)
}

/// The class of sounds.
pub fn class(engine: &Rc<Engine>) -> Class<Source> {
    let class = Class::<Source>::new("Source", "a source").text(|source| {
        format!("Source: {} ({})", source.path, if source.is_stream { "stream" } else { "static" })
    });
    Bound::new(engine, class)
        .made_by(1..=2, |engine, call| {
            let path = assets::found(engine, call, 0, &folders::SOUNDS)?;
            let is_stream = match call.count() {
                2 => bind::choice(call, 1, &[("static", false), ("stream", true)], &[])?,
                // Nobody has to say of a song that it is music.
                _ => path.extension().is_some_and(|it| it.eq_ignore_ascii_case("song")),
            };
            let known = engine.sound.clips.borrow().get(&path).cloned();
            let heard = match known {
                Some(heard) => heard,
                None => {
                    let bytes = assets::read_from(call, 0, &path)?;
                    let heard = engine
                        .sound
                        .read(&path, &bytes)
                        .map_err(|why| assets::failure(call, 0, &path, &why))?;
                    let heard = Rc::new(RefCell::new(heard));
                    engine.sound.clips.borrow_mut().insert(path.clone(), heard.clone());
                    heard
                }
            };
            Ok(Source {
                path: call.string(0)?.to_owned(),
                file: path.into(),
                heard,
                is_stream,
                is_looping: Cell::new(false),
                volume: Cell::new(1.0),
                sides: Cell::new([1.0; 2]),
                voice: Cell::new(None),
                volumes: RefCell::default(),
                tempo: Cell::new(None),
                start: Cell::new(0),
            })
        })
        .method("play", 0, |engine, source, _| {
            source.play(&engine.sound, 0.0);
            Ok(())
        })
        .method("stop", 0, |engine, source, _| {
            source.stop(&engine.sound);
            Ok(())
        })
        .method("pause", 0, |engine, source, _| {
            source.change(&engine.sound, |voice| voice.is_paused = true);
            Ok(())
        })
        .method("resume", 0, |engine, source, _| {
            source.change(&engine.sound, |voice| voice.is_paused = false);
            Ok(())
        })
        .method("isPlaying", 0, |engine, source, _| {
            Ok(source.is(&engine.sound, |voice| !voice.is_paused))
        })
        .method("isPaused", 0, |engine, source, _| {
            Ok(source.is(&engine.sound, |voice| voice.is_paused))
        })
        .method("setLooping", 1, |engine, source, call| {
            let is_looping = call.boolean(0)?;
            source.is_looping.set(is_looping);
            source.change(&engine.sound, |voice| voice.is_looping = is_looping);
            Ok(())
        })
        .getter("isLooping", |source| source.is_looping.get())
        .method("setVolume", 1, |engine, source, call| {
            source.volume.set(call.number(0)?.clamp(0.0, 1.0));
            source.change(&engine.sound, |voice| voice.volume = source.volume.get() as f32);
            Ok(())
        })
        .getter("getVolume", |source| source.volume.get())
        .method("fadeIn", 1, |engine, source, call| {
            source.play(&engine.sound, call.number(0)?);
            Ok(())
        })
        .method("fadeOut", 1, |engine, source, call| {
            let seconds = call.number(0)?;
            source.change(&engine.sound, |voice| voice.fading = -step(seconds));
            Ok(())
        })
        .method("setPanning", 2, |engine, source, call| {
            if source.is_stream {
                return source.only_static(call);
            }
            let sides = call.numbers::<2>()?.map(|side| side.clamp(0.0, 1.0) as f32);
            source.set_sides(engine, sides);
            Ok(())
        })
        .method("setPosition", 2, |engine, source, call| {
            if source.is_stream {
                return source.only_static(call);
            }
            let [angle, distance] = call.numbers()?;
            source.set_sides(engine, from_place(angle, distance));
            Ok(())
        })
        .method("clearEffects", 0, |engine, source, _| {
            source.set_sides(engine, [1.0; 2]);
            Ok(())
        })
        .method("clone", 0, |_, source, call| {
            if source.is_stream {
                return source.only_static(call);
            }
            Ok(Value::object(Rc::new(Source {
                path: source.path.clone(),
                file: source.file.clone(),
                heard: source.heard.clone(),
                is_stream: false,
                is_looping: source.is_looping.clone(),
                volume: source.volume.clone(),
                sides: source.sides.clone(),
                voice: Cell::new(None),
                volumes: source.volumes.clone(),
                tempo: source.tempo.clone(),
                start: source.start.clone(),
            })))
        })
        .method("setTrackVolume", 2, |engine, source, call| {
            let (track, volume) = (source.track(call, 0)?, call.number(1)?.clamp(0.0, 1.0) as f32);
            {
                let mut volumes = source.volumes.borrow_mut();
                if volumes.len() <= track {
                    volumes.resize(track + 1, 1.0);
                }
                volumes[track] = volume;
            }
            source.change_song(&engine.sound, |player| {
                if let Some(it) = player.volumes.get_mut(track) {
                    *it = volume;
                }
            });
            Ok(())
        })
        .method("getTrackVolume", 1, |_, source, call| {
            let track = source.track(call, 0)?;
            Ok(f64::from(source.volumes.borrow().get(track).copied().unwrap_or(1.0)))
        })
        .method("setTempo", 1, |engine, source, call| {
            source.song(call)?;
            let tempo = call.number(0)?.clamp(20.0, 400.0) as f32;
            source.tempo.set(Some(tempo));
            source.change_song(&engine.sound, |player| player.tempo = Some(tempo));
            Ok(())
        })
        .method("getTempo", 0, |_, source, call| {
            let song = source.song(call)?;
            Ok(f64::from(source.tempo.get().unwrap_or(song.tempo)))
        })
        .method("goTo", 1, |engine, source, call| {
            source.song(call)?;
            let tick = (call.number(0)?.max(0.0) * f64::from(BEAT)).round() as u32;
            // The next one that is played begins there, if nothing plays now.
            source.start.set(tick);
            source.change_song(&engine.sound, |player| {
                source.start.set(0);
                player.go_to(tick.into());
            });
            Ok(())
        })
        .method("getBeat", 0, |engine, source, call| {
            source.song(call)?;
            let mut beat = f64::from(source.start.get()) / f64::from(BEAT);
            source.change_song(&engine.sound, |player| beat = player.tick() / f64::from(BEAT));
            Ok(beat)
        })
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(frames: Vec<[i16; 2]>, rate: u32) -> Voice {
        Voice {
            id: 0,
            playing: Playing::Clip(Arc::new(Clip::new(rate, frames))),
            path: Path::new("").into(),
            place: 0.0,
            is_looping: false,
            is_paused: false,
            is_stream: false,
            volume: 1.0,
            sides: [1.0; 2],
            fade: 1.0,
            fading: 0.0,
            is_over: false,
        }
    }

    fn mixer() -> Mixer {
        Mixer { voices: Vec::new(), volume: 1.0, next: 0 }
    }

    #[test]
    fn sounds_add_up_and_end() {
        let mut mixer = mixer();
        mixer.start(voice(vec![[8192, 0]; 2], 100));
        mixer.start(voice(vec![[8192, 16384]; 4], 100));
        let mut out = [9.0; 12];
        mixer.mix(&mut out, 2, 100);
        assert_eq!(out, [0.5, 0.5, 0.5, 0.5, 0.25, 0.5, 0.25, 0.5, 0.0, 0.0, 0.0, 0.0]);
        assert!(mixer.voices.is_empty());
    }

    /// A sound of the game that is timed, read but not made.
    fn unmade() -> (Arc<Song>, Arc<Clip>) {
        let bytes = include_bytes!("../../../examples/70_rts/resources/shot.sound");
        let song = Arc::new(file::read(bytes).unwrap());
        (song.clone(), Arc::new(Clip::of(song)))
    }

    #[test]
    fn what_is_still_being_made_is_waited_for() {
        let (song, clip) = unmade();
        let mut mixer = mixer();
        let id = mixer.start(Voice { playing: Playing::Clip(clip.clone()), ..voice(vec![], RATE) });
        let mut out = [9.0; 256];
        mixer.mix(&mut out, 2, RATE);
        assert!(out == [0.0; 256] && mixer.voices[0].place == 0.0);

        // What there is by now is heard at once, but for the last, which needs one after it.
        clip.made().frames = vec![[16384; 2]; 4];
        mixer.mix(&mut out, 2, RATE);
        assert_eq!(out[..8], [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0]);
        mixer.end(|voice| Some(voice.id) == id);
        assert!(mixer.voices.is_empty(), "what is silent needs no time to fade");

        // In the end it is what it would be if it were made at once.
        clip.made().frames.clear();
        clip.make(&song);
        let all: Vec<_> =
            synth::render(&song, RATE, LONGEST).into_iter().map(|it| it.map(whole)).collect();
        let made = clip.made();
        assert!(made.is_all && !all.is_empty() && made.frames == all);
    }

    #[test]
    fn a_sound_is_made_by_one_thread_only() {
        let (_, clip) = unmade();
        clip.hurry();
        assert!(clip.take_on().is_none());
        while !clip.made().is_all {
            thread::yield_now();
        }
        assert!(!clip.made().frames.is_empty());
    }

    #[test]
    fn a_loop_goes_on() {
        let mut mixer = mixer();
        mixer.start(Voice { is_looping: true, ..voice(vec![[16384; 2], [0; 2]], 100) });
        let mut out = [0.0; 10];
        mixer.mix(&mut out, 2, 100);
        assert_eq!(out, [0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5]);
        assert_eq!(mixer.voices.len(), 1);
    }

    #[test]
    fn a_sound_keeps_its_pitch() {
        let mut mixer = mixer();
        mixer.start(voice(vec![[0; 2], [16384; 2]], 50));
        let mut out = [0.0; 6];
        mixer.mix(&mut out, 2, 100);
        assert_eq!(out, [0.0, 0.0, 0.25, 0.25, 0.5, 0.5]);
    }

    #[test]
    fn what_is_ended_makes_no_click() {
        let mut mixer = mixer();
        let long = || Voice { is_looping: true, ..voice(vec![[16384; 2]; 100], RATE) };
        mixer.start(long());
        mixer.start(Voice { is_paused: true, ..long() });
        mixer.end(|_| true);
        assert_eq!(mixer.voices.len(), 1, "what is held isn't heard, and ends at once");
        let mut out = [0.0; 1000];
        mixer.mix(&mut out, 2, RATE);
        assert!(out[0] > 0.49 && out[999] == 0.0 && mixer.voices.is_empty());
        assert!(out.windows(3).all(|it| (it[0] - it[2]).abs() < 0.01));
    }

    #[test]
    fn a_fade_ends_what_it_fades() {
        let mut mixer = mixer();
        mixer.start(Voice { is_looping: true, fading: -0.5, ..voice(vec![[16384; 2]; 2], 100) });
        let mut out = [0.0; 8];
        mixer.mix(&mut out, 2, 100);
        assert_eq!(out, [0.5, 0.5, 0.25, 0.25, 0.0, 0.0, 0.0, 0.0]);
        assert!(mixer.voices.is_empty());
    }

    #[test]
    fn only_so_many_play_at_once() {
        let mut mixer = mixer();
        for _ in 0..MOST_VOICES {
            assert!(mixer.start(voice(vec![[1; 2]], 100)).is_some());
        }
        assert!(mixer.start(voice(vec![[1; 2]], 100)).is_none());
    }

    #[test]
    fn a_place_is_heard_from_its_side() {
        assert_eq!(from_place(0.0, 0.0), [1.0, 1.0]);
        let [left, right] = from_place(90.0, 0.0);
        assert!(left < right);
        let [left, right] = from_place(270.0, 0.0);
        assert!(left > right);
        assert_eq!(from_place(90.0, 1.0), [0.0, 0.0]);
    }
}
