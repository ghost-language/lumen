//! The fonts that can be chosen: one for the interface, one for code, one for what a game prints
//! and one for the terminal. Until one is, they are the two that come with the app.

use rune::TextStyle;
use std::sync::OnceLock;

use rune::text::{InstalledFamily, installed_families};
use rune::tok::Family;
use studio_core::{Letters, Settings};

use crate::theme::{CODE, FAMILIES};

/// The least and the most that letters can be made, and how tall a line can be for its letters.
pub const SIZES: [f32; 2] = [10.0, 20.0];
const LINES: [f32; 2] = [1.2, 2.2];
/// The same in a terminal, where pictures that are made of letters need lines that touch.
const LINES_OF_TERMINAL: [f32; 2] = [1.0, 2.2];
/// How tall a line of the terminal is until somebody says so.
const LINE_OF_TERMINAL: f32 = 1.4;

/// What a font is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Interface,
    Code,
    Output,
    Terminal,
}

impl Use {
    /// Those on the page of fonts. The terminal has its own on its page.
    pub const TOGETHER: [Use; 3] = [Use::Interface, Use::Code, Use::Output];

    pub fn name(self) -> &'static str {
        match self {
            Use::Interface => "Interface",
            Use::Code => "Code",
            Use::Output => "Output",
            Use::Terminal => "Terminal",
        }
    }

    pub fn letters(self, settings: &Settings) -> &Letters {
        match self {
            Use::Interface => &settings.interface_letters,
            Use::Code => &settings.code_letters,
            Use::Output => &settings.output_letters,
            Use::Terminal => &settings.terminal_letters,
        }
    }

    pub fn letters_mut(self, settings: &mut Settings) -> &mut Letters {
        match self {
            Use::Interface => &mut settings.interface_letters,
            Use::Code => &mut settings.code_letters,
            Use::Output => &mut settings.output_letters,
            Use::Terminal => &mut settings.terminal_letters,
        }
    }

    /// The font it has.
    pub fn family(self, settings: &Settings) -> &str {
        match (&self.letters(settings).family, self) {
            (Some(family), _) => family,
            (None, Use::Interface) => FAMILIES.0,
            (None, Use::Code) => FAMILIES.1,
            (None, Use::Output) => Use::Code.family(settings),
            (None, Use::Terminal) => Use::Output.family(settings),
        }
    }

    /// What it has until another is chosen, in words.
    pub fn standard(self) -> &'static str {
        match self {
            Use::Interface => "Inter (default)",
            Use::Code => "JetBrains Mono (default)",
            Use::Output => "Same as code",
            Use::Terminal => "Same as output",
        }
    }

    /// The least and the most that a line can be.
    pub fn lines(self) -> [f32; 2] {
        if self == Use::Terminal { LINES_OF_TERMINAL } else { LINES }
    }

    /// How tall a line is for its letters.
    pub fn line(self, settings: &Settings) -> f32 {
        let [least, most] = self.lines();
        let own =
            if self == Use::Terminal { LINE_OF_TERMINAL } else { CODE.line_height / CODE.size };
        self.letters(settings).line.map_or(own, |line| line.clamp(least, most))
    }

    fn size(self, settings: &Settings) -> f32 {
        match self.letters(settings).size {
            Some(size) => size.clamp(SIZES[0], SIZES[1]),
            None if self == Use::Terminal => Use::Output.size(settings),
            None => CODE.size,
        }
    }

    /// How heavy its letters are. Those of another font may not have the same weights.
    pub fn weight(self, settings: &Settings) -> f32 {
        let letters = self.letters(settings);
        match letters.weight {
            Some(weight) => weight.clamp(100.0, 900.0),
            None if self == Use::Terminal && letters.family.is_none() => {
                Use::Output.weight(settings)
            }
            None => CODE.weight,
        }
    }

    /// How code looks, what is printed, or what is in the terminal.
    pub fn style(self, settings: &Settings) -> TextStyle {
        let family = match (self, &self.letters(settings).family) {
            // The two that the window knows are those of the interface and of code.
            (Use::Output | Use::Terminal, Some(family)) => named(family, FAMILIES.1),
            (Use::Terminal, None) => Use::Output.style(settings).family,
            (Use::Interface, _) => Family::Sans,
            _ => Family::Mono,
        };
        let (size, weight) = (self.size(settings), self.weight(settings));
        TextStyle { size, family, weight, ..CODE }.lh((size * self.line(settings)).round())
    }
}

/// The font for the interface and the one for code, each with what is used where it has no letter.
pub fn families(settings: &Settings) -> (String, String) {
    let list = |it: Use, own| list(it.family(settings), own);
    (list(Use::Interface, FAMILIES.0), list(Use::Code, FAMILIES.1))
}

fn list(family: &str, own: &str) -> String {
    if family == own { own.to_owned() } else { format!("\"{family}\", {own}") }
}

/// A font by its name. Only so many can be named, and what can't be is as code is.
pub fn named(family: &str, own: &str) -> Family {
    Family::try_intern(&list(family, own)).unwrap_or(Family::Mono)
}

fn installed(family: &str) -> Option<&'static InstalledFamily> {
    installed_families().iter().find(|it| it.name() == family)
}

/// How heavy the letters of a font can be. The ones that come with the app are not looked for.
pub fn weights(family: &str) -> Vec<u16> {
    let is_own = [FAMILIES.0, FAMILIES.1].contains(&family);
    let weights = installed(family).filter(|_| !is_own).map(|it| it.weights().to_vec());
    weights.filter(|it| !it.is_empty()).unwrap_or_else(|| vec![400])
}

/// Whether a font has bold letters. Those that come with the app have none.
pub fn has_bold(family: &str) -> bool {
    let is_own = [FAMILIES.0, FAMILIES.1].contains(&family);
    !is_own && weights(family).iter().any(|it| *it >= 600)
}

/// What a weight is called.
pub fn weight_name(weight: u16) -> &'static str {
    match weight {
        ..150 => "Thin",
        150..250 => "Extra Light",
        250..350 => "Light",
        350..450 => "Regular",
        450..550 => "Medium",
        550..650 => "Semibold",
        650..750 => "Bold",
        750..850 => "Extra Bold",
        850.. => "Black",
    }
}

/// The fonts of this system that can be used for this, and have what is typed in their names.
pub fn found(it: Use, typed: &str) -> Vec<&'static str> {
    let typed = typed.to_lowercase();
    let is_for = |family: &&InstalledFamily| it == Use::Interface || is_for_code(family);
    let is_own = |name: &&str| [FAMILIES.0, FAMILIES.1].contains(name);
    let has_words = |name: &&str| {
        let name = name.to_lowercase();
        typed.split_whitespace().all(|word| name.contains(word))
    };
    let names = installed_families().iter().filter(is_for).map(InstalledFamily::name);
    names.filter(|name| !is_own(name) && has_words(name)).collect()
}

/// Whether code can be written in it. Its letters stand under each other, so all of them have to
/// be as wide; and a font that has only pictures has no letters.
fn is_for_code(family: &InstalledFamily) -> bool {
    static NAMES: OnceLock<Vec<&str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let can = |it: &&InstalledFamily| it.monospace() && it.maps('a') == Some(true);
        installed_families().iter().filter(can).map(InstalledFamily::name).collect()
    });
    names.contains(&family.name())
}
