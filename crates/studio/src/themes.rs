//! The color themes: Lumen's own two, and those that many know from other editors.
//!
//! A theme says little: what it is written on, the color of its letters, six colors, and those of
//! code. `Look` makes everything else from these, so that a new theme is only a row in `ALL`.
//! There are as many dark ones as light ones. The colors of code are as whoever made the theme
//! published them. Those of the interface are changed where nobody could read them.

/// The colors of one theme, each as `0xRRGGBB`.
#[derive(Debug, PartialEq)]
pub struct Theme {
    /// What it is called, in the settings and in their file.
    pub name: &'static str,
    pub is_dark: bool,
    /// What is behind everything, a page, what stands out from it, and what holds code.
    pub grounds: [u32; 4],
    /// The strongest color of letters. What is quieter is the same, but less of it.
    pub ink: u32,
    /// Red, amber, green, blue, purple and cyan.
    pub tints: [u32; 6],
    /// What is behind each of these, where that isn't worked out from the others.
    pub backs: Option<[u32; 6]>,
    pub code: Code,
}

/// The colors of code.
#[derive(Debug, PartialEq)]
pub struct Code {
    pub keyword: u32,
    pub string: u32,
    pub number: u32,
    pub function: u32,
    pub class: u32,
    pub property: u32,
    pub parameter: u32,
    pub variable: u32,
    pub operator: u32,
    pub comment: u32,
    pub punctuation: u32,
}

/// All of them: first Lumen's own of each half, then the others by name.
pub const ALL: [Theme; 24] = [
    Theme {
        name: "Lumen Dark",
        is_dark: true,
        grounds: [0x0e0e10, 0x141416, 0x1b1b1e, 0x222225],
        ink: 0xffffff,
        tints: [0xff8a7a, 0xf4bf75, 0x7dcf9f, 0x7cc3fe, 0xc59cf6, 0x76d1ec],
        backs: Some([0x421f1f, 0x3a2f22, 0x25332d, 0x212d39, 0x2f273b, 0x203138]),
        code: Code {
            keyword: 0xc59cf6,
            string: 0xf4bf75,
            number: 0x76d1ec,
            function: 0x7cc3fe,
            class: 0x7dcf9f,
            property: 0x7cc3fe,
            parameter: 0xe8e8e8,
            variable: 0xe8e8e8,
            operator: 0xc59cf6,
            comment: 0x8a8a8b,
            punctuation: 0x8a8a8b,
        },
    },
    Theme {
        name: "Ayu Dark",
        is_dark: true,
        grounds: [0x0d1017, 0x10141c, 0x171c26, 0x1c222d],
        ink: 0xbfbdb6,
        tints: [0xf07178, 0xffb454, 0xaad94c, 0x59c2ff, 0xd2a6ff, 0x95e6cb],
        backs: None,
        code: Code {
            keyword: 0xff8f40,
            string: 0xaad94c,
            number: 0xd2a6ff,
            function: 0xffb454,
            class: 0x59c2ff,
            property: 0xbfbdb6,
            parameter: 0xd2a6ff,
            variable: 0xbfbdb6,
            operator: 0xf29668,
            comment: 0x5a6673,
            punctuation: 0x8a8983,
        },
    },
    Theme {
        name: "Catppuccin Mocha",
        is_dark: true,
        grounds: [0x181825, 0x1e1e2e, 0x2a2b3c, 0x313244],
        ink: 0xcdd6f4,
        tints: [0xf38ba8, 0xf9e2af, 0xa6e3a1, 0x89b4fa, 0xcba6f7, 0x94e2d5],
        backs: None,
        code: Code {
            keyword: 0xcba6f7,
            string: 0xa6e3a1,
            number: 0xfab387,
            function: 0x89b4fa,
            class: 0xf9e2af,
            property: 0xb4befe,
            parameter: 0xeba0ac,
            variable: 0xcdd6f4,
            operator: 0x94e2d5,
            comment: 0x9399b2,
            punctuation: 0x9399b2,
        },
    },
    Theme {
        name: "Dracula",
        is_dark: true,
        grounds: [0x21222c, 0x282a36, 0x313341, 0x343746],
        ink: 0xf8f8f2,
        tints: [0xff5555, 0xffb86c, 0x50fa7b, 0xbd93f9, 0xff79c6, 0x8be9fd],
        backs: None,
        code: Code {
            keyword: 0xff79c6,
            string: 0xf1fa8c,
            number: 0xbd93f9,
            function: 0x50fa7b,
            class: 0x8be9fd,
            property: 0xf8f8f2,
            parameter: 0xffb86c,
            variable: 0xf8f8f2,
            operator: 0xff79c6,
            comment: 0x6272a4,
            punctuation: 0xf8f8f2,
        },
    },
    Theme {
        name: "GitHub Dark",
        is_dark: true,
        grounds: [0x010409, 0x0d1117, 0x151b23, 0x212830],
        ink: 0xf0f6fc,
        tints: [0xff7b72, 0xd29922, 0x3fb950, 0x4493f8, 0xbe8fff, 0x39c5cf],
        backs: None,
        code: Code {
            keyword: 0xff7b72,
            string: 0xa5d6ff,
            number: 0x79c0ff,
            function: 0xd2a8ff,
            class: 0xffa657,
            property: 0xf0f6fc,
            parameter: 0xffa657,
            variable: 0xf0f6fc,
            operator: 0xff7b72,
            comment: 0x9198a1,
            punctuation: 0xf0f6fc,
        },
    },
    Theme {
        name: "Gruvbox Dark",
        is_dark: true,
        grounds: [0x1d2021, 0x282828, 0x32302f, 0x3c3836],
        ink: 0xebdbb2,
        tints: [0xfb4934, 0xfabd2f, 0xb8bb26, 0x83a598, 0xd3869b, 0x8ec07c],
        backs: None,
        code: Code {
            keyword: 0xfb4934,
            string: 0xb8bb26,
            number: 0xd3869b,
            function: 0xfabd2f,
            class: 0xfabd2f,
            property: 0x83a598,
            parameter: 0x83a598,
            variable: 0x83a598,
            operator: 0x8ec07c,
            comment: 0x928374,
            punctuation: 0xa89984,
        },
    },
    Theme {
        name: "Monokai",
        is_dark: true,
        grounds: [0x1e1f1c, 0x272822, 0x31322b, 0x3e3d32],
        ink: 0xf8f8f2,
        tints: [0xf92672, 0xfd971f, 0xa6e22e, 0x66d9ef, 0xae81ff, 0xa1efe4],
        backs: None,
        code: Code {
            keyword: 0xf92672,
            string: 0xe6db74,
            number: 0xae81ff,
            function: 0xa6e22e,
            class: 0xa6e22e,
            property: 0xf8f8f2,
            parameter: 0xfd971f,
            variable: 0xf8f8f2,
            operator: 0xf92672,
            comment: 0x88846f,
            punctuation: 0xf8f8f2,
        },
    },
    Theme {
        name: "Nord",
        is_dark: true,
        grounds: [0x292e39, 0x2e3440, 0x373e4c, 0x3b4252],
        ink: 0xe5e9f0,
        tints: [0xbf616a, 0xebcb8b, 0xa3be8c, 0x81a1c1, 0xb48ead, 0x88c0d0],
        backs: None,
        code: Code {
            keyword: 0x81a1c1,
            string: 0xa3be8c,
            number: 0xb48ead,
            function: 0x88c0d0,
            class: 0x8fbcbb,
            property: 0xd8dee9,
            parameter: 0xd8dee9,
            variable: 0xd8dee9,
            operator: 0x81a1c1,
            comment: 0x616e88,
            punctuation: 0xeceff4,
        },
    },
    Theme {
        name: "One Dark",
        is_dark: true,
        grounds: [0x21252b, 0x282c34, 0x31363f, 0x353b45],
        ink: 0xd7dae0,
        tints: [0xe06c75, 0xe5c07b, 0x98c379, 0x61afef, 0xc678dd, 0x56b6c2],
        backs: None,
        code: Code {
            keyword: 0xc678dd,
            string: 0x98c379,
            number: 0xd19a66,
            function: 0x61afef,
            class: 0xe5c07b,
            property: 0xe06c75,
            parameter: 0xe06c75,
            variable: 0xe06c75,
            operator: 0xabb2bf,
            comment: 0x7f848e,
            punctuation: 0xabb2bf,
        },
    },
    Theme {
        name: "Rosé Pine",
        is_dark: true,
        grounds: [0x16141f, 0x191724, 0x1f1d2e, 0x26233a],
        ink: 0xe0def4,
        tints: [0xeb6f92, 0xf6c177, 0x31748f, 0x9ccfd8, 0xc4a7e7, 0x9ccfd8],
        backs: None,
        code: Code {
            keyword: 0x31748f,
            string: 0xf6c177,
            number: 0xebbcba,
            function: 0xebbcba,
            class: 0x9ccfd8,
            property: 0xe0def4,
            parameter: 0xc4a7e7,
            variable: 0xe0def4,
            operator: 0x31748f,
            comment: 0x6e6a86,
            punctuation: 0x908caa,
        },
    },
    Theme {
        name: "Solarized Dark",
        is_dark: true,
        grounds: [0x00212b, 0x002b36, 0x073642, 0x073642],
        ink: 0x93a1a1,
        tints: [0xdc322f, 0xb58900, 0x859900, 0x268bd2, 0x6c71c4, 0x2aa198],
        backs: None,
        code: Code {
            keyword: 0x859900,
            string: 0x2aa198,
            number: 0xd33682,
            function: 0x268bd2,
            class: 0xcb4b16,
            property: 0x268bd2,
            parameter: 0x839496,
            variable: 0x268bd2,
            operator: 0x859900,
            comment: 0x586e75,
            punctuation: 0x839496,
        },
    },
    Theme {
        name: "Tokyo Night",
        is_dark: true,
        grounds: [0x16161e, 0x1a1b26, 0x1f2231, 0x24283b],
        ink: 0xc0caf5,
        tints: [0xf7768e, 0xe0af68, 0x9ece6a, 0x7aa2f7, 0xbb9af7, 0x7dcfff],
        backs: None,
        code: Code {
            keyword: 0xbb9af7,
            string: 0x9ece6a,
            number: 0xff9e64,
            function: 0x7aa2f7,
            class: 0xc0caf5,
            property: 0x7dcfff,
            parameter: 0xe0af68,
            variable: 0xc0caf5,
            operator: 0x89ddff,
            comment: 0x51597d,
            punctuation: 0x89ddff,
        },
    },
    Theme {
        name: "Lumen Light",
        is_dark: false,
        grounds: [0xf8f8f8, 0xffffff, 0xffffff, 0xf7f7f7],
        ink: 0x000000,
        tints: [0xcf3012, 0x9a5b00, 0x1e7a47, 0x0a6fc2, 0x7f42c4, 0x0e7490],
        backs: Some([0xfde9e5, 0xfdf1dc, 0xe4f1ea, 0xe0f2ff, 0xf4ebfc, 0xe1f4fa]),
        code: Code {
            keyword: 0x7f42c4,
            string: 0x9a5b00,
            number: 0x0e7490,
            function: 0x0a6fc2,
            class: 0x1e7a47,
            property: 0x0a6fc2,
            parameter: 0x1f1f1f,
            variable: 0x1f1f1f,
            operator: 0x7f42c4,
            comment: 0x6e6e6e,
            punctuation: 0x6e6e6e,
        },
    },
    Theme {
        name: "Alucard",
        is_dark: false,
        grounds: [0xf3eedb, 0xfffbeb, 0xfffdf5, 0xf6f1de],
        ink: 0x1f1f1f,
        tints: [0xcb3a2a, 0x846e15, 0x14710a, 0x644ac9, 0xa3144d, 0x036a96],
        backs: None,
        code: Code {
            keyword: 0xa3144d,
            string: 0x846e15,
            number: 0x644ac9,
            function: 0x14710a,
            class: 0x036a96,
            property: 0x1f1f1f,
            parameter: 0xa34d14,
            variable: 0x1f1f1f,
            operator: 0xa3144d,
            comment: 0x6c664b,
            punctuation: 0x1f1f1f,
        },
    },
    Theme {
        name: "Ayu Light",
        is_dark: false,
        grounds: [0xf3f4f5, 0xfcfcfc, 0xffffff, 0xf3f4f5],
        ink: 0x5c6166,
        tints: [0xf06b6c, 0xe7a100, 0x86b300, 0x22a4e6, 0xa37acc, 0x4abc96],
        backs: None,
        code: Code {
            keyword: 0xfa8532,
            string: 0x86b300,
            number: 0xa37acc,
            function: 0xeba400,
            class: 0x22a4e6,
            property: 0x5c6166,
            parameter: 0xa37acc,
            variable: 0x5c6166,
            operator: 0xf2a191,
            comment: 0xadaeb1,
            punctuation: 0x8c9094,
        },
    },
    Theme {
        name: "Catppuccin Latte",
        is_dark: false,
        grounds: [0xe6e9ef, 0xeff1f5, 0xf8f9fb, 0xe6e9ef],
        ink: 0x4c4f69,
        tints: [0xd20f39, 0xdf8e1d, 0x40a02b, 0x1e66f5, 0x8839ef, 0x179299],
        backs: None,
        code: Code {
            keyword: 0x8839ef,
            string: 0x40a02b,
            number: 0xfe640b,
            function: 0x1e66f5,
            class: 0xdf8e1d,
            property: 0x7287fd,
            parameter: 0xe64553,
            variable: 0x4c4f69,
            operator: 0x179299,
            comment: 0x7c7f93,
            punctuation: 0x7c7f93,
        },
    },
    Theme {
        name: "GitHub Light",
        is_dark: false,
        grounds: [0xf6f8fa, 0xffffff, 0xffffff, 0xf6f8fa],
        ink: 0x1f2328,
        tints: [0xcf222e, 0x9a6700, 0x1a7f37, 0x0969da, 0x8250df, 0x1b7c83],
        backs: None,
        code: Code {
            keyword: 0xcf222e,
            string: 0x0a3069,
            number: 0x0550ae,
            function: 0x6639ba,
            class: 0x953800,
            property: 0x1f2328,
            parameter: 0x953800,
            variable: 0x1f2328,
            operator: 0xcf222e,
            comment: 0x59636e,
            punctuation: 0x1f2328,
        },
    },
    Theme {
        name: "Gruvbox Light",
        is_dark: false,
        grounds: [0xf2e5bc, 0xfbf1c7, 0xf9f5d7, 0xf2e5bc],
        ink: 0x3c3836,
        tints: [0x9d0006, 0xb57614, 0x79740e, 0x076678, 0x8f3f71, 0x427b58],
        backs: None,
        code: Code {
            keyword: 0x9d0006,
            string: 0x79740e,
            number: 0x8f3f71,
            function: 0xb57614,
            class: 0xb57614,
            property: 0x076678,
            parameter: 0x076678,
            variable: 0x076678,
            operator: 0x427b58,
            comment: 0x928374,
            punctuation: 0x7c6f64,
        },
    },
    Theme {
        name: "Night Owl Light",
        is_dark: false,
        grounds: [0xf0f0f0, 0xfbfbfb, 0xffffff, 0xf0f0f0],
        ink: 0x403f53,
        tints: [0xde3d3b, 0xe0af02, 0x08916a, 0x288ed7, 0x994cc3, 0x2aa298],
        backs: None,
        code: Code {
            keyword: 0x994cc3,
            string: 0xc96765,
            number: 0xaa0982,
            function: 0x4876d6,
            class: 0x4876d6,
            property: 0x0c969b,
            parameter: 0x0c969b,
            variable: 0x403f53,
            operator: 0x994cc3,
            comment: 0x989fb1,
            punctuation: 0x5f7e97,
        },
    },
    Theme {
        name: "One Light",
        is_dark: false,
        grounds: [0xeaeaeb, 0xfafafa, 0xffffff, 0xf0f0f1],
        ink: 0x383a42,
        tints: [0xe45649, 0xc18401, 0x50a14f, 0x4078f2, 0xa626a4, 0x0184bc],
        backs: None,
        code: Code {
            keyword: 0xa626a4,
            string: 0x50a14f,
            number: 0x986801,
            function: 0x4078f2,
            class: 0xc18401,
            property: 0xe45649,
            parameter: 0x383a42,
            variable: 0xe45649,
            operator: 0x383a42,
            comment: 0xa0a1a7,
            punctuation: 0x383a42,
        },
    },
    Theme {
        name: "Quiet Light",
        is_dark: false,
        grounds: [0xededed, 0xf5f5f5, 0xffffff, 0xededed],
        ink: 0x333333,
        tints: [0xaa3731, 0x9c5d27, 0x448c27, 0x4b69c6, 0x7a3e9d, 0x0083b1],
        backs: None,
        code: Code {
            keyword: 0x4b69c6,
            string: 0x448c27,
            number: 0x9c5d27,
            function: 0xaa3731,
            class: 0x7a3e9d,
            property: 0x7a3e9d,
            parameter: 0x7a3e9d,
            variable: 0x7a3e9d,
            operator: 0x777777,
            comment: 0xaaaaaa,
            punctuation: 0x777777,
        },
    },
    Theme {
        name: "Rosé Pine Dawn",
        is_dark: false,
        grounds: [0xf2e9e1, 0xfaf4ed, 0xfffaf3, 0xf2e9e1],
        ink: 0x575279,
        tints: [0xb4637a, 0xea9d34, 0x286983, 0x56949f, 0x907aa9, 0x56949f],
        backs: None,
        code: Code {
            keyword: 0x286983,
            string: 0xea9d34,
            number: 0xd7827e,
            function: 0xd7827e,
            class: 0x56949f,
            property: 0x575279,
            parameter: 0x907aa9,
            variable: 0x575279,
            operator: 0x286983,
            comment: 0x9893a5,
            punctuation: 0x797593,
        },
    },
    Theme {
        name: "Solarized Light",
        is_dark: false,
        grounds: [0xeee8d5, 0xfdf6e3, 0xfffcf2, 0xf5eedb],
        ink: 0x586e75,
        tints: [0xdc322f, 0xb58900, 0x859900, 0x268bd2, 0x6c71c4, 0x2aa198],
        backs: None,
        code: Code {
            keyword: 0x859900,
            string: 0x2aa198,
            number: 0xd33682,
            function: 0x268bd2,
            class: 0xcb4b16,
            property: 0x268bd2,
            parameter: 0x657b83,
            variable: 0x268bd2,
            operator: 0x859900,
            comment: 0x93a1a1,
            punctuation: 0x657b83,
        },
    },
    Theme {
        name: "Tokyo Night Light",
        is_dark: false,
        grounds: [0xd6d8df, 0xe6e7ed, 0xf0f1f5, 0xdcdee5],
        ink: 0x343b59,
        tints: [0x8c4351, 0x8f5e15, 0x385f0d, 0x2959aa, 0x65359d, 0x006c86],
        backs: None,
        code: Code {
            keyword: 0x65359d,
            string: 0x385f0d,
            number: 0x965027,
            function: 0x2959aa,
            class: 0x343b58,
            property: 0x0f4b6e,
            parameter: 0x8f5e15,
            variable: 0x343b58,
            operator: 0x006c86,
            comment: 0x888b94,
            punctuation: 0x006c86,
        },
    },
];

impl Theme {
    /// The dark ones or the light ones.
    pub fn half(is_dark: bool) -> impl Iterator<Item = &'static Theme> {
        ALL.iter().filter(move |it| it.is_dark == is_dark)
    }

    /// The one with this name, or Lumen's own if there is none.
    pub fn named(name: Option<&str>, is_dark: bool) -> &'static Theme {
        let own = || &ALL[if is_dark { 0 } else { ALL.len() / 2 }];
        Theme::half(is_dark).find(|it| Some(it.name) == name).unwrap_or_else(own)
    }

    /// Whether it is what is used until another is chosen.
    pub fn is_own(&self) -> bool {
        self.name.starts_with("Lumen")
    }
}

/// `part` of the way from one color to another, as a screen mixes them.
pub fn mix(from: u32, to: u32, part: f32) -> u32 {
    let of = |at: u32| {
        let [from, to] = [from, to].map(|it| (it >> at & 0xff) as f32);
        ((from + (to - from) * part).round() as u32) << at
    };
    of(16) | of(8) | of(0)
}

/// How well one color is told from another, from 1 to 21, as the rules for the web count it.
pub fn contrast(one: u32, other: u32) -> f32 {
    let [one, other] = [one, other].map(|it| rune::Color::srgb(it).luminance() + 0.05);
    one.max(other) / one.min(other)
}

/// The least of a color that has to be mixed into what it is on to have this much contrast. It is
/// no less than `part`, and all of it where even that is too little.
pub fn enough(ink: u32, on: u32, part: f32, least: f32) -> f32 {
    let parts = (0..=100).map(|it| part + (1.0 - part) * it as f32 / 100.0);
    parts.into_iter().find(|it| contrast(mix(on, ink, *it), on) >= least).unwrap_or(1.0)
}

/// How well a word has to be told from what it is on, and how well if the system asks for more. Both
/// are Apple's, and those of the rules for the web.
pub const LEAST: f32 = 4.5;
pub const STRONG: f32 = 7.0;

/// How well what the pointer is over and what is chosen are told from what is around them, if the
/// system asks for more. Without that they are only a breath of the ink.
pub const STRONG_HOVER: f32 = 1.25;
pub const STRONG_SELECT: f32 = 1.6;

/// A color that can be read on another: as it is, or as much lighter or darker as that needs.
pub fn readable(color: u32, on: u32, least: f32) -> u32 {
    let end = if contrast(on, 0xffffff) > contrast(on, 0) { 0xffffff } else { 0 };
    let mixed = (0..=20).map(|it| mix(color, end, it as f32 / 20.0));
    mixed.into_iter().find(|it| contrast(*it, on) >= least).unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_as_many_dark_as_light() {
        assert_eq!(Theme::half(true).count(), Theme::half(false).count());
        for is_dark in [true, false] {
            assert!(Theme::named(None, is_dark).is_own());
            assert!(Theme::named(Some("none"), is_dark).is_own());
            let names: Vec<_> = Theme::half(is_dark).skip(1).map(|it| it.name).collect();
            assert!(names.is_sorted(), "{names:?}");
        }
        // A dark one isn't found among the light ones.
        assert_eq!(Theme::named(Some("Nord"), true).name, "Nord");
        assert!(Theme::named(Some("Nord"), false).is_own());
    }

    #[test]
    fn all_are_what_they_say() {
        for it in &ALL {
            let [shell, page, raised, block] = it.grounds;
            for ground in [shell, page, raised, block] {
                assert_eq!(contrast(ground, 0xffffff) > contrast(ground, 0), it.is_dark);
                assert!(contrast(it.ink, ground) >= 4.0, "{} on {ground:x}", it.name);
            }
            // A page has to be told from what is behind it.
            assert_ne!(shell, page, "{}", it.name);
            let code = &it.code;
            let all = [
                code.keyword,
                code.string,
                code.number,
                code.function,
                code.class,
                code.property,
                code.parameter,
                code.variable,
                code.operator,
                code.punctuation,
            ];
            for color in all {
                let found = contrast(color, page);
                assert!(found >= 1.9, "{}: {color:06x} has {found}", it.name);
            }
        }
    }

    #[test]
    fn colors_are_mixed_and_told_apart() {
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(mix(0x102030, 0xffffff, 0.0), 0x102030);
        assert!((contrast(0, 0xffffff) - 21.0).abs() < 0.01);
        assert_eq!(readable(0xffffff, 0, LEAST), 0xffffff);
        assert!(contrast(readable(0xffee00, 0xffffff, LEAST), 0xffffff) >= LEAST);
        assert_eq!(enough(0xffffff, 0x000000, 0.9, 3.0), 0.9);
        assert_eq!(enough(0x333333, 0x222222, 0.2, 7.0), 1.0);
    }
}
