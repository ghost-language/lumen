//! One note that is heard.

use super::filter::{Filter, Set};
use super::patch::{
    COUNT, FILTER_AT, FIRST_ENV, FIRST_LFO, FIRST_OSC, OSCILLATORS, PITCH_AT, Patch, SAMPLE, Spot,
    Start, WHOLE_AT, beats, filter, lfo, osc, pitch, whole,
};
use super::player::Samples;
use super::{BLOCK, Chance, envelope, frequency, gain, wave};
use std::f32::consts::{FRAC_PI_4, SQRT_2};

/// How many of an oscillator there can be.
const MOST: usize = 7;

/// What a note needs to know of what is around it.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// Samples a second.
    pub rate: f32,
    /// How many seconds a beat has.
    pub beat: f32,
    /// How many beats went by.
    pub place: f64,
    /// The files that instruments play.
    pub samples: &'a Samples,
    /// The dials that a curve turns, and how far.
    pub turned: &'a [(Spot, f32)],
}

/// One note that is heard.
#[derive(Clone, Debug)]
pub struct Voice {
    /// The key that was struck.
    pub key: u8,
    /// Which pad of a kit it is.
    pub pad: usize,
    /// How long it is there, in seconds.
    pub age: f32,
    /// When it was let go, if it was.
    pub until: Option<f32>,
    /// The tick at which it is let go. One that somebody plays has none.
    pub ends: Option<f64>,
    /// What every dial is on for it, with all that moves them.
    pub values: [f32; COUNT],
    /// The key it sounds like, and where it slides from, and since when.
    sounds: f32,
    from: f32,
    since: f32,
    touch: f32,
    /// Something else for each note.
    random: f32,
    seed: u32,
    places: [[f64; MOST]; OSCILLATORS],
    filters: [[Filter; 2]; 2],
    gains: [[f32; 2]; OSCILLATORS],
    loud: [f32; 2],
    /// Goes to 0 in a moment when it has to make room.
    left: f32,
    is_cut: bool,
}

impl Voice {
    /// Strikes a key. `sounds` is the key it sounds like, and `from` where it slides from.
    pub fn new(
        patch: &Patch,
        key: u8,
        sounds: u8,
        touch: f32,
        from: Option<f32>,
        seed: u32,
    ) -> Voice {
        let mut chance = Chance::new(seed);
        let mut places = [[0.0; MOST]; OSCILLATORS];
        for (at, places) in places.iter_mut().enumerate() {
            let start = f64::from(patch.get(Spot::new(FIRST_OSC + at, osc::PHASE)));
            for (voice, place) in places.iter_mut().enumerate() {
                // All but the first begin anywhere, or they would be one loud one.
                *place = if voice == 0 { start } else { start + f64::from(chance.part()) };
            }
        }
        Voice {
            key,
            pad: 0,
            age: 0.0,
            until: None,
            ends: None,
            values: patch.values,
            sounds: sounds.into(),
            from: from.unwrap_or(sounds.into()),
            since: 0.0,
            touch: touch.clamp(0.0, 1.0),
            random: chance.side(),
            seed,
            places,
            filters: Default::default(),
            gains: [[0.0; 2]; OSCILLATORS],
            loud: [0.0; 2],
            left: 1.0,
            is_cut: false,
        }
    }

    /// Lets the key go.
    pub fn let_go(&mut self) {
        self.until.get_or_insert(self.age);
    }

    /// Ends it at once, but not so fast that it clicks.
    pub fn cut(&mut self) {
        self.is_cut = true;
    }

    /// Goes on as another key, to which it slides.
    pub fn slide(&mut self, key: u8, sounds: u8) {
        self.from = self.pitch();
        self.since = self.age;
        (self.key, self.sounds) = (key, sounds.into());
        self.until = None;
    }

    /// Whether its key is still down.
    pub fn is_held(&self) -> bool {
        self.until.is_none() && !self.is_cut
    }

    fn get(&self, section: usize, dial: usize) -> f32 {
        self.values[Spot::new(section, dial).index()]
    }

    /// The key it sounds like right now, while it slides.
    pub fn pitch(&self) -> f32 {
        let glide = self.get(PITCH_AT, pitch::GLIDE);
        let part = if glide > 0.0 { ((self.age - self.since) / glide).min(1.0) } else { 1.0 };
        self.from + (self.sounds - self.from) * part
    }

    /// How far something moves right now.
    pub fn from(&self, patch: &Patch, start: Start, around: &Around) -> f32 {
        match start {
            Start::Env(at) => {
                envelope::level(patch.section(FIRST_ENV + usize::from(at)), self.age, self.until)
            }
            Start::Lfo(at) => {
                let dials = patch.section(FIRST_LFO + usize::from(at));
                let speed = match beats(dials[lfo::SYNC]) {
                    Some(beats) => 1.0 / (beats * around.beat),
                    None => dials[lfo::RATE],
                };
                let turns = if dials[lfo::ANEW] >= 0.5 {
                    f64::from(self.age * speed)
                } else {
                    around.place * f64::from(around.beat * speed)
                };
                let fade = dials[lfo::FADE];
                let part = if fade > 0.0 { (self.age / fade).min(1.0) } else { 1.0 };
                let seed = if dials[lfo::ANEW] >= 0.5 { self.seed } else { 1 };
                wave::slow(dials[lfo::WAVE] as usize, turns + f64::from(dials[lfo::PHASE]), seed)
                    * part
            }
            Start::Touch => self.touch,
            Start::Key => (self.sounds - 60.0) / 60.0,
            Start::Random => self.random,
        }
    }

    /// Finds what every dial is on now.
    fn turn(&mut self, patch: &Patch, around: &Around) {
        self.values = patch.values;
        for (spot, part) in around.turned {
            self.values[spot.index()] = spot.dial().keep(spot.dial().at(*part));
        }
        for link in &patch.links {
            let (dial, value) = (link.to.dial(), self.values[link.to.index()]);
            // What is a whole number for a hand isn't one for a wave.
            let far = link.amount * self.from(patch, link.from, around);
            self.values[link.to.index()] = dial.at(dial.part(value) + far);
        }
    }

    /// Adds what it sounds like, and answers whether it goes on.
    pub fn pass(&mut self, patch: &Patch, out: &mut [[f32; 2]; BLOCK], around: &Around) -> bool {
        self.turn(patch, around);
        let share = BLOCK as f32 / around.rate;

        let sweep = self.get(PITCH_AT, pitch::SWEEP);
        let time = self.get(PITCH_AT, pitch::TIME);
        let mut key = self.pitch() + self.get(PITCH_AT, pitch::TUNE);
        if sweep != 0.0 && self.age < time {
            key += sweep * (1.0 - self.age / time).powi(2);
        }
        let vibrato = self.get(PITCH_AT, pitch::VIBRATO);
        if vibrato > 0.0 {
            let turns = f64::from(self.age * self.get(PITCH_AT, pitch::RATE));
            key += vibrato / 100.0 * wave::slow(0, turns, 0);
        }

        let mut both = [[0.0; 2]; BLOCK];
        // What the one after changes, from the last to the first.
        let mut change: Option<(bool, f32, [f32; BLOCK])> = None;
        for at in (0..OSCILLATORS).rev() {
            let section = FIRST_OSC + at;
            if self.get(section, osc::ON) < 0.5 {
                change = None;
                continue;
            }
            let mix = self.get(section, osc::MIX) as usize;
            let is_change = at > 0 && mix > 0 && self.get(section - 1, osc::ON) >= 0.5;
            let mut mono = [0.0; BLOCK];
            self.oscillate(
                at,
                key,
                patch,
                around,
                change.as_ref(),
                is_change.then_some(&mut mono),
                &mut both,
            );
            change = is_change.then(|| (mix == 1, self.get(section, osc::LEVEL), mono));
        }

        if self.get(FILTER_AT, filter::ON) >= 0.5 {
            let follow = self.get(FILTER_AT, filter::FOLLOW) * (key - 60.0) / 12.0;
            let cutoff = self.get(FILTER_AT, filter::CUTOFF) * follow.exp2();
            let set = Set::new(cutoff, self.get(FILTER_AT, filter::PEAK), around.rate);
            let kind = self.get(FILTER_AT, filter::KIND) as usize;
            let push = 1.0 + self.get(FILTER_AT, filter::DRIVE).powi(2) * 15.0;
            for frame in &mut both {
                for (it, two) in frame.iter_mut().zip(&mut self.filters) {
                    if push > 1.0 {
                        *it = (*it * push).tanh() / push.sqrt();
                    }
                    *it = Filter::pass(two, kind, *it, set);
                }
            }
        }

        self.age += share;
        if self.is_cut {
            self.left = (self.left - 0.2).max(0.0);
        }
        let dials =
            &self.values[Spot::new(FIRST_ENV, 0).index()..Spot::new(FIRST_ENV + 1, 0).index()];
        let touch = self.get(WHOLE_AT, whole::TOUCH);
        let loud = envelope::level(dials, self.age, self.until)
            * gain(self.get(WHOLE_AT, whole::VOLUME))
            * (1.0 - touch + touch * self.touch.powf(1.5))
            * self.left;
        let is_over = envelope::is_over(dials, self.age, self.until) || self.left <= 0.0;
        let goal = sides(self.get(WHOLE_AT, whole::PAN)).map(|side| side * loud);
        glide(&mut self.loud, goal, |at, loud| {
            for side in 0..2 {
                out[at][side] += both[at][side] * loud[side];
            }
        });
        !is_over
    }

    /// One oscillator: into `mono` if it changes the one before it, and into `both` if it is
    /// heard.
    #[allow(clippy::too_many_arguments, reason = "it is one step of `pass`")]
    fn oscillate(
        &mut self,
        at: usize,
        key: f32,
        patch: &Patch,
        around: &Around,
        change: Option<&(bool, f32, [f32; BLOCK])>,
        mono: Option<&mut [f32; BLOCK]>,
        both: &mut [[f32; 2]; BLOCK],
    ) {
        let section = FIRST_OSC + at;
        let kind = self.get(section, osc::WAVE) as usize;
        let shape = self.get(section, osc::SHAPE);
        let key = key + self.get(section, osc::TUNE) + self.get(section, osc::FINE) / 100.0;
        let sample = if kind == SAMPLE { around.samples.get(&patch.samples[at]) } else { None };
        if kind == SAMPLE && sample.is_none() {
            return;
        }
        let voices = if mono.is_some() { 1 } else { self.get(section, osc::VOICES) as usize };
        let voices = voices.clamp(1, MOST);
        let detune = self.get(section, osc::DETUNE).powi(2);
        let spread = self.get(section, osc::SPREAD);
        let mut heard = [[0.0; 2]; BLOCK];
        for voice in 0..voices {
            // From -1 for the first to 1 for the last.
            let side =
                if voices == 1 { 0.0 } else { voice as f32 / (voices - 1) as f32 * 2.0 - 1.0 };
            let step = frequency(key + side * detune) / around.rate;
            let sides = sides(side * spread);
            let place = &mut self.places[at][voice];
            if let Some(sample) = sample {
                let frames = &sample.frames;
                let step = f64::from(step * around.rate / frequency(60.0)) * f64::from(sample.rate)
                    / f64::from(around.rate);
                // Its place is in frames, and it began at a part of all of them.
                if self.age == 0.0 {
                    *place = place.fract() * frames.len() as f64;
                }
                let long = (f64::from(shape) * frames.len() as f64).floor();
                for frame in &mut heard {
                    let first = *place as usize;
                    let Some(from) = frames.get(first) else { break };
                    let to = frames.get(first + 1).unwrap_or(from);
                    let part = place.fract() as f32;
                    for side in 0..2 {
                        frame[side] += (from[side] + (to[side] - from[side]) * part) * sides[side];
                    }
                    *place += step;
                    // With a shape, the last part of it is played again and again.
                    if long >= 32.0 && *place >= frames.len() as f64 {
                        *place -= long;
                    }
                }
                continue;
            }
            let step = step.min(0.49);
            for (index, frame) in heard.iter_mut().enumerate() {
                let far = match change {
                    Some((true, level, by)) => f64::from(by[index] * level * level * 1.5),
                    _ => 0.0,
                };
                let turns = *place + far;
                let cycle = turns.floor();
                let mut it = wave::at(
                    kind,
                    (turns - cycle) as f32,
                    step,
                    shape,
                    cycle as i64,
                    &patch.drawn[at],
                );
                if let Some((false, level, by)) = change {
                    it *= 1.0 - level + level * by[index];
                }
                frame[0] += it * sides[0];
                frame[1] += it * sides[1];
                *place += f64::from(step);
            }
        }
        if let Some(mono) = mono {
            for (to, from) in mono.iter_mut().zip(&heard) {
                *to = from[0];
            }
            return;
        }
        let level = self.get(section, osc::LEVEL) / (voices as f32).sqrt();
        let goal = self::sides(self.get(section, osc::PAN)).map(|side| side * level);
        if self.age == 0.0 {
            self.gains[at] = goal;
        }
        glide(&mut self.gains[at], goal, |at, loud| {
            for side in 0..2 {
                both[at][side] += heard[at][side] * loud[side];
            }
        });
    }
}

/// How loud each side is for something that is so far left or right. In the middle it is 1.
pub fn sides(pan: f32) -> [f32; 2] {
    let turn = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    [turn.cos() * SQRT_2, turn.sin() * SQRT_2]
}

/// Goes from how loud something was to how loud it is, sample by sample.
pub fn glide(now: &mut [f32; 2], goal: [f32; 2], mut each: impl FnMut(usize, [f32; 2])) {
    let step = [0, 1].map(|side| (goal[side] - now[side]) / BLOCK as f32);
    let mut loud = *now;
    for at in 0..BLOCK {
        loud = [loud[0] + step[0], loud[1] + step[1]];
        each(at, loud);
    }
    *now = goal;
}
