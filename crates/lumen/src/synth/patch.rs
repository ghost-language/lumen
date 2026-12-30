//! An instrument: two waves, a filter, how loud it is while a key is held, and how it moves.
//! Each of these has four knobs and a word or two.

use super::dial::{Dial, Unit};

/// The waves there are.
pub const WAVES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Organ", "Noise", "Chip noise"];

/// Dials that belong together.
#[derive(Debug)]
pub struct Section {
    /// What it is called in a file.
    pub key: &'static str,
    /// What it is called on the screen.
    pub name: &'static str,
    /// What it does, in a sentence.
    pub does: &'static str,
    /// What is in it: four knobs and some words.
    pub dials: &'static [Dial],
}

const fn part(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 1.0], Unit::Percent, does)
}

const fn time(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 8.0], Unit::Seconds, does).bent(4.0)
}

/// The dials of a wave, by their place in its section. Only the second one has the last two.
pub mod wave {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const KIND: usize = 0;
    pub const SHAPE: usize = 1;
    pub const LEVEL: usize = 2;
    pub const TUNE: usize = 3;
    pub const DETUNE: usize = 4;
    pub const ON: usize = 5;
    pub const MIX: usize = 6;
}

const KIND: Dial = Dial::choice("type", "Wave", WAVES, "The waveform.");
const SHAPE: Dial = part("shape", "Shape", 0.0, "Changes the waveform, such as a pulse's width.");
const TUNE: Dial =
    Dial::new("tune", "Tune", [-36.0, 0.0, 36.0], Unit::Keys, "The pitch offset, in semitones.");
const DETUNE: Dial = part("detune", "Detune", 0.0, "Layers detuned copies for a wider sound.");

const WAVE: &[Dial] = &[KIND, SHAPE, part("level", "Level", 0.8, "The volume."), TUNE, DETUNE];

const SECOND: &[Dial] = &[
    KIND,
    SHAPE,
    part("level", "Level", 0.5, "The volume, or the modulation depth for FM and Ring."),
    TUNE,
    DETUNE,
    Dial::switch("on", "On", false, "Turns the second wave on or off."),
    Dial::choice("mix", "Mix", &["Add", "FM", "Ring"], "How the two waves are combined."),
];

/// The dials of the filter.
pub mod filter {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const KIND: usize = 0;
    pub const CUTOFF: usize = 1;
    pub const PEAK: usize = 2;
    pub const SWEEP: usize = 3;
    pub const TIME: usize = 4;
    pub const ON: usize = 5;
}

/// What a filter lets through.
pub const FILTERS: &[&str] = &["Low", "Band", "High"];

const FILTER: &[Dial] = &[
    Dial::choice("type", "Type", FILTERS, "The frequencies that pass through the filter."),
    Dial::new("cutoff", "Cutoff", [20.0, 2_000.0, 20_000.0], Unit::Hertz, "The cutoff frequency.")
        .bent(4.0),
    part("resonance", "Resonance", 0.2, "Boosts frequencies around the cutoff."),
    Dial::new(
        "sweep",
        "Sweep",
        [-1.0, 0.0, 1.0],
        Unit::Percent,
        "How far the cutoff starts from its value.",
    ),
    time("time", "Time", 0.3, "How long the sweep takes."),
    Dial::switch("on", "On", false, "Turns the filter on or off."),
];

/// The dials of how loud it is.
pub mod loudness {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const ATTACK: usize = 0;
    pub const DECAY: usize = 1;
    pub const SUSTAIN: usize = 2;
    pub const RELEASE: usize = 3;
}

const LOUDNESS: &[Dial] = &[
    time("attack", "Attack", 0.0, "The time to reach full volume."),
    time("decay", "Decay", 0.3, "The time to fall to the sustain level."),
    part("sustain", "Sustain", 0.7, "The level while the note is held."),
    time("release", "Release", 0.1, "The time to fade out after the note ends."),
];

/// The dials of how it moves.
pub mod motion {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const MOVES: usize = 0;
    pub const SLIDE: usize = 1;
    pub const TIME: usize = 2;
    pub const WOBBLE: usize = 3;
    pub const SPEED: usize = 4;
    pub const ON: usize = 5;
}

/// What can wobble.
pub const MOVES: &[&str] = &["Pitch", "Volume", "Filter", "Shape"];

const MOTION: &[Dial] = &[
    Dial::choice("target", "Target", MOVES, "What is modulated."),
    Dial::new(
        "slide",
        "Slide",
        [-60.0, 0.0, 60.0],
        Unit::Keys,
        "How far from its pitch a note starts, in semitones.",
    ),
    time("time", "Time", 0.1, "How long the slide takes."),
    part("depth", "Depth", 0.0, "The amount of modulation."),
    Dial::new("rate", "Rate", [0.2, 6.0, 40.0], Unit::Hertz, "The speed of the modulation.")
        .bent(2.0),
    Dial::switch("on", "On", false, "Turns modulation on or off."),
];

/// The section of the first wave.
pub const WAVE_AT: usize = 0;
/// The section of the second one.
pub const SECOND_AT: usize = 1;
/// The section of how loud it is.
pub const LOUDNESS_AT: usize = 2;
/// The section of the filter.
pub const FILTER_AT: usize = 3;
/// The section of how it moves.
pub const MOTION_AT: usize = 4;

/// Everything an instrument has.
pub const SECTIONS: [Section; 5] = [
    Section { key: "wave", name: "Wave", does: "The main waveform.", dials: WAVE },
    Section {
        key: "wave2",
        name: "Wave 2",
        does: "A second waveform, layered with the first or modulating it.",
        dials: SECOND,
    },
    Section {
        key: "envelope",
        name: "Envelope",
        does: "The volume of a note over time.",
        dials: LOUDNESS,
    },
    Section {
        key: "filter",
        name: "Filter",
        does: "Removes high or low frequencies.",
        dials: FILTER,
    },
    Section {
        key: "modulation",
        name: "Modulation",
        does: "Pitch slide and vibrato.",
        dials: MOTION,
    },
];

const OFFSETS: [usize; SECTIONS.len() + 1] = {
    let mut offsets = [0; SECTIONS.len() + 1];
    let mut at = 0;
    while at < SECTIONS.len() {
        offsets[at + 1] = offsets[at] + SECTIONS[at].dials.len();
        at += 1;
    }
    offsets
};

/// How many dials there are in all.
pub const COUNT: usize = OFFSETS[SECTIONS.len()];

/// An instrument.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    /// What each dial is on, one section after the other.
    pub values: [f32; COUNT],
}

impl Default for Patch {
    fn default() -> Patch {
        let mut dials = SECTIONS.iter().flat_map(|section| section.dials);
        Patch { values: [(); COUNT].map(|()| dials.next().map_or(0.0, |dial| dial.start)) }
    }
}

impl Patch {
    /// What a dial is on, by its section and its place in there.
    pub fn get(&self, section: usize, dial: usize) -> f32 {
        self.values[OFFSETS[section] + dial]
    }

    /// Turns a dial.
    pub fn set(&mut self, section: usize, dial: usize, value: f32) {
        self.values[OFFSETS[section] + dial] = SECTIONS[section].dials[dial].keep(value);
    }

    /// The same, with a dial on something else. For instruments that are written down.
    #[must_use]
    pub fn with(mut self, section: usize, dial: usize, value: f32) -> Patch {
        self.set(section, dial, value);
        self
    }

    /// What is in a section.
    pub fn section(&self, section: usize) -> &[f32] {
        &self.values[OFFSETS[section]..OFFSETS[section + 1]]
    }

    /// Whether a section does anything. The first wave and the loudness always do.
    pub fn is_on(&self, section: usize) -> bool {
        let switch = Patch::switch(section);
        switch.is_none_or(|switch| self.get(section, switch) >= 0.5)
    }

    /// Which dial of a section turns it on and off, if it can be off.
    pub fn switch(section: usize) -> Option<usize> {
        SECTIONS[section].dials.iter().position(|dial| dial.unit == Unit::Switch)
    }
}

/// How many keys away from its place a note is, `seconds` after it was struck, from the dials
/// of [`motion`]. This is what is drawn, too.
pub fn slid(dials: &[f32], seconds: f32) -> f32 {
    let (slide, time) = (dials[motion::SLIDE], dials[motion::TIME]);
    if seconds < time { slide * (1.0 - seconds / time).powi(2) } else { 0.0 }
}

/// How far it wobbles then, from -1 to 1.
pub fn wobbles(dials: &[f32], seconds: f32) -> f32 {
    let turns = (seconds * dials[motion::SPEED]).fract();
    (turns * std::f32::consts::TAU).sin() * dials[motion::WOBBLE]
}

/// Where the cutoff is then, from the dials of [`filter`], without what wobbles.
pub fn swept(dials: &[f32], seconds: f32) -> f32 {
    let (sweep, time) = (dials[filter::SWEEP], dials[filter::TIME]);
    let left = if seconds < time { (1.0 - seconds / time).powi(2) } else { 0.0 };
    (dials[filter::CUTOFF] * (sweep * left * 7.0).exp2()).clamp(20.0, 20_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::Kind;

    #[test]
    fn every_section_has_four_knobs() {
        for section in &SECTIONS {
            let knobs = section.dials.iter().filter(|dial| !dial.is_word()).count();
            assert_eq!(knobs, 4, "{}", section.name);
            for dial in section.dials {
                assert_eq!(dial.keep(dial.start), dial.start, "{} can't begin there", dial.key);
                assert!(dial.does.ends_with('.'), "{} says nothing", dial.key);
            }
        }
    }

    #[test]
    fn a_file_calls_everything_what_the_screen_does() {
        let short = |name: &str| Dial::key_of(name).replace('-', "");
        for section in &SECTIONS {
            assert_eq!(section.key, short(section.name));
        }
        let patch = SECTIONS.iter().map(|section| section.dials);
        for dial in patch.chain(Kind::ALL.map(Kind::dials)).flatten() {
            // The word that says which wave it is has the name of its section on the screen.
            let name = if dial.name == "Wave" { "Type" } else { dial.name };
            assert_eq!(dial.key, short(name));
        }
    }

    #[test]
    fn dials_are_where_they_should_be() {
        let mut patch = Patch::default();
        assert_eq!(patch.get(LOUDNESS_AT, loudness::SUSTAIN), 0.7);
        assert_eq!(SECTIONS.iter().position(|it| it.key == "modulation"), Some(MOTION_AT));
        let on: Vec<_> = (0..SECTIONS.len()).map(|at| patch.is_on(at)).collect();
        assert_eq!(on, [true, false, true, false, false]);
        patch.set(FILTER_AT, filter::ON, 1.0);
        patch.set(FILTER_AT, filter::PEAK, 9.0);
        assert!(patch.is_on(FILTER_AT) && patch.get(FILTER_AT, filter::PEAK) == 1.0);
    }

    #[test]
    fn what_moves_ends_where_it_belongs() {
        let moves = [0.0, 12.0, 0.2, 0.5, 1.0, 1.0];
        assert_eq!((slid(&moves, 0.0), slid(&moves, 0.1), slid(&moves, 0.2)), (12.0, 3.0, 0.0));
        assert!((wobbles(&moves, 0.25) - 0.5).abs() < 0.001);
        let filter = [0.0, 100.0, 0.2, 1.0, 0.5, 1.0];
        assert_eq!((swept(&filter, 0.0), swept(&filter, 0.5)), (12_800.0, 100.0));
    }
}
