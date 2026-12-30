//! The instruments and drums that come with the app. They are only places for the dials: one
//! that was taken is somebody's own, and nothing of it is looked up here again.

use lumen::synth::patch::{
    FILTER_AT, LOUDNESS_AT, MOTION_AT, SECOND_AT, SECTIONS, WAVE_AT, filter, loudness, motion, wave,
};
use lumen::synth::{Instrument, Pad, Patch};

/// An instrument that comes with the app.
pub struct Preset {
    pub group: &'static str,
    pub name: &'static str,
    pub make: fn() -> Patch,
}

/// The waves, as they are numbered.
pub const SINE: f32 = 0.0;
pub const TRIANGLE: f32 = 1.0;
pub const SAW: f32 = 2.0;
pub const SQUARE: f32 = 3.0;
pub const ORGAN: f32 = 4.0;
pub const NOISE: f32 = 5.0;
pub const CHIP: f32 = 6.0;

/// What the second wave does with the first one.
pub const ADD: f32 = 0.0;
pub const FM: f32 = 1.0;

/// What a filter lets through.
const BAND: f32 = 1.0;
pub const HIGH: f32 = 2.0;

/// What wobbles.
pub const PITCH: f32 = 0.0;
pub const FILTER: f32 = 2.0;
pub const SHAPE: f32 = 3.0;

fn set(patch: Patch, section: usize, dials: &[(usize, f32)]) -> Patch {
    dials.iter().fold(patch, |patch, (dial, value)| patch.with(section, *dial, *value))
}

/// An instrument of one wave: its shape, how loud it is, how high, and how far apart its voices.
pub fn first(kind: f32, [shape, level, tune, detune]: [f32; 4]) -> Patch {
    let dials = [
        (wave::KIND, kind),
        (wave::SHAPE, shape),
        (wave::LEVEL, level),
        (wave::TUNE, tune),
        (wave::DETUNE, detune),
    ];
    set(Patch::default(), WAVE_AT, &dials)
}

/// A second wave: what it does with the first one, how loud it is and how high.
pub fn second(patch: Patch, kind: f32, mix: f32, [level, tune]: [f32; 2]) -> Patch {
    let dials = [
        (wave::ON, 1.0),
        (wave::KIND, kind),
        (wave::MIX, mix),
        (wave::LEVEL, level),
        (wave::TUNE, tune),
    ];
    set(patch, SECOND_AT, &dials)
}

/// How long it takes to be there, how it falls, where it stays, and how it ends.
pub fn shape(patch: Patch, [attack, decay, sustain, release]: [f32; 4]) -> Patch {
    let dials = [
        (loudness::ATTACK, attack),
        (loudness::DECAY, decay),
        (loudness::SUSTAIN, sustain),
        (loudness::RELEASE, release),
    ];
    set(patch, LOUDNESS_AT, &dials)
}

/// A filter: where it is, how much stands out there, and from how far away it comes.
pub fn through(patch: Patch, kind: f32, [cutoff, peak, sweep, time]: [f32; 4]) -> Patch {
    let dials = [
        (filter::ON, 1.0),
        (filter::KIND, kind),
        (filter::CUTOFF, cutoff),
        (filter::PEAK, peak),
        (filter::SWEEP, sweep),
        (filter::TIME, time),
    ];
    set(patch, FILTER_AT, &dials)
}

/// How it moves: how far it slides and for how long, how far it wobbles and how fast.
pub fn moves(patch: Patch, moves: f32, [slide, time, wobble, speed]: [f32; 4]) -> Patch {
    let dials = [
        (motion::ON, 1.0),
        (motion::MOVES, moves),
        (motion::SLIDE, slide),
        (motion::TIME, time),
        (motion::WOBBLE, wobble),
        (motion::SPEED, speed),
    ];
    set(patch, MOTION_AT, &dials)
}

pub const PRESETS: &[Preset] = &[
    Preset { group: "Keys", name: "Soft Keys", make: soft_keys },
    Preset { group: "Keys", name: "Toy Piano", make: toy_piano },
    Preset { group: "Keys", name: "Organ", make: organ },
    Preset { group: "Keys", name: "Bells", make: bells },
    Preset { group: "Bass", name: "Round Bass", make: round_bass },
    Preset { group: "Bass", name: "Acid", make: acid },
    Preset { group: "Bass", name: "Growl", make: growl },
    Preset { group: "Bass", name: "Chip Bass", make: chip_bass },
    Preset { group: "Lead", name: "Hero", make: hero },
    Preset { group: "Lead", name: "Chip Lead", make: chip_lead },
    Preset { group: "Lead", name: "Whistle", make: whistle },
    Preset { group: "Pad", name: "Warm Pad", make: warm_pad },
    Preset { group: "Pad", name: "Strings", make: strings },
    Preset { group: "Pad", name: "Ice", make: ice },
    Preset { group: "Pluck", name: "Pluck", make: pluck },
    Preset { group: "Pluck", name: "Marimba", make: marimba },
    Preset { group: "Pluck", name: "Koto", make: koto },
];

/// One of them by its name.
pub fn preset(name: &str) -> Patch {
    PRESETS.iter().find(|it| it.name == name).map_or_else(Patch::default, |it| (it.make)())
}

fn soft_keys() -> Patch {
    let it = second(first(SINE, [0.0, 0.8, 0.0, 0.0]), SINE, FM, [0.32, 12.0]);
    shape(it, [0.003, 1.4, 0.25, 0.35])
}

fn toy_piano() -> Patch {
    let it = second(first(TRIANGLE, [0.0, 0.7, 0.0, 0.0]), SINE, ADD, [0.25, 24.0]);
    shape(it, [0.0, 0.6, 0.0, 0.3])
}

fn organ() -> Patch {
    let it = second(first(ORGAN, [0.4, 0.65, 0.0, 0.0]), SINE, ADD, [0.3, 12.0]);
    moves(shape(it, [0.005, 0.1, 0.9, 0.06]), PITCH, [0.0, 0.1, 0.1, 6.4])
}

fn bells() -> Patch {
    let it = second(first(SINE, [0.0, 0.8, 0.0, 0.0]), SINE, FM, [0.42, 19.0]);
    shape(it, [0.0, 2.6, 0.0, 1.8])
}

fn round_bass() -> Patch {
    let it = second(first(SQUARE, [0.0, 0.5, -12.0, 0.0]), SINE, ADD, [0.6, -12.0]);
    shape(through(it, 0.0, [380.0, 0.2, 0.3, 0.18]), [0.002, 0.5, 0.6, 0.08])
}

fn acid() -> Patch {
    let it = first(SAW, [0.0, 0.8, -12.0, 0.0]);
    shape(through(it, 0.0, [260.0, 0.78, 0.55, 0.22]), [0.001, 0.4, 0.55, 0.05])
}

fn growl() -> Patch {
    let it = second(first(SAW, [0.0, 0.7, -12.0, 0.5]), SINE, ADD, [0.5, -24.0]);
    let it = through(it, 0.0, [520.0, 0.35, 0.0, 0.1]);
    moves(shape(it, [0.01, 0.3, 0.9, 0.12]), FILTER, [0.0, 0.1, 0.4, 3.7])
}

fn chip_bass() -> Patch {
    shape(first(TRIANGLE, [0.0, 1.0, -12.0, 0.0]), [0.0, 0.1, 0.9, 0.02])
}

fn hero() -> Patch {
    let it = second(first(SAW, [0.0, 0.8, 0.0, 0.42]), SQUARE, ADD, [0.22, -12.0]);
    let it = through(it, 0.0, [5_200.0, 0.12, 0.0, 0.1]);
    moves(shape(it, [0.004, 0.4, 0.7, 0.25]), PITCH, [0.0, 0.05, 0.08, 5.6])
}

fn chip_lead() -> Patch {
    let it = shape(first(SQUARE, [0.5, 0.7, 0.0, 0.0]), [0.0, 0.12, 0.55, 0.04]);
    moves(it, PITCH, [0.0, 0.05, 0.11, 7.0])
}

fn whistle() -> Patch {
    let it = second(first(SINE, [0.0, 0.8, 0.0, 0.0]), NOISE, ADD, [0.05, 0.0]);
    moves(shape(it, [0.06, 0.2, 0.85, 0.15]), PITCH, [-2.0, 0.1, 0.14, 5.2])
}

fn warm_pad() -> Patch {
    let it = second(first(SAW, [0.0, 0.5, 0.0, 0.5]), TRIANGLE, ADD, [0.35, -12.0]);
    let it = through(it, 0.0, [900.0, 0.15, 0.0, 0.1]);
    moves(shape(it, [0.5, 1.0, 0.8, 1.2]), FILTER, [0.0, 0.1, 0.25, 0.2])
}

fn strings() -> Patch {
    let it = through(first(SAW, [0.0, 0.55, 0.0, 0.4]), 0.0, [3_200.0, 0.05, 0.0, 0.1]);
    moves(shape(it, [0.18, 0.6, 0.85, 0.5]), PITCH, [0.0, 0.1, 0.07, 4.8])
}

fn ice() -> Patch {
    let it = second(first(TRIANGLE, [0.0, 0.7, 0.0, 0.35]), SINE, ADD, [0.35, 19.0]);
    moves(shape(it, [0.25, 1.6, 0.35, 1.8]), SHAPE, [0.0, 0.1, 0.6, 3.1])
}

fn pluck() -> Patch {
    let it = through(first(SAW, [0.0, 0.8, 0.0, 0.35]), 0.0, [420.0, 0.28, 0.6, 0.14]);
    shape(it, [0.0, 0.55, 0.0, 0.3])
}

fn marimba() -> Patch {
    let it = second(first(SINE, [0.0, 0.85, 0.0, 0.0]), SINE, FM, [0.2, 28.0]);
    shape(it, [0.0, 0.42, 0.0, 0.2])
}

fn koto() -> Patch {
    let it = through(first(SAW, [0.0, 0.7, 0.0, 0.0]), 0.0, [1_100.0, 0.45, 0.35, 0.3]);
    moves(shape(it, [0.0, 0.9, 0.0, 0.5]), PITCH, [1.0, 0.03, 0.0, 6.0])
}

// Drums.

fn drum(name: &str, key: u8, sounds: u8, choke: u8, patch: Patch) -> Pad {
    Pad { name: name.to_owned(), key, sounds, choke, patch }
}

/// A drum with a pitch that falls: a kick or a tom.
fn skin(kind: f32, sweep: f32, time: f32, decay: f32, level: f32) -> Patch {
    let it = shape(first(kind, [0.0, level, 0.0, 0.0]), [0.0, decay, 0.0, decay * 0.5]);
    moves(it, PITCH, [sweep, time, 0.0, 6.0])
}

/// Something that hisses: a cymbal or a shaker.
fn hiss(cutoff: f32, decay: f32, level: f32) -> Patch {
    let it = through(first(NOISE, [0.0, level, 0.0, 0.0]), HIGH, [cutoff, 0.2, 0.0, 0.1]);
    shape(it, [0.0, decay, 0.0, decay * 0.5])
}

/// A drum with something that rattles under it.
fn snare(body: f32, cutoff: f32, decay: f32, level: f32) -> Patch {
    let it = second(first(TRIANGLE, [0.0, body, 0.0, 0.0]), NOISE, ADD, [level, 36.0]);
    let it = through(it, 0.0, [cutoff, 0.1, 0.0, 0.1]);
    moves(shape(it, [0.0, decay, 0.0, decay * 0.6]), PITCH, [14.0, 0.03, 0.0, 6.0])
}

fn bell(tune: f32, decay: f32) -> Patch {
    let it = second(first(SQUARE, [0.0, 0.3, 0.0, 0.0]), SQUARE, ADD, [0.3, tune]);
    shape(through(it, BAND, [2_600.0, 0.3, 0.0, 0.1]), [0.0, decay, 0.0, decay * 0.5])
}

/// A name, and what makes its drums.
type Drums = (&'static str, fn() -> Vec<Pad>);

/// The drums that come with the app, by their names.
pub const KITS: &[Drums] =
    &[("Little Machine", little_machine), ("Chip Drums", chip_drums), ("Deep Room", deep_room)];

fn little_machine() -> Vec<Pad> {
    vec![
        drum("Kick", 36, 33, 0, skin(SINE, 26.0, 0.045, 0.42, 1.0)),
        drum("Snare", 38, 55, 0, snare(0.45, 9_000.0, 0.17, 0.5)),
        drum("Clap", 39, 60, 0, snare(0.0, 3_200.0, 0.13, 0.75)),
        drum("Closed Hat", 42, 100, 1, hiss(8_200.0, 0.045, 0.4)),
        drum("Open Hat", 46, 100, 1, hiss(7_400.0, 0.28, 0.32)),
        drum("Low Tom", 41, 43, 0, skin(SINE, 9.0, 0.07, 0.34, 0.8)),
        drum("High Tom", 45, 50, 0, skin(SINE, 9.0, 0.06, 0.26, 0.75)),
        drum("Cowbell", 56, 73, 0, bell(7.0, 0.22)),
    ]
}

fn chip_drums() -> Vec<Pad> {
    let chip = |shape_of: f32, decay: f32, level: f32| {
        shape(first(CHIP, [shape_of, level, 0.0, 0.0]), [0.0, decay, 0.0, 0.02])
    };
    vec![
        drum("Kick", 36, 36, 0, skin(TRIANGLE, 30.0, 0.05, 0.2, 1.0)),
        drum("Snare", 38, 88, 0, chip(0.0, 0.14, 0.5)),
        drum("Hat", 42, 108, 1, chip(0.0, 0.03, 0.3)),
        drum("Open Hat", 46, 108, 1, chip(0.0, 0.16, 0.25)),
        drum("Zap", 49, 70, 0, skin(SQUARE, 36.0, 0.12, 0.16, 0.35)),
        drum("Rattle", 51, 84, 0, chip(1.0, 0.2, 0.35)),
    ]
}

fn deep_room() -> Vec<Pad> {
    vec![
        drum("Kick", 36, 31, 0, skin(SINE, 32.0, 0.035, 0.6, 1.0)),
        drum("Rim", 37, 78, 0, skin(TRIANGLE, 6.0, 0.01, 0.05, 0.7)),
        drum("Snare", 38, 52, 0, snare(0.3, 5_200.0, 0.24, 0.55)),
        drum("Hat", 42, 100, 1, hiss(9_600.0, 0.03, 0.4)),
        drum("Shaker", 44, 100, 0, hiss(6_200.0, 0.08, 0.2)),
        drum("Open Hat", 46, 100, 1, hiss(6_800.0, 0.4, 0.25)),
        drum("Wood", 60, 76, 0, skin(SINE, 4.0, 0.01, 0.09, 0.7)),
    ]
}

/// The drums of this name.
pub fn kit(name: &str) -> Instrument {
    let make = KITS.iter().find(|it| it.0 == name).map_or(KITS[0].1, |it| it.1);
    Instrument::Kit(make())
}

/// Another place for each knob of an instrument that does something, near where it is. `far` is
/// how far they may go, as a part of their whole way.
pub fn moved_a_little(patch: &Patch, far: f32, chance: &mut lumen::synth::Chance) -> Patch {
    let mut new = patch.clone();
    for (section, about) in SECTIONS.iter().enumerate().filter(|it| patch.is_on(it.0)) {
        for (at, dial) in about.dials.iter().enumerate().filter(|it| !it.1.is_stepped()) {
            let part = dial.part(patch.get(section, at)) + chance.side() * far;
            new.set(section, at, dial.at(part));
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen::synth::{Note, Pattern, Player, Song, Track};
    use std::sync::Arc;

    /// How loud an instrument is when one of its keys is struck.
    fn loud(instrument: Instrument, key: u8) -> f32 {
        let mut track = Track::new("", instrument);
        let mut pattern = Pattern::new("", 384);
        pattern.notes.push(Note::new(0, 96, key));
        track.patterns.push(pattern);
        track.clips.push(lumen::synth::Clip { pattern: 0, at: 0, length: 384 });
        let song = Arc::new(Song { tracks: vec![track], ..Song::default() });
        let mut player = Player::new(48_000, song);
        player.play();
        let mut both = vec![[0.0; 2]; 24_000];
        player.fill(&mut both);
        both.iter().flatten().fold(0.0, |most, it| it.abs().max(most))
    }

    #[test]
    fn all_of_them_are_heard_and_none_is_too_loud() {
        let mut wrong = Vec::new();
        for preset in PRESETS {
            let loud = loud(Instrument::Synth(Box::new((preset.make)())), 60);
            if !(0.1..0.9).contains(&loud) {
                wrong.push(format!("{} is {loud}", preset.name));
            }
        }
        for (name, make) in KITS {
            for pad in make() {
                let loud = loud(kit(name), pad.key);
                if !(0.03..0.9).contains(&loud) {
                    wrong.push(format!("{} of {name} is {loud}", pad.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_little_is_not_much() {
        let patch = preset("Acid");
        let mut chance = lumen::synth::Chance::new(3);
        let other = moved_a_little(&patch, 0.05, &mut chance);
        assert_ne!(other, patch);
        assert_eq!(other.section(SECOND_AT), patch.section(SECOND_AT), "it is off");
        for (section, about) in SECTIONS.iter().enumerate() {
            for (at, dial) in about.dials.iter().enumerate() {
                let far = dial.part(patch.get(section, at)) - dial.part(other.get(section, at));
                assert!(far.abs() < 0.06, "{} of {} went {far}", dial.key, about.key);
            }
        }
    }
}
