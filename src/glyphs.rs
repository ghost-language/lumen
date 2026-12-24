//! Turns the characters of a font into pixels.

use rune_font::{FontRef, GlyphScratch, OutlineSink};
use std::borrow::Cow;

/// A font at a size.
pub struct Face {
    data: Cow<'static, [u8]>,
    /// How many pixels one of the font's units is.
    scale: f32,
    /// How far its tallest letters go above the line they stand on.
    pub ascent: i32,
    /// How far they go below, as a negative number.
    pub descent: i32,
    /// Both together.
    pub height: i32,
    /// From one line to the next.
    pub line_height: i32,
}

/// The pixels of a character.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glyph {
    /// How far the next one is.
    pub advance: i32,
    /// How far right its pixels begin.
    pub left: i32,
    /// How far above the line they begin.
    pub top: i32,
    /// How many there are across.
    pub width: i32,
    /// How many there are down.
    pub height: i32,
    /// How much of each is covered.
    pub coverage: Vec<u8>,
}

impl Face {
    /// Reads a TrueType or OpenType font, at a number of pixels for each em.
    pub fn new(data: Cow<'static, [u8]>, size: f32) -> Result<Face, String> {
        let font = FontRef::from_data(&data).map_err(|why| why.to_string())?;
        let units = font.head().map_err(|why| why.to_string())?.units_per_em;
        let header = font.hhea().map_err(|why| why.to_string())?;
        let mut lines = [header.ascender, header.descender, header.line_gap].map(f32::from);
        if let Ok(os2) = font.os2() {
            let typographic =
                [os2.s_typo_ascender, os2.s_typo_descender, os2.s_typo_line_gap].map(f32::from);
            if os2.fs_selection & 128 != 0 || (lines[0] == 0.0 && lines[1] == 0.0) {
                lines = typographic;
            }
            if lines[0] == 0.0 && lines[1] == 0.0 {
                lines = [f32::from(os2.us_win_ascent), -f32::from(os2.us_win_descent), 0.0];
            }
        }
        let scale = size / f32::from(units.max(1));
        let [ascent, descent, gap] = lines;
        let pixels = |units: f32| (units * scale).ceil() as i32;
        Ok(Face {
            scale,
            ascent: pixels(ascent),
            descent: pixels(descent),
            height: pixels(ascent - descent),
            line_height: pixels(ascent - descent + gap),
            data,
        })
    }

    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_data(&self.data).ok()
    }

    /// Whether it has a character.
    pub fn has(&self, character: char) -> bool {
        let map = self.font().and_then(|font| font.cmap().ok());
        map.and_then(|map| map.map(character)).is_some()
    }

    /// Draws a character: with soft edges, or with every pixel either on or off.
    pub fn glyph(&self, character: char, is_smooth: bool) -> Glyph {
        let mut glyph = self.shifted(character, 0.0);
        if !is_smooth {
            glyph
                .coverage
                .iter_mut()
                .for_each(|pixel| *pixel = if *pixel >= 128 { 255 } else { 0 });
        }
        glyph
    }

    /// Draws a character that is a part of a pixel further right.
    pub fn shifted(&self, character: char, right: f32) -> Glyph {
        let Some(font) = self.font() else {
            return Glyph::default();
        };
        let index = font.cmap().ok().and_then(|map| map.map(character)).unwrap_or_default();
        let mut outline = Outline::default();
        let drawn = font.outline_glyph_scaled(
            index,
            &[],
            self.scale,
            &mut GlyphScratch::default(),
            &mut outline,
        );
        let Ok(metrics) = drawn else {
            return Glyph::default();
        };
        outline.lines.iter_mut().flatten().for_each(|point| point[0] += right);
        let mut glyph = outline.fill();
        glyph.advance = metrics.advance_width.round() as i32;
        glyph
    }

    /// How far a character is from the next one, to a part of a pixel.
    pub fn advance(&self, character: char) -> f32 {
        let Some(font) = self.font() else { return 0.0 };
        let index = font.cmap().ok().and_then(|map| map.map(character)).unwrap_or_default();
        let (scratch, outline) = (&mut GlyphScratch::default(), &mut Outline::default());
        let metrics = font.outline_glyph_scaled(index, &[], self.scale, scratch, outline);
        metrics.map_or(0.0, |metrics| metrics.advance_width)
    }

    /// How much closer or further apart two characters are than usual.
    pub fn kerning(&self, left: char, right: char) -> f32 {
        let Some(font) = self.font() else { return 0.0 };
        let Ok(map) = font.cmap() else { return 0.0 };
        let (Some(left), Some(right)) = (map.map(left), map.map(right)) else {
            return 0.0;
        };
        let units = match (font.gpos_kern(), font.kern()) {
            (Ok(Some(table)), _) => table.pair_value(left, right),
            (_, Ok(Some(table))) => table.pair_value(left, right),
            _ => 0,
        };
        f32::from(units) * self.scale
    }
}

/// The lines around a glyph, with `y` going up.
#[derive(Default)]
struct Outline {
    lines: Vec<[[f32; 2]; 2]>,
    start: [f32; 2],
    at: [f32; 2],
}

impl Outline {
    fn curve(&mut self, to: [f32; 2], bend: f32, point: impl Fn(f32) -> [f32; 2]) {
        // Straight pieces that are never a tenth of a pixel off.
        let pieces = (bend / 0.8).sqrt().ceil().clamp(1.0, 64.0) as u32;
        for piece in 1..pieces {
            let [x, y] = point(piece as f32 / pieces as f32);
            self.line_to(x, y);
        }
        self.line_to(to[0], to[1]);
    }

    /// Works out how much of each pixel is inside. Every line changes what is to the
    /// right of it, so adding those changes up along a row gives the row.
    fn fill(&self) -> Glyph {
        let points = || self.lines.iter().flatten();
        let least = |axis: usize| points().map(|point| point[axis]).fold(f32::INFINITY, f32::min);
        let most =
            |axis: usize| points().map(|point| point[axis]).fold(f32::NEG_INFINITY, f32::max);
        if self.lines.is_empty() {
            return Glyph::default();
        }
        let (left, bottom) = (least(0).floor(), least(1).floor());
        let (right, top) = (most(0).ceil(), most(1).ceil());
        let (width, height) = ((right - left) as usize, (top - bottom) as usize);
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Glyph::default();
        }
        let stride = width + 2;
        let mut changes = vec![0.0f32; stride * height];
        for [from, to] in &self.lines {
            let from = [from[0] - left, top - from[1]];
            let to = [to[0] - left, top - to[1]];
            add_line(&mut changes, stride, from, to);
        }
        let mut coverage = Vec::with_capacity(width * height);
        for row in changes.chunks(stride) {
            let mut sum = 0.0;
            coverage.extend(row[..width].iter().map(|change| {
                sum += change;
                (sum.abs().min(1.0) * 255.0).round() as u8
            }));
        }
        Glyph {
            advance: 0,
            left: left as i32,
            top: top as i32,
            width: width as i32,
            height: height as i32,
            coverage,
        }
    }
}

/// Adds what a line changes in each row that it crosses.
fn add_line(changes: &mut [f32], stride: usize, from: [f32; 2], to: [f32; 2]) {
    if from[1] == to[1] {
        return;
    }
    let (sign, from, to) = if from[1] < to[1] { (1.0, from, to) } else { (-1.0, to, from) };
    let slope = (to[0] - from[0]) / (to[1] - from[1]);
    let rows = changes.len() / stride;
    for row in from[1].floor() as usize..(to[1].ceil() as usize).min(rows) {
        let top = from[1].max(row as f32);
        let bottom = to[1].min(row as f32 + 1.0);
        let height = (bottom - top) * sign;
        let at = |y: f32| (from[0] + (y - from[1]) * slope).clamp(0.0, (stride - 2) as f32);
        let (x1, x2) = (at(top), at(bottom));
        let (x1, x2) = (x1.min(x2), x1.max(x2));
        let row = &mut changes[row * stride..(row + 1) * stride];
        let first = x1.floor() as usize;
        let last = x2.ceil() as usize;
        if last <= first + 1 {
            // Inside one pixel: what is right of the middle of it is covered.
            let share = 1.0 - ((x1 + x2) / 2.0 - first as f32);
            row[first] += height * share;
            row[first + 1] += height * (1.0 - share);
            continue;
        }
        // Across several. `before` is how much was covered up to the pixel's left.
        let per_pixel = height / (x2 - x1);
        let mut before = 0.0;
        for (pixel, change) in row.iter_mut().enumerate().take(last + 1).skip(first) {
            // The area right of the line within this pixel, and everything before it.
            let (left, right) = (pixel as f32, pixel as f32 + 1.0);
            let (start, end) = (x1.max(left).min(right), x2.min(right).max(left));
            let crossed = (start - x1).max(0.0).min(x2 - x1) * per_pixel;
            let inside = (end - start).max(0.0) * per_pixel;
            let covered = crossed + inside * (right - (start + end) / 2.0);
            *change += covered - before;
            before = covered;
        }
        if last + 1 < row.len() {
            row[last + 1] += height - before;
        }
    }
}

impl OutlineSink for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.start = [x, y];
        self.at = [x, y];
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.lines.push([self.at, [x, y]]);
        self.at = [x, y];
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let [ax, ay] = self.at;
        let bend = (ax - 2.0 * cx + x).hypot(ay - 2.0 * cy + y);
        self.curve([x, y], bend, |t| {
            let mix = |a: f32, c: f32, b: f32| {
                (1.0 - t) * (1.0 - t) * a + 2.0 * (1.0 - t) * t * c + t * t * b
            };
            [mix(ax, cx, x), mix(ay, cy, y)]
        });
    }

    fn curve_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        let [ax, ay] = self.at;
        let first = (ax - 2.0 * c1x + c2x).hypot(ay - 2.0 * c1y + c2y);
        let second = (c1x - 2.0 * c2x + x).hypot(c1y - 2.0 * c2y + y);
        self.curve([x, y], 3.0 * first.max(second), |t| {
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                let s = 1.0 - t;
                s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
            };
            [mix(ax, c1x, c2x, x), mix(ay, c1y, c2y, y)]
        });
    }

    fn close(&mut self) {
        if self.at != self.start {
            self.line_to(self.start[0], self.start[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(points: &[[f32; 2]]) -> Outline {
        let mut outline = Outline::default();
        outline.move_to(points[0][0], points[0][1]);
        points[1..].iter().for_each(|[x, y]| outline.line_to(*x, *y));
        outline.close();
        outline
    }

    #[test]
    fn a_box_covers_what_it_covers() {
        let glyph = outline(&[[1.0, 0.0], [1.0, 2.0], [3.5, 2.0], [3.5, 0.0]]).fill();
        assert_eq!((glyph.left, glyph.top, glyph.width, glyph.height), (1, 2, 3, 2));
        assert_eq!(glyph.coverage, [255, 255, 128, 255, 255, 128]);
    }

    #[test]
    fn slanted_edges_cover_their_share() {
        // Half of a 4 by 2 rectangle.
        let glyph = outline(&[[0.0, 0.0], [4.0, 2.0], [4.0, 0.0]]).fill();
        assert_eq!((glyph.width, glyph.height), (4, 2));
        assert_eq!(glyph.coverage, [0, 0, 64, 191, 64, 191, 255, 255]);
        let whole: u32 = glyph.coverage.iter().map(|pixel| u32::from(*pixel)).sum();
        assert_eq!(whole, 4 * 255);
    }

    #[test]
    fn a_hole_is_empty() {
        let mut ring = outline(&[[0.0, 0.0], [0.0, 3.0], [3.0, 3.0], [3.0, 0.0]]);
        ring.move_to(1.0, 1.0);
        ring.line_to(2.0, 1.0);
        ring.line_to(2.0, 2.0);
        ring.line_to(1.0, 2.0);
        ring.close();
        assert_eq!(ring.fill().coverage, [255, 255, 255, 255, 0, 255, 255, 255, 255]);
    }
}
