//! How loud a note is while it goes on, from its dials and the time. It remembers nothing, so
//! what is drawn of it is what is heard.

use super::patch::loudness::{ATTACK, DECAY, RELEASE, SUSTAIN};

/// Goes from 0 to 1, faster at first.
fn bend(part: f32, times: f32) -> f32 {
    1.0 - (1.0 - part).powf(times)
}

/// How high it is, `seconds` after the key went down, as long as it is held.
pub fn held(dials: &[f32], seconds: f32) -> f32 {
    if seconds < dials[ATTACK] {
        return bend(seconds / dials[ATTACK], 1.5);
    }
    let gone = seconds - dials[ATTACK];
    if gone < dials[DECAY] {
        return 1.0 + (dials[SUSTAIN] - 1.0) * bend(gone / dials[DECAY], 3.0);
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
    held(dials, until) * (1.0 - bend(gone / dials[RELEASE], 3.0))
}

/// Whether nothing comes any more. One that has fallen to nothing doesn't rise again, whether
/// its key is held or not.
pub fn is_over(dials: &[f32], seconds: f32, until: Option<f32>) -> bool {
    until.is_some_and(|until| seconds >= until + dials[RELEASE])
        || (dials[SUSTAIN] <= 0.000_1 && seconds >= dials[ATTACK] + dials[DECAY])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_up_and_down_again() {
        let dials = [0.1, 0.2, 0.5, 0.4];
        for (seconds, until, high) in [
            (0.0, None, 0.0),
            (0.1, None, 1.0),
            (0.2, None, 0.5625),
            (9.0, None, 0.5),
            (1.2, Some(1.0), 0.0625),
            (1.4, Some(1.0), 0.0),
            (0.1, Some(0.1), 1.0),
        ] {
            let it = level(&dials, seconds, until);
            assert!((it - high).abs() < 0.001, "after {seconds} it is {it}, not {high}");
        }
        assert!(is_over(&dials, 1.4, Some(1.0)) && !is_over(&dials, 9.0, None));
        assert!(is_over(&[0.0, 0.2, 0.0, 9.0], 0.2, None), "a drum ends on its own");
    }
}
