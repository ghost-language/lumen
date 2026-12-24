//! Text as precise as in a browser: at any size, and a quarter of a pixel at a time.
//!
//! The fonts that a game writes with put every letter on a whole pixel, which is right for
//! a game and uneven for small text.

use super::icons::Icon;
use crate::canvas::{Bin, Canvas, Place, Stamp};
use crate::color::Color;
use crate::glyphs::{Face, Glyph};
use crate::text::{Atlas, SILVER, SILVER_SIZE};
use std::borrow::Cow;
use std::collections::HashMap;

/// Inter and JetBrains Mono, whose licences are beside them.
const INTER: &[u8] = include_bytes!("../../resources/inter.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../resources/inter-medium.ttf");
const MONO: &[u8] = include_bytes!("../../resources/mono.ttf");

/// How many places a letter can have within a pixel.
const PLACES: f32 = 4.0;

/// The size that letters are measured at.
const MEASURED: f32 = 1000.0;

/// A font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// For sentences.
    Text,
    /// For what stands out.
    Medium,
    /// For code.
    Mono,
    /// For the letters that the others do not have.
    Other,
}

impl Family {
    fn data(self) -> &'static [u8] {
        match self {
            Family::Text => INTER,
            Family::Medium => INTER_MEDIUM,
            Family::Mono => MONO,
            Family::Other => SILVER,
        }
    }

    /// How far its letters go up and down from the line they stand on, for each pixel of
    /// its size.
    fn reach(self) -> [f32; 2] {
        match self {
            Family::Text | Family::Medium => [0.96875, 0.241_21],
            Family::Mono => [1.02, 0.3],
            Family::Other => [0.8, 0.2],
        }
    }

    fn face(self, size: f32) -> Face {
        // Letters made of pixels are only sharp at multiples of their size.
        let step = SILVER_SIZE as f32;
        let size = if self == Family::Other && size < MEASURED {
            (size / step).round().max(1.0) * step
        } else {
            size
        };
        Face::new(Cow::Borrowed(self.data()), size).expect("the fonts inside Lumen can be read")
    }
}

/// A font, its size and how tall its lines are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub family: Family,
    pub size: f32,
    pub line: f32,
}

/// A font at a size in pixels of the display.
struct Drawn {
    face: Face,
    glyphs: HashMap<(char, u8), Glyph>,
    atlas: Atlas,
}

/// The widths of a font's letters.
struct Measured {
    face: Face,
    advances: HashMap<char, f32>,
    kerning: HashMap<(char, char), f32>,
}

/// Every letter and every icon that was needed so far.
pub struct Letters {
    drawn: HashMap<(Family, u32), Drawn>,
    measured: HashMap<Family, Measured>,
    /// The icons of each size.
    icons: HashMap<u32, (HashMap<Icon, Glyph>, Atlas)>,
    bin: Bin,
}

impl Letters {
    pub fn new(bin: &Bin) -> Letters {
        Letters {
            drawn: HashMap::new(),
            measured: HashMap::new(),
            icons: HashMap::new(),
            bin: bin.clone(),
        }
    }

    fn measured(&mut self, family: Family) -> &mut Measured {
        self.measured.entry(family).or_insert_with(|| Measured {
            face: family.face(MEASURED),
            advances: HashMap::new(),
            kerning: HashMap::new(),
        })
    }

    /// The font that has a letter: the one asked for, if it does.
    fn family(&mut self, character: char, family: Family) -> Family {
        if self.measured(family).face.has(character) { family } else { Family::Other }
    }

    /// Where each letter of a line goes, and how long the line is.
    fn line(&mut self, text: &str, style: Style) -> (Vec<(char, Family, f32)>, f32) {
        let mut letters = Vec::new();
        let (mut x, mut last) = (0.0, None);
        for character in text.chars().filter(|character| !character.is_control()) {
            let family = self.family(character, style.family);
            let measured = self.measured(family);
            if let Some((before, _)) = last.replace((character, family)).filter(|l| l.1 == family) {
                let pair = (before, character);
                let kerning = measured.kerning.entry(pair);
                x += *kerning.or_insert_with(|| measured.face.kerning(pair.0, pair.1));
            }
            letters.push((character, family, x * style.size / MEASURED));
            let advance = measured.advances.entry(character);
            x += *advance.or_insert_with(|| measured.face.advance(character));
        }
        (letters, x * style.size / MEASURED)
    }

    /// How long a line of text is.
    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        self.line(text, style).1
    }

    /// Draws a line of text whose top left corner is there, with `scale` pixels of the
    /// display for each of its own.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        [x, y]: [f32; 2],
        style: Style,
        color: Color,
        scale: f32,
    ) {
        let size = style.size * scale;
        let [up, down] = style.family.reach().map(|part| (part * size).round());
        let ground = (y * scale + (style.line * scale - up - down) / 2.0 + up).round();
        canvas.color = color;
        for (character, family, right) in self.line(text, style).0 {
            let drawn = self.drawn.entry((family, (size * 64.0) as u32)).or_insert_with(|| Drawn {
                face: family.face(size),
                glyphs: HashMap::new(),
                atlas: Atlas::new(size.ceil() as u32 * 2, &self.bin),
            });
            let places = ((x + right) * scale * PLACES).round();
            let place = if family == Family::Other { 0.0 } else { places.rem_euclid(PLACES) };
            let key = (character, place as u8);
            let glyph = drawn.glyphs.entry(key).or_insert_with(|| {
                if family == Family::Other {
                    drawn.face.glyph(character, false)
                } else {
                    drawn.face.shifted(character, place / PLACES)
                }
            });
            if let Some((texture, part)) = drawn.atlas.find(canvas, key, glyph) {
                let at = [glyph.left, -glyph.top];
                let left = (places / PLACES).floor();
                let stamps = [Stamp { texture, part, at }];
                canvas.draw_glyphs(
                    &stamps,
                    drawn.atlas.side(),
                    Place::at(left.into(), ground.into()),
                );
            }
        }
    }
    /// Draws an icon whose top left corner is there. It has whole pixels, or straight
    /// lines would be blurred.
    pub fn draw_icon(
        &mut self,
        canvas: &mut Canvas,
        icon: Icon,
        at: [f32; 2],
        size: f32,
        color: Color,
        scale: f32,
    ) {
        let size = (size * scale).round().max(1.0) as u32;
        let (glyphs, atlas) =
            self.icons.entry(size).or_insert_with(|| (HashMap::new(), Atlas::new(size, &self.bin)));
        let glyph = glyphs.entry(icon).or_insert_with(|| icon.glyph(size));
        let key = (char::from(icon as u8), 0);
        if let Some((texture, part)) = atlas.find(canvas, key, glyph) {
            canvas.color = color;
            let [x, y] = at.map(|side| f64::from((side * scale).round()));
            let stamps = [Stamp { texture, part, at: [glyph.left, -glyph.top] }];
            canvas.draw_glyphs(&stamps, atlas.side(), Place::at(x, y));
        }
    }
}
