//! What can be done to the sound of an instrument after it was made: five effects, always in
//! the same order. Each has four knobs, and some a word.

use super::dial::{Dial, TIMES, Unit};
use super::{BLOCK, Chance, gain};
use std::f32::consts::{FRAC_PI_2, TAU};

/// An effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "`does` says what each one does")]
pub enum Kind {
    Drive,
    Crush,
    Tape,
    Echo,
    Reverb,
}

/// How many dials an effect has at most.
pub const DIALS: usize = 5;

const fn part(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 1.0], Unit::Percent, does)
}

const fn tone(start: f32, does: &'static str) -> Dial {
    Dial::new("tone", "Tone", [100.0, start, 20_000.0], Unit::Hertz, does).bent(4.0)
}

const DRIVE: &[Dial] = &[
    Dial::choice("type", "Type", &["Soft", "Hard", "Fold", "Tube"], "The shape of the distortion."),
    part("drive", "Drive", 0.3, "The amount of distortion."),
    tone(12_000.0, "Cuts frequencies above this value."),
    Dial::new("level", "Level", [-18.0, 0.0, 12.0], Unit::Decibels, "The output level."),
    part("mix", "Mix", 1.0, "The balance between the dry and processed sound."),
];

const CRUSH: &[Dial] = &[
    Dial::new(
        "bits",
        "Bits",
        [1.0, 6.0, 16.0],
        Unit::Plain,
        "The bit depth. Lower values are rougher.",
    ),
    Dial::new(
        "rate",
        "Rate",
        [200.0, 11_025.0, 44_100.0],
        Unit::Hertz,
        "The sample rate. Lower values are duller and grittier.",
    )
    .bent(3.0),
    part("jitter", "Jitter", 0.0, "Random variation in the sample rate."),
    part("mix", "Mix", 1.0, "The balance between the dry and processed sound."),
];

const TAPE: &[Dial] = &[
    part("wobble", "Wobble", 0.35, "The amount of pitch drift."),
    part("age", "Age", 0.3, "Adds hiss and dulls the high end."),
    part("warmth", "Warmth", 0.4, "The amount of tape saturation."),
    part("mix", "Mix", 1.0, "The balance between the dry and processed sound."),
];

const ECHO: &[Dial] = &[
    Dial::choice(
        "mode",
        "Mode",
        &["Normal", "Ping-Pong"],
        "Ping-pong alternates between the left and right speakers.",
    ),
    Dial::new(
        "time",
        "Time",
        [0.0, 3.0, TIMES.len() as f32 - 1.0],
        Unit::Beats,
        "The time between echoes, in beats.",
    ),
    part("feedback", "Feedback", 0.4, "How much of each echo is fed back."),
    tone(6_000.0, "Cuts high frequencies from each echo."),
    part("mix", "Mix", 0.3, "The level of the effect."),
];

const REVERB: &[Dial] = &[
    part("size", "Size", 0.5, "The size of the room."),
    Dial::new(
        "time",
        "Time",
        [0.1, 1.8, 12.0],
        Unit::Seconds,
        "How long the reverb takes to fade out.",
    )
    .bent(2.5),
    part("damping", "Damping", 0.4, "How quickly high frequencies fade."),
    part("mix", "Mix", 0.25, "The level of the effect."),
];

impl Kind {
    /// All of them, in the order that the sound goes through them.
    pub const ALL: [Kind; 5] = [Kind::Drive, Kind::Crush, Kind::Tape, Kind::Echo, Kind::Reverb];

    /// What it is called in a file.
    pub fn key(self) -> &'static str {
        ["drive", "crush", "tape", "echo", "reverb"][self as usize]
    }

    /// What it is called on the screen.
    pub fn name(self) -> &'static str {
        ["Drive", "Crush", "Tape", "Echo", "Reverb"][self as usize]
    }

    /// What it does, in a sentence.
    pub fn does(self) -> &'static str {
        match self {
            Kind::Drive => "Distortion, from warm to harsh.",
            Kind::Crush => "Lowers the bit depth and sample rate.",
            Kind::Tape => "Tape saturation, pitch drift and hiss.",
            Kind::Echo => "Repeats the sound in time with the tempo.",
            Kind::Reverb => "Adds the sound of a room.",
        }
    }

    /// What can be turned on it.
    pub fn dials(self) -> &'static [Dial] {
        [DRIVE, CRUSH, TAPE, ECHO, REVERB][self as usize]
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

enum Inside {
    Drive {
        soft: [Soft; 2],
        still: [Soft; 2],
    },
    Crush {
        held: [f32; 2],
        place: f32,
        chance: Chance,
    },
    Tape {
        lines: [Line; 2],
        soft: [Soft; 2],
        turns: [f32; 2],
        drift: f32,
        loud: f32,
        chance: Chance,
    },
    Echo {
        lines: [Line; 2],
        low: [Soft; 2],
        high: [Soft; 2],
        time: f32,
    },
    Reverb {
        lines: Vec<Line>,
        soft: [Soft; 8],
        turns: f32,
    },
}

/// An effect at work, with what it has to remember.
pub struct Working {
    rate: f32,
    inside: Inside,
}

impl Working {
    /// Puts one to work, for so many samples a second.
    pub fn new(kind: Kind, rate: f32) -> Working {
        let long = |seconds: f32| Line::new((seconds * rate) as usize + 4);
        let inside = match kind {
            Kind::Drive => Inside::Drive { soft: Default::default(), still: Default::default() },
            Kind::Crush => Inside::Crush { held: [0.0; 2], place: 1.0, chance: Chance::new(9) },
            Kind::Tape => Inside::Tape {
                lines: [long(0.06), long(0.06)],
                soft: Default::default(),
                turns: [0.0; 2],
                drift: 0.0,
                loud: 0.0,
                chance: Chance::new(5),
            },
            Kind::Echo => Inside::Echo {
                // As long as a bar of the slowest music would need too much, so it ends at five.
                lines: [long(5.0), long(5.0)],
                low: Default::default(),
                high: Default::default(),
                time: 0.0,
            },
            Kind::Reverb => Inside::Reverb {
                lines: ROOM.iter().map(|time| long(time / 1000.0 * 1.6)).collect(),
                soft: Default::default(),
                turns: 0.0,
            },
        };
        Working { rate, inside }
    }

    /// Lets some samples through. `beat` is how many seconds a beat has.
    pub fn pass(&mut self, values: &[f32; DIALS], both: &mut [[f32; 2]], beat: f32) {
        let rate = self.rate;
        match &mut self.inside {
            Inside::Drive { soft, still } => {
                let [kind, drive, tone, level, mix] = *values;
                let kind = kind as usize;
                let push = gain(drive * 42.0);
                // What is pushed harder isn't as much louder.
                let less = gain(level) / push.powf(0.45);
                let (tone, slow) = (Soft::share(tone, rate), Soft::share(12.0, rate));
                for frame in both {
                    for side in 0..2 {
                        let it = bent(kind, frame[side] * push) * less * 1.2;
                        let it = it - still[side].low(it, slow);
                        frame[side] += (soft[side].low(it, tone) - frame[side]) * mix;
                    }
                }
            }
            Inside::Crush { held, place, chance } => {
                let [bits, speed, shake, mix, _] = *values;
                let steps = 2.0_f32.powf(bits - 1.0);
                let step = speed / rate;
                for frame in both {
                    *place += step;
                    if *place >= 1.0 {
                        *place = (*place).fract() - chance.part() * shake;
                        *held = frame.map(|it| (it * steps).round() / steps);
                    }
                    for side in 0..2 {
                        frame[side] += (held[side] - frame[side]) * mix;
                    }
                }
            }
            Inside::Tape { lines, soft, turns, drift, loud, chance } => {
                let [wobble, age, warm, mix, _] = *values;
                let tone = Soft::share(16_000.0 * (1.0 - age * 0.84), rate);
                let push = 1.0 + warm * 5.0;
                let less = 1.0 / push.powf(0.75);
                *drift += (chance.side() - *drift) * 0.004;
                for frame in both {
                    turns[0] = (turns[0] + 0.55 / rate).fract();
                    turns[1] = (turns[1] + 7.3 / rate).fract();
                    let slow = (turns[0] * TAU).sin() * 0.7 + *drift * 4.0;
                    let far =
                        slow * wobble * wobble * 0.007 + (turns[1] * TAU).sin() * wobble * 0.000_4;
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
            Inside::Echo { lines, low, high, time } => {
                let [way, time_of, back, tone, mix] = *values;
                let beats = TIMES[(time_of as usize).min(TIMES.len() - 1)].1;
                let goal = (beats * beat).min(4.9) * rate;
                if *time == 0.0 {
                    *time = goal;
                }
                let (cut, tone) = (Soft::share(120.0, rate), Soft::share(tone, rate));
                for frame in both {
                    // It slides to another time, as a tape would.
                    *time += (goal - *time) * 0.000_4;
                    let mut wet = [0, 1].map(|side| lines[side].ago(*time));
                    for side in 0..2 {
                        let soft = high[side].low(wet[side], tone);
                        wet[side] = soft - low[side].low(soft, cut);
                    }
                    if way >= 0.5 {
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
            Inside::Reverb { lines, soft, turns } => {
                let [size, time, dull, mix, _] = *values;
                let size = 0.35 + size * 1.15;
                let long: [f32; 8] = std::array::from_fn(|at| ROOM[at] / 1000.0 * size);
                let keep = long.map(|long| 10.0_f32.powf(-3.0 * long / time));
                let tone = Soft::share(18_000.0 * (1.0 - dull * 0.93), rate);
                for frame in both {
                    *turns = (*turns + 0.7 / rate).fract();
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
                        line.put(out[at] * 0.353_553_4 + frame[at % 2] * 0.5);
                    }
                    for side in 0..2 {
                        frame[side] += wet[side] * mix;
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

    /// Lets some samples through.
    pub fn pass(&mut self, both: &mut [[f32; 2]], rate: f32) {
        let back = 1.0 - (-1.0 / (0.12 * rate)).exp();
        for block in both.chunks_mut(BLOCK) {
            for frame in block {
                let loud = frame[0].abs().max(frame[1].abs());
                self.held += (1.0 - self.held) * back;
                if loud * self.held > Limiter::MOST {
                    self.held = Limiter::MOST / loud;
                }
                *frame = frame.map(|it| if it.is_finite() { it * self.held } else { 0.0 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::Effect;

    const RATE: f32 = 48_000.0;

    /// What comes out when a short click goes in.
    fn click(kind: Kind, values: &[f32; DIALS], seconds: f32) -> Vec<[f32; 2]> {
        let mut all = vec![[0.0; 2]; (seconds * RATE) as usize];
        all[..8].fill([1.0; 2]);
        let mut working = Working::new(kind, RATE);
        for block in all.chunks_mut(BLOCK) {
            working.pass(values, block, 0.5);
        }
        all
    }

    fn most(all: &[[f32; 2]]) -> f32 {
        all.iter().flatten().fold(0.0, |most, it| it.abs().max(most))
    }

    #[test]
    fn each_has_four_knobs() {
        for kind in Kind::ALL {
            let dials = kind.dials();
            assert_eq!(dials.iter().filter(|dial| !dial.is_word()).count(), 4, "{}", kind.name());
            assert!(dials.len() <= DIALS && dials.iter().all(|dial| dial.does.ends_with('.')));
        }
    }

    #[test]
    fn nothing_gets_out_of_hand() {
        for kind in Kind::ALL {
            for end in [0.0, 0.5, 1.0] {
                let mut effect = Effect::new(kind);
                for (at, dial) in kind.dials().iter().enumerate() {
                    effect.set(at, dial.at(end));
                }
                let all = click(kind, &effect.values, 3.0);
                let loud = most(&all);
                assert!(loud.is_finite() && loud < 40.0, "{} at {end} is {loud}", kind.name());
                let last = most(&all[all.len() - 4_800..]);
                assert!(last <= 1.0, "{} at {end} never stops: {last}", kind.name());
            }
        }
    }

    #[test]
    fn an_echo_comes_when_it_should() {
        let all = click(Kind::Echo, &[1.0, 3.0, 0.4, 6_000.0, 1.0], 1.0);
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
        let all = click(Kind::Reverb, &[0.5, 1.0, 0.0, 1.0, 0.0], 2.0);
        let loud = |seconds: f32| {
            let at = (seconds * RATE) as usize;
            let part = &all[at..at + 4_800];
            (part.iter().flatten().map(|it| it * it).sum::<f32>() / 9_600.0).sqrt()
        };
        let fell = 20.0 * (loud(0.8) / loud(0.3)).log10();
        assert!((-36.0..-24.0).contains(&fell), "half its time took {fell} dB of the 60");
    }

    #[test]
    fn a_limiter_lets_nothing_over() {
        let mut all = vec![[3.0, -0.5]; 1_000];
        Limiter::default().pass(&mut all, RATE);
        assert!(most(&all) <= Limiter::MOST + 0.000_1 && most(&all[900..]) > 0.9);
    }
}
