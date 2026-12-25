//! What can be turned: how far, in what, and how it is written. An instrument and an effect
//! are both made of these, and so are the editor's knobs and what is in a file.

/// What the number of a dial means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    /// A number and nothing else.
    Plain,
    /// 1 is all of it.
    Percent,
    /// Vibrations a second.
    Hertz,
    /// How long.
    Seconds,
    /// Keys of a piano.
    Keys,
    /// How loud.
    Decibels,
    /// On or off.
    Switch,
    /// How long, in time with the music: one of [`TIMES`].
    Beats,
    /// One of these.
    Choice(&'static [&'static str]),
}

/// The times that go with the music, and how many beats each of them has.
pub const TIMES: [(&str, f32); 9] = [
    ("1/32", 0.125),
    ("1/16", 0.25),
    ("1/8T", 1.0 / 3.0),
    ("1/8", 0.5),
    ("1/8.", 0.75),
    ("1/4", 1.0),
    ("1/4.", 1.5),
    ("1/2", 2.0),
    ("1/1", 4.0),
];

/// Something that can be turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    /// What it is called in a file.
    pub key: &'static str,
    /// What it is called on the screen.
    pub name: &'static str,
    /// What it does, in a sentence.
    pub does: &'static str,
    /// The least it can be.
    pub low: f32,
    /// The most it can be.
    pub high: f32,
    /// What it is before anybody turns it.
    pub start: f32,
    /// What the number means.
    pub unit: Unit,
    /// How much finer it is at its lower end: 1 is even.
    pub bend: f32,
}

impl Dial {
    /// One from `low` to `high`, as fine everywhere.
    pub const fn new(
        key: &'static str,
        name: &'static str,
        range: [f32; 3],
        unit: Unit,
        does: &'static str,
    ) -> Dial {
        let [low, start, high] = range;
        Dial { key, name, does, low, high, start, unit, bend: 1.0 }
    }

    /// One that is finer at its lower end, as ears are.
    pub const fn bent(mut self, bend: f32) -> Dial {
        self.bend = bend;
        self
    }

    /// One of several words.
    pub const fn choice(
        key: &'static str,
        name: &'static str,
        words: &'static [&'static str],
        does: &'static str,
    ) -> Dial {
        let high = words.len() as f32 - 1.0;
        Dial { key, name, does, low: 0.0, high, start: 0.0, unit: Unit::Choice(words), bend: 1.0 }
    }

    /// On or off.
    pub const fn switch(
        key: &'static str,
        name: &'static str,
        is_on: bool,
        does: &'static str,
    ) -> Dial {
        let start = if is_on { 1.0 } else { 0.0 };
        Dial { key, name, does, low: 0.0, high: 1.0, start, unit: Unit::Switch, bend: 1.0 }
    }

    /// Whether it is one of some words, or on and off, and not a knob.
    pub fn is_word(&self) -> bool {
        matches!(self.unit, Unit::Switch | Unit::Choice(_))
    }

    /// Whether it only stops at some places.
    pub fn is_stepped(&self) -> bool {
        matches!(self.unit, Unit::Switch | Unit::Choice(_) | Unit::Keys | Unit::Beats)
            || (self.unit == Unit::Plain && self.high > 1.0)
    }

    /// A number that it can have.
    pub fn keep(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.start;
        }
        let value = value.clamp(self.low, self.high);
        if self.is_stepped() { value.round() } else { value }
    }

    /// How far it is turned, from 0 to 1.
    pub fn part(&self, value: f32) -> f32 {
        let part = (value - self.low) / (self.high - self.low);
        part.clamp(0.0, 1.0).powf(1.0 / self.bend)
    }

    /// What it is when it is turned so far.
    pub fn at(&self, part: f32) -> f32 {
        let part = part.clamp(0.0, 1.0);
        // Most are even, and this is asked for in every block.
        let part = if self.bend == 1.0 { part } else { part.powf(self.bend) };
        self.low + (self.high - self.low) * part
    }

    /// The word it is on, if it is one of words.
    pub fn word(&self, value: f32) -> Option<&'static str> {
        let at = value.max(0.0) as usize;
        match self.unit {
            Unit::Choice(words) => words.get(at).copied(),
            Unit::Beats => TIMES.get(at).map(|(name, _)| *name),
            _ => None,
        }
    }

    /// Which of its words this is, if it has some.
    pub fn place(&self, is_it: impl Fn(&str) -> bool) -> Option<f32> {
        let at = match self.unit {
            Unit::Choice(words) => words.iter().position(|word| is_it(word)),
            Unit::Beats => TIMES.iter().position(|(name, _)| is_it(name)),
            _ => None,
        };
        at.map(|at| at as f32)
    }

    /// How it is written for a person.
    pub fn write(&self, value: f32) -> String {
        // No sign before nothing.
        let value = if value.abs() < 0.000_5 { 0.0 } else { value };
        let sign = if value > 0.0 { "+" } else { "" };
        match self.unit {
            Unit::Plain => format!("{}", (value * 100.0).round() / 100.0),
            Unit::Percent => format!("{:.0} %", value * 100.0),
            Unit::Hertz if value >= 1000.0 => format!("{:.1} kHz", value / 1000.0),
            Unit::Hertz if value >= 20.0 => format!("{value:.0} Hz"),
            Unit::Hertz => format!("{value:.2} Hz"),
            Unit::Seconds if value >= 1.0 => format!("{value:.2} s"),
            Unit::Seconds if value >= 0.01 || value == 0.0 => format!("{:.0} ms", value * 1000.0),
            Unit::Seconds => format!("{:.1} ms", value * 1000.0),
            Unit::Keys => format!("{sign}{value:.0} st"),
            Unit::Decibels if value <= -60.0 => "−∞ dB".to_owned(),
            Unit::Decibels => format!("{sign}{value:.1} dB").replace('-', "−"),
            Unit::Switch => if value >= 0.5 { "On" } else { "Off" }.to_owned(),
            Unit::Choice(_) | Unit::Beats => self.word(value).unwrap_or_default().to_owned(),
        }
    }

    /// The number that somebody typed, in the unit that it is shown in.
    pub fn read(&self, text: &str) -> Option<f32> {
        let text = text.trim().to_lowercase().replace('−', "-").replace(',', ".");
        if matches!(self.unit, Unit::Choice(_) | Unit::Beats) {
            return self.place(|word| word.to_lowercase() == text);
        }
        let end = text
            .find(|it: char| !(it.is_ascii_digit() || matches!(it, '.' | '-' | '+')))
            .unwrap_or(text.len());
        let (number, unit) = (text[..end].parse::<f32>().ok(), text[end..].trim());
        let value = match (self.unit, unit) {
            (Unit::Percent, _) => number? / 100.0,
            (Unit::Hertz, unit) if unit.starts_with('k') => number? * 1000.0,
            // What is shown in thousandths is typed in them.
            (Unit::Seconds, "s") => number?,
            (Unit::Seconds, _) => number? / 1000.0,
            _ => number?,
        };
        Some(self.keep(value))
    }

    /// What a word is called in a file.
    pub fn key_of(word: &str) -> String {
        word.to_lowercase().replace(' ', "-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUTOFF: Dial =
        Dial::new("cutoff", "Cutoff", [20.0, 20_000.0, 20_000.0], Unit::Hertz, "").bent(4.0);

    #[test]
    fn turning_goes_both_ways() {
        for value in [20.0, 440.0, 9_000.0, 20_000.0] {
            let back = CUTOFF.at(CUTOFF.part(value));
            assert!((back - value).abs() < value * 0.001, "{value} came back as {back}");
        }
        assert!(CUTOFF.at(0.5) < 2_000.0, "the lower half is the finer one");
    }

    #[test]
    fn what_is_shown_can_be_typed() {
        let time = Dial::new("attack", "Attack", [0.0, 0.0, 10.0], Unit::Seconds, "").bent(3.0);
        let level = Dial::new("volume", "Volume", [-60.0, 0.0, 6.0], Unit::Decibels, "");
        for (dial, value) in
            [(CUTOFF, 440.0), (CUTOFF, 1_500.0), (time, 0.25), (time, 2.5), (level, -6.5)]
        {
            let text = dial.write(value);
            let read = dial.read(&text).unwrap_or_else(|| panic!("`{text}` isn't read"));
            assert!((read - value).abs() < 0.001 * value.abs().max(1.0), "`{text}` is {read}");
        }
        let echo = Dial::new("time", "Time", [0.0, 3.0, 8.0], Unit::Beats, "");
        assert_eq!((echo.write(3.0).as_str(), echo.read("1/8T")), ("1/8", Some(2.0)));
        assert_eq!(CUTOFF.read("loud"), None);
        assert_eq!(CUTOFF.read("99999"), Some(20_000.0));
    }
}
