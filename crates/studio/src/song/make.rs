//! Makes sounds for games from nothing: each press of a button is another one of its kind.

use lumen::synth::{
    BAR, Chance, Clip, Effect, Instrument, Kind, Note, Patch, Pattern, Song, Track,
};

use super::presets::{
    ADD, CHIP, FILTER, FM, HIGH, NOISE, PITCH, SAW, SINE, SQUARE, TRIANGLE, first, kit,
    moved_a_little, moves, preset, second, shape, through,
};

/// How many ticks a sound has. At its tempo that are two seconds.
pub const LENGTH: u32 = 384;

/// A kind of sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Coin,
    Jump,
    Laser,
    Explosion,
    PowerUp,
    Hit,
    Blip,
    Splash,
}

impl Sort {
    pub const ALL: [Sort; 8] = [
        Sort::Coin,
        Sort::Jump,
        Sort::Laser,
        Sort::Explosion,
        Sort::PowerUp,
        Sort::Hit,
        Sort::Blip,
        Sort::Splash,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sort::Coin => "Coin",
            Sort::Jump => "Jump",
            Sort::Laser => "Laser",
            Sort::Explosion => "Explosion",
            Sort::PowerUp => "Power-Up",
            Sort::Hit => "Hit",
            Sort::Blip => "Blip",
            Sort::Splash => "Splash",
        }
    }
}

/// A song with one instrument that plays these notes.
pub fn sound(patch: Patch, notes: Vec<Note>, effects: &[Effect]) -> Song {
    let mut track = Track::new("Sound", Instrument::Synth(Box::new(patch)));
    let mut pattern = Pattern::new("", LENGTH);
    pattern.notes = notes;
    pattern.sort();
    track.patterns.push(pattern);
    track.clips.push(Clip { pattern: 0, at: 0, length: LENGTH });
    for effect in effects {
        track.effects[effect.kind as usize] = *effect;
    }
    Song { tracks: vec![track], ..Song::default() }
}

/// An effect that is on, with some of its dials on something else.
pub fn with(kind: Kind, dials: &[(&str, f32)]) -> Effect {
    let mut effect = Effect { is_on: true, ..Effect::new(kind) };
    for (key, value) in dials {
        let at = kind.dials().iter().position(|it| it.key == *key);
        effect.set(at.expect("the effect has this dial"), *value);
    }
    effect
}

/// What a new song begins with: four tracks, with a bar of each to write in, which is played
/// again and again.
pub fn band() -> Song {
    let synth = |name: &str| Instrument::Synth(Box::new(preset(name)));
    let tracks = [
        ("Drums", kit("Little Machine"), -4.0),
        ("Bass", synth("Round Bass"), -6.0),
        ("Chords", synth("Warm Pad"), -12.0),
        ("Lead", synth("Pluck"), -9.0),
    ];
    let track = |(at, (name, instrument, volume)): (usize, (&str, Instrument, f32))| {
        let mut track = Track::new(name, instrument);
        (track.color, track.volume) = ([3, 0, 1, 5][at], volume);
        track.patterns.push(Pattern::new("", BAR));
        track.clips.push(Clip { pattern: 0, at: 0, length: BAR * 4 });
        track
    };
    let tracks = tracks.into_iter().enumerate().map(track).collect();
    // In C major, so that the keys that don't belong are seen to be others.
    Song { tracks, scale: 1, ..Song::default() }
}

fn sound_of(wave: f32, shape_of: f32, loudness: [f32; 4]) -> Patch {
    shape(first(wave, [shape_of, 0.8, 0.0, 0.0]), loudness)
}

/// A number from here to there.
fn within(chance: &mut Chance, from: f32, to: f32) -> f32 {
    from + (to - from) * chance.part()
}

fn one_of<T: Copy>(chance: &mut Chance, those: &[T]) -> T {
    those[((chance.part() * those.len() as f32) as usize).min(those.len() - 1)]
}

/// Another sound of a kind. The same seed always gives the same one.
pub fn make(sort: Sort, seed: u32) -> Song {
    let chance = &mut Chance::new(seed.wrapping_mul(2_654_435_761).max(1));
    match sort {
        Sort::Coin => {
            let wave = one_of(chance, &[SQUARE, SQUARE, SINE, TRIANGLE]);
            let decay = within(chance, 0.25, 0.6);
            let patch = sound_of(wave, 0.0, [0.0, decay, 0.0, decay]);
            let key = within(chance, 76.0, 90.0) as u8;
            let up = one_of(chance, &[4, 5, 7, 12]);
            let first = one_of(chance, &[12, 15, 18]);
            let notes = vec![Note::new(0, first, key), Note::new(first, 96, key + up)];
            let echo = with(Kind::Echo, &[("mix", 0.2), ("time", 1.0)]);
            let effects = if chance.part() < 0.5 { &[echo][..] } else { &[] };
            sound(patch, notes, effects)
        }
        Sort::Jump => {
            let wave = one_of(chance, &[SQUARE, SQUARE, TRIANGLE, SINE]);
            let time = within(chance, 0.14, 0.3);
            let sweep = -within(chance, 10.0, 26.0);
            let patch = sound_of(wave, within(chance, 0.0, 0.6), [0.0, time * 1.6, 0.0, 0.05]);
            let patch = moves(patch, PITCH, [sweep, time, 0.0, 6.0]);
            sound(patch, vec![Note::new(0, 72, within(chance, 62.0, 78.0) as u8)], &[])
        }
        Sort::Laser => {
            let wave = one_of(chance, &[SAW, SQUARE, SINE]);
            let time = within(chance, 0.08, 0.22);
            let patch = sound_of(wave, 0.0, [0.0, time * 2.0, 0.0, 0.05]);
            let patch = moves(patch, PITCH, [within(chance, 24.0, 50.0), time, 0.0, 6.0]);
            let patch = if chance.part() < 0.4 {
                second(patch, SINE, FM, [0.5, within(chance, 5.0, 24.0)])
            } else {
                patch
            };
            let key = within(chance, 48.0, 66.0) as u8;
            let echo = with(Kind::Echo, &[("mix", 0.25), ("time", 0.0)]);
            let effects = if chance.part() < 0.4 { &[echo][..] } else { &[] };
            sound(patch, vec![Note::new(0, 72, key)], effects)
        }
        Sort::Explosion => {
            let long = within(chance, 0.6, 1.5);
            let wave = one_of(chance, &[NOISE, NOISE, CHIP]);
            let patch = sound_of(wave, 0.0, [0.0, long, 0.0, 0.2]);
            let patch = second(patch, SINE, ADD, [0.6, -12.0]);
            let filter = [within(chance, 120.0, 400.0), 0.2, within(chance, 0.5, 0.85), long * 0.7];
            let patch = through(patch, 0.0, filter);
            let patch = moves(patch, PITCH, [within(chance, 12.0, 30.0), long * 0.5, 0.0, 6.0]);
            let drive = with(Kind::Drive, &[("drive", within(chance, 0.2, 0.55))]);
            let key = within(chance, 40.0, 52.0) as u8;
            sound(patch, vec![Note::new(0, 288, key)], &[drive])
        }
        Sort::PowerUp => {
            let wave = one_of(chance, &[SQUARE, TRIANGLE, SAW]);
            let patch = sound_of(wave, within(chance, 0.0, 0.5), [0.0, 0.16, 0.35, 0.12]);
            let patch = moves(patch, PITCH, [0.0, 0.1, within(chance, 0.0, 0.16), 6.0]);
            let steps: &[u8] = one_of(
                chance,
                &[&[0, 4, 7, 12][..], &[0, 7, 12, 19], &[0, 3, 7, 10, 12], &[0, 5, 9, 12, 17]],
            );
            let key = within(chance, 58.0, 70.0) as u8;
            let long = one_of(chance, &[12, 16, 18]);
            let last = steps.len() - 1;
            let note = |(at, step): (usize, &u8)| {
                let length = if at == last { long * 4 } else { long };
                Note::new(at as u32 * long, length, key + step)
            };
            let echo = with(Kind::Echo, &[("time", 1.0), ("mix", 0.22)]);
            sound(patch, steps.iter().enumerate().map(note).collect(), &[echo])
        }
        Sort::Hit => {
            let wave = one_of(chance, &[SQUARE, SAW, NOISE]);
            let time = within(chance, 0.06, 0.16);
            let patch = sound_of(wave, 0.0, [0.0, time * 1.8, 0.0, 0.03]);
            let patch = second(patch, NOISE, ADD, [0.5, 0.0]);
            let patch = moves(patch, PITCH, [within(chance, 14.0, 34.0), time, 0.0, 6.0]);
            let patch = through(patch, 0.0, [within(chance, 1_500.0, 7_000.0), 0.2, 0.0, 0.1]);
            let crush = with(Kind::Crush, &[("bits", within(chance, 3.0, 8.0))]);
            let effects = if chance.part() < 0.5 { &[crush][..] } else { &[] };
            sound(patch, vec![Note::new(0, 48, within(chance, 40.0, 58.0) as u8)], effects)
        }
        Sort::Blip => {
            let wave = one_of(chance, &[SQUARE, SINE, TRIANGLE]);
            let patch = sound_of(wave, 0.0, [0.0, within(chance, 0.03, 0.12), 0.0, 0.02]);
            sound(patch, vec![Note::new(0, 12, within(chance, 66.0, 92.0) as u8)], &[])
        }
        Sort::Splash => {
            let long = within(chance, 0.3, 0.8);
            let patch = sound_of(NOISE, 0.0, [0.01, long, 0.0, 0.2]);
            let filter = [within(chance, 700.0, 2_600.0), within(chance, 0.4, 0.75), 0.0, 0.1];
            let patch = through(patch, HIGH, filter);
            let wobble = [0.0, 0.1, within(chance, 0.15, 0.45), within(chance, 12.0, 30.0)];
            let reverb = with(Kind::Reverb, &[("mix", 0.2), ("time", 0.9)]);
            sound(moves(patch, FILTER, wobble), vec![Note::new(0, 192, 60)], &[reverb])
        }
    }
}

/// One of any kind.
pub fn any(seed: u32) -> Song {
    let mut chance = Chance::new(seed | 1);
    make(one_of(&mut chance, &Sort::ALL), seed)
}

/// Nearly the same sound, for a step that isn't always the same or to find a better one.
pub fn like(song: &Song, seed: u32) -> Song {
    let chance = &mut Chance::new(seed | 1);
    let mut song = song.clone();
    for track in &mut song.tracks {
        if let Instrument::Synth(patch) = &mut track.instrument {
            **patch = moved_a_little(patch, 0.06, chance);
        }
        let by = (chance.side() * 2.5).round() as i32;
        for note in track.patterns.iter_mut().flat_map(|it| &mut it.notes) {
            note.key = (i32::from(note.key) + by).clamp(12, 115) as u8;
        }
    }
    song
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn each_is_heard_and_ends() {
        for sort in Sort::ALL {
            for seed in 1..6 {
                let song = Arc::new(make(sort, seed));
                let all = lumen::synth::render(&song, 24_000, 8.0);
                let loud = all.iter().flatten().fold(0.0_f32, |most, it| it.abs().max(most));
                let name = sort.name();
                assert!((0.1..=1.0).contains(&loud), "{name} {seed} is {loud}");
                assert!(all.len() < 24_000 * 6, "{name} {seed} goes on for {}", all.len());
            }
            assert_eq!(make(sort, 4), make(sort, 4));
            assert_ne!(make(sort, 4), make(sort, 5));
        }
        let song = make(Sort::Laser, 1);
        assert_ne!(like(&song, 2), song);
    }
}
