//! Sounds and music that are played from what they are made of: instruments, notes and
//! effects. The editor and the games use the same code, so a game sounds as it did when it
//! was made.
//!
//! ```text
//! a .sound or .song → file → Song → Player → Voice, Effect → two channels
//! ```
//!
//! It is small on purpose: an instrument has five parts and five effects, each with four knobs.
//! Nothing here knows of Rune, of files or of the speakers.

pub mod dial;
pub mod effect;
pub mod envelope;
pub mod file;
pub mod filter;
pub mod patch;
pub mod player;
pub mod song;
pub mod voice;
pub mod wave;

pub use dial::{Dial, Unit};
pub use effect::Kind;
pub use patch::Patch;
pub use player::{Player, render, render_into};
pub use song::{Clip, Effect, Instrument, Note, Pad, Pattern, Song, Track};

/// How many ticks a beat has. A sixteenth is 24 of them, and a triplet of eighths 32.
pub const BEAT: u32 = 96;

/// How many ticks a bar has.
pub const BAR: u32 = 4 * BEAT;

/// How much sound is kept ready for the speakers. A computer that is busy for longer than this
/// is heard as a crackle, and a key that is pressed is heard this much later.
pub const AHEAD: std::time::Duration = std::time::Duration::from_millis(50);

/// How many samples are made at once. What moves a sound is asked for once in each such block,
/// and goes in a straight line between two.
pub const BLOCK: usize = 32;

/// How many vibrations a second a key has: 69 is the A at 440 Hz, and 60 the C in the middle.
pub fn frequency(key: f32) -> f32 {
    440.0 * ((key - 69.0) / 12.0).exp2()
}

/// How much louder so many decibels are.
pub fn gain(decibels: f32) -> f32 {
    if decibels <= -60.0 { 0.0 } else { 10.0_f32.powf(decibels / 20.0) }
}

/// Numbers that look random, and are the same ones each time.
#[derive(Clone, Copy, Debug)]
pub struct Chance(u32);

impl Chance {
    /// Begins a row of them.
    pub fn new(seed: u32) -> Chance {
        Chance(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    /// The next one, from 0 to 1.
    pub fn part(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    /// The next one, from -1 to 1.
    pub fn side(&mut self) -> f32 {
        self.part() * 2.0 - 1.0
    }
}

/// The random number that belongs to a place, from -1 to 1.
pub fn scatter(place: i64, seed: u32) -> f32 {
    let mut it = (place as u32).wrapping_mul(0x85eb_ca6b) ^ seed.wrapping_mul(0xc2b2_ae35);
    it = (it ^ (it >> 15)).wrapping_mul(0x2c1b_3c6d);
    it = (it ^ (it >> 12)).wrapping_mul(0x297a_2d39);
    ((it ^ (it >> 15)) >> 8) as f32 / (1 << 23) as f32 - 1.0
}
