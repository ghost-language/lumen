//! Sounds. A file is decoded once, and a mixer of Lumen's own adds up everything that
//! plays. Rune decodes the files and takes the sound to the speakers.

use crate::assets;
use crate::bind::{self, Bound};
use crate::engine::Engine;
use ghost_lang::host::{Answer, Call, Class, Value};
use rune_media_av::audio::{AudioOutput, AudioOutputSpec, SampleFormat};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many sounds can play at once. Any more are left out, because a game that
/// starts one each frame would otherwise only make noise.
const MOST_VOICES: usize = 32;

/// How often a second the speakers are given a sample.
const RATE: u32 = 48_000;

/// The samples of a file, for the left and the right.
pub struct Clip {
    rate: u32,
    frames: Vec<[i16; 2]>,
}

impl Clip {
    /// Reads a WAV, OGG, MP3, FLAC or whatever else Rune can decode.
    pub fn decode(bytes: &[u8]) -> Result<Clip, String> {
        let sound = rune_audio::decode(bytes).map_err(|why| why.to_string())?;
        let channels = usize::from(sound.channels()).max(1);
        let whole = |sample: f32| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        let frames = sound.samples().chunks_exact(channels).map(|frame| match frame {
            [only] => [whole(*only); 2],
            [left, right, ..] => [whole(*left), whole(*right)],
            [] => [0; 2],
        });
        Ok(Clip { rate: sound.sample_rate(), frames: frames.collect() })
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

/// A sound that is playing.
struct Voice {
    id: u64,
    clip: Arc<Clip>,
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
            let step = f64::from(voice.clip.rate) / f64::from(rate);
            let length = voice.clip.frames.len() as f64;
            for frame in out.chunks_exact_mut(channels) {
                if voice.place >= length {
                    if !voice.is_looping || length == 0.0 {
                        break;
                    }
                    voice.place %= length;
                }
                let volume = master * voice.volume * voice.fade;
                let [left, right] = voice.clip.at(voice.place, voice.is_looping);
                let (left, right) =
                    (left * volume * voice.sides[0], right * volume * voice.sides[1]);
                if let [first, second, ..] = frame {
                    *first += left;
                    *second += right;
                } else {
                    frame[0] += (left + right) / 2.0;
                }
                voice.place += step;
                voice.fade = (voice.fade + voice.fading).clamp(0.0, 1.0);
                if voice.fading < 0.0 && voice.fade == 0.0 {
                    voice.is_looping = false;
                    voice.place = length;
                }
            }
        }
        out.iter_mut().for_each(|sample| *sample = sample.clamp(-1.0, 1.0));
        self.voices
            .retain(|voice| voice.is_looping || voice.place < voice.clip.frames.len() as f64);
    }
}

/// The mixer and the speakers.
pub struct Sound {
    mixer: Arc<Mutex<Mixer>>,
    output: RefCell<Option<AudioOutput>>,
    /// Why nothing is heard, if nothing is.
    trouble: RefCell<Option<String>>,
    is_silent: bool,
    clips: RefCell<HashMap<PathBuf, Rc<RefCell<Arc<Clip>>>>>,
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
        }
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
        self.mixer().voices.clear();
    }

    /// Goes back to how a game finds it. Sounds are read again, as they may have changed.
    pub fn reset(&self) {
        self.stop();
        self.set_volume(1.0);
        self.clips.borrow_mut().clear();
    }

    /// Reads a file again if it is one of a sound, and answers whether it is. What is
    /// playing plays on as it was.
    pub fn reread(&self, path: &Path) -> Result<bool, String> {
        let clips = self.clips.borrow();
        let mut known = clips.iter().filter(|(known, _)| assets::is_same(known, path)).peekable();
        if known.peek().is_none() {
            return Ok(false);
        }
        let bytes = std::fs::read(path).map_err(|why| assets::reason(&why))?;
        let clip = Arc::new(Clip::decode(&bytes)?);
        known.for_each(|(_, it)| *it.borrow_mut() = clip.clone());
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
    /// What is in the file, for everything that plays it.
    clip: Rc<RefCell<Arc<Clip>>>,
    is_stream: bool,
    is_looping: Cell<bool>,
    volume: Cell<f64>,
    sides: Cell<[f32; 2]>,
    voice: Cell<Option<u64>>,
}

impl Source {
    /// Plays it from its start, getting louder for some seconds.
    pub fn play(&self, sound: &Sound, seconds: f64) {
        sound.open();
        let mut mixer = sound.mixer();
        if self.is_stream {
            // Music replaces music.
            mixer.voices.retain(|voice| !voice.is_stream);
        }
        let voice = Voice {
            id: 0,
            clip: self.clip.borrow().clone(),
            place: 0.0,
            is_looping: self.is_looping.get(),
            is_paused: false,
            is_stream: self.is_stream,
            volume: self.volume.get() as f32,
            sides: self.sides.get(),
            fade: if seconds > 0.0 { 0.0 } else { 1.0 },
            fading: if seconds > 0.0 { step(seconds) } else { 0.0 },
        };
        if let Some(id) = mixer.start(voice) {
            self.voice.set(Some(id));
        }
    }

    /// Ends it.
    pub fn stop(&self, sound: &Sound) {
        let voice = self.voice.take();
        sound.mixer().voices.retain(|other| Some(other.id) != voice);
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
            let is_stream = call.count() == 2
                && bind::choice(call, 1, &[("static", false), ("stream", true)], &[])?;
            let path = assets::path(engine, call, 0)?;
            let known = engine.sound.clips.borrow().get(&path).cloned();
            let clip = match known {
                Some(clip) => clip,
                None => {
                    let bytes = assets::read(engine, call, 0)?;
                    let clip = Clip::decode(&bytes)
                        .map_err(|why| assets::failure(call, 0, &path, &why))?;
                    let clip = Rc::new(RefCell::new(Arc::new(clip)));
                    engine.sound.clips.borrow_mut().insert(path, clip.clone());
                    clip
                }
            };
            Ok(Source {
                path: call.string(0)?.to_owned(),
                clip,
                is_stream,
                is_looping: Cell::new(false),
                volume: Cell::new(1.0),
                sides: Cell::new([1.0; 2]),
                voice: Cell::new(None),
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
                clip: source.clip.clone(),
                is_stream: false,
                is_looping: source.is_looping.clone(),
                volume: source.volume.clone(),
                sides: source.sides.clone(),
                voice: Cell::new(None),
            })))
        })
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(frames: Vec<[i16; 2]>, rate: u32) -> Voice {
        Voice {
            id: 0,
            clip: Arc::new(Clip { rate, frames }),
            place: 0.0,
            is_looping: false,
            is_paused: false,
            is_stream: false,
            volume: 1.0,
            sides: [1.0; 2],
            fade: 1.0,
            fading: 0.0,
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
