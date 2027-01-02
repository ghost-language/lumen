//! A font of pixels that is open, and what is done to it.

use std::cell::{Cell, Ref, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use lumen::glyphs::Face;
use lumen::pixel_font::{Glyph, MOST_WIDE, PixelFont, file, truetype};
use rune::{Pixels, Tx};

use crate::app::App;
use crate::document::Document;
use crate::files::Content;
use crate::font_act::FontAct;
use crate::saving::{Upkeep, Work, file_at, why_no_name};
use crate::specimen::{BLOCKS, FontView, SAMPLE, show_row};

/// How many steps larger the text is seen that the font is tried with.
const LARGER: u32 = 2;
/// How many empty columns are beside a character, which a line can be drawn into.
const BESIDE: u32 = 3;
/// What is copied of another font. The thousands of signs after that would make it slow to draw.
const MOST_COPIED: usize = 2_000;
const LAST_COPIED: char = '\u{2fff}';

/// What the pointer does on a character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontTool {
    /// Draws, or takes away if it began on a pixel that is set.
    #[default]
    Pencil,
    Line,
    Rectangle,
    Move,
}

/// What is being drawn, from the press until it is let go.
pub struct Stroke {
    /// The character as it was before, and how many columns were seen.
    before: Glyph,
    columns: u32,
    from: [i32; 2],
    last: [i32; 2],
    is_on: bool,
}

/// What a new font begins with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum First {
    #[default]
    Silver,
    Small,
    Large,
}

impl First {
    pub const ALL: [First; 3] = [First::Silver, First::Small, First::Large];

    pub fn name(self) -> &'static str {
        match self {
            First::Silver => "Lumen's Font",
            First::Small => "Blank, 8 px",
            First::Large => "Blank, 16 px",
        }
    }

    /// The font that somebody begins with.
    pub fn font(self, name: &str) -> PixelFont {
        let name = name.to_owned();
        let empty = |ascent, descent| PixelFont {
            name: name.clone(),
            ascent,
            descent,
            ..PixelFont::default()
        };
        match self {
            First::Silver => copy_of(lumen::text::SILVER.to_vec(), &name, ' '..='\u{ff}')
                .unwrap_or_else(|_| empty(6, 2)),
            First::Small => empty(6, 2),
            First::Large => empty(12, 4),
        }
    }
}

/// How the tools are set, which is the same for every font.
#[derive(Default)]
pub struct FontArt {
    pub first: First,
    pub is_menu_open: bool,
    /// The pixels that were copied last.
    pub clip: Option<Glyph>,
}

/// The characters of another font as pixels, at the size that it is made for.
pub fn copy_of(
    data: Vec<u8>,
    name: &str,
    characters: impl Iterator<Item = char>,
) -> Result<PixelFont, String> {
    let mut face = Face::new(data.into(), 16.0)?;
    let size = face.pixel_size().ok_or("its characters aren't made of pixels")?;
    face.resize(size as f32);
    let those = characters.filter(|it| face.has(*it) && !it.is_control());
    Ok(PixelFont::of_face(&face, name.to_owned(), those.collect::<Vec<_>>()))
}

/// A picture of a character, with what it is of and in which color.
type Picture = (Glyph, [u8; 4], Pixels);

/// The characters that are listed, and what that depends on.
#[derive(Default)]
struct Listed {
    of: Option<(u64, char, usize)>,
    parts: Vec<(&'static str, Vec<char>)>,
}

pub struct FontEditor {
    pub document: Document<PixelFont>,
    pub chosen: char,
    pub tool: FontTool,
    /// The parts of Unicode whose characters are listed, whether the font has them or not.
    pub blocks: BTreeSet<usize>,
    /// The pixel that the pointer is on.
    pub hover: Option<[i32; 2]>,
    pub stroke: Option<Stroke>,
    /// How wide the character was when somebody took hold of its edge.
    pub held: Option<u32>,
    /// How many characters are in a row, once they were seen.
    pub columns: Cell<usize>,
    listed: RefCell<Listed>,
    pictures: RefCell<HashMap<char, Picture>>,
    preview: RefCell<Option<(u64, FontView)>>,
    upkeep: Upkeep,
}

impl FontEditor {
    pub fn new(font: PixelFont) -> FontEditor {
        FontEditor {
            document: Document::new(font),
            chosen: 'A',
            tool: FontTool::default(),
            blocks: BTreeSet::from([0]),
            hover: None,
            stroke: None,
            held: None,
            columns: Cell::new(1),
            listed: RefCell::default(),
            pictures: RefCell::default(),
            preview: RefCell::default(),
            upkeep: Upkeep::default(),
        }
    }

    pub fn font(&self) -> &PixelFont {
        self.document.now()
    }

    /// The character that is chosen, if the font has it.
    pub fn glyph(&self) -> Option<&Glyph> {
        self.font().glyphs.get(&self.chosen)
    }

    /// The same, or an empty one that is as wide as most are.
    pub fn shown(&self) -> Glyph {
        self.glyph().cloned().unwrap_or_else(|| self.empty())
    }

    fn empty(&self) -> Glyph {
        let font = self.font();
        let usual = ['n', '0', 'A'].iter().find_map(|it| font.glyphs.get(it));
        let width = usual.map_or((font.ascent * 3 / 4).max(3), |it| it.width);
        Glyph::new(width, font.height())
    }

    /// How many columns are seen, with some beside the character. It stays so while one draws.
    pub fn seen(&self) -> u32 {
        match &self.stroke {
            Some(stroke) => stroke.columns,
            None => self.held.unwrap_or(0).max(self.shown().width) + BESIDE,
        }
    }

    /// The font as a text is drawn with it.
    pub fn preview(&self) -> Option<Ref<'_, FontView>> {
        let revision = self.document.revision();
        if self.preview.borrow().as_ref().is_none_or(|it| it.0 != revision) {
            let new = FontView::of(Face::of_pixels(self.font(), 16.0).ok()?);
            *self.preview.borrow_mut() = Some((revision, new));
        }
        Ref::filter_map(self.preview.borrow(), |it| it.as_ref().map(|it| &it.1)).ok()
    }

    /// How large the text is that the font is tried with.
    pub fn size(&self) -> u32 {
        self.font().height() * if self.font().height() < 24 { LARGER } else { 1 }
    }

    /// A picture of a character, a pixel for each of its own. An empty one has none.
    pub fn picture(&self, it: char, color: [u8; 4]) -> Option<(Pixels, [u32; 2])> {
        let glyph = self.font().glyphs.get(&it).filter(|it| it.width > 0)?;
        let size = [glyph.width, glyph.rows.len() as u32];
        let mut all = self.pictures.borrow_mut();
        if let Some((of, in_color, pixels)) = all.get(&it)
            && of == glyph
            && *in_color == color
        {
            return Some((pixels.clone(), size));
        }
        let pixels = pixels_of(glyph, color);
        all.insert(it, (glyph.clone(), color, pixels.clone()));
        Some((pixels, size))
    }

    /// Everything that is listed, in parts.
    pub fn listed(&self) -> Ref<'_, [(&'static str, Vec<char>)]> {
        let of = Some((self.document.revision(), self.chosen, self.blocks.len()));
        if self.listed.borrow().of != of {
            let mut all: BTreeSet<char> = self.font().glyphs.keys().copied().collect();
            all.insert(self.chosen);
            for (_, first, last) in self.blocks.iter().filter_map(|it| BLOCKS.get(*it)) {
                all.extend(*first..=*last);
            }
            let all: Vec<char> = all.into_iter().collect();
            let parts = crate::specimen::parts(&all);
            let parts = parts.into_iter().map(|(name, those)| (name, all[those].to_vec()));
            *self.listed.borrow_mut() = Listed { of, parts: parts.collect() };
        }
        Ref::map(self.listed.borrow(), |it| &*it.parts)
    }

    /// The text that it is tried with, if nobody has typed one: the usual one as soon as it has
    /// all of its characters, and until then those that it has.
    pub fn sample(&self) -> String {
        let has = |it: char| self.font().glyphs.contains_key(&it);
        if SAMPLE.chars().all(has) {
            return SAMPLE.to_owned();
        }
        self.font().glyphs.keys().filter(|it| !it.is_whitespace()).collect()
    }

    // Changing it.

    pub fn choose(&mut self, it: char) {
        self.let_go();
        self.chosen = it;
        self.hover = None;
    }

    /// Chooses the character so many further in the list.
    pub fn go(&mut self, by: isize) {
        let all: Vec<char> = self.listed().iter().flat_map(|it| it.1.clone()).collect();
        let at = all.iter().position(|it| *it == self.chosen).unwrap_or(0);
        if let Some(it) = all.get(at.saturating_add_signed(by).min(all.len().saturating_sub(1))) {
            self.choose(*it);
        }
    }

    pub fn edit(&mut self, name: &str, change: impl FnOnce(&mut PixelFont)) {
        self.document.edit(name, change);
    }

    /// Changes the character that is chosen, which the font has then.
    pub fn draw(&mut self, name: &str, change: impl FnOnce(&mut Glyph)) {
        let (it, mut glyph) = (self.chosen, self.shown());
        change(&mut glyph);
        self.edit(name, |font| _ = font.glyphs.insert(it, glyph));
    }

    /// Changes how wide it is, while that is pulled.
    pub fn widen(&mut self, width: u32) {
        let (it, mut glyph) = (self.chosen, self.shown());
        glyph.widen(width);
        self.document.pull("Width", |font| _ = font.glyphs.insert(it, glyph));
    }

    /// Makes it as wide as its pixels, which begin at the left then.
    pub fn fit(&mut self) {
        let Some([first, last]) = self.glyph().and_then(Glyph::span) else { return };
        self.draw("Fit Width to Pixels", |it| {
            *it = it.moved([-(first as i32), 0]);
            it.widen(last - first + 1);
        });
    }

    /// Whether there is anything beside its pixels.
    pub fn can_fit(&self) -> bool {
        let span = |it: &Glyph| it.span().is_some_and(|[first, last]| last - first + 1 != it.width);
        self.glyph().is_some_and(span)
    }

    // Drawing with the pointer.

    /// Begins to draw at a pixel. The other button of the mouse only takes away.
    pub fn press(&mut self, at: [i32; 2], is_other: bool) {
        let before = self.shown();
        let is_on = !is_other && (self.tool != FontTool::Pencil || !before.get(at));
        self.stroke = Some(Stroke { columns: self.seen(), before, from: at, last: at, is_on });
        self.pull(at);
    }

    /// Goes on to another pixel.
    pub fn pull(&mut self, to: [i32; 2]) {
        let Some(stroke) = &mut self.stroke else { return };
        let set = |glyph: &mut Glyph, [x, y]: [i32; 2], is_on: bool| {
            let is_inside = (0..stroke.columns as i32).contains(&x)
                && (0..glyph.rows.len() as i32).contains(&y);
            // What is drawn beside it makes it wider.
            if is_on && is_inside && x >= glyph.width as i32 {
                glyph.widen((x as u32 + 1).min(MOST_WIDE));
            }
            glyph.set([x, y], is_on);
        };
        let (from, is_on) = (stroke.from, stroke.is_on);
        let glyph = match self.tool {
            FontTool::Pencil => {
                let mut glyph = self.document.now().glyphs.get(&self.chosen).cloned();
                let glyph = glyph.get_or_insert_with(|| stroke.before.clone());
                line(stroke.last, to).for_each(|it| set(glyph, it, is_on));
                glyph.clone()
            }
            FontTool::Line => {
                let mut glyph = stroke.before.clone();
                line(from, to).for_each(|it| set(&mut glyph, it, is_on));
                glyph
            }
            FontTool::Rectangle => {
                let mut glyph = stroke.before.clone();
                let [a, b, c, d] = [from, [to[0], from[1]], to, [from[0], to[1]]];
                for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
                    line(from, to).for_each(|it| set(&mut glyph, it, is_on));
                }
                glyph
            }
            FontTool::Move => stroke.before.moved([to[0] - from[0], to[1] - from[1]]),
        };
        stroke.last = to;
        // Nothing is made of an empty one that is only moved.
        let is_same = glyph == stroke.before;
        let it = self.chosen;
        if !is_same || self.document.now().glyphs.contains_key(&it) {
            let name = if self.tool == FontTool::Move { "Move" } else { "Draw" };
            self.document.pull(name, |font| _ = font.glyphs.insert(it, glyph));
        }
    }

    /// The pointer was let go, or something else is done.
    pub fn let_go(&mut self) {
        (self.stroke, self.held) = (None, None);
        self.document.settle();
    }

    /// The code that loads it.
    pub fn code(path: &str) -> String {
        format!("new Font(\"{path}\")")
    }
}

/// The pixels of a character, in a color.
pub fn pixels_of(glyph: &Glyph, color: [u8; 4]) -> Pixels {
    let tall = glyph.rows.len() as i32;
    let places = (0..tall).flat_map(|y| (0..glyph.width as i32).map(move |x| [x, y]));
    let [r, g, b, a] = color;
    let bytes = places.flat_map(|it| [r, g, b, if glyph.get(it) { a } else { 0 }]).collect();
    Pixels::from_rgba(glyph.width, tall as u32, bytes)
}

/// The pixels of a line, with both of its ends.
fn line([x, y]: [i32; 2], [to_x, to_y]: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
    let steps = (to_x - x).abs().max((to_y - y).abs());
    let along = move |from: i32, to: i32, at: i32| {
        from + ((to - from) as f32 * at as f32 / steps.max(1) as f32).round() as i32
    };
    (0..=steps).map(move |at| [along(x, to_x, at), along(y, to_y, at)])
}

impl Work for FontEditor {
    fn is_changed(&self) -> bool {
        self.document.is_changed()
    }

    fn revision(&self) -> u64 {
        self.document.revision()
    }

    fn is_busy(&self) -> bool {
        self.document.is_busy()
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(file::write(self.font()).into_bytes())
    }

    fn upkeep(&self) -> &Upkeep {
        &self.upkeep
    }

    fn upkeep_mut(&mut self) -> &mut Upkeep {
        &mut self.upkeep
    }
}

impl App {
    /// The font of pixels that is seen.
    pub fn pixel_font(&self) -> Option<&FontEditor> {
        match &self.opened()?.content {
            Content::PixelFont(it) => Some(it),
            _ => None,
        }
    }

    /// Scrolls the list to the character that is chosen.
    pub fn show_chosen(&self, tx: &mut Tx) {
        let Some(editor) = self.pixel_font() else { return };
        let (mut all, mut parts) = (Vec::new(), Vec::new());
        for (_, those) in editor.listed().iter() {
            parts.push(all.len()..all.len() + those.len());
            all.extend_from_slice(those);
        }
        if let Some(at) = all.iter().position(|it| *it == editor.chosen) {
            show_row(self, &parts, editor.columns.get(), at, tx);
        }
    }

    pub fn change_font(&mut self, act: impl FnOnce(&mut FontEditor)) {
        if let Some(shown) = self.tabs.shown_mut()
            && let Content::PixelFont(it) = &mut shown.opened.content
        {
            act(it);
        }
    }

    /// The folder that a new font goes to: where the others are, or the pictures.
    pub fn fonts_folder(&self) -> String {
        if let Some(folder) = &self.explorer.new_in {
            return folder.clone();
        }
        if let Some(home) = self.home_for("fonts") {
            return home;
        }
        let files = self.project.iter().flat_map(|it| &it.files);
        match files.into_iter().find(|it| it.is_font() || it.is_pixel_font()) {
            Some(it) => it.folder().to_owned(),
            None => self.sprites_folder(),
        }
    }

    fn font_path(&self) -> String {
        let (folder, name) = (self.fonts_folder(), self.typed.text.trim());
        let name = format!("{name}.{}", file::ENDING);
        if folder.is_empty() { name } else { format!("{folder}/{name}") }
    }

    /// Why a new one can't have the name that is typed.
    pub fn why_no_font(&self) -> Option<String> {
        let name = self.typed.text.trim();
        let place = self.project.as_ref()?.folder.join(self.font_path());
        let is_there = || place.exists().then(|| format!("`{name}` already exists."));
        why_no_name(name).or_else(is_there)
    }

    /// Makes the one that was asked for, and shows it.
    pub fn make_font(&mut self, tx: &mut Tx) {
        self.no_game = self.why_no_font();
        if self.no_game.is_some() {
            return;
        }
        let font = self.font_art.first.font(self.typed.text.trim());
        match self.write_font(&font, &self.font_path()) {
            Ok(()) => self.show_over(None, tx),
            Err(why) => self.no_game = Some(why),
        }
    }

    fn write_font(&mut self, font: &PixelFont, path: &str) -> Result<(), String> {
        let folder = self.project.as_ref().map(|it| it.folder.clone()).ok_or("no game is open")?;
        studio_core::write_file(&folder.join(path), file::write(font).as_bytes())
            .map_err(|why| format!("can't write `{path}`: {why}"))?;
        self.catch_up();
        self.open_file(&file_at(&folder, path));
        self.tabs.keep(path);
        self.note_made(&[path.to_owned()], "New Font");
        Ok(())
    }

    /// Makes a font that can be drawn on of the one that is seen, and shows it.
    pub fn convert_font(&mut self) {
        let Some((place, path)) = self.shown_place() else { return };
        let stem = path.rsplit_once('.').map_or(&*path, |it| it.0).to_owned();
        let name = self.font().map(|it| it.about.family.clone()).filter(|it| !it.is_empty());
        let name = name.unwrap_or_else(|| stem.rsplit('/').next().unwrap_or_default().to_owned());
        let mut characters = self.font().map(|it| it.characters.clone()).unwrap_or_default();
        let all = characters.len();
        characters.retain(|it| *it <= LAST_COPIED);
        characters.truncate(MOST_COPIED);
        let copied = characters.len();
        let made = std::fs::read(&place)
            .map_err(|why| why.to_string())
            .and_then(|data| copy_of(data, &name, characters.into_iter()));
        let path =
            self.project.as_ref().map(|it| it.free_path(&format!("{stem}.{}", file::ENDING)));
        let done = made.and_then(|font| self.write_font(&font, &path.unwrap_or_default()));
        match done {
            Err(why) => self.problem = Some(format!("can't edit this font: {why}")),
            Ok(()) if copied < all => {
                self.art.said = Some(format!("Copied {copied} of {all} characters."));
            }
            Ok(()) => {}
        }
    }

    fn shown_place(&self) -> Option<(PathBuf, String)> {
        let path = self.shown_path().to_owned();
        Some((self.project.as_ref()?.folder.join(&path), path))
    }

    /// Deletes the kerning of every character. Only the pairs of one are seen, so it says how many there were.
    pub fn delete_kerning(&mut self) {
        let count = self.pixel_font().map_or(0, |it| it.font().kerning.len());
        self.change_font(|it| it.edit(FontAct::DeleteKerning.title(), |it| it.kerning.clear()));
        let what = if count == 1 { "pair" } else { "pairs" };
        self.art.said = Some(format!("Deleted {count} kerning {what}."));
    }

    /// Writes the font that is seen as a TrueType beside it.
    pub fn export_font(&mut self) {
        let Some((place, path)) = self.shown_place() else { return };
        let Some(bytes) = self.pixel_font().map(|it| truetype::write(it.font())) else { return };
        let name = format!("{}.ttf", path.rsplit_once('.').map_or(&*path, |it| it.0));
        let place = place.with_extension("ttf");
        // A font that somebody else made is never written over.
        if is_of_another(&place) {
            let why = format!("can't write `{name}`: another font already uses that name");
            self.art.note = Some(why);
            return;
        }
        match studio_core::write_file(&place, &bytes) {
            Ok(()) => {
                (self.art.note, self.art.said) = (None, Some(format!("Exported `{name}`.")));
                self.catch_up();
            }
            Err(why) => self.art.note = Some(format!("can't write `{name}`: {why}")),
        }
    }
}

fn is_of_another(place: &Path) -> bool {
    std::fs::read(place).is_ok_and(|it| !truetype::is_ours(&it))
}
