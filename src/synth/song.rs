//! A song: its tracks, what they play and when. A sound for a game is a short one.

use super::BEAT;
use super::effect::Kind;
use super::patch::{Patch, Spot};

/// Something that is played once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it begins, in ticks from the start of its pattern.
    pub at: u32,
    /// How long it is held, in ticks.
    pub length: u32,
    /// Which key: 60 is the C in the middle.
    pub key: u8,
    /// How hard it is struck, from 0 to 1.
    pub touch: f32,
    /// Whether it slides from the one before it.
    pub slides: bool,
    /// How often it is played, from 0 to 1.
    pub chance: f32,
    /// How many times it is struck in its length.
    pub times: u8,
}

impl Note {
    /// One as most are.
    pub fn new(at: u32, length: u32, key: u8) -> Note {
        Note { at, length, key, touch: 0.8, slides: false, chance: 1.0, times: 1 }
    }

    /// When it ends.
    pub fn end(&self) -> u32 {
        self.at + self.length
    }
}

/// What a curve turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// How loud the track is.
    Volume,
    /// How far left or right it is.
    Pan,
    /// A dial of the instrument.
    Dial(Spot),
    /// A dial of an effect, by the places of both.
    Effect(u8, u8),
}

/// A dial that is turned while a pattern plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// What it turns.
    pub turns: Place,
    /// When and how far, from 0 to 1, in the order of time.
    pub points: Vec<(u32, f32)>,
}

impl Curve {
    /// How far it is turned at a tick, which needn't be a whole one.
    pub fn at(&self, tick: f32) -> Option<f32> {
        let next = self.points.partition_point(|(at, _)| *at as f32 <= tick);
        let Some((from, first)) = next.checked_sub(1).map(|at| self.points[at]) else {
            return self.points.first().map(|(_, part)| *part);
        };
        let Some((to, second)) = self.points.get(next).copied() else { return Some(first) };
        let share = (tick - from as f32) / (to - from).max(1) as f32;
        Some(first + (second - first) * share)
    }
}

/// Some notes that belong together.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// What it is called.
    pub name: String,
    /// How long it is, in ticks.
    pub length: u32,
    /// Its notes, in the order of time.
    pub notes: Vec<Note>,
    /// What is turned while it plays.
    pub curves: Vec<Curve>,
}

impl Pattern {
    /// One without a note.
    pub fn new(name: impl Into<String>, length: u32) -> Pattern {
        Pattern { name: name.into(), length, notes: Vec::new(), curves: Vec::new() }
    }

    /// Puts the notes in the order they are played in.
    pub fn sort(&mut self) {
        self.notes.sort_by_key(|note| (note.at, note.key));
    }
}

/// A pattern at a place in the song. A longer one plays it again and again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    /// Which pattern of the track, by its place.
    pub pattern: usize,
    /// When it begins, in ticks.
    pub at: u32,
    /// How long it goes on, in ticks.
    pub length: u32,
}

impl Clip {
    /// When it ends.
    pub fn end(&self) -> u32 {
        self.at + self.length
    }
}

/// An effect, with what its dials are on.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// Which one.
    pub kind: Kind,
    /// Whether the sound goes through it.
    pub is_on: bool,
    /// What each of [`Kind::dials`] is on.
    pub values: Vec<f32>,
}

impl Effect {
    /// One that nobody has changed.
    pub fn new(kind: Kind) -> Effect {
        Effect { kind, is_on: true, values: kind.dials().iter().map(|dial| dial.start).collect() }
    }

    /// The same, with a dial on something else.
    #[must_use]
    pub fn with(mut self, key: &str, value: f32) -> Effect {
        self.set_key(key, value);
        self
    }

    /// Turns a dial.
    pub fn set(&mut self, dial: usize, value: f32) {
        if let (Some(kept), Some(dial)) = (self.values.get_mut(dial), self.kind.dials().get(dial)) {
            *kept = dial.keep(value);
        }
    }

    fn set_key(&mut self, key: &str, value: f32) {
        if let Some(at) = self.kind.dials().iter().position(|dial| dial.key == key) {
            self.set(at, value);
        }
    }
}

/// One key of a drum kit, which is an instrument of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    /// What it is called.
    pub name: String,
    /// Which key plays it.
    pub key: u8,
    /// Which key it sounds like.
    pub sounds: u8,
    /// Others with the same number stop it, as a closed hi-hat stops an open one. 0 is none.
    pub choke: u8,
    /// What it sounds like.
    pub patch: Patch,
}

/// What a track plays on.
#[derive(Clone, Debug, PartialEq)]
pub enum Instrument {
    /// The same sound for every key, higher and lower.
    Synth(Box<Patch>),
    /// Another sound for each key.
    Kit(Vec<Pad>),
}

impl Instrument {
    /// What a key plays: a pad's place, its instrument, and the key that it sounds like.
    pub fn plays(&self, key: u8) -> Option<(usize, &Patch, u8)> {
        match self {
            Instrument::Synth(patch) => Some((0, patch, key)),
            Instrument::Kit(pads) => pads
                .iter()
                .enumerate()
                .find(|(_, pad)| pad.key == key)
                .map(|(at, pad)| (at, &pad.patch, pad.sounds)),
        }
    }

    /// The sound at a place in it.
    pub fn patch(&self, pad: usize) -> Option<&Patch> {
        match self {
            Instrument::Synth(patch) => Some(patch),
            Instrument::Kit(pads) => pads.get(pad).map(|pad| &pad.patch),
        }
    }

    /// The same, to change it.
    pub fn patch_mut(&mut self, pad: usize) -> Option<&mut Patch> {
        match self {
            Instrument::Synth(patch) => Some(patch),
            Instrument::Kit(pads) => pads.get_mut(pad).map(|pad| &mut pad.patch),
        }
    }
}

/// One instrument and all that it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// What it is called.
    pub name: String,
    /// Which of the editor's colours it has.
    pub color: u8,
    /// How loud it is, in decibels.
    pub volume: f32,
    /// How far left or right it is, from -1 to 1.
    pub pan: f32,
    /// Whether it is left out.
    pub is_muted: bool,
    /// Whether only it is heard, and others that say so.
    pub is_alone: bool,
    /// What it is played on.
    pub instrument: Instrument,
    /// What is done to its sound, one after the other.
    pub effects: Vec<Effect>,
    /// What it can play.
    pub patterns: Vec<Pattern>,
    /// What it plays when.
    pub clips: Vec<Clip>,
}

impl Track {
    /// One with an instrument and nothing to play.
    pub fn new(name: impl Into<String>, instrument: Instrument) -> Track {
        Track {
            name: name.into(),
            color: 0,
            volume: 0.0,
            pan: 0.0,
            is_muted: false,
            is_alone: false,
            instrument,
            effects: Vec::new(),
            patterns: Vec::new(),
            clips: Vec::new(),
        }
    }

    /// What plays at a tick: a clip, its pattern, and where in the pattern that is.
    pub fn playing(&self, tick: u32) -> Option<(&Clip, &Pattern, u32)> {
        // One that is over another is the one that is heard.
        let clip = self.clips.iter().rev().find(|clip| (clip.at..clip.end()).contains(&tick))?;
        let pattern = self.patterns.get(clip.pattern).filter(|pattern| pattern.length > 0)?;
        Some((clip, pattern, (tick - clip.at) % pattern.length))
    }
}

/// A song, or a sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    /// Beats in a minute.
    pub tempo: f32,
    /// How many beats a bar has.
    pub bar: u32,
    /// How late every second sixteenth is, from 0 to 1.
    pub swing: f32,
    /// The key it is in, from 0 for C to 11 for B.
    pub root: u8,
    /// Which of [`SCALES`] it keeps to.
    pub scale: u8,
    /// The part that is played again and again, in ticks.
    pub repeats: Option<[u32; 2]>,
    /// Places with a name, in the order of time.
    pub marks: Vec<(u32, String)>,
    /// What is played, all at once.
    pub tracks: Vec<Track>,
    /// How loud everything is, in decibels.
    pub volume: f32,
    /// What is done to all of it.
    pub effects: Vec<Effect>,
}

/// Which keys belong together, counted from the root.
pub const SCALES: &[(&str, &[u8])] = &[
    ("Every key", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Harmonic minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("Lydian", &[0, 2, 4, 6, 7, 9, 11]),
    ("Mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("Major pentatonic", &[0, 2, 4, 7, 9]),
    ("Minor pentatonic", &[0, 3, 5, 7, 10]),
    ("Blues", &[0, 3, 5, 6, 7, 10]),
    ("Whole tone", &[0, 2, 4, 6, 8, 10]),
];

impl Default for Song {
    fn default() -> Song {
        Song {
            tempo: 120.0,
            bar: 4,
            swing: 0.0,
            root: 0,
            scale: 0,
            repeats: None,
            marks: Vec::new(),
            tracks: Vec::new(),
            volume: 0.0,
            effects: Vec::new(),
        }
    }
}

impl Song {
    /// How many ticks go by in a second.
    pub fn speed(&self) -> f64 {
        f64::from(self.tempo) / 60.0 * f64::from(BEAT)
    }

    /// When its last clip ends, in ticks.
    pub fn length(&self) -> u32 {
        let clips = self.tracks.iter().flat_map(|track| &track.clips);
        clips.map(Clip::end).max().unwrap_or(0)
    }

    /// Whether a track is heard.
    pub fn is_heard(&self, track: usize) -> bool {
        let is_any_alone = self.tracks.iter().any(|track| track.is_alone);
        self.tracks.get(track).is_some_and(|it| !it.is_muted && (it.is_alone || !is_any_alone))
    }

    /// Whether a key belongs to its scale.
    pub fn is_in_scale(&self, key: u8) -> bool {
        let place = (key + 12 - self.root % 12) % 12;
        SCALES.get(usize::from(self.scale)).is_none_or(|(_, keys)| keys.contains(&place))
    }

    /// Which files its instruments need, from its own folder.
    pub fn files(&self) -> Vec<&str> {
        let mut files: Vec<_> = self
            .tracks
            .iter()
            .flat_map(|track| match &track.instrument {
                Instrument::Synth(patch) => patch.files().collect::<Vec<_>>(),
                Instrument::Kit(pads) => pads.iter().flat_map(|pad| pad.patch.files()).collect(),
            })
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }
}
