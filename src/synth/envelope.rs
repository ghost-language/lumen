//! How an envelope goes, from its dials and the time. It remembers nothing, so what is drawn
//! of it is what is heard.

use super::patch::env::{ATTACK, CURVE, DECAY, HOLD, RELEASE, SUSTAIN};

/// Goes from 0 to 1, faster at first the more `curve` there is.
fn bend(part: f32, curve: f32) -> f32 {
    if curve <= 0.0 { part } else { 1.0 - (1.0 - part).powf(1.0 + curve * 5.0) }
}

/// How high it is, `seconds` after the key went down, as long as it is held.
pub fn held(dials: &[f32], seconds: f32) -> f32 {
    let mut left = seconds;
    if left < dials[ATTACK] {
        // A curve on the way up is less of one, or nothing would seem to rise.
        return bend(left / dials[ATTACK], dials[CURVE] * 0.3);
    }
    left -= dials[ATTACK];
    if left < dials[HOLD] {
        return 1.0;
    }
    left -= dials[HOLD];
    if left < dials[DECAY] {
        return 1.0 + (dials[SUSTAIN] - 1.0) * bend(left / dials[DECAY], dials[CURVE]);
    }
    dials[SUSTAIN]
}

/// How high it is, `seconds` after the key went down, which was let go after `until`.
pub fn level(dials: &[f32], seconds: f32, until: Option<f32>) -> f32 {
    let Some(until) = until.filter(|until| *until <= seconds) else { return held(dials, seconds) };
    let gone = seconds - until;
    if gone >= dials[RELEASE] {
        return 0.0;
    }
    held(dials, until) * (1.0 - bend(gone / dials[RELEASE], dials[CURVE]))
}

/// Whether nothing comes any more. One that has fallen to nothing doesn't rise again, whether
/// its key is held or not.
pub fn is_over(dials: &[f32], seconds: f32, until: Option<f32>) -> bool {
    let down = dials[ATTACK] + dials[HOLD] + dials[DECAY];
    until.is_some_and(|until| seconds >= until + dials[RELEASE])
        || (dials[SUSTAIN] <= 0.000_1 && seconds >= down)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_up_and_down_again() {
        let dials = [0.1, 0.1, 0.2, 0.5, 0.4, 0.0];
        for (seconds, until, high) in [
            (0.0, None, 0.0),
            (0.05, None, 0.5),
            (0.15, None, 1.0),
            (0.3, None, 0.75),
            (9.0, None, 0.5),
            (1.2, Some(1.0), 0.25),
            (1.5, Some(1.0), 0.0),
            (0.05, Some(0.05), 0.5),
        ] {
            let it = level(&dials, seconds, until);
            assert!((it - high).abs() < 0.001, "after {seconds} it is {it}, not {high}");
        }
        assert!(is_over(&dials, 1.4, Some(1.0)) && !is_over(&dials, 9.0, None));
        assert!(is_over(&[0.0, 0.0, 0.2, 0.0, 9.0, 0.5], 0.2, None), "a drum ends on its own");
    }
}
