//! One note that is heard.

use super::filter::{Filter, Set};
use super::patch::{
    FILTER_AT, LOUDNESS_AT, MOTION_AT, Patch, SECOND_AT, WAVE_AT, filter, motion, slid, swept,
    wave, wobbles,
};
use super::{BLOCK, Chance, envelope, frequency};
use std::f32::consts::{FRAC_PI_4, SQRT_2};

/// How many there are of a wave that is detuned.
const VOICES: usize = 3;
/// How long a note that slides takes from the one before it, in seconds.
const GLIDE: f32 = 0.07;
/// How loud one note is, so that several still fit.
const LOUD: f32 = 0.6;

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
    /// The key it sounds like, and where it slides from, and since when.
    sounds: f32,
    from: f32,
    since: f32,
    /// How hard it was struck.
    touch: f32,
    places: [[f64; VOICES]; 2],
    filters: [Filter; 2],
    loud: f32,
    /// Goes to 0 in a moment when it has to make room.
    left: f32,
    is_cut: bool,
}

/// How one wave is for as long as a block.
struct Wave {
    kind: usize,
    shape: f32,
    level: f32,
    key: f32,
    detune: f32,
}

impl Voice {
    /// Strikes a key. `sounds` is the key it sounds like, and `from` where it slides from.
    pub fn new(key: u8, sounds: u8, touch: f32, from: Option<f32>, seed: u32) -> Voice {
        let mut chance = Chance::new(seed);
        // All but the first begin anywhere, or they would be one loud one.
        let places = [(); 2].map(|()| [0.0, chance.part().into(), chance.part().into()]);
        Voice {
            key,
            pad: 0,
            age: 0.0,
            until: None,
            ends: None,
            sounds: sounds.into(),
            from: from.unwrap_or(sounds.into()),
            since: 0.0,
            touch: touch.clamp(0.0, 1.0),
            places,
            filters: Default::default(),
            loud: 0.0,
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

    /// The key it sounds like right now, while it slides.
    fn pitch(&self) -> f32 {
        self.from + (self.sounds - self.from) * ((self.age - self.since) / GLIDE).min(1.0)
    }

    /// Adds what it sounds like, and answers whether it goes on.
    pub fn pass(&mut self, patch: &Patch, out: &mut [[f32; 2]; BLOCK], rate: f32) -> bool {
        let mut key = self.pitch();
        // How far each of `MOVES` wobbles.
        let mut far = [0.0; 4];
        if patch.is_on(MOTION_AT) {
            let dials = patch.section(MOTION_AT);
            key += slid(dials, self.age);
            far[dials[motion::MOVES] as usize] = wobbles(dials, self.age);
        }
        // Small wobbles of the pitch are finer than large ones, up to an octave.
        key += far[0] * far[0].abs() * 12.0;

        let set = |section: usize| {
            let get = |dial| patch.get(section, dial);
            Wave {
                kind: get(wave::KIND) as usize,
                shape: (get(wave::SHAPE) + far[3]).clamp(0.0, 1.0),
                level: get(wave::LEVEL),
                key: key + get(wave::TUNE),
                detune: get(wave::DETUNE),
            }
        };
        let mut both = [[0.0; 2]; BLOCK];
        let mut change = None;
        if patch.is_on(SECOND_AT) {
            let (second, mix) = (set(SECOND_AT), patch.get(SECOND_AT, wave::MIX) as usize);
            if mix == 0 {
                self.oscillate(1, &second, rate, None, &mut both);
            } else {
                let mut mono = [[0.0; 2]; BLOCK];
                let one = Wave { detune: 0.0, level: 1.0, ..second };
                self.oscillate(1, &one, rate, None, &mut mono);
                change = Some((mix == 1, second.level, mono));
            }
        }
        self.oscillate(0, &set(WAVE_AT), rate, change.as_ref(), &mut both);

        if patch.is_on(FILTER_AT) {
            let dials = patch.section(FILTER_AT);
            let cutoff = swept(dials, self.age) * (far[2] * 3.0).exp2();
            let set = Set::new(cutoff, dials[filter::PEAK], rate);
            for frame in &mut both {
                for (it, filter) in frame.iter_mut().zip(&mut self.filters) {
                    *it = filter.pass(dials[filter::KIND] as usize, *it, set);
                }
            }
        }

        self.age += BLOCK as f32 / rate;
        if self.is_cut {
            self.left = (self.left - 0.2).max(0.0);
        }
        let dials = patch.section(LOUDNESS_AT);
        let goal = envelope::level(dials, self.age, self.until)
            * (0.3 + 0.7 * self.touch.powf(1.5))
            * (1.0 - far[1].abs() * 0.5 + far[1] * 0.5)
            * LOUD
            * self.left;
        glide(&mut self.loud, goal, |at, loud| {
            for side in 0..2 {
                out[at][side] += both[at][side] * loud;
            }
        });
        !envelope::is_over(dials, self.age, self.until) && self.left > 0.0
    }

    /// Adds one of its waves. `change` is what the second one does to it: whether it moves it
    /// back and forth, how much, and how it goes.
    fn oscillate(
        &mut self,
        at: usize,
        set: &Wave,
        rate: f32,
        change: Option<&(bool, f32, [[f32; 2]; BLOCK])>,
        both: &mut [[f32; 2]; BLOCK],
    ) {
        let voices = if set.detune > 0.0 { VOICES } else { 1 };
        let level = set.level / (voices as f32).sqrt();
        for voice in 0..voices {
            // The first is in the middle, and the others are on both sides of it.
            let side = [0.0, -1.0, 1.0][voice];
            let step = frequency(set.key + side * set.detune.powi(2)) / rate;
            let step = step.min(0.49);
            let loud = sides(side * set.detune.sqrt() * 0.8).map(|side| side * level);
            let place = &mut self.places[at][voice];
            for (index, frame) in both.iter_mut().enumerate() {
                let far = match change {
                    Some((true, by, it)) => f64::from(it[index][0] * by * by * 1.5),
                    _ => 0.0,
                };
                let turns = *place + far;
                let cycle = turns.floor();
                let mut it = super::wave::at(
                    set.kind,
                    (turns - cycle) as f32,
                    step,
                    set.shape,
                    cycle as i64,
                );
                if let Some((false, by, other)) = change {
                    it *= 1.0 - by + by * other[index][0];
                }
                frame[0] += it * loud[0];
                frame[1] += it * loud[1];
                *place += f64::from(step);
            }
        }
    }
}

/// How loud each side is for something that is so far left or right. In the middle it is 1.
fn sides(far: f32) -> [f32; 2] {
    let turn = (far.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    [turn.cos() * SQRT_2, turn.sin() * SQRT_2]
}

/// Goes from how loud something was to how loud it is, sample by sample.
pub fn glide(now: &mut f32, goal: f32, mut each: impl FnMut(usize, f32)) {
    let step = (goal - *now) / BLOCK as f32;
    for at in 0..BLOCK {
        each(at, *now + step * (at + 1) as f32);
    }
    *now = goal;
}
