//! Which key of those that are held comes next in an arpeggio.

use super::scatter;

/// The key of a step, of the keys that are held, which go up over some octaves. The orders are
/// those of the dial: 1 is up, 2 down, 3 up and down, and 4 any.
pub fn key(held: &[u8], order: usize, octaves: usize, step: i64) -> Option<u8> {
    if held.is_empty() {
        return None;
    }
    let count = (held.len() * octaves.max(1)) as i64;
    let place = match order {
        2 => count - 1 - step.rem_euclid(count),
        3 if count > 1 => {
            let there_and_back = step.rem_euclid(2 * count - 2);
            if there_and_back < count { there_and_back } else { 2 * count - 2 - there_and_back }
        }
        4 => ((scatter(step, 3) + 1.0) / 2.0 * count as f32) as i64 % count,
        _ => step.rem_euclid(count),
    } as usize;
    let mut held = held.to_vec();
    held.sort_unstable();
    let key = usize::from(held[place % held.len()]) + place / held.len() * 12;
    Some(key.min(127) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_goes_its_way() {
        let row = |order, octaves| -> Vec<u8> {
            (0..6).filter_map(|step| key(&[64, 60, 67], order, octaves, step)).collect()
        };
        assert_eq!(row(1, 1), [60, 64, 67, 60, 64, 67]);
        assert_eq!(row(2, 1), [67, 64, 60, 67, 64, 60]);
        assert_eq!(row(3, 1), [60, 64, 67, 64, 60, 64]);
        assert_eq!(row(1, 2), [60, 64, 67, 72, 76, 79]);
        assert!(row(4, 2).iter().all(|key| [60, 64, 67, 72, 76, 79].contains(key)));
        assert_eq!(key(&[], 1, 1, 0), None);
    }
}
