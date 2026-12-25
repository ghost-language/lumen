//! What can be done to music with one finger while it plays, as if somebody held the tape.

use super::filter::{Filter, Set};

/// Something that is done to all that is heard, for as long as it is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trick {
    /// The tape comes to a stop, and starts again when it is let go.
    Stop,
    /// What was heard just now comes again and again.
    Stutter,
    /// What was heard goes backwards.
    Backwards,
    /// As if it was heard from under water, or from the next room.
    Under,
}

impl Trick {
    /// All of them.
    pub const ALL: [Trick; 4] = [Trick::Stop, Trick::Stutter, Trick::Backwards, Trick::Under];

    /// What it is called in a program.
    pub fn key(self) -> &'static str {
        match self {
            Trick::Stop => "stop",
            Trick::Stutter => "stutter",
            Trick::Backwards => "backwards",
            Trick::Under => "under",
        }
    }
}

/// How many seconds a tape needs to stop.
const STOPS: f32 = 0.9;
/// How many samples are kept, which are about five seconds.
const KEPT: usize = 1 << 18;
/// The highest tone that is heard under water, and the one when nothing is held back.
const DEEP: f32 = 420.0;
const OPEN: f32 = 18_000.0;

/// Does the tricks, and keeps what they need.
pub struct Tricks {
    /// The one that is held.
    pub held: Option<Trick>,
    /// The one that is heard, which fades when it is let go.
    heard: Option<Trick>,
    kept: Vec<[f32; 2]>,
    at: usize,
    /// How far behind it reads, and for how long it has done so, in samples.
    behind: f32,
    since: f32,
    wet: f32,
    tone: f32,
    low: [[Filter; 2]; 2],
}

impl Default for Tricks {
    fn default() -> Tricks {
        Tricks {
            held: None,
            heard: None,
            kept: Vec::new(),
            at: 0,
            behind: 0.0,
            since: 0.0,
            wet: 0.0,
            tone: OPEN,
            low: Default::default(),
        }
    }
}

impl Tricks {
    /// How far a tape has slowed down, from 1 at its speed to 0. It is for a picture of it.
    pub fn speed(&self, rate: f32) -> f32 {
        match self.heard {
            Some(Trick::Stop) => 1.0 - (self.since / rate / STOPS).min(1.0) * self.wet,
            Some(Trick::Backwards) => 1.0 - 2.0 * self.wet,
            _ => 1.0,
        }
    }

    /// Lets some samples through. `beat` is how many seconds a beat has.
    pub fn pass(&mut self, both: &mut [[f32; 2]], beat: f32, rate: f32) {
        if self.kept.is_empty() {
            // Most songs are never held, so nothing is kept for them before that.
            if self.held.is_none() {
                return;
            }
            self.kept = vec![[0.0; 2]; KEPT];
        }
        if self.held.is_some() && self.held != self.heard {
            (self.heard, self.behind, self.since) = (self.held, 0.0, 0.0);
            self.wet = 0.0;
        }
        let is_under = self.held == Some(Trick::Under);
        let goal = if is_under { DEEP } else { OPEN };
        self.tone += (goal - self.tone) * (1.0 - (-(both.len() as f32) / (0.12 * rate)).exp());
        let set = Set::new(self.tone, 0.15, rate);
        let share = 1.0 - (-1.0 / (0.006 * rate)).exp();
        for frame in both {
            self.at = (self.at + 1) % KEPT;
            self.kept[self.at] = *frame;
            if self.tone < OPEN * 0.98 {
                for (it, two) in frame.iter_mut().zip(&mut self.low) {
                    *it = Filter::pass(two, 1, *it, set);
                }
            }
            let goal = if self.held.is_some() && !is_under { 1.0 } else { 0.0 };
            self.wet += (goal - self.wet) * share;
            if self.wet < 0.000_1 && goal == 0.0 {
                self.heard = self.held;
                continue;
            }
            self.since += 1.0;
            match self.heard {
                Some(Trick::Stop) => self.behind += (self.since / rate / STOPS).min(1.0),
                Some(Trick::Backwards) => self.behind += 2.0,
                Some(Trick::Stutter) => {
                    let long = (beat / 4.0 * rate).max(64.0);
                    self.behind = (self.since / long).floor() * long;
                }
                _ => {}
            }
            let behind = self.behind.min(KEPT as f32 - 2.0);
            let (whole, rest) = (behind as usize, behind.fract());
            let near = self.kept[(self.at + KEPT - whole) % KEPT];
            let far = self.kept[(self.at + KEPT - whole - 1) % KEPT];
            // A tape that stands still is silent, also if it stopped where it was loud.
            let loud = if self.heard == Some(Trick::Stop) {
                (6.0 * (1.0 - self.since / rate / STOPS)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            for side in 0..2 {
                let it = (near[side] + (far[side] - near[side]) * rest) * loud;
                frame[side] += (it - frame[side]) * self.wet;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// A tone that goes through a trick from its second second on.
    fn through(trick: Trick, tone: f32) -> Vec<f32> {
        let mut tricks = Tricks { kept: vec![[0.0; 2]; KEPT], ..Tricks::default() };
        let turn = |at: usize| (at as f32 / RATE * tone * std::f32::consts::TAU).sin();
        let mut all: Vec<_> = (0..96_000).map(|at| [turn(at); 2]).collect();
        for (at, block) in all.chunks_mut(32).enumerate() {
            tricks.held = (at * 32 >= 48_000).then_some(trick);
            tricks.pass(block, 0.5, RATE);
        }
        all.into_iter().map(|it| it[0]).collect()
    }

    fn loud(part: &[f32]) -> f32 {
        part.iter().fold(0.0, |most, it| it.abs().max(most))
    }

    fn turns(part: &[f32]) -> usize {
        part.windows(2).filter(|it| it[0] <= 0.0 && it[1] > 0.0).count()
    }

    #[test]
    fn a_tape_slows_down_until_it_is_silent() {
        let all = through(Trick::Stop, 440.0);
        assert!((99..=101).contains(&turns(&all[12_000..22_910])));
        assert!(turns(&all[60_000..70_910]) < 80);
        assert!(loud(&all[93_000..]) < 0.01);
    }

    #[test]
    fn the_others_do_what_they_say() {
        let under = through(Trick::Under, 6_000.0);
        assert!(loud(&under[..40_000]) > 0.9 && loud(&under[90_000..]) < 0.1);
        let again = through(Trick::Stutter, 437.0);
        let long = 6_000;
        let same = (80_000..80_100).all(|at| (again[at] - again[at + long]).abs() < 0.01);
        assert!(same, "it isn't the same again");
        assert!(loud(&through(Trick::Backwards, 440.0)[60_000..]) > 0.9);
    }

    #[test]
    fn nothing_is_left_of_it() {
        let mut tricks = Tricks { held: Some(Trick::Stop), ..Tricks::default() };
        let mut some = [[0.5; 2]; 32];
        tricks.pass(&mut some, 0.5, RATE);
        tricks.held = None;
        for _ in 0..200 {
            tricks.pass(&mut [[0.5; 2]; 32], 0.5, RATE);
        }
        let mut some = [[0.5; 2]; 32];
        tricks.pass(&mut some, 0.5, RATE);
        assert_eq!(some, [[0.5; 2]; 32]);
    }
}
