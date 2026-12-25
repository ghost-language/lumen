//! A filter whose cutoff can be moved as fast as one likes: Vadim Zavalishin's, from *The Art
//! of VA Filter Design*.

use std::f32::consts::PI;

/// What it has to remember, for one channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    first: f32,
    second: f32,
}

/// What it is set to.
#[derive(Clone, Copy, Debug)]
pub struct Set {
    bend: f32,
    damp: f32,
    share: f32,
}

impl Set {
    /// With a cutoff in vibrations a second, and a peak from 0 to 1.
    pub fn new(cutoff: f32, peak: f32, rate: f32) -> Set {
        let bend = (PI * (cutoff / rate).clamp(0.000_1, 0.49)).tan();
        // A peak of 1 is as near as it gets to sounding on its own.
        let damp = 2.0 - 1.96 * peak.clamp(0.0, 1.0).sqrt();
        Set { bend, damp, share: 1.0 / (1.0 + bend * (bend + damp)) }
    }
}

impl Filter {
    /// What is low, in the middle and high of the next sample.
    pub fn split(&mut self, it: f32, set: Set) -> [f32; 3] {
        let high = (it - (set.damp + set.bend) * self.first - self.second) * set.share;
        let middle = set.bend * high + self.first;
        let low = set.bend * middle + self.second;
        self.first = set.bend * high + middle;
        self.second = set.bend * middle + low;
        [low, middle, high]
    }

    /// What one of [`super::patch::FILTERS`] leaves of the next sample.
    pub fn pass(&mut self, kind: usize, it: f32, set: Set) -> f32 {
        let [low, middle, high] = self.split(it, set);
        match kind {
            0 => low,
            1 => middle * set.damp.max(0.2),
            _ => high,
        }
    }
}

/// How much of a tone one of [`super::patch::FILTERS`] leaves. This is what is drawn.
pub fn response(kind: usize, cutoff: f32, peak: f32, tone: f32) -> f32 {
    let far = tone / cutoff;
    let damp = 2.0 - 1.96 * peak.clamp(0.0, 1.0).sqrt();
    let under = ((1.0 - far * far).powi(2) + (damp * far).powi(2)).sqrt().max(0.000_01);
    match kind {
        0 => 1.0 / under,
        1 => damp.max(0.2) * far / under,
        _ => far * far / under,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// How loud a tone is after something, when it was as loud as 1.
    fn left(tone: f32, mut pass: impl FnMut(f32) -> f32) -> f32 {
        let all = (0..24_000).map(|at| pass((at as f32 * tone / RATE * TAU).sin()));
        all.skip(12_000).fold(0.0, |most, it| it.abs().max(most))
    }

    #[test]
    fn what_is_drawn_of_a_filter_is_what_it_does() {
        for kind in 0..3 {
            for tone in [100.0, 1_000.0, 3_000.0] {
                let set = Set::new(1_000.0, 0.3, RATE);
                let mut filter = Filter::default();
                let heard = left(tone, |it| filter.pass(kind, it, set));
                let drawn = response(kind, 1_000.0, 0.3, tone);
                assert!((heard - drawn).abs() < 0.05, "{kind} at {tone}: {heard}, not {drawn}");
            }
        }
    }
}
