//! An instrument: three oscillators, a filter, three envelopes and two slow waves, and which
//! of them moves what.

use super::dial::{Dial, Unit};

/// How many oscillators there are.
pub const OSCILLATORS: usize = 3;
/// How many envelopes. The first is always how loud it is.
pub const ENVELOPES: usize = 3;
/// How many slow waves.
pub const LFOS: usize = 2;
/// How many points a wave has that was drawn by hand.
pub const POINTS: usize = 32;

/// The waves of an oscillator.
pub const WAVES: &[&str] =
    &["Sine", "Triangle", "Saw", "Square", "Organ", "Noise", "Chip noise", "Drawn", "Sample"];
/// The one of them that somebody drew.
pub const DRAWN: usize = 7;
/// The one of them that is a file.
pub const SAMPLE: usize = 8;

/// What can be synchronised with the beat. The first is not.
pub const RATES: &[&str] = &[
    "Free", "4 bars", "2 bars", "1 bar", "1/2", "1/4.", "1/4", "1/4T", "1/8.", "1/8", "1/8T",
    "1/16", "1/16T", "1/32", "1/64",
];

/// How many beats one of [`RATES`] lasts, in bars of four.
pub fn beats(rate: f32) -> Option<f32> {
    const BEATS: [f32; 15] = [
        0.0,
        16.0,
        8.0,
        4.0,
        2.0,
        1.5,
        1.0,
        2.0 / 3.0,
        0.75,
        0.5,
        1.0 / 3.0,
        0.25,
        1.0 / 6.0,
        0.125,
        0.0625,
    ];
    BEATS.get(rate as usize).copied().filter(|beats| *beats > 0.0)
}

/// Dials that belong together.
#[derive(Debug)]
pub struct Section {
    /// What it is called in a file.
    pub key: &'static str,
    /// What it is called on the screen.
    pub name: &'static str,
    /// What is in it.
    pub dials: &'static [Dial],
}

const fn part(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 1.0], Unit::Percent, does)
}

const fn time(key: &'static str, name: &'static str, start: f32, does: &'static str) -> Dial {
    Dial::new(key, name, [0.0, start, 10.0], Unit::Seconds, does).bent(4.0)
}

/// The dials of an oscillator, by their place in its section.
pub mod osc {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const ON: usize = 0;
    pub const WAVE: usize = 1;
    pub const SHAPE: usize = 2;
    pub const MIX: usize = 3;
    pub const LEVEL: usize = 4;
    pub const PAN: usize = 5;
    pub const TUNE: usize = 6;
    pub const FINE: usize = 7;
    pub const VOICES: usize = 8;
    pub const DETUNE: usize = 9;
    pub const SPREAD: usize = 10;
    pub const PHASE: usize = 11;
}

const OSC: &[Dial] = &[
    Dial::switch("on", "On", true, "Whether it is heard."),
    Dial::choice("wave", "Wave", WAVES, "What it sounds like before anything is done to it."),
    part("shape", "Shape", 0.0, "Changes the wave: how wide a square is, or how bright a sine."),
    Dial::choice(
        "mix",
        "Mix",
        &["Add", "FM", "Ring"],
        "Whether it is heard beside the one before it, or changes how that one sounds.",
    ),
    part("level", "Level", 0.8, "How loud it is, or how much it changes the one before it."),
    Dial::new("pan", "Pan", [-1.0, 0.0, 1.0], Unit::Side, "How far left or right it is."),
    Dial::new("tune", "Tune", [-48.0, 0.0, 48.0], Unit::Keys, "How many keys higher it is."),
    Dial::new("fine", "Fine", [-100.0, 0.0, 100.0], Unit::Cents, "A little higher or lower."),
    Dial::new("voices", "Voices", [1.0, 1.0, 7.0], Unit::Plain, "How many of it there are."),
    part("detune", "Detune", 0.2, "How far its voices are apart in pitch."),
    part("spread", "Spread", 0.5, "How far its voices are apart from left to right."),
    part("phase", "Phase", 0.0, "Where in its wave it begins."),
];

/// The dials of the filter.
pub mod filter {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const ON: usize = 0;
    pub const KIND: usize = 1;
    pub const CUTOFF: usize = 2;
    pub const PEAK: usize = 3;
    pub const DRIVE: usize = 4;
    pub const FOLLOW: usize = 5;
}

/// What a filter lets through.
pub const FILTERS: &[&str] = &["Low", "Low steep", "Band", "High", "Notch"];

const FILTER: &[Dial] = &[
    Dial::switch("on", "On", false, "Whether the sound goes through it."),
    Dial::choice("kind", "Kind", FILTERS, "What it lets through."),
    Dial::new(
        "cutoff",
        "Cutoff",
        [20.0, 20_000.0, 20_000.0],
        Unit::Hertz,
        "Where it begins to take away.",
    )
    .bent(4.0),
    part("peak", "Peak", 0.1, "How much what is at that place stands out."),
    part("drive", "Drive", 0.0, "How hard the sound is pushed into it."),
    part("follow", "Follow", 0.0, "How much it opens for higher keys."),
];

/// The dials of an envelope.
pub mod env {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const ATTACK: usize = 0;
    pub const HOLD: usize = 1;
    pub const DECAY: usize = 2;
    pub const SUSTAIN: usize = 3;
    pub const RELEASE: usize = 4;
    pub const CURVE: usize = 5;
}

const ENV: &[Dial] = &[
    time("attack", "Attack", 0.0, "How long it takes to be there."),
    time("hold", "Hold", 0.0, "How long it stays all the way up."),
    time("decay", "Decay", 0.3, "How long it falls after that."),
    part("sustain", "Sustain", 0.7, "Where it stays while the key is held."),
    time("release", "Release", 0.1, "How long it takes to be gone once the key is let go."),
    part("curve", "Curve", 0.5, "How much faster it falls at first."),
];

/// The dials of a slow wave.
pub mod lfo {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const WAVE: usize = 0;
    pub const SYNC: usize = 1;
    pub const RATE: usize = 2;
    pub const PHASE: usize = 3;
    pub const FADE: usize = 4;
    pub const ANEW: usize = 5;
}

/// The shapes of a slow wave.
pub const SLOW: &[&str] = &["Sine", "Triangle", "Rise", "Fall", "Square", "Steps", "Drift"];

const LFO: &[Dial] = &[
    Dial::choice("wave", "Wave", SLOW, "How it moves. Steps and Drift go anywhere."),
    Dial::choice("sync", "Sync", RATES, "How long it takes, in beats of the music."),
    Dial::new("rate", "Rate", [0.02, 4.0, 40.0], Unit::Hertz, "How fast it goes, if it is free.")
        .bent(3.0),
    part("phase", "Phase", 0.0, "Where it begins."),
    time("fade", "Fade", 0.0, "How long it takes until it does all it does."),
    Dial::switch("anew", "Anew", true, "Whether it begins again with every note."),
];

/// The dials of the pitch.
pub mod pitch {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const TUNE: usize = 0;
    pub const SWEEP: usize = 1;
    pub const TIME: usize = 2;
    pub const VIBRATO: usize = 3;
    pub const RATE: usize = 4;
    pub const GLIDE: usize = 5;
}

const PITCH: &[Dial] = &[
    Dial::new("tune", "Tune", [-48.0, 0.0, 48.0], Unit::Keys, "How many keys higher it all is."),
    Dial::new(
        "sweep",
        "Sweep",
        [-60.0, 0.0, 60.0],
        Unit::Keys,
        "How many keys away a note begins, before it slides to where it belongs.",
    ),
    time("time", "Time", 0.1, "How long that takes."),
    Dial::new("vibrato", "Vibrato", [0.0, 0.0, 200.0], Unit::Cents, "How far it trembles.")
        .bent(2.0),
    Dial::new("rate", "Rate", [0.5, 6.0, 40.0], Unit::Hertz, "How fast it trembles.").bent(2.0),
    time("glide", "Glide", 0.05, "How long a note that slides takes from the one before it."),
];

/// The dials of the arpeggio.
pub mod arp {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const ORDER: usize = 0;
    pub const RATE: usize = 1;
    pub const OCTAVES: usize = 2;
    pub const LENGTH: usize = 3;
}

const ARP: &[Dial] = &[
    Dial::choice(
        "order",
        "Order",
        &["Off", "Up", "Down", "Up and down", "Random"],
        "Plays the keys that are held one after another.",
    ),
    Dial {
        start: 11.0,
        low: 1.0,
        ..Dial::choice("rate", "Rate", RATES, "How long each of them has.")
    },
    Dial::new("octaves", "Octaves", [1.0, 1.0, 4.0], Unit::Plain, "How far up they go."),
    part("length", "Length", 0.8, "How much of its time each one is held."),
];

/// The dials of all of it.
pub mod whole {
    #![allow(missing_docs, reason = "their dials say what they are")]
    pub const KEYS: usize = 0;
    pub const VOLUME: usize = 1;
    pub const PAN: usize = 2;
    pub const TOUCH: usize = 3;
}

const WHOLE: &[Dial] = &[
    Dial::choice(
        "keys",
        "Keys",
        &["Many", "One", "Slide"],
        "Whether chords can be played, or one note, which can slide to the next.",
    ),
    Dial::new("volume", "Volume", [-60.0, -6.0, 12.0], Unit::Decibels, "How loud it is.").bent(0.5),
    Dial::new("pan", "Pan", [-1.0, 0.0, 1.0], Unit::Side, "How far left or right it is."),
    part("touch", "Touch", 0.7, "How much louder a note is that is struck harder."),
];

/// Where the sections of the oscillators, envelopes and slow waves begin.
pub const FIRST_OSC: usize = 0;
/// The section of the filter.
pub const FILTER_AT: usize = 3;
/// The section of the first envelope.
pub const FIRST_ENV: usize = 4;
/// The section of the first slow wave.
pub const FIRST_LFO: usize = 7;
/// The section of the pitch.
pub const PITCH_AT: usize = 9;
/// The section of the arpeggio.
pub const ARP_AT: usize = 10;
/// The section of all of it.
pub const WHOLE_AT: usize = 11;

/// Everything an instrument has.
pub const SECTIONS: [Section; 12] = [
    Section { key: "osc1", name: "Oscillator 1", dials: OSC },
    Section { key: "osc2", name: "Oscillator 2", dials: OSC },
    Section { key: "osc3", name: "Oscillator 3", dials: OSC },
    Section { key: "filter", name: "Filter", dials: FILTER },
    Section { key: "env1", name: "Loudness", dials: ENV },
    Section { key: "env2", name: "Envelope 2", dials: ENV },
    Section { key: "env3", name: "Envelope 3", dials: ENV },
    Section { key: "lfo1", name: "LFO 1", dials: LFO },
    Section { key: "lfo2", name: "LFO 2", dials: LFO },
    Section { key: "pitch", name: "Pitch", dials: PITCH },
    Section { key: "arp", name: "Arpeggio", dials: ARP },
    Section { key: "whole", name: "Instrument", dials: WHOLE },
];

const OFFSETS: [usize; SECTIONS.len() + 1] = {
    let mut offsets = [0; SECTIONS.len() + 1];
    let mut at = 0;
    while at < SECTIONS.len() {
        offsets[at + 1] = offsets[at] + SECTIONS[at].dials.len();
        at += 1;
    }
    offsets
};

/// How many dials there are in all.
pub const COUNT: usize = OFFSETS[SECTIONS.len()];

/// All of them, one after the other.
pub const DIALS: [Dial; COUNT] = {
    let mut dials = [OSC[0]; COUNT];
    let mut at = 0;
    while at < SECTIONS.len() {
        let mut dial = 0;
        while dial < SECTIONS[at].dials.len() {
            dials[OFFSETS[at] + dial] = SECTIONS[at].dials[dial];
            dial += 1;
        }
        at += 1;
    }
    dials
};
/// The same, at one place in memory.
static ALL: [Dial; COUNT] = DIALS;

/// One dial of an instrument, by its place among all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot(u8);

impl Spot {
    /// The one at a place in a section.
    pub const fn new(section: usize, dial: usize) -> Spot {
        Spot((OFFSETS[section] + dial) as u8)
    }

    /// All of them.
    pub fn all() -> impl Iterator<Item = Spot> {
        (0..COUNT as u8).map(Spot)
    }

    /// Its place among all of them.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Which section it is in.
    pub fn section(self) -> usize {
        OFFSETS.iter().rposition(|offset| *offset <= self.index()).unwrap_or(0)
    }

    /// What it is.
    pub fn dial(self) -> &'static Dial {
        &ALL[self.index()]
    }

    /// What it is called in a file, as `filter.cutoff`.
    pub fn key(self) -> String {
        format!("{}.{}", SECTIONS[self.section()].key, self.dial().key)
    }

    /// The one with such a name.
    pub fn with_key(key: &str) -> Option<Spot> {
        let (section, dial) = key.split_once('.')?;
        let section = SECTIONS.iter().position(|it| it.key == section)?;
        let dial = SECTIONS[section].dials.iter().position(|it| it.key == dial)?;
        Some(Spot::new(section, dial))
    }

    /// Whether something can move it while a note is heard.
    pub fn is_movable(self) -> bool {
        let is_start = |at: usize| at == osc::VOICES || at == osc::PHASE;
        !self.dial().is_stepped_by_words()
            && self.section() != ARP_AT
            && !(self.section() < OSCILLATORS && is_start(self.index() - OFFSETS[self.section()]))
    }
}

impl Dial {
    fn is_stepped_by_words(&self) -> bool {
        matches!(self.unit, Unit::Switch | Unit::Choice(_))
    }
}

/// What can move a dial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Start {
    /// An envelope, by its place.
    Env(u8),
    /// A slow wave, by its place.
    Lfo(u8),
    /// How hard the key was struck.
    Touch,
    /// How high the key is.
    Key,
    /// Something else for each note.
    Random,
}

impl Start {
    /// All of them, in the order they are shown in.
    pub const ALL: [Start; 8] = [
        Start::Env(0),
        Start::Env(1),
        Start::Env(2),
        Start::Lfo(0),
        Start::Lfo(1),
        Start::Touch,
        Start::Key,
        Start::Random,
    ];

    /// What it is called in a file.
    pub fn key(self) -> &'static str {
        match self {
            Start::Env(at) => ["env1", "env2", "env3"][usize::from(at).min(2)],
            Start::Lfo(at) => ["lfo1", "lfo2"][usize::from(at).min(1)],
            Start::Touch => "touch",
            Start::Key => "key",
            Start::Random => "random",
        }
    }

    /// What it is called on the screen.
    pub fn name(self) -> &'static str {
        match self {
            Start::Env(at) => ["Env 1", "Env 2", "Env 3"][usize::from(at).min(2)],
            Start::Lfo(at) => ["LFO 1", "LFO 2"][usize::from(at).min(1)],
            Start::Touch => "Touch",
            Start::Key => "Key",
            Start::Random => "Random",
        }
    }

    /// Whether it goes both ways, as a wave does.
    pub fn is_both_ways(self) -> bool {
        matches!(self, Start::Lfo(_) | Start::Key | Start::Random)
    }
}

/// What moves a dial, and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// What moves it.
    pub from: Start,
    /// What is moved.
    pub to: Spot,
    /// How much of a whole turn, from -1 to 1.
    pub amount: f32,
}

/// An instrument.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    /// What each dial is on, by [`Spot::index`].
    pub values: [f32; COUNT],
    /// What moves what.
    pub links: Vec<Link>,
    /// The waves that were drawn by hand, one for each oscillator.
    pub drawn: [[f32; POINTS]; OSCILLATORS],
    /// The files that oscillators play, from the folder of the song.
    pub samples: [String; OSCILLATORS],
}

impl Default for Patch {
    fn default() -> Patch {
        let mut values = DIALS.map(|dial| dial.start);
        for at in 1..OSCILLATORS {
            values[Spot::new(FIRST_OSC + at, osc::ON).index()] = 0.0;
        }
        // A drawn wave begins as a saw with a step in it, which is easy to change.
        let drawn = [std::array::from_fn(|at| 1.0 - at as f32 / (POINTS - 1) as f32 * 2.0); 3];
        Patch { values, links: Vec::new(), drawn, samples: Default::default() }
    }
}

impl Patch {
    /// What a dial is on.
    pub fn get(&self, spot: Spot) -> f32 {
        self.values[spot.index()]
    }

    /// Turns a dial.
    pub fn set(&mut self, spot: Spot, value: f32) {
        self.values[spot.index()] = spot.dial().keep(value);
    }

    /// The same, with a dial on something else. For instruments that are written down.
    #[must_use]
    pub fn with(mut self, section: usize, dial: usize, value: f32) -> Patch {
        self.set(Spot::new(section, dial), value);
        self
    }

    /// The same, with something that is moved.
    #[must_use]
    pub fn moved(mut self, from: Start, section: usize, dial: usize, amount: f32) -> Patch {
        self.link(from, Spot::new(section, dial), amount);
        self
    }

    /// What is in a section.
    pub fn section(&self, section: usize) -> &[f32] {
        &self.values[OFFSETS[section]..OFFSETS[section + 1]]
    }

    /// Whether a switch or anything else is not 0.
    pub fn is_on(&self, section: usize, dial: usize) -> bool {
        self.get(Spot::new(section, dial)) >= 0.5
    }

    /// Has something move a dial, or changes how far. Nothing at all takes it away.
    pub fn link(&mut self, from: Start, to: Spot, amount: f32) {
        let at = self.links.iter().position(|link| link.from == from && link.to == to);
        let amount = amount.clamp(-1.0, 1.0);
        match at {
            Some(at) if amount == 0.0 => _ = self.links.remove(at),
            Some(at) => self.links[at].amount = amount,
            None if amount != 0.0 => self.links.push(Link { from, to, amount }),
            None => {}
        }
    }

    /// Which files it needs.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.samples.iter().map(String::as_str).filter(|path| !path.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dial_is_found_by_its_name() {
        for spot in Spot::all() {
            assert_eq!(Spot::with_key(&spot.key()), Some(spot), "{}", spot.key());
            let dial = spot.dial();
            assert_eq!(dial.keep(dial.start), dial.start, "{} begins where it can't be", dial.key);
            assert!(dial.does.ends_with('.'), "{} says nothing", dial.key);
        }
        assert_eq!(Spot::with_key("filter.loudness"), None);
        assert_eq!(Spot::new(FILTER_AT, filter::CUTOFF).key(), "filter.cutoff");
        assert_eq!(Spot::new(WHOLE_AT, whole::TOUCH).section(), WHOLE_AT);
    }

    #[test]
    fn a_link_is_there_once() {
        let cutoff = Spot::new(FILTER_AT, filter::CUTOFF);
        let mut patch = Patch::default();
        patch.link(Start::Lfo(0), cutoff, 0.5);
        patch.link(Start::Lfo(0), cutoff, 3.0);
        assert_eq!(patch.links, [Link { from: Start::Lfo(0), to: cutoff, amount: 1.0 }]);
        patch.link(Start::Lfo(0), cutoff, 0.0);
        assert!(patch.links.is_empty());
    }
}
