//! Maps whose keys are looked up many times in each frame: tiles, letters and pairs of them.
//!
//! The maps of Rust's library are safe against keys that somebody chose to slow them down, which
//! takes longer than everything else that is done with a tile. These keys are small numbers out of
//! the game's own files.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A map with small keys.
pub type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// A set of small things.
pub type QuickSet<K> = HashSet<K, BuildHasherDefault<Mix>>;

/// Mixes numbers, each into those before it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mix(u64);

impl Mix {
    #[inline]
    fn add(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut number = [0; 8];
            number[..part.len()].copy_from_slice(part);
            self.add(u64::from_le_bytes(number));
        }
    }

    #[inline]
    fn write_u8(&mut self, number: u8) {
        self.add(number.into());
    }

    #[inline]
    fn write_u32(&mut self, number: u32) {
        self.add(number.into());
    }

    #[inline]
    fn write_i32(&mut self, number: i32) {
        self.add(number as u32 as u64);
    }

    #[inline]
    fn write_usize(&mut self, number: usize) {
        self.add(number as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        // A map looks at the lowest bits first, and a product mixes the highest best.
        self.0 ^ self.0 >> 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::BuildHasher;

    #[test]
    fn places_beside_each_other_go_to_different_parts_of_a_map() {
        let hasher = BuildHasherDefault::<Mix>::default();
        let mut used = QuickMap::<u64, u32>::default();
        for place in (0..64).flat_map(|y| (0..64).map(move |x: i32| [x, y])) {
            *used.entry(hasher.hash_one(place) % 4096).or_default() += 1;
        }
        // Chance alone would put about 7 on one of them.
        assert!(used.values().all(|count| *count < 16));
    }
}
