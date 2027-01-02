//! Fonts, and the lines that are written in them.

use crate::atlas::Shelves;
use crate::bind::{self, Bound};
use crate::canvas::{Bin, Canvas, Place, Stamp};
use crate::engine::Engine;
use crate::glyphs::{Face, Glyph};
use crate::paint::{Area, TextureId};
use crate::quick::QuickMap;
use ghost_lang::host::{Answer, Call, Class, Value};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

/// The font inside Lumen, for a game that brings none.
pub const SILVER: &[u8] = include_bytes!("../resources/silver.ttf");

/// The size that font looks right in.
pub const SILVER_SIZE: u32 = 19;

/// How large a font is if the game doesn't say so, and the font doesn't either.
const USUAL_SIZE: u32 = 16;

/// The largest font. A bigger letter would not fit into a texture.
const MOST_SIZE: i64 = 1000;

/// A font at one size.
pub struct Font {
    name: String,
    /// From one line to the next, if the game has set it.
    line_height: Cell<Option<f64>>,
    is_smooth: Cell<bool>,
    letters: Rc<RefCell<Letters>>,
}

/// What comes from the file of a font, which can change while a game runs.
pub struct Letters {
    size: u32,
    /// Whether the game said that. The size of a font of pixels can change with its file.
    is_sized: bool,
    face: Face,
    glyphs: RefCell<QuickMap<(char, bool), Rc<Glyph>>>,
    kerning: RefCell<QuickMap<(char, char), i32>>,
    atlas: RefCell<Atlas>,
}

/// The textures that have a font's glyphs, each under what sort it is of.
pub struct Atlas {
    side: u32,
    pages: Vec<(TextureId, Shelves)>,
    places: QuickMap<(char, u8), Option<(TextureId, Area)>>,
    bin: Bin,
}

impl Drop for Atlas {
    fn drop(&mut self) {
        self.bin.borrow_mut().extend(self.pages.iter().map(|(texture, _)| *texture));
    }
}

/// Where the glyphs of a line of text go.
#[derive(Debug, Default)]
struct Line {
    glyphs: Vec<(char, Rc<Glyph>, [i32; 2])>,
    width: i32,
}

/// Where lines go within a width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// At the left.
    #[default]
    Left,
    /// In the middle.
    Center,
    /// At the right.
    Right,
}

impl Letters {
    fn new(data: Cow<'static, [u8]>, size: Option<u32>, bin: &Bin) -> Result<Letters, String> {
        let is_sized = size.is_some();
        let mut face = Face::new(data, size.unwrap_or(USUAL_SIZE) as f32)?;
        let size = size.or_else(|| face.pixel_size()).unwrap_or(USUAL_SIZE);
        face.resize(size as f32);
        Ok(Letters {
            size,
            is_sized,
            face,
            glyphs: RefCell::default(),
            kerning: RefCell::default(),
            atlas: RefCell::new(Atlas::new(size, bin)),
        })
    }

    fn glyph(&self, character: char, is_smooth: bool) -> Rc<Glyph> {
        let mut glyphs = self.glyphs.borrow_mut();
        glyphs
            .entry((character, is_smooth))
            .or_insert_with(|| self.face.glyph(character, is_smooth).into())
            .clone()
    }

    fn kern(&self, left: char, right: char) -> i32 {
        *self
            .kerning
            .borrow_mut()
            .entry((left, right))
            .or_insert_with(|| self.face.kerning(left, right).round() as i32)
    }
}

/// Reads a font again for everything that is written in it, if the game uses it, and answers
/// whether it does.
pub fn reread(engine: &Engine, path: &Path) -> Result<bool, String> {
    let fonts = crate::assets::made_from(&engine.fonts, path);
    if fonts.is_empty() {
        return Ok(false);
    }
    let bytes = std::fs::read(path).map_err(|why| crate::assets::reason(&why))?;
    let bin = engine.canvas.borrow().bin().clone();
    for letters in fonts {
        let size = Some(letters.borrow()).filter(|it| it.is_sized).map(|it| it.size);
        let new = Letters::new(bytes.clone().into(), size, &bin)?;
        *letters.borrow_mut() = new;
    }
    Ok(true)
}

impl Font {
    /// Reads a font. One of pixels is as large as it was drawn if no size is given.
    pub fn new(
        name: String,
        data: Cow<'static, [u8]>,
        size: Option<u32>,
        is_smooth: bool,
        bin: &Bin,
    ) -> Result<Font, String> {
        Ok(Font {
            name,
            line_height: Cell::new(None),
            is_smooth: Cell::new(is_smooth),
            letters: Rc::new(RefCell::new(Letters::new(data, size, bin)?)),
        })
    }

    /// The font inside Lumen. Its letters are made of pixels, so they have hard
    /// edges.
    pub fn silver(size: u32, bin: &Bin) -> Font {
        Font::new("lumen:silver.ttf".to_owned(), Cow::Borrowed(SILVER), Some(size), false, bin)
            .expect("the font inside Lumen can be read")
    }

    /// From one line to the next.
    pub fn line_height(&self) -> f64 {
        self.line_height.get().unwrap_or_else(|| self.letters.borrow().face.line_height.into())
    }

    /// Works out where each glyph goes. A line begins where its first pixel is, if
    /// that is left of where the letter begins.
    fn line(&self, text: &str) -> Line {
        let letters = self.letters.borrow();
        let is_smooth = self.is_smooth.get();
        let mut line = Line::default();
        let (mut x, mut left, mut right, mut top) = (0, 0, 0, 0);
        let mut last = None;
        line.glyphs.reserve(text.len());
        for character in text.chars().filter(|character| *character != '\r') {
            let glyph = letters.glyph(character, is_smooth);
            if let Some(last) = last {
                x += letters.kern(last, character);
            }
            last = Some(character);
            let at = [x + glyph.left, letters.face.ascent - glyph.top];
            left = left.min(at[0]);
            top = top.min(at[1]);
            right = right.max(at[0] + glyph.width).max(x + glyph.advance);
            x += glyph.advance;
            line.glyphs.push((character, glyph, at));
        }
        for (_, _, at) in &mut line.glyphs {
            *at = [at[0] - left, at[1] - top];
        }
        line.width = right - left;
        line
    }

    /// How wide a text is, which is as wide as its widest line.
    pub fn width(&self, text: &str) -> i32 {
        text.split('\n').map(|line| self.line(line).width).max().unwrap_or(0)
    }

    /// How tall its letters are, from the top of the tallest to the bottom of the
    /// lowest.
    pub fn height(&self) -> i32 {
        self.letters.borrow().face.height
    }

    /// Breaks a text into lines that fit into a width, between its words. A word that
    /// is too long for it has a line of its own.
    pub fn wrap(&self, text: &str, limit: f64) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut words = paragraph.split_whitespace();
            let mut line = words.next().unwrap_or_default().to_owned();
            for word in words {
                let longer = format!("{line} {word}");
                if f64::from(self.line(&longer).width) > limit {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// Writes a text, each line below the last.
    pub fn print(&self, canvas: &mut Canvas, text: &str, place: Place) {
        for (index, line) in text.split('\n').enumerate() {
            self.print_line(canvas, line, 0.0, index, place);
        }
    }

    /// Writes a text that is broken into lines no wider than a limit.
    pub fn print_wrapped(
        &self,
        canvas: &mut Canvas,
        text: &str,
        limit: f64,
        align: Align,
        place: Place,
    ) {
        for (index, line) in self.wrap(text, limit).iter().enumerate() {
            let gap = limit - f64::from(self.line(line).width);
            let shift = match align {
                Align::Left => 0.0,
                Align::Center => gap / 2.0,
                Align::Right => gap,
            };
            self.print_line(canvas, line, shift, index, place);
        }
    }

    fn print_line(&self, canvas: &mut Canvas, text: &str, right: f64, index: usize, place: Place) {
        let letters = self.letters.borrow();
        let mut atlas = letters.atlas.borrow_mut();
        let mut stamps = Vec::new();
        let line = self.line(text);
        stamps.reserve(line.glyphs.len());
        for (character, glyph, at) in line.glyphs {
            let key = (character, self.is_smooth.get().into());
            if let Some((texture, part)) = atlas.find(canvas, key, &glyph) {
                stamps.push(Stamp { texture, part, at });
            }
        }
        let [x, y] = place.origin;
        let origin = [x - right, y - index as f64 * self.line_height()];
        canvas.draw_glyphs(&stamps, atlas.side, Place { origin, ..place });
    }
}

impl Atlas {
    /// Room for glyphs of a size.
    pub fn new(size: u32, bin: &Bin) -> Atlas {
        Atlas {
            side: (size * 8).next_power_of_two().clamp(256, 2048),
            pages: Vec::new(),
            places: QuickMap::default(),
            bin: bin.clone(),
        }
    }

    /// How many pixels a side its textures have.
    pub fn side(&self) -> u32 {
        self.side
    }

    /// Where a glyph is, which is put into a texture the first time.
    pub fn find(
        &mut self,
        canvas: &mut Canvas,
        key: (char, u8),
        glyph: &Glyph,
    ) -> Option<(TextureId, Area)> {
        if let Some(place) = self.places.get(&key) {
            return *place;
        }
        let place = self.add(canvas, glyph);
        self.places.insert(key, place);
        place
    }

    fn add(&mut self, canvas: &mut Canvas, glyph: &Glyph) -> Option<(TextureId, Area)> {
        let (width, height) = (glyph.width as u32, glyph.height as u32);
        if width == 0 || height == 0 {
            return None;
        }
        let pixels: Vec<u8> =
            glyph.coverage.iter().flat_map(|covered| [255, 255, 255, *covered]).collect();
        for is_new in [false, true] {
            if is_new {
                let texture = canvas.painter().make_texture(self.side, self.side, None).ok()?;
                self.pages.push((texture, Shelves::new(self.side)));
            }
            let Some((texture, shelves)) = self.pages.last_mut() else {
                continue;
            };
            if let Some(at) = shelves.place(width, height) {
                canvas.painter().change_texture(*texture, at, [width, height], &pixels);
                let part = Area {
                    x: at[0] as i32,
                    y: at[1] as i32,
                    width: glyph.width,
                    height: glyph.height,
                };
                return Some((*texture, part));
            }
        }
        None
    }
}

/// Reads the size of a font.
pub fn size(call: &Call, index: usize) -> Answer<u32> {
    let size = call.number(index)? as i64;
    if !(1..=MOST_SIZE).contains(&size) {
        let message = format!("can't make a font {size} pixels tall");
        let help = format!("a size is a number of pixels, from 1 to {MOST_SIZE}");
        return bind::wrong(call, index, message, help);
    }
    Ok(size as u32)
}

/// Writes what `print()` was given.
pub fn print(engine: &Engine, font: &Font, call: &mut Call) -> Answer<()> {
    let place = bind::place(call, 1)?;
    let text = call.text(0)?;
    font.print(&mut engine.canvas.borrow_mut(), &text, place);
    Ok(())
}

/// Writes what `printf()` was given: a text, where, how wide, and then maybe how its
/// lines are aligned before what else a place can have.
pub fn printf(engine: &Engine, font: &Font, call: &mut Call) -> Answer<()> {
    let limit = call.number(3)?;
    let mut align = Align::Left;
    let mut first = 4;
    if matches!(call.value(4)?, Value::String(_)) {
        align = bind::choice(
            call,
            4,
            &[("left", Align::Left), ("center", Align::Center), ("right", Align::Right)],
            &[],
        )?;
        first = 5;
    }
    let more = |index: usize, otherwise: f64| call.number_or(first + index, otherwise);
    let across = more(1, 1.0)?;
    let place = Place {
        x: call.number(1)?,
        y: call.number(2)?,
        turn: more(0, 0.0)?,
        scale: [across, more(2, across)?],
        origin: [more(3, 0.0)?, more(4, 0.0)?],
    };
    let text = call.text(0)?;
    font.print_wrapped(&mut engine.canvas.borrow_mut(), &text, limit, align, place);
    Ok(())
}

/// The class of fonts.
pub fn class(engine: &Rc<Engine>) -> Class<Font> {
    let class = Class::<Font>::new("Font", "a font").text(|font| format!("Font: {}", font.name));
    Bound::new(engine, class)
        .made_by(1..=2, |engine, call| {
            let bin = engine.canvas.borrow().bin().clone();
            if call.count() == 1 && call.string(0).is_err() {
                return Ok(Font::silver(size(call, 0)?, &bin));
            }
            let size = if call.count() > 1 { Some(size(call, 1)?) } else { None };
            let path = crate::assets::found(engine, call, 0, &crate::folders::FONTS)?;
            let data = crate::assets::read_from(call, 0, &path)?;
            let name = call.string(0)?.to_owned();
            let is_smooth = !crate::pixel_font::file::is_one(&data);
            let font = Font::new(name, data.into(), size, is_smooth, &bin)
                .map_err(|why| crate::assets::failure(call, 0, &path, &why))?;
            crate::assets::remember(&engine.fonts, path, &font.letters);
            Ok(font)
        })
        .method("print", 3..=8, |engine, font, call| print(engine, font, call))
        .method("printf", 4..=10, |engine, font, call| printf(engine, font, call))
        .method("getWidth", 1, |_, font, call| Ok(font.width(&call.text(0)?)))
        .getter("getHeight", |font| font.height())
        .getter("getLineHeight", |font| font.line_height())
        .method("setLineHeight", 1, |_, font, call| {
            font.line_height.set(Some(call.number(0)?));
            Ok(())
        })
        .getter("getAscent", |font| font.letters.borrow().face.ascent)
        .getter("getDescent", |font| font.letters.borrow().face.descent)
        .getter("getBaseline", |font| font.letters.borrow().face.ascent)
        .method("getWrap", 2, |_, font, call| {
            let limit = call.number(1)?;
            let lines = font.wrap(&call.text(0)?, limit);
            let widest = lines.iter().map(|line| font.line(line).width).max().unwrap_or(0);
            Ok(vec![widest.into(), bind::list(lines)])
        })
        .method("setSmooth", 1, |_, font, call| {
            font.is_smooth.set(call.boolean(0)?);
            Ok(())
        })
        .getter("isSmooth", |font| font.is_smooth.get())
        .getter("getSize", |font| font.letters.borrow().size)
        .done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::software::Software;

    fn silver() -> Font {
        Font::silver(SILVER_SIZE, &Bin::default())
    }

    #[test]
    fn lines_break_between_words() {
        let font = silver();
        let word = f64::from(font.width("word"));
        assert_eq!(font.wrap("word word\n\nword", word), ["word", "word", "", "word"]);
        assert_eq!(font.wrap("word word", word * 3.0), ["word word"]);
        assert_eq!(font.wrap("unbreakable", 1.0), ["unbreakable"]);
        assert_eq!(font.width("word\nword word"), font.width("word word"));
        assert_eq!(font.width(""), 0);
    }

    #[test]
    fn hard_edges_are_all_or_nothing() {
        let font = silver();
        let glyph = font.letters.borrow().glyph('A', false);
        assert!(glyph.coverage.contains(&255));
        assert!(glyph.coverage.iter().all(|covered| matches!(covered, 0 | 255)));
    }

    #[test]
    fn a_text_is_drawn_where_it_is_put() {
        let mut canvas = Canvas::new(Box::new(Software::new(64, 32)), 64, 32);
        let font = silver();
        canvas.begin();
        font.print(&mut canvas, "H", Place::at(20.0, 4.0));
        let pixels = canvas.pixels().unwrap();
        let glyph = font.letters.borrow().glyph('H', false);
        let covered = glyph.coverage.iter().filter(|covered| **covered == 255).count();
        let (left, top) =
            (20 + glyph.left.max(0), 4 + font.letters.borrow().face.ascent - glyph.top);
        let mut seen = 0;
        for (index, pixel) in pixels.chunks(4).enumerate() {
            if pixel[0] == 0 {
                continue;
            }
            seen += 1;
            let (x, y) = (index as i32 % 64, index as i32 / 64);
            assert!(
                (left..left + glyph.width).contains(&x) && (top..top + glyph.height).contains(&y),
                "{x}, {y}"
            );
        }
        assert_eq!(seen, covered);
    }
}
