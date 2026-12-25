//! A filter whose cutoff can be moved as fast as one likes: Vadim Zavalishin's, from *The Art
//! of VA Filter Design*.

use std::f32::consts::{PI, TAU};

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

    /// What one of [`super::patch::FILTERS`] leaves of the next sample. The second one is only
    /// used by a steep one.
    pub fn pass(two: &mut [Filter; 2], kind: usize, it: f32, set: Set) -> f32 {
        let [low, middle, high] = two[0].split(it, set);
        match kind {
            0 => low,
            1 => two[1].split(
                low,
                Set { damp: 1.4, share: 1.0 / (1.0 + set.bend * (set.bend + 1.4)), ..set },
            )[0],
            2 => middle * set.damp.max(0.2),
            3 => high,
            _ => low + high,
        }
    }
}

/// How much of a tone one of [`super::patch::FILTERS`] leaves. This is what is drawn.
pub fn response(kind: usize, cutoff: f32, peak: f32, tone: f32) -> f32 {
    let far = tone / cutoff;
    let damp = 2.0 - 1.96 * peak.clamp(0.0, 1.0).sqrt();
    let under = |damp: f32| ((1.0 - far * far).powi(2) + (damp * far).powi(2)).sqrt().max(0.000_01);
    match kind {
        0 => 1.0 / under(damp),
        1 => 1.0 / under(damp) / under(1.4),
        2 => damp.max(0.2) * far / under(damp),
        3 => far * far / under(damp),
        _ => (1.0 - far * far).abs() / under(damp),
    }
}

/// One band of an equalizer: louder or quieter around a tone, below it, or above it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    over: [f32; 3],
    under: [f32; 2],
}

/// Which part a band is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Everything below.
    Below,
    /// What is around it.
    Around,
    /// Everything above.
    Above,
}

impl Band {
    /// Robert Bristow-Johnson's formulas, from his *Audio EQ Cookbook*.
    pub fn new(reach: Reach, tone: f32, decibels: f32, narrow: f32, rate: f32) -> Band {
        let turn = TAU * (tone / rate).clamp(0.000_1, 0.49);
        let (sin, cos) = turn.sin_cos();
        let loud = 10.0_f32.powf(decibels / 40.0);
        let (over, under) = if reach == Reach::Around {
            let wide = sin / (2.0 * narrow.max(0.05));
            (
                [1.0 + wide * loud, -2.0 * cos, 1.0 - wide * loud],
                [1.0 + wide / loud, -2.0 * cos, 1.0 - wide / loud],
            )
        } else {
            let way = if reach == Reach::Below { 1.0 } else { -1.0 };
            let wide = 2.0 * loud.sqrt() * sin / 2.0 * std::f32::consts::SQRT_2;
            let (more, less) = (loud + 1.0, (loud - 1.0) * way);
            (
                [
                    loud * (more - less * cos + wide),
                    2.0 * loud * way * ((loud - 1.0) - more * cos * way),
                    loud * (more - less * cos - wide),
                ],
                [
                    more + less * cos + wide,
                    -2.0 * way * ((loud - 1.0) + more * cos * way),
                    more + less * cos - wide,
                ],
            )
        };
        Band {
            over: over.map(|it| it / under[0]),
            under: [under[1] / under[0], under[2] / under[0]],
        }
    }

    /// Lets a sample through. `kept` is what it has to remember.
    pub fn pass(&self, kept: &mut [f32; 2], it: f32) -> f32 {
        let out = self.over[0] * it + kept[0];
        kept[0] = self.over[1] * it - self.under[0] * out + kept[1];
        kept[1] = self.over[2] * it - self.under[1] * out;
        out
    }

    /// How much of a tone it leaves.
    pub fn response(&self, tone: f32, rate: f32) -> f32 {
        let turn = TAU * tone / rate;
        let size = |first: f32, second: f32, third: f32| {
            let real = first + second * turn.cos() + third * (2.0 * turn).cos();
            let other = second * turn.sin() + third * (2.0 * turn).sin();
            (real * real + other * other).sqrt()
        };
        let [first, second, third] = self.over;
        size(first, second, third) / size(1.0, self.under[0], self.under[1]).max(0.000_01)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// How loud a tone is after something, when it was as loud as 1.
    fn left(tone: f32, mut pass: impl FnMut(f32) -> f32) -> f32 {
        let all = (0..24_000).map(|at| pass((at as f32 * tone / RATE * TAU).sin()));
        all.skip(12_000).fold(0.0, |most, it| it.abs().max(most))
    }

    #[test]
    fn what_is_drawn_of_a_filter_is_what_it_does() {
        for kind in 0..5 {
            for tone in [100.0, 1_000.0, 3_000.0] {
                let set = Set::new(1_000.0, 0.3, RATE);
                let mut two = [Filter::default(); 2];
                let heard = left(tone, |it| Filter::pass(&mut two, kind, it, set));
                let drawn = response(kind, 1_000.0, 0.3, tone);
                assert!((heard - drawn).abs() < 0.05, "{kind} at {tone}: {heard}, not {drawn}");
            }
        }
    }

    #[test]
    fn a_band_does_what_it_says() {
        for (reach, near, far) in [
            (Reach::Below, 40.0, 10_000.0),
            (Reach::Around, 1_000.0, 20.0),
            (Reach::Above, 12_000.0, 60.0),
        ] {
            for decibels in [-12.0, 6.0] {
                let band = Band::new(reach, 1_000.0, decibels, 1.0, RATE);
                let mut kept = [0.0; 2];
                let heard = 20.0 * left(near, |it| band.pass(&mut kept, it)).log10();
                assert!((heard - decibels).abs() < 0.4, "{reach:?} is {heard}, not {decibels}");
                let drawn = 20.0 * band.response(near, RATE).log10();
                assert!((heard - drawn).abs() < 0.2, "{reach:?} is drawn as {drawn}");
                let away = 20.0 * band.response(far, RATE).log10();
                assert!(away.abs() < 0.4, "{reach:?} changes {far} by {away}");
            }
        }
    }
}
