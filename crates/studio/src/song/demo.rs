//! What a new song is before anybody has written one, and one that is finished, to hear what
//! there is.

use lumen::synth::{BAR, BEAT, Clip, Instrument, Kind, Note, Pattern, Song, Track};

use super::make::with;
use super::presets::{kit, preset};

/// A sixteenth.
const S: u32 = BEAT / 4;

fn track(name: &str, color: u8, instrument: Instrument, volume: f32) -> Track {
    Track { color, volume, ..Track::new(name, instrument) }
}

fn synth(name: &str) -> Instrument {
    Instrument::Synth(Box::new(preset(name)))
}

fn clip(pattern: usize, bar: u32, bars: u32) -> Clip {
    Clip { pattern, at: bar * BAR, length: bars * BAR }
}

/// Where a new song begins: drums, a bass, chords and something to sing, and nothing written.
pub fn plain() -> Song {
    let mut tracks = vec![
        track("Drums", 3, kit("Little Machine"), -4.0),
        track("Bass", 0, synth("Round Bass"), -6.0),
        track("Chords", 1, synth("Soft Keys"), -9.0),
        track("Lead", 5, synth("Hero"), -10.0),
    ];
    for track in &mut tracks {
        track.patterns.push(Pattern::new("", BAR));
        track.clips.push(clip(0, 0, 4));
    }
    Song { tempo: 112.0, root: 9, scale: 2, tracks, ..Song::default() }
}

/// Four bars in A minor that go round.
pub fn meadow() -> Song {
    let mut song = plain();
    let [drums, bass, chords, lead] = &mut song.tracks[..] else { return song };

    let mut beat = Pattern::new("Beat", BAR);
    for at in [0, 6, 10] {
        beat.notes.push(Note::new(at * S, S, 36));
    }
    for at in [4, 12] {
        beat.notes.push(Note::new(at * S, S, 38));
    }
    for at in 0..16 {
        let touch = if at % 4 == 2 {
            0.95
        } else if at % 2 == 0 {
            0.6
        } else {
            0.32
        };
        if at != 14 {
            beat.notes.push(Note { touch, ..Note::new(at * S, S, 42) });
        }
    }
    beat.notes.push(Note::new(14 * S, S * 2, 46));
    let mut fill = beat.clone();
    fill.name = "Fill".to_owned();
    for (at, key) in [(11, 45), (12, 45), (13, 41), (15, 41)] {
        fill.notes.push(Note::new(at * S, S, key));
    }
    fill.notes.push(Note::new(12 * S, S, 39));
    beat.sort();
    fill.sort();
    drums.patterns = vec![beat, fill];
    drums.clips = vec![clip(0, 0, 3), clip(1, 3, 1), clip(0, 4, 3), clip(1, 7, 1)];
    drums.effects[Kind::Drive as usize] = with(Kind::Drive, &[("drive", 0.14)]);

    let roots = [45, 41, 48, 43];
    let mut low = Pattern::new("Steps", BAR * 4);
    for (bar, root) in roots.into_iter().enumerate() {
        for (at, long, up) in [(0, 3, 0), (3, 3, 0), (6, 2, 12), (8, 2, 0), (11, 2, 7), (14, 2, 12)]
        {
            let touch = if at == 0 { 1.0 } else { 0.75 };
            low.notes
                .push(Note { touch, ..Note::new(bar as u32 * BAR + at * S, long * S, root + up) });
        }
    }
    low.sort();
    bass.patterns = vec![low];
    bass.clips = vec![clip(0, 0, 4), clip(0, 4, 4)];

    let mut soft = Pattern::new("Chords", BAR * 4);
    let shapes = [[57, 60, 64, 67], [57, 60, 65, 69], [55, 60, 64, 67], [55, 59, 62, 69]];
    for (bar, keys) in shapes.into_iter().enumerate() {
        for (at, long) in [(0, 6), (6, 9)] {
            for key in keys {
                let at = bar as u32 * BAR + at * S;
                soft.notes.push(Note { touch: 0.62, ..Note::new(at, long * S, key) });
            }
        }
    }
    soft.sort();
    chords.patterns = vec![soft];
    chords.clips = vec![clip(0, 0, 4), clip(0, 4, 4)];
    chords.effects[Kind::Tape as usize] = with(Kind::Tape, &[("wobble", 0.42)]);
    chords.effects[Kind::Reverb as usize] = with(Kind::Reverb, &[("mix", 0.3)]);

    let mut tune = Pattern::new("Tune", BAR * 4);
    for (at, long, key) in [
        (0, 3, 76),
        (3, 1, 74),
        (4, 4, 72),
        (8, 2, 74),
        (10, 2, 76),
        (12, 4, 69),
        (16, 3, 72),
        (19, 1, 74),
        (20, 4, 76),
        (24, 4, 77),
        (28, 4, 76),
        (32, 3, 79),
        (35, 1, 76),
        (36, 4, 74),
        (40, 2, 72),
        (42, 2, 74),
        (44, 4, 76),
        (48, 6, 74),
        (54, 2, 71),
        (56, 8, 67),
    ] {
        tune.notes.push(Note { touch: 0.8, ..Note::new(at * S, long * S, key) });
    }
    lead.patterns = vec![tune];
    lead.clips = vec![clip(0, 4, 4)];
    lead.effects[Kind::Echo as usize] = with(Kind::Echo, &[("feedback", 0.45), ("mix", 0.3)]);
    lead.effects[Kind::Reverb as usize] = with(Kind::Reverb, &[("size", 0.7), ("mix", 0.2)]);
    song
}
