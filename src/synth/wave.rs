//! The waves of oscillators and the slow ones, each from where it is in itself, from 0 to 1.

use super::patch::{DRAWN, POINTS};
use super::scatter;
use std::f32::consts::TAU;
use std::sync::LazyLock;

/// Takes the sharp edge from a jump, which would otherwise be heard as tones that nobody
/// plays. `step` is how far the wave goes with each sample.
fn edge(place: f32, step: f32) -> f32 {
    if place < step {
        let near = place / step;
        near + near - near * near - 1.0
    } else if place > 1.0 - step {
        let near = (place - 1.0) / step;
        near * near + near + near + 1.0
    } else {
        0.0
    }
}

fn saw(place: f32, step: f32) -> f32 {
    2.0 * place - 1.0 - edge(place, step)
}

fn wrap(place: f32) -> f32 {
    place - place.floor()
}

/// After how many steps the noise of an old machine comes again.
const FEW: [i64; 7] = [64, 48, 32, 24, 16, 12, 8];

fn chip(step: i64) -> f32 {
    if scatter(step, 7) > 0.0 { 0.8 } else { -0.8 }
}

/// What each of them is around, as so few steps are seldom even.
static MIDDLES: LazyLock<[f32; 7]> =
    LazyLock::new(|| FEW.map(|few| (0..few).map(chip).sum::<f32>() / few as f32));

/// One of [`super::patch::WAVES`] at a place. `shape` changes it, and `cycle` is how often it
/// has been through, which noise needs.
pub fn at(
    wave: usize,
    place: f32,
    step: f32,
    shape: f32,
    cycle: i64,
    drawn: &[f32; POINTS],
) -> f32 {
    match wave {
        // It bends itself, which makes it as bright as a saw.
        0 => {
            let turn = place * TAU;
            if shape > 0.0 { (turn + shape * 2.0 * turn.sin()).sin() } else { turn.sin() }
        }
        // Its top moves to one side, until it is a saw.
        1 => {
            let top = 0.5 + shape * (0.5 - step.min(0.25)).max(0.0) * 0.98;
            let place = wrap(place + top / 2.0);
            if place < top {
                place / top * 2.0 - 1.0
            } else {
                1.0 - (place - top) / (1.0 - top) * 2.0
            }
        }
        // Another one gets in between.
        2 => {
            let one = saw(place, step);
            if shape > 0.0 {
                (one + shape * saw(wrap(place + 0.5), step)) / (1.0 + shape * 0.5)
            } else {
                one
            }
        }
        3 => {
            let wide = 0.5 - shape * 0.47;
            // What is left of it in the middle would push the speakers to one side.
            let middle = 2.0 * wide - 1.0;
            let after = if place < wide { place - wide + 1.0 } else { place - wide };
            let up = if place < wide { 1.0 } else { -1.0 };
            up + edge(place, step) - edge(after, step) - middle
        }
        // The pipes of an organ, of which the higher ones get louder.
        4 => {
            let turn = place * TAU;
            let high = 0.15 + shape * 0.85;
            let pipes = [
                (1.0, 1.0),
                (2.0, 0.6),
                (3.0, 0.5 * high),
                (4.0, 0.5 * high),
                (6.0, 0.4 * high),
                (8.0, 0.4 * high),
            ];
            pipes
                .iter()
                .filter(|(times, _)| times * step < 0.45)
                .map(|(times, loud)| (turn * times).sin() * loud)
                .sum::<f32>()
                / 2.2
        }
        // As coarse as the key is low.
        5 => {
            let fine = place * 16.0;
            let first = cycle * 16 + fine as i64;
            let (from, to) = (scatter(first, 1), scatter(first + 1, 1));
            from + (to - from) * (fine.fract() * (1.0 - shape)).min(1.0)
        }
        // The same few steps again and again, as old machines had it.
        6 => {
            let few = (shape * 6.0).round() as usize % FEW.len();
            let first = (cycle * 8 + (place * 8.0) as i64).rem_euclid(FEW[few]);
            chip(first) - MIDDLES[few]
        }
        DRAWN => {
            let fine = place * POINTS as f32;
            let first = fine as usize % POINTS;
            let (from, to) = (drawn[first], drawn[(first + 1) % POINTS]);
            from + (to - from) * fine.fract() * shape
        }
        _ => 0.0,
    }
}

/// One of [`super::patch::SLOW`], after so many turns, from -1 to 1.
pub fn slow(wave: usize, turns: f64, seed: u32) -> f32 {
    let cycle = turns.floor();
    let place = (turns - cycle) as f32;
    let cycle = cycle as i64;
    match wave {
        0 => (place * TAU).sin(),
        1 => 1.0 - 4.0 * (wrap(place + 0.25) - 0.5).abs(),
        2 => place * 2.0 - 1.0,
        3 => 1.0 - place * 2.0,
        4 => {
            if place < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        5 => scatter(cycle, seed),
        _ => {
            let (from, to) = (scatter(cycle, seed), scatter(cycle + 1, seed));
            from + (to - from) * place * place * (3.0 - 2.0 * place)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::patch::{SAMPLE, WAVES};

    #[test]
    fn a_wave_stays_where_it_belongs() {
        let drawn = std::array::from_fn(|at| if at % 2 == 0 { 1.0 } else { -1.0 });
        for (wave, name) in WAVES.iter().enumerate().take(SAMPLE) {
            for shape in [0.0, 0.3, 1.0] {
                let step = 0.01;
                let mut sum = 0.0;
                for at in 0..2_000 {
                    let turns = at as f32 * step;
                    let it = self::at(wave, turns.fract(), step, shape, turns as i64, &drawn);
                    assert!(it.abs() <= 2.0, "{name} with {shape} is {it}");
                    sum += it;
                }
                let middle = sum / 2_000.0;
                assert!(middle.abs() < 0.13, "{} with {shape} is around {middle}", name);
            }
        }
    }

    #[test]
    fn a_slow_wave_goes_all_the_way() {
        for wave in 0..5 {
            let all = (0..400).map(|at| slow(wave, f64::from(at) / 100.0, 1));
            let (low, high) =
                all.fold((0.0_f32, 0.0_f32), |(low, high), it| (low.min(it), high.max(it)));
            assert!(low < -0.95 && high > 0.95, "{wave} goes from {low} to {high}");
        }
        assert_eq!(slow(5, 3.1, 9), slow(5, 3.9, 9), "a step is level");
        assert!((slow(6, 3.999, 9) - slow(6, 4.001, 9)).abs() < 0.01, "drifting never jumps");
    }
}
