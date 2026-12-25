//! What is done to the sound of an instrument, or of everything, after it was made.

use super::dial::{Dial, Unit};
use super::filter::{Band, Filter, Reach, Set};
use super::patch::{FILTERS, RATES, beats};
use super::{BLOCK, Chance, gain, scatter, wave};
use std::f32::consts::{FRAC_PI_2, TAU};

/// An effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "`does` says what each one does")]
pub enum Kind {
    Equalizer,
    Filter,
    Drive,
    Crush,
    Compressor,
    Chorus,
    Phaser,
    Echo,
    Reverb,
    Spring,
    Tape,
    Radio,
    Stutter,
}

const fn part(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 1.0], Unit::Percent, does)
}

const fn tone(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [20.0, start, 20_000.0], Unit::Hertz, does).bent(4.0)
}

const fn loud(key: &'static str, name: &'static str, does: &'static str) -> Dial {
    Dial::new(key, name, [-18.0, 0.0, 18.0], Unit::Decibels, does)
}

const fn narrow(key: &'static str) -> Dial {
    Dial::new(key, "Width", [0.2, 1.0, 12.0], Unit::Plain, "How narrow this band is.").bent(3.0)
}

const EQUALIZER: &[Dial] = &[
    tone("low", "Low", 120.0, "Below where the low band is."),
    loud("low-gain", "Gain", "How loud the low band is."),
    tone("mid1", "Mid 1", 500.0, "Where the first middle band is."),
    loud("mid1-gain", "Gain", "How loud the first middle band is."),
    narrow("mid1-width"),
    tone("mid2", "Mid 2", 2_500.0, "Where the second middle band is."),
    loud("mid2-gain", "Gain", "How loud the second middle band is."),
    narrow("mid2-width"),
    tone("high", "High", 8_000.0, "Above where the high band is."),
    loud("high-gain", "Gain", "How loud the high band is."),
];

const FILTER: &[Dial] = &[
    Dial::choice("kind", "Kind", FILTERS, "What it lets through."),
    tone("cutoff", "Cutoff", 2_000.0, "Where it begins to take away."),
    part("peak", "Peak", 0.2, "How much what is at that place stands out."),
    part("move", "Move", 0.0, "How far a slow wave moves the cutoff."),
    Dial::choice("sync", "Sync", RATES, "How long that wave takes, in beats."),
    Dial::new("rate", "Rate", [0.02, 0.5, 20.0], Unit::Hertz, "How fast it goes, if it is free.")
        .bent(3.0),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const DRIVE: &[Dial] = &[
    Dial::choice(
        "kind",
        "Kind",
        &["Soft", "Hard", "Fold", "Tube"],
        "What becomes of what is too loud.",
    ),
    part("drive", "Drive", 0.3, "How much louder it is made."),
    tone("tone", "Tone", 12_000.0, "Takes away what is above."),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const CRUSH: &[Dial] = &[
    Dial::new("bits", "Bits", [1.0, 6.0, 16.0], Unit::Plain, "How few steps loudness has."),
    Dial::new(
        "rate",
        "Rate",
        [200.0, 11_025.0, 44_100.0],
        Unit::Hertz,
        "How coarse it is in time.",
    )
    .bent(3.0),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const COMPRESSOR: &[Dial] = &[
    Dial::new(
        "above",
        "Above",
        [-48.0, -18.0, 0.0],
        Unit::Decibels,
        "What is louder is held back.",
    ),
    Dial::new("ratio", "Ratio", [1.0, 4.0, 20.0], Unit::Times, "How much it is held back.")
        .bent(2.5),
    Dial::new("attack", "Attack", [0.000_1, 0.005, 0.2], Unit::Seconds, "How soon.").bent(3.0),
    Dial::new("release", "Release", [0.01, 0.12, 1.5], Unit::Seconds, "How soon it lets go.")
        .bent(3.0),
    Dial::new("gain", "Gain", [0.0, 0.0, 24.0], Unit::Decibels, "Makes all of it louder again."),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const CHORUS: &[Dial] = &[
    Dial::new("rate", "Rate", [0.05, 0.8, 8.0], Unit::Hertz, "How fast its voices move.").bent(2.0),
    part("depth", "Depth", 0.4, "How far they move."),
    part("time", "Time", 0.5, "How far behind they are. Close behind, it is a flanger."),
    part("back", "Feedback", 0.0, "How much of it goes through again."),
    part("mix", "Mix", 0.5, "How much of it is heard."),
];

const PHASER: &[Dial] = &[
    Dial::new("rate", "Rate", [0.02, 0.4, 8.0], Unit::Hertz, "How fast it goes up and down.")
        .bent(2.0),
    part("depth", "Depth", 0.7, "How far it goes."),
    tone("middle", "Middle", 900.0, "Around what it goes."),
    part("back", "Feedback", 0.4, "How sharp it is."),
    part("mix", "Mix", 0.5, "How much of it is heard."),
];

const ECHO: &[Dial] = &[
    Dial {
        start: 9.0,
        ..Dial::choice("sync", "Sync", RATES, "How long after, in beats of the music.")
    },
    Dial::new("time", "Time", [0.005, 0.3, 2.0], Unit::Seconds, "How long after, if it is free.")
        .bent(2.0),
    part("back", "Feedback", 0.4, "How much comes back again."),
    tone("low", "Low cut", 120.0, "Takes away what is below, more with each time."),
    tone("tone", "High cut", 6_000.0, "Takes away what is above, more with each time."),
    Dial::switch("sides", "Ping-pong", true, "Whether it goes from one side to the other."),
    part("mix", "Mix", 0.3, "How loud it is."),
];

const REVERB: &[Dial] = &[
    part("size", "Size", 0.5, "How large the room is."),
    Dial::new("time", "Time", [0.1, 1.8, 12.0], Unit::Seconds, "How long it takes to fade.")
        .bent(2.5),
    part("soft", "Soft", 0.4, "How much the walls take from the high tones."),
    Dial::new("wait", "Wait", [0.0, 0.01, 0.25], Unit::Seconds, "How long until it begins.")
        .bent(2.0),
    part("wide", "Wide", 1.0, "How far it is apart from left to right."),
    part("mix", "Mix", 0.25, "How loud it is."),
];

const SPRING: &[Dial] = &[
    part("tension", "Tension", 0.5, "How tight it is. A loose one takes longer to answer."),
    part("boing", "Boing", 0.6, "How much the high tones are behind the low ones."),
    Dial::new("time", "Time", [0.1, 1.6, 6.0], Unit::Seconds, "How long it swings.").bent(2.0),
    part("mix", "Mix", 0.3, "How loud it is."),
];

const TAPE: &[Dial] = &[
    part("wobble", "Wobble", 0.35, "How unevenly it runs."),
    part("flutter", "Flutter", 0.2, "How much it trembles."),
    part("age", "Age", 0.3, "How often it was played: duller, and it hisses."),
    part("warm", "Warm", 0.4, "How loud it was recorded."),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const RADIO: &[Dial] = &[
    Dial::new("tune", "Tune", [250.0, 1_100.0, 4_000.0], Unit::Hertz, "Which tones get through.")
        .bent(2.0),
    part("small", "Small", 0.5, "How small its speaker is."),
    part("dirt", "Dirt", 0.3, "How much too loud it is turned up."),
    part("crackle", "Crackle", 0.2, "How far away the station is."),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

const STUTTER: &[Dial] = &[
    Dial {
        start: 11.0,
        low: 1.0,
        ..Dial::choice("sync", "Length", RATES, "How long a piece is, in beats of the music.")
    },
    Dial::new("times", "Times", [1.0, 4.0, 8.0], Unit::Plain, "How often a piece is heard."),
    part("chance", "Chance", 0.5, "How often it does it at all."),
    part("gate", "Gate", 1.0, "How much of a piece is heard before it is cut."),
    Dial::choice(
        "way",
        "Way",
        &["Same", "Backwards", "Falling", "Rising"],
        "What becomes of a piece when it comes again.",
    ),
    part("mix", "Mix", 1.0, "How much of it is heard."),
];

impl Kind {
    /// All of them, in the order they are offered in.
    pub const ALL: [Kind; 13] = [
        Kind::Equalizer,
        Kind::Filter,
        Kind::Compressor,
        Kind::Drive,
        Kind::Crush,
        Kind::Chorus,
        Kind::Phaser,
        Kind::Echo,
        Kind::Reverb,
        Kind::Spring,
        Kind::Tape,
        Kind::Radio,
        Kind::Stutter,
    ];

    /// What it is called in a file.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Equalizer => "equalizer",
            Kind::Filter => "filter",
            Kind::Drive => "drive",
            Kind::Crush => "crush",
            Kind::Compressor => "compressor",
            Kind::Chorus => "chorus",
            Kind::Phaser => "phaser",
            Kind::Echo => "echo",
            Kind::Reverb => "reverb",
            Kind::Spring => "spring",
            Kind::Tape => "tape",
            Kind::Radio => "radio",
            Kind::Stutter => "stutter",
        }
    }

    /// What it is called on the screen.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Equalizer => "Equalizer",
            Kind::Filter => "Filter",
            Kind::Drive => "Drive",
            Kind::Crush => "Crush",
            Kind::Compressor => "Compressor",
            Kind::Chorus => "Chorus",
            Kind::Phaser => "Phaser",
            Kind::Echo => "Echo",
            Kind::Reverb => "Reverb",
            Kind::Spring => "Spring",
            Kind::Tape => "Tape",
            Kind::Radio => "Radio",
            Kind::Stutter => "Stutter",
        }
    }

    /// What it does, in a sentence.
    pub fn does(self) -> &'static str {
        match self {
            Kind::Equalizer => "Makes some tones louder and others quieter.",
            Kind::Filter => "Takes away what is above or below, and can move.",
            Kind::Drive => "Too loud for its own good: warm, or broken.",
            Kind::Crush => "Few steps and few samples, as on an old machine.",
            Kind::Compressor => "Holds back what is loud, so that the rest can be louder.",
            Kind::Chorus => "Several of it at once, a little out of tune.",
            Kind::Phaser => "Holes in the sound that go up and down.",
            Kind::Echo => "It comes back, in time with the music.",
            Kind::Reverb => "The room it is in.",
            Kind::Spring => "A spring in a box, which is kicked by every sound.",
            Kind::Tape => "An old tape, which wobbles and hisses.",
            Kind::Radio => "A small speaker, and a station that is far away.",
            Kind::Stutter => "Cuts pieces out of the music and plays them again.",
        }
    }

    /// What can be turned on it.
    pub fn dials(self) -> &'static [Dial] {
        match self {
            Kind::Equalizer => EQUALIZER,
            Kind::Filter => FILTER,
            Kind::Drive => DRIVE,
            Kind::Crush => CRUSH,
            Kind::Compressor => COMPRESSOR,
            Kind::Chorus => CHORUS,
            Kind::Phaser => PHASER,
            Kind::Echo => ECHO,
            Kind::Reverb => REVERB,
            Kind::Spring => SPRING,
            Kind::Tape => TAPE,
            Kind::Radio => RADIO,
            Kind::Stutter => STUTTER,
        }
    }

    /// The bands of an equalizer with these values.
    pub fn bands(values: &[f32], rate: f32) -> [Band; 4] {
        [
            Band::new(Reach::Below, values[0], values[1], 1.0, rate),
            Band::new(Reach::Around, values[2], values[3], values[4], rate),
            Band::new(Reach::Around, values[5], values[6], values[7], rate),
            Band::new(Reach::Above, values[8], values[9], 1.0, rate),
        ]
    }
}

/// What becomes of a sample that is too loud, from -1 to 1. Also what is drawn of it.
pub fn bent(kind: usize, it: f32) -> f32 {
    match kind {
        0 => it.tanh(),
        1 => it.clamp(-1.0, 1.0),
        2 => (it * FRAC_PI_2).sin(),
        // More on one side than on the other, as in a tube.
        _ => {
            if it > 0.0 {
                1.0 - (-it).exp()
            } else {
                (it * 0.7).tanh()
            }
        }
    }
}

/// How loud something leaves a compressor that came in so loud, both in decibels.
pub fn held_back(above: f32, ratio: f32, loud: f32) -> f32 {
    const SOFT: f32 = 6.0;
    let over = loud - above;
    let less = 1.0 / ratio - 1.0;
    if over <= -SOFT / 2.0 {
        loud
    } else if over < SOFT / 2.0 {
        loud + less * (over + SOFT / 2.0).powi(2) / (2.0 * SOFT)
    } else {
        loud + less * over
    }
}

/// Sound that comes again later.
struct Line {
    kept: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(length: usize) -> Line {
        Line { kept: vec![0.0; length.max(4).next_power_of_two()], at: 0 }
    }

    fn put(&mut self, it: f32) {
        self.at = (self.at + 1) & (self.kept.len() - 1);
        self.kept[self.at] = it;
    }

    /// What was put in so many samples ago, which needn't be a whole number.
    fn ago(&self, samples: f32) -> f32 {
        let samples = samples.clamp(0.0, self.kept.len() as f32 - 2.0);
        let (whole, rest) = (samples as usize, samples.fract());
        let mask = self.kept.len() - 1;
        let near = self.kept[self.at.wrapping_sub(whole) & mask];
        let far = self.kept[self.at.wrapping_sub(whole + 1) & mask];
        near + (far - near) * rest
    }
}

/// A filter that only takes away a little, with one number to remember.
#[derive(Clone, Copy, Default)]
struct Soft(f32);

impl Soft {
    fn share(tone: f32, rate: f32) -> f32 {
        1.0 - (-TAU * tone / rate).exp()
    }

    fn low(&mut self, it: f32, share: f32) -> f32 {
        self.0 += (it - self.0) * share;
        self.0
    }
}

/// How long the lines of a room are, in thousandths of a second. No two are in step.
const ROOM: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.3, 61.9, 71.3, 79.7];

/// How many steps a spring has, in which its high tones fall behind.
const COILS: usize = 48;
/// How many seconds a piece of a stutter can have.
const PIECE: f32 = 4.0;

/// How many steps a phaser has.
const STEPS: usize = 6;

enum Inside {
    Equalizer {
        bands: [Band; 4],
        kept: [[[f32; 2]; 4]; 2],
        values: Vec<f32>,
    },
    Filter {
        two: [[Filter; 2]; 2],
    },
    Drive {
        soft: [Soft; 2],
        still: [Soft; 2],
    },
    Crush {
        held: [f32; 2],
        place: f32,
    },
    Compressor {
        loud: f32,
    },
    Chorus {
        lines: [Line; 2],
        turns: f32,
    },
    Phaser {
        steps: [[f32; STEPS]; 2],
        back: [f32; 2],
        turns: f32,
    },
    Echo {
        lines: [Line; 2],
        low: [Soft; 2],
        high: [Soft; 2],
        time: f32,
    },
    Reverb {
        wait: [Line; 2],
        lines: Vec<Line>,
        soft: [Soft; 8],
        turns: f32,
    },
    Spring {
        lines: [Line; 2],
        coils: [[f32; COILS]; 2],
        soft: [Soft; 2],
    },
    Tape {
        lines: [Line; 2],
        soft: [Soft; 2],
        turns: [f32; 2],
        drift: f32,
        loud: f32,
        chance: Chance,
    },
    Radio {
        two: [[Filter; 2]; 2],
        loud: f32,
        chance: Chance,
        pop: f32,
    },
    Stutter {
        kept: Vec<[f32; 2]>,
    },
}

/// An effect at work, with what it has to remember.
pub struct Working {
    /// Which one it is.
    pub kind: Kind,
    rate: f32,
    inside: Inside,
    /// What it does right now: how many decibels a compressor takes away, or where the slow
    /// wave of a filter is.
    pub now: f32,
}

impl Working {
    /// Puts one to work, for so many samples a second.
    pub fn new(kind: Kind, rate: f32) -> Working {
        let long = |seconds: f32| Line::new((seconds * rate) as usize + 4);
        let inside = match kind {
            Kind::Equalizer => Inside::Equalizer {
                bands: Default::default(),
                kept: Default::default(),
                values: Vec::new(),
            },
            Kind::Filter => Inside::Filter { two: Default::default() },
            Kind::Drive => Inside::Drive { soft: Default::default(), still: Default::default() },
            Kind::Crush => Inside::Crush { held: [0.0; 2], place: 1.0 },
            Kind::Compressor => Inside::Compressor { loud: -60.0 },
            Kind::Chorus => Inside::Chorus { lines: [long(0.06), long(0.06)], turns: 0.0 },
            Kind::Phaser => {
                Inside::Phaser { steps: Default::default(), back: [0.0; 2], turns: 0.0 }
            }
            Kind::Echo => Inside::Echo {
                // As long as four bars of slow music would need too much, so it ends at ten.
                lines: [long(10.0), long(10.0)],
                low: Default::default(),
                high: Default::default(),
                time: 0.0,
            },
            Kind::Reverb => Inside::Reverb {
                wait: [long(0.26), long(0.26)],
                lines: ROOM.iter().map(|time| long(time / 1000.0 * 1.6)).collect(),
                soft: Default::default(),
                turns: 0.0,
            },
            Kind::Spring => Inside::Spring {
                lines: [long(0.12), long(0.12)],
                coils: [[0.0; COILS]; 2],
                soft: Default::default(),
            },
            Kind::Tape => Inside::Tape {
                lines: [long(0.06), long(0.06)],
                soft: Default::default(),
                turns: [0.0; 2],
                drift: 0.0,
                loud: 0.0,
                chance: Chance::new(5),
            },
            Kind::Radio => Inside::Radio {
                two: Default::default(),
                loud: 0.0,
                chance: Chance::new(9),
                pop: 0.0,
            },
            Kind::Stutter => Inside::Stutter { kept: vec![[0.0; 2]; (PIECE * rate) as usize + 1] },
        };
        Working { kind, rate, inside, now: 0.0 }
    }

    /// Lets some samples through. `beat` is how many seconds a beat has, and `place` how many
    /// beats of the music went by.
    pub fn pass(&mut self, values: &[f32], both: &mut [[f32; 2]], beat: f32, place: f64) {
        let rate = self.rate;
        let share = both.len() as f32 / rate;
        // All but two let what came in be heard beside what they make of it.
        let mix = match self.kind {
            Kind::Equalizer => 1.0,
            _ => values[values.len() - 1],
        };
        match &mut self.inside {
            Inside::Equalizer { bands, kept, values: known } => {
                if known != values {
                    *bands = Kind::bands(values, rate);
                    known.clear();
                    known.extend_from_slice(values);
                }
                for frame in both {
                    for (it, kept) in frame.iter_mut().zip(kept.iter_mut()) {
                        *it = bands
                            .iter()
                            .zip(kept)
                            .fold(*it, |it, (band, kept)| band.pass(kept, it));
                    }
                }
            }
            Inside::Filter { two } => {
                let turns = match beats(values[4]) {
                    Some(beats) => place / f64::from(beats),
                    None => place * f64::from(beat * values[5]),
                };
                self.now = wave::slow(0, turns, 0) * values[3];
                let cutoff = values[1] * (self.now * 4.0).exp2();
                let set = Set::new(cutoff, values[2], rate);
                for frame in both {
                    for (it, two) in frame.iter_mut().zip(two.iter_mut()) {
                        let wet = Filter::pass(two, values[0] as usize, *it, set);
                        *it += (wet - *it) * mix;
                    }
                }
            }
            Inside::Drive { soft, still } => {
                let kind = values[0] as usize;
                let push = gain(values[1] * 42.0);
                // What is pushed harder isn't as much louder.
                let less = 1.0 / push.powf(0.45);
                let (tone, slow) = (Soft::share(values[2], rate), Soft::share(12.0, rate));
                for frame in both {
                    for side in 0..2 {
                        let it = bent(kind, frame[side] * push) * less * 1.2;
                        let it = it - still[side].low(it, slow);
                        frame[side] += (soft[side].low(it, tone) - frame[side]) * mix;
                    }
                }
            }
            Inside::Crush { held, place } => {
                let steps = 2.0_f32.powf(values[0] - 1.0);
                let step = values[1] / rate;
                for frame in both {
                    *place += step;
                    if *place >= 1.0 {
                        *place = (*place).fract();
                        *held = frame.map(|it| (it * steps).round() / steps);
                    }
                    for side in 0..2 {
                        frame[side] += (held[side] - frame[side]) * mix;
                    }
                }
            }
            Inside::Compressor { loud } => {
                let [above, ratio, attack, release, more, ..] = values else { return };
                let (up, down) = (
                    Soft::share(0.35 / attack / 2.2, rate),
                    Soft::share(0.35 / release / 2.2, rate),
                );
                for frame in both {
                    let it = frame[0].abs().max(frame[1].abs()).max(0.001);
                    let it = 20.0 * it.log10();
                    *loud += (it - *loud) * if it > *loud { up } else { down };
                    self.now = held_back(*above, *ratio, *loud) - *loud;
                    let change = 1.0 + (gain(self.now + more) - 1.0) * mix;
                    *frame = frame.map(|it| it * change);
                }
            }
            Inside::Chorus { lines, turns } => {
                let [speed, depth, time, back, ..] = values else { return };
                let behind = (0.001 + time * 0.024) * rate;
                let far = depth * behind * 0.8;
                for frame in both {
                    *turns = (*turns + speed / rate).fract();
                    let mut wet = [0.0; 2];
                    for (side, wet) in wet.iter_mut().enumerate() {
                        for voice in 0..2 {
                            let turn = *turns + voice as f32 * 0.33 + side as f32 * 0.25;
                            *wet += lines[side].ago(behind + far * (turn * TAU).sin()) * 0.6;
                        }
                        lines[side].put(frame[side] + *wet * back * 0.8);
                        frame[side] += (*wet - frame[side] * 0.3) * mix;
                    }
                }
            }
            Inside::Phaser { steps, back, turns } => {
                let [speed, depth, middle, again, ..] = values else { return };
                *turns = (*turns + speed * share).fract();
                self.now = (*turns * TAU).sin();
                for side in 0..2 {
                    let turn = (*turns + side as f32 * 0.15) * TAU;
                    let tone = middle * (turn.sin() * depth * 2.0).exp2();
                    let bend = (std::f32::consts::PI * (tone / rate).min(0.45)).tan();
                    let bend = (bend - 1.0) / (bend + 1.0);
                    for frame in both.iter_mut() {
                        let mut it = frame[side] + back[side] * again * 0.85;
                        for kept in &mut steps[side] {
                            let out = bend * it + *kept;
                            *kept = it - bend * out;
                            it = out;
                        }
                        back[side] = it;
                        frame[side] += (it - frame[side]) * mix * 0.5;
                    }
                }
            }
            Inside::Echo { lines, low, high, time } => {
                let [sync, free, back, cut, tone, sides, ..] = values else { return };
                let goal = beats(*sync).map_or(*free, |beats| beats * beat).min(9.9) * rate;
                if *time == 0.0 {
                    *time = goal;
                }
                let (cut, tone) = (Soft::share(*cut, rate), Soft::share(*tone, rate));
                for frame in both {
                    // It slides to another time, as a tape would.
                    *time += (goal - *time) * 0.000_4;
                    let mut wet = [0, 1].map(|side| lines[side].ago(*time));
                    for side in 0..2 {
                        let soft = high[side].low(wet[side], tone);
                        wet[side] = soft - low[side].low(soft, cut);
                    }
                    if *sides >= 0.5 {
                        let middle = (frame[0] + frame[1]) / 2.0;
                        lines[0].put(middle + wet[1] * back);
                        lines[1].put(wet[0] * back);
                    } else {
                        for side in 0..2 {
                            lines[side].put(frame[side] + wet[side] * back);
                        }
                    }
                    for side in 0..2 {
                        frame[side] += wet[side] * mix;
                    }
                }
            }
            Inside::Reverb { wait, lines, soft, turns } => {
                let [size, time, dull, before, wide, ..] = values else { return };
                let size = 0.35 + size * 1.15;
                let long: [f32; 8] = std::array::from_fn(|at| ROOM[at] / 1000.0 * size);
                let keep = long.map(|long| 10.0_f32.powf(-3.0 * long / time));
                let tone = Soft::share(18_000.0 * (1.0 - dull * 0.93), rate);
                for frame in both {
                    *turns = (*turns + 0.7 / rate).fract();
                    let come: [f32; 2] = std::array::from_fn(|side| {
                        wait[side].put(frame[side]);
                        wait[side].ago(before * rate)
                    });
                    let mut out: [f32; 8] = std::array::from_fn(|at| {
                        // Two of them move a little, or a long room would ring.
                        let sway = if at < 2 {
                            ((*turns + at as f32 * 0.5) * TAU).sin() * 6.0
                        } else {
                            0.0
                        };
                        soft[at].low(lines[at].ago(long[at] * rate + 6.0 + sway), tone) * keep[at]
                    });
                    let wet = [0, 1].map(|side| {
                        (out[side] - out[side + 2] + out[side + 4] - out[side + 6]) * 0.5
                    });
                    // Each wall gives to all the others.
                    for far in [1, 2, 4] {
                        for at in 0..8 {
                            if at & far == 0 {
                                let (one, other) = (out[at], out[at + far]);
                                (out[at], out[at + far]) = (one + other, one - other);
                            }
                        }
                    }
                    for (at, line) in lines.iter_mut().enumerate() {
                        line.put(out[at] * 0.353_553_4 + come[at % 2] * 0.5);
                    }
                    let middle = (wet[0] + wet[1]) / 2.0;
                    for side in 0..2 {
                        frame[side] += (middle + (wet[side] - middle) * wide) * mix;
                    }
                }
            }
            Inside::Spring { lines, coils, soft } => {
                let [tension, boing, time, ..] = values else { return };
                let long = 0.095 - 0.06 * tension;
                let keep = 10.0_f32.powf(-3.0 * long / time);
                let tone = Soft::share(4_800.0, rate);
                let bend = -0.15 - boing * 0.6;
                let mut most = 0.0_f32;
                for frame in both {
                    for side in 0..2 {
                        // The two sides are of springs that aren't quite as long.
                        let long = long * (1.0 + side as f32 * 0.13);
                        let back = lines[side].ago(long * rate);
                        let mut it = frame[side] * 0.7 + back * keep;
                        for kept in &mut coils[side] {
                            let out = bend * it + *kept;
                            *kept = it - bend * out;
                            it = out;
                        }
                        let it = soft[side].low(it, tone);
                        lines[side].put(it);
                        most = most.max(it.abs());
                        frame[side] += it * mix;
                    }
                }
                self.now = most;
            }
            Inside::Tape { lines, soft, turns, drift, loud, chance } => {
                let [wobble, flutter, age, warm, ..] = values else { return };
                let tone = Soft::share(16_000.0 * (1.0 - age * 0.84), rate);
                let push = 1.0 + warm * 5.0;
                let less = 1.0 / push.powf(0.75);
                *drift += (chance.side() - *drift) * 0.004;
                for frame in both {
                    turns[0] = (turns[0] + 0.55 / rate).fract();
                    turns[1] = (turns[1] + 7.3 / rate).fract();
                    let slow = (turns[0] * TAU).sin() * 0.7 + *drift * 4.0;
                    let far =
                        slow * wobble * wobble * 0.007 + (turns[1] * TAU).sin() * flutter * 0.000_5;
                    self.now = slow.clamp(-1.0, 1.0) * wobble;
                    let come = frame[0].abs().max(frame[1].abs());
                    *loud = come.max(*loud * (1.0 - 1.5 / rate));
                    // It hisses only while something is on it.
                    let hiss = chance.side() * age * loud.min(0.25) * 0.05;
                    for side in 0..2 {
                        lines[side].put(frame[side]);
                        let it = lines[side].ago((0.018 + far) * rate);
                        let it = soft[side].low((it * push).tanh() * less + hiss, tone);
                        frame[side] += (it - frame[side]) * mix;
                    }
                }
            }
            Inside::Radio { two, loud, chance, pop } => {
                let [tune, small, dirt, crackle, ..] = values else { return };
                let set = Set::new(*tune, 0.1 + small * 0.6, rate);
                let push = 1.0 + dirt * 14.0;
                let less = 1.0 / push.powf(0.6);
                for frame in both {
                    let middle = (frame[0] + frame[1]) / 2.0;
                    *loud = middle.abs().max(*loud * (1.0 - 2.0 / rate));
                    if chance.part() < crackle * crackle * 0.002 {
                        *pop = chance.side();
                    }
                    *pop *= 0.86;
                    let noise = (*pop + chance.side() * 0.06) * crackle * loud.min(0.5);
                    let once = Filter::pass(&mut two[0], 2, middle + noise, set);
                    let wide = 1.0 - small;
                    let twice = Filter::pass(&mut two[1], 2, once, set);
                    let it = twice + (once - twice) * wide;
                    let it = (it * push * 2.0).tanh() * less;
                    *frame = frame.map(|dry| dry + (it - dry) * mix);
                }
            }
            Inside::Stutter { kept } => {
                let [sync, times, chance, gate, way, ..] = values else { return };
                let piece = beats(*sync).unwrap_or(0.25).min(PIECE / beat);
                let long = piece * beat * rate;
                let edge = 96.0_f32.min(long / 4.0);
                self.now = 0.0;
                for (at, frame) in both.iter_mut().enumerate() {
                    let pieces = (place + at as f64 / f64::from(rate * beat)) / f64::from(piece);
                    let times = times.round().max(1.0) as i64;
                    let (whole, part) = (pieces.floor() as i64, pieces.fract() as f32);
                    let (group, again) = (whole.div_euclid(times), whole.rem_euclid(times));
                    let here = part * long;
                    let to = (here as usize).min(kept.len() - 1);
                    if again == 0 {
                        kept[to] = *frame;
                    }
                    if scatter(group, 21) * 0.5 + 0.5 >= *chance {
                        continue;
                    }
                    let from = match *way as usize {
                        0 => here,
                        _ if again == 0 => here,
                        1 => long - 1.0 - here,
                        2 => here * 0.84_f32.powi(again as i32),
                        _ => (here * 1.19_f32.powi(again as i32)) % long,
                    };
                    let from = (from.max(0.0) as usize).min(kept.len() - 1);
                    // Its edges are soft, or every one of them would click.
                    let open = (gate * long).max(edge * 2.0);
                    let soft = (here / edge).min((open - here) / edge).clamp(0.0, 1.0);
                    let soft =
                        if again == 0 { soft.max(1.0 - (here / edge).min(1.0)) } else { soft };
                    self.now = (again + 1) as f32;
                    for side in 0..2 {
                        let it = kept[from][side] * soft;
                        frame[side] += (it - frame[side]) * mix;
                    }
                }
            }
        }
    }
}

/// Keeps everything from being too loud for the speakers.
#[derive(Clone, Copy, Debug)]
pub struct Limiter {
    held: f32,
}

impl Default for Limiter {
    fn default() -> Limiter {
        Limiter { held: 1.0 }
    }
}

impl Limiter {
    /// How loud something may be.
    pub const MOST: f32 = 0.98;

    /// Lets some samples through, and answers how much it held back, from 1 to nearly nothing.
    pub fn pass(&mut self, both: &mut [[f32; 2]], rate: f32) -> f32 {
        let back = 1.0 - (-1.0 / (0.12 * rate)).exp();
        let mut least = 1.0_f32;
        for block in both.chunks_mut(BLOCK) {
            for frame in block {
                let loud = frame[0].abs().max(frame[1].abs());
                self.held += (1.0 - self.held) * back;
                if loud * self.held > Limiter::MOST {
                    self.held = Limiter::MOST / loud;
                }
                least = least.min(self.held);
                *frame = frame.map(|it| if it.is_finite() { it * self.held } else { 0.0 });
            }
        }
        least
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn starts(kind: Kind) -> Vec<f32> {
        kind.dials().iter().map(|dial| dial.start).collect()
    }

    /// What comes out when a short click goes in.
    fn click(kind: Kind, values: &[f32], seconds: f32) -> Vec<[f32; 2]> {
        let mut all = vec![[0.0; 2]; (seconds * RATE) as usize];
        all[..8].fill([1.0; 2]);
        let mut working = Working::new(kind, RATE);
        for block in all.chunks_mut(BLOCK) {
            working.pass(values, block, 0.5, 0.0);
        }
        all
    }

    fn most(all: &[[f32; 2]]) -> f32 {
        all.iter().flatten().fold(0.0, |most, it| it.abs().max(most))
    }

    #[test]
    fn nothing_gets_out_of_hand() {
        for kind in Kind::ALL {
            for end in [0.0, 0.5, 1.0] {
                let values: Vec<f32> =
                    kind.dials().iter().map(|dial| dial.keep(dial.at(end))).collect();
                let all = click(kind, &values, 3.0);
                let loud = most(&all);
                assert!(loud.is_finite() && loud < 40.0, "{} at {end} is {loud}", kind.name());
                let last = most(&all[all.len() - 4_800..]);
                assert!(last <= 1.0, "{} at {end} never stops: {last}", kind.name());
            }
        }
    }

    #[test]
    fn an_echo_comes_when_it_should() {
        let mut values = starts(Kind::Echo);
        values[6] = 1.0;
        let all = click(Kind::Echo, &values, 1.0);
        // An eighth of 120 beats a minute is a quarter of a second, first on the left.
        let at = (0.25 * RATE) as usize;
        let near = |at: usize| {
            [0, 1].map(|side| {
                all[at - 20..at + 60].iter().fold(0.0_f32, |most, it| it[side].abs().max(most))
            })
        };
        assert!(near(at)[0] > 0.1 && near(at)[1] < 0.01, "{:?}", near(at));
        assert!(near(at * 2)[1] > 0.02 && near(at * 2)[0] < 0.01, "{:?}", near(at * 2));
        assert!(most(&all[1_000..at - 100]) < 0.001);
    }

    #[test]
    fn a_room_fades_in_its_time() {
        let mut values = starts(Kind::Reverb);
        (values[1], values[2], values[5]) = (1.0, 0.0, 1.0);
        let all = click(Kind::Reverb, &values, 2.0);
        let loud = |seconds: f32| {
            let at = (seconds * RATE) as usize;
            let part = &all[at..at + 4_800];
            (part.iter().flatten().map(|it| it * it).sum::<f32>() / 9_600.0).sqrt()
        };
        let fell = 20.0 * (loud(0.8) / loud(0.3)).log10();
        assert!((-36.0..-24.0).contains(&fell), "half its time took {fell} dB of the 60");
    }

    #[test]
    fn a_spring_swings_and_a_stutter_repeats() {
        let mut values = starts(Kind::Spring);
        values[3] = 1.0;
        let all = click(Kind::Spring, &values, 3.0);
        assert!(most(&all[4_800..24_000]) > 0.02, "{}", most(&all[4_800..24_000]));
        assert!(most(&all[134_400..]) < most(&all[4_800..24_000]) / 10.0);

        // A click at the start of each group of four sixteenths is heard four times.
        let mut values = starts(Kind::Stutter);
        values[2] = 1.0;
        let mut all = vec![[0.0; 2]; 48_000];
        all[200..220].fill([1.0; 2]);
        let mut working = Working::new(Kind::Stutter, RATE);
        for (at, block) in all.chunks_mut(BLOCK).enumerate() {
            working.pass(&values, block, 0.5, (at * BLOCK) as f64 / 24_000.0);
        }
        let heard = |at: usize| most(&all[at + 150..at + 300]) > 0.5;
        assert_eq!([0, 6_000, 12_000, 18_000, 24_000].map(heard), [true, true, true, true, false]);
    }

    #[test]
    fn a_compressor_holds_back() {
        assert_eq!(held_back(-20.0, 4.0, -40.0), -40.0);
        assert!((held_back(-20.0, 4.0, 0.0) + 15.0).abs() < 0.01);
        let mut all: Vec<_> = (0..48_000).map(|at| [(at as f32 * 0.05).sin(); 2]).collect();
        let mut working = Working::new(Kind::Compressor, RATE);
        working.pass(&starts(Kind::Compressor), &mut all, 0.5, 0.0);
        assert!(working.now < -8.0, "{}", working.now);
        assert!(most(&all[24_000..]) < 0.5);
    }

    #[test]
    fn a_limiter_lets_nothing_over() {
        let mut all = vec![[3.0, -0.5]; 1_000];
        let held = Limiter::default().pass(&mut all, RATE);
        assert!(most(&all) <= Limiter::MOST + 0.000_1 && held < 0.4);
    }
}
